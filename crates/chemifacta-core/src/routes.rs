//! PH3c (docs/design/ph3-routes.md, docs/process/PH3a.md 4): the historical
//! routes of the goods, as data (`data/process/routes.toml`). Player reference
//! material: it unlocks nothing and holds no temperature, yield or purity.
//! PH3e adds what each step's facility takes and makes (estimates at the build
//! form's defaults), shown as weights with the target scaled to 10. Keys only;
//! the screens word them.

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
    /// PH3e: what goes into a route the game has no facility for (names only).
    #[serde(default)]
    pub materials: Vec<String>,
    #[serde(default)]
    pub reactions: Vec<String>,
    pub available: bool,
    /// The parts of the text (`era`, `source`) not confirmed, so not shown.
    #[serde(default)]
    pub unverified: Vec<String>,
}

/// PH3e: what a step's facility takes and makes in a day, kg, built with the
/// build form's default conditions.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Recipe {
    pub step: String,
    /// The one route this recipe is for (None: every route of the step).
    #[serde(default)]
    pub route: Option<String>,
    /// The day the amounts were computed.
    #[serde(default)]
    pub date: String,
    /// The default conditions they were computed at (a note, not shown).
    #[serde(default)]
    pub conditions: String,
    #[serde(default)]
    pub inputs: Vec<(String, f64)>,
    #[serde(default)]
    pub fuel: Vec<(String, f64)>,
    #[serde(default)]
    pub outputs: Vec<(String, f64)>,
    /// Inputs shown without amounts (no facility does the step as the route
    /// takes it).
    #[serde(default)]
    pub names_only: Vec<String>,
}

/// An item of a card: its key, and its weight when the target is 10 (None:
/// the name only).
#[derive(Debug, Clone, PartialEq)]
pub struct CardItem {
    pub key: String,
    pub amount: Option<f64>,
}

/// One row of a route's recipe: what goes in, what comes out.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Card {
    pub inputs: Vec<CardItem>,
    pub fuel: Vec<CardItem>,
    /// The product of the route, or what a later step takes.
    pub targets: Vec<CardItem>,
    pub byproducts: Vec<CardItem>,
}

