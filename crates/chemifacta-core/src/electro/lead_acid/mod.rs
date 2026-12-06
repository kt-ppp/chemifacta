//! ADV1b: the lead-acid accumulator (Plante 1860, Faure 1881): a lead plate and a lead
//! dioxide plate in sulphuric acid. The model, its provisional values and the comparison
//! with Bureau of Standards Circular 92 are in `docs/process/ADV1b.md`.

pub mod cell;
pub mod electrolyte;
pub mod lots;
pub mod params;
pub mod species;
pub mod thermo;
pub mod view;

pub use cell::{
    AccumulatorCell, AccumulatorRunReport, AccumulatorStop, AccumulatorVoltage, AcidTruth,
    Direction,
};
pub use species::{Inv, Sp};
