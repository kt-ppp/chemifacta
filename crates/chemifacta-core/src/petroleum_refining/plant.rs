//! PET1d (docs/process/PET1d.md): the refinery's day from the bench's own
//! operations — the straight distillation at the tables' rows, some naphtha
//! blended into the lamp oil, the lamp oil washed with acid and soda, the
//! paraffin pressed from the chilled heavy oil — the lamp oil standard the
//! market buys by, and the recovery of the acid from the sludge.
//!
//! Every operation is linear in the charge, so a plant works out a unit
//! charge and scales it.

use serde::{Deserialize, Serialize};

use super::{
    Class, Cut, OilOrigin, PetroleumLot, RefineError, audit, data,
    distill::{self, DistillSettings},
    lamp, refused, require, stock, totals,
    treat::{self, SPENT_SODA_RECORD},
};
use crate::element::ElementTable;

/// What of the refinery's form changes what the oil gives.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RefineForm {
    /// The upper row of each receiver (kerosene among them, so that the lamp
    /// oil ends there).
    pub cuts: Vec<Cut>,
    /// The share of the naphtha receivers poured into the lamp oil, percent.
    pub naphtha_blend_percent: u32,
    /// Chill the heavy oil and press its paraffin out.
    pub press_wax: bool,
    /// PET1e 「ゆっくり蒸留する（分解）」: the record's rows (naphtha, kerosene and
    /// the residue), no paraffin; the crude must have the record.
    pub slow: bool,
}

impl RefineForm {
    pub fn check(&self) -> Result<(), RefineError> {
        require(
            !self.cuts.is_empty()
                && self.cuts.iter().all(|c| c.is_distillable())
                && self.cuts.windows(2).all(|w| w[0] < w[1]),
            "cut_order",
        )?;
        require(self.cuts.contains(&Cut::Kerosene), "no_kerosene_row")?;
        require(self.naphtha_blend_percent <= 100, "blend_range")
    }
}

/// A distilled charge, blended and pressed, before the washing.
#[derive(Debug, Clone, PartialEq)]
pub struct Fractions {
    /// The unwashed lamp oil.
    pub lamp: PetroleumLot,
    /// The naphtha not blended into it.
    pub naphtha: PetroleumLot,
    /// The paraffin scale pressed out.
    pub wax: PetroleumLot,
    /// The receivers after the lamp oil, pressed when the form asks.
    pub heavy: PetroleumLot,
    /// What stays in the still but the coke.
    pub residue: PetroleumLot,
    pub coke: PetroleumLot,
    /// The gas that is not condensed.
    pub vent: PetroleumLot,
    /// Heat the still's burner gives, J.
    pub distill_j: f64,
    /// Heat the chillers take out, J.
    pub chill_j: f64,
}

fn elements() -> Result<ElementTable, RefineError> {
    ElementTable::builtin().map_err(|e| RefineError::Data(e.to_string()))
}

