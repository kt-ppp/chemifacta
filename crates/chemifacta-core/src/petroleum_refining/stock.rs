//! Each oil's yield table as mass fractions, the split of an oil into the
//! parts of its table, and the bench's chemicals.
//!
//! The tables are products of treated distillates. Volume percent are turned
//! into mass with the products' gravities over the crude's [the unit of the
//! sources is not stated; docs/process/PET1c.md]. Where a table's loss is
//! split by its source (paraffinic: coke and still loss on p.44; Scottish:
//! coke on p.108, the rest largely acid tar by the footnote of Table XCV),
//! the rest is the matter the acid takes from the unwashed distillates; the
//! two other crude tables use the paraffinic share [analogy], and what
//! their loss leaves after it is lost as gas.

use std::{collections::BTreeMap, sync::OnceLock};

use super::{
    Class, Cut, OilOrigin, Part, PetroleumLot, RefineError, data,
    data::{baume_light, sourced},
    refused,
};

pub const CRUDE_OIL_RECORD: &str = "material.crude_oil";
pub const RETORT_OIL_RECORD: &str = "material.crude_retort_oil";
pub const ACID_RECORD: &str = "material.sulfuric_acid";
pub const SODA_RECORD: &str = "material.petroleum_wash_soda";
pub const WATER_RECORD: &str = "species.legacy_001";

/// One oil's table as mass fractions of the oil; they sum to one.
#[derive(Debug, Clone, PartialEq)]
pub struct TableMass {
    /// Finished products by cut (the heavy cut without its paraffin).
    pub finished: BTreeMap<Cut, f64>,
    /// Paraffin distilling with the heavy cut.
    pub wax: f64,
    /// Matter the acid takes, carried by each washable cut.
    pub tar: BTreeMap<Cut, f64>,
    pub coke: f64,
    /// Lost uncondensed.
    pub gas: f64,
    /// Specific gravity of each cut.
    pub gravity: BTreeMap<Cut, f64>,
    pub wax_gravity: f64,
    pub crude_gravity: f64,
}

impl TableMass {
    pub fn sum(&self) -> f64 {
        self.finished.values().sum::<f64>()
            + self.wax
            + self.tar.values().sum::<f64>()
            + self.coke
            + self.gas
    }
    /// The finished mass of a cut with its paraffin.
    pub fn product(&self, cut: Cut) -> f64 {
        self.finished.get(&cut).copied().unwrap_or(0.0)
            + if cut == Cut::Heavy { self.wax } else { 0.0 }
    }
}

fn midpoint(range: [f64; 2]) -> f64 {
    (range[0] + range[1]) / 2.0
}

fn washable(origin: OilOrigin) -> Result<Vec<Cut>, RefineError> {
    let w = &data::settings()?.washable;
    let names = match origin {
        OilOrigin::Paraffinic => &w.paraffinic,
        OilOrigin::Naphthenic => &w.naphthenic,
        OilOrigin::SourHeavy => &w.sour_heavy,
        OilOrigin::Shale | OilOrigin::Cannel => &w.retort,
    };
    names
        .iter()
        .map(|n| {
            Cut::parse(n)
                .filter(|c| c.is_distillable())
                .ok_or_else(|| RefineError::Data(format!("washable cut {n}")))
        })
        .collect()
}

/// `(volume percent, gravity)` rows -> mass fractions of the crude.
fn masses(
    rows: &[(Cut, f64, f64)],
    crude_gravity: f64,
) -> (BTreeMap<Cut, f64>, BTreeMap<Cut, f64>) {
    let finished = rows
        .iter()
        .map(|&(cut, percent, gravity)| (cut, percent * gravity / crude_gravity / 100.0))
        .collect();
    let gravity = rows.iter().map(|&(cut, _, g)| (cut, g)).collect();
    (finished, gravity)
}

/// The tar of each washable cut, `total` shared by their products.
fn share_tar(
    finished: &BTreeMap<Cut, f64>,
    wax: f64,
    cuts: &[Cut],
    ratio: f64,
) -> BTreeMap<Cut, f64> {
    cuts.iter()
        .filter_map(|c| {
            let base =
                finished.get(c).copied().unwrap_or(0.0) + if *c == Cut::Heavy { wax } else { 0.0 };
            (base > 0.0).then_some((*c, base * ratio))
        })
        .collect()
}

