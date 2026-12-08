//! MET3b-2 (docs/process/MET3b-2.md): the silver refinery works (銀の精錬所). Each working
//! day it takes the lead bullion of the warehouse (the lead works' product, with its silver in
//! the lot) and
//!
//! 1. runs it through up to `pattinson_steps` Pattinson crystallisation steps (chain A, one day
//!    closed): each step's pot is held at the temperature at which `crystal_share` of the
//!    lead crystallises (the ideal dilute liquidus, `silver_works::pot_k_for_crystal_share`);
//!    the crystals are the poor lead (the market's lead, with the silver left in it), the liquid
//!    goes on to the next step, the skimmings are kept; the chain stops where the enriched lead
//!    meets the printed 2.25 % silver limit (Percy);
//! 2. cupels the rich lead that is left (`cupel`), with the boiled anode slime when the works
//!    is set to take slime: the slime is first boiled in sulphuric acid (Ulke 1903), its copper
//!    crystallised as bluestone and its arsenic liquor sent to the river;
//! 3. when set to, reduces the litharge to lead with charcoal; the lead (with the silver the
//!    litharge carried) goes back to the lead bullion of the warehouse, to be refined again.
//!
//! MET4: the works may be set to the Parkes route instead of step 1 (`silver_parkes`).
//!
//! The products are warehouse items: silver bullion (silver, and the gold of a slime), litharge,
//! poor lead, rich lead (when the works is set not to cupel), the hearth's lead and the skimmings.
//! The dross of the slime goes to land, its arsenic fume to the air.
//!
//! The crew of the works is fixed by its rate (the t of raw lead a day per person of the kind's
//! settings); a day with more work than the crew's person-days (more Pattinson steps) takes
//! less lead, in proportion (the model is linear in the size of the charge).
//!
//! [simplification] The crystals of a step are not melted down for a second pass (chain A, no
//! counter-current ladder: the poor lead keeps a share of silver the ladder would remove).
//! The fuel is a ratio per t of lead (cupellation, [source]) and per t·step (Pattinson,
//! [estimate from the heat]); no heat is evaluated. The unmodelled list of the core is carried
//! in the record.

use super::silver_parkes::{ParkesRecord, ParkesRun, ParkesState, ZincSupply, parkes_run};
use super::superphosphate::acid_lot_from_stock;
use super::*;
use chemifacta_core::metallurgy::lot::species_molar_mass_formula;
use chemifacta_core::metallurgy::{
    lead::{Amounts, LeadThermo},
    silver::{
        CupelSettings, PattinsonSettings, ReduceSettings, SilverValues, lots_elements,
        pattinson_step, reduce_litharge,
    },
    silver_works::{
        SilverWorksValues, boil_acid_kg, boil_slime, cupel_with_slime, pot_k_for_crystal_share,
    },
};
use chemifacta_environment::{Chemical, Micrograms, Phase, Stock};
use std::sync::OnceLock;

/// The works' provisional settings (data/economy/works.toml `[silver_refinery]`).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SilverRefinerySettings {
    /// The temperature of the melt when charged to a Pattinson pot, K [provisional].
    pub pattinson_start_k: f64,
    /// Coal per t of lead cupelled, kg: the English cupelling furnace burns about 2 t of coal for
    /// 6 t of lead in 24 h (Britannica 11th "Lead" via MET3.md 2.2) [source].
    pub coal_kg_per_t_cupelled: f64,
    /// Coal per t of lead of one Pattinson step, kg: the heat to melt 1 t of lead again
    /// (68 MJ) at the fire refinery's efficiency 0.2 and 29 MJ/kg coal [estimate: an upper
    /// bound, the pots are not melted again each time].
    pub coal_kg_per_t_step: f64,
    /// Pattinson: t of lead per person-day and step: two people for a 4 h step of a 10 t pot
    /// (Hofman §220, Luce-Rozan) [estimate].
    pub pattinson_t_step_per_person_day: f64,
    /// Cupellation: t of lead per person-day: 6 t by 3 people (8 h shifts) [source].
    pub cupel_t_per_person_day: f64,
    /// River water for the boil of the slime, kg per kg of slime [provisional: the water the
    /// copper sulphate and the bluestone's five waters need].
    pub boil_water_kg_per_kg_slime: f64,
    /// Charcoal carbon supplied per carbon that reduces all the litharge (1 to 3).
    pub reduction_carbon_ratio: f64,
    /// The reduction furnace's temperature, K (800 to 1000).
    pub reduction_furnace_k: f64,
    /// MET4, Parkes: coal per t of lead for the kettles and the dezincing (Hofman §254).
    pub parkes_coal_kg_per_t_lead: f64,
    /// MET4: coke per t of crust distilled (Hofman p.578).
    pub parkes_coke_kg_per_t_crust: f64,
    /// MET4: t of lead per person-day at the kettles and retorts.
    pub parkes_t_lead_per_person_day: f64,
}

impl SilverRefinerySettings {
    pub(super) fn validate(&self) -> Result<()> {
        let pos = |x: f64| x.is_finite() && x > 0.0;
        ensure(
            pos(self.pattinson_start_k)
                && pos(self.coal_kg_per_t_cupelled)
                && pos(self.coal_kg_per_t_step)
                && pos(self.pattinson_t_step_per_person_day)
                && pos(self.cupel_t_per_person_day)
                && pos(self.boil_water_kg_per_kg_slime)
                && (1.0..=3.0).contains(&self.reduction_carbon_ratio)
                && pos(self.reduction_furnace_k)
                && pos(self.parkes_coal_kg_per_t_lead)
                && pos(self.parkes_coke_kg_per_t_crust)
                && pos(self.parkes_t_lead_per_person_day),
            "invalid silver refinery settings",
        )
    }
}