/// Distil `charge` (a bench-sized unit of crude or retort oil), blend and
/// press. A receiver ends at the highest row the oil has in its range; rows
/// the oil has nothing for are left out.
pub fn fractions(charge: &PetroleumLot, form: &RefineForm) -> Result<Fractions, RefineError> {
    form.check()?;
    if form.slow {
        return slow_fractions(charge, form);
    }
    let mut lower = None;
    let mut cuts = Vec::new();
    for &c in &form.cuts {
        let top = charge
            .parts
            .iter()
            .map(|p| p.cut)
            .filter(|&p| p.is_distillable() && p <= c && lower.is_none_or(|l| p > l))
            .max();
        cuts.extend(top);
        lower = Some(c);
    }
    require(cuts.contains(&Cut::Kerosene), "no_kerosene_row")?;
    let run = distill::distill(
        charge,
        &DistillSettings {
            cuts: cuts.clone(),
            slow: false,
        },
    )?;
    let mut lamp = PetroleumLot::new(Cut::Kerosene.material());
    let mut naphtha = PetroleumLot::new(Cut::Naphtha.material());
    let mut heavy = PetroleumLot::new(distill::MIXED_RECORD);
    for (cut, receiver) in cuts.iter().zip(&run.receivers) {
        match cut {
            Cut::Naphtha => naphtha.merge(receiver.clone()),
            Cut::Kerosene => lamp.merge(receiver.clone()),
            _ => heavy.merge(receiver.clone()),
        }
    }
    let blend = f64::from(form.naphtha_blend_percent) / 100.0;
    if blend > 0.0 && !naphtha.is_empty() {
        let (into_lamp, rest) = naphtha.split(blend)?;
        lamp.merge(into_lamp);
        naphtha = rest;
    }
    heavy.record = distill::record_of(&heavy);

    let plant = data::settings()?.plant;
    let mut wax = PetroleumLot::new(treat::SCALE_RECORD);
    let mut chill_j = 0.0;
    // The bench's press, on the part of the heavy receivers it takes: the
    // heavy distillate (a middle oil drawn with it goes round the press).
    if form.press_wax {
        let mut stock = PetroleumLot::new(Cut::Heavy.material());
        let mut around = PetroleumLot::new(distill::MIXED_RECORD);
        for part in &heavy.parts {
            if part.cut == Cut::Heavy {
                stock.add_part(part.clone());
            } else {
                around.add_part(part.clone());
            }
        }
        if stock.class_kg(Class::Wax) > 0.0 {
            let pressed = treat::press(&stock, treat::chill_temperature_k()?)?;
            let heat = &data::settings()?.heat;
            chill_j = 1000.0
                * (stock.mass_kg()
                    * heat.oil_heat_capacity_kj_per_kg_k
                    * (plant.chill_start_k - treat::chill_temperature_k()?)
                    + pressed.scale.mass_kg() * heat.wax_latent_kj_per_kg);
            wax = pressed.scale;
            heavy = pressed.oil;
            if !around.is_empty() {
                heavy.merge(around);
                heavy.record = distill::MIXED_RECORD.into();
            }
        }
    }

    let pot = run
        .residue
        .unwrap_or_else(|| PetroleumLot::new(distill::STILL_RESIDUE_RECORD));
    let mut residue = PetroleumLot::new(Cut::Residue.material());
    let mut coke = PetroleumLot::new(Cut::Coke.material());
    for part in &pot.parts {
        if part.cut == Cut::Coke {
            coke.add_part(part.clone());
        } else {
            residue.add_part(part.clone());
        }
    }
    // A straight run leaves no chemicals in the still.
    require(pot.chemicals_kg.is_empty(), "not_oil")?;
    if !residue.is_empty() {
        residue.record = distill::record_of(&residue);
    }
    let vent = run
        .vent
        .unwrap_or_else(|| PetroleumLot::new(distill::LOSS_RECORD));
    let out = Fractions {
        lamp,
        naphtha,
        wax,
        heavy,
        residue,
        coke,
        vent,
        distill_j: run.heat.burner_j,
        chill_j,
    };
    let table = elements()?;
    audit(
        &totals(&[charge], &[], &table)?,
        &totals(
            &[
                &out.lamp,
                &out.naphtha,
                &out.wax,
                &out.heavy,
                &out.residue,
                &out.coke,
                &out.vent,
            ],
            &[],
            &table,
        )?,
    )?;
    Ok(out)
}

/// PET1e: the unit charge through slow distillation, with the naphtha blend.
fn slow_fractions(charge: &PetroleumLot, form: &RefineForm) -> Result<Fractions, RefineError> {
    let run = distill::distill_slowly(charge)?;
    let [naphtha, kerosene, residue] = <[PetroleumLot; 3]>::try_from(run.receivers)
        .map_err(|_| RefineError::Data("cracking receivers".into()))?;
    let mut lamp = PetroleumLot::new(Cut::Kerosene.material());
    lamp.merge(kerosene);
    let mut naphtha = naphtha;
    let blend = f64::from(form.naphtha_blend_percent) / 100.0;
    if blend > 0.0 && !naphtha.is_empty() {
        let (into_lamp, rest) = naphtha.split(blend)?;
        lamp.merge(into_lamp);
        naphtha = rest;
    }
    let out = Fractions {
        lamp,
        naphtha,
        wax: PetroleumLot::new(treat::SCALE_RECORD),
        heavy: PetroleumLot::new(distill::MIXED_RECORD),
        residue,
        coke: run
            .residue
            .unwrap_or_else(|| PetroleumLot::new(Cut::Coke.material())),
        vent: run
            .vent
            .unwrap_or_else(|| PetroleumLot::new(distill::LOSS_RECORD)),
        distill_j: run.heat.burner_j,
        chill_j: 0.0,
    };
    let table = elements()?;
    audit(
        &totals(&[charge], &[], &table)?,
        &totals(
            &[&out.lamp, &out.naphtha, &out.residue, &out.coke, &out.vent],
            &[],
            &table,
        )?,
    )?;
    Ok(out)
}

