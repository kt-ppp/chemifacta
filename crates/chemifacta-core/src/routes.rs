//! PH3c (docs/design/ph3-routes.md, docs/process/PH3a.md 4): the historical
//! routes of the goods, as data (`data/process/routes.toml`). Player reference
//! material: it unlocks nothing and holds no temperature, yield or purity.
//! PH3e/PH3f add what each facility of a route takes and makes in a day, built
//! at the build form's default size (estimates), shown in tonnes: one band for
//! the consecutive steps of one facility. Keys only; the screens word them.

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
    /// PH3g: other raw materials of a route the game has no facility for
    /// (names only): each its own band, after the one in `materials`.
    #[serde(default)]
    pub material_alternatives: Vec<Vec<String>>,
    #[serde(default)]
    pub reactions: Vec<String>,
    pub available: bool,
    /// The parts of the text (`era`, `source`) not confirmed, so not shown.
    #[serde(default)]
    pub unverified: Vec<String>,
}

/// PH3e: what the facility of a band takes and makes in a day, kg, built at
/// the build form's default size and settings.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Recipe {
    /// The steps the one facility does, upstream first.
    pub steps: Vec<String>,
    /// The one route this recipe is for (None: every route with these steps).
    #[serde(default)]
    pub route: Option<String>,
    /// PH3g: the raw material this recipe is an alternative with (a band of
    /// its own in the screen, under the same heading); None for the one at the
    /// build form's default raw material, which comes first.
    #[serde(default)]
    pub variant: Option<String>,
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
    /// The build form lets the player choose the fuel (coal, charcoal, wood):
    /// the tile reads 燃料 and the amount is for the default fuel (PH3g).
    #[serde(default)]
    pub fuel_choice: bool,
    #[serde(default)]
    pub outputs: Vec<(String, f64)>,
    /// Inputs shown without amounts (no facility does the band as the route
    /// takes it).
    #[serde(default)]
    pub names_only: Vec<String>,
}

/// An item of a card: its key, and the tonnes a day (None: the name only).
#[derive(Debug, Clone, PartialEq)]
pub struct CardItem {
    pub key: String,
    pub amount: Option<f64>,
}