/// The player's settings of the works.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SilverRefineryState {
    /// The Pattinson steps of the day's chain (0 to 15; 0: no concentration).
    pub pattinson_steps: u32,
    /// The share of the lead a step crystallises (0.3 to 0.8; the printed method takes 2/3).
    pub crystal_share: f64,
    /// Cupel the rich lead (when not, it is kept in the warehouse).
    pub cupel: bool,
    /// Reduce the litharge to lead with charcoal (when not, it is kept as litharge).
    pub reduce_litharge: bool,
    /// Kg of anode slime boiled and cupelled per kg of rich lead (0: none).
    pub slime_per_kg_rich_lead: f64,
    /// The hearth's temperature, K, and the oxygen supplied per oxygen that turns every lead to
    /// PbO (the core's ranges).
    pub hearth_k: f64,
    pub oxygen_ratio: f64,
    /// MET4: desilver by the Parkes route (None: the Pattinson chain).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parkes: Option<ParkesState>,
}

impl Default for SilverRefineryState {
    fn default() -> Self {
        Self {
            pattinson_steps: 8,
            crystal_share: 2.0 / 3.0,
            cupel: true,
            reduce_litharge: false,
            slime_per_kg_rich_lead: 0.0,
            hearth_k: 1223.15,
            oxygen_ratio: 1.5,
            parkes: None,
        }
    }
}

/// Why the day took less than the rate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SilverLimit {
    /// The warehouse held less raw lead than the rate.
    Lead,
    /// The crew's person-days of the day were fewer than the chain needed.
    Crew,
}

/// What a silver refinery made on its last working day.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SilverRefineryRecord {
    /// Raw lead taken, kg; the silver in it, kg.
    pub raw_kg: f64,
    pub silver_in_kg: f64,
    /// Pattinson steps run, the step at which the 2.25 % limit stopped the chain, and the
    /// crystallised share of the last step.
    pub steps_run: u32,
    pub limit_step: Option<u32>,
    /// Poor lead made, kg, and the silver left in it, kg.
    pub poor_kg: f64,
    pub silver_in_poor_kg: f64,
    /// Rich lead that went on, kg, and its silver fraction.
    pub rich_kg: f64,
    pub rich_silver_fraction: f64,
    pub skimmings_kg: f64,
    /// Silver bullion made (silver and the gold of a slime), kg, the silver and the gold in it.
    pub bullion_kg: f64,
    pub silver_in_bullion_kg: f64,
    pub gold_in_bullion_kg: f64,
    pub litharge_kg: f64,
    pub hearth_kg: f64,
    /// Litharge reduced to lead, kg of lead made.
    pub reduced_lead_kg: f64,
    /// Slime boiled, kg; acid used, kg H2SO4; bluestone made, kg; the copper that dissolved, kg.
    pub slime_kg: f64,
    pub acid_kg: f64,
    pub bluestone_kg: f64,
    pub copper_dissolved_kg: f64,
    /// The dross to land and the arsenic fume to the air, kg.
    pub dross_kg: f64,
    pub fume_kg: f64,
    /// Coal burnt, kg.
    pub coal_kg: f64,
    /// Person-days the chain needed, and the crew's.
    pub person_days: f64,
    pub crew_days: f64,
    /// Share of the silver of the raw lead that is in the silver bullion.
    pub silver_recovery: f64,
    pub limit: Option<SilverLimit>,
    pub unmodelled: Vec<String>,
    /// MET4: the Parkes route's day.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parkes: Option<ParkesRecord>,
}

fn silver_values() -> Result<&'static SilverValues> {
    static V: OnceLock<std::result::Result<SilverValues, String>> = OnceLock::new();
    V.get_or_init(|| SilverValues::bundled().map_err(|e| e.to_string()))
        .as_ref()
        .map_err(|e| error(e.clone()))
}

fn works_values() -> Result<&'static SilverWorksValues> {
    static V: OnceLock<std::result::Result<SilverWorksValues, String>> = OnceLock::new();
    V.get_or_init(|| SilverWorksValues::bundled().map_err(|e| e.to_string()))
        .as_ref()
        .map_err(|e| error(e.clone()))
}

fn lead_thermo() -> Result<&'static LeadThermo> {
    static T: OnceLock<std::result::Result<LeadThermo, String>> = OnceLock::new();
    T.get_or_init(|| LeadThermo::builtin().map_err(|e| e.to_string()))
        .as_ref()
        .map_err(|e| error(e.clone()))
}

impl SilverRefineryState {
    pub(super) fn validate(&self) -> Result<()> {
        let v = silver_values()?;
        let ok = self.pattinson_steps <= 15
            && self.crystal_share.is_finite()
            && (0.3..=0.8).contains(&self.crystal_share)
            && self.slime_per_kg_rich_lead.is_finite()
            && (0.0..=10.0).contains(&self.slime_per_kg_rich_lead);
        ensure(ok, "invalid silver refinery state")?;
        if let Some(parkes) = &self.parkes {
            parkes.validate()?;
        }
        CupelSettings {
            hearth_k: self.hearth_k,
            oxygen_ratio: self.oxygen_ratio,
        }
        .validate(v)
        .map_err(|_| error("invalid silver refinery hearth"))
    }
}

/// The day's concentration of the silver (pure): the Pattinson chain or the Parkes route.
struct Chain {
    poor: Option<Lot>,
    skim: Option<Lot>,
    rich: Lot,
    steps_run: u32,
    limit_step: Option<u32>,
    /// Lead melted in the pots, t, summed over the steps.
    t_step: f64,
    /// Oxygen atoms the skimming took from the air, mol.
    air_o_mol: f64,
    /// Person-days and coal of the concentration.
    work_days: f64,
    coal_kg: f64,
    parkes: Option<ParkesRun>,
}

fn parkes_concentration(
    raw: &Lot,
    zinc: &Lot,
    settings: &SilverRefinerySettings,
) -> Result<Option<Chain>> {
    let Some(run) = parkes_run(raw, zinc)? else {
        return Ok(None);
    };
    let lead_t = element_kg(raw, "Pb")? / 1000.0;
    Ok(Some(Chain {
        poor: Some(run.poor.clone()),
        skim: run.skim.clone(),
        rich: run.rich.clone(),
        steps_run: 0,
        limit_step: None,
        t_step: 0.0,
        air_o_mol: run.air_o_mol,
        work_days: lead_t / settings.parkes_t_lead_per_person_day,
        coal_kg: lead_t * settings.parkes_coal_kg_per_t_lead,
        parkes: Some(run),
    }))
}