fn washable_base(finished: &BTreeMap<Cut, f64>, wax: f64, cuts: &[Cut]) -> f64 {
    share_tar(finished, wax, cuts, 1.0).values().sum()
}

fn paraffinic() -> Result<TableMass, RefineError> {
    let t = &sourced()?.tables.paraffinic;
    let s = data::settings()?;
    let naphtha_gravity = t
        .naphtha_parts
        .iter()
        .map(|p| p.percent * baume_light(p.baume))
        .sum::<f64>()
        / t.naphtha;
    let crude = baume_light(t.crude_baume);
    let (finished, gravity) = masses(
        &[
            (Cut::Naphtha, t.naphtha, naphtha_gravity),
            (Cut::Kerosene, t.kerosene, baume_light(t.kerosene_baume)),
            (Cut::Heavy, t.heavy, baume_light(t.heavy_baume)),
        ],
        crude,
    );
    let wax = t.wax * s.gravity.wax / crude / 100.0;
    let loss = 1.0 - finished.values().sum::<f64>() - wax;
    let (coke, gas) = (t.coke / 100.0, t.still_loss / 100.0);
    let tar_total = loss - coke - gas;
    if tar_total < 0.0 {
        return Err(RefineError::Data("paraffinic loss too small".into()));
    }
    let cuts = washable(OilOrigin::Paraffinic)?;
    let ratio = tar_total / washable_base(&finished, wax, &cuts);
    let tar = share_tar(&finished, wax, &cuts, ratio);
    Ok(TableMass {
        finished,
        wax,
        tar,
        coke,
        gas,
        gravity,
        wax_gravity: s.gravity.wax,
        crude_gravity: crude,
    })
}

/// Acid tar per mass of washable product in the paraffinic table.
pub fn paraffinic_tar_ratio() -> Result<f64, RefineError> {
    let p = paraffinic()?;
    let cuts = washable(OilOrigin::Paraffinic)?;
    Ok(p.tar.values().sum::<f64>() / washable_base(&p.finished, p.wax, &cuts))
}

/// A crude table whose loss is not split: the paraffinic tar share, the rest
/// of the loss lost as gas.
fn unsplit(
    origin: OilOrigin,
    rows: &[(Cut, f64, f64)],
    crude_gravity: f64,
) -> Result<TableMass, RefineError> {
    let s = data::settings()?;
    let (finished, gravity) = masses(rows, crude_gravity);
    let loss = 1.0 - finished.values().sum::<f64>();
    let tar = share_tar(&finished, 0.0, &washable(origin)?, paraffinic_tar_ratio()?);
    let gas = loss - tar.values().sum::<f64>();
    if gas < 0.0 {
        return Err(RefineError::Data(format!(
            "{} loss smaller than its tar",
            origin.code()
        )));
    }
    Ok(TableMass {
        finished,
        wax: 0.0,
        tar,
        coke: 0.0,
        gas,
        gravity,
        wax_gravity: s.gravity.wax,
        crude_gravity,
    })
}

fn naphthenic() -> Result<TableMass, RefineError> {
    let t = &sourced()?.tables.naphthenic;
    unsplit(
        OilOrigin::Naphthenic,
        &[
            (
                Cut::Naphtha,
                midpoint(t.naphtha_range),
                t.naphtha_specific_gravity,
            ),
            (
                Cut::Kerosene,
                midpoint(t.kerosene_range),
                t.kerosene_specific_gravity,
            ),
            (
                Cut::Middle,
                midpoint(t.middle_range),
                t.middle_specific_gravity,
            ),
            (
                Cut::Residue,
                midpoint(t.residue_range),
                t.residue_specific_gravity,
            ),
        ],
        t.crude_specific_gravity,
    )
}

fn sour_heavy() -> Result<TableMass, RefineError> {
    let t = &sourced()?.tables.sour_heavy;
    let g = &data::settings()?.gravity;
    unsplit(
        OilOrigin::SourHeavy,
        &[
            (Cut::Kerosene, t.kerosene, g.sour_kerosene),
            (Cut::Middle, t.middle, g.sour_middle),
            (Cut::Residue, t.residue, baume_light(t.residue_baume)),
        ],
        baume_light(t.crude_baume),
    )
}