/// One band of a route's recipe: what goes in, what comes out.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Card {
    pub inputs: Vec<CardItem>,
    pub fuel: Vec<CardItem>,
    /// The fuel is the player's choice in the build form (PH3g).
    pub fuel_choice: bool,
    /// The product of the route, or what a later band takes.
    pub targets: Vec<CardItem>,
    pub byproducts: Vec<CardItem>,
}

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
            require(
                !route.available || route.material_alternatives.is_empty(),
                "material alternatives of a route with a facility",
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
            let name = recipe.steps.join("+");
            require(
                recipes.insert((
                    recipe.steps.clone(),
                    recipe.route.as_deref(),
                    recipe.variant.as_deref(),
                )),
                "recipe twice",
                &name,
            )?;
            if recipe.variant.is_some() {
                // An alternative is measured, and stands beside a first one.
                require(
                    recipe.names_only.is_empty()
                        && self.recipes.iter().any(|r| {
                            r.steps == recipe.steps
                                && r.route == recipe.route
                                && r.variant.is_none()
                        }),
                    "alternative recipe",
                    &name,
                )?;
            }
            // A recipe is of a band of a route.
            let banded = self
                .routes
                .iter()
                .filter(|r| recipe.route.as_ref().is_none_or(|key| *key == r.key))
                .any(|r| self.bands(r).iter().any(|b| band_keys(b) == recipe.steps));
            require(banded, "recipe steps", &name)?;
            require(
                !recipe.fuel_choice || !recipe.fuel.is_empty(),
                "fuel choice without fuel",
                &name,
            )?;
            let amounts = [&recipe.inputs, &recipe.fuel, &recipe.outputs];
            let positive = amounts
                .iter()
                .all(|list| list.iter().all(|(_, kg)| kg.is_finite() && *kg > 0.0));
            let measured = !recipe.inputs.is_empty() && !recipe.outputs.is_empty();
            let named = !recipe.names_only.is_empty() && amounts.iter().all(|l| l.is_empty());
            require(
                positive && (named || (measured && recipe.names_only.is_empty())),
                "recipe amounts",
                &name,
            )?;
        }
        // Every band has its recipe, and makes what its route or a later band
        // takes.
        for route in &self.routes {
            for (index, band) in self.bands(route).iter().enumerate() {
                let name = band_keys(band).join("+");
                require(
                    self.recipe(&route.key, &band_keys(band)).is_some(),
                    "band without recipe",
                    &name,
                )?;
                let card = self.card(route, index);
                require(!card.targets.is_empty(), "card without target", &name)?;
            }
        }
        Ok(())
    }

    /// The bands of a route: the consecutive steps of one facility together.
    pub fn bands<'a>(&'a self, route: &'a Route) -> Vec<Vec<&'a RouteStep>> {
        let mut bands: Vec<Vec<&RouteStep>> = Vec::new();
        for step in self.steps_of(route) {
            match bands.last_mut() {
                Some(band) if band[0].facility == step.facility => band.push(step),
                _ => bands.push(vec![step]),
            }
        }
        bands
    }

    /// The recipe of a band in a route: the route's own, else the band's (the
    /// one at the default raw material).
    pub fn recipe<S: AsRef<str>>(&self, route: &str, steps: &[S]) -> Option<&Recipe> {
        self.recipes_of(route, steps).into_iter().next()
    }

    /// PH3g: every recipe of a band in a route, the one at the default raw
    /// material first, then the alternatives in the order of the data. The
    /// route's own recipes, else the band's.
    pub fn recipes_of<S: AsRef<str>>(&self, route: &str, steps: &[S]) -> Vec<&Recipe> {
        let of = |wanted: Option<&str>| {
            let mut found: Vec<&Recipe> = self
                .recipes
                .iter()
                .filter(|r| {
                    r.route.as_deref() == wanted
                        && r.steps
                            .iter()
                            .map(String::as_str)
                            .eq(steps.iter().map(AsRef::as_ref))
                })
                .collect();
            // `false` (no variant) sorts first; the sort is stable.
            found.sort_by_key(|r| r.variant.is_some());
            found
        };
        let own = of(Some(route));
        if own.is_empty() { of(None) } else { own }
    }

    /// What the bands after `index` of a route take.
    fn taken_later<'a>(
        &'a self,
        route: &'a Route,
        bands: &[Vec<&'a RouteStep>],
        index: usize,
    ) -> BTreeSet<&'a str> {
        let mut taken = BTreeSet::new();
        for band in bands.iter().skip(index + 1) {
            for step in band {
                taken.extend(step.inputs.iter().map(String::as_str));
            }
            for recipe in self.recipes_of(&route.key, &band_keys(band)) {
                let used = recipe.inputs.iter().chain(&recipe.fuel);
                taken.extend(used.map(|(item, _)| item.as_str()));
                taken.extend(recipe.names_only.iter().map(String::as_str));
            }
        }
        taken
    }

    /// PH3f: band `index` of a route (a route without a facility has one: its
    /// materials). The targets are what a later band takes, or the route's
    /// product. Water is listed only for a band that takes it as an
    /// ingredient, and only when it weighs at least half of what is made. The
    /// card at the default raw material (see [`RouteBook::cards`]).
    pub fn card(&self, route: &Route, index: usize) -> Card {
        self.cards(route, index)
            .into_iter()
            .next()
            .unwrap_or_default()
    }

    /// PH3g: band `index` of a route, once for each raw material the build
    /// form lets the facility take: the default first, then the alternatives
    /// in the order of the data (one card for a route without a facility).
    pub fn cards(&self, route: &Route, index: usize) -> Vec<Card> {
        let named = |key: &String| CardItem {
            key: key.clone(),
            amount: None,
        };
        if !route.available {
            return std::iter::once(&route.materials)
                .chain(&route.material_alternatives)
                .map(|materials| Card {
                    inputs: materials
                        .iter()
                        .filter(|k| *k != "air")
                        .map(named)
                        .collect(),
                    targets: vec![named(&route.product)],
                    ..Card::default()
                })
                .collect();
        }
        let bands = self.bands(route);
        let Some(band) = bands.get(index) else {
            return vec![Card::default()];
        };
        let taken = self.taken_later(route, &bands, index);
        let wanted = |item: &str| taken.contains(item) || item == route.product;
        let recipes = self.recipes_of(&route.key, &band_keys(band));
        if recipes.is_empty() {
            return vec![Card::default()];
        }
        recipes
            .into_iter()
            .map(|recipe| Self::card_of(band, recipe, &wanted))
            .collect()
    }

    fn card_of(band: &[&RouteStep], recipe: &Recipe, wanted: &dyn Fn(&str) -> bool) -> Card {
        let named = |key: &String| CardItem {
            key: key.clone(),
            amount: None,
        };
        if !recipe.names_only.is_empty() {
            let outputs = band.last().map(|s| s.outputs.as_slice()).unwrap_or(&[]);
            let (mut targets, mut byproducts): (Vec<_>, Vec<_>) =
                outputs.iter().partition(|k| wanted(k));
            // A step made only to be worked on again (the purified brine).
            if targets.is_empty() {
                std::mem::swap(&mut targets, &mut byproducts);
            }
            return Card {
                fuel_choice: false,
                inputs: recipe
                    .names_only
                    .iter()
                    .filter(|k| *k != "air")
                    .map(named)
                    .collect(),
                fuel: Vec::new(),
                targets: targets.into_iter().map(named).collect(),
                byproducts: byproducts.into_iter().map(named).collect(),
            };
        }
        let target_kg = recipe
            .outputs
            .iter()
            .filter(|(k, _)| wanted(k))
            .map(|(_, kg)| *kg)
            .fold(0.0, f64::max);
        let takes_water = band.iter().any(|s| s.inputs.iter().any(|i| i == "water"));
        let items = |list: &[(String, f64)]| {
            list.iter()
                .filter(|(key, kg)| key != "water" || (takes_water && *kg >= target_kg / 2.0))
                .map(|(key, kg)| CardItem {
                    key: key.clone(),
                    amount: Some(kg / 1000.0),
                })
                .collect::<Vec<_>>()
        };
        let (targets, byproducts) = items(&recipe.outputs)
            .into_iter()
            .partition(|item| wanted(&item.key));
        Card {
            inputs: items(&recipe.inputs),
            fuel: items(&recipe.fuel),
            fuel_choice: recipe.fuel_choice,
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

/// The step keys of a band.
pub fn band_keys<'a>(band: &[&'a RouteStep]) -> Vec<&'a str> {
    band.iter().map(|s| s.key.as_str()).collect()
}

/// A card's tonnes a day as written: a whole number or one decimal from 1,
/// two decimals below 1 (the first significant digit when both would be 0).
pub fn card_amount(tonnes: f64) -> String {
    if (tonnes * 100.0).round() >= 100.0 {
        let one = format!("{tonnes:.1}");
        one.strip_suffix(".0").unwrap_or(&one).to_owned()
    } else if (tonnes * 100.0).round() >= 1.0 || tonnes <= 0.0 {
        format!("{tonnes:.2}")
    } else {
        let decimals = (-tonnes.log10()).ceil() as usize;
        format!("{tonnes:.decimals$}")
    }
}
