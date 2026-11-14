//! Continuous mol/s streams, conservative unit operations and steady recycle.
//! Backend state is not a player knowledge boundary. See docs/process/M7.md.
#![forbid(unsafe_code)]

pub mod assay;
pub mod chemical_unit;
pub mod equipment;
pub mod flowsheet;
pub mod fuel;
pub mod lead_chamber;
pub mod model;
pub mod salt;
pub mod soda;
pub mod stream;
pub mod unit;

pub use equipment::{Dimensions, Scale};
pub use flowsheet::{Flowsheet, Node, SolveOptions, SteadyState};
pub use model::{ProcessError, ProcessModel};
pub use stream::{MassFlow, MolarFlow, Power, Stream};
pub use unit::{Unit, UnitResult};

pub mod brine_purification;