fn merge_opt(a: Option<Lot>, b: Lot) -> Result<Option<Lot>> {
    if b.components.is_empty() {
        return Ok(a);
    }
    Ok(Some(match a {
        Some(l) => l.merged(&b).map_err(error)?,
        None => b,
    }))
}

fn silver_fraction_of(lot: &Lot) -> Result<f64> {
    let e = elements()?;
    let mol = lot.element_mol(e).map_err(error)?;
    let ag = mol.get("Ag").copied().unwrap_or(0.0) * kg_per_mol("Ag")?;
    let kg = lot_kg(lot)?;
    Ok(if kg > 0.0 { ag / kg } else { 0.0 })
}

fn kg_per_mol(formula: &str) -> Result<f64> {
    species_molar_mass_formula(formula, elements()?).map_err(error)
}

fn element_kg(lot: &Lot, symbol: &str) -> Result<f64> {
    Ok(lot
        .element_mol(elements()?)
        .map_err(error)?
        .get(symbol)
        .copied()
        .unwrap_or(0.0)
        * kg_per_mol(symbol)?)
}

fn pattinson_chain(
    raw: &Lot,
    state: &SilverRefineryState,
    settings: &SilverRefinerySettings,
) -> Result<Chain> {
    let e = elements()?;
    let (v, t) = (silver_values()?, lead_thermo()?);
    let limit = v.pattinson.limit_mass_fraction_ag;
    let mut melt = raw.clone();
    let mut chain = Chain {
        poor: None,
        skim: None,
        rich: raw.clone(),
        steps_run: 0,
        limit_step: None,
        t_step: 0.0,
        air_o_mol: 0.0,
        work_days: 0.0,
        coal_kg: 0.0,
        parkes: None,
    };
    for step in 1..=state.pattinson_steps {
        if silver_fraction_of(&melt)? >= limit * (1.0 - 1e-9) {
            chain.limit_step = Some(step - 1);
            break;
        }
        let (pot_k, cut) =
            pot_k_for_crystal_share(&melt, state.crystal_share, v, t, e).map_err(error)?;
        let lead_t = element_kg(&melt, "Pb")? / 1000.0;
        let r = pattinson_step(
            &melt,
            &PattinsonSettings {
                start_k: settings.pattinson_start_k,
                pot_k,
            },
            v,
            t,
            e,
        )
        .map_err(error)?;
        chain.t_step += lead_t;
        chain.air_o_mol += r.atmosphere_exchange_mol.get("O").copied().unwrap_or(0.0);
        chain.steps_run = step;
        chain.poor = merge_opt(chain.poor, r.crystals_lot("silver-refinery"))?;
        chain.skim = merge_opt(chain.skim, r.skimmings_lot("silver-refinery"))?;
        melt = r.enriched_lot("silver-refinery");
        if melt.components.is_empty() {
            break;
        }
        if cut {
            chain.limit_step = Some(step);
            break;
        }
    }
    chain.rich = melt;
    chain.work_days = chain.t_step / settings.pattinson_t_step_per_person_day;
    chain.coal_kg = chain.t_step * settings.coal_kg_per_t_step;
    Ok(chain)
}

impl RegionalIndustry {
    /// Lead bullion in the warehouse and coal to burn.
    pub(super) fn silver_refinery_ready(&self) -> Result<std::result::Result<(), WorksReason>> {
        if self.works_item_kg(LEAD_BULLION)? + self.works_item_kg(RICH_LEAD)? <= 0.0 {
            return Ok(Err(WorksReason::NoRawLead));
        }
        if !self.kiln_fuel_held(KilnFuel::Coal)? {
            return Ok(Err(WorksReason::NoFuel));
        }
        Ok(Ok(()))
    }

    /// MET3b-2: the warehouse's silver bullion for the mint: (kg, silver kg, gold kg) held.
    pub fn silver_bullion_held(&self) -> Result<(f64, f64, f64)> {
        let Some(lot) = self.works_store.get(SILVER_BULLION) else {
            return Ok((0.0, 0.0, 0.0));
        };
        Ok((lot_kg(lot)?, element_kg(lot, "Ag")?, element_kg(lot, "Au")?))
    }

    /// MET3b-2: `kg` (or all that is held, if less) of the warehouse's silver bullion leaves into
    /// `works_account.sold`.
    pub fn take_silver_bullion_for_sale(&mut self, kg: f64) -> Result<Lot> {
        let lot = self
            .store_take(SILVER_BULLION, kg)?
            .ok_or_else(|| refusal(WorksRefusal::NoSilverBullion))?;
        if !self.works_store.contains_key(SILVER_BULLION) {
            self.works_places.remove(SILVER_BULLION);
        }
        self.works_account.sold.add_lot(&lot)?;
        Ok(lot)
    }

    /// 「銀の精錬所の設定を変える」: the works' settings, from the next day.
    pub fn set_silver_refinery(&mut self, id: u64, state: SilverRefineryState) -> Result<()> {
        state.validate()?;
        let works = self.works_mut(id)?;
        *works
            .silver_refinery
            .as_mut()
            .ok_or_else(|| refusal(WorksRefusal::InvalidSilverRefinery))? = state;
        Ok(())
    }

