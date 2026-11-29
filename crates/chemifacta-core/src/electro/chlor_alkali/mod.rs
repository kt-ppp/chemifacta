//! ELEC2b: diaphragm salt electrolysis (caustic soda, chlorine, hydrogen) and
//! the bleaching powder chamber.
//!
//! Only the sodium chloride-sodium hydroxide-water system of the diaphragm
//! cell is opened to chloride and to concentrated liquor: its conductivity is
//! from ICT vol. VI ([`crate::electro::ict`], 1-5.5 mol/L, 0-100 °C) and its
//! activities from the Pitzer model (pitzer.dat, ionic strength to 12
//! mol/kg). The ELEC1b cells keep refusing chloride and solutions above
//! 5 mol/kg. Outside the ranges the run is refused or stops.
//!
//! See `docs/process/ELEC2b.md` for the model, its provisional values and the
//! comparison with the historical cells.

pub mod assay;
pub mod bleach;
pub mod cell;
pub mod liquor;
pub mod lots;
pub mod params;
pub mod view;
pub mod works;

pub use cell::{
    AnodeMaterial, CompartmentState, DiaphragmCell, DiaphragmRunReport, DiaphragmStop,
    DiaphragmVoltage,
};
pub use liquor::{Liquor, Sludge};

pub use super::{
    CL_MINUS_RECORD, GRAPHITE_RECORD, H2_GAS_RECORD, NA_PLUS_RECORD, O2_GAS_RECORD,
    OH_MINUS_RECORD, STEAM_RECORD, WATER_RECORD,
};

// Record IDs in `data/ledger/` used by the diaphragm cell and the chamber.
pub const CHLORINE_RECORD: &str = "substance.chlorine";
pub const CHLORATE_RECORD: &str = "aqueous.chlorate_ion";
pub const HYPOCHLORITE_RECORD: &str = "substance.bleaching_powder_compound";
pub const CALCIUM_CHLORATE_RECORD: &str = "substance.calcium_chlorate";
pub const SALT_RECORD: &str = "species.legacy_020";
pub const CALCITE_RECORD: &str = "species.legacy_023";
pub const CALCIUM_HYDROXIDE_RECORD: &str = "species.legacy_025";
pub const CALCIUM_CHLORIDE_RECORD: &str = "species.legacy_026";
pub const CO2_RECORD: &str = "species.legacy_015";
pub const MAGNETITE_RECORD: &str = "substance.magnetite";
pub const IRON_RECORD: &str = "substance.iron";

// Material records of the lots.
pub const BRINE: &str = "material.common_salt_brine";
pub const ANOLYTE: &str = "material.diaphragm_anolyte";
pub const CATHOLYTE: &str = "material.diaphragm_catholyte";
pub const ANODE_GAS: &str = "material.chlor_alkali_anode_gas";
pub const CATHODE_GAS: &str = super::MATERIAL_ELECTROLYSIS_GAS;
pub const BLEACHING_POWDER: &str = "material.bleaching_powder";
pub const SLAKED_LIME: &str = "material.slaked_lime";
pub const MAGNETITE_ELECTRODE: &str = "material.magnetite_electrode";
pub const CARBON_ELECTRODE: &str = super::MATERIAL_GRAPHITE_ELECTRODE;
pub const IRON_ELECTRODE: &str = "material.iron_electrode";
