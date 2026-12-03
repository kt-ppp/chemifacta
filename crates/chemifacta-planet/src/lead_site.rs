//! MET3a-2 (docs/process/MET3a-2.md): the location comparisons of lead,
//! 「鉛（反射炉）」 and 「鉛（溶鉱炉）」. For every candidate point of the shown
//! region: the cost of one tonne of lead bullion from a works of the
//! comparison's size (10 t of galena ore a day): the galena from a surveyed
//! deposit of the shown region (the mine's day cost and the road freight to
//! the candidate); for the blast furnace also the iron ore flux and the
//! limestone from surveyed deposits and the coke from a surveyed, carbonized
//! coal (the cheapest delivered source of each); and the works' wages, upkeep
//! and capital. The sulfur dioxide and the dust that reach the air per tonne
//! are reported with the cost, not priced.
//!
//! Simplifications: ore, fluxes and coal are taken from the shown region
//! only; the ore's grade is the surveyed lead sulfide, so its silver (not
//! known to the player before an assay, and not paid for until MET3b) is not
//! counted; the bullion's mass is its lead. The slag, the water and the dust
//! cost nothing.
//!
//! MET3a-2.3: the reverberatory works burns the source's coal (46 % of the
//! ore, Hofman 1918 p. 92, `data/economy/works.toml`): the comparison takes it
//! from the cheapest delivered surveyed, analysed coal deposit of the shown
//! region (its mining cost and the road freight) and reports the carbon
//! dioxide and the ash the coal leaves per tonne with the cost, not priced. A
//! region with no surveyed coal cannot be estimated for it.
//!
//! MET3a-2.1: the blast furnace's fluxes are not fixed ratios. For each
//! combination of a surveyed galena deposit, iron ore deposit, limestone
//! deposit and carbonized coal, the iron ore and limestone per kg of ore are
//! the slag calculation's (`lead_smelt::flux_plan`) on the compositions the
//! surveys' sample analyses report (a deposit not analysed completely is not
//! used: nothing is calculated for it). A site whose reachable inputs give no
//! slag within the printed ranges has no estimate, with its reason. The
//! comparison charges the iron ore as the iron flux.
//!
//! MET3a-2.2: the pyrites cinder is the second iron flux of the comparison,
//! offered only where the player's own lead chamber (a pyrite-fired one that
//! keeps its cinder) already shows what its cinder is: the cinder comes from
//! the chamber's place, with the haul from there to the candidate, and its
//! price is the cheapest surveyed iron ore's price converted by the iron it
//! holds [provisional: the cinder is a by-product with no market]. Without a
//! lead chamber of one's own there is no cinder plan. (The works itself still
//! draws the cinder from the depot without a haul.)
use std::collections::BTreeMap;
use std::sync::OnceLock;

use chemifacta_core::metallurgy::{
    lead::{DUST_RECORD, LeadThermo, So2Equilibrium, reverberatory},
    lead_smelt::{FluxError, FluxPlan, SmeltValues, flux_plan},
    lot::{Component, Lot, species_molar_mass_formula},
    thermo::Species,
};
use chemifacta_economy::regional::{
    mine::analysed_ore_lot,
    works::{self, WorksKind, WorksSettings},
};
use chemifacta_logistics::NodeId;
use chemifacta_world::{DepositId, Position, Substance};

use crate::iron_site::{elements, grams, invalid, surveyed};
use crate::{PlanetError, RegionNumber, Result, World};

