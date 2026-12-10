//! MET6 (docs/process/MET6.md): the silver patio works: the amalgamation of silver ore in heaps
//! (tortas) with salt, blue vitriol and quicksilver, washed and distilled.
//!
//! Each working day it takes the day's silver ore from the warehouse's mine lots and makes a new
//! heap of it with the salt and the blue vitriol of the merchants and the quicksilver of the
//! warehouse (the merchants' for what lacks). The heap is worked for the days it is set to; on
//! the day it is done it is washed (`chemifacta_core::metallurgy::amalgam::patio`) and the
//! amalgam is distilled in the retort. The silver goes to the warehouse's silver bullion and
//! the quicksilver of the washing and of the retort to the warehouse's mercury; the tailings
//! (calomel, black sulfide and floured quicksilver among them) go to the land and the vapour of
//! the retort into the air, both as mercury in the works' releases. The heaps in work are held
//! in the works' state and counted by the works' element account.
//!
//! The temperature of the heaps is a setting of the data (no weather yet) [simplification]; the
//! coal of the retort is a provisional figure, not a heat balance.

use super::*;
use chemifacta_core::metallurgy::amalgam::{
    self, AmalgamValues, DistilSettings, PatioAmounts, PatioSettings,
};
use std::sync::OnceLock;

/// A rest of a purchase too small to move, kg.
const TRACE_KG: f64 = 1e-9;
/// Origin names of the merchants' lots.
const MERCHANT: &str = "merchant";

/// data/economy/works.toml `[silver_patio]`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SilverPatioSettings {
    pub days: u64,
    pub temperature_k: f64,
    pub salt_share: f64,
    pub vitriol_share: f64,
    pub mercury_per_silver: f64,
    pub retort_k: f64,
    pub coal_kg_per_kg_amalgam: f64,
    pub salt_silver_per_kg: f64,
    pub vitriol_silver_per_kg: f64,
    pub quicksilver_silver_per_kg: f64,
}

fn values() -> Result<&'static AmalgamValues> {
    static V: OnceLock<std::result::Result<AmalgamValues, String>> = OnceLock::new();
    V.get_or_init(|| AmalgamValues::bundled().map_err(|e| e.to_string()))
        .as_ref()
        .map_err(|e| error(e.clone()))
}

fn kg_per_mol(formula: &str) -> Result<f64> {
    chemifacta_core::metallurgy::lot::species_molar_mass_formula(formula, elements()?)
        .map_err(error)
}

impl SilverPatioSettings {
    pub(super) fn validate(&self) -> Result<()> {
        SilverPatioInput {
            days: self.days,
            salt_share: self.salt_share,
            vitriol_share: self.vitriol_share,
            mercury_per_silver: self.mercury_per_silver,
        }
        .validate()?;
        let v = values()?;
        let ok = |x: f64| x.is_finite() && x >= 0.0;
        if !((v.patio.temperature_min_k..=v.patio.temperature_max_k).contains(&self.temperature_k)
            && (v.retort.min_k..=v.retort.max_k).contains(&self.retort_k)
            && ok(self.coal_kg_per_kg_amalgam)
            && ok(self.salt_silver_per_kg)
            && ok(self.vitriol_silver_per_kg)
            && ok(self.quicksilver_silver_per_kg))
        {
            return Err(error("invalid silver patio works settings"));
        }
        Ok(())
    }

    /// What a new works is set to.
    pub fn input(&self) -> SilverPatioInput {
        SilverPatioInput {
            days: self.days,
            salt_share: self.salt_share,
            vitriol_share: self.vitriol_share,
            mercury_per_silver: self.mercury_per_silver,
        }
    }
}

/// What a silver patio works is set to do: how long a heap is worked and what is put in it.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SilverPatioInput {
    /// Days a heap is worked before it is washed.
    pub days: u64,
    /// Salt as a share of the ore's mass.
    pub salt_share: f64,
    /// Blue vitriol as a share of the ore's mass.
    pub vitriol_share: f64,
    /// Quicksilver as a multiple of the silver of the ore (mass per mass).
    pub mercury_per_silver: f64,
}

