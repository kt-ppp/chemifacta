//! MET2a-2 (docs/process/MET2.md 10; coordinator answers 2026-12-04): the wet
//! copper works ("湿式銅工場"). Each working day it leaches the day's copper
//! oxide ore (atacamite, from the warehouse's mine lots) in one tank with the
//! region's lead-chamber acid (the warehouse first, the depot's second, never
//! merchant acid), cements the copper on the warehouse's pig iron, and sends
//! the spent liquor to the river (the works account carries it). The cement
//! copper goes to the warehouse as its own item.
//!
//! [simplification] The lump ore is ground to the ground grade inside the
//! works. The pig iron's carbon, silicon, sulfur and phosphorus pass the tank
//! unchanged into the cement copper (the tank models the iron only). The tank
//! is sized to the day's charge, closed to the air (no oxygen is drawn), kept
//! at `temperature_k` for the day, and its hydrogen goes to the air at the
//! hood. The river water is free and enters the account.

use super::superphosphate::acid_lot_from_stock;
use super::*;
use chemifacta_core::fertilizer::MATERIAL_WATER;
use chemifacta_core::{
    copper_wet::{
        IronForm, Sp, WetTank, lots as cw_lots,
        species::{ORE_GROUND, QUARTZ_RECORD},
    },
    metallurgy::{
        lot::{Component, species_molar_mass_formula},
        thermo::Species,
    },
};
use chemifacta_environment::{Chemical, Micrograms, Phase, Stock};

/// The wet works' provisional settings (data/economy/works.toml
/// `[wet_copper]`): all [provisional], none set from a profit target.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WetCopperSettings {
    /// Sulfuric acid put in above the stoichiometric 0.75 mol per mol Cu.
    pub acid_excess: f64,
    /// Iron put in above the stoichiometric 1 mol per mol Cu.
    pub iron_excess: f64,
    /// River water per kg of ore, kg.
    pub water_kg_per_kg_ore: f64,
    /// The tank's temperature for the day, K.
    pub temperature_k: f64,
}

impl WetCopperSettings {
    pub(super) fn validate(&self) -> Result<()> {
        let pos = |v: f64| v.is_finite() && v > 0.0;
        ensure(
            pos(self.acid_excess)
                && self.acid_excess >= 1.0
                && pos(self.iron_excess)
                && self.iron_excess >= 1.0
                && pos(self.water_kg_per_kg_ore)
                && (283.15..=368.15).contains(&self.temperature_k),
            "invalid wet copper works settings",
        )
    }
}

/// The works' state: the wet copper works carries no state of its own
/// (its ore, acid and iron are the warehouse's), so its presence marks the kind.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WetCopperState {}

/// What a wet copper works made on its last working day.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WetCopperRecord {
    /// Ore taken, kg, and the copper in it, kg.
    pub ore_kg: f64,
    pub copper_in_ore_kg: f64,
    /// Sulfuric acid taken, kg of H2SO4.
    pub h2so4_kg: f64,
    /// Pig iron taken, kg, and the iron in it, kg.
    pub pig_iron_kg: f64,
    pub iron_kg: f64,
    /// Cement copper made (the whole lot), kg, and the copper in it, kg.
    pub cement_kg: f64,
    pub copper_in_cement_kg: f64,
    /// Spent liquor to the river, kg, and the copper in it, kg.
    pub liquor_kg: f64,
    pub copper_to_river_kg: f64,
    /// Hydrogen to the air at the hood, kg.
    pub hydrogen_kg: f64,
    /// MET2b-1.2: the coarse iron left in the tank, picked out of the cake and
    /// returned to the warehouse (not written when none: a record made before
    /// keeps its bytes), kg. The iron the day used is `iron_kg` less this.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub iron_returned_kg: f64,
    /// Residue to land (quartz gangue, unleached ore, the liquor it keeps),
    /// kg, and the copper in it, kg.
    pub tailings_kg: f64,
    pub copper_to_tailings_kg: f64,
}