    /// One working day of a silver refinery (see the module notes).
    pub(super) fn silver_refinery_day(
        &mut self,
        settings: &WorksSettings,
        works: &Works,
        day: u64,
        emissions: &mut Vec<chemifacta_environment::Emission>,
        at: Today<'_>,
    ) -> Result<std::result::Result<(WorksRecord, u64), WorksReason>> {
        let e = elements()?;
        let s = &settings.silver_refinery;
        let state = works
            .silver_refinery
            .clone()
            .ok_or_else(|| error("silver refinery without state"))?;
        let (v, w) = (silver_values()?, works_values()?);
        let pos = works.position;
        let rate_kg = works.grams_per_day as f64 / 1000.0;

        // The raw lead: the warehouse's bullion (from the cheapest places), then (when the works
        // cupels) the rich lead it kept.
        let plan = self.plan_item(at.road, at.region, LEAD_BULLION, rate_kg, pos)?;
        let held_rich_kg = if state.cupel {
            self.works_item_kg(RICH_LEAD)?
        } else {
            0.0
        };
        if plan.kg <= 0.0 && held_rich_kg <= 0.0 {
            return Ok(Err(WorksReason::NoRawLead));
        }
        let mut limit = (plan.kg < rate_kg * (1.0 - 1e-9)).then_some(SilverLimit::Lead);
        let mut raw_kg = plan.kg;
        let raw_of = |this: &Self, kg: f64| -> Result<Option<Lot>> {
            if kg <= 0.0 {
                return Ok(None);
            }
            this.dry_store_take(LEAD_BULLION, kg)
        };
        let mut raw = raw_of(self, raw_kg)?;
        // The raw lead must be lead and silver only.
        if let Some(lot) = &raw {
            let a = Amounts::of_lot(lot).map_err(error)?;
            let other =
                a.pbs + a.pbo + a.pbso4 + a.zns + a.zno + a.fes2 + a.fe2o3 + a.sio2 + a.ag2s;
            if other > 0.0 {
                return Ok(Err(WorksReason::NoRawLead));
            }
        }
        // The chain, scaled to the crew's person-days (the model is linear in the charge).
        let crew_days = works.crew_count as f64;
        let (mut chain, mut zinc) =
            match self.plan_concentration(raw.as_ref(), &state, s, at.road, at.region, pos)? {
                Ok(planned) => planned,
                Err(reason) => return Ok(Err(reason)),
            };
        let person_days = |chain: &Option<Chain>, rich_extra_kg: f64| -> Result<f64> {
            let work_days = chain.as_ref().map_or(0.0, |c| c.work_days);
            let rich_kg = chain
                .as_ref()
                .map_or(0.0, |c| lot_kg(&c.rich).unwrap_or(0.0))
                + rich_extra_kg;
            Ok(work_days
                + if state.cupel {
                    rich_kg / 1000.0 / s.cupel_t_per_person_day
                } else {
                    0.0
                })
        };
        let mut needed = person_days(&chain, held_rich_kg)?;
        if needed > crew_days * (1.0 + 1e-9) && needed > 0.0 {
            let k = crew_days / needed;
            raw_kg *= k;
            raw = raw_of(self, raw_kg)?;
            (chain, zinc) =
                match self.plan_concentration(raw.as_ref(), &state, s, at.road, at.region, pos)? {
                    Ok(planned) => planned,
                    Err(reason) => return Ok(Err(reason)),
                };
            needed = person_days(&chain, held_rich_kg * k)?;
            limit = Some(SilverLimit::Crew);
        }
        let rich_extra_kg = if needed > crew_days * (1.0 + 1e-9) {
            held_rich_kg * (crew_days / needed).min(1.0)
        } else {
            held_rich_kg
        };

        // The rich lead of the day's cupel charge: the chain's and what the works kept.
        let mut rich_lot: Option<Lot> = chain.as_ref().map(|c| c.rich.clone());
        if rich_extra_kg > 0.0 {
            let extra = self
                .dry_store_take(RICH_LEAD, rich_extra_kg)?
                .ok_or_else(|| error("silver refinery rich lead"))?;
            rich_lot = merge_opt(rich_lot, extra)?;
        }
        let rich_kg = rich_lot.as_ref().map_or(Ok(0.0), lot_kg)?;
        let rich_lead_t = rich_lot.as_ref().map_or(Ok(0.0), |l| element_kg(l, "Pb"))? / 1000.0;

        // The slime and its acid and water (planned; nothing leaves the warehouse yet).
        let slime_wish = if state.cupel {
            state.slime_per_kg_rich_lead * rich_kg
        } else {
            0.0
        };
        let slime_plan = if slime_wish > 0.0 {
            Some(self.plan_item(at.road, at.region, ANODE_SLIME, slime_wish, pos)?)
        } else {
            None
        };
        let slime_kg = slime_plan.as_ref().map_or(0.0, |p| p.kg);
        let acid_wish = boil_acid_kg(slime_kg, w);
        let acid_plan = if acid_wish > 0.0 {
            Some(self.plan_acid_draw(acid_wish, at.road, at.region, pos)?)
        } else {
            None
        };
        // The boil is run only with acid; without, the slime stays in the warehouse.
        let boil_acid_h2so4 = acid_plan.as_ref().map_or(0.0, |p| p.h2so4_kg);
        let boil_on = slime_kg > 0.0 && boil_acid_h2so4 > 0.0;
        let water_kg = if boil_on {
            slime_kg * s.boil_water_kg_per_kg_slime
        } else {
            0.0
        };
        let node = self.water_node_at_works(pos)?;
        let river_have = self
            .environment
            .water_node_stock(node)
            .map_or(0.0, |st| st.water_mass().0 as f64 / 1e9);
        let boil_on = boil_on && water_kg + 1.0 <= river_have;

        // MET4: the coke of the crust's retorts.
        let coke_kg = chain
            .as_ref()
            .and_then(|c| c.parkes.as_ref())
            .map_or(0.0, |p| p.crust_kg / 1000.0 * s.parkes_coke_kg_per_t_crust);
        let coke_plan = if coke_kg > 0.0 {
            let plan = self.plan_item(at.road, at.region, COKE, coke_kg, pos)?;
            if plan.kg < coke_kg * (1.0 - 1e-9) {
                return Ok(Err(WorksReason::NoCoke));
            }
            Some(plan)
        } else {
            None
        };
        // The coal.
        let coal_kg =
            (rich_lead_t * s.coal_kg_per_t_cupelled * if state.cupel { 1.0 } else { 0.0 })
                + chain.as_ref().map_or(0.0, |c| c.coal_kg);
        let coal_draw = if coal_kg > 0.0 {
            let draw = self.fuel_take(KilnFuel::Coal, coal_kg, at.road, at.region, pos)?;
            if let super::kilns::FuelTake::Lots(d) = &draw
                && d.kg < coal_kg * (1.0 - 1e-9)
            {
                return Ok(Err(WorksReason::NoFuel));
            }
            Some(draw)
        } else {
            None
        };
        let freight = plan.freight
            + slime_plan
                .as_ref()
                .filter(|_| boil_on)
                .map_or(0.0, |p| p.freight)
            + acid_plan
                .as_ref()
                .filter(|_| boil_on)
                .map_or(0.0, |p| p.freight)
            + coal_draw.as_ref().map_or(0.0, |d| d.freight())
            + zinc.as_ref().map_or(0.0, |z| z.own.freight + z.freight)
            + coke_plan.as_ref().map_or(0.0, |p| p.freight);
        let freight_silver = charge_value(freight)?;
        let zinc_silver = zinc.as_ref().map_or(0, |z| z.price);
        if freight_silver.saturating_add(zinc_silver) > at.available {
            return Ok(Err(WorksReason::OperatingFunds));
        }

        // ---- The day is possible: leave the warehouse and run. ----
        let scale = if plan.kg > 0.0 { raw_kg / plan.kg } else { 0.0 };
        let raw_lot = if raw_kg > 0.0 {
            let parts: Vec<_> = plan.parts.iter().map(|(p, kg)| (*p, kg * scale)).collect();
            self.store_take_parts(LEAD_BULLION, &parts)?
        } else {
            None
        };
        let raw_actual_kg = raw_lot.as_ref().map_or(Ok(0.0), lot_kg)?;
        let silver_in_kg = raw_lot.as_ref().map_or(Ok(0.0), |l| element_kg(l, "Ag"))?;
        let extra_rich = if rich_extra_kg > 0.0 {
            self.store_take_even(RICH_LEAD, rich_extra_kg)?
        } else {
            None
        };
        let silver_in_kg = silver_in_kg
            + extra_rich
                .as_ref()
                .map_or(Ok(0.0), |l| element_kg(l, "Ag"))?;
        let mut zinc_own_kg = 0.0;
        let chain = match (&raw_lot, &zinc) {
            (Some(lot), Some(z)) => {
                let own = if z.own.kg > 0.0 {
                    self.store_take_parts(ZINC, &z.own.parts)?
                } else {
                    None
                };
                zinc_own_kg = own.as_ref().map_or(Ok(0.0), lot_kg)?;
                if let Some(bought) = &z.bought {
                    self.works_account.inputs.add_lot(bought)?;
                }
                let added = Self::parkes_zinc_lot(own, z.bought.as_ref())?
                    .ok_or_else(|| error("silver refinery zinc"))?;
                Some(
                    parkes_concentration(lot, &added, s)?
                        .ok_or_else(|| error("silver refinery Parkes charge"))?,
                )
            }
            (Some(lot), None) => Some(pattinson_chain(lot, &state, s)?),
            (None, _) => None,
        };
        self.works_account.inputs.add_elements(&BTreeMap::from([(
            "O".to_owned(),
            chain.as_ref().map_or(0.0, |c| c.air_o_mol),
        )]));
        let (steps_run, limit_step) = chain
            .as_ref()
            .map_or((0, None), |c| (c.steps_run, c.limit_step));
        let parkes_run = chain.as_ref().and_then(|c| {
            c.parkes.as_ref().map(|p| {
                (
                    ParkesRecord {
                        zinc_own_kg,
                        zinc_bought_kg: zinc.as_ref().map_or(0.0, |z| z.bought_kg),
                        zinc_silver,
                        zinc_per_lead: p.zinc_per_lead,
                        zinc_needed: p.zinc_needed,
                        silver_to_crust: p.silver_to_crust,
                        crust_kg: p.crust_kg,
                        zinc_recovered_kg: 0.0,
                        blue_powder_kg: 0.0,
                        coke_kg: 0.0,
                    },
                    p.zinc_back.clone(),
                    p.powder.clone(),
                    p.unmodelled.clone(),
                )
            })
        });
        let mut poor = chain.as_ref().and_then(|c| c.poor.clone());
        let mut skim = chain.as_ref().and_then(|c| c.skim.clone());
        let mut rich: Option<Lot> = chain.map(|c| c.rich).filter(|l| !l.components.is_empty());
        if let Some(extra) = extra_rich {
            rich = merge_opt(rich, extra)?;
        }
        let rich_kg = rich.as_ref().map_or(Ok(0.0), lot_kg)?;
        let rich_silver_fraction = rich.as_ref().map_or(Ok(0.0), silver_fraction_of)?;
        let poor_kg = poor.as_ref().map_or(Ok(0.0), lot_kg)?;
        let silver_in_poor_kg = poor.as_ref().map_or(Ok(0.0), |l| element_kg(l, "Ag"))?;
        let skimmings_kg = skim.as_ref().map_or(Ok(0.0), lot_kg)?;

        // The boil of the slime (acid from the warehouse or the depot, water from the river).
        let mut cleaned: Option<Lot> = None;
        let (mut slime_boiled_kg, mut acid_kg, mut blue_kg, mut cu_dissolved_kg) =
            (0.0, 0.0, 0.0, 0.0);
        if boil_on && let (Some(slime_plan), Some(acid_plan)) = (&slime_plan, &acid_plan) {
            let slime = self
                .store_take_parts(ANODE_SLIME, &slime_plan.parts)?
                .ok_or_else(|| error("silver refinery slime"))?;
            slime_boiled_kg = lot_kg(&slime)?;
            let stock = self.take_acid_draw(acid_plan)?;
            let acid_lot = acid_lot_from_stock(&stock)?;
            self.works_account.inputs.add_lot(&acid_lot)?;
            let (mut acid_mol, mut water_mol) = (0.0, 0.0);
            let mut rest = Vec::new();
            for c in &acid_lot.components {
                match c {
                    Component::Chemical { formula, mol, .. } if formula == "H2SO4" => {
                        acid_mol += *mol;
                    }
                    Component::Chemical { formula, mol, .. } if formula == "H2O" => {
                        water_mol += *mol;
                    }
                    other => rest.push(other.clone()),
                }
            }
            acid_kg = acid_mol * kg_per_mol("H2SO4")?;
            self.release_waste(
                works,
                "silver-refinery-acid-impurities",
                Lot::new(&acid_lot.material, &acid_lot.origin, rest),
                day,
            )?;
            // The river's water: drawn whole, the unused part returned.
            let liters = water_kg.ceil().max(1.0) as u64;
            let parcel = self.environment.extract_water(node, liters)?;
            self.works_account.inputs.add_stock(&parcel)?;
            let used_ug = ((water_kg * 1e9).round() as u128).min(parcel.water_mass().0);
            let mut back = parcel;
            let used = Stock::new([(Chemical::new("H2O", Phase::Liquid)?, Micrograms(used_ug))])?;
            super::super::subtract(&mut back, &used)?;
            self.emit_water(
                works,
                node,
                "silver-refinery-water-return",
                back,
                day,
                emissions,
            )?;
            water_mol += used_ug as f64 / 1e9 / kg_per_mol("H2O")?;
            let boil = core(boil_slime(&slime, acid_mol, water_mol, w, e))?;
            self.works_account
                .inputs
                .add_elements(&BTreeMap::from([("O".to_owned(), boil.air_o_mol)]));
            cu_dissolved_kg = boil.copper_dissolved_mol * kg_per_mol("Cu")?;
            blue_kg = lot_kg(&boil.bluestone)?;
            self.store_add_at(BLUESTONE, boil.bluestone, Some(pos))?;
            let liquor_kg = lot_kg(&boil.liquor)?;
            if liquor_kg > 0.0 {
                let liquor_stock = chemical_stock(&boil.liquor)?;
                self.works_account.emitted.add_stock(&liquor_stock)?;
                self.works_pending.push(PendingRelease {
                    works: works.id,
                    port: "silver-refinery-slime-liquor".into(),
                    position: pos,
                    stock: liquor_stock,
                });
            }
            cleaned = Some(boil.cleaned);
        }

        // The cupellation.
        let (mut bullion_kg, mut silver_bullion_kg, mut gold_bullion_kg) = (0.0, 0.0, 0.0);
        let (mut litharge_kg, mut hearth_kg, mut dross_kg, mut fume_kg) = (0.0, 0.0, 0.0, 0.0);
        let mut reduced_lead_kg = 0.0;
        let mut unmodelled: Vec<String> = Vec::new();
        let mut keep_rich = rich.clone();
        if state.cupel
            && let Some(charge) = &rich
            && element_kg(charge, "Pb")? > 0.0
        {
            keep_rich = None;
            let slime_lot = cleaned
                .take()
                .unwrap_or_else(|| Lot::new(SLIME_MATERIAL, "", Vec::new()));
            let r = core(cupel_with_slime(
                charge,
                &slime_lot,
                &CupelSettings {
                    hearth_k: state.hearth_k,
                    oxygen_ratio: state.oxygen_ratio,
                },
                v,
                e,
            ))?;
            self.works_account
                .inputs
                .add_elements(&BTreeMap::from([("O".to_owned(), r.air_o_mol)]));
            unmodelled = r.unmodelled.clone();
            bullion_kg = lot_kg(&r.alloy)?;
            silver_bullion_kg = element_kg(&r.alloy, "Ag")?;
            gold_bullion_kg = element_kg(&r.alloy, "Au")?;
            litharge_kg = lot_kg(&r.litharge)?;
            hearth_kg = lot_kg(&r.hearth)?;
            dross_kg = lot_kg(&r.dross)?;
            fume_kg = lot_kg(&r.fume)?;
            self.store_add_at(SILVER_BULLION, r.alloy, Some(pos))?;
            self.store_add_at(CUPEL_HEARTH_LEAD, r.hearth, Some(pos))?;
            self.release_lot(
                works.id,
                "silver-refinery-dross",
                ReleaseTo::Land,
                pos,
                r.dross,
                day,
            )?;
            self.release_lot(
                works.id,
                "silver-refinery-fume",
                ReleaseTo::Air,
                pos,
                r.fume,
                day,
            )?;
            // The litharge: reduced to lead with charcoal, or kept.
            let (kept, reduced) = if state.reduce_litharge {
                self.reduce_litharge_day(s, works, r.litharge, day, emissions, at.road, at.region)?
            } else {
                (Some(r.litharge), 0.0)
            };
            reduced_lead_kg = reduced;
            if let Some(lot) = kept {
                self.store_add_at(LITHARGE, lot, Some(pos))?;
            }
        }
        if let Some(lot) = cleaned {
            // Slime that was boiled but not cupelled cannot occur (the slime is wished only by a
            // cupelling works), kept for safety in the warehouse.
            self.store_add_at(ANODE_SLIME, lot, Some(pos))?;
        }
        if let Some(lot) = keep_rich.filter(|l| !l.components.is_empty()) {
            self.store_add_at(RICH_LEAD, lot, Some(pos))?;
        }
        if let Some(lot) = poor.take() {
            self.store_add_at(POOR_LEAD, lot, Some(pos))?;
        }
        if let Some(lot) = skim.take() {
            self.store_add_at(LEAD_SKIMMINGS, lot, Some(pos))?;
        }

        // The coal burns (flue gas to the air, ash to the land).
        let coal_burnt_kg = match &coal_draw {
            Some(draw) => {
                let coal = self
                    .take_fuel(draw)?
                    .ok_or_else(|| error("silver refinery coal"))?;
                self.burn_fuel(works, KilnFuel::Coal, &coal, day, emissions)?;
                lot_kg(&coal)?
            }
            None => 0.0,
        };

        // MET4: the coke burns, the recovered zinc and the blue powder go back to the store.
        let mut parkes_record = None;
        if let Some((mut done, zinc_back, powder, notes)) = parkes_run {
            if let Some(plan) = &coke_plan {
                let coke = self
                    .store_take_parts(COKE, &plan.parts)?
                    .ok_or_else(|| error("silver refinery coke"))?;
                done.coke_kg = lot_kg(&coke)?;
                let organic = lot_elements(&without_ash(&coke))?;
                let (flue, air) = combustion(&organic)?;
                self.works_account.inputs.add_elements(&air);
                self.emit_flue(works, "silver-refinery-coke-flue", flue, day, emissions)?;
                self.release_lot(
                    works.id,
                    "silver-refinery-coke-ash",
                    ReleaseTo::Land,
                    pos,
                    ash_of(&coke, "material.coke_ash"),
                    day,
                )?;
            }
            if !zinc_back.components.is_empty() {
                done.zinc_recovered_kg = lot_kg(&zinc_back)?;
                self.store_add_at(ZINC, zinc_back, Some(pos))?;
            }
            if !powder.components.is_empty() {
                done.blue_powder_kg = lot_kg(&powder)?;
                self.store_add_at(ZINC_BLUE_POWDER, powder, Some(pos))?;
            }
            unmodelled.extend(notes);
            parkes_record = Some(done);
        }

        let mut record = WorksRecord::empty(day);
        record.input_kg = raw_actual_kg;
        if let Some(p) = &parkes_record {
            for (item, kg) in [
                (ZINC, p.zinc_recovered_kg),
                (ZINC_BLUE_POWDER, p.blue_powder_kg),
            ] {
                if kg > 0.0 {
                    record.outputs_kg.insert(item.into(), kg);
                }
            }
        }
        let silver_back = silver_bullion_kg;
        for (item, kg) in [
            (SILVER_BULLION, bullion_kg),
            (LITHARGE, litharge_kg - reduced_lead_kg.min(litharge_kg)),
            (POOR_LEAD, poor_kg),
            (RICH_LEAD, if state.cupel { 0.0 } else { rich_kg }),
            (CUPEL_HEARTH_LEAD, hearth_kg),
            (LEAD_SKIMMINGS, skimmings_kg),
            (BLUESTONE, blue_kg),
        ] {
            if kg > 0.0 {
                record.outputs_kg.insert(item.into(), kg);
            }
        }
        record.silver_refinery = Some(SilverRefineryRecord {
            raw_kg: raw_actual_kg,
            silver_in_kg,
            steps_run,
            limit_step,
            poor_kg,
            silver_in_poor_kg,
            rich_kg,
            rich_silver_fraction,
            skimmings_kg,
            bullion_kg,
            silver_in_bullion_kg: silver_bullion_kg,
            gold_in_bullion_kg: gold_bullion_kg,
            litharge_kg,
            hearth_kg,
            reduced_lead_kg,
            slime_kg: slime_boiled_kg,
            acid_kg,
            bluestone_kg: blue_kg,
            copper_dissolved_kg: cu_dissolved_kg,
            dross_kg,
            fume_kg,
            coal_kg: coal_burnt_kg,
            person_days: needed,
            crew_days,
            silver_recovery: if silver_in_kg > 0.0 {
                silver_back / silver_in_kg
            } else {
                0.0
            },
            limit,
            unmodelled,
            parkes: parkes_record,
        });
        Ok(Ok((record, freight_silver)))
    }

