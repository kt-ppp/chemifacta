//! MET2b-1: the fire-refining hearth of copper. Cement copper (and later
//! blister) is melted, blown with air so that the base metals go into a
//! slag, skimmed, poled to take the oxygen out again and cast into anodes
//! that the ELEC3b refining cell takes as they are. One equilibrium model
//! holds all of it: what is oxidised follows the oxygen in the bath and the
//! exchange equilibria `M + nu Cu2O = MOnu + 2 nu Cu`, not the name of a step.
//! The model, its provisional values and the sources are in
//! `docs/process/MET2.md` (chapter 14).

pub mod assay;
pub mod hearth;
pub mod lots;
pub mod params;
pub mod view;

pub use hearth::{ChargeReport, FireHearth, Imp, Partition, PoleReport, RunReport, SkimReport};
pub use view::{HearthSurface, HearthView};

/// Ledger materials of the lots of this bench (`data/ledger/met2b.toml`).
pub const SLAG: &str = "material.copper_fire_slag";
pub const FLUX: &str = "material.copper_fire_flux";
pub const POLE_WOOD: &str = "material.copper_pole_wood";
pub const CEMENT_STOCK: &str = "material.copper_fire_cement_stock";
/// Existing materials the bench uses.
pub const CHARCOAL: &str = "material.charcoal";
pub use crate::electro::copper_refining::species::CRUDE_ANODE as ANODE;
