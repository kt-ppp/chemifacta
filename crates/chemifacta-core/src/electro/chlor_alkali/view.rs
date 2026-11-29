//! What the bench sees of the diaphragm cell and its materials: looks, solids
//! and temperature, never concentrations or amounts.

use serde::{Deserialize, Serialize};

use super::{
    ANODE_GAS, ANOLYTE, BLEACHING_POWDER, BRINE, CATHOLYTE, CHLORINE_RECORD, IRON_ELECTRODE,
    MAGNETITE_ELECTRODE, SALT_RECORD, SLAKED_LIME,
    bleach::LimeCharge,
    cell::{AnodeMaterial, DiaphragmCell},
    liquor::Liquor,
};
use crate::{
    electro::Error,
    element::ElementTable,
    metallurgy::lot::{Component, Lot},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChlorAlkaliLook {
    ColorlessLiquid,
    /// Anolyte that has held chlorine.
    YellowishLiquid,
    WhiteCrystals,
    WhitePowder,
    GreenishYellowGas,
    ColorlessGas,
    /// A magnetite anode.
    BlackCastSolid,
    IronSheet,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ChlorAlkaliLotView {
    pub look: ChlorAlkaliLook,
    pub undissolved_crystals: bool,
    pub black_particles: bool,
    /// A powder carrying much free water.
    pub damp: bool,
}

/// Free water above which a powder looks damp, mass fraction [provisional].
const DAMP_WATER_FRACTION: f64 = 0.1;

/// The look of a lot of the diaphragm cell's materials, or `None` for other
/// materials.
pub fn view_lot(lot: &Lot, elements: &ElementTable) -> Result<Option<ChlorAlkaliLotView>, Error> {
    let plain = |look| ChlorAlkaliLotView {
        look,
        undissolved_crystals: false,
        black_particles: false,
        damp: false,
    };
    let view = match lot.material.as_str() {
        BRINE | ANOLYTE | CATHOLYTE => {
            let (l, sludge) = Liquor::from_lot(lot, elements)?;
            ChlorAlkaliLotView {
                look: if lot.material == ANOLYTE {
                    ChlorAlkaliLook::YellowishLiquid
                } else {
                    ChlorAlkaliLook::ColorlessLiquid
                },
                undissolved_crystals: l.salt_solid_mol > 1e-9,
                black_particles: !sludge.is_empty(),
                damp: false,
            }
        }
        SALT_RECORD => plain(ChlorAlkaliLook::WhiteCrystals),
        SLAKED_LIME | BLEACHING_POWDER => {
            let c = LimeCharge::from_lot(lot, elements)?;
            let water = c.water_mol * super::params::molar_mass("H2O")?;
            ChlorAlkaliLotView {
                damp: water > DAMP_WATER_FRACTION * lot.mass_kg(elements)?,
                ..plain(ChlorAlkaliLook::WhitePowder)
            }
        }
        ANODE_GAS => {
            let mut total = 0.0;
            let mut chlorine = 0.0;
            for c in &lot.components {
                if let Component::Chemical {
                    record,
                    formula,
                    mol,
                    ..
                } = c
                    && formula != "H2O"
                {
                    total += mol;
                    if record == CHLORINE_RECORD {
                        chlorine += mol;
                    }
                }
            }
            plain(if chlorine > 0.2 * total {
                ChlorAlkaliLook::GreenishYellowGas
            } else {
                ChlorAlkaliLook::ColorlessGas
            })
        }
        MAGNETITE_ELECTRODE => plain(ChlorAlkaliLook::BlackCastSolid),
        IRON_ELECTRODE => plain(ChlorAlkaliLook::IronSheet),
        _ => return Ok(None),
    };
    Ok(Some(view))
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DiaphragmCellView {
    pub anode: AnodeMaterial,
    /// Crumbs of the anode lie in the anode box.
    pub anode_crumbling: bool,
    pub anolyte: ChlorAlkaliLook,
    pub salt_in_anode_box: bool,
    pub salt_in_cathode_chamber: bool,
    pub current_passed: bool,
    pub temperature_k: f64,
}

pub fn view_cell(cell: &DiaphragmCell) -> DiaphragmCellView {
    let used = cell.cumulative_charge_c > 0.0;
    DiaphragmCellView {
        anode: cell.anode_material,
        anode_crumbling: !cell.sludge.is_empty(),
        anolyte: if used {
            ChlorAlkaliLook::YellowishLiquid
        } else {
            ChlorAlkaliLook::ColorlessLiquid
        },
        salt_in_anode_box: cell.anolyte.salt_solid_mol > 1e-9,
        salt_in_cathode_chamber: cell.catholyte.salt_solid_mol > 1e-9,
        current_passed: used,
        temperature_k: cell.temperature_k,
    }
}