fn is_zero(x: &f64) -> bool {
    *x == 0.0
}

/// Mass of a lot's element `symbol`, kg (zero when it is absent).
fn element_kg(lot: &Lot, symbol: &str, e: &ElementTable) -> Result<f64> {
    let mol = lot.element_mol(e).map_err(error)?;
    let per_mol = match symbol {
        "Cu" => Sp::Cu.kg_per_mol(e),
        "Fe" => Sp::Fe.kg_per_mol(e),
        _ => return Err(error("element of the wet copper account")),
    }
    .map_err(error)?;
    Ok(mol.get(symbol).copied().unwrap_or(0.0) * per_mol)
}

/// The ore as the tank takes it: the ground grade, quartz as the tank's
/// species. Any other component is outside the model.
fn tank_ore(ore: &Lot) -> Result<Lot> {
    let mut components = Vec::new();
    for c in &ore.components {
        components.push(match c {
            Component::Chemical { .. } => c.clone(),
            Component::Phase {
                species: Species::Quartz,
                mol,
            } => Component::Chemical {
                record: QUARTZ_RECORD.into(),
                formula: "SiO2".into(),
                phase: "s".into(),
                mol: *mol,
            },
            _ => return Err(error("ore outside the wet copper model")),
        });
    }
    Ok(Lot::new(ORE_GROUND, &ore.origin, components))
}

/// The acid as the tank takes it: the chamber acid's H2SO4 and water, with
/// the tank's water record.
fn tank_acid(acid: &Lot) -> Result<Lot> {
    let mut components = Vec::new();
    for c in &acid.components {
        match c {
            Component::Chemical {
                record,
                formula,
                phase,
                mol,
            } => {
                let record = if formula == "H2O" {
                    MATERIAL_WATER.to_owned()
                } else {
                    record.clone()
                };
                components.push(Component::Chemical {
                    record,
                    formula: formula.clone(),
                    phase: phase.clone(),
                    mol: *mol,
                });
            }
            _ => return Err(error("acid outside the wet copper model")),
        }
    }
    Ok(Lot::new(&acid.material, &acid.origin, components))
}

/// What a day needs for `cu_mol` of copper in the ore: the sulfuric acid, kg of
/// H2SO4 (atacamite + 3 H+ -> 2 Cu2+ + Cl- + 3 H2O: 0.75 mol per mol Cu), and the
/// iron, kg of Fe (Cu2+ + Fe -> Cu + Fe2+: 1 mol per mol Cu), each with the
/// works' excess.
fn reagents_kg(cu_mol: f64, w: &WetCopperSettings, e: &ElementTable) -> Result<(f64, f64)> {
    let acid = 0.75 * cu_mol * Sp::SulfuricAcid.kg_per_mol(e).map_err(error)? * w.acid_excess;
    let iron = cu_mol * Sp::Fe.kg_per_mol(e).map_err(error)? * w.iron_excess;
    Ok((acid, iron))
}

/// What one day's chemistry made from the ore, the acid and the pig iron it was
/// given (accounts are the caller's).
struct DayChemistry {
    /// River water used.
    water: Lot,
    /// Leach residue (quartz gangue, unleached ore, the liquor it keeps).
    residue: Lot,
    /// Cement copper: the cake, with the pig iron's other components.
    cement: Lot,
    /// Spent liquor.
    liquor: Lot,
    /// Hydrogen of the cementation tank, mol.
    hydrogen_mol: f64,
    /// The coarse iron picked out of the cake (the works returns it to the
    /// warehouse: Greenawalt 1912, p.190, the granulated iron is washed on a
    /// trommel and the iron taken off by a magnetic separator and "returned to
    /// the tanks"), as pig iron.
    iron_back: Option<Lot>,
}

