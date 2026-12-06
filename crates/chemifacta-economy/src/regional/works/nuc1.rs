//! NUC1d-2 (docs/process/NUC1d.md): the uranium works, the monazite works and
//! the radium room.
//!
//! Each working day a works takes its feed (the ore of the mines' lots, or the
//! radioactive residue of the warehouse for the radium room), runs it through
//! the flowsheet of `chemifacta_core::nuclear::works` with the reagents it buys
//! from the merchants, and puts the products in the warehouse: uranium yellow
//! (a colourant raw material), thorium nitrate solution (gas-mantle), a
//! rare-earth oxalate and a radium-barium chloride concentrate (luminous
//! paint). Nothing it makes goes further: no enrichment, no reprocessing.
//!
//! The solids that stay radioactive go to the residue item (the radium room's
//! feed), the solutions to the liquor item; the gas leaves by the stack (radon
//! as an inventory of the released lot, not as a dose). The lots keep their
//! nuclides and decay a day at a time (`decay_nuclide_lots`): decay changes the
//! elements, and the works' element account carries that as the elements that
//! come into being (inputs) and those that are gone (`decayed`).
//!
//! Doses: the external gamma dose of a worker a day is the dose rate of the
//! feed lot at the work distance for the hours of the settings, plus the
//! product's; the rolling year is kept and compared with a stated hypothetical
//! limit. It makes no illness. Radon is a concentration in the room's air from
//! the day's release and the air changes (the player's setting); no dose is
//! made from it.
//!
//! [simplification] A day's batch is instantaneous at the day's end; the step
//! times of the bench (hours) are carried in the record, not played. The lot is
//! a point source without shielding or self-absorption. The reagents are the
//! merchants' and carry the freight of the road from the city.

use super::*;
use chemifacta_core::nuclear::{
    DecayPropagator, NuclideTable,
    dose::{gamma_dose_rate_msv_per_h, radon_concentration_bq_per_m3},
    radiation::RadiationTable,
    radiochem::{RadioSettings, RadiochemError},
    works::{NucBatch, NucFlow, NucMake, Product, run},
};
use std::sync::{Arc, OnceLock};

/// The material of the mines' lots the works take.
pub const ORE_URANINITE: &str = "material.uraninite_ore";
pub const ORE_MONAZITE: &str = "material.monazite_sand";

/// The settings of the economy's side (data/economy/works.toml `[nuc1]`).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Nuc1Settings {
    /// Silver a kg of each merchants' chemical, by the formula of the step's reagent.
    pub reagent_silver_per_kg: BTreeMap<String, f64>,
    pub work: Nuc1Work,
    /// NUC1e: the buyers' standards of the products.
    pub spec: Nuc1Spec,
    /// NUC1e: the disposal of the radioactive stores.
    pub disposal: Nuc1Disposal,
}

/// NUC1e: what the buyers take [暫定: no source of the buyers' standards was read].
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Nuc1Spec {
    /// Uranium yellow: the uranium's share of the mass at least.
    pub uranium_yellow_u_mass_min: f64,
    /// Thorium nitrate: thorium over thorium and rare earths (mol) at least.
    pub thorium_th_share_min: f64,
    /// Rare-earth oxalate: thorium over thorium and rare earths (mol) at most.
    pub oxalate_th_share_max: f64,
    /// Radium chloride: the radium's share of the radium and barium (mol) at least.
    pub radium_share_min: f64,
}