    /// The day's concentration planned (nothing leaves the warehouse): the chain and, on the
    /// Parkes route, where its zinc comes from; or why the day cannot run.
    #[allow(clippy::type_complexity)]
    fn plan_concentration(
        &self,
        raw: Option<&Lot>,
        state: &SilverRefineryState,
        s: &SilverRefinerySettings,
        road: &mut Haul,
        region: &Region,
        pos: Position,
    ) -> Result<std::result::Result<(Option<Chain>, Option<ZincSupply>), WorksReason>> {
        let Some(lot) = raw else {
            return Ok(Ok((None, None)));
        };
        let Some(parkes) = &state.parkes else {
            return Ok(Ok((Some(pattinson_chain(lot, state, s)?), None)));
        };
        let lead_kg = element_kg(lot, "Pb")?;
        let supply = self.plan_parkes_zinc(lead_kg, parkes.zinc_per_lead, road, region, pos)?;
        let own = if supply.own.kg > 0.0 {
            self.dry_store_take(ZINC, supply.own.kg)?
        } else {
            None
        };
        let Some(zinc) = Self::parkes_zinc_lot(own, supply.bought.as_ref())? else {
            return Ok(Err(WorksReason::NoZinc));
        };
        Ok(match parkes_concentration(lot, &zinc, s)? {
            Some(chain) => Ok((Some(chain), Some(supply))),
            None => Err(WorksReason::ParkesSilverRange),
        })
    }