/// The comparison's plant size: galena ore a day [暫定].
pub const LEAD_ORE_GRAMS_PER_DAY: u64 = 10_000_000;
/// The notes printed with the comparisons: text keys; the coordinator's
/// wording is TODO (MET3a-3).
pub const NOTE_REVERBERATORY: &str = "location_study.lead_reverberatory.note";
pub const NOTE_BLAST_FURNACE: &str = "location_study.lead_blast_furnace.note";
/// MET3a-2.1: why a blast furnace site has no estimate (text keys; the
/// coordinator's wording is TODO): no ratio of the iron ore and the limestone
/// within reach of the site brings the slag into the printed ranges (入れられない),
/// or the surveyed ore, iron ore or limestone was not analysed completely.
/// MET3a-2.2: notes printed with an estimate whose iron flux is the cinder
/// (text keys; the coordinator's wording is TODO): the cinder's price is the
/// iron ore's by its iron [provisional]; the chamber's cinder is less than the
/// comparison plant would charge.
pub const NOTE_CINDER_PRICE: &str = "location_study.lead_blast_furnace.cinder_price_note";
pub const NOTE_CINDER_SUPPLY_SHORT: &str = "location_study.lead_blast_furnace.cinder_supply_short";
pub const REASON_FLUX_OUT_OF_REACH: &str = "location_study.lead_blast_furnace.flux_out_of_reach";
pub const REASON_FLUX_NOT_ANALYSED: &str = "location_study.lead_blast_furnace.flux_not_analysed";

/// Which works the comparison is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LeadWorks {
    Reverberatory,
    BlastFurnace,
}

impl LeadWorks {
    fn kind(self) -> WorksKind {
        match self {
            Self::Reverberatory => WorksKind::LeadReverberatoryWorks,
            Self::BlastFurnace => WorksKind::LeadBlastFurnaceWorks,
        }
    }
    fn note(self) -> &'static str {
        match self {
            Self::Reverberatory => NOTE_REVERBERATORY,
            Self::BlastFurnace => NOTE_BLAST_FURNACE,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LeadSource {
    pub region: RegionNumber,
    pub position: Position,
    pub deposit: DepositId,
}

/// MET3a-2.2: the iron flux of an estimate.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LeadIronFlux {
    /// Iron ore from a surveyed deposit (the reverberatory works has none).
    IronOre,
    /// The pyrites cinder of the player's lead chamber `factory` at `position`.
    Cinder { factory: u64, position: Position },
}

#[derive(Debug, Clone, PartialEq)]
pub struct LeadEstimate {
    /// Silver per tonne of bullion.
    pub total_cost_per_t: f64,
    /// `raw:ore`, `transport:ore`, (blast furnace) `raw:iron_ore`,
    /// `transport:iron_ore`, `raw:limestone`, `transport:limestone`,
    /// `raw:coke`, `transport:coke`, then `wages`, `upkeep`, `capital`, `power`.
    pub costs: BTreeMap<String, f64>,
    pub ore_kg_per_t: f64,
    pub iron_ore_kg_per_t: f64,
    /// MET3a-2.2: the cinder charged (iron flux `Cinder`), per tonne.
    pub cinder_kg_per_t: f64,
    pub limestone_kg_per_t: f64,
    pub coke_kg_per_t: f64,
    pub bullion_t_per_day: f64,
    /// Reaching the air per tonne of bullion (not priced).
    pub so2_kg_per_t: f64,
    pub dust_kg_per_t: f64,
    pub source: LeadSource,
    /// MET3a-2.2: which iron flux the estimate charges.
    pub iron_flux: LeadIronFlux,
    /// The cinder the chamber made on its last day, kg (0 when not on
    /// record or when the flux is iron ore).
    pub cinder_supply_kg_per_day: f64,
    /// MET3a-2.3: the reverberatory works' coal per tonne of bullion, the
    /// carbon dioxide and the ash it leaves (not priced), and where the coal
    /// is dug. The blast furnace's coke is `coke_kg_per_t`: zero here.
    pub coal_kg_per_t: f64,
    pub fuel_co2_kg_per_t: f64,
    pub fuel_ash_kg_per_t: f64,
    pub coal_source: Option<LeadSource>,
    /// Text keys of the notes of this estimate (`NOTE_CINDER_*`).
    pub notes: Vec<&'static str>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LeadSite {
    pub site: NodeId,
    pub position: Position,
    /// None: no surveyed galena (or flux or coke) reaches it by road, or the
    /// slag cannot be brought into the printed ranges (see `reason`).
    pub estimate: Option<LeadEstimate>,
    /// MET3a-2.1: the text key of why a blast furnace site cannot be
    /// estimated, when it is the slag (see `REASON_*`); None for a site
    /// without a road to its inputs.
    pub reason: Option<&'static str>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LeadComparison {
    pub works: LeadWorks,
    /// No surveyed galena in the shown region (or, for the blast furnace, no
    /// surveyed iron ore, limestone or carbonized coal).
    pub unestimated: bool,
    pub note: &'static str,
    /// Cheapest first, then by site; the sites without an estimate last.
    pub sites: Vec<LeadSite>,
}

fn thermo() -> Result<&'static LeadThermo> {
    static T: OnceLock<std::result::Result<LeadThermo, String>> = OnceLock::new();
    T.get_or_init(|| LeadThermo::builtin().map_err(|e| e.to_string()))
        .as_ref()
        .map_err(|e| PlanetError::Invalid(e.clone()))
}