/// The day: leach the ore in the acid and river water, take the residue off,
/// cement the pregnant liquor on the pig iron's iron. The pig iron's other
/// components pass into the cement copper.
fn day_chemistry(
    w: &WetCopperSettings,
    ore: &Lot,
    acid_lot: &Lot,
    pig: &Lot,
    e: &ElementTable,
) -> Result<DayChemistry> {
    let fe_kg = element_kg(pig, "Fe", e)?;
    let iron = cw_lots::scrap_iron(IronForm::Lump, fe_kg, e).map_err(error)?;
    // The pig iron's other components pass the tank.
    let pig_rest = Lot::new(
        &pig.material,
        &pig.origin,
        pig.components
            .iter()
            .filter(|c| {
                !matches!(
                    c,
                    Component::Phase {
                        species: Species::Iron,
                        ..
                    }
                )
            })
            .cloned()
            .collect(),
    );
    let ore_kg = lot_kg(ore)?;
    let water = cw_lots::water(w.water_kg_per_kg_ore * ore_kg, e).map_err(error)?;
    // 1. Leach the ore in the tank with the acid and the river water; the
    //    residue (quartz gangue, unleached atacamite) is taken off to land.
    let ore_tank = tank_ore(ore)?;
    let acid_tank = tank_acid(acid_lot)?;
    let leach_kg = [&ore_tank, &acid_tank, &water]
        .into_iter()
        .map(|l| l.mass_kg(e).map_err(error))
        .sum::<Result<f64>>()?;
    let mut leach = WetTank::with_limit(
        std::slice::from_ref(&ore_tank),
        &[acid_tank, water.clone()],
        w.temperature_k,
        e,
        leach_kg * 1.000_001 + 1e-9,
    )
    .map_err(error)?;
    leach
        .run(86_400.0, w.temperature_k, false, e)
        .map_err(error)?;
    let pregnant = leach.separate(false, e).map_err(error)?;
    // 2. Cement the copper of the pregnant liquor on the iron.
    let iron_kg_lot = lot_kg(&iron)?;
    let pls_kg = lot_kg(&pregnant.liquor)?;
    let mut cement_tank = WetTank::with_limit(
        std::slice::from_ref(&iron),
        std::slice::from_ref(&pregnant.liquor),
        w.temperature_k,
        e,
        (iron_kg_lot + pls_kg) * 1.000_001 + 1e-9,
    )
    .map_err(error)?;
    let report = cement_tank
        .run(86_400.0, w.temperature_k, false, e)
        .map_err(error)?;
    let sep = cement_tank.separate(true, e).map_err(error)?;
    // The picked iron goes back as the pig iron's own iron phase (the store's lots and the
    // next day's `pig_rest` filter know it by that).
    let iron_back = match sep.iron {
        Some(l) => {
            let mut parts = Vec::new();
            for c in &l.components {
                match c {
                    Component::Chemical { formula, mol, .. } if formula == "Fe" => {
                        parts.push(Component::Phase {
                            species: Species::Iron,
                            mol: *mol,
                        })
                    }
                    _ => return Err(error("picked iron outside the wet copper model")),
                }
            }
            Some(Lot::new(&pig.material, "wet-copper-returned-iron", parts))
        }
        None => None,
    };
    let cement = Lot::new(
        &sep.solids.material,
        &sep.solids.origin,
        sep.solids
            .components
            .iter()
            .chain(pig_rest.components.iter())
            .cloned()
            .collect(),
    );
    Ok(DayChemistry {
        water,
        residue: pregnant.solids,
        cement,
        liquor: sep.liquor,
        hydrogen_mol: report.hydrogen_mol,
        iron_back,
    })
}

/// What a day of the wet works makes of an ore of a copper grade, per kg of the
/// copper in the ore (the location comparison's reference day).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WetCopperReference {
    /// Copper in the cement copper / copper in the ore.
    pub recovery: f64,
    /// Copper share of the cement copper cake (by mass, wet).
    pub copper_share: f64,
    /// Sulfuric acid, kg of H2SO4 per kg of copper in the ore.
    pub acid_kg_per_kg_cu: f64,
    /// Pig iron the day uses, kg per kg of copper in the ore: what is put in less
    /// the coarse iron picked out of the cake and returned to the warehouse.
    pub pig_iron_kg_per_kg_cu: f64,
}