/// NUC1e: the disposal of the radioactive residue and liquor [暫定].
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Nuc1Disposal {
    /// Silver a kg of the stores disposed (the carting, the evaporation of the
    /// liquor and the burying).
    pub silver_per_kg: f64,
    /// The distance the dose rate of a site is given at, m.
    pub site_distance_m: f64,
    /// The share of the radon the radium of a site makes that leaves the ground
    /// (the emanation of an uncovered heap) [暫定]; a record, not moved.
    pub emanation: f64,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Nuc1Work {
    pub feed_distance_m: f64,
    pub feed_hours: f64,
    pub product_distance_m: f64,
    pub product_hours: f64,
    pub shift_hours: f64,
    pub room_m3: f64,
    pub ventilation_per_hour: f64,
    pub ventilation_min_per_hour: f64,
    pub ventilation_max_per_hour: f64,
    pub annual_limit_msv: f64,
    pub year_days: u64,
    pub store_limit_kg: f64,
}

impl Nuc1Settings {
    pub(super) fn validate(&self) -> Result<()> {
        let w = &self.work;
        let positive = |x: f64| x.is_finite() && x > 0.0;
        ensure(
            !self.reagent_silver_per_kg.is_empty()
                && self
                    .reagent_silver_per_kg
                    .values()
                    .all(|p| p.is_finite() && *p >= 0.0)
                && w.feed_distance_m >= chemifacta_core::nuclear::dose::MIN_DISTANCE_M
                && w.product_distance_m >= chemifacta_core::nuclear::dose::MIN_DISTANCE_M
                && w.feed_hours >= 0.0
                && w.product_hours >= 0.0
                && positive(w.shift_hours)
                && positive(w.room_m3)
                && positive(w.ventilation_min_per_hour)
                && w.ventilation_min_per_hour <= w.ventilation_per_hour
                && w.ventilation_per_hour <= w.ventilation_max_per_hour
                && positive(w.annual_limit_msv)
                && (1..=3660).contains(&w.year_days)
                && positive(w.store_limit_kg)
                && self.spec.uranium_yellow_u_mass_min > 0.0
                && (0.0..=1.0).contains(&self.spec.thorium_th_share_min)
                && (0.0..=1.0).contains(&self.spec.oxalate_th_share_max)
                && (0.0..=1.0).contains(&self.spec.radium_share_min)
                && self.disposal.silver_per_kg.is_finite()
                && self.disposal.silver_per_kg >= 0.0
                && self.disposal.site_distance_m >= chemifacta_core::nuclear::dose::MIN_DISTANCE_M
                && (0.0..=1.0).contains(&self.disposal.emanation),
            "invalid NUC1 works settings",
        )
    }

    fn price(&self, formula: &str) -> Result<f64> {
        self.reagent_silver_per_kg
            .get(formula)
            .copied()
            .ok_or_else(|| error(format!("no price for the merchant's {formula}")))
    }
}

/// A NUC1d works' state: the room's air changes (the player's setting) and
/// the dose of a worker a day over the rolling year.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NucWorksState {
    pub ventilation_per_hour: f64,
    /// (day, mSv a worker) of the days kept; at most the year of the settings.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dose_days: Vec<(u64, f64)>,
}

impl NucWorksState {
    pub fn new(settings: &Nuc1Settings) -> Self {
        Self {
            ventilation_per_hour: settings.work.ventilation_per_hour,
            dose_days: Vec::new(),
        }
    }
}

/// What a NUC1d works made and what its workers got on its last working day.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NucRecord {
    /// The feed taken, kg.
    pub feed_kg: f64,
    /// The merchants' chemicals by formula, kg, and their silver.
    pub reagent_kg: BTreeMap<String, f64>,
    pub reagent_silver: u64,
    /// The solids to the residue store, the solutions to the liquor store and the gas
    /// to the stack, kg.
    pub residue_kg: f64,
    pub liquor_kg: f64,
    pub gas_kg: f64,
    /// The bench's working time of the steps, h (not played).
    pub step_hours: f64,
    /// External gamma dose rate of the feed at the work distance, mSv/h.
    pub feed_msv_per_h: f64,
    /// The dose of a worker today (feed and product), mSv; the rolling year's sum;
    /// whether it is above the stated hypothetical limit.
    pub dose_msv: f64,
    pub dose_year_msv: f64,
    pub over_limit: bool,
    /// Radon (Rn-222 and Rn-220) in the room's air from today's release, Bq/m3, and the
    /// air changes an hour it was computed with.
    pub radon_bq_per_m3: f64,
    pub ventilation_per_hour: f64,
}

struct Tables {
    nuclides: Arc<NuclideTable>,
    radiation: Arc<RadiationTable>,
    radio: Arc<RadioSettings>,
    flow: Arc<NucFlow>,
}

fn tables() -> Result<&'static Tables> {
    static T: OnceLock<std::result::Result<Tables, String>> = OnceLock::new();
    T.get_or_init(|| {
        let e = |x: &dyn std::fmt::Display| x.to_string();
        Ok(Tables {
            nuclides: NuclideTable::builtin().map_err(|x| e(&x))?,
            radiation: RadiationTable::builtin().map_err(|x| e(&x))?,
            radio: RadioSettings::builtin().map_err(|x| e(&x))?,
            flow: NucFlow::builtin().map_err(|x| e(&x))?,
        })
    })
    .as_ref()
    .map_err(|e| error(e.clone()))
}