impl SilverPatioInput {
    pub fn validate(&self) -> Result<()> {
        let v = &values()?.patio;
        let shares_ok = self.salt_share.is_finite()
            && self.salt_share > 0.0
            && self.salt_share <= v.salt_max * (1.0 + 1e-9)
            && self.vitriol_share.is_finite()
            && (0.0..=v.vitriol_max * (1.0 + 1e-9)).contains(&self.vitriol_share)
            && self.mercury_per_silver.is_finite()
            && self.mercury_per_silver > 0.0
            && self.mercury_per_silver <= 20.0;
        if !(shares_ok && (self.days as f64) >= v.days_min && (self.days as f64) <= v.days_max) {
            return Err(refusal(WorksRefusal::InvalidSilverPatio));
        }
        Ok(())
    }
}

/// A heap in work.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Torta {
    pub start_day: u64,
    pub ready_day: u64,
    pub ore: Lot,
    pub salt: Lot,
    pub vitriol: Lot,
    pub mercury: Lot,
}

/// A silver patio works' settings and the heaps in work.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SilverPatioState {
    pub input: SilverPatioInput,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tortas: Vec<Torta>,
}

impl SilverPatioState {
    pub fn new(input: SilverPatioInput) -> Self {
        Self {
            input,
            tortas: Vec::new(),
        }
    }

    pub fn validate(&self) -> bool {
        self.input.validate().is_ok() && self.tortas.iter().all(|t| t.ready_day > t.start_day)
    }

    /// Check the lots of the heaps against the element table.
    pub(super) fn validate_lots(&self, e: &chemifacta_core::element::ElementTable) -> Result<()> {
        for t in &self.tortas {
            for lot in [&t.ore, &t.salt, &t.vitriol, &t.mercury] {
                lot.validate(e).map_err(error)?;
            }
        }
        Ok(())
    }
}

/// What a silver patio works made on its last working day (kg).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SilverPatioRecord {
    /// A new heap was made today, from this much ore.
    pub ore_kg: f64,
    pub salt_kg: f64,
    pub vitriol_kg: f64,
    pub mercury_kg: f64,
    pub mercury_bought_kg: f64,
    /// Heaps still in work after today.
    pub tortas_working: u64,
    /// Heaps washed today.
    pub tortas_done: u64,
    pub amalgam_kg: f64,
    pub silver_kg: f64,
    pub quicksilver_kg: f64,
    /// Mercury of the washed heaps' tailings (to the land) and of the retort's vapour (to the
    /// air).
    pub mercury_to_land_kg: f64,
    pub mercury_to_air_kg: f64,
    pub tailings_kg: f64,
    pub coal_kg: f64,
    pub merchant_silver: u64,
    /// Share of the silver of the washed heaps' ore in the amalgam (0 when none was washed).
    pub recovery: f64,
    pub unmodelled: Vec<String>,
}

/// A heap's result: the washed heap and the retort.
struct Finished {
    quicksilver: Lot,
    silver: Lot,
    tailings: Lot,
    vapour_mol: f64,
    amalgam_kg: f64,
    recovery: f64,
    ore_silver_mol: f64,
    unmodelled: Vec<String>,
}

fn finish(
    torta: &Torta,
    input: &SilverPatioInput,
    s: &SilverPatioSettings,
    origin: &str,
) -> Result<Finished> {
    let (e, v) = (elements()?, values()?);
    let heap = amalgam::patio(
        &torta.ore,
        &torta.salt,
        &torta.vitriol,
        &torta.mercury,
        &PatioSettings {
            days: input.days as f64,
            temperature_k: s.temperature_k,
        },
        v,
        e,
    )
    .map_err(error)?;
    let ore_silver_mol = PatioAmounts::of_lot(&torta.ore)
        .map_err(error)?
        .0
        .silver_mol();
    let mut quicksilver = heap.quicksilver;
    let mut silver = PatioAmounts::default();
    let mut vapour_mol = 0.0;
    let mut unmodelled = heap.unmodelled.clone();
    let amalgam_kg = heap.amalgam.mass_kg(e).map_err(error)?;
    if heap.amalgam.ag > 0.0 && heap.amalgam.hg > 0.0 {
        let amalgam_lot = heap.amalgam.lot(amalgam::AMALGAM_RECORD, origin);
        let d = amalgam::distil(
            &amalgam_lot,
            &DistilSettings {
                retort_k: s.retort_k,
            },
            v,
            e,
        )
        .map_err(error)?;
        quicksilver.hg += d.quicksilver.hg;
        silver = d.silver;
        vapour_mol = d.vapour_to_air_mol;
        unmodelled.extend(d.unmodelled);
    } else {
        // A paste of one of the two (a heap that gave no silver, or no free mercury): each goes
        // where its element belongs.
        quicksilver.hg += heap.amalgam.hg;
        silver.ag += heap.amalgam.ag;
    }
    let mut tailings = heap.tailings.lot(amalgam::TAILINGS_RECORD, origin);
    tailings.components.extend(heap.inert.iter().cloned());
    Ok(Finished {
        quicksilver: quicksilver.lot(amalgam::QUICKSILVER_RECORD, origin),
        silver: silver.lot(amalgam::SILVER_RECORD, origin),
        tailings,
        vapour_mol,
        amalgam_kg,
        recovery: heap.recovery,
        ore_silver_mol,
        unmodelled,
    })
}

