//! Starch washed out of the tuber (Wiley 1900): rasping and screening, settling and washing in
//! tanks, and drying. A finer rasp frees more starch and passes more fibre through the screen;
//! washing the settled starch again takes the impurities out and loses a little starch.
//!
//! The tuber is FERM1's lot and the dried starch is the same warehouse item as FERM1's works
//! makes. [simplification] The starch grains are unchanged.

use super::*;
use crate::fermentation::{ASH_LABEL, REMAINDER_LABEL, STARCH_POLYMER, works as ferm};

pub use super::gelatin::Split;

/// Rasp the tubers and wash the starch through the screen: the starch milk goes on, the pulp
/// leaves.
pub fn rasp(tuber: &Lot, water: &Lot, fineness: f64) -> Result<Split, ProvisionError> {
    let s = settings()?;
    let p = &s.starch;
    range(fineness, s.ranges.fineness, "fineness_out_of_range")?;
    let mut pulp = mix_of(tuber, &[ferm::TUBER_ITEM])?;
    require(pulp.matrix_kg(STARCH_POLYMER) > 0.0, "no_starch")?;
    let tuber_kg = pulp.total_kg()?;
    let mut milk = water_in(Some(water))?;
    let wash = milk.water_kg()?;
    require(wash > 0.0, "no_water")?;

    let carried = wash / (wash + p.water_half * tuber_kg);
    let freed = (p.freed_base + p.freed_rise * fineness) * carried;
    pulp.move_matrix(&mut milk, STARCH_POLYMER, freed);
    let through = p.soluble_remainder + p.fibre_base + p.fibre_rise * fineness;
    pulp.move_matrix(&mut milk, REMAINDER_LABEL, through * carried);
    pulp.move_unresolved(&mut milk, ASH_LABEL, p.soluble_ash * carried);
    // The pulp keeps its own share of water; the rest runs through with the milk.
    let solids = pulp.dry_kg()?;
    let water_all = pulp.water_kg()? + milk.water_kg()?;
    let held = (solids * p.pulp_water_per_kg).min(pulp.water_kg()?);
    let own = pulp.water_kg()?;
    require(own > 0.0 && water_all > held, "no_water")?;
    pulp.move_chemical(&mut milk, WATER, 1.0 - held / own);

    let kept = milk.lot(STARCH_MILK_MATERIAL, "ferm3:starch_milk");
    let drawn = pulp.lot(STARCH_PULP_MATERIAL, "ferm3:starch_pulp");
    audit(&[tuber, water], &[&kept, &drawn])?;
    Ok(Split {
        kept,
        drawn,
        heat_j: 0.0,
    })
}

/// Let the starch settle, draw off the water, and wash it again as often as asked.
pub fn settle(
    milk: &Lot,
    water: Option<&Lot>,
    hours: f64,
    washings: u8,
) -> Result<Split, ProvisionError> {
    let s = settings()?;
    let p = &s.starch;
    range(hours, s.ranges.settle_hours, "hours_out_of_range")?;
    range(
        f64::from(washings),
        s.ranges.washings,
        "washings_out_of_range",
    )?;
    let mut rest = mix_of(milk, &[STARCH_MILK_MATERIAL])?;
    require(rest.matrix_kg(STARCH_POLYMER) > 0.0, "no_starch")?;
    let wash = water_in(water)?;
    let needed = rest.matrix_kg(STARCH_POLYMER) * p.wash_water_per_kg_starch * f64::from(washings);
    require(wash.water_kg()? + 1e-9 >= needed, "not_enough_water")?;

    let settled = 1.0 - (-hours / p.settle_hours).exp();
    let mut cake = Mix::default();
    rest.move_matrix(&mut cake, STARCH_POLYMER, settled);
    let fibre_share =
        p.fibre_settles * settled * p.fibre_left_per_washing.powi(i32::from(washings));
    rest.move_matrix(&mut cake, REMAINDER_LABEL, fibre_share);
    let lost = 1.0 - (1.0 - p.starch_loss_per_washing).powi(i32::from(washings));
    cake.move_matrix(&mut rest, STARCH_POLYMER, lost);

    // The cake's water carries dissolved matter, diluted by each washing.
    let starch = cake.matrix_kg(STARCH_POLYMER);
    let cake_water = starch * p.cake_moisture / (1.0 - p.cake_moisture);
    let water_all = rest.water_kg()?;
    require(water_all > cake_water, "no_water")?;
    let mut carried = cake_water / water_all;
    for _ in 0..washings {
        let each = starch * p.wash_water_per_kg_starch;
        carried *= cake_water / (cake_water + each);
    }
    rest.move_unresolved(&mut cake, ASH_LABEL, carried);
    rest.move_chemical(&mut cake, WATER, cake_water / water_all);
    rest.merge(&wash);

    let kept = cake.lot(STARCH_CAKE_MATERIAL, "ferm3:starch_cake");
    let drawn = rest.lot(WASTE_MATERIAL, "ferm3:starch_water");
    let mut inputs = vec![milk];
    inputs.extend(water);
    audit(&inputs, &[&kept, &drawn])?;
    Ok(Split {
        kept,
        drawn,
        heat_j: 0.0,
    })
}

/// Dry the cake in warm air; too warm and the starch turns to paste.
pub fn dry(cake: &Lot, air_k: f64) -> Result<Split, ProvisionError> {
    let s = settings()?;
    let p = &s.starch;
    range(air_k, s.ranges.starch_air_k, "temperature_out_of_range")?;
    require(air_k < p.paste_k, "starch_pastes")?;
    let mut m = mix_of(cake, &[STARCH_CAKE_MATERIAL])?;
    let dry = m.dry_kg()?;
    let target = dry * p.dried_moisture / (1.0 - p.dried_moisture);
    let water = m.water_kg()?;
    require(water > target, "already_dry")?;
    let mut vapour = Mix::default();
    m.move_chemical(&mut vapour, WATER, (water - target) / water);
    let boiled = vapour.water_kg()?;
    let kept = m.lot(ferm::DRIED_STARCH_ITEM, "ferm3:starch");
    let drawn = vapour.lot(VAPOUR_MATERIAL, "ferm3:starch_dryer");
    audit(&[cake], &[&kept, &drawn])?;
    Ok(Split {
        kept,
        drawn,
        heat_j: boiled * s.evaporate.latent_j_per_kg,
    })
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Quality {
    pub ash: f64,
    pub moisture: f64,
    /// Fibre and protein, mass fraction.
    pub remainder: f64,
}

pub fn quality(lot: &Lot) -> Result<Quality, ProvisionError> {
    let m = mix_of(
        lot,
        &[
            ferm::DRIED_STARCH_ITEM,
            STARCH_CAKE_MATERIAL,
            STARCH_MILK_MATERIAL,
        ],
    )?;
    let total = m.total_kg()?;
    Ok(Quality {
        ash: m.unresolved_of(ASH_LABEL) / total,
        moisture: m.water_kg()? / total,
        remainder: m.matrix_kg(REMAINDER_LABEL) / total,
    })
}

/// Whether a lot passes as starch for sale: the pharmacopoeia's ash, little fibre, dry.
pub fn passes(q: &Quality) -> Result<bool, ProvisionError> {
    let s = settings()?;
    Ok(q.ash <= s.sourced.starch_ash_max
        && q.remainder <= s.starch.dried_remainder_max
        && q.moisture <= s.starch.dried_moisture + 1e-9)
}