/// What the target of a card is scaled to.
pub const CARD_TARGET: f64 = 10.0;
/// A scaled weight below this is not shown.
pub const CARD_SMALLEST: f64 = 0.05;

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RouteBook {
    pub schema: u32,
    pub steps: Vec<RouteStep>,
    pub routes: Vec<Route>,
    #[serde(default)]
    pub recipes: Vec<Recipe>,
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
            require(
                route.available == route.materials.is_empty(),
                "materials of a route",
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
        let mut recipes = BTreeSet::new();
        for recipe in &self.recipes {
            require(
                recipes.insert((recipe.step.as_str(), recipe.route.as_deref())),
                "recipe twice",
                &recipe.step,
            )?;
            require(
                steps.contains(recipe.step.as_str()),
                "recipe step",
                &recipe.step,
            )?;
            if let Some(route) = &recipe.route {
                require(
                    self.route(route)
                        .is_some_and(|r| r.steps.contains(&recipe.step)),
                    "recipe route",
                    route,
                )?;
            }
            let amounts = [&recipe.inputs, &recipe.fuel, &recipe.outputs];
            let positive = amounts
                .iter()
                .all(|list| list.iter().all(|(_, kg)| kg.is_finite() && *kg > 0.0));
            let measured = !recipe.inputs.is_empty() && !recipe.outputs.is_empty();
            let named = !recipe.names_only.is_empty() && amounts.iter().all(|l| l.is_empty());
            require(
                positive && (named || (measured && recipe.names_only.is_empty())),
                "recipe amounts",
                &recipe.step,
            )?;
        }
        // A measured step makes what its route or a later step takes.
        for route in &self.routes {
            for (index, key) in route.steps.iter().enumerate() {
                let card = self.card(route, index);
                require(!card.targets.is_empty(), "card without target", key)?;
            }
        }
        Ok(())
    }

    /// The recipe of a step in a route: the route's own, else the step's.
    pub fn recipe(&self, route: &str, step: &str) -> Option<&Recipe> {
        let of = |wanted: Option<&str>| {
            self.recipes
                .iter()
                .find(|r| r.step == step && r.route.as_deref() == wanted)
        };
        of(Some(route)).or_else(|| of(None))
    }

    /// What the steps after `index` of a route take.
    fn taken_later(&self, route: &Route, index: usize) -> BTreeSet<&str> {
        let mut taken = BTreeSet::new();
        for key in route.steps.iter().skip(index + 1) {
            if let Some(step) = self.step(key) {
                taken.extend(step.inputs.iter().map(String::as_str));
            }
            if let Some(recipe) = self.recipe(&route.key, key) {
                let used = recipe.inputs.iter().chain(&recipe.fuel);
                taken.extend(used.map(|(item, _)| item.as_str()));
                taken.extend(recipe.names_only.iter().map(String::as_str));
            }
        }
        taken
    }

    /// PH3e: the row of step `index` of a route. The target (what a later step
    /// takes, else the route's product) is scaled to 10. Water is listed only
    /// for a step that takes it as an ingredient, and only when there is at
    /// least half as much as the target.
    pub fn card(&self, route: &Route, index: usize) -> Card {
        let named = |key: &String| CardItem {
            key: key.clone(),
            amount: None,
        };
        if !route.available {
            let inputs = route.materials.iter().filter(|k| *k != "air");
            return Card {
                inputs: inputs.map(named).collect(),
                targets: vec![named(&route.product)],
                ..Card::default()
            };
        }
        let Some(step) = route.steps.get(index).and_then(|k| self.step(k)) else {
            return Card::default();
        };
        let taken = self.taken_later(route, index);
        let wanted = |item: &str| taken.contains(item) || item == route.product;
        let recipe = self.recipe(&route.key, &step.key);
        let Some(recipe) = recipe.filter(|r| r.names_only.is_empty()) else {
            let inputs = recipe.map_or(&step.inputs, |r| &r.names_only);
            let (mut targets, mut byproducts): (Vec<_>, Vec<_>) =
                step.outputs.iter().partition(|k| wanted(k));
            // A step made only to be worked on again (the purified brine).
            if targets.is_empty() {
                std::mem::swap(&mut targets, &mut byproducts);
            }
            return Card {
                inputs: inputs.iter().filter(|k| *k != "air").map(named).collect(),
                fuel: Vec::new(),
                targets: targets.into_iter().map(named).collect(),
                byproducts: byproducts.into_iter().map(named).collect(),
            };
        };
        // The first output the route goes on with sets the scale.
        let Some((target, made)) = recipe.outputs.iter().find(|(k, _)| wanted(k)) else {
            return Card::default();
        };
        let scale = CARD_TARGET / made;
        let scaled = |list: &[(String, f64)]| {
            list.iter()
                .map(|(key, kg)| (key, kg * scale))
                .filter(|(key, v)| {
                    *v >= CARD_SMALLEST
                        && (*key != "water"
                            || (step.inputs.contains(key) && *v >= CARD_TARGET / 2.0))
                })
                .map(|(key, v)| CardItem {
                    key: key.clone(),
                    amount: Some(v),
                })
                .collect::<Vec<_>>()
        };
        let (targets, byproducts) = scaled(&recipe.outputs)
            .into_iter()
            .partition(|item| item.key == *target);
        Card {
            inputs: scaled(&recipe.inputs),
            fuel: scaled(&recipe.fuel),
            targets,
            byproducts,
        }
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

/// A card's weight as written: a whole number, one decimal below 1.
pub fn card_amount(value: f64) -> String {
    if (value * 10.0).round() < 10.0 {
        format!("{value:.1}")
    } else {
        format!("{value:.0}")
    }
}