    /// Reduce a cupellation's litharge to lead with charcoal (the carbon of the charcoal reduces
    /// the PbO; the rest of the charcoal burns). Returns the litharge that was not reduced (the
    /// whole lot when there is no charcoal) and the kg of lead made, which join the lead bullion
    /// of the warehouse.
    #[allow(clippy::too_many_arguments)]
    fn reduce_litharge_day(
        &mut self,
        s: &SilverRefinerySettings,
        works: &Works,
        litharge: Lot,
        day: u64,
        emissions: &mut Vec<chemifacta_environment::Emission>,
        road: &mut Haul,
        region: &Region,
    ) -> Result<(Option<Lot>, f64)> {
        let e = elements()?;
        let pos = works.position;
        let a = Amounts::of_lot(&litharge).map_err(error)?;
        if a.pbo <= 0.0 || a.pbo.is_nan() {
            return Ok((Some(litharge), 0.0));
        }
        // The charcoal: its fixed carbon per kg, then the kg for the carbon the litharge needs.
        let Some(held) = self.works_store.get(CHARCOAL) else {
            return Ok((Some(litharge), 0.0));
        };
        let held_kg = lot_kg(held)?;
        let c_per_kg = lot_elements(&without_ash(held))?
            .get("C")
            .copied()
            .unwrap_or(0.0)
            / held_kg;
        if c_per_kg <= 0.0 || held_kg <= 0.0 {
            return Ok((Some(litharge), 0.0));
        }
        let need_c = 0.5 * a.pbo * s.reduction_carbon_ratio;
        let plan = self.plan_item(road, region, CHARCOAL, need_c / c_per_kg, pos)?;
        if plan.kg <= 0.0 {
            return Ok((Some(litharge), 0.0));
        }
        let charcoal = self
            .store_take_parts(CHARCOAL, &plan.parts)?
            .ok_or_else(|| error("silver refinery charcoal"))?;
        let organic = lot_elements(&without_ash(&charcoal))?;
        let carbon = organic.get("C").copied().unwrap_or(0.0);
        let fuel = Lot::new(
            "material.charcoal_carbon",
            "",
            vec![Component::Phase {
                species: chemifacta_core::metallurgy::thermo::Species::Carbon,
                mol: carbon,
            }],
        );
        let result = core(reduce_litharge(
            &litharge,
            &fuel,
            &ReduceSettings {
                furnace_k: s.reduction_furnace_k,
            },
            silver_values()?,
            lead_thermo()?,
            e,
        ))?;
        // The rest of the charcoal burns; its ash and the furnace residue go to land; the CO2.
        let mut rest = organic;
        rest.remove("C");
        let (flue, air) = combustion(&rest)?;
        self.works_account.inputs.add_elements(&air);
        self.emit_flue(works, "silver-refinery-charcoal-flue", flue, day, emissions)?;
        let co2 = BTreeMap::from([("CO2".to_string(), result.co2_mol)]);
        self.emit_flue(
            works,
            "silver-refinery-reduction-co2",
            kilns::gas_list(&co2)?,
            day,
            emissions,
        )?;
        self.release_lot(
            works.id,
            "silver-refinery-charcoal-ash",
            ReleaseTo::Land,
            pos,
            ash_of(&charcoal, "material.charcoal_ash"),
            day,
        )?;
        self.release_lot(
            works.id,
            "silver-refinery-reduction-residue",
            ReleaseTo::Land,
            pos,
            result.residue_lot("silver-refinery"),
            day,
        )?;
        let metal = result.metal_lot("silver-refinery");
        let lead_kg = element_kg(&metal, "Pb")?;
        self.store_add_at(LEAD_BULLION, metal, Some(pos))?;
        let _ = lots_elements;
        Ok((None, lead_kg))
    }
}

