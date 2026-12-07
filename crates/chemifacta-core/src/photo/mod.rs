//! ADV1c: photographic silver chloride (Talbot's salted paper, 1839; physical development with
//! ferrous sulphate, Archer and Hunt in the 1850s; fixing) and the silver mirror (Liebig, 1835).
//! The model, its provisional values and what could and could not be checked in a source are in
//! `docs/process/ADV1c.md`. No text for the player lives here.

pub mod bromine;
pub mod chem;
pub mod dry_params;
pub mod emulsion;
pub mod mirror;
pub mod params;
pub mod process;
pub mod sheet;
pub mod species;
pub mod view;

pub use chem::LightSource;
pub use emulsion::{Emulsion, PlateLayer};
pub use mirror::{MirrorReport, Reducer, silver_mirror};
pub use sheet::{
    CoatReport, ExposeReport, FitCurve, ImmerseReport, PhotoSheet, Substrate, characteristic_curve,
};
pub use species::{Inv, Sp};