fn retort_oil(origin: OilOrigin) -> Result<TableMass, RefineError> {
    let t = &sourced()?.tables.retort_oil;
    let s = data::settings()?;
    let crude = midpoint(t.crude_specific_gravity_range);
    let (finished, gravity) = masses(
        &[
            (
                Cut::Naphtha,
                t.naphtha,
                midpoint(t.naphtha_specific_gravity_range),
            ),
            (Cut::Kerosene, t.kerosene, s.gravity.retort_kerosene),
            (Cut::Heavy, t.heavy, s.gravity.retort_heavy),
        ],
        crude,
    );
    let wax = t.wax * s.gravity.wax / crude / 100.0;
    let loss = 1.0 - finished.values().sum::<f64>() - wax;
    let coke = midpoint(t.coke_range) / 100.0;
    // The still loss of the paraffinic table [analogy].
    let gas = sourced()?.tables.paraffinic.still_loss / 100.0;
    let tar_total = loss - coke - gas;
    if tar_total < 0.0 {
        return Err(RefineError::Data("retort oil loss too small".into()));
    }
    let cuts = washable(origin)?;
    let ratio = tar_total / washable_base(&finished, wax, &cuts);
    let tar = share_tar(&finished, wax, &cuts, ratio);
    Ok(TableMass {
        finished,
        wax,
        tar,
        coke,
        gas,
        gravity,
        wax_gravity: s.gravity.wax,
        crude_gravity: crude,
    })
}

/// The table of an oil.
pub fn table(origin: OilOrigin) -> Result<&'static TableMass, RefineError> {
    static D: OnceLock<Result<BTreeMap<OilOrigin, TableMass>, RefineError>> = OnceLock::new();
    let all = D
        .get_or_init(|| {
            Ok([
                (OilOrigin::Paraffinic, paraffinic()?),
                (OilOrigin::Naphthenic, naphthenic()?),
                (OilOrigin::SourHeavy, sour_heavy()?),
                (OilOrigin::Shale, retort_oil(OilOrigin::Shale)?),
                (OilOrigin::Cannel, retort_oil(OilOrigin::Cannel)?),
            ]
            .into())
        })
        .as_ref()
        .map_err(Clone::clone)?;
    all.get(&origin)
        .ok_or_else(|| RefineError::Data("no table".into()))
}

/// PET1e: slow (destructive) distillation of the paraffinic crude (Redwood II
/// p.39, volume percent read as the straight table; the coke by mass; the
/// naphtha at the straight naphtha's gravity, the residue and coke at the
/// middle of their ranges). The acid takes its set share of the liquid
/// products; what is left is the cracked gas.
pub fn cracking_table() -> Result<&'static TableMass, RefineError> {
    static D: OnceLock<Result<TableMass, RefineError>> = OnceLock::new();
    D.get_or_init(|| {
        let t = &sourced()?.tables.paraffinic_cracking;
        let straight = table(OilOrigin::Paraffinic)?;
        let naphtha_gravity = *straight
            .gravity
            .get(&Cut::Naphtha)
            .ok_or_else(|| RefineError::Data("naphtha gravity".into()))?;
        let crude = baume_light(t.crude_baume);
        let (finished, gravity) = masses(
            &[
                (Cut::Naphtha, t.naphtha, naphtha_gravity),
                (Cut::Kerosene, t.kerosene, baume_light(t.kerosene_baume)),
                (
                    Cut::Residue,
                    midpoint(t.residue_range),
                    baume_light(midpoint(t.residue_baume_range)),
                ),
            ],
            crude,
        );
        let coke = midpoint(t.coke_range) / 100.0;
        let tar = share_tar(
            &finished,
            0.0,
            &[Cut::Naphtha, Cut::Kerosene, Cut::Residue],
            data::settings()?.cracking.acid_tar_share,
        );
        let gas = 1.0 - finished.values().sum::<f64>() - tar.values().sum::<f64>() - coke;
        if gas < 0.0 {
            return Err(RefineError::Data("cracking table leaves no gas".into()));
        }
        Ok(TableMass {
            finished,
            wax: 0.0,
            tar,
            coke,
            gas,
            gravity,
            wax_gravity: data::settings()?.gravity.wax,
            crude_gravity: crude,
        })
    })
    .as_ref()
    .map_err(Clone::clone)
}

/// The parts of an oil of `origin` holding `elements_kg`. The paraffin and
/// the coke take their set compositions; everything else shares the rest of
/// the elements alike [simplification].
pub fn decompose(
    origin: OilOrigin,
    elements_kg: &BTreeMap<String, f64>,
) -> Result<Vec<Part>, RefineError> {
    by_table(origin, table(origin)?, false, elements_kg)
}