/// The H2SO4 the acid wash of `lamp` takes, kg: the low end of the sourced
/// doses (0 when there is nothing the acid takes).
pub fn wash_h2so4_kg(lamp_oil: &PetroleumLot) -> Result<f64, RefineError> {
    if lamp_oil.class_kg(Class::Tar) <= 0.0 {
        return Ok(0.0);
    }
    Ok(treat::acid_dose_range()?[0] * lamp::volume_l(lamp_oil)?)
}

/// The lamp oil after the acid and the soda.
#[derive(Debug, Clone, PartialEq)]
pub struct Washing {
    /// The washed, neutralized oil.
    pub oil: PetroleumLot,
    /// Tar, the acid not left in the oil, and the acid's water.
    pub sludge: PetroleumLot,
    /// The acid left in the oil, which the soda neutralizes, kg H2SO4.
    pub residual_h2so4_kg: f64,
    /// NaOH of the soda wash, kg.
    pub soda_naoh_kg: f64,
    /// The water of the soda wash at the sourced strength, kg.
    pub soda_water_kg: f64,
    /// What the soda wash leaves (Na2SO4, the NaOH not used, water).
    pub spent: PetroleumLot,
}

/// Wash `lamp_oil` with acid of H2SO4 mass fraction `strength`, then with the
/// caustic soda solution, both at the low end of the sourced doses.
pub fn wash_lamp(lamp_oil: &PetroleumLot, strength: f64) -> Result<Washing, RefineError> {
    let h2so4 = wash_h2so4_kg(lamp_oil)?;
    if h2so4 == 0.0 {
        return Ok(Washing {
            oil: lamp_oil.clone(),
            sludge: PetroleumLot::new(treat::SLUDGE_RECORD),
            residual_h2so4_kg: 0.0,
            soda_naoh_kg: 0.0,
            soda_water_kg: 0.0,
            spent: PetroleumLot::new(SPENT_SODA_RECORD),
        });
    }
    let acid = stock::acid_lot(h2so4 / strength, strength);
    let washed = treat::wash_acid(lamp_oil, &acid, acid.mass_kg())?;
    let residual = washed.oil.chemical_kg("H2SO4");
    let s = &data::settings()?.treatment;
    let naoh = treat::soda_dose_range()?[0] * lamp::volume_l(&washed.oil)?;
    let soda = stock::soda_lot(naoh / s.soda_mass_fraction, s.soda_mass_fraction);
    let neutral = treat::wash_soda(&washed.oil, &soda, soda.mass_kg())?;
    Ok(Washing {
        oil: neutral.oil,
        sludge: washed.sludge,
        residual_h2so4_kg: residual,
        soda_naoh_kg: naoh,
        soda_water_kg: soda.chemical_kg("H2O"),
        spent: neutral.spent,
    })
}

/// The volumes of a lamp oil's naphtha and kerosene, L, which blend
/// [simplification], and whether any of it has no measured fire test.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LampVolumes {
    pub naphtha_l: f64,
    pub kerosene_l: f64,
    /// Litres from oils other than the paraffinic crude.
    pub unmeasured_l: f64,
    /// PET1e: the cracked kerosene among the kerosene, L.
    #[serde(default)]
    pub cracked_kerosene_l: f64,
}

pub fn lamp_volumes(oil: &PetroleumLot) -> Result<LampVolumes, RefineError> {
    require(
        oil.parts
            .iter()
            .all(|p| matches!(p.cut, Cut::Naphtha | Cut::Kerosene)),
        "not_lamp_oil",
    )?;
    let mut out = LampVolumes::default();
    for part in &oil.parts {
        let litres = lamp::part_volume_l(part)?;
        match part.cut {
            Cut::Naphtha => out.naphtha_l += litres,
            _ => {
                out.kerosene_l += litres;
                if part.cracked {
                    out.cracked_kerosene_l += litres;
                }
            }
        }
        if part.origin != OilOrigin::Paraffinic {
            out.unmeasured_l += litres;
        }
    }
    Ok(out)
}

/// What the market reads of a lamp oil.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LampGrade {
    /// Naphtha, percent by volume of the kerosene (truth).
    pub naphtha_percent: f64,
    /// The burning point, K, where it is measured (paraffinic oil within the
    /// measured additions).
    pub burning_point_k: Option<f64>,
    /// Whether it meets the standard. Unmeasured oils are judged by the same
    /// naphtha share, by analogy [provisional].
    pub passes: bool,
}

/// The largest naphtha share, percent of the kerosene by volume, at which the
/// measured fall keeps the straight burning oil at the standard.
pub fn naphtha_limit_percent() -> Result<f64, RefineError> {
    limit_percent(data::sourced()?.fire_test.base_burning_point_f)
}

