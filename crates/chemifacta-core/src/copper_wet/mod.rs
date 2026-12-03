//! MET2a: the wet copper tank. Atacamite Cu2(OH)3Cl is leached by sulphuric
//! acid and the copper in the liquor is precipitated on iron (cementation);
//! one stirred tank holds both reaction families, so what happens follows the
//! species put in, not the name of a step. The model, its provisional values
//! and the sources are in `docs/process/MET2.md`.

pub mod assay;
pub mod lots;
pub mod params;
pub mod species;
pub mod tank;
pub mod view;

pub use lots::{Grind, IronForm};
pub use species::{Inv, Sp};
pub use tank::{Separation, TankRunReport, TankStop, WetTank};
pub use view::{WetLook, WetLotView, WetTankView};