fn merchant_lot(amounts: PatioAmounts, record: &str) -> Lot {
    amounts.lot(record, MERCHANT)
}

/// Quicksilver of the warehouse as a lot of the patio's: mercury only.
fn as_quicksilver(lot: &Lot, origin: &str) -> Result<Lot> {
    let mol = lot
        .element_mol(elements()?)
        .map_err(error)?
        .get("Hg")
        .copied()
        .unwrap_or(0.0);
    let elements_in = lot.element_mol(elements()?).map_err(error)?;
    if elements_in.len() > 1 {
        return Err(error("the warehouse's quicksilver holds more than mercury"));
    }
    Ok(PatioAmounts {
        hg: mol,
        ..PatioAmounts::default()
    }
    .lot(amalgam::QUICKSILVER_RECORD, origin))
}

impl RegionalIndustry {
    /// 「銀のアマルガム工場の設定を変える」: from the next heap.
    pub fn set_silver_patio(&mut self, id: u64, input: SilverPatioInput) -> Result<()> {
        input.validate()?;
        let works = self.works_mut(id)?;
        let held = works
            .silver_patio
            .as_mut()
            .ok_or_else(|| refusal(WorksRefusal::InvalidSilverPatio))?;
        held.input = input;
        Ok(())
    }

    /// Silver ore in the region, or heaps in work (the day can start).
    pub(super) fn silver_patio_ready(
        &self,
        works: &Works,
    ) -> Result<std::result::Result<(), WorksReason>> {
        let working = works
            .silver_patio
            .as_ref()
            .is_some_and(|s| !s.tortas.is_empty());
        if self.furnace_lots(ORE_SILVER).is_empty() && !working {
            return Ok(Err(WorksReason::NoOre));
        }
        Ok(Ok(()))
    }

