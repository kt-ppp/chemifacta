//! ELEC3b: electrolytic copper refining (crude copper anode, copper sulphate
//! and sulphuric acid bath, refined copper on a cathode sheet). The model,
//! its provisional values and the comparison with Ulke (1903) are in
//! `docs/process/ELEC3b.md`.

pub mod assay;
pub mod bleed;
pub mod cell;
pub mod lots;
pub mod params;
pub mod species;
pub mod view;

pub use cell::{
    BathConcentrations, RefiningCell, RefiningRunReport, RefiningStop, RefiningVoltage,
};
pub use lots::AnodeGradeName;
pub use species::{Inv, Sp};

pub use view::{CathodeSurface, RefiningCellView, RefiningLook, RefiningLotView, RefiningWarning};