fn day_propagator() -> Result<&'static DecayPropagator> {
    static P: OnceLock<std::result::Result<DecayPropagator, String>> = OnceLock::new();
    P.get_or_init(|| {
        let t = NuclideTable::builtin().map_err(|e| e.to_string())?;
        DecayPropagator::new(&t, 86_400.0).map_err(|e| e.to_string())
    })
    .as_ref()
    .map_err(|e| error(e.clone()))
}

fn make_of(kind: WorksKind) -> Result<NucMake> {
    match kind {
        WorksKind::UraniumWorks => Ok(NucMake::Uranium),
        WorksKind::MonaziteWorks => Ok(NucMake::Monazite),
        WorksKind::RadiumRoom => Ok(NucMake::Radium),
        _ => Err(error("not a NUC1d works")),
    }
}

/// The warehouse item a product is kept as.
pub fn product_item(p: Product) -> &'static str {
    match p {
        Product::UraniumYellow => URANIUM_YELLOW,
        Product::ThoriumNitrate => THORIUM_NITRATE,
        Product::RareEarthOxalate => RARE_EARTH_OXALATE,
        Product::RadiumChloride => RADIUM_CHLORIDE,
    }
}

fn kg_of(lot: &Lot) -> Result<f64> {
    lot_kg(lot)
}

impl RegionalIndustry {
    /// What the radioactive stores hold, kg.
    fn nuc1_store_kg(&self) -> Result<f64> {
        Ok(self.works_item_kg(RADIOACTIVE_RESIDUE)? + self.works_item_kg(RADIOACTIVE_LIQUOR)?)
    }

    pub(super) fn nuc1_works_ready(
        &self,
        works: &Works,
    ) -> Result<std::result::Result<(), WorksReason>> {
        let settings = &WorksSettings::bundled()?.nuc1;
        match works.kind {
            WorksKind::UraniumWorks => {
                if self.furnace_lots(ORE_URANINITE).is_empty() {
                    return Ok(Err(WorksReason::NoOre));
                }
            }
            WorksKind::MonaziteWorks => {
                if self.furnace_lots(ORE_MONAZITE).is_empty() {
                    return Ok(Err(WorksReason::NoOre));
                }
            }
            _ => {
                if self.works_item_kg(RADIOACTIVE_RESIDUE)? <= 0.0 {
                    return Ok(Err(WorksReason::NoRadioactiveResidue));
                }
                return Ok(Ok(()));
            }
        }
        if self.nuc1_store_kg()? >= settings.work.store_limit_kg {
            return Ok(Err(WorksReason::WasteFull));
        }
        Ok(Ok(()))
    }

