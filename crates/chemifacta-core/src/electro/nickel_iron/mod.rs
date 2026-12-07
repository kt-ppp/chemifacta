//! ADV1f-2: the nickel-iron cell and the making of its nickel hydroxide. The model, its provisional
//! values and the comparison with Bureau of Standards Circular 92 are in `docs/process/ADV1f.md`.

pub mod cell;
pub mod hydroxide;
pub mod lots;
pub mod params;
pub mod species;
pub mod view;

pub use cell::{
    NickelIronCell, NickelIronDirection, NickelIronRunReport, NickelIronStop, NickelIronVoltage,
};
pub use species::{Inv, Sp};