    /// One working day of a silver patio works.
    pub(super) fn silver_patio_day(
        &mut self,
        settings: &WorksSettings,
        works: &mut Works,
        day: u64,
        emissions: &mut Vec<chemifacta_environment::Emission>,
        at: Today<'_>,
    ) -> Result<std::result::Result<(WorksRecord, u64), WorksReason>> {
        let s = &settings.silver_patio;
        let state = works
            .silver_patio
            .clone()
            .ok_or_else(|| error("silver patio works without its state"))?;
        let origin = format!("silver-patio-{}", works.id);
        let rate_kg = works.grams_per_day as f64 / 1000.0;
        let hg_kg = kg_per_mol("Hg")?;

        // The heaps that are done: washed and distilled (planned; nothing has moved yet).
        let (due, working): (Vec<_>, Vec<_>) = state
            .tortas
            .iter()
            .cloned()
            .partition(|t| t.ready_day <= day);
        let mut finished = Vec::new();
        for torta in &due {
            finished.push(finish(torta, &state.input, s, &origin)?);
        }
        let amalgam_kg: f64 = finished.iter().map(|f| f.amalgam_kg).sum();
        let coal_kg = amalgam_kg * s.coal_kg_per_kg_amalgam;
        let coal_draw = if coal_kg > TRACE_KG {
            Some(self.fuel_take(KilnFuel::Coal, coal_kg, at.road, at.region, works.position)?)
        } else {
            None
        };
        if let Some(super::kilns::FuelTake::Lots(d)) = &coal_draw
            && d.kg < coal_kg * (1.0 - 1e-9)
        {
            return Ok(Err(WorksReason::NoFuel));
        }
        if let Some(super::kilns::FuelTake::Item(_, plan)) = &coal_draw
            && plan.kg < coal_kg * (1.0 - 1e-9)
        {
            return Ok(Err(WorksReason::NoFuel));
        }

        // The new heap: the day's ore and what goes with it.
        let ore = self.draw(ORE_SILVER, rate_kg, at.road, at.region, works.position)?;
        let ore_preview = ore.lot.clone();
        let mut plan = None;
        if let Some(preview) = &ore_preview {
            let (a, _) = PatioAmounts::of_lot(preview).map_err(error)?;
            let silver_kg = a.silver_mol() * kg_per_mol("Ag")?;
            if silver_kg > TRACE_KG {
                let salt_kg = ore.kg * state.input.salt_share;
                let vitriol_kg = ore.kg * state.input.vitriol_share;
                let mercury_kg = silver_kg * state.input.mercury_per_silver;
                let own =
                    self.plan_item(at.road, at.region, QUICKSILVER, mercury_kg, works.position)?;
                let short = (mercury_kg - own.kg).max(0.0);
                let bought_mercury = if short > mercury_kg * 1e-9 {
                    short
                } else {
                    0.0
                };
                let bought_kg = salt_kg + vitriol_kg + bought_mercury;
                let rate = if bought_kg > TRACE_KG {
                    at.road.per_kg(at.region, at.road.city, works.position)?
                } else {
                    None
                };
                if bought_kg > TRACE_KG && rate.is_none() {
                    return Ok(Err(WorksReason::NoReagentRoad));
                }
                plan = Some((salt_kg, vitriol_kg, mercury_kg, own, bought_mercury, rate));
            }
        }
        if plan.is_none() && due.is_empty() && working.is_empty() {
            return Ok(Err(WorksReason::NoOre));
        }
        let (salt_kg, vitriol_kg, mercury_kg, own, bought_mercury, rate) =
            plan.unwrap_or((0.0, 0.0, 0.0, ItemPlan::default(), 0.0, None));
        let merchant_silver = charge_value(
            salt_kg * s.salt_silver_per_kg
                + vitriol_kg * s.vitriol_silver_per_kg
                + bought_mercury * s.quicksilver_silver_per_kg,
        )?;
        let freight = charge_value(
            if plan_is_new(&ore_preview, mercury_kg) {
                ore.freight(1.0)
            } else {
                0.0
            } + own.freight
                + coal_draw.as_ref().map_or(0.0, |c| c.freight())
                + rate.unwrap_or(0.0) * (salt_kg + vitriol_kg + bought_mercury),
        )?;
        if freight.saturating_add(merchant_silver) > at.available {
            return Ok(Err(WorksReason::OperatingFunds));
        }

        // Nothing can refuse from here on: the heaps washed, the new heap made.
        let mut record = WorksRecord::empty(day);
        let mut hg_air_mol = 0.0;
        let mut hg_land_mol = 0.0;
        let (mut silver_kg_out, mut quicksilver_mol_out, mut tailings_kg) = (0.0, 0.0, 0.0);
        let (mut recovery_sum, mut silver_sum) = (0.0, 0.0);
        let mut unmodelled: Vec<String> = Vec::new();
        if let Some(draw) = &coal_draw {
            let coal = self
                .take_fuel(draw)?
                .ok_or_else(|| error("silver patio works coal"))?;
            self.burn_fuel(works, KilnFuel::Coal, &coal, day, emissions)?;
        }
        for f in finished {
            let silver_mol = element_mol_of(&f.silver, "Ag")?;
            silver_kg_out += silver_mol * kg_per_mol("Ag")?;
            if !f.silver.components.is_empty() {
                self.store_add_at(SILVER_BULLION, f.silver, Some(works.position))?;
            }
            let hg_mol = element_mol_of(&f.quicksilver, "Hg")?;
            quicksilver_mol_out += hg_mol;
            if hg_mol > 0.0 {
                self.store_add_at(QUICKSILVER, f.quicksilver, Some(works.position))?;
            }
            hg_land_mol += element_mol_of(&f.tailings, "Hg")?;
            tailings_kg += lot_kg(&f.tailings)?;
            self.release_lot(
                works.id,
                "silver-patio-tailings",
                ReleaseTo::Land,
                works.position,
                f.tailings,
                day,
            )?;
            if f.vapour_mol > 0.0 {
                hg_air_mol += f.vapour_mol;
                self.emit_flue(
                    works,
                    "silver-patio-vapour",
                    kilns::gas_list(&BTreeMap::from([("Hg".to_string(), f.vapour_mol)]))?,
                    day,
                    emissions,
                )?;
            }
            recovery_sum += f.recovery * f.ore_silver_mol;
            silver_sum += f.ore_silver_mol;
            unmodelled.extend(f.unmodelled);
        }
        record.input_kg = 0.0;
        let mut tortas = working;
        let (mut new_ore_kg, mut mercury_loaded_kg) = (0.0, 0.0);
        if plan_is_new(&ore_preview, mercury_kg) {
            let ore_taken = self
                .take_draw(&ore, 1.0)?
                .ok_or_else(|| error("silver patio works ore"))?;
            self.works_account.inputs.add_lot(&ore_taken)?;
            let mut mercury = if own.kg > TRACE_KG {
                let lot = self
                    .store_take_parts(QUICKSILVER, &own.parts)?
                    .ok_or_else(|| error("silver patio works quicksilver"))?;
                Some(as_quicksilver(&lot, &origin)?)
            } else {
                None
            };
            if bought_mercury > 0.0 {
                let lot = merchant_lot(
                    PatioAmounts {
                        hg: bought_mercury / hg_kg,
                        ..PatioAmounts::default()
                    },
                    amalgam::QUICKSILVER_RECORD,
                );
                self.works_account.inputs.add_lot(&lot)?;
                mercury = Some(match mercury {
                    Some(held) => held.merged(&lot).map_err(error)?,
                    None => lot,
                });
            }
            let salt = merchant_lot(
                PatioAmounts {
                    nacl: salt_kg / kg_per_mol("NaCl")?,
                    ..PatioAmounts::default()
                },
                "material.patio_salt",
            );
            let vitriol = merchant_lot(
                PatioAmounts {
                    vitriol: vitriol_kg / kg_per_mol("CuSO4·5H2O")?,
                    ..PatioAmounts::default()
                },
                "material.patio_vitriol",
            );
            self.works_account.inputs.add_lot(&salt)?;
            self.works_account.inputs.add_lot(&vitriol)?;
            let mercury = mercury.ok_or_else(|| error("silver patio works quicksilver"))?;
            new_ore_kg = lot_kg(&ore_taken)?;
            mercury_loaded_kg = lot_kg(&mercury)?;
            tortas.push(Torta {
                start_day: day,
                ready_day: day + state.input.days,
                ore: ore_taken,
                salt,
                vitriol,
                mercury,
            });
            record.input_kg = new_ore_kg;
        }
        let working_after = tortas.len() as u64;
        works.silver_patio = Some(SilverPatioState {
            input: state.input,
            tortas,
        });
        if silver_kg_out > 0.0 {
            record
                .outputs_kg
                .insert(SILVER_BULLION.into(), silver_kg_out);
        }
        let quicksilver_kg = quicksilver_mol_out * hg_kg;
        if quicksilver_kg > 0.0 {
            record.outputs_kg.insert(QUICKSILVER.into(), quicksilver_kg);
        }
        record.silver_patio = Some(SilverPatioRecord {
            ore_kg: new_ore_kg,
            salt_kg: if new_ore_kg > 0.0 { salt_kg } else { 0.0 },
            vitriol_kg: if new_ore_kg > 0.0 { vitriol_kg } else { 0.0 },
            mercury_kg: mercury_loaded_kg,
            mercury_bought_kg: if new_ore_kg > 0.0 {
                bought_mercury
            } else {
                0.0
            },
            tortas_working: working_after,
            tortas_done: due.len() as u64,
            amalgam_kg,
            silver_kg: silver_kg_out,
            quicksilver_kg,
            mercury_to_land_kg: hg_land_mol * hg_kg,
            mercury_to_air_kg: hg_air_mol * hg_kg,
            tailings_kg,
            coal_kg,
            merchant_silver: if new_ore_kg > 0.0 { merchant_silver } else { 0 },
            recovery: if silver_sum > 0.0 {
                recovery_sum / silver_sum
            } else {
                0.0
            },
            unmodelled,
        });
        Ok(Ok((record, freight)))
    }
}

/// Whether the day makes a new heap (ore with silver in it and a charge of quicksilver).
fn plan_is_new(ore: &Option<Lot>, mercury_kg: f64) -> bool {
    ore.is_some() && mercury_kg > 0.0
}

fn element_mol_of(lot: &Lot, element: &str) -> Result<f64> {
    Ok(lot
        .element_mol(elements()?)
        .map_err(error)?
        .get(element)
        .copied()
        .unwrap_or(0.0))
}