    /// One working day of a uranium works, a monazite works or a radium room.
    pub(super) fn nuc1_day(
        &mut self,
        settings: &WorksSettings,
        works: &mut Works,
        day: u64,
        _emissions: &mut Vec<chemifacta_environment::Emission>,
        at: Today<'_>,
    ) -> Result<std::result::Result<(WorksRecord, u64), WorksReason>> {
        let make = make_of(works.kind)?;
        let t = tables()?;
        let e = elements()?;
        let nuc = &settings.nuc1;
        let pos = works.position;
        let rate_kg = works.grams_per_day as f64 / 1000.0;
        let item_feed_missing = match make {
            NucMake::Radium => WorksReason::NoRadioactiveResidue,
            _ => WorksReason::NoOre,
        };

        // The feed: a draw of the mines' lots, or a plan of the residue item.
        enum Feed {
            Ore(Box<Draw>),
            Residue(ItemPlan),
        }
        let (preview, feed_freight, feed) = match make {
            NucMake::Uranium | NucMake::Monazite => {
                let material = if make == NucMake::Uranium {
                    ORE_URANINITE
                } else {
                    ORE_MONAZITE
                };
                let draw = self.draw(material, rate_kg, at.road, at.region, pos)?;
                let Some(lot) = draw.lot.clone() else {
                    return Ok(Err(WorksReason::NoOre));
                };
                let freight = draw.freight(1.0);
                (lot, freight, Feed::Ore(Box::new(draw)))
            }
            NucMake::Radium => {
                let held = self.works_item_kg(RADIOACTIVE_RESIDUE)?;
                let plan = self.plan_item(
                    at.road,
                    at.region,
                    RADIOACTIVE_RESIDUE,
                    rate_kg.min(held),
                    pos,
                )?;
                let Some(lot) = self.dry_store_take(RADIOACTIVE_RESIDUE, plan.kg)? else {
                    return Ok(Err(item_feed_missing));
                };
                if plan.kg <= 0.0 {
                    return Ok(Err(item_feed_missing));
                }
                let freight = plan.freight;
                (lot, freight, Feed::Residue(plan))
            }
        };
        let batch = match run(make, &preview, &t.flow, &t.radio, &t.nuclides, e) {
            Ok(b) => b,
            Err(RadiochemError::Missing(_) | RadiochemError::Input(_)) => {
                return Ok(Err(item_feed_missing));
            }
            Err(err) => return Err(error(err.to_string())),
        };

        // The day's price: the merchants' chemicals and the freight of all.
        let mut reagent_silver = 0u64;
        let mut reagent_total_kg = 0.0;
        for (formula, kg) in &batch.reagent_kg {
            reagent_silver = reagent_silver
                .checked_add(charge_value(kg * nuc.price(formula)?)?)
                .ok_or_else(|| error("NUC1 reagent silver overflow"))?;
            reagent_total_kg += kg;
        }
        let mut freight = feed_freight;
        if reagent_total_kg > 0.0 {
            let city = at.road.city;
            let Some(rate) = at.road.per_kg(at.region, city, pos)? else {
                return Ok(Err(WorksReason::NoReagentRoad));
            };
            freight += reagent_total_kg * rate;
        }
        let freight_silver = charge_value(freight)?;
        if reagent_silver > at.available {
            return Ok(Err(WorksReason::NoReagentFunds));
        }
        if reagent_silver + freight_silver > at.available {
            return Ok(Err(WorksReason::OperatingFunds));
        }

        // Take the feed (the lot of the day is the one the warehouse gives).
        let taken = match &feed {
            Feed::Ore(draw) => {
                let lot = self
                    .take_draw(draw, 1.0)?
                    .ok_or_else(|| error("NUC1 works ore"))?;
                self.works_account.inputs.add_lot(&lot)?;
                lot
            }
            Feed::Residue(plan) => self
                .store_take_parts(RADIOACTIVE_RESIDUE, &plan.parts)?
                .ok_or_else(|| error("NUC1 works residue"))?,
        };
        let batch = run(make, &taken, &t.flow, &t.radio, &t.nuclides, e)
            .map_err(|err| error(err.to_string()))?;
        let feed_kg = kg_of(&taken)?;

        // The doses and the radon, from the lots before they are stored.
        let w = &nuc.work;
        let feed_rate = match taken.nuclides.as_deref() {
            Some(inv) => {
                gamma_dose_rate_msv_per_h(inv, &t.nuclides, &t.radiation, w.feed_distance_m)
                    .map_err(error)?
            }
            None => 0.0,
        };
        let mut product_rate = 0.0_f64;
        for (_, lot) in &batch.products {
            if let Some(inv) = lot.nuclides.as_deref() {
                product_rate = product_rate.max(
                    gamma_dose_rate_msv_per_h(inv, &t.nuclides, &t.radiation, w.product_distance_m)
                        .map_err(error)?,
                );
            }
        }
        let dose = feed_rate * w.feed_hours + product_rate * w.product_hours;
        let state = works
            .nuc
            .as_mut()
            .ok_or_else(|| error("NUC1 works without its state"))?;
        state.dose_days.retain(|(d, _)| *d + w.year_days > day);
        state.dose_days.push((day, dose));
        let year: f64 = state.dose_days.iter().map(|(_, d)| d).sum();
        let ventilation = state.ventilation_per_hour;
        let mut radon = 0.0;
        for id in ["Rn-222", "Rn-220"] {
            let atoms: f64 = batch
                .gases
                .iter()
                .filter_map(|l| l.nuclides.as_deref())
                .map(|inv| inv.amount(id))
                .sum::<f64>()
                * AVOGADRO;
            if atoms > 0.0 {
                let lambda = t
                    .nuclides
                    .get(id)
                    .map_err(error)?
                    .decay_constant()
                    .ok_or_else(|| error("radon is stable"))?;
                radon += radon_concentration_bq_per_m3(
                    atoms,
                    w.shift_hours * 3600.0,
                    lambda,
                    w.room_m3,
                    ventilation,
                )
                .map_err(error)?;
            }
        }

        // The account and the stores.
        for lot in &batch.charged {
            self.works_account.inputs.add_lot(lot)?;
        }
        let NucBatch {
            products,
            residues,
            liquors,
            gases,
            reagent_kg,
            seconds,
            ..
        } = batch;
        let mut record = WorksRecord::empty(day);
        record.input_kg = feed_kg;
        let (mut residue_kg, mut liquor_kg, mut gas_kg) = (0.0, 0.0, 0.0);
        for (product, lot) in products {
            let item = product_item(product);
            let kg = kg_of(&lot)?;
            if kg > 0.0 {
                *record.outputs_kg.entry(item.into()).or_default() += kg;
            }
            self.store_add_at(item, lot, Some(pos))?;
        }
        for lot in residues {
            residue_kg += kg_of(&lot)?;
            self.store_add_at(RADIOACTIVE_RESIDUE, lot, Some(pos))?;
        }
        for lot in liquors {
            liquor_kg += kg_of(&lot)?;
            self.store_add_at(RADIOACTIVE_LIQUOR, lot, Some(pos))?;
        }
        for lot in gases {
            gas_kg += kg_of(&lot)?;
            self.release_lot(works.id, "nuc1-stack", ReleaseTo::Air, pos, lot, day)?;
        }
        record.nuc = Some(NucRecord {
            feed_kg,
            reagent_kg,
            reagent_silver,
            residue_kg,
            liquor_kg,
            gas_kg,
            step_hours: seconds / 3600.0,
            feed_msv_per_h: feed_rate,
            dose_msv: dose,
            dose_year_msv: year,
            over_limit: year > w.annual_limit_msv,
            radon_bq_per_m3: radon,
            ventilation_per_hour: ventilation,
        });
        Ok(Ok((record, freight_silver)))
    }