/// PET1e: the same elements as the products of slow distillation (the
/// paraffinic crude only).
pub fn decompose_cracked(elements_kg: &BTreeMap<String, f64>) -> Result<Vec<Part>, RefineError> {
    by_table(OilOrigin::Paraffinic, cracking_table()?, true, elements_kg)
}

fn by_table(
    origin: OilOrigin,
    t: &TableMass,
    cracked: bool,
    elements_kg: &BTreeMap<String, f64>,
) -> Result<Vec<Part>, RefineError> {
    let s = data::settings()?;
    let mass: f64 = elements_kg.values().sum();
    if !mass.is_finite() || mass <= 0.0 || elements_kg.values().any(|v| !v.is_finite() || *v < 0.0)
    {
        return refused("composition");
    }
    let (wax_mass, coke_mass) = (t.wax * mass, t.coke * mass);
    let mut rest = elements_kg.clone();
    for (composition, kg) in [
        (&s.composition.wax, wax_mass),
        (&s.composition.coke, coke_mass),
    ] {
        for (e, x) in composition {
            if kg > 0.0 {
                *rest.entry(e.clone()).or_default() -= x * kg;
            }
        }
    }
    if rest.values().any(|v| *v < -1e-12 * mass) {
        return refused("composition");
    }
    let rest_mass = mass - wax_mass - coke_mass;
    let share = |fraction: f64| -> BTreeMap<String, f64> {
        rest.iter()
            .map(|(e, kg)| (e.clone(), kg.max(0.0) * fraction * mass / rest_mass))
            .collect()
    };
    let part = |cut, class, elements_kg| Part {
        origin,
        cut,
        class,
        cracked,
        elements_kg,
    };
    let fixed = |composition: &BTreeMap<String, f64>, kg: f64| -> BTreeMap<String, f64> {
        composition
            .iter()
            .map(|(e, x)| (e.clone(), x * kg))
            .collect()
    };
    let mut lot = PetroleumLot::new(CRUDE_OIL_RECORD);
    for (&cut, &fraction) in &t.finished {
        lot.add_part(part(cut, Class::Oil, share(fraction)));
    }
    for (&cut, &fraction) in &t.tar {
        lot.add_part(part(cut, Class::Tar, share(fraction)));
    }
    lot.add_part(part(Cut::Gas, Class::Oil, share(t.gas)));
    lot.add_part(part(
        Cut::Heavy,
        Class::Wax,
        fixed(&s.composition.wax, wax_mass),
    ));
    lot.add_part(part(
        Cut::Coke,
        Class::Oil,
        fixed(&s.composition.coke, coke_mass),
    ));
    Ok(lot.parts)
}

/// `mass_kg` of crude oil of `origin` with these element mass fractions.
pub fn crude_lot(
    origin: OilOrigin,
    mass_kg: f64,
    fractions: &BTreeMap<String, f64>,
) -> Result<PetroleumLot, RefineError> {
    let sum: f64 = fractions.values().sum();
    if !origin.is_crude() || !(mass_kg > 0.0 && mass_kg.is_finite()) || (sum - 1.0).abs() > 1e-6 {
        return refused("composition");
    }
    let elements = fractions
        .iter()
        .map(|(e, x)| (e.clone(), x / sum * mass_kg))
        .collect();
    let mut lot = PetroleumLot::new(CRUDE_OIL_RECORD);
    lot.parts = decompose(origin, &elements)?;
    Ok(lot)
}

fn chemicals(record: &str, parts: &[(&str, f64)]) -> PetroleumLot {
    let mut lot = PetroleumLot::new(record);
    for &(formula, kg) in parts {
        lot.add_chemical(formula, kg);
    }
    lot
}

/// `kg` of sulphuric acid of H2SO4 mass fraction `strength`.
pub fn acid_lot(kg: f64, strength: f64) -> PetroleumLot {
    chemicals(
        ACID_RECORD,
        &[("H2SO4", kg * strength), ("H2O", kg * (1.0 - strength))],
    )
}

/// `kg` of caustic soda wash of NaOH mass fraction `strength`.
pub fn soda_lot(kg: f64, strength: f64) -> PetroleumLot {
    chemicals(
        SODA_RECORD,
        &[("NaOH", kg * strength), ("H2O", kg * (1.0 - strength))],
    )
}

pub fn water_lot(kg: f64) -> PetroleumLot {
    chemicals(WATER_RECORD, &[("H2O", kg)])
}