fn so2_equilibrium() -> Result<&'static So2Equilibrium> {
    static S: OnceLock<std::result::Result<So2Equilibrium, String>> = OnceLock::new();
    S.get_or_init(|| So2Equilibrium::builtin().map_err(|e| e.to_string()))
        .as_ref()
        .map_err(|e| PlanetError::Invalid(e.clone()))
}

/// What the works makes of 1 kg of an ore of the surveyed grade: (lead
/// recovered, SO2, dust) per kg of ore, all kg.
struct Reference {
    lead: f64,
    so2: f64,
    dust: f64,
}

/// The reference day's values at a surveyed galena grade (ppm of the ore):
/// the reverberatory batch is run by the core model on a charge of that
/// grade; the blast furnace's by the operating values.
fn reference(
    works: LeadWorks,
    settings: &WorksSettings,
    values: &SmeltValues,
    grade_ppm: u64,
) -> Result<Reference> {
    let e = elements()?;
    let mass = |formula: &str| species_molar_mass_formula(formula, e).map_err(invalid);
    let (pbs_m, pb_m, s_m, so2_m) = (mass("PbS")?, mass("Pb")?, mass("S")?, mass("SO2")?);
    let g = grade_ppm as f64 / 1e6;
    let lead_in = g * pb_m / pbs_m;
    let sulfur_in = g * s_m / pbs_m;
    Ok(match works {
        LeadWorks::BlastFurnace => Reference {
            lead: lead_in * values.lead_to_bullion,
            so2: sulfur_in * values.sulfur_to_so2 * so2_m / s_m,
            dust: lead_in * values.lead_to_dust_matte + sulfur_in * values.sulfur_to_dust_matte,
        },
        LeadWorks::Reverberatory => {
            let kg = 1000.0;
            let lot = Lot::new(
                works::ORE_GALENA,
                "lead-site-reference",
                vec![
                    Component::Chemical {
                        record: "substance.galena".into(),
                        formula: "PbS".into(),
                        phase: "s".into(),
                        mol: g * kg / pbs_m,
                    },
                    Component::Phase {
                        species: Species::Quartz,
                        mol: (1.0 - g) * kg / mass("SiO2")?,
                    },
                ],
            );
            let r = reverberatory(
                &lot,
                &settings.lead_reverberatory.reverb(),
                thermo()?,
                so2_equilibrium()?,
                e,
            )
            .map_err(invalid)?;
            let s_out = (-r.atmosphere_exchange_mol.get("S").copied().unwrap_or(0.0)).max(0.0);
            Reference {
                lead: lead_in * r.lead_recovery,
                so2: s_out * so2_m / kg,
                dust: r
                    .dust
                    .lot(DUST_RECORD, "lead-site-reference")
                    .mass_kg(e)
                    .map_err(invalid)?
                    / kg,
            }
        }
    })
}

/// A surveyed deposit and the freight rates from it to every candidate.
struct Source {
    deposit: DepositId,
    /// Per candidate: (silver per kg of road, ...) or None without a road.
    freight: Vec<Option<(f64, f64)>>,
}

/// One combination of inputs of a blast furnace: the slag calculation's
/// result for it and the cost of each input at its source per tonne of ore.
struct Combo {
    galena: usize,
    iron: IronChoice,
    lime: usize,
    coal: usize,
    plan: std::result::Result<FluxPlan, FluxError>,
    /// The cinder's price at its place per kg (the iron ore's by the iron
    /// held), for a cinder combination whose plan was made.
    cinder_at: f64,
}