    /// The player's setting of the room's air changes an hour, inside the
    /// settings' range; it counts from the next day.
    pub fn set_nuc_ventilation(&mut self, id: u64, per_hour: f64) -> Result<()> {
        let w = &WorksSettings::bundled()?.nuc1.work;
        if !(per_hour.is_finite()
            && per_hour >= w.ventilation_min_per_hour
            && per_hour <= w.ventilation_max_per_hour)
        {
            return Err(refusal(WorksRefusal::InvalidNucVentilation));
        }
        let works = self.works_mut(id)?;
        let state = works
            .nuc
            .as_mut()
            .ok_or_else(|| refusal(WorksRefusal::InvalidNucVentilation))?;
        state.ventilation_per_hour = per_hour;
        Ok(())
    }

    /// One day of decay of every lot that has nuclides (the warehouse and the
    /// released lots). The elements that come into being are inputs of the
    /// account and those that are gone are `decayed`.
    pub(super) fn decay_nuclide_lots(&mut self) -> Result<()> {
        let any = self.works_store.values().any(|l| l.nuclides.is_some())
            || self
                .works_released
                .values()
                .any(|r| r.lot.nuclides.is_some());
        if !any {
            return Ok(());
        }
        let t = tables()?;
        let p = day_propagator()?;
        let e = elements()?;
        let mut changes: Vec<BTreeMap<String, f64>> = Vec::new();
        for lot in self.works_store.values_mut() {
            if lot.nuclides.is_some() {
                changes.push(lot.decay(&t.nuclides, p, e).map_err(error)?);
            }
        }
        for r in self.works_released.values_mut() {
            if r.lot.nuclides.is_some() {
                changes.push(r.lot.decay(&t.nuclides, p, e).map_err(error)?);
            }
        }
        for change in changes {
            for (el, n) in change {
                if n > 0.0 {
                    self.works_account
                        .inputs
                        .add_elements(&BTreeMap::from([(el, n)]));
                } else if n < 0.0 {
                    self.works_account
                        .decayed
                        .add_elements(&BTreeMap::from([(el, -n)]));
                }
            }
        }
        Ok(())
    }
}

/// Avogadro constant, 1/mol (exact since 2019).
const AVOGADRO: f64 = 6.022_140_76e23;

/// NUC1e: where radioactive stores were put, from the state (nothing is saved
/// for it). The radon figure is the share of the radium's radon that would
/// leave an uncovered heap; the radon stays in the lot and is not moved to the
/// air (a later step).
#[derive(Debug, Clone, PartialEq)]
pub struct RadioactiveSite {
    pub position: Position,
    pub kg: f64,
    /// Bq of each nuclide with any activity.
    pub bq: BTreeMap<String, f64>,
    /// External gamma dose rate at the settings' distance, mSv/h.
    pub dose_msv_per_h: f64,
    /// Rn-222 that would leave the ground, Bq/s.
    pub radon_exhalation_bq_per_s: f64,
    /// Distance to the city's warehouse, m.
    pub warehouse_distance_m: f64,
    pub first_day: u64,
    pub last_day: u64,
}

