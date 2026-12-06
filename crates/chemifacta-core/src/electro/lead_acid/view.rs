//! What the bench sees of the accumulator and its materials: looks, bubbles and temperature,
//! never amounts, strengths or voltages.

use serde::{Deserialize, Serialize};

use super::{
    cell::AccumulatorCell,
    species::{ACID, Inv, LEAD_SHEET, LITHARGE, OIL_OF_VITRIOL, PASTED_PLATE, Sp},
};
use crate::{electro::Error, element::ElementTable, metallurgy::lot::Lot};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AccumulatorLook {
    ColorlessLiquid,
    /// Concentrated acid: heavy, oily.
    OilyColorlessLiquid,
    /// A sheet of lead, bright where cut.
    GreyLeadSheet,
    /// Litharge powder.
    YellowPowder,
    /// A grid with a pale paste.
    PalePastedPlate,
    /// A plate that is mostly grey lead.
    GreyPlate,
    /// A plate that is mostly dark brown lead dioxide.
    DarkBrownPlate,
    /// A plate coated with white lead sulphate.
    WhiteCoatedPlate,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct AccumulatorLotView {
    pub look: AccumulatorLook,
}

fn plate_look(inv: &Inv, elements: &ElementTable) -> Result<AccumulatorLook, Error> {
    let kg = |sp: Sp| -> Result<f64, Error> { Ok(inv.get(sp) * sp.kg_per_mol(elements)?) };
    let (pb, pbo, so4, o2) = (kg(Sp::Pb)?, kg(Sp::PbO)?, kg(Sp::PbSO4)?, kg(Sp::PbO2)?);
    let active = pbo + so4 + o2;
    Ok(if pbo > 0.5 * (active + pb) {
        AccumulatorLook::PalePastedPlate
    } else if o2 > 0.4 * active.max(1e-12) && o2 > 0.0 {
        AccumulatorLook::DarkBrownPlate
    } else if so4 > 0.5 * (so4 + pb + o2) {
        AccumulatorLook::WhiteCoatedPlate
    } else {
        AccumulatorLook::GreyPlate
    })
}

/// The look of a lot of the accumulator bench's materials, or `None` for other materials.
pub fn view_lot(lot: &Lot, elements: &ElementTable) -> Result<Option<AccumulatorLotView>, Error> {
    let look = match lot.material.as_str() {
        ACID => AccumulatorLook::ColorlessLiquid,
        OIL_OF_VITRIOL => AccumulatorLook::OilyColorlessLiquid,
        LEAD_SHEET => AccumulatorLook::GreyLeadSheet,
        LITHARGE => AccumulatorLook::YellowPowder,
        PASTED_PLATE => plate_look(&Inv::from_lot(lot)?, elements)?,
        _ => return Ok(None),
    };
    Ok(Some(AccumulatorLotView { look }))
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AccumulatorCellView {
    pub negative: AccumulatorLook,
    pub positive: AccumulatorLook,
    /// Bubbles rose from the plates during the last run.
    pub bubbling: bool,
    pub current_passed: bool,
    pub temperature_k: f64,
}

pub fn view_cell(
    cell: &AccumulatorCell,
    elements: &ElementTable,
) -> Result<AccumulatorCellView, Error> {
    Ok(AccumulatorCellView {
        negative: plate_look(&cell.negative, elements)?,
        positive: plate_look(&cell.positive, elements)?,
        bubbling: cell.last_gassing_share * cell.last_current_a > 1e-3,
        current_passed: cell.cumulative_charge_c > 0.0,
        temperature_k: cell.temperature_k,
    })
}