/// The works' day on 10 kg of an ore of copper grade `cu_grade` (copper by
/// mass; the rest quartz), with the chamber acid as 75 % H2SO4 and a pig iron
/// of 96 % iron and 4 % carbon [簡略化: the day's reference, as the economy
/// test's]: the recovery and the cake's copper share depend on the grade
/// (the liquor is dilute for a poor ore while the iron's surface scales with
/// the copper), so the location comparison runs the day at the deposit's grade.
pub fn wet_copper_reference(cu_grade: f64) -> Result<WetCopperReference> {
    wet_copper_reference_with(&WorksSettings::bundled()?.wet_copper, cu_grade)
}

fn wet_copper_reference_with(w: &WetCopperSettings, cu_grade: f64) -> Result<WetCopperReference> {
    let e = elements()?;
    let atacamite_kg_per_kg_cu = species_molar_mass_formula("Cu2Cl(OH)3", e).map_err(error)?
        / (2.0 * Sp::Cu.kg_per_mol(e).map_err(error)?);
    let atacamite_share = cu_grade * atacamite_kg_per_kg_cu;
    if !(cu_grade.is_finite() && cu_grade > 0.0 && atacamite_share <= 1.0) {
        return Err(error("ore grade of the wet copper reference day"));
    }
    let ore_kg = 10.0;
    let cu_kg = ore_kg * cu_grade;
    let cu_mol = cu_kg / Sp::Cu.kg_per_mol(e).map_err(error)?;
    let ore = Lot::new(
        ORE_ATACAMITE,
        "reference-day",
        vec![
            Component::Chemical {
                record: "substance.atacamite".into(),
                formula: "Cu2Cl(OH)3".into(),
                phase: "s".into(),
                mol: ore_kg * atacamite_share
                    / species_molar_mass_formula("Cu2Cl(OH)3", e).map_err(error)?,
            },
            Component::Phase {
                species: Species::Quartz,
                mol: ore_kg * (1.0 - atacamite_share)
                    / species_molar_mass_formula("SiO2", e).map_err(error)?,
            },
        ],
    );
    let (acid_kg, fe_kg) = reagents_kg(cu_mol, w, e)?;
    let acid_stock = Stock::new([
        (
            Chemical::new("H2SO4", Phase::Liquid)?,
            Micrograms((acid_kg * 1e9).round() as u128),
        ),
        (
            Chemical::new("H2O", Phase::Liquid)?,
            Micrograms((acid_kg / 3.0 * 1e9).round() as u128),
        ),
    ])
    .map_err(error)?;
    let acid_lot = acid_lot_from_stock(&acid_stock)?;
    let fe_mol = fe_kg / Sp::Fe.kg_per_mol(e).map_err(error)?;
    let pig = Lot::new(
        "material.pig_iron",
        "reference-day",
        vec![
            Component::Phase {
                species: Species::Iron,
                mol: fe_mol,
            },
            Component::Phase {
                species: Species::Carbon,
                mol: fe_mol * 0.04 / 0.96 * Sp::Fe.kg_per_mol(e).map_err(error)?
                    / species_molar_mass_formula("C", e).map_err(error)?,
            },
        ],
    );
    let day = day_chemistry(w, &ore, &acid_lot, &pig, e)?;
    let cu_cement = element_kg(&day.cement, "Cu", e)?;
    // MET2b-1.2: the coarse iron the day leaves is picked out and goes back to the
    // warehouse, so the iron a day uses is what is not returned.
    let returned_share = match &day.iron_back {
        Some(l) => element_kg(l, "Fe", e)? / fe_kg,
        None => 0.0,
    };
    Ok(WetCopperReference {
        recovery: cu_cement / cu_kg,
        copper_share: cu_cement / lot_kg(&day.cement)?,
        acid_kg_per_kg_cu: acid_kg / cu_kg,
        pig_iron_kg_per_kg_cu: lot_kg(&pig)? * (1.0 - returned_share) / cu_kg,
    })
}

