//! ADV1f-1: the Leclanche cell (1866): a zinc can, sal ammoniac and zinc chloride, and manganese
//! dioxide with ground carbon. The model, its provisional values and the comparison with Bureau of
//! Standards Circular 79 are in `docs/process/ADV1f.md`.

pub mod cell;
pub mod lots;
pub mod params;
pub mod species;
pub mod thermo;
pub mod view;

pub use cell::{DryCell, DryCellRunReport, DryCellStop, DryCellVoltage};
pub use species::{Inv, Sp};
