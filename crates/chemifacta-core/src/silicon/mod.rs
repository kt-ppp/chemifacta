//! ADV1d: silicon in the electric furnace (carbon reduction of quartz; the carbide of Acheson, 1893), its assay in hot
//! alkali, the chlorosilanes (Wohler and Buff 1857; Berzelius 1824) and their rectification. The model, its provisional
//! values and what could and could not be checked in a source are in `docs/process/ADV1d.md`. No text for the player
//! lives here.

pub mod assay;
pub mod chlorination;
pub mod furnace;
pub mod params;
pub mod rectify;
pub mod species;
pub mod thermo;
pub mod view;

pub use species::{Inv, Sp};
