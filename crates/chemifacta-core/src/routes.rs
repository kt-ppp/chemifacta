//! PH3c (docs/design/ph3-routes.md, docs/process/PH3a.md 4): the historical
//! routes of the goods, as data (`data/process/routes.toml`). Player reference
//! material: it unlocks nothing and holds no temperature, ratio, yield, purity
//! or scale. Keys only; the screens word them.

use std::{collections::BTreeSet, sync::OnceLock};

use serde::Deserialize;

pub const ROUTES_TOML: &str = include_str!("../../../data/process/routes.toml");

/// Which of a facility's settings makes it this step's facility.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FacilitySetting {
    /// A saltworks that cleans its brine first.
    PurifiedBrine,
    /// A soda works by the sulfate (Leblanc) method.
    Sulfate,
    /// A soda works by the ammonia (Solvay) method.
    Ammonia,
    SaltCure,
    VinegarCure,
    Crucible,
    Regenerative,
    Charcoal,
    Coke,
    HotBlast,
    /// An ammonia works on the hydrogen of electrolysis.
    Electrolysis,
    /// An ammonia works on the gas of coke.
    CoalGas,
    Retort,
    Oxidation,
}

/// A facility of the world: a works kind, or `saltworks`, `soda_works`,
/// `sulfuric_works`, `limestone_mine` (the planet crate resolves it).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FacilityRef {
    pub kind: String,
    #[serde(default)]
    pub setting: Option<FacilitySetting>,
}

/// Where in a notebook record the four columns of the table are read. Field
/// paths (dot separated) of the step's operations.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StepMeasure {
    /// A temperature, K.
    #[serde(default)]
    pub temperature: Vec<String>,
    /// Two amounts of one operation: the first over the second.
    #[serde(default)]
    pub ratio: Option<[String; 2]>,
    /// The lot the step makes (a field naming it).
    #[serde(default)]
    pub product: Option<String>,
    /// The mass fed, kg (a field of the operation).
    #[serde(default)]
    pub feed_kg: Option<String>,
    /// The lot fed, whose weighing gives the mass fed (a field naming it).
    #[serde(default)]
    pub feed_lot: Option<String>,
    /// Operations whose reading is a yield the player calculated.
    #[serde(default)]
    pub yield_ops: Vec<String>,
    /// Operations whose reading is the purity of the product.
    #[serde(default)]
    pub purity_ops: Vec<String>,
}

/// An operation that means the step was tried: its name, and for operations
/// several steps share, what has to be put in.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StepOp {
    /// The `PlayerOperation` name (`Provision.Cure` for a provision step).
    pub op: String,
    /// The field whose lot has to come from one of `from` (name prefixes).
    #[serde(default)]
    pub field: Option<String>,
    #[serde(default)]
    pub from: Vec<String>,
    /// A field that has to be a mass above zero.
    #[serde(default)]
    pub positive: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RouteStep {
    pub key: String,
    #[serde(default)]
    pub inputs: Vec<String>,
    pub outputs: Vec<String>,
    /// The experiment screen (None: no bench yet).
    #[serde(default)]
    pub screen: Option<String>,
    #[serde(default)]
    pub tab: Option<String>,
    #[serde(default)]
    pub bench: Vec<StepOp>,
    /// Operations of a pilot run.
    #[serde(default)]
    pub pilot: Vec<String>,
    /// The pilot is a process record of the facility screen (the saltworks).
    #[serde(default)]
    pub process_pilot: bool,
    pub facility: FacilityRef,
    /// Gathering facilities the step needs first (a mine, a logging camp).
    #[serde(default)]
    pub supply: Vec<FacilityRef>,
    /// Resources a suited region has: all groups, any one of each.
    #[serde(default)]
    pub needs: Vec<Vec<String>>,
    #[serde(default)]
    pub measure: StepMeasure,
}

impl RouteStep {
    pub fn has_pilot(&self) -> bool {
        self.process_pilot || !self.pilot.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Route {
    pub key: String,
    pub product: String,
    /// Upstream first. Empty when the game has no facility for the route.
    #[serde(default)]
    pub steps: Vec<String>,
    #[serde(default)]
    pub reactions: Vec<String>,
    pub available: bool,
    /// The parts of the text (`era`, `source`) not confirmed, so not shown.
    #[serde(default)]
    pub unverified: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RouteBook {
    pub schema: u32,
    pub steps: Vec<RouteStep>,
    pub routes: Vec<Route>,
}

/// The steps the player has tried, by step key (from the research notebook).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StepProgress {
    pub experimented: BTreeSet<String>,
    pub piloted: BTreeSet<String>,
}

impl RouteBook {
    /// The routes of `data/process/routes.toml`.
    pub fn bundled() -> &'static RouteBook {
        static BOOK: OnceLock<RouteBook> = OnceLock::new();
        BOOK.get_or_init(|| Self::parse(ROUTES_TOML).expect("bundled routes"))
    }

    pub fn parse(source: &str) -> Result<Self, String> {
        let book: Self = toml::from_str(source).map_err(|e| e.to_string())?;
        book.validate()?;
        Ok(book)
    }

    fn validate(&self) -> Result<(), String> {
        let require = |ok: bool, what: &str, key: &str| {
            if ok {
                Ok(())
            } else {
                Err(format!("routes: {what}: {key}"))
            }
        };
        require(self.schema == 1, "schema", "")?;
        let mut steps = BTreeSet::new();
        for step in &self.steps {
            require(steps.insert(step.key.as_str()), "step twice", &step.key)?;
            require(!step.outputs.is_empty(), "step without output", &step.key)?;
            require(
                step.screen.is_some() != step.bench.is_empty(),
                "bench and screen",
                &step.key,
            )?;
        }
        let mut routes = BTreeSet::new();
        for route in &self.routes {
            require(routes.insert(route.key.as_str()), "route twice", &route.key)?;
            require(
                route.available != route.steps.is_empty(),
                "steps of a route",
                &route.key,
            )?;
            for step in &route.steps {
                require(steps.contains(step.as_str()), "unknown step", step)?;
            }
            if let Some(last) = route.steps.last() {
                require(
                    self.step(last)
                        .is_some_and(|s| s.outputs.contains(&route.product)),
                    "last step",
                    &route.key,
                )?;
            }
        }
        Ok(())
    }

    pub fn step(&self, key: &str) -> Option<&RouteStep> {
        self.steps.iter().find(|s| s.key == key)
    }

    pub fn route(&self, key: &str) -> Option<&Route> {
        self.routes.iter().find(|r| r.key == key)
    }

    /// Every route of a good, in the order of the data.
    pub fn routes_of<'a>(&'a self, product: &'a str) -> impl Iterator<Item = &'a Route> {
        self.routes.iter().filter(move |r| r.product == product)
    }

    /// The steps of a route, upstream first.
    pub fn steps_of<'a>(&'a self, route: &'a Route) -> impl Iterator<Item = &'a RouteStep> {
        route.steps.iter().filter_map(|key| self.step(key))
    }
}
