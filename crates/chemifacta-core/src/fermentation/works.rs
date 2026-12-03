//! FERM1-2: the chemistry of the three fermentation works (docs/process/FERM1.md,
//! docs/design/ferm1-fermentation.md): the pre-treatment works (malting,
//! pressing the sugar root, starch from the tuber), the distillery (mash,
//! fermentation, pressed yeast, pot still) and the vinegar works.
//!
//! Every routine takes and returns `metallurgy::lot::Lot`, the lot of a
//! warehouse, and checks the elements to 1e-9. A warehouse keeps only what
//! keeps its chemistry whole: starch is held as a matrix of C, H and O and
//! comes back as native starch (the crop's chain length) when a batch takes
//! it; a mash, a beer or a vinegar lives inside one day's batch and is never
//! stored [simplification, reported in docs/process/FERM1.md].

use std::{collections::BTreeMap, sync::OnceLock};

use serde::{Deserialize, Serialize};

use super::*;
use crate::metallurgy::lot::{Component, Lot};

const SETTINGS_TOML: &str = include_str!("../../../../data/ferm1/works.toml");
const AUDIT_TOL: f64 = 1e-9;
/// Latent heat of water at the boil, J/kg.
const LATENT_J_PER_KG: f64 = 2_257_000.0;

// ------------------------------------------------------------------ Settings

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MaltingSettings {
    pub respired_starch_fraction: f64,
    pub kiln_efficiency: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StarchSettings {
    pub wash_water_per_kg: f64,
    pub recovery: f64,
    pub cake_moisture: f64,
    pub dried_moisture: f64,
    pub pulp_water_per_kg: f64,
    pub dryer_efficiency: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PressSettings {
    pub wash_water_per_kg: f64,
    pub syrup_sucrose_fraction: f64,
    pub evaporator_effects: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct YeastSettings {
    pub pressed_moisture: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MashSettings {
    pub malt_per_base: f64,
    pub water_per_kg_starch: f64,
    pub liquefy_k: f64,
    pub rest_k: f64,
    pub rest_hours: f64,
    pub acid_fraction: f64,
    pub acid_water_per_kg_starch: f64,
    pub acid_temperature_k: f64,
    pub acid_hours: f64,
    pub chalk_excess: f64,
    pub syrup_must_sugar_fraction: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BrewSettings {
    pub ferment_hours: f64,
    pub mash_cp_j_per_kg_k: f64,
    pub ambient_k: f64,
    pub heater_efficiency: f64,
    pub ethanol_latent_j_per_kg: f64,
    pub water_latent_j_per_kg: f64,
    pub beer_cp_j_per_kg_k: f64,
    pub beer_boil_k: f64,
    pub still_efficiency: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VinegarSettings {
    pub cask_ethanol_fraction: f64,
    pub cask_hours: f64,
    pub tower_ethanol_fraction: f64,
    pub tower_hours: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InspectionSettings {
    pub methanol_limit_fraction: f64,
    pub fire_ethanol_fraction: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorksSettings {
    schema_version: u32,
    pub classification: String,
    pub malting: MaltingSettings,
    pub starch: StarchSettings,
    pub press: PressSettings,
    pub yeast: YeastSettings,
    pub mash: MashSettings,
    pub brew: BrewSettings,
    pub vinegar: VinegarSettings,
    pub inspection: InspectionSettings,
}

/// The works settings, read once.
pub fn settings() -> Result<&'static WorksSettings, FermError> {
    static S: OnceLock<Result<WorksSettings, String>> = OnceLock::new();
    S.get_or_init(|| {
        let s: WorksSettings = toml::from_str(SETTINGS_TOML).map_err(|e| e.to_string())?;
        let frac = |x: f64| x.is_finite() && x > 0.0 && x < 1.0;
        let pos = |x: f64| x.is_finite() && x > 0.0;
        let ok = s.schema_version == 1
            && s.classification == "provisional"
            && frac(s.malting.respired_starch_fraction)
            && frac(s.malting.kiln_efficiency)
            && pos(s.starch.wash_water_per_kg)
            && frac(s.starch.recovery)
            && frac(s.starch.cake_moisture)
            && frac(s.starch.dried_moisture)
            && s.starch.cake_moisture > s.starch.dried_moisture
            && pos(s.starch.pulp_water_per_kg)
            && frac(s.starch.dryer_efficiency)
            && pos(s.press.wash_water_per_kg)
            && frac(s.press.syrup_sucrose_fraction)
            && pos(s.press.evaporator_effects)
            && frac(s.yeast.pressed_moisture)
            && pos(s.mash.malt_per_base)
            && pos(s.mash.water_per_kg_starch)
            && pos(s.mash.rest_hours)
            && frac(s.mash.acid_fraction)
            && pos(s.mash.chalk_excess)
            && frac(s.mash.syrup_must_sugar_fraction)
            && pos(s.brew.ferment_hours)
            && frac(s.brew.heater_efficiency)
            && frac(s.brew.still_efficiency)
            && frac(s.vinegar.cask_ethanol_fraction)
            && frac(s.vinegar.tower_ethanol_fraction)
            && frac(s.inspection.methanol_limit_fraction)
            && frac(s.inspection.fire_ethanol_fraction);
        if ok {
            Ok(s)
        } else {
            Err("invalid FERM1-2 works settings".to_owned())
        }
    })
    .as_ref()
    .map_err(|e| FermError::Data(e.clone()))
}

// ------------------------------------------------------------------ Vats

/// The largest vessel of the bench models, kg. A works' day is run as the
/// whole number of equal vats of this size that holds it: the models are
/// proportional (their rates depend on concentrations only), so a day is one
/// vat scaled, which keeps every balance exact.
const VESSEL_KG: f64 = 3000.0;

fn vats(kg: f64) -> f64 {
    (kg / VESSEL_KG).ceil().max(1.0)
}

// ------------------------------------------------------------------ Items

/// The materials the warehouse's lots carry.
pub const GRAIN_ITEM: &str = "material.starchy_grain";
pub const MALT_ITEM: &str = "material.malted_grain";
pub const ROOT_ITEM: &str = "material.sugar_root";
pub const TUBER_ITEM: &str = "material.starch_tuber";
pub const DRIED_STARCH_ITEM: &str = "material.dried_starch";
pub const SYRUP_ITEM: &str = "material.sugar_syrup";
pub const SPIRIT_ITEM: &str = SPIRIT_RECORD;
pub const VINEGAR_ITEM: &str = "material.vinegar_solution";
pub const YEAST_ITEM: &str = "material.pressed_yeast";

// ------------------------------------------------------------------ Lots

fn record_formula(t: &Tables, record: &str) -> Result<String, FermError> {
    t.ledger
        .get(record)
        .and_then(|r| r.structure.as_ref())
        .and_then(|s| s.formula.clone())
        .ok_or_else(|| FermError::Data(format!("missing formula for {record}")))
}

fn matrix(
    record: &str,
    element_mol: &BTreeMap<String, f64>,
    t: &Tables,
) -> Result<Option<Component>, FermError> {
    let mut kg = BTreeMap::new();
    for (sym, n) in element_mol {
        if *n > 0.0 {
            kg.insert(sym.clone(), n * t.atomic_kg(sym)?);
        }
    }
    let total: f64 = kg.values().sum();
    if total <= 1e-15 {
        return Ok(None);
    }
    Ok(Some(Component::Matrix {
        record: record.into(),
        mass_kg: total,
        mass_fractions: kg.into_iter().map(|(e, m)| (e, m / total)).collect(),
    }))
}

/// A lot of a lab bench (an organic lot) as a lot of the warehouse: the same
/// elements and unresolved masses; starch becomes a C, H, O matrix.
pub fn to_works(
    lot: &OrganicLot,
    material: &str,
    origin: &str,
    t: &Tables,
) -> Result<Lot, FermError> {
    let mut components = Vec::new();
    for c in &lot.components {
        if c.mol > 1e-14 {
            components.push(Component::Chemical {
                record: c.record.clone(),
                formula: record_formula(t, &c.record)?,
                phase: c.phase.to_string(),
                mol: c.mol,
            });
        }
    }
    for u in &lot.unidentified {
        if !u.element_mol.is_empty() {
            if let Some(m) = matrix(&u.label, &u.element_mol, t)? {
                components.push(m);
            }
        } else if u.mass_kg > 1e-14 {
            components.push(Component::Unresolved {
                record: u.label.clone(),
                mass_kg: u.mass_kg,
            });
        }
    }
    for p in &lot.polymers {
        let mols = p
            .element_mol(&t.ledger)
            .map_err(|e| FermError::Organic(e.to_string()))?;
        if let Some(m) = matrix(&p.record, &mols, t)? {
            components.push(m);
        }
    }
    Ok(Lot::new(material, origin, components))
}

/// A lot of the warehouse as a lot of the bench under `material`: matrices
/// come back as unidentified parts, starch as native starch.
pub fn from_works(lot: &Lot, material: &str, t: &Tables) -> Result<OrganicLot, FermError> {
    let mut p = Parts::default();
    for c in &lot.components {
        match c {
            Component::Chemical {
                record, phase, mol, ..
            } => {
                if *mol > 1e-14 {
                    let ph = match phase.as_str() {
                        "s" => Phase::Solid,
                        "l" => Phase::Liquid,
                        "g" => Phase::Gas,
                        "aq" => Phase::Aqueous,
                        _ => return Err(FermError::Data(format!("unknown phase {phase}"))),
                    };
                    *p.comps.entry((record.clone(), ph)).or_default() += mol;
                }
            }
            Component::Matrix {
                record,
                mass_kg,
                mass_fractions,
            } => {
                if *mass_kg <= 1e-14 {
                    continue;
                }
                let mut mols = BTreeMap::new();
                for (sym, frac) in mass_fractions {
                    let m = *mass_kg * *frac / t.atomic_kg(sym)?;
                    if m > 0.0 {
                        mols.insert(sym.clone(), m);
                    }
                }
                if record == STARCH_POLYMER {
                    let units = mols.get("C").copied().unwrap_or(0.0) / 6.0;
                    p.add_starch(units, t.settings.crop.remainder.native_starch_dp);
                } else {
                    p.unid.push(UnidentifiedComposition::from_element_mol(
                        record,
                        None,
                        None,
                        mols,
                        0.0,
                        &t.elements,
                    )?);
                }
            }
            Component::Unresolved { record, mass_kg } => {
                if *mass_kg > 1e-14 {
                    p.unid.push(UnidentifiedComposition::from_unresolved_mass(
                        record, *mass_kg,
                    )?);
                }
            }
            Component::Phase { .. } => {
                return Err(FermError::Data("a species lot is not a bench lot".into()));
            }
        }
    }
    p.into_lot(material, &lot.origin, t)
}

/// Kilograms of a lot.
pub fn lot_kg(lot: &Lot, t: &Tables) -> Result<f64, FermError> {
    lot.mass_kg(&t.elements)
        .map_err(|e| FermError::Data(e.to_string()))
}

/// Kilograms of one definite chemical of a lot.
pub fn chemical_kg(lot: &Lot, record: &str, t: &Tables) -> Result<f64, FermError> {
    let mut kg = 0.0;
    for c in &lot.components {
        if let Component::Chemical {
            record: r,
            formula,
            mol,
            ..
        } = c
            && r == record
        {
            kg += mol * t.molar_kg(formula)?;
        }
    }
    Ok(kg)
}

fn chemical(record: &str, formula: &str, phase: &str, mol: f64) -> Option<Component> {
    (mol > 1e-14).then(|| Component::Chemical {
        record: record.into(),
        formula: formula.into(),
        phase: phase.into(),
        mol,
    })
}

/// A lot of water as the warehouse knows it.
pub fn water_lot(kg: f64, origin: &str, t: &Tables) -> Lot {
    Lot::new(
        "material.water",
        origin,
        chemical(WATER_SPECIES, "H2O", "l", kg / t.mm.water)
            .into_iter()
            .collect(),
    )
}

fn vapour_lot(water_mol: f64, origin: &str) -> Lot {
    Lot::new(
        "material.water_vapour",
        origin,
        chemical(WATER_SPECIES, "H2O", "g", water_mol)
            .into_iter()
            .collect(),
    )
}

fn gas_works_lot(g: &OrganicLot, origin: &str, t: &Tables) -> Result<Lot, FermError> {
    to_works(g, GAS_RECORD, origin, t)
}

fn oxygen_lot(mol: f64, origin: &str) -> Lot {
    Lot::new(
        "material.oxygen",
        origin,
        chemical(O2_SPECIES, "O2", "g", mol).into_iter().collect(),
    )
}

/// Total of every element (mol) and unresolved material (`unresolved:` kg).
fn lot_totals(lots: &[&Lot], t: &Tables) -> Result<BTreeMap<String, f64>, FermError> {
    let mut out: BTreeMap<String, f64> = BTreeMap::new();
    for lot in lots {
        for (e, n) in lot
            .element_mol(&t.elements)
            .map_err(|e| FermError::Data(e.to_string()))?
        {
            *out.entry(e).or_default() += n;
        }
        for (r, kg) in lot.unresolved_kg() {
            *out.entry(format!("unresolved:{r}")).or_default() += kg;
        }
    }
    Ok(out)
}

/// Check that `outputs` hold `inputs` and the water (kg) fed from outside.
pub fn audit_lots(
    inputs: &[&Lot],
    fed_water_kg: f64,
    outputs: &[&Lot],
    t: &Tables,
) -> Result<(), FermError> {
    let mut before = lot_totals(inputs, t)?;
    let water_mol = fed_water_kg / t.mm.water;
    *before.entry("H".into()).or_default() += 2.0 * water_mol;
    *before.entry("O".into()).or_default() += water_mol;
    let after = lot_totals(outputs, t)?;
    let scale: f64 = before.values().map(|v| v.abs()).sum::<f64>().max(1e-12);
    for key in before.keys().chain(after.keys()) {
        let a = before.get(key).copied().unwrap_or(0.0);
        let b = after.get(key).copied().unwrap_or(0.0);
        if (a - b).abs() > AUDIT_TOL * scale {
            return Err(FermError::Organic(format!(
                "works element {key}: before {a}, after {b}"
            )));
        }
    }
    Ok(())
}

/// Crop lots of the warehouse (fresh composition of the invented crops).
pub fn grain_works_lot(kg: f64, origin: &str, t: &Tables) -> Result<Lot, FermError> {
    // A day's crop may exceed one bench charge: made as one vat and scaled.
    let n = vats(kg);
    Ok(to_works(&grain_lot(kg / n, origin, t)?, GRAIN_ITEM, origin, t)?.scaled(n))
}
pub fn malt_works_lot(kg: f64, origin: &str, t: &Tables) -> Result<Lot, FermError> {
    // A day's crop may exceed one bench charge: made as one vat and scaled.
    let n = vats(kg);
    Ok(to_works(&malt_lot(kg / n, origin, t)?, MALT_ITEM, origin, t)?.scaled(n))
}
pub fn root_works_lot(kg: f64, origin: &str, t: &Tables) -> Result<Lot, FermError> {
    // A day's crop may exceed one bench charge: made as one vat and scaled.
    let n = vats(kg);
    Ok(to_works(&root_lot(kg / n, origin, t)?, ROOT_ITEM, origin, t)?.scaled(n))
}
pub fn tuber_works_lot(kg: f64, origin: &str, t: &Tables) -> Result<Lot, FermError> {
    // A day's crop may exceed one bench charge: made as one vat and scaled.
    let n = vats(kg);
    Ok(to_works(&tuber_lot(kg / n, origin, t)?, TUBER_ITEM, origin, t)?.scaled(n))
}

// ------------------------------------------------------------------ 1. Malting

#[derive(Debug, Clone, PartialEq)]
pub struct MaltBatch {
    pub malt: Lot,
    /// The carbon dioxide and the water vapour of the kiln.
    pub gas: Lot,
    /// The air's oxygen the germinating grain took.
    pub o2_in: Lot,
    pub heat_j: f64,
}

/// Steep, germinate and kiln grain: part of its starch is respired
/// (C6H10O5 + 6 O2 -> 6 CO2 + 5 H2O), part of the protein of the remainder is
/// diastase, and the kiln dries the malt to its moisture.
fn run_malting_vat(grain: &Lot, t: &Tables) -> Result<MaltBatch, FermError> {
    let w = settings()?;
    let org = from_works(grain, GRAIN_RECORD, t)?;
    let mut p = Parts::of(&org);
    let units = p.starch_units;
    require(units * t.mm.unit > 1e-9, "wrong_material")?;
    let dp = p.starch_dp();
    let respired = units * w.malting.respired_starch_fraction;
    p.set_starch(units - respired, dp);
    p.add(WATER_SPECIES, 5.0 * respired);

    let end_moisture = t.settings.crop.malt.moisture;
    let dry_kg = p.starch_units * t.mm.unit + p.unid.iter().map(|u| u.mass_kg).sum::<f64>();
    let malt_kg = dry_kg / (1.0 - end_moisture);
    let water_end_mol = malt_kg * end_moisture / t.mm.water;
    let vapour_mol = p.water_mol() - water_end_mol;
    require(vapour_mol >= 0.0, "too_dry")?;
    p.put(WATER_SPECIES, water_end_mol);

    // The diastase the sprouted grain makes, taken from the remainder as the
    // elements of a protein (the bench reads diastase as protein)
    // [simplification].
    let diastase_kg = malt_kg * t.settings.crop.malt.diastase;
    let diastase = protein(DIASTASE_LABEL, diastase_kg, t)?;
    let mut taken = false;
    for u in &mut p.unid {
        if u.label == REMAINDER_LABEL && u.mass_kg > diastase_kg {
            let enough = diastase
                .element_mol
                .iter()
                .all(|(e, n)| u.element_mol.get(e).copied().unwrap_or(0.0) > *n);
            if !enough {
                continue;
            }
            for (e, n) in &diastase.element_mol {
                if let Some(have) = u.element_mol.get_mut(e) {
                    *have -= n;
                }
            }
            u.mass_kg -= diastase_kg;
            taken = true;
            break;
        }
    }
    if !taken {
        return Err(FermError::Refused("wrong_material"));
    }
    p.unid.push(diastase);

    let malt_org = p.into_lot(MALT_RECORD, "ferm1:malt", t)?;
    let malt = to_works(&malt_org, MALT_ITEM, "ferm1:malt", t)?;
    let mut gas_comps = Vec::new();
    gas_comps.extend(chemical(CO2_SPECIES, "CO2", "g", 6.0 * respired));
    gas_comps.extend(chemical(WATER_SPECIES, "H2O", "g", vapour_mol));
    let gas = Lot::new("material.kiln_gas", "ferm1:kiln_gas", gas_comps);
    let o2_in = oxygen_lot(6.0 * respired, "ferm1:air");
    audit_lots(&[grain, &o2_in], 0.0, &[&malt, &gas], t)?;
    Ok(MaltBatch {
        malt,
        gas,
        o2_in,
        heat_j: vapour_mol * t.mm.water * LATENT_J_PER_KG / w.malting.kiln_efficiency,
    })
}

// ------------------------------------------------------------------ 2. Starch from the tuber

#[derive(Debug, Clone, PartialEq)]
pub struct StarchBatch {
    pub starch: Lot,
    pub pulp: Lot,
    /// The wash water that carries the fruit water away.
    pub effluent: Lot,
    pub vapour: Lot,
    pub wash_water_kg: f64,
    pub heat_j: f64,
}

/// Rasp the tuber, wash the starch out of the fibre, press the cake and dry
/// it. The fibre keeps the starch that was not washed out.
fn run_starch_works_vat(tuber: &Lot, t: &Tables) -> Result<StarchBatch, FermError> {
    let w = &settings()?.starch;
    let org = from_works(tuber, TUBER_RECORD, t)?;
    let kg = t.mass_kg(&org)?;
    let wash = kg * w.wash_water_per_kg;
    let mut p = Parts::of(&org);
    let units = p.starch_units;
    require(units * t.mm.unit > 1e-9, "wrong_material")?;
    let dp = p.starch_dp();
    p.add(WATER_SPECIES, wash / t.mm.water);
    let water_mol = p.water_mol();

    let kept = units * w.recovery;
    let starch_kg = kept * t.mm.unit;
    let cake_water = starch_kg * w.cake_moisture / (1.0 - w.cake_moisture) / t.mm.water;
    let final_water = starch_kg * w.dried_moisture / (1.0 - w.dried_moisture) / t.mm.water;
    let vapour_mol = cake_water - final_water;
    let fibre_kg: f64 = p.unid.iter().map(|u| u.mass_kg).sum::<f64>() + (units - kept) * t.mm.unit;
    let pulp_water = fibre_kg * w.pulp_water_per_kg / t.mm.water;
    let effluent_mol = water_mol - cake_water - pulp_water;
    require(effluent_mol > 0.0, "too_dry")?;

    let mut starch = Parts::default();
    starch.set_starch(kept, dp);
    starch.put(WATER_SPECIES, final_water);
    let mut pulp = Parts::default();
    pulp.set_starch(units - kept, dp);
    pulp.put(WATER_SPECIES, pulp_water);
    pulp.unid = std::mem::take(&mut p.unid);
    let starch_org = starch.into_lot(TUBER_RECORD, "ferm1:starch", t)?;
    let pulp_org = pulp.into_lot(PULP_RECORD, "ferm1:starch_pulp", t)?;
    let starch = to_works(&starch_org, DRIED_STARCH_ITEM, "ferm1:starch", t)?;
    let pulp = to_works(&pulp_org, PULP_RECORD, "ferm1:starch_pulp", t)?;
    let effluent = Lot::new(
        "material.water",
        "ferm1:starch_effluent",
        chemical(WATER_SPECIES, "H2O", "l", effluent_mol)
            .into_iter()
            .collect(),
    );
    let vapour = vapour_lot(vapour_mol, "ferm1:dryer");
    audit_lots(&[tuber], wash, &[&starch, &pulp, &effluent, &vapour], t)?;
    Ok(StarchBatch {
        starch,
        pulp,
        effluent,
        vapour,
        wash_water_kg: wash,
        heat_j: vapour_mol * t.mm.water * LATENT_J_PER_KG / w.dryer_efficiency,
    })
}

// ------------------------------------------------------------------ 3. Sugar root press

#[derive(Debug, Clone, PartialEq)]
pub struct PressBatch {
    pub syrup: Lot,
    pub pulp: Lot,
    pub vapour: Lot,
    pub wash_water_kg: f64,
    pub heat_j: f64,
    /// Share of the root's sucrose in the syrup.
    pub recovery: f64,
}

/// Press the sugar root with a little water and boil the juice down to a
/// syrup.
fn run_sugar_press_vat(root: &Lot, t: &Tables) -> Result<PressBatch, FermError> {
    let w = &settings()?.press;
    let org = from_works(root, ROOT_RECORD, t)?;
    let kg = t.mass_kg(&org)?;
    let wash = kg * w.wash_water_per_kg;
    let pressed = extract_juice(&org, kg, wash, t)?;
    let mut p = Parts::of(&pressed.juice);
    let sucrose_kg = p.mol(SUCROSE_RECORD) * t.mm.disaccharide;
    let water_end = sucrose_kg * (1.0 - w.syrup_sucrose_fraction) / w.syrup_sucrose_fraction;
    let vapour_mol = (p.water_mol() - water_end / t.mm.water).max(0.0);
    p.add(WATER_SPECIES, -vapour_mol);
    let syrup_org = p.into_lot(JUICE_RECORD, "ferm1:syrup", t)?;
    let syrup = to_works(&syrup_org, SYRUP_ITEM, "ferm1:syrup", t)?;
    let pulp = to_works(&pressed.pulp, PULP_RECORD, "ferm1:pulp", t)?;
    let vapour = vapour_lot(vapour_mol, "ferm1:evaporator");
    audit_lots(&[root], wash, &[&syrup, &pulp, &vapour], t)?;
    Ok(PressBatch {
        syrup,
        pulp,
        vapour,
        wash_water_kg: wash,
        heat_j: vapour_mol * t.mm.water * LATENT_J_PER_KG / w.evaporator_effects,
        recovery: pressed.sucrose_recovery,
    })
}

// ------------------------------------------------------------------ 4. Distillery

/// What the distillery's mash is made from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DistillBase {
    Grain,
    DriedStarch,
    Syrup,
}

/// How starch is made into sugar (a syrup needs none).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Saccharify {
    Malt,
    Acid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct DistillSetting {
    pub base: DistillBase,
    pub saccharify: Saccharify,
    pub strain: Strain,
}

/// What a batch asks of the warehouse and the river, kg.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct DistillNeed {
    pub malt_kg: f64,
    pub h2so4_kg: f64,
    pub chalk_kg: f64,
    pub water_kg: f64,
}

fn base_material(base: DistillBase) -> &'static str {
    match base {
        DistillBase::Grain => GRAIN_RECORD,
        DistillBase::DriedStarch => TUBER_RECORD,
        DistillBase::Syrup => JUICE_RECORD,
    }
}

/// The malt, acid, chalk and water a batch of `base` needs.
pub fn distill_need(
    base: &Lot,
    setting: DistillSetting,
    t: &Tables,
) -> Result<DistillNeed, FermError> {
    let n = vats(lot_kg(base, t)?);
    let one = distill_need_vat(&base.scaled(1.0 / n), setting, t)?;
    Ok(DistillNeed {
        malt_kg: one.malt_kg * n,
        h2so4_kg: one.h2so4_kg * n,
        chalk_kg: one.chalk_kg * n,
        water_kg: one.water_kg * n,
    })
}

fn distill_need_vat(
    base: &Lot,
    setting: DistillSetting,
    t: &Tables,
) -> Result<DistillNeed, FermError> {
    let w = &settings()?.mash;
    let org = from_works(base, base_material(setting.base), t)?;
    let kg = t.mass_kg(&org)?;
    if setting.base == DistillBase::Syrup {
        let c = Content::of(&org);
        let sugar_kg = c.sucrose * t.mm.disaccharide + (c.glucose + c.fructose) * t.mm.hexose;
        require(sugar_kg > 1e-9, "wrong_material")?;
        let total = sugar_kg / w.syrup_must_sugar_fraction;
        return Ok(DistillNeed {
            water_kg: (total - kg).max(0.0),
            ..DistillNeed::default()
        });
    }
    let starch_kg = Content::of(&org).starch_units * t.mm.unit;
    require(starch_kg > 1e-9, "wrong_material")?;
    Ok(match setting.saccharify {
        Saccharify::Malt => DistillNeed {
            malt_kg: kg * w.malt_per_base,
            water_kg: starch_kg * w.water_per_kg_starch,
            ..DistillNeed::default()
        },
        Saccharify::Acid => {
            let water_kg = starch_kg * w.acid_water_per_kg_starch;
            let liquid = water_kg + kg * 0.2;
            let h2so4_kg = liquid * w.acid_fraction / (1.0 - w.acid_fraction);
            DistillNeed {
                h2so4_kg,
                chalk_kg: h2so4_kg / t.mm.h2so4 * t.mm.caco3 * w.chalk_excess,
                water_kg,
                ..DistillNeed::default()
            }
        }
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct DistillBatch {
    /// The spirit of the pot still: ethanol and water.
    pub spirit: Lot,
    /// The pressed yeast: the cells of the beer in their water.
    pub yeast: Lot,
    /// What is left of the beer in the pot.
    pub stillage: Lot,
    /// The carbon dioxide of the vats (and of the neutralised acid).
    pub gas: Lot,
    /// Calcium sulfate and spare chalk of the acid method.
    pub sludge: Option<Lot>,
    pub water_kg: f64,
    /// Heat of the mash cooking and of the still, J.
    pub heat_j: f64,
    /// Heat the vats gave off, kJ (cooling water).
    pub ferment_heat_kj: f64,
    pub strength: f64,
    pub beer_ethanol_fraction: f64,
    pub stopped_by_alcohol: bool,
}

/// Mash, ferment, press out the yeast and drive the spirit out of the beer.
/// `need` holds the acid, chalk and water the batch takes (as `distill_need`
/// gives them); `malt` is the warehouse's malt for the malt method.
fn run_distillery_vat(
    base: &Lot,
    malt: Option<&Lot>,
    setting: DistillSetting,
    need: &DistillNeed,
    t: &Tables,
) -> Result<DistillBatch, FermError> {
    let ws = settings()?;
    let (m, b) = (&ws.mash, &ws.brew);
    let base_org = from_works(base, base_material(setting.base), t)?;
    let base_kg = t.mass_kg(&base_org)?;
    let mut inputs: Vec<&Lot> = vec![base];
    let mut heat_j = 0.0;
    let mut sludge = None;
    let mut gas_parts: Vec<OrganicLot> = Vec::new();
    let cook =
        |kg: f64, k: f64| kg * b.mash_cp_j_per_kg_k * (k - b.ambient_k) / b.heater_efficiency;

    let (mash, fed_water) = match setting.base {
        DistillBase::Syrup => {
            let mut p = Parts::of(&base_org);
            p.add(WATER_SPECIES, need.water_kg / t.mm.water);
            (p.into_lot(JUICE_RECORD, "ferm1:must", t)?, need.water_kg)
        }
        DistillBase::Grain | DistillBase::DriedStarch => match setting.saccharify {
            Saccharify::Malt => {
                let malt = malt.ok_or(FermError::Refused("insufficient_material"))?;
                inputs.push(malt);
                let malt_org = from_works(malt, MALT_RECORD, t)?;
                let r = saccharify_malt(
                    &base_org,
                    base_kg,
                    &malt_org,
                    t.mass_kg(&malt_org)?,
                    need.water_kg,
                    m.liquefy_k,
                    m.rest_k,
                    m.rest_hours,
                    t,
                )?;
                heat_j += cook(base_kg + t.mass_kg(&malt_org)? + need.water_kg, m.liquefy_k);
                (r.mash, need.water_kg)
            }
            Saccharify::Acid => {
                let r = saccharify_acid(
                    &base_org,
                    base_kg,
                    need.h2so4_kg,
                    need.water_kg,
                    m.acid_temperature_k,
                    m.acid_hours,
                    need.chalk_kg,
                    t,
                )?;
                heat_j += cook(base_kg + need.water_kg, m.acid_temperature_k);
                if let Some(s) = r.sludge {
                    sludge = Some(to_works(&s, SLUDGE_RECORD, "ferm1:sludge", t)?);
                }
                if let Some(g) = r.gas {
                    gas_parts.push(g);
                }
                (r.mash, need.water_kg)
            }
        },
    };
    let mash_kg = t.mass_kg(&mash)?;
    let f = ferment_alcohol(
        &mash,
        mash_kg,
        setting.strain,
        setting.strain.settings(t).t_opt_k,
        b.ferment_hours,
        t,
    )?;
    gas_parts.push(f.gas.clone());

    // The cells settle out and are pressed.
    let mut p = Parts::of(&f.beer);
    let mut cells: Vec<UnidentifiedComposition> = Vec::new();
    p.unid.retain(|u| {
        if u.label == CELLS_LABEL {
            cells.push(u.clone());
            false
        } else {
            true
        }
    });
    let cells_kg: f64 = cells.iter().map(|u| u.mass_kg).sum();
    let yeast_water = cells_kg * ws.yeast.pressed_moisture / (1.0 - ws.yeast.pressed_moisture);
    p.add(WATER_SPECIES, -yeast_water / t.mm.water);
    require(p.water_mol() > 0.0, "too_dry")?;
    let mut y = Parts {
        unid: cells,
        ..Parts::default()
    };
    y.put(WATER_SPECIES, yeast_water / t.mm.water);
    let beer = p.into_lot(BEER_RECORD, "ferm1:beer", t)?;
    let yeast_org = y.into_lot(STILLAGE_RECORD, "ferm1:yeast", t)?;

    let strip = strip_beer(&beer, t.mass_kg(&beer)?, t)?;
    let beer_kg = t.mass_kg(&beer)?;
    let e_kg = Content::of(&strip.spirit).ethanol * t.mm.ethanol;
    let w_kg = Content::of(&strip.spirit).water * t.mm.water;
    heat_j += (e_kg * b.ethanol_latent_j_per_kg
        + w_kg * b.water_latent_j_per_kg
        + beer_kg * b.beer_cp_j_per_kg_k * (b.beer_boil_k - setting.strain.settings(t).t_opt_k))
        / b.still_efficiency;

    let spirit = to_works(&strip.spirit, SPIRIT_ITEM, "ferm1:spirit", t)?;
    let yeast = to_works(&yeast_org, YEAST_ITEM, "ferm1:yeast", t)?;
    let stillage = to_works(&strip.stillage, STILLAGE_RECORD, "ferm1:stillage", t)?;
    let mut gas_lot: Option<Lot> = None;
    for g in &gas_parts {
        let l = gas_works_lot(g, "ferm1:vat_gas", t)?;
        gas_lot = Some(match gas_lot {
            Some(prev) => prev
                .merged(&l)
                .map_err(|e| FermError::Data(e.to_string()))?,
            None => l,
        });
    }
    let gas = gas_lot.ok_or(FermError::Refused("no_gas"))?;

    let mut outputs: Vec<&Lot> = vec![&spirit, &yeast, &stillage, &gas];
    if let Some(s) = &sludge {
        outputs.push(s);
    }
    // The acid and chalk are fed from outside as the elements they are.
    let acid = fed_acid_lot(need, t);
    inputs.push(&acid);
    audit_lots(&inputs, fed_water, &outputs, t)?;
    Ok(DistillBatch {
        spirit,
        yeast,
        stillage,
        gas,
        sludge,
        water_kg: fed_water,
        heat_j,
        ferment_heat_kj: f.heat_kj,
        strength: strip.strength,
        beer_ethanol_fraction: f.ethanol_fraction,
        stopped_by_alcohol: f.stopped_by_alcohol,
    })
}

/// The acid and chalk of a batch as a lot (what the merchants and the
/// warehouse bring).
pub fn fed_acid_lot(need: &DistillNeed, t: &Tables) -> Lot {
    let mut comps = Vec::new();
    comps.extend(chemical(
        H2SO4_AQ_SPECIES,
        "H2SO4",
        "aq",
        need.h2so4_kg / t.mm.h2so4,
    ));
    comps.extend(chemical(
        CACO3_SPECIES,
        "CaCO3",
        "s",
        need.chalk_kg / t.mm.caco3,
    ));
    Lot::new("material.merchant_chemical", "ferm1:reagents", comps)
}

// ------------------------------------------------------------------ 5. Vinegar works

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct VinegarSetting {
    pub strain: AceticStrain,
    pub method: AceticMethod,
}

fn vinegar_target(setting: VinegarSetting) -> Result<(f64, f64), FermError> {
    let v = &settings()?.vinegar;
    Ok(match setting.method {
        AceticMethod::Cask => (v.cask_ethanol_fraction, v.cask_hours),
        AceticMethod::Tower => (v.tower_ethanol_fraction, v.tower_hours),
    })
}

/// The water that brings a spirit to the method's ethanol share, kg.
pub fn vinegar_water(spirit: &Lot, setting: VinegarSetting, t: &Tables) -> Result<f64, FermError> {
    let (fraction, _) = vinegar_target(setting)?;
    let ethanol_kg = chemical_kg(spirit, ETHANOL_RECORD, t)?;
    require(ethanol_kg > 1e-9, "no_alcohol")?;
    Ok((ethanol_kg / fraction - lot_kg(spirit, t)?).max(0.0))
}

#[derive(Debug, Clone, PartialEq)]
pub struct VinegarBatch {
    pub vinegar: Lot,
    /// The acetaldehyde that escapes.
    pub gas: Lot,
    pub o2_in: Lot,
    pub water_kg: f64,
    pub converted: f64,
    pub acid_fraction: f64,
}

/// Dilute a spirit with `water_kg` of water and oxidise its ethanol with the
/// air's oxygen. A spirit with wood spirit in it is refused.
fn run_vinegar_works_vat(
    spirit: &Lot,
    water_kg: f64,
    setting: VinegarSetting,
    t: &Tables,
) -> Result<VinegarBatch, FermError> {
    require(
        methanol_fraction(spirit, t)? <= settings()?.inspection.methanol_limit_fraction,
        "methanol_present",
    )?;
    let (_, hours) = vinegar_target(setting)?;
    let org = from_works(spirit, SPIRIT_RECORD, t)?;
    let mut p = Parts::of(&org);
    p.add(WATER_SPECIES, water_kg / t.mm.water);
    let liquor = p.into_lot(SPIRIT_RECORD, "ferm1:liquor", t)?;
    let a = &t.settings.acetic;
    let temperature = match setting.strain {
        AceticStrain::SlowCask => a.slow_cask.t_opt_k,
        AceticStrain::FastTower => a.fast_tower.t_opt_k,
    };
    let r = ferment_acetic(
        &liquor,
        t.mass_kg(&liquor)?,
        setting.strain,
        setting.method,
        temperature,
        hours,
        t,
    )?;
    let vinegar = to_works(&r.vinegar, VINEGAR_ITEM, "ferm1:vinegar", t)?;
    let gas = gas_works_lot(&r.gas, "ferm1:acetic_gas", t)?;
    let o2_mol = r.fed_reagent_elements.get("O").copied().unwrap_or(0.0) / 2.0;
    let o2_in = oxygen_lot(o2_mol, "ferm1:air");
    audit_lots(&[spirit, &o2_in], water_kg, &[&vinegar, &gas], t)?;
    Ok(VinegarBatch {
        vinegar,
        gas,
        o2_in,
        water_kg,
        converted: r.converted,
        acid_fraction: r.acid_fraction,
    })
}

/// Steep, germinate and kiln grain (see `run_malting_vat`), in as many equal
/// vats as the day's grain fills.
pub fn run_malting(grain: &Lot, t: &Tables) -> Result<MaltBatch, FermError> {
    let n = vats(lot_kg(grain, t)? * 1.2);
    let b = run_malting_vat(&grain.scaled(1.0 / n), t)?;
    Ok(MaltBatch {
        malt: b.malt.scaled(n),
        gas: b.gas.scaled(n),
        o2_in: b.o2_in.scaled(n),
        heat_j: b.heat_j * n,
    })
}

/// Starch from the tuber, in as many equal vats as the day's tubers fill.
pub fn run_starch_works(tuber: &Lot, t: &Tables) -> Result<StarchBatch, FermError> {
    let w = &settings()?.starch;
    let n = vats(lot_kg(tuber, t)? * (1.0 + w.wash_water_per_kg));
    let b = run_starch_works_vat(&tuber.scaled(1.0 / n), t)?;
    Ok(StarchBatch {
        starch: b.starch.scaled(n),
        pulp: b.pulp.scaled(n),
        effluent: b.effluent.scaled(n),
        vapour: b.vapour.scaled(n),
        wash_water_kg: b.wash_water_kg * n,
        heat_j: b.heat_j * n,
    })
}

/// The press and the evaporators, in as many equal vats as the day's roots
/// fill.
pub fn run_sugar_press(root: &Lot, t: &Tables) -> Result<PressBatch, FermError> {
    let n = vats(lot_kg(root, t)? * 1.5);
    let b = run_sugar_press_vat(&root.scaled(1.0 / n), t)?;
    Ok(PressBatch {
        syrup: b.syrup.scaled(n),
        pulp: b.pulp.scaled(n),
        vapour: b.vapour.scaled(n),
        wash_water_kg: b.wash_water_kg * n,
        heat_j: b.heat_j * n,
        recovery: b.recovery,
    })
}

/// A day of the distillery, in as many equal vats as its mash fills.
pub fn run_distillery(
    base: &Lot,
    malt: Option<&Lot>,
    setting: DistillSetting,
    need: &DistillNeed,
    t: &Tables,
) -> Result<DistillBatch, FermError> {
    let n = vats(lot_kg(base, t)? + need.malt_kg + need.water_kg + need.h2so4_kg + need.chalk_kg);
    let small = DistillNeed {
        malt_kg: need.malt_kg / n,
        h2so4_kg: need.h2so4_kg / n,
        chalk_kg: need.chalk_kg / n,
        water_kg: need.water_kg / n,
    };
    let malt_small = malt.map(|m| m.scaled(1.0 / n));
    let b = run_distillery_vat(
        &base.scaled(1.0 / n),
        malt_small.as_ref(),
        setting,
        &small,
        t,
    )?;
    let batch = DistillBatch {
        spirit: b.spirit.scaled(n),
        yeast: b.yeast.scaled(n),
        stillage: b.stillage.scaled(n),
        gas: b.gas.scaled(n),
        sludge: b.sludge.map(|s| s.scaled(n)),
        water_kg: b.water_kg * n,
        heat_j: b.heat_j * n,
        ferment_heat_kj: b.ferment_heat_kj * n,
        strength: b.strength,
        beer_ethanol_fraction: b.beer_ethanol_fraction,
        stopped_by_alcohol: b.stopped_by_alcohol,
    };
    // The whole day's account, not one vat's.
    let acid = fed_acid_lot(need, t);
    let mut inputs: Vec<&Lot> = vec![base, &acid];
    if let Some(m) = malt {
        inputs.push(m);
    }
    let mut outputs: Vec<&Lot> = vec![&batch.spirit, &batch.yeast, &batch.stillage, &batch.gas];
    if let Some(s) = &batch.sludge {
        outputs.push(s);
    }
    audit_lots(&inputs, batch.water_kg, &outputs, t)?;
    Ok(batch)
}

/// A day of the vinegar works, in as many equal vats as its liquor fills.
pub fn run_vinegar_works(
    spirit: &Lot,
    water_kg: f64,
    setting: VinegarSetting,
    t: &Tables,
) -> Result<VinegarBatch, FermError> {
    let n = vats(lot_kg(spirit, t)? + water_kg);
    let b = run_vinegar_works_vat(&spirit.scaled(1.0 / n), water_kg / n, setting, t)?;
    Ok(VinegarBatch {
        vinegar: b.vinegar.scaled(n),
        gas: b.gas.scaled(n),
        o2_in: b.o2_in.scaled(n),
        water_kg: b.water_kg * n,
        converted: b.converted,
        acid_fraction: b.acid_fraction,
    })
}

// ------------------------------------------------------------------ 6. Safety

/// Methanol share of a lot by mass.
pub fn methanol_fraction(lot: &Lot, t: &Tables) -> Result<f64, FermError> {
    let kg = lot_kg(lot, t)?;
    if kg <= 0.0 {
        return Ok(0.0);
    }
    Ok(chemical_kg(lot, METHANOL_RECORD, t)? / kg)
}

/// Ethanol share of a lot by mass.
pub fn ethanol_fraction(lot: &Lot, t: &Tables) -> Result<f64, FermError> {
    let kg = lot_kg(lot, t)?;
    if kg <= 0.0 {
        return Ok(0.0);
    }
    Ok(chemical_kg(lot, ETHANOL_RECORD, t)? / kg)
}

/// The shipping inspection: a spirit with methanol in it (wood spirit mixed
/// in by mistake) is refused.
pub fn inspect_spirit(lot: &Lot, t: &Tables) -> Result<(), FermError> {
    require(
        methanol_fraction(lot, t)? <= settings()?.inspection.methanol_limit_fraction,
        "methanol_present",
    )
}

/// Whether a stock of this lot is a fire object (ACID2e): ethanol above the
/// strength at which water puts the flame out.
pub fn is_fire_stock(lot: &Lot, t: &Tables) -> Result<bool, FermError> {
    Ok(ethanol_fraction(lot, t)? > settings()?.inspection.fire_ethanol_fraction)
}
