//! Straight distillation. The receivers change only at the rows of the oil's
//! yield table (plan A): `cuts` lists the upper row of each receiver, in the
//! order they come over; neighbouring rows may share a receiver, and the run
//! may stop early, leaving the rest in the still. The still loses the gas of
//! the oil in the same share as what has come over; coke and residue stay.
//!
//! PET1e: slow (destructive) distillation, on its own record, of the whole
//! paraffinic crude only: naphtha, then kerosene (its heavy vapours falling
//! back to be cracked), the residue run off from the still, the coke and the
//! cracked gas (see `stock::cracking_table`). Its heat is the straight run's
//! form, of what comes over and what is left hot; the cracking's own heat and
//! the longer firing are not counted [simplification].

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use super::{
    Cut, Heat, OilOrigin, PetroleumLot, REFERENCE_K, RefineError, audit, data, refused, require,
    stock, totals,
};
use crate::element::ElementTable;

pub const MIXED_RECORD: &str = "material.petroleum_mixed_distillate";
pub const STILL_RESIDUE_RECORD: &str = "material.petroleum_still_residue";
pub const LOSS_RECORD: &str = "material.petroleum_still_loss";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DistillSettings {
    /// The upper row of each receiver, in the order they come over.
    pub cuts: Vec<Cut>,
    /// PET1e 「ゆっくり蒸留する（分解）」: the cracking record's rows. Omitted
    /// when not.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub slow: bool,
}

/// The rows of a slow distillation, as the screens name them (the third is
/// the residue run off from the still).
pub const SLOW_CUTS: [Cut; 3] = [Cut::Naphtha, Cut::Kerosene, Cut::Heavy];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DistillRun {
    pub receivers: Vec<PetroleumLot>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub residue: Option<PetroleumLot>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vent: Option<PetroleumLot>,
    pub heat: Heat,
}

fn cut_upper_k(cut: Cut) -> Result<f64, RefineError> {
    data::settings()?
        .heat
        .cut_upper_c
        .get(cut.code())
        .map(|c| c + 273.15)
        .ok_or_else(|| RefineError::Data("cut temperature".into()))
}

/// Heat to bring `kg` of a cut over: its vapour from the middle of the cut's
/// range, condensed and cooled to 298.15 K.
fn distil_heat_j(cut: Cut, kg: f64) -> Result<f64, RefineError> {
    let heat = &data::settings()?.heat;
    let upper = cut_upper_k(cut)?;
    let lower = match Cut::DISTILLABLE.iter().position(|c| *c == cut) {
        Some(0) | None => REFERENCE_K,
        Some(i) => cut_upper_k(Cut::DISTILLABLE[i - 1])?,
    };
    let middle = (lower + upper) / 2.0;
    let latent = heat
        .latent_kj_per_kg
        .get(cut.code())
        .copied()
        .ok_or_else(|| RefineError::Data("latent heat".into()))?;
    Ok(kg * 1000.0 * (heat.oil_heat_capacity_kj_per_kg_k * (middle - REFERENCE_K) + latent))
}

/// The material of a lot made of these cuts.
pub fn record_of(lot: &PetroleumLot) -> String {
    let cuts: BTreeSet<Cut> = lot.parts.iter().map(|p| p.cut).collect();
    match cuts.iter().collect::<Vec<_>>().as_slice() {
        [one] => one.material().to_owned(),
        _ if cuts.iter().all(|c| c.is_distillable()) => MIXED_RECORD.to_owned(),
        _ => STILL_RESIDUE_RECORD.to_owned(),
    }
}

