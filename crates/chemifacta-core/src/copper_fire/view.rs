//! What can be seen at the hearth: the surface of the bath and whether slag
//! lies on it. Nothing here names the composition.

use serde::{Deserialize, Serialize};

use super::hearth::FireHearth;
use crate::{electro::Error, element::ElementTable};

/// How the bath surface looks. The thresholds on the oxide activity are
/// [provisional]; the screen must not say why the surface looks so.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HearthSurface {
    /// Bright and clean.
    Bright,
    /// Dulled by an oxide skin.
    Dull,
    /// Crusted over with oxide.
    Crusted,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HearthView {
    pub temperature_k: f64,
    /// Metal and slag, kg (read on the balance of the furnace platform).
    pub metal_kg: f64,
    pub slag_kg: f64,
    pub surface: HearthSurface,
}

pub fn view_hearth(h: &FireHearth, e: &ElementTable) -> Result<HearthView, Error> {
    let slag_kg = h.slag_kg(e)?;
    let metal_kg = (h.mass_kg(e)? - slag_kg).max(0.0);
    let a = h.partition().activity;
    let surface = if slag_kg > 0.0 && a > 0.7 {
        HearthSurface::Crusted
    } else if a > 0.2 {
        HearthSurface::Dull
    } else {
        HearthSurface::Bright
    };
    Ok(HearthView {
        temperature_k: h.temperature_k,
        metal_kg,
        slag_kg,
        surface,
    })
}