/// What one tonne of raw lead of `silver_g_per_t` makes in a day of the works with `state` (the
/// location comparison's reference day; the same chain and cupel as the works').
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SilverReference {
    pub steps_run: u32,
    pub poor_kg: f64,
    pub silver_in_poor_kg: f64,
    pub silver_in_bullion_kg: f64,
    pub litharge_kg: f64,
    pub hearth_kg: f64,
    pub skimmings_kg: f64,
    pub coal_kg: f64,
    pub person_days: f64,
}

pub fn silver_refinery_reference(
    silver_g_per_t: f64,
    state: &SilverRefineryState,
) -> Result<SilverReference> {
    state.validate()?;
    ensure(
        state.parkes.is_none(),
        "the silver comparison is of the Pattinson route",
    )?;
    ensure(
        silver_g_per_t.is_finite() && (0.0..=20_000.0).contains(&silver_g_per_t),
        "invalid silver content of the lead",
    )?;
    let e = elements()?;
    let settings = WorksSettings::bundled()?;
    let s = &settings.silver_refinery;
    let fraction = silver_g_per_t / 1.0e6;
    let raw = Amounts {
        pb: 1000.0 * (1.0 - fraction) / kg_per_mol("Pb")?,
        ag: 1000.0 * fraction / kg_per_mol("Ag")?,
        ..Amounts::default()
    }
    .lot("material.lead_bullion", "reference");
    let chain = pattinson_chain(&raw, state, s)?;
    let rich_lead_t = element_kg(&chain.rich, "Pb")? / 1000.0;
    let (mut bullion_ag, mut litharge, mut hearth) = (0.0, 0.0, 0.0);
    if state.cupel && rich_lead_t > 0.0 {
        let r = core(cupel_with_slime(
            &chain.rich,
            &Lot::new(SLIME_MATERIAL, "", Vec::new()),
            &CupelSettings {
                hearth_k: state.hearth_k,
                oxygen_ratio: state.oxygen_ratio,
            },
            silver_values()?,
            e,
        ))?;
        bullion_ag = element_kg(&r.alloy, "Ag")?;
        litharge = lot_kg(&r.litharge)?;
        hearth = lot_kg(&r.hearth)?;
    }
    let cupelled_t = if state.cupel { rich_lead_t } else { 0.0 };
    Ok(SilverReference {
        steps_run: chain.steps_run,
        poor_kg: chain.poor.as_ref().map_or(Ok(0.0), lot_kg)?,
        silver_in_poor_kg: chain
            .poor
            .as_ref()
            .map_or(Ok(0.0), |l| element_kg(l, "Ag"))?,
        silver_in_bullion_kg: bullion_ag,
        litharge_kg: litharge,
        hearth_kg: hearth,
        skimmings_kg: chain.skim.as_ref().map_or(Ok(0.0), lot_kg)?,
        coal_kg: cupelled_t * s.coal_kg_per_t_cupelled + chain.coal_kg,
        person_days: chain.work_days + cupelled_t / s.cupel_t_per_person_day,
    })
}

fn core<T>(r: std::result::Result<T, chemifacta_core::metallurgy::Error>) -> Result<T> {
    r.map_err(error)
}

const SLIME_MATERIAL: &str = "material.anode_slime";