/// Distil `charge` (a crude, a retort oil, a distillate or a still's rest).
pub fn distill(
    charge: &PetroleumLot,
    settings: &DistillSettings,
) -> Result<DistillRun, RefineError> {
    if settings.slow {
        require(settings.cuts == SLOW_CUTS, "cut_order")?;
        return distill_slowly(charge);
    }
    let s = data::settings()?;
    // The acid left in a washed oil may be distilled with it; any other
    // chemical means this is not an oil.
    require(
        !charge.parts.is_empty() && charge.chemicals_kg.keys().all(|f| f == "H2SO4"),
        "not_oil",
    )?;
    let [low, high] = s.bench.still_charge_range_kg;
    let mass = charge.mass_kg();
    require(mass >= low - 1e-9 && mass <= high + 1e-9, "charge_range")?;
    let cuts = &settings.cuts;
    require(
        !cuts.is_empty()
            && cuts.iter().all(|c| c.is_distillable())
            && cuts.windows(2).all(|w| w[0] < w[1]),
        "cut_order",
    )?;
    require(cuts.iter().all(|c| charge.cut_kg(*c) > 0.0), "cut_absent")?;
    let last = *cuts.last().expect("checked non-empty");
    let distillable: f64 = charge
        .parts
        .iter()
        .filter(|p| p.cut.is_distillable())
        .map(|p| p.mass_kg())
        .sum();

    let mut receivers: Vec<PetroleumLot> = cuts
        .iter()
        .map(|_| PetroleumLot::new(MIXED_RECORD))
        .collect();
    let mut pot = PetroleumLot::new(STILL_RESIDUE_RECORD);
    let mut gas = PetroleumLot::new(LOSS_RECORD);
    let mut condenser = 0.0;
    let mut over = 0.0;
    for part in &charge.parts {
        if part.cut == Cut::Gas {
            gas.add_part(part.clone());
            continue;
        }
        match cuts.iter().position(|c| part.cut <= *c) {
            Some(i) if part.cut.is_distillable() => {
                over += part.mass_kg();
                condenser += distil_heat_j(part.cut, part.mass_kg())?;
                receivers[i].add_part(part.clone());
            }
            _ => pot.add_part(part.clone()),
        }
    }
    for (formula, &kg) in &charge.chemicals_kg {
        pot.add_chemical(formula, kg);
    }
    require(receivers.iter().all(|r| !r.is_empty()), "cut_absent")?;
    // The gas leaves in the share of the distillable oil that came over.
    let share = if distillable > 0.0 {
        (over / distillable).min(1.0)
    } else {
        0.0
    };
    let mut vent = None;
    if !gas.is_empty() {
        let (lost, kept) = if share >= 1.0 - 1e-12 {
            (gas, PetroleumLot::new(LOSS_RECORD))
        } else {
            gas.split(share)?
        };
        pot.merge(kept);
        vent = Some(lost);
    }
    for r in &mut receivers {
        r.record = record_of(r);
    }
    let residue = (!pot.is_empty()).then(|| {
        let mut pot = pot;
        pot.record = record_of(&pot);
        pot
    });
    // What stays hot: the pot at the last cut's end, and the gas that left.
    let end = cut_upper_k(last)?;
    let held = residue.as_ref().map_or(0.0, |r| {
        r.mass_kg() * 1000.0 * s.heat.oil_heat_capacity_kj_per_kg_k * (end - REFERENCE_K)
    }) + vent.as_ref().map_or(0.0, |v| {
        v.mass_kg() * 1000.0 * s.heat.gas_heat_capacity_kj_per_kg_k * (end - REFERENCE_K)
    });
    let run = DistillRun {
        receivers,
        residue,
        vent,
        heat: Heat::of(condenser, held),
    };
    let elements = ElementTable::builtin().map_err(|e| RefineError::Data(e.to_string()))?;
    let products: Vec<&PetroleumLot> = run
        .receivers
        .iter()
        .chain(run.residue.iter())
        .chain(run.vent.iter())
        .collect();
    audit(
        &totals(&[charge], &[], &elements)?,
        &totals(&products, &[], &elements)?,
    )?;
    Ok(run)
}

/// An oil lot's elements, kg.
fn elements_kg(oil: &PetroleumLot) -> std::collections::BTreeMap<String, f64> {
    let mut out = std::collections::BTreeMap::new();
    for part in &oil.parts {
        for (e, kg) in &part.elements_kg {
            *out.entry(e.clone()).or_default() += kg;
        }
    }
    out
}