impl RegionalIndustry {
    /// Ore, pig iron and acid all held in the region (the day can start).
    pub(super) fn wet_copper_ready(&self) -> Result<std::result::Result<(), WorksReason>> {
        if self.furnace_lots(ORE_ATACAMITE).is_empty() {
            return Ok(Err(WorksReason::NoOre));
        }
        if self.works_item_kg(PIG_IRON)? <= 0.0 {
            return Ok(Err(WorksReason::NoPigIron));
        }
        if self.acid_stocks()?.is_empty() {
            return Ok(Err(WorksReason::NoSulfuricAcid));
        }
        Ok(Ok(()))
    }

    /// One working day of a wet copper works: the day's ore (ground in the
    /// works), the acid and the pig iron the copper needs, the river water,
    /// one tank for the day, the cement copper to the warehouse, the liquor
    /// to the river, the hydrogen to the air.
    pub(super) fn wet_copper_day(
        &mut self,
        settings: &WorksSettings,
        works: &Works,
        day: u64,
        emissions: &mut Vec<chemifacta_environment::Emission>,
        at: Today<'_>,
    ) -> Result<std::result::Result<(WorksRecord, u64), WorksReason>> {
        let e = elements()?;
        let w = &settings.wet_copper;
        let rate_kg = works.grams_per_day as f64 / 1000.0;
        let ore = self.draw(ORE_ATACAMITE, rate_kg, at.road, at.region, works.position)?;
        let Some(ore_lot) = ore.lot.clone() else {
            return Ok(Err(WorksReason::NoOre));
        };
        let cu_kg_ore = element_kg(&ore_lot, "Cu", e)?;
        if cu_kg_ore <= 0.0 {
            return Ok(Err(WorksReason::NoOre));
        }
        let cu_mol = cu_kg_ore / Sp::Cu.kg_per_mol(e).map_err(error)?;
        let (h2so4_req_kg, fe_req_kg) = reagents_kg(cu_mol, w, e)?;
        let fe_share = match self.works_store.get(PIG_IRON) {
            Some(pig) => element_kg(pig, "Fe", e)? / lot_kg(pig)?,
            None => return Ok(Err(WorksReason::NoPigIron)),
        };
        if fe_share <= 0.0 {
            return Ok(Err(WorksReason::NoPigIron));
        }
        let pig_req_kg = fe_req_kg / fe_share;
        let acid = self.plan_acid_draw(h2so4_req_kg, at.road, at.region, works.position)?;
        if acid.h2so4_kg + 1e-9 < h2so4_req_kg {
            return Ok(Err(WorksReason::NoSulfuricAcid));
        }
        let pig_plan = self.plan_item(at.road, at.region, PIG_IRON, pig_req_kg, works.position)?;
        if pig_plan.kg + 1e-9 < pig_req_kg {
            return Ok(Err(WorksReason::NoPigIron));
        }
        let freight = charge_value(ore.freight(1.0) + acid.freight + pig_plan.freight)?;
        if freight > at.available {
            return Ok(Err(WorksReason::OperatingFunds));
        }

        // Take what the day uses.
        let ore_taken = self
            .take_draw(&ore, 1.0)?
            .ok_or_else(|| error("wet copper ore"))?;
        let acid_stock = self.take_acid_draw(&acid)?;
        let acid_lot = acid_lot_from_stock(&acid_stock)?;
        let pig = self
            .store_take_parts(PIG_IRON, &pig_plan.parts)?
            .ok_or_else(|| error("wet copper pig iron"))?;
        let pig_kg = lot_kg(&pig)?;
        let fe_kg = element_kg(&pig, "Fe", e)?;
        let ore_kg = lot_kg(&ore_taken)?;
        let DayChemistry {
            water,
            residue,
            cement,
            liquor,
            hydrogen_mol,
            iron_back,
        } = day_chemistry(w, &ore_taken, &acid_lot, &pig, e)?;
        let iron_returned_kg = match &iron_back {
            Some(l) => element_kg(l, "Fe", e)?,
            None => 0.0,
        };
        let copper_to_tailings_kg = element_kg(&residue, "Cu", e)?;
        let tailings_kg = lot_kg(&residue)?;

        // Accounts: what left the warehouse for the day enters the works'
        // account (the store's pig iron was already held there); the water
        // comes from the river.
        self.works_account.inputs.add_lot(&ore_taken)?;
        self.works_account.inputs.add_lot(&acid_lot)?;
        self.works_account.inputs.add_lot(&water)?;
        let cement_kg = lot_kg(&cement)?;
        let copper_in_cement_kg = element_kg(&cement, "Cu", e)?;
        let liquor_kg = lot_kg(&liquor)?;
        let copper_to_river_kg = element_kg(&liquor, "Cu", e)?;
        let liquor_stock = chemical_stock(&liquor)?;
        self.works_account.emitted.add_stock(&liquor_stock)?;
        self.works_pending.push(PendingRelease {
            works: works.id,
            port: "wet-copper-spent-liquor".into(),
            position: works.position,
            stock: liquor_stock,
        });
        let h2_kg = hydrogen_mol * 2.016e-3;
        self.emit_flue(
            works,
            "wet-copper-hydrogen",
            kilns::gas_list(&BTreeMap::from([("H2".to_string(), hydrogen_mol)]))?,
            day,
            emissions,
        )?;
        self.store_add_at(CEMENT_COPPER, cement, Some(works.position))?;
        if let Some(iron) = iron_back {
            self.store_add_at(PIG_IRON, iron, Some(works.position))?;
        }
        self.release_lot(
            works.id,
            "wet-copper-tailings",
            ReleaseTo::Land,
            works.position,
            residue,
            day,
        )?;

        let mut record = WorksRecord::empty(day);
        record.input_kg = ore_kg;
        if cement_kg > 0.0 {
            record.outputs_kg.insert(CEMENT_COPPER.into(), cement_kg);
        }
        record.wet_copper = Some(WetCopperRecord {
            ore_kg,
            copper_in_ore_kg: cu_kg_ore,
            h2so4_kg: acid.h2so4_kg,
            pig_iron_kg: pig_kg,
            iron_kg: fe_kg,
            cement_kg,
            copper_in_cement_kg,
            liquor_kg,
            copper_to_river_kg,
            hydrogen_kg: h2_kg,
            iron_returned_kg,
            tailings_kg,
            copper_to_tailings_kg,
        });
        Ok(Ok((record, freight)))
    }
}

