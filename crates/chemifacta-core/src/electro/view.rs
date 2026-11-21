//! Player-safe qualitative visual observations for ELEC1b lots and cells.
//! Never exposes formulas, exact molarities, or hidden compositions.

use serde::{Deserialize, Serialize};

use super::{
    Amounts, Error,
    cell::{DaniellCell, ElectrolysisCell},
};
use crate::{element::ElementTable, metallurgy::lot::Lot};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AppearanceKind {
    SilveryWhiteMetal,
    RedBrownMetal,
    BlueGrayMetal,
    DullBlackRod,
    DeepBlueLiquid,
    PaleBlueLiquid,
    ColorlessLiquid,
    BlueCrystals,
    WhiteCrystals,
    ColorlessGas,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GasRateKind {
    None,
    GentleBubbling,
    BriskBubbling,
    VigorousBubbling,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ElecLotView {
    pub appearance: AppearanceKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ElecCellView {
    pub catholyte_color: AppearanceKind,
    pub anolyte_color: AppearanceKind,
    pub anode_metal: AppearanceKind,
    pub cathode_metal: AppearanceKind,
    pub cathode_gas: GasRateKind,
    pub anode_gas: GasRateKind,
    pub fresh_copper_deposit: bool,
    pub depleted: bool,
}

pub fn appearance_of_solution(a: &Amounts) -> AppearanceKind {
    if a.water <= 0.0 {
        return AppearanceKind::ColorlessGas;
    }
    let water_kg = a.water * 0.018_015;
    let cu_m = a.cu_2plus / water_kg;
    if cu_m >= 0.25 {
        AppearanceKind::DeepBlueLiquid
    } else if cu_m >= 0.005 {
        AppearanceKind::PaleBlueLiquid
    } else {
        AppearanceKind::ColorlessLiquid
    }
}

pub fn view_lot(lot: &Lot, elements: &ElementTable) -> Result<ElecLotView, Error> {
    lot.validate(elements)?;
    let a = Amounts::of(lot)?;
    let appearance = if a.platinum > 0.0 {
        AppearanceKind::SilveryWhiteMetal
    } else if a.copper > 0.0 {
        AppearanceKind::RedBrownMetal
    } else if a.zinc > 0.0 {
        AppearanceKind::BlueGrayMetal
    } else if a.graphite > 0.0 {
        AppearanceKind::DullBlackRod
    } else if a.chalcanthite > 0.0 || a.chalcocyanite > 0.0 {
        AppearanceKind::BlueCrystals
    } else if a.goslarite > 0.0 || a.zinkosite > 0.0 {
        AppearanceKind::WhiteCrystals
    } else if a.water > 0.0 {
        appearance_of_solution(&a)
    } else if a.hydrogen > 0.0 || a.oxygen > 0.0 || a.steam > 0.0 || a.nitrogen > 0.0 {
        AppearanceKind::ColorlessGas
    } else {
        return Err(Error::Input("empty or unsupported lot in electro view"));
    };
    Ok(ElecLotView { appearance })
}

pub fn gas_rate_from_mol_per_s(rate: f64) -> GasRateKind {
    if rate <= 1e-12 {
        GasRateKind::None
    } else if rate < 2e-6 {
        GasRateKind::GentleBubbling
    } else if rate < 2e-5 {
        GasRateKind::BriskBubbling
    } else {
        GasRateKind::VigorousBubbling
    }
}

pub fn view_daniell_cell(
    cell: &DaniellCell,
    elements: &ElementTable,
) -> Result<ElecCellView, Error> {
    cell.anode.validate(elements)?;
    cell.cathode.validate(elements)?;
    cell.anolyte.validate(elements)?;
    cell.catholyte.validate(elements)?;
    let an_a = Amounts::of(&cell.anode)?;
    let cat_a = Amounts::of(&cell.cathode)?;
    let anolyte_a = Amounts::of(&cell.anolyte)?;
    let catholyte_a = Amounts::of(&cell.catholyte)?;
    let depleted = an_a.zinc <= 1e-12 || catholyte_a.cu_2plus <= 1e-12;
    Ok(ElecCellView {
        catholyte_color: appearance_of_solution(&catholyte_a),
        anolyte_color: appearance_of_solution(&anolyte_a),
        anode_metal: if an_a.zinc > 0.0 {
            AppearanceKind::BlueGrayMetal
        } else {
            AppearanceKind::ColorlessLiquid
        },
        cathode_metal: if cat_a.copper > 0.0 {
            AppearanceKind::RedBrownMetal
        } else {
            AppearanceKind::SilveryWhiteMetal
        },
        cathode_gas: GasRateKind::None,
        anode_gas: GasRateKind::None,
        fresh_copper_deposit: cell.cumulative_cu_deposited_mol > 1e-9,
        depleted,
    })
}

pub fn view_electrolysis_cell(
    cell: &ElectrolysisCell,
    elements: &ElementTable,
) -> Result<ElecCellView, Error> {
    cell.anode.validate(elements)?;
    cell.cathode.validate(elements)?;
    cell.bath.validate(elements)?;
    let an = view_lot(&cell.anode, elements)?.appearance;
    let cat = view_lot(&cell.cathode, elements)?.appearance;
    let bath_a = Amounts::of(&cell.bath)?;
    let bath_c = appearance_of_solution(&bath_a);
    let cathode_appearance = if cell.cumulative_cu_deposited_mol > 1e-9 {
        AppearanceKind::RedBrownMetal
    } else {
        cat
    };
    Ok(ElecCellView {
        catholyte_color: bath_c,
        anolyte_color: bath_c,
        anode_metal: an,
        cathode_metal: cathode_appearance,
        cathode_gas: gas_rate_from_mol_per_s(cell.last_h2_rate_mol_per_s),
        anode_gas: gas_rate_from_mol_per_s(cell.last_o2_rate_mol_per_s),
        fresh_copper_deposit: cell.cumulative_cu_deposited_mol > 1e-9,
        depleted: bath_a.water <= 1e-12,
    })
}
