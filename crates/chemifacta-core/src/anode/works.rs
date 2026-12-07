//! A day of the anode works: calcine the coke, knead it with pitch, press and bake.
//!
//! The volatiles of the calciner and the baking furnace burn with air and leave by the chimney;
//! their heat is not credited to the furnaces [simplification]. The packing carbon stays in the
//! works.

use super::{CARBON_ANODE, Error, Parts, bake, burn, calcine, mix, params::params};
use crate::{element::ElementTable, metallurgy::lot::Lot};

/// The warehouse item of the anodes.
pub const ANODE_ITEM: &str = "carbon_anode";
/// The chimney of the works.
pub const FLUE_PORT: &str = "anode-flue";

/// What the player sets of the works.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Setting {
    /// Share of pitch in the paste.
    pub binder: f64,
    /// Peak temperature of the baking furnace, K.
    pub baking_k: f64,
}

impl Setting {
    pub fn standard() -> Result<Self, Error> {
        let w = &params()?.works;
        Ok(Self {
            binder: w.binder,
            baking_k: w.baking_k,
        })
    }

    pub fn check(&self) -> Result<(), Error> {
        let p = params()?;
        if !(self.binder >= p.validity.binder_min && self.binder <= p.works.binder_max) {
            return Err(Error::Range("share of pitch in the paste"));
        }
        if !(self.baking_k >= p.works.baking_min_k && self.baking_k <= p.works.baking_max_k) {
            return Err(Error::Range("baking temperature of the works"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Day {
    pub anode: Lot,
    /// The burnt volatiles of both furnaces.
    pub flue: Lot,
    /// Oxygen the volatiles took from the air, mol.
    pub air_oxygen_mol: f64,
    /// Pitch kneaded in, kg.
    pub pitch_kg: f64,
    /// Heat of the fuel of both furnaces, J.
    pub fuel_j: f64,
}

/// The day that works up the whole of `coke`, taking as much of `pitch` as the paste needs
/// (`pitch` is a sample of the stock: only its composition matters).
pub fn run_day(coke: &Lot, pitch: &Lot, setting: Setting, e: &ElementTable) -> Result<Day, Error> {
    setting.check()?;
    let w = &params()?.works;
    let c = calcine(coke, w.calcination_k, w.calcination_s, e)?;
    let filler_kg = Parts::read(&c.coke, &["material.anode_carbon"], e)?.mass_kg(e)?;
    let sample_kg = Parts::pitch(pitch, e)?.mass_kg(e)?;
    if !(filler_kg > 0.0 && sample_kg > 0.0) {
        return Err(Error::Input("a paste needs filler and pitch"));
    }
    let pitch_kg = filler_kg * setting.binder / (1.0 - setting.binder);
    let green = mix(&c.coke, &pitch.scaled(pitch_kg / sample_kg), e)?;
    let baked = bake(&green, setting.baking_k, w.baking_s, e)?;
    if baked.anode.material != CARBON_ANODE {
        return Err(Error::Range(
            "the works' furnace leaves the anodes under-baked",
        ));
    }
    let (flue_a, o_a) = burn(&c.gas, e)?;
    let (flue_b, o_b) = burn(&baked.volatiles, e)?;
    let mut flue = flue_a;
    flue.components.extend(flue_b.components);
    Ok(Day {
        anode: baked.anode,
        flue,
        air_oxygen_mol: o_a + o_b,
        pitch_kg,
        fuel_j: c.heat.fuel_j + baked.heat.fuel_j,
    })
}