/// The same for a kerosene whose fire test is `base_f` before any naphtha (0
/// when it is at the standard already).
fn limit_percent(base_f: f64) -> Result<f64, RefineError> {
    let sourced = data::sourced()?;
    let fall = base_f - sourced.lamp_standard.burning_point_f;
    if fall <= 1e-9 {
        return Ok(0.0);
    }
    // The fall is linear between the measured additions and rises with them.
    let nodes = &sourced.fire_test.added_percent;
    let at = |i: usize| lamp::burning_point_fall_f(nodes[i]);
    for i in 0..nodes.len() - 1 {
        let (a, b) = (at(i)?, at(i + 1)?);
        if fall <= b {
            return Ok(nodes[i] + (fall - a) / (b - a) * (nodes[i + 1] - nodes[i]));
        }
    }
    Err(RefineError::Data("lamp standard".into()))
}

/// The standard's burning point, K.
pub fn standard_burning_point_k() -> Result<f64, RefineError> {
    let f = data::sourced()?.lamp_standard.burning_point_f;
    Ok((f - 32.0) * 5.0 / 9.0 + 273.15)
}

pub fn grade(volumes: &LampVolumes) -> Result<LampGrade, RefineError> {
    if !(volumes.kerosene_l > 0.0 && volumes.naphtha_l >= 0.0) {
        return refused("not_lamp_oil");
    }
    let percent = volumes.naphtha_l / volumes.kerosene_l * 100.0;
    let nodes = &data::sourced()?.fire_test.added_percent;
    let measured = volumes.unmeasured_l <= 1e-9 * volumes.kerosene_l
        && percent <= nodes[nodes.len() - 1] + 1e-9;
    let base = lamp::base_burning_point_f(volumes.cracked_kerosene_l / volumes.kerosene_l)?;
    let burning_point_k = if measured {
        let point = base - lamp::burning_point_fall_f(percent)?;
        Some((point - 32.0) * 5.0 / 9.0 + 273.15)
    } else {
        None
    };
    Ok(LampGrade {
        naphtha_percent: percent,
        burning_point_k,
        passes: percent <= limit_percent(base)? + 1e-9,
    })
}

/// The recovery of the acid of a sludge.
#[derive(Debug, Clone, PartialEq)]
pub struct Recovery {
    /// River water that thins the sludge, kg.
    pub dilution_water_kg: f64,
    /// The acid boiled down: H2SO4 and water, kg.
    pub acid_h2so4_kg: f64,
    pub acid_water_kg: f64,
    /// Water boiled off, kg.
    pub evaporated_kg: f64,
    /// Heat the pans take, J.
    pub heat_j: f64,
    /// The tar with the acid and water not recovered, to the dump.
    pub dump: PetroleumLot,
}

pub fn recover_acid(sludge: &PetroleumLot) -> Result<Recovery, RefineError> {
    let s = data::settings()?;
    let p = s.plant;
    let acid = sludge.chemical_kg("H2SO4");
    require(
        acid > 0.0
            && sludge
                .chemicals_kg
                .keys()
                .all(|f| f == "H2SO4" || f == "H2O"),
        "not_sludge",
    )?;
    let water = sludge.chemical_kg("H2O");
    let thinned =
        water.max(acid * (1.0 - p.recovery_dilute_mass_fraction) / p.recovery_dilute_mass_fraction);
    let share = p.recovery_h2so4_share;
    let product_h2so4 = acid * share;
    let product_water = (product_h2so4 * (1.0 - p.recovery_product_mass_fraction)
        / p.recovery_product_mass_fraction)
        .min(thinned * share);
    let evaporated = thinned * share - product_water;
    let mut dump = PetroleumLot::new(treat::SLUDGE_RECORD);
    for part in &sludge.parts {
        dump.add_part(part.clone());
    }
    dump.add_chemical("H2SO4", acid - product_h2so4);
    dump.add_chemical("H2O", thinned * (1.0 - share));
    let heat = &s.heat;
    let heat_j = 1000.0
        * evaporated
        * (heat.water_heat_capacity_kj_per_kg_k * (373.15 - p.recovery_water_start_k)
            + heat.water_latent_kj_per_kg);
    Ok(Recovery {
        dilution_water_kg: thinned - water,
        acid_h2so4_kg: product_h2so4,
        acid_water_kg: product_water,
        evaporated_kg: evaporated,
        heat_j,
        dump,
    })
}