/// The iron flux of a combination: a surveyed iron ore deposit (index into
/// the iron sources) or a lead chamber's cinder (index into the cinders).
#[derive(Clone, Copy)]
enum IronChoice {
    Ore(usize),
    Cinder(usize),
}

/// A lead chamber's cinder as a source of the comparison.
struct CinderPlace {
    source: chemifacta_economy::regional::CinderSource,
    freight: Vec<Option<(f64, f64)>>,
}

impl World {
    /// MET3a-2: the lead location comparison of region `number` for `works`.
    pub fn compare_lead_sites(
        &self,
        number: RegionNumber,
        works: LeadWorks,
    ) -> Result<LeadComparison> {
        let settings = WorksSettings::bundled().map_err(invalid)?;
        let values = SmeltValues::bundled().map_err(invalid)?;
        let shown = self.region(number)?;
        let region = shown.region();
        let economy = self.economy();
        let candidates = shown.industry().site_candidates(region)?;
        let pick = |substance: Substance| -> Vec<(DepositId, u64, Position)> {
            region
                .truth()
                .deposits()
                .iter()
                .filter_map(|d| surveyed(region, d.id, substance).map(|(ppm, at)| (d.id, ppm, at)))
                .collect()
        };
        let galena = pick(Substance::Galena);
        let blast = works == LeadWorks::BlastFurnace;
        let iron_ores = if blast {
            pick(Substance::Fe2O3)
        } else {
            vec![]
        };
        let limestones = if blast {
            pick(Substance::CaCO3)
        } else {
            vec![]
        };
        // Coke: a coal whose pilot sample has been carbonized anywhere; its
        // composition is the ovens' estimate for that coal.
        let mut carbonized = std::collections::BTreeSet::new();
        for s in self.regions().values() {
            carbonized.extend(s.industry().carbonized().iter().cloned());
        }
        let mut coals = Vec::new();
        if blast {
            for d in region.truth().deposits() {
                if let Some((_, at)) = surveyed(region, d.id, Substance::C)
                    && let Some((coke_lot, dug, charged, sample)) =
                        works::coke_estimate(region, d.id).map_err(invalid)?
                    && carbonized.contains(&format!("coal:{sample}"))
                {
                    coals.push((d.id, dug, charged, at, coke_lot));
                }
            }
        }
        // MET3a-2.3: the reverberatory works' coal: surveyed, analysed coal
        // deposits (their carbon and ash per kg of the analysed coal).
        let mut burning_coals: Vec<(DepositId, Position, f64, f64)> = Vec::new();
        if !blast {
            let e = elements()?;
            let co2_kg = species_molar_mass_formula("CO2", e).map_err(invalid)?;
            for d in region.truth().deposits() {
                if let Some((_, at)) = surveyed(region, d.id, Substance::C)
                    && let Some(a) = region.coal_analysis(d.id, e).map_err(invalid)?
                {
                    let reported = a.carbon + a.hydrogen + a.oxygen + a.nitrogen + a.sulfur + a.ash;
                    if reported > 0.0 {
                        // Carbon per kg (the analysis's fraction / 12.011 g
                        // per mol is the CO2 mol) and the ash fraction.
                        let c_mol = a.carbon
                            / reported
                            / species_molar_mass_formula("C", e).map_err(invalid)?;
                        burning_coals.push((d.id, at, c_mol * co2_kg, a.ash / reported));
                    }
                }
            }
        }
        let unestimated = galena.is_empty()
            || (blast && (iron_ores.is_empty() || limestones.is_empty() || coals.is_empty()))
            || (!blast && burning_coals.is_empty());
        let ore_day_kg = LEAD_ORE_GRAMS_PER_DAY as f64 / 1000.0;
        let day_cost = works::works_day_cost(economy, works.kind(), LEAD_ORE_GRAMS_PER_DAY, false)
            .map_err(invalid)?;
        let mut road = shown.industry().haul(region)?;
        let positions: Vec<Position> = candidates.iter().map(|c| c.1).collect();
        let mut rates_to = |at: Position| -> Result<Vec<Option<(f64, f64)>>> {
            Ok(road.rates_from(region, at, &positions)?)
        };
        let mut source = |list: &[(DepositId, u64, Position)]| -> Result<Vec<Source>> {
            let mut out = Vec::new();
            for (deposit, _, at) in list {
                out.push(Source {
                    deposit: *deposit,
                    freight: rates_to(*at)?,
                });
            }
            Ok(out)
        };
        let galena_src = source(&galena)?;
        let iron_src = source(&iron_ores)?;
        let lime_src = source(&limestones)?;
        // MET3a-2.2: the cinder of the player's own lead chambers (the shown
        // region's), only for the blast furnace and only where a surveyed iron
        // ore gives the price it is converted from.
        let mut cinders: Vec<CinderPlace> = Vec::new();
        if blast && !iron_ores.is_empty() {
            for c in shown.industry().cinder_sources().map_err(invalid)? {
                let freight = rates_to(c.position)?;
                cinders.push(CinderPlace { source: c, freight });
            }
        }
        let mut coal_freight = Vec::new();
        for (_, _, _, at, _) in &coals {
            coal_freight.push(rates_to(*at)?);
        }
        let mut burning_freight = Vec::new();
        for (_, at, _, _) in &burning_coals {
            burning_freight.push(rates_to(*at)?);
        }
        let coal_ratio = settings.lead_reverberatory.coal_kg_per_kg_ore;
        let mine = |deposit: DepositId, kg: f64| -> Result<f64> {
            Ok(shown
                .industry()
                .mine_day_cost(region, economy, deposit, grams(kg))
                .map_err(invalid)?
                .total()
                / kg)
        };
        // The compositions as analysed (None: not analysed completely).
        let analysed = |list: &[Source]| -> Result<Vec<Option<Lot>>> {
            list.iter()
                .map(|s| analysed_ore_lot(region, s.deposit).map_err(invalid))
                .collect()
        };
        let galena_lot = analysed(&galena_src)?;
        let iron_lot = analysed(&iron_src)?;
        let lime_lot = analysed(&lime_src)?;
        let e = elements()?;
        // Iron per kg of iron(III) oxide, and of the surveyed iron ores
        // and cinders (MET3a-2.2: the conversion of the cinder's price).
        let fe_kg = species_molar_mass_formula("Fe", e).map_err(invalid)?;
        let fe_per_oxide = 2.0 * fe_kg / species_molar_mass_formula("Fe2O3", e).map_err(invalid)?;
        let mut irons: Vec<(IronChoice, Option<&Lot>)> = iron_lot
            .iter()
            .enumerate()
            .map(|(i, l)| (IronChoice::Ore(i), l.as_ref()))
            .collect();
        irons.extend(
            cinders
                .iter()
                .enumerate()
                .map(|(i, c)| (IronChoice::Cinder(i), Some(&c.source.lot))),
        );
        // The slag calculation for every combination of inputs (it does not
        // depend on the site).
        let mut combos: Vec<Combo> = Vec::new();
        if blast {
            for (gi, g) in galena_lot.iter().enumerate() {
                for (iron, i) in &irons {
                    for (li, l) in lime_lot.iter().enumerate() {
                        for (ki, k) in coals.iter().enumerate() {
                            let plan =
                                flux_plan(g.as_ref(), *i, l.as_ref(), Some(&k.4), &values, e);
                            // The cinder's price at its place: the cheapest
                            // surveyed iron ore's mining cost per kg, by the
                            // iron the cinder holds [provisional].
                            let mut cinder_at = 0.0;
                            if let (IronChoice::Cinder(ci), Ok(p)) = (iron, &plan) {
                                let lot = &cinders[*ci].source.lot;
                                let fe_cinder = lot
                                    .element_mol(e)
                                    .map_err(invalid)?
                                    .get("Fe")
                                    .copied()
                                    .unwrap_or(0.0)
                                    * fe_kg
                                    / lot.mass_kg(e).map_err(invalid)?;
                                let cinder_day = ore_day_kg * p.iron_flux_kg_per_kg_ore;
                                let mut cheapest: Option<f64> = None;
                                for (deposit, ppm, _) in &iron_ores {
                                    let fe_ore = *ppm as f64 / 1e6 * fe_per_oxide;
                                    if fe_ore <= 0.0 || fe_cinder <= 0.0 || cinder_day <= 0.0 {
                                        continue;
                                    }
                                    let ratio = fe_cinder / fe_ore;
                                    let price = mine(*deposit, cinder_day * ratio)? * ratio;
                                    cheapest = Some(cheapest.map_or(price, |c: f64| c.min(price)));
                                }
                                cinder_at = cheapest.unwrap_or(0.0);
                            }
                            combos.push(Combo {
                                galena: gi,
                                iron: *iron,
                                lime: li,
                                coal: ki,
                                plan,
                                cinder_at,
                            });
                        }
                    }
                }
            }
        }
        // What of the sources' costs does not depend on the site.
        let mut sites = Vec::with_capacity(candidates.len());
        for (ci, (site, position)) in candidates.iter().enumerate() {
            let mut best: Option<LeadEstimate> = None;
            let mut reason: Option<&'static str> = None;
            if !unestimated {
                if blast {
                    let mut out_of_reach = false;
                    let mut not_analysed = false;
                    for c in &combos {
                        let iron_freight = match c.iron {
                            IronChoice::Ore(i) => iron_src[i].freight[ci],
                            IronChoice::Cinder(i) => cinders[i].freight[ci],
                        };
                        let (Some((ore_road, _)), Some((iron_road, _)), Some((lime_road, _))) = (
                            galena_src[c.galena].freight[ci],
                            iron_freight,
                            lime_src[c.lime].freight[ci],
                        ) else {
                            continue;
                        };
                        let Some((coke_road, _)) = coal_freight[c.coal][ci] else {
                            continue;
                        };
                        let plan = match &c.plan {
                            Ok(plan) => plan,
                            Err(FluxError::OutOfReach(_)) => {
                                out_of_reach = true;
                                continue;
                            }
                            Err(FluxError::NotAnalysed(_)) => {
                                not_analysed = true;
                                continue;
                            }
                            Err(FluxError::Model(_)) => continue,
                        };
                        let (deposit, ppm, at) = &galena[c.galena];
                        let r = reference(works, settings, &values, *ppm)?;
                        if r.lead <= 0.0 {
                            continue;
                        }
                        let ore_kg_per_t = 1000.0 / r.lead;
                        let bullion_t_per_day = r.lead * ore_day_kg / 1000.0;
                        let per_t = |silver_per_day: f64| silver_per_day / bullion_t_per_day;
                        let iron_kg = ore_kg_per_t * plan.iron_flux_kg_per_kg_ore;
                        let lime_kg = ore_kg_per_t * plan.limestone_kg_per_kg_ore;
                        let coke_kg_per_t = ore_kg_per_t * plan.coke_kg_per_kg_ore;
                        let mut costs = BTreeMap::new();
                        costs.insert(
                            "raw:ore".to_owned(),
                            ore_kg_per_t * mine(*deposit, ore_day_kg)?,
                        );
                        costs.insert("transport:ore".to_owned(), ore_kg_per_t * ore_road);
                        let iron_day = ore_day_kg * plan.iron_flux_kg_per_kg_ore;
                        let lime_day = ore_day_kg * plan.limestone_kg_per_kg_ore;
                        // A flux of ratio 0 is not bought.
                        let iron_at = match c.iron {
                            IronChoice::Ore(i) if iron_day > 0.0 => {
                                mine(iron_src[i].deposit, iron_day)?
                            }
                            IronChoice::Cinder(_) => c.cinder_at,
                            IronChoice::Ore(_) => 0.0,
                        };
                        let lime_at = if lime_day > 0.0 {
                            mine(lime_src[c.lime].deposit, lime_day)?
                        } else {
                            0.0
                        };
                        let (_, dug, charged, _, _) = &coals[c.coal];
                        let coke_day = ore_day_kg * plan.coke_kg_per_kg_ore;
                        let coke_at = (mine(coals[c.coal].0, coke_day * dug)? * dug
                            + works::works_day_cost(
                                economy,
                                WorksKind::CokeOvens,
                                grams(coke_day * charged),
                                false,
                            )
                            .map_err(invalid)?
                            .total()
                                / coke_day)
                            .max(0.0);
                        let flux_key = match c.iron {
                            IronChoice::Ore(_) => "iron_ore",
                            IronChoice::Cinder(_) => "cinder",
                        };
                        costs.insert(format!("raw:{flux_key}"), iron_kg * iron_at);
                        costs.insert(format!("transport:{flux_key}"), iron_kg * iron_road);
                        costs.insert("raw:limestone".to_owned(), lime_kg * lime_at);
                        costs.insert("transport:limestone".to_owned(), lime_kg * lime_road);
                        costs.insert("raw:coke".to_owned(), coke_kg_per_t * coke_at);
                        costs.insert("transport:coke".to_owned(), coke_kg_per_t * coke_road);
                        costs.insert("wages".to_owned(), per_t(day_cost.wages));
                        costs.insert("upkeep".to_owned(), per_t(day_cost.upkeep));
                        costs.insert("capital".to_owned(), per_t(day_cost.capital));
                        costs.insert("power".to_owned(), per_t(day_cost.power));
                        let total_cost_per_t = costs.values().sum();
                        let estimate = LeadEstimate {
                            total_cost_per_t,
                            costs,
                            ore_kg_per_t,
                            iron_ore_kg_per_t: match c.iron {
                                IronChoice::Ore(_) => iron_kg,
                                IronChoice::Cinder(_) => 0.0,
                            },
                            cinder_kg_per_t: match c.iron {
                                IronChoice::Ore(_) => 0.0,
                                IronChoice::Cinder(_) => iron_kg,
                            },
                            limestone_kg_per_t: lime_kg,
                            coke_kg_per_t,
                            bullion_t_per_day,
                            so2_kg_per_t: ore_kg_per_t * r.so2,
                            dust_kg_per_t: ore_kg_per_t * r.dust,
                            source: LeadSource {
                                region: number,
                                position: *at,
                                deposit: *deposit,
                            },
                            iron_flux: match c.iron {
                                IronChoice::Ore(_) => LeadIronFlux::IronOre,
                                IronChoice::Cinder(i) => LeadIronFlux::Cinder {
                                    factory: cinders[i].source.factory,
                                    position: cinders[i].source.position,
                                },
                            },
                            cinder_supply_kg_per_day: match c.iron {
                                IronChoice::Ore(_) => 0.0,
                                IronChoice::Cinder(i) => cinders[i].source.kg_per_day,
                            },
                            coal_kg_per_t: 0.0,
                            fuel_co2_kg_per_t: 0.0,
                            fuel_ash_kg_per_t: 0.0,
                            coal_source: None,
                            notes: match c.iron {
                                IronChoice::Ore(_) => Vec::new(),
                                IronChoice::Cinder(i) => {
                                    let mut notes = vec![NOTE_CINDER_PRICE];
                                    if cinders[i].source.kg_per_day < iron_day {
                                        notes.push(NOTE_CINDER_SUPPLY_SHORT);
                                    }
                                    notes
                                }
                            },
                        };
                        if best
                            .as_ref()
                            .is_none_or(|b| estimate.total_cost_per_t < b.total_cost_per_t)
                        {
                            best = Some(estimate);
                        }
                    }
                    if best.is_none() {
                        // No combination of inputs reachable from the site
                        // gives a slag within the printed ranges: say so
                        // (a site without a road says nothing).
                        reason = if out_of_reach {
                            Some(REASON_FLUX_OUT_OF_REACH)
                        } else if not_analysed {
                            Some(REASON_FLUX_NOT_ANALYSED)
                        } else {
                            None
                        };
                    }
                } else {
                    for (di, (deposit, ppm, at)) in galena.iter().enumerate() {
                        let Some((ore_road, _)) = galena_src[di].freight[ci] else {
                            continue;
                        };
                        let r = reference(works, settings, &values, *ppm)?;
                        if r.lead <= 0.0 {
                            continue;
                        }
                        let ore_kg_per_t = 1000.0 / r.lead;
                        let bullion_t_per_day = r.lead * ore_day_kg / 1000.0;
                        let per_t = |silver_per_day: f64| silver_per_day / bullion_t_per_day;
                        let mut costs = BTreeMap::new();
                        costs.insert(
                            "raw:ore".to_owned(),
                            ore_kg_per_t * mine(*deposit, ore_day_kg)?,
                        );
                        costs.insert("transport:ore".to_owned(), ore_kg_per_t * ore_road);
                        // MET3a-2.3: the coal, the cheapest delivered one.
                        let coal_kg_per_t = ore_kg_per_t * coal_ratio;
                        let coal_day = ore_day_kg * coal_ratio;
                        let mut coal_best: Option<(f64, f64, f64, usize)> = None;
                        for (ki, (coal_deposit, _, _, _)) in burning_coals.iter().enumerate() {
                            let Some((coal_road, _)) = burning_freight[ki][ci] else {
                                continue;
                            };
                            let raw = coal_kg_per_t * mine(*coal_deposit, coal_day)?;
                            let haul = coal_kg_per_t * coal_road;
                            if coal_best.is_none_or(|(r0, h0, _, _)| raw + haul < r0 + h0) {
                                coal_best = Some((raw, haul, 0.0, ki));
                            }
                        }
                        let Some((coal_raw, coal_haul, _, coal_i)) = coal_best else {
                            continue;
                        };
                        costs.insert("raw:coal".to_owned(), coal_raw);
                        costs.insert("transport:coal".to_owned(), coal_haul);
                        costs.insert("wages".to_owned(), per_t(day_cost.wages));
                        costs.insert("upkeep".to_owned(), per_t(day_cost.upkeep));
                        costs.insert("capital".to_owned(), per_t(day_cost.capital));
                        costs.insert("power".to_owned(), per_t(day_cost.power));
                        let total_cost_per_t = costs.values().sum();
                        let estimate = LeadEstimate {
                            total_cost_per_t,
                            costs,
                            ore_kg_per_t,
                            iron_ore_kg_per_t: 0.0,
                            cinder_kg_per_t: 0.0,
                            limestone_kg_per_t: 0.0,
                            coke_kg_per_t: 0.0,
                            bullion_t_per_day,
                            so2_kg_per_t: ore_kg_per_t * r.so2,
                            dust_kg_per_t: ore_kg_per_t * r.dust,
                            source: LeadSource {
                                region: number,
                                position: *at,
                                deposit: *deposit,
                            },
                            iron_flux: LeadIronFlux::IronOre,
                            cinder_supply_kg_per_day: 0.0,
                            coal_kg_per_t,
                            fuel_co2_kg_per_t: coal_kg_per_t * burning_coals[coal_i].2,
                            fuel_ash_kg_per_t: coal_kg_per_t * burning_coals[coal_i].3,
                            coal_source: Some(LeadSource {
                                region: number,
                                position: burning_coals[coal_i].1,
                                deposit: burning_coals[coal_i].0,
                            }),
                            notes: Vec::new(),
                        };
                        if best
                            .as_ref()
                            .is_none_or(|b| estimate.total_cost_per_t < b.total_cost_per_t)
                        {
                            best = Some(estimate);
                        }
                    }
                }
            }
            sites.push(LeadSite {
                site: *site,
                position: *position,
                estimate: best,
                reason,
            });
        }
        sites.sort_by(|a, b| match (&a.estimate, &b.estimate) {
            (Some(x), Some(y)) => x
                .total_cost_per_t
                .total_cmp(&y.total_cost_per_t)
                .then(a.site.cmp(&b.site)),
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => a.site.cmp(&b.site),
        });
        Ok(LeadComparison {
            works,
            unestimated,
            note: works.note(),
            sites,
        })
    }
}
