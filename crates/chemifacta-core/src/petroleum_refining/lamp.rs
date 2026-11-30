//! Gravity and the fire test.
//!
//! The fire test is only measured for one oil: the burning oil of the Table
//! LXXIV refinery (fire test 125 F, Redwood II p.44), and how benzine of
//! 65 B lowers it (Peckham p.219, oil No. 7: the measured fall applied to
//! this base [simplification], straight between the measured additions).
//! Other lamp oils, more naphtha than measured, or other cuts are refused.
//!
//! PET1e: cracked kerosene's fire test is its record's (110 F, Redwood II
//! p.39); a mix takes the two by their kerosene volumes, and the naphtha
//! lowers it as it lowers the straight oil [provisional].

use serde::{Deserialize, Serialize};

use super::{Cut, OilOrigin, Part, PetroleumLot, RefineError, data, refused, require, stock};

/// Specific gravity of a part: its cut's in its oil's table (a cracked
/// part's in the cracking table).
fn part_gravity(part: &Part) -> Result<f64, RefineError> {
    let t = if part.cracked {
        stock::cracking_table()?
    } else {
        stock::table(part.origin)?
    };
    if part.class == super::Class::Wax {
        return Ok(t.wax_gravity);
    }
    Ok(t.gravity
        .get(&part.cut)
        .copied()
        // Coke and gas have no volume of their own in a liquid.
        .unwrap_or(t.crude_gravity))
}

/// Litres of one part of a distillate, at its cut's gravity.
pub fn part_volume_l(part: &Part) -> Result<f64, RefineError> {
    Ok(part.mass_kg() / part_gravity(part)?)
}

/// Litres of the oil parts, volumes adding [simplification].
pub fn volume_l(oil: &PetroleumLot) -> Result<f64, RefineError> {
    require(!oil.parts.is_empty(), "not_oil")?;
    let crude = oil.parts.iter().any(|p| p.cut == Cut::Gas);
    let mut litres = 0.0;
    for part in &oil.parts {
        let gravity = if crude {
            // A crude still holding its gas has its crude's gravity.
            stock::table(part.origin)?.crude_gravity
        } else {
            part_gravity(part)?
        };
        litres += part.mass_kg() / gravity;
    }
    Ok(litres)
}

/// The specific gravity of an oil lot.
pub fn specific_gravity(oil: &PetroleumLot) -> Result<f64, RefineError> {
    require(!oil.parts.is_empty(), "not_oil")?;
    require(oil.parts.iter().any(|p| p.cut != Cut::Coke), "not_liquid")?;
    let mass: f64 = oil.parts.iter().map(Part::mass_kg).sum();
    Ok(mass / volume_l(oil)?)
}

/// The fire test, F, of the kerosene of a lamp oil with this share of it
/// cracked, before any naphtha.
pub fn base_burning_point_f(cracked_share: f64) -> Result<f64, RefineError> {
    let sourced = data::sourced()?;
    let straight = sourced.fire_test.base_burning_point_f;
    let cracked = sourced.tables.paraffinic_cracking.burning_point_f;
    Ok(straight + cracked_share.clamp(0.0, 1.0) * (cracked - straight))
}

fn fahrenheit_k(f: f64) -> f64 {
    (f - 32.0) * 5.0 / 9.0 + 273.15
}

/// The fall of the burning point, F, with `added` percent of naphtha added
/// to the oil, between the measured additions.
pub fn burning_point_fall_f(added: f64) -> Result<f64, RefineError> {
    let t = &data::sourced()?.fire_test;
    let nodes = &t.added_percent;
    require(
        added >= 0.0 && added <= nodes[nodes.len() - 1] + 1e-9,
        "fire_test_range",
    )?;
    let base = t.burning_point_f[0];
    let i = nodes
        .windows(2)
        .position(|w| added <= w[1])
        .unwrap_or(nodes.len() - 2);
    let x = (added - nodes[i]) / (nodes[i + 1] - nodes[i]);
    let fall = |k: usize| base - t.burning_point_f[k];
    Ok(fall(i) + x * (fall(i + 1) - fall(i)))
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FireTest {
    /// Naphtha added to the burning oil, percent by volume (truth).
    pub naphtha_added_percent: f64,
    pub burning_point_k: f64,
    /// The sample, burnt.
    pub burnt: PetroleumLot,
    pub rest: PetroleumLot,
}

/// Heat a sample of lamp oil until it takes fire and stays alight.
pub fn fire_test(oil: &PetroleumLot) -> Result<FireTest, RefineError> {
    let sample = data::settings()?.fire_test.sample_kg;
    require(!oil.parts.is_empty(), "not_oil")?;
    require(oil.chemicals_kg.keys().all(|f| f == "H2SO4"), "not_oil")?;
    require(
        oil.parts
            .iter()
            .all(|p| matches!(p.cut, Cut::Naphtha | Cut::Kerosene)),
        "not_lamp_oil",
    )?;
    if oil.parts.iter().any(|p| p.origin != OilOrigin::Paraffinic) {
        return refused("fire_test_unmeasured");
    }
    let volume = |cut: Cut| -> Result<f64, RefineError> {
        oil.parts
            .iter()
            .filter(|p| p.cut == cut)
            .try_fold(0.0, |sum, p| Ok(sum + p.mass_kg() / part_gravity(p)?))
    };
    let kerosene = volume(Cut::Kerosene)?;
    require(kerosene > 0.0, "not_lamp_oil")?;
    let added = volume(Cut::Naphtha)? / kerosene * 100.0;
    let cracked = oil
        .parts
        .iter()
        .filter(|p| p.cut == Cut::Kerosene && p.cracked)
        .try_fold(0.0, |sum, p| {
            Ok::<_, RefineError>(sum + p.mass_kg() / part_gravity(p)?)
        })?;
    let fall = burning_point_fall_f(added)?;
    require(oil.mass_kg() >= sample - 1e-9, "short")?;
    let (burnt, rest) = oil.take_kg(sample)?;
    let point = base_burning_point_f(cracked / kerosene)? - fall;
    Ok(FireTest {
        naphtha_added_percent: added,
        burning_point_k: fahrenheit_k(point),
        burnt,
        rest,
    })
}

/// Reading error of the fire test, K (half width and resolution).
pub fn fire_test_reading_k() -> Result<(f64, f64), RefineError> {
    let s = &data::settings()?.fire_test;
    Ok((
        s.resolution_f * 5.0 / 9.0,
        s.random_half_width_f * 5.0 / 9.0,
    ))
}