fn mol_of_element(lot: &Lot, symbol: &str, e: &ElementTable) -> Result<f64> {
    Ok(lot
        .element_mol(e)
        .map_err(error)?
        .get(symbol)
        .copied()
        .unwrap_or(0.0))
}

fn mass_of_element(lot: &Lot, symbol: &str, e: &ElementTable) -> Result<f64> {
    let mol = mol_of_element(lot, symbol, e)?;
    Ok(mol
        * chemifacta_core::metallurgy::lot::species_molar_mass_formula(symbol, e).map_err(error)?)
}

impl RegionalIndustry {
    /// NUC1e: whether the stock of a product meets the buyers' standard, by
    /// its true composition.
    pub fn nuc1_stock_meets_spec(&self, item: &str) -> Result<bool> {
        let Some(lot) = self.works_store.get(item) else {
            return Ok(false);
        };
        let e = elements()?;
        let spec = &WorksSettings::bundled()?.nuc1.spec;
        let total = lot_kg(lot)?;
        if total <= 0.0 {
            return Ok(false);
        }
        let th = mol_of_element(lot, "Th", e)?;
        let re: f64 = ["Ce", "La", "Nd"]
            .iter()
            .map(|s| mol_of_element(lot, s, e))
            .sum::<Result<f64>>()?;
        match item {
            URANIUM_YELLOW => {
                Ok(mass_of_element(lot, "U", e)? / total >= spec.uranium_yellow_u_mass_min)
            }
            THORIUM_NITRATE => Ok(th > 0.0 && th / (th + re) >= spec.thorium_th_share_min),
            RARE_EARTH_OXALATE => Ok(re > 0.0 && th / (th + re) <= spec.oxalate_th_share_max),
            RADIUM_CHLORIDE => {
                let ra = mol_of_element(lot, "Ra", e)?;
                let ba = mol_of_element(lot, "Ba", e)?;
                Ok(ra > 0.0 && ra / (ra + ba) >= spec.radium_share_min)
            }
            _ => Err(error("not a NUC1e product")),
        }
    }

    /// The shipping inspection of a NUC1e ware: refused unless it meets the standard.
    pub fn inspect_nuc1_stock(&self, item: &str, empty: WorksRefusal) -> Result<()> {
        if self.works_item_kg(item)? <= 0.0 {
            return Err(refusal(empty));
        }
        if self.nuc1_stock_meets_spec(item)? {
            Ok(())
        } else {
            Err(refusal(WorksRefusal::OffSpecification))
        }
    }

    /// The kg a NUC1e ware is sold by: the lot's mass, but for the radium chloride
    /// the radium's own mass (the barium goes with it).
    pub fn nuc1_sale_kg(&self, item: &str) -> Result<f64> {
        if item == RADIUM_CHLORIDE {
            let Some(lot) = self.works_store.get(item) else {
                return Ok(0.0);
            };
            return mass_of_element(lot, "Ra", elements()?);
        }
        self.works_item_kg(item)
    }

    /// NUC1e 「放射性の残渣を処分する」: the warehouse's radioactive residue and
    /// liquor are put on the land at `at` (the water of the liquor boils off to
    /// the air; the salts and solids lie there with their nuclides and keep
    /// decaying). Nothing goes to a river. Returns the silver paid.
    pub fn dispose_radioactive_stores(
        &mut self,
        region: &Region,
        economy: &mut crate::Economy,
        ledger_region: crate::LedgerRegion,
        at: Position,
    ) -> Result<u64> {
        self.check_land(at)?;
        let held =
            self.works_item_kg(RADIOACTIVE_RESIDUE)? + self.works_item_kg(RADIOACTIVE_LIQUOR)?;
        if held <= 0.0 {
            return Err(refusal(WorksRefusal::NoRadioactiveStore));
        }
        let settings = &WorksSettings::bundled()?.nuc1;
        let cost = charge_value(held * settings.disposal.silver_per_kg)?;
        let mut next = self.clone();
        let mut account = economy.clone();
        if cost > 0 {
            account.expense_in(
                LedgerCategory::Disposal,
                cost,
                crate::saved::LEDGER_DISPOSAL,
                ledger_region,
            )?;
        }
        let day = next.day + 1;
        for (item, kind) in [
            (RADIOACTIVE_RESIDUE, "residue"),
            (RADIOACTIVE_LIQUOR, "liquor"),
        ] {
            let port = format!("disposal-radioactive-{kind}@{},{}", at.x_m, at.z_m);
            for (_place, lot) in next.split_by_place(item)? {
                let (water, solid) = split_water(lot);
                if let Some(w) = water {
                    next.release_lot(
                        0,
                        "disposal-radioactive-evaporation",
                        ReleaseTo::Air,
                        at,
                        w,
                        day,
                    )?;
                }
                next.release_lot(0, &port, ReleaseTo::Land, at, solid, day)?;
            }
        }
        next.validate(region)?;
        *self = next;
        *economy = account;
        Ok(cost)
    }