/// Whether slow distillation has a record for `charge`: the paraffinic crude
/// as it comes from the ground, nothing taken from it or put in.
pub fn has_cracking_record(charge: &PetroleumLot) -> Result<bool, RefineError> {
    if charge.parts.is_empty()
        || !charge.chemicals_kg.is_empty()
        || charge
            .parts
            .iter()
            .any(|p| p.cracked || p.origin != OilOrigin::Paraffinic)
    {
        return Ok(false);
    }
    let whole = stock::decompose(OilOrigin::Paraffinic, &elements_kg(charge))?;
    let mass = charge.mass_kg();
    Ok(whole.len() == charge.parts.len()
        && whole
            .iter()
            .zip(&charge.parts)
            .all(|(a, b)| a.key() == b.key() && (a.mass_kg() - b.mass_kg()).abs() <= 1e-9 * mass))
}

/// PET1e 「ゆっくり蒸留する（分解）」: the receivers are the naphtha, the kerosene
/// and the residue run off (the record's rows), the coke stays and the
/// cracked gas leaves.
pub fn distill_slowly(charge: &PetroleumLot) -> Result<DistillRun, RefineError> {
    let s = data::settings()?;
    if !has_cracking_record(charge)? {
        return refused("no_cracking_record");
    }
    let [low, high] = s.bench.still_charge_range_kg;
    let mass = charge.mass_kg();
    require(mass >= low - 1e-9 && mass <= high + 1e-9, "charge_range")?;
    let mut naphtha = PetroleumLot::new(Cut::Naphtha.material());
    let mut kerosene = PetroleumLot::new(Cut::Kerosene.material());
    let mut residue = PetroleumLot::new(Cut::Residue.material());
    let mut coke = PetroleumLot::new(Cut::Coke.material());
    let mut gas = PetroleumLot::new(LOSS_RECORD);
    for part in stock::decompose_cracked(&elements_kg(charge))? {
        match part.cut {
            Cut::Naphtha => naphtha.add_part(part),
            Cut::Kerosene => kerosene.add_part(part),
            Cut::Residue => residue.add_part(part),
            Cut::Coke => coke.add_part(part),
            Cut::Gas => gas.add_part(part),
            Cut::Middle | Cut::Heavy => {
                return Err(RefineError::Data("cracking table row".into()));
            }
        }
    }
    let condenser = distil_heat_j(Cut::Naphtha, naphtha.mass_kg())?
        + distil_heat_j(Cut::Kerosene, kerosene.mass_kg())?;
    // What stays hot, to the heavy oil's end: the residue, the coke and the
    // gas that left.
    let end = cut_upper_k(Cut::Heavy)?;
    let held = (residue.mass_kg() + coke.mass_kg())
        * 1000.0
        * s.heat.oil_heat_capacity_kj_per_kg_k
        * (end - REFERENCE_K)
        + gas.mass_kg() * 1000.0 * s.heat.gas_heat_capacity_kj_per_kg_k * (end - REFERENCE_K);
    let run = DistillRun {
        receivers: vec![naphtha, kerosene, residue],
        residue: Some(coke),
        vent: Some(gas),
        heat: Heat::of(condenser, held),
    };
    let elements = ElementTable::builtin().map_err(|e| RefineError::Data(e.to_string()))?;
    let products: Vec<&PetroleumLot> = run
        .receivers
        .iter()
        .chain(run.residue.iter())
        .chain(run.vent.iter())
        .collect();
    audit(
        &totals(&[charge], &[], &elements)?,
        &totals(&products, &[], &elements)?,
    )?;
    Ok(run)
}

/// Bench time of a run: setting up, heating at the burner's working power,
/// changing receivers and cooling.
pub fn run_seconds(run: &DistillRun) -> Result<f64, RefineError> {
    let t = &data::settings()?.time;
    Ok(t.still_setup_s
        + run.heat.burner_j / t.heater_power_w
        + t.cut_switch_s * run.receivers.len() as f64
        + t.cooling_s)
}
