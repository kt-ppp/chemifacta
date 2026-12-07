//! ELEC4b: the aluminium cell (Hall 1886, Heroult 1886): alumina dissolved in molten
//! cryolite, a carbon anode and a pad of liquid metal. The model, its provisional values and
//! the comparison with the historical cells are in `docs/process/ELEC4-1.md`.

pub mod bath;
pub mod cell;
pub mod lots;
pub mod params;
pub mod species;
pub mod thermo;
pub mod view;
pub mod works;

pub use cell::{
    BathTruth, SmelterCell, SmelterHeatReport, SmelterRunReport, SmelterStop, SmelterVoltage,
};
pub use species::{Inv, Sp};