    /// NUC1e: the sites radioactive stores were put at, from the released lots.
    pub fn radioactive_sites(&self, region: &Region) -> Result<Vec<RadioactiveSite>> {
        let t = tables()?;
        let settings = &WorksSettings::bundled()?.nuc1.disposal;
        let warehouse = self.warehouse_node(region)?;
        let city = self
            .logistics
            .network()
            .nodes()
            .get(&warehouse)
            .map(|n| n.position)
            .ok_or_else(|| error("warehouse position"))?;
        // The residue and the liquor's solids are two lots of one place: one site.
        type Acc = (f64, chemifacta_core::nuclear::NuclideInventory, u64, u64);
        let mut places: BTreeMap<(u32, u32), Acc> = BTreeMap::new();
        for r in self.works_released.values() {
            if !r.port.starts_with("disposal-radioactive-") || r.release != ReleaseTo::Land {
                continue;
            }
            let Some(inv) = r.lot.nuclides.as_deref() else {
                continue;
            };
            let kg = lot_kg(&r.lot)?;
            let key = (r.position.x_m, r.position.z_m);
            match places.get_mut(&key) {
                Some(acc) => {
                    acc.0 += kg;
                    acc.1 = acc.1.merged(inv);
                    acc.2 = acc.2.min(r.first_day);
                    acc.3 = acc.3.max(r.last_day);
                }
                None => {
                    places.insert(key, (kg, inv.clone(), r.first_day, r.last_day));
                }
            }
        }
        let mut out = Vec::new();
        for ((x_m, z_m), (kg, inv, first_day, last_day)) in places {
            let mut bq = BTreeMap::new();
            for (id, _) in inv.iter() {
                let a = inv.activity_bq(&t.nuclides, id).map_err(error)?;
                if a > 0.0 {
                    bq.insert(id.to_owned(), a);
                }
            }
            let ra226 = bq.get("Ra-226").copied().unwrap_or(0.0);
            let dx = f64::from(x_m) - f64::from(city.x_m);
            let dz = f64::from(z_m) - f64::from(city.z_m);
            out.push(RadioactiveSite {
                position: Position { x_m, z_m },
                kg,
                bq,
                dose_msv_per_h: gamma_dose_rate_msv_per_h(
                    &inv,
                    &t.nuclides,
                    &t.radiation,
                    settings.site_distance_m,
                )
                .map_err(error)?,
                radon_exhalation_bq_per_s: settings.emanation * ra226,
                warehouse_distance_m: (dx * dx + dz * dz).sqrt(),
                first_day,
                last_day,
            });
        }
        Ok(out)
    }
}

/// The water of a lot (formula H2O) apart from the rest; the nuclides stay
/// with the rest.
fn split_water(lot: Lot) -> (Option<Lot>, Lot) {
    let (water, rest): (Vec<Component>, Vec<Component>) = lot
        .components
        .iter()
        .cloned()
        .partition(|c| matches!(c, Component::Chemical { formula, .. } if formula == "H2O"));
    if water.is_empty() || rest.is_empty() {
        return (None, lot);
    }
    let mut solid = lot.clone();
    solid.components = rest;
    for c in &mut solid.components {
        if let Component::Chemical { phase, .. } = c
            && phase == "aq"
        {
            *phase = "s".into();
        }
    }
    let mut w = Lot::new(&lot.material, &lot.origin, water);
    w.nuclides = None;
    (Some(w), solid)
}