impl RegionalIndustry {
    /// MET2a-2: the warehouse's cement copper for the outside refiner: `kg`
    /// (or all that is held, if less) leaves the warehouse into `works_account.sold`.
    pub fn take_cement_copper_for_sale(&mut self, kg: f64) -> Result<Lot> {
        let lot = self
            .store_take(CEMENT_COPPER, kg)?
            .ok_or_else(|| error("no cement copper in the warehouse"))?;
        if !self.works_store.contains_key(CEMENT_COPPER) {
            self.works_places.remove(CEMENT_COPPER);
        }
        self.works_account.sold.add_lot(&lot)?;
        Ok(lot)
    }

    /// The copper share (by mass, retained liquor and the pig iron's carbon
    /// included) of the cement copper the warehouse holds; 0 when it holds none.
    /// The refiner pays for the copper in the lot (`copper_market`).
    pub fn cement_copper_fraction(&self) -> Result<f64> {
        let Some(lot) = self.works_store.get(CEMENT_COPPER) else {
            return Ok(0.0);
        };
        let mass = lot_kg(lot)?;
        if mass <= 0.0 {
            return Ok(0.0);
        }
        Ok(element_kg(lot, "Cu", elements()?)? / mass)
    }

    /// Freight of the whole warehouse cement copper to the city (the sale
    /// takes a share of it).
    pub fn cement_copper_sale_freight(&self, region: &Region) -> Result<u64> {
        self.item_sale_freight(region, CEMENT_COPPER)
    }
}
