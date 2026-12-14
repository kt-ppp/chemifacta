//! PH1d (docs/design/ph1d-screens.md 3): the guidance card of the chosen great
//! work: what is made of each good a day, and the one next thing to do
//! (方針のカード, 「次にやること」). Read only; codes only, the screens word
//! them.
//!
//! The goods not yet complete (arrived and on the way) are looked at from the
//! top. The first good with something for the player to do is shown; when all
//! of them only wait (「作っています」), the first such good is.
//!
//! - Deliver: the work's region holds it and the daily sending is off.
//! - LOG1 (docs/design/log1-standing-shipments.md 5): the good, or a material
//!   a stopped works of its chain lacks, is in the warehouse of another region
//!   with a route and no standing shipment brings it.
//! - PH3c (docs/process/PH3a.md 4.4): the steps of the good's route, upstream
//!   first. A working facility is done; a stopped one is traced; else choose
//!   the route, try the step on the bench, confirm it by a pilot, find the
//!   deposit, raise the money and build. Nothing is asked for while the
//!   good's own facility works, so no one is told to try later what they
//!   built without trying.
//! - PH1g (docs/design/ph1g-friction.md 2, 4, 5): a facility stopped for want
//!   of a material or fuel is traced to what supplies it (the works to add,
//!   the order to place, the coal mine to build), a soap works without tallow
//!   to the river's hardness, and when the money runs low the card names a
//!   good of the warehouse that can be sold.
use chemifacta_core::nitric::plant::NitricMethod;
use chemifacta_core::provisions::works::{GlueTarget, PreserveMethod};
use chemifacta_core::routes::{
    FacilityRef, FacilitySetting, Route, RouteBook, RouteStep, StepProgress,
};
use chemifacta_economy::regional::{
    Factory, FactoryMethod, FactoryProduct, FactoryStatus, RegionalIndustry,
    mine::{MineOutput, MineStatus},
    works::{
        FurnaceFuel, HydrogenSource, KilnFuel, PreMethod, Works, WorksKind, WorksReason,
        WorksStatus, delivery::CityGood,
    },
};
use chemifacta_world::{Mineral, Position};

use crate::{
    GREAT_WORK_TOLERANCE_UG, GreatWorkDefinition, GreatWorks, InterRegionNetwork, RegionNumber,
    ResourceKind, Result, RouteKind, World, route_mark,
};

const UG_PER_KG: f64 = 1e9;
/// Less than this in the warehouse is not worth a trip (1 kg).
const WORTH_SENDING_UG: u64 = 1_000_000_000;
/// PH1g: a surplus worth selling when the money runs low (100 kg) [暫定].
const WORTH_SELLING_UG: u64 = 100_000_000_000;
/// The goods the card may name as sellable, in this order: each has a market
/// at the city.
const SELLABLE: [&str; 7] = [
    "preserved_food",
    "salt",
    "animal_glue",
    "dried_starch",
    "quicklime",
    "glass",
    "soap",
];

/// The next thing to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuidanceCode {
    /// 「倉庫の%sを納めましょう。」
    Deliver,
    /// The sentence of the good's facility.
    Build,
    /// 「建てる資金が足りません。…」
    Funds,
    /// 「%sを探しましょう。…」
    FindResource,
    /// 「%sが止まっています。…」
    Stopped,
    /// 「%sを作っています。…」
    Producing,
    /// PH1g 「%sが止まっています。%sが足りません。」, then 「%sを増やしましょう。」
    /// or 「%sを建てましょう。」 when a supplier is named.
    Short,
    /// PH1g 「%sを建てましょう。」 alone (every logging camp is cut out).
    AddFacility,
    /// PH1g 「倉庫の画面で、%sの注文を出しましょう。…」
    Order,
    /// PH1g 「%sには燃料の石炭が要ります。…」
    Coal,
    /// PH1g 「獣脂が手に入りません。町の水が硬くなり（%s mg/L）、…」
    HardWater,
    /// LOG1 「%sの%sを、定期便で%sへ送りましょう。」
    ShipStanding,
    /// PH3c 「%sを実験台で試しましょう。…」
    Experiment,
    /// PH3c 「%sをパイロットで確かめましょう。」
    Pilot,
}

impl GuidanceCode {
    pub fn code(self) -> &'static str {
        match self {
            Self::Deliver => "deliver",
            Self::Build => "build",
            Self::Funds => "funds",
            Self::FindResource => "find_resource",
            Self::Stopped => "stopped",
            Self::Producing => "producing",
            Self::Short => "short",
            Self::AddFacility => "add_facility",
            Self::Order => "order",
            Self::Coal => "coal",
            Self::HardWater => "hard_water",
            Self::ShipStanding => "ship_standing",
            Self::Experiment => "experiment",
            Self::Pilot => "pilot",
        }
    }
    /// Nothing for the player to do but wait.
    fn waits(self) -> bool {
        matches!(self, Self::Producing)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct GuidanceStep {
    pub code: GuidanceCode,
    pub item: String,
    /// The facility to build (the first still missing), stopped or working: a
    /// works kind, `saltworks`, `limestone_mine`, `coal_mine` or
    /// `soda_works`.
    pub facility: Option<&'static str>,
    /// The raw material to look for.
    pub resource: Option<&'static str>,
    /// PH1g: what the stopped facility lacks (`wood`, `charcoal`, `coal`,
    /// `limestone`) or what to order (`grain`, `root`, `tuber`, `meat`,
    /// `hide`, `bone`).
    pub need: Option<&'static str>,
    /// PH1g: the facility that supplies what is short, and whether it is to be
    /// built (else added to).
    pub supplier: Option<(&'static str, bool)>,
    /// PH1g: the river hardness that leaves the soap works without tallow.
    pub hardness_mg_l: Option<f64>,
    /// LOG1: where `ship_standing` sends to (`region` is where the goods are).
    pub to: Option<RegionNumber>,
    /// PH3c: the step of the route to try, to confirm or to build.
    pub route_step: Option<&'static str>,
    /// PH3d: the route the card follows because none was chosen yet (the
    /// first of the good's routes; not saved).
    pub default_route: Option<&'static str>,
    /// Where to look on the map of `region`, when there is a place to show.
    pub region: RegionNumber,
    pub position: Option<Position>,
}

/// What is made of one good.
#[derive(Debug, Clone, PartialEq)]
pub struct GuidanceGood {
    pub item: String,
    /// kg made on the last day in every region (0: not made).
    pub kg_per_day: f64,
    /// Days until enough has been made (None: nothing made).
    pub days_left: Option<u64>,
}

/// PH3c: a built facility of a step of a route.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RouteStepFacility {
    pub region: RegionNumber,
    pub id: u64,
    pub position: Position,
    /// The facility's code (`saltworks`, a works kind, …).
    pub facility: &'static str,
    /// Not stopped, and it made something today or yesterday.
    pub working: bool,
    /// A kiln's set temperature, C (as its own screen shows).
    pub temperature_c: Option<u32>,
    /// kg of the step's product per kg fed on the last working day (both
    /// shown on the works' screen).
    pub yield_per_kg: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GreatWorkGuidance {
    pub work: String,
    pub goods: Vec<GuidanceGood>,
    /// None: every good has arrived or is on the way.
    pub step: Option<GuidanceStep>,
    /// PH1g: a good of the warehouse to sell, when the money runs low.
    pub surplus: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Facility {
    Factory(FactoryProduct),
    Works(WorksKind),
    Mine(Mineral),
}

impl Facility {
    fn code(self) -> &'static str {
        match self {
            Self::Factory(FactoryProduct::Salt) => "saltworks",
            Self::Factory(FactoryProduct::SodaAsh) => "soda_works",
            Self::Factory(FactoryProduct::SulfuricAcid) => "sulfuric_works",
            Self::Works(kind) => kind.code(),
            Self::Mine(Mineral::Coal) => "coal_mine",
            Self::Mine(_) => "limestone_mine",
        }
    }
}

/// PH3c: the facility a step of a route asks for, with its setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Want {
    facility: Facility,
    setting: Option<FacilitySetting>,
}

impl Want {
    fn of(facility: &FacilityRef) -> Option<Self> {
        let kind = match facility.kind.as_str() {
            "saltworks" => Facility::Factory(FactoryProduct::Salt),
            "soda_works" => Facility::Factory(FactoryProduct::SodaAsh),
            "sulfuric_works" => Facility::Factory(FactoryProduct::SulfuricAcid),
            "limestone_mine" => Facility::Mine(Mineral::Limestone),
            code => Facility::Works(WorksKind::from_code(code)?),
        };
        Some(Self {
            facility: kind,
            setting: facility.setting,
        })
    }
}

/// The facilities a step needs, the gathering ones first. `None` for a kind
/// the world does not have (a test keeps the data to the ones it has).
fn wants_of(step: &RouteStep) -> Vec<Want> {
    step.supply
        .iter()
        .chain([&step.facility])
        .filter_map(Want::of)
        .collect()
}

fn factory_set(factory: &Factory, setting: Option<FacilitySetting>) -> bool {
    match setting {
        None => true,
        Some(FacilitySetting::PurifiedBrine) => factory.brine_purification.is_some(),
        Some(FacilitySetting::Sulfate) => factory.method == FactoryMethod::Sulfate,
        Some(FacilitySetting::Ammonia) => factory.method == FactoryMethod::Ammonia,
        Some(_) => false,
    }
}

fn works_set(works: &Works, setting: Option<FacilitySetting>) -> bool {
    use FacilitySetting as S;
    let preserving = || {
        works
            .ferm
            .as_ref()
            .and_then(|f| f.preserving)
            .map(|p| p.method)
    };
    let glass = || works.glassworks.as_ref().map(|g| g.furnace.code());
    let furnace = || works.furnace.as_ref();
    let hydrogen = || works.ammonia.as_ref().map(|a| a.input.source);
    let nitric = || works.nitric.as_ref().map(|n| n.input.method);
    match setting {
        None => true,
        Some(S::SaltCure) => preserving() == Some(PreserveMethod::Salt),
        Some(S::VinegarCure) => preserving() == Some(PreserveMethod::Vinegar),
        Some(S::Crucible) => glass() == Some("crucible"),
        Some(S::Regenerative) => glass() == Some("regenerative"),
        Some(S::Charcoal) => furnace().is_some_and(|f| f.fuel == FurnaceFuel::Charcoal),
        Some(S::Coke) => furnace().is_some_and(|f| f.fuel == FurnaceFuel::Coke),
        Some(S::HotBlast) => furnace().is_some_and(|f| f.stove),
        Some(S::Electrolysis) => hydrogen() == Some(HydrogenSource::Electrolysis),
        Some(S::CoalGas) => hydrogen() == Some(HydrogenSource::Coal),
        Some(S::Retort) => nitric() == Some(NitricMethod::Retort),
        Some(S::Oxidation) => nitric() == Some(NitricMethod::Oxidation),
        Some(S::PurifiedBrine | S::Sulfate | S::Ammonia) => false,
    }
}

/// LOG1: the material another region could send to a works stopped by
/// `reason` (the cargo id, also its name's code).
fn shipped_material(reason: WorksReason) -> Option<&'static str> {
    Some(match reason {
        WorksReason::NoSodaAsh => "soda_ash",
        WorksReason::NoLimestone => "limestone",
        WorksReason::NoSand => "river_sand",
        WorksReason::NoSalt => "salt",
        WorksReason::NoQuicklime => "quicklime",
        WorksReason::NoCoke => "coke",
        WorksReason::NoPigIron => "pig_iron",
        WorksReason::NoTallow => "tallow",
        WorksReason::NoOre => "hematite_ore",
        _ => return None,
    })
}

/// One built facility as the card sees it.
struct Built {
    id: u64,
    position: Position,
    stopped: bool,
    kg_per_day: f64,
    /// Not paused, but it has not worked a day yet.
    fresh: bool,
    /// A logging camp's cell or a mine's deposit is used up.
    exhausted: bool,
    /// Why a works stopped on its last day.
    reason: Option<WorksReason>,
    /// A mine that keeps only the separated mineral (no lots).
    separated: bool,
    /// PH3c: not stopped, and it made something today or yesterday.
    worked: bool,
}

/// What a stopped works lacks.
enum Lack {
    /// A standing order's code.
    Order(&'static str),
    /// A material or fuel and what supplies it.
    Supply(&'static str, Facility),
    Coal,
}

fn lack(works: &Works, reason: WorksReason) -> Option<Lack> {
    let wood = || Lack::Supply("wood", Facility::Works(WorksKind::LoggingCamp));
    Some(match reason {
        WorksReason::NoMaterial if works.kind == WorksKind::CharcoalKiln => wood(),
        WorksReason::NoFuel => match works.lime_fuel {
            Some(KilnFuel::Wood) => wood(),
            Some(KilnFuel::Charcoal) => {
                Lack::Supply("charcoal", Facility::Works(WorksKind::CharcoalKiln))
            }
            // A kiln on coal, and the coal of the fermentation works.
            Some(KilnFuel::Coal) => Lack::Coal,
            None if works.ferm.is_some() => Lack::Coal,
            None => return None,
        },
        WorksReason::NoLimestone => Lack::Supply("limestone", Facility::Mine(Mineral::Limestone)),
        WorksReason::NoGrain => Lack::Order("grain"),
        WorksReason::NoSugarRoot => Lack::Order("root"),
        WorksReason::NoTuber => Lack::Order("tuber"),
        WorksReason::NoAnimalMeat => Lack::Order("meat"),
        WorksReason::NoHidePieces => Lack::Order("hide"),
        WorksReason::NoAnimalBone => Lack::Order("bone"),
        _ => return None,
    })
}

fn works_of(works: &Works, kind: WorksKind) -> bool {
    works.kind == kind
        && match kind {
            WorksKind::StarchSugarWorks => works
                .ferm
                .as_ref()
                .is_some_and(|f| f.pre == Some(PreMethod::StarchExtraction)),
            // PH1g: a glue works set to gelatin makes no glue.
            WorksKind::GlueWorks => works
                .ferm
                .as_ref()
                .and_then(|f| f.glue)
                .is_some_and(|g| g.target == GlueTarget::Glue),
            _ => true,
        }
}

fn built(
    industry: &RegionalIndustry,
    facility: Facility,
    item: &str,
    today: u64,
) -> Result<Vec<Built>> {
    built_set(industry, facility, None, item, today)
}

/// The built `facility` of a region that has `setting`.
fn built_set(
    industry: &RegionalIndustry,
    facility: Facility,
    setting: Option<FacilitySetting>,
    item: &str,
    today: u64,
) -> Result<Vec<Built>> {
    Ok(match facility {
        Facility::Factory(product) => industry
            .factories()
            .values()
            .filter(|f| f.product() == product && factory_set(f, setting))
            .map(|f| {
                let stopped = !f.enabled || f.status == FactoryStatus::Stopped;
                let kg = f.last_output_kg()?;
                Ok(Built {
                    id: f.id,
                    position: f.position,
                    stopped,
                    kg_per_day: kg,
                    fresh: false,
                    exhausted: false,
                    reason: None,
                    separated: false,
                    worked: !stopped && kg > 0.0,
                })
            })
            .collect::<Result<_>>()?,
        Facility::Works(kind) => industry
            .works()
            .values()
            .filter(|w| works_of(w, kind) && works_set(w, setting))
            .map(|w| {
                let stopped = matches!(
                    w.status(today),
                    WorksStatus::Stopped(_) | WorksStatus::Paused
                );
                let kg = w
                    .last
                    .as_ref()
                    .filter(|r| !stopped && r.day.saturating_add(1) >= today)
                    .and_then(|r| r.outputs_kg.get(item))
                    .copied()
                    .unwrap_or(0.0);
                let reason = match w.status(today) {
                    WorksStatus::Stopped(reason) => Some(reason),
                    _ => None,
                };
                Built {
                    id: w.id,
                    position: w.position,
                    stopped,
                    kg_per_day: kg,
                    fresh: w.enabled && w.last.is_none(),
                    // FOR1: a moving camp with no forest left within reach
                    // is as cut out as one that stays.
                    exhausted: matches!(
                        reason,
                        Some(WorksReason::Exhausted | WorksReason::NoForestNearby)
                    ),
                    reason,
                    separated: false,
                    worked: !stopped
                        && w.last.as_ref().is_some_and(|r| {
                            r.day.saturating_add(1) >= today
                                && (r.input_kg > 0.0 || r.outputs_kg.values().any(|&k| k > 0.0))
                        }),
                }
            })
            .collect(),
        Facility::Mine(mineral) => industry
            .mines()
            .values()
            .filter(|m| m.mineral == mineral)
            .map(|m| Built {
                id: m.id,
                position: m.position,
                stopped: matches!(m.status(today), MineStatus::Stopped(_) | MineStatus::Paused),
                kg_per_day: 0.0,
                fresh: m.enabled && m.mined_grams == 0,
                exhausted: matches!(
                    m.status(today),
                    MineStatus::Stopped(chemifacta_economy::regional::mine::MineReason::Exhausted)
                ),
                reason: None,
                separated: m.output == MineOutput::Separated,
                worked: false,
            })
            .collect(),
    })
}

impl World {
    /// Every built `facility` of the planet, the work's region first.
    fn great_work_facilities(
        &self,
        home: RegionNumber,
        facility: Facility,
        item: &str,
    ) -> Result<Vec<(RegionNumber, Built)>> {
        self.great_work_wanted(
            home,
            Want {
                facility,
                setting: None,
            },
            item,
        )
    }

    /// Every built facility of the planet that `want` names, the work's region
    /// first.
    fn great_work_wanted(
        &self,
        home: RegionNumber,
        want: Want,
        item: &str,
    ) -> Result<Vec<(RegionNumber, Built)>> {
        let today = self.today();
        let mut out = Vec::new();
        let mut numbers: Vec<RegionNumber> = self.regions().keys().copied().collect();
        numbers.sort_by_key(|&n| (n != home, n));
        for number in numbers {
            let state = self.region(number)?;
            for one in built_set(state.industry(), want.facility, want.setting, item, today)? {
                out.push((number, one));
            }
        }
        Ok(out)
    }

    /// Where a facility to be built could be shown: the found deposit for a
    /// mine and its kiln, the woodland nearest the city for the wood chain,
    /// the city for the works of the town. A saltworks is chosen in the
    /// location comparison (no place).
    fn great_work_site(&self, home: RegionNumber, facility: Facility) -> Result<Option<Position>> {
        let Some(state) = self.regions().get(&home) else {
            return Ok(None);
        };
        let region = state.region();
        let city = region.truth().cities().first().map(|c| c.position);
        Ok(match facility {
            Facility::Factory(_) => None,
            Facility::Mine(mineral) => state
                .industry()
                .found_deposits(region, mineral)
                .first()
                .copied(),
            Facility::Works(WorksKind::LimeKiln) => state
                .industry()
                .found_deposits(region, Mineral::Limestone)
                .first()
                .copied(),
            Facility::Works(WorksKind::LoggingCamp | WorksKind::CharcoalKiln) => {
                let Some(city) = city else { return Ok(None) };
                let terrain = region.truth().terrain();
                let half = terrain.spacing_m() / 2;
                let distance = |p: Position| {
                    let dx = i64::from(p.x_m) - i64::from(city.x_m);
                    let dz = i64::from(p.z_m) - i64::from(city.z_m);
                    dx * dx + dz * dz
                };
                let taken: std::collections::BTreeSet<_> = state
                    .industry()
                    .works()
                    .values()
                    .filter(|w| w.kind == WorksKind::LoggingCamp)
                    .filter_map(|w| w.cell)
                    .collect();
                region
                    .forest_cells()?
                    .into_iter()
                    .filter(|f| f.woodland_m2 > 0 && f.stock_g > 0 && !taken.contains(&f.cell))
                    .filter_map(|f| terrain.position(f.cell))
                    // The middle of the cell, not its corner.
                    .map(|p| Position {
                        x_m: p.x_m + half,
                        z_m: p.z_m + half,
                    })
                    .min_by_key(|&p| (distance(p), p.x_m, p.z_m))
            }
            Facility::Works(_) => city,
        })
    }

    /// A step of `code` about `item`, in `region`.
    fn great_work_step(
        code: GuidanceCode,
        item: &str,
        facility: Option<Facility>,
        region: RegionNumber,
        position: Option<Position>,
    ) -> GuidanceStep {
        GuidanceStep {
            code,
            item: item.to_owned(),
            facility: facility.map(Facility::code),
            resource: None,
            region,
            position,
            need: None,
            supplier: None,
            hardness_mg_l: None,
            to: None,
            route_step: None,
            default_route: None,
        }
    }

    /// LOG1: 「定期便で送りましょう」 when another region with a route to `to`
    /// holds 1 t of `cargo` and no running standing shipment brings it there.
    /// `need` names the material (None: the good itself).
    fn ship_step(
        &self,
        item: &str,
        need: Option<&'static str>,
        cargo: &str,
        min_fraction: Option<f64>,
        to: RegionNumber,
    ) -> Result<Option<GuidanceStep>> {
        if self
            .standing_shipments()
            .values()
            .any(|s| !s.paused && s.to == to && s.cargo == cargo)
        {
            return Ok(None);
        }
        for (&from, state) in self.regions() {
            if from == to {
                continue;
            }
            let held = match (need, CityGood::from_code(cargo)) {
                // A good with a quality condition: only what passes.
                (None, Some(good)) => {
                    u128::from(state.industry().city_stock(good, min_fraction)?.passing_ug)
                }
                _ => self
                    .standing_sources(from, cargo, None)?
                    .iter()
                    .map(|(_, ug)| ug)
                    .sum(),
            };
            if held < u128::from(WORTH_SENDING_UG) || !self.can_carry(from, to, cargo)? {
                continue;
            }
            let mut step =
                Self::great_work_step(GuidanceCode::ShipStanding, item, None, from, None);
            step.need = need;
            step.to = Some(to);
            return Ok(Some(step));
        }
        Ok(None)
    }

    /// Whether some direct route from `from` to `to` carries `cargo`.
    fn can_carry(&self, from: RegionNumber, to: RegionNumber, cargo: &str) -> Result<bool> {
        let catalog = self.region(from)?.industry().logistics().catalog();
        let empty = InterRegionNetwork::default();
        Ok([RouteKind::Road, RouteKind::Sea].into_iter().any(|kind| {
            empty
                .quote(
                    self.config(),
                    catalog,
                    from,
                    to,
                    kind,
                    cargo,
                    1000,
                    self.today(),
                )
                .is_ok()
        }))
    }

    /// LOG1: a material a stopped works of the chain lacks and another region
    /// holds.
    fn ship_material_step(
        &self,
        item: &str,
        links: &[(Facility, Vec<(RegionNumber, Built)>)],
    ) -> Result<Option<GuidanceStep>> {
        for (facility, all) in links {
            let Facility::Works(_) = facility else {
                continue;
            };
            for (number, one) in all {
                let Some(cargo) = one.reason.and_then(shipped_material) else {
                    continue;
                };
                if let Some(step) = self.ship_step(item, Some(cargo), cargo, None, *number)? {
                    return Ok(Some(step));
                }
            }
        }
        Ok(None)
    }

    /// The coal deposit or the limestone deposit found in region `number`.
    fn found_deposit(&self, number: RegionNumber, mineral: Mineral) -> Option<Position> {
        let state = self.regions().get(&number)?;
        state
            .industry()
            .found_deposits(state.region(), mineral)
            .first()
            .copied()
    }

    fn find_step(&self, number: RegionNumber, item: &str, mineral: Mineral) -> GuidanceStep {
        let mut step = Self::great_work_step(
            GuidanceCode::FindResource,
            item,
            Some(Facility::Mine(mineral)),
            number,
            None,
        );
        step.resource = Some(if mineral == Mineral::Coal {
            "coal"
        } else {
            "limestone"
        });
        step
    }

    /// PH1g: the next thing to do when every `facility` of the good's chain
    /// is stopped, traced to what it lacks. None: the facility's own reason
    /// says more (paused, unpaid wages).
    fn trace_shortage(
        &self,
        item: &str,
        facility: Facility,
        all: &[(RegionNumber, Built)],
        depth: u8,
    ) -> Result<Option<GuidanceStep>> {
        if all.is_empty() || !all.iter().all(|(_, b)| b.stopped) {
            return Ok(None);
        }
        let Some(&(first_region, ref first)) = all.first() else {
            return Ok(None);
        };
        let kind = match facility {
            Facility::Works(kind) => kind,
            _ => return Ok(None),
        };
        if kind == WorksKind::LoggingCamp && all.iter().all(|(_, b)| b.exhausted) {
            return Ok(Some(self.supply_step(
                item,
                first_region,
                "wood",
                facility,
                true,
                None,
            )?));
        }
        let Some((number, one, reason)) =
            all.iter().find_map(|(n, b)| b.reason.map(|r| (*n, b, r)))
        else {
            return Ok(None);
        };
        let Some(works) = self.region(number)?.industry().works().get(&one.id) else {
            return Ok(None);
        };
        let Some(lack) = lack(works, reason) else {
            return Ok(None);
        };
        let wait = |facility| {
            Self::great_work_step(
                GuidanceCode::Producing,
                item,
                Some(facility),
                number,
                Some(one.position),
            )
        };
        let short = |need| {
            let mut step = Self::great_work_step(
                GuidanceCode::Short,
                item,
                Some(facility),
                number,
                Some(first.position),
            );
            step.need = Some(need);
            step
        };
        Ok(Some(match lack {
            Lack::Order(code) => {
                // What the running works that share the order take a day.
                let taken: u64 = self
                    .region(number)?
                    .industry()
                    .works()
                    .values()
                    .filter(|w| w.enabled && w.order_codes().contains(&code))
                    .map(|w| w.grams_per_day)
                    .sum();
                if self.standing_order_kg(number, code)? * 1000.0 >= taken as f64 {
                    // Ordered: the goods are on their way.
                    wait(facility)
                } else {
                    let mut step = Self::great_work_step(
                        GuidanceCode::Order,
                        item,
                        Some(facility),
                        number,
                        Some(one.position),
                    );
                    step.need = Some(code);
                    step
                }
            }
            Lack::Coal => {
                let coal = Facility::Mine(Mineral::Coal);
                let today = self.today();
                let mines = built(self.region(number)?.industry(), coal, item, today)?;
                if mines.is_empty() {
                    match self.found_deposit(number, Mineral::Coal) {
                        None => self.find_step(number, item, Mineral::Coal),
                        Some(at) => Self::great_work_step(
                            GuidanceCode::Coal,
                            item,
                            Some(facility),
                            number,
                            Some(at),
                        ),
                    }
                } else if mines.iter().any(|m| !m.stopped && m.fresh) {
                    wait(facility)
                } else if mines.iter().any(|m| !m.stopped) {
                    short("coal")
                } else {
                    let mut step = wait(coal);
                    step.code = GuidanceCode::Stopped;
                    step.position = mines.first().map(|m| m.position);
                    step
                }
            }
            Lack::Supply(need, supplier) => {
                let today = self.today();
                let suppliers: Vec<(RegionNumber, Built)> =
                    built(self.region(number)?.industry(), supplier, item, today)?
                        .into_iter()
                        .map(|b| (number, b))
                        .collect();
                if suppliers.iter().all(|(_, b)| b.exhausted) {
                    self.supply_step(item, number, need, supplier, true, Some(facility))?
                } else if suppliers.iter().any(|(_, b)| !b.stopped && b.fresh) {
                    wait(facility)
                } else if suppliers.iter().any(|(_, b)| !b.stopped) {
                    if suppliers.iter().all(|(_, b)| b.separated) && need == "limestone" {
                        // The mine keeps no lots: only the lack is said.
                        short(need)
                    } else {
                        self.supply_step(item, number, need, supplier, false, Some(facility))?
                    }
                } else if depth < 3
                    && let Some(step) =
                        self.trace_shortage(item, supplier, &suppliers, depth + 1)?
                {
                    step
                } else {
                    let mut step = wait(supplier);
                    step.code = GuidanceCode::Stopped;
                    step.position = suppliers.first().map(|(_, b)| b.position);
                    step
                }
            }
        }))
    }

    /// PH1g: 「%sを増やしましょう」 or 「%sを建てましょう」 `supplier` in region
    /// `number`, after the money and the deposit for a new one. `stopped` is
    /// the facility that lacks it (None: the card says only what to build).
    fn supply_step(
        &self,
        item: &str,
        number: RegionNumber,
        need: &'static str,
        supplier: Facility,
        build: bool,
        stopped: Option<Facility>,
    ) -> Result<GuidanceStep> {
        if let Facility::Mine(mineral) = supplier
            && build
            && self.found_deposit(number, mineral).is_none()
        {
            return Ok(self.find_step(number, item, mineral));
        }
        let cost = self
            .great_work_data()
            .construction_silver
            .get(supplier.code())
            .copied()
            .unwrap_or(0);
        if self.economy().funds() < cost {
            return Ok(Self::great_work_step(
                GuidanceCode::Funds,
                item,
                Some(supplier),
                number,
                None,
            ));
        }
        let position = self.great_work_site(number, supplier)?;
        let mut step = Self::great_work_step(
            if stopped.is_some() {
                GuidanceCode::Short
            } else {
                GuidanceCode::AddFacility
            },
            item,
            stopped.or(Some(supplier)),
            number,
            position,
        );
        step.need = Some(need);
        step.supplier = Some((supplier.code(), build));
        Ok(step)
    }

    /// PH1g: the hardness that leaves every soap works of region `number`
    /// without tallow, with the first one's place.
    fn hard_water_stop(&self, number: RegionNumber) -> Result<Option<(f64, Position)>> {
        let today = self.today();
        let Some(state) = self.regions().get(&number) else {
            return Ok(None);
        };
        let works: Vec<_> = state
            .industry()
            .works()
            .values()
            .filter(|w| w.kind == WorksKind::SoapWorks)
            .collect();
        let short_of_fat = |w: &&Works| {
            matches!(
                w.status(today),
                WorksStatus::Stopped(WorksReason::NoTallow | WorksReason::NoFat)
            )
        };
        let Some(first) = works.first() else {
            return Ok(None);
        };
        if !works.iter().all(short_of_fat) {
            return Ok(None);
        }
        Ok(self
            .economy()
            .soap_hard_water_mg_l(number)
            .map(|h| (h, first.position)))
    }

    /// PH1g: a good of the work's region that can be sold without falling
    /// short of the work.
    fn great_work_surplus(
        &self,
        work: &GreatWorkDefinition,
        state: &GreatWorks,
    ) -> Result<Option<String>> {
        let Some(region) = self.regions().get(&work.region) else {
            return Ok(None);
        };
        for item in SELLABLE {
            let Some(good) = CityGood::from_code(item) else {
                continue;
            };
            let held = region.industry().city_stock(good, None)?.held_ug;
            let wanted = work.goods.iter().find(|g| g.item == item).map_or(0, |g| {
                g.required_ug()
                    .saturating_sub(state.delivered_ug(&work.key, item))
                    .saturating_sub(state.in_transit_ug(&work.key, item))
            });
            if held.saturating_sub(wanted) >= WORTH_SELLING_UG {
                return Ok(Some(item.to_owned()));
            }
        }
        Ok(None)
    }

    /// The route of `item` of great work `work`: the chosen one, or the only
    /// one with a facility in the game.
    pub fn great_work_route(&self, work: &str, item: &str) -> Option<&'static Route> {
        let book = RouteBook::bundled();
        let chosen = self
            .great_works()
            .and_then(|g| g.routes.get(&route_mark(work, item)));
        if let Some(chosen) = chosen {
            return book.route(chosen);
        }
        let mut open = book
            .routes
            .iter()
            .filter(|r| r.available && r.product == item);
        let first = open.next()?;
        open.next().is_none().then_some(first)
    }

    /// PH3c: the facility that runs step `key` now (stopped ones do not
    /// count), else one that is built: its region, place, code and whether it
    /// works. None: not built.
    pub fn route_step_facility(
        &self,
        key: &str,
        home: RegionNumber,
    ) -> Result<Option<RouteStepFacility>> {
        let Some(step) = RouteBook::bundled().step(key) else {
            return Ok(None);
        };
        let Some(want) = Want::of(&step.facility) else {
            return Ok(None);
        };
        let item = step.outputs.first().map_or("", String::as_str);
        let all = self.great_work_wanted(home, want, item)?;
        let found = all.iter().find(|(_, b)| b.worked).or_else(|| all.first());
        let Some((region, b)) = found else {
            return Ok(None);
        };
        let works = match want.facility {
            Facility::Works(_) => self.region(*region)?.industry().works().get(&b.id),
            _ => None,
        };
        let yield_per_kg = works
            .filter(|_| b.worked)
            .and_then(|w| w.last.as_ref())
            .filter(|r| r.input_kg > 0.0)
            .and_then(|r| {
                let made = step.outputs.iter().find_map(|o| r.outputs_kg.get(o))?;
                (*made > 0.0).then(|| made / r.input_kg)
            });
        Ok(Some(RouteStepFacility {
            region: *region,
            id: b.id,
            position: b.position,
            facility: want.facility.code(),
            working: b.worked,
            temperature_c: works.and_then(|w| w.temperature_c),
            yield_per_kg,
        }))
    }

    /// Whether region `number` is known to have all a step's resources.
    fn region_suits(&self, number: RegionNumber, needs: &[&Vec<String>]) -> Result<bool> {
        let known: Vec<ResourceKind> = if number == crate::HOME_REGION {
            self.config().slot(number)?.resources.clone()
        } else {
            self.knowledge()
                .region(number)?
                .report
                .as_ref()
                .map(|r| r.resources.clone())
                .unwrap_or_default()
        };
        let has = |code: &String| {
            known
                .iter()
                .any(|k| serde_json::to_value(k).is_ok_and(|v| v.as_str() == Some(code.as_str())))
        };
        Ok(needs.iter().all(|group| group.iter().any(has)))
    }

    /// PH3c: where to build a stage that needs `needs`: the work's region when
    /// it is known to have them all, else the nearest region that is, else the
    /// work's region.
    fn suited_region(&self, home: RegionNumber, needs: &[&Vec<String>]) -> Result<RegionNumber> {
        if needs.is_empty() || self.region_suits(home, needs)? {
            return Ok(home);
        }
        let mut best: Option<(u32, RegionNumber)> = None;
        for slot in &self.config().slots {
            let number = slot.number;
            if number == home || !self.region_suits(number, needs)? {
                continue;
            }
            let distance = self
                .config()
                .routes
                .iter()
                .filter(|r| (r.a == home && r.b == number) || (r.b == home && r.a == number))
                .map(|r| r.distance_km)
                .min()
                .unwrap_or(u32::MAX);
            if best.is_none_or(|(d, _)| distance < d) {
                best = Some((distance, number));
            }
        }
        Ok(best.map_or(home, |(_, number)| number))
    }

    /// PH3c: the next thing to do along `route` while the good's own facility
    /// does not work: the first stage (steps sharing a facility), upstream
    /// first, that is not working.
    fn route_guidance(
        &self,
        home: RegionNumber,
        item: &str,
        route: &'static Route,
        progress: &StepProgress,
    ) -> Result<Option<GuidanceStep>> {
        let book = RouteBook::bundled();
        let steps: Vec<&RouteStep> = book.steps_of(route).collect();
        let mut seen: Vec<Want> = Vec::new();
        for step in &steps {
            let Some(own) = Want::of(&step.facility) else {
                continue;
            };
            if seen.contains(&own) {
                continue;
            }
            seen.push(own);
            let group: Vec<&RouteStep> = steps
                .iter()
                .copied()
                .filter(|s| Want::of(&s.facility) == Some(own))
                .collect();
            let mut wants: Vec<Want> = Vec::new();
            for want in group.iter().flat_map(|s| wants_of(s)) {
                if want != own && !wants.contains(&want) {
                    wants.push(want);
                }
            }
            wants.push(own);
            let mut stage = Vec::new();
            for want in &wants {
                stage.push((want.facility, self.great_work_wanted(home, *want, item)?));
            }
            let own_built = stage.last().map_or(&[][..], |(_, all)| all);
            if own_built.iter().any(|(_, b)| !b.stopped) {
                continue;
            }
            let missing: Vec<Facility> = stage
                .iter()
                .filter(|(_, all)| all.is_empty())
                .map(|(f, _)| *f)
                .collect();
            if !own_built.is_empty() && missing.is_empty() {
                return Ok(Some(self.stopped_step(home, item, &stage)?));
            }
            let about = |code, step: &RouteStep, facility, region, position| {
                let mut card = Self::great_work_step(code, item, facility, region, position);
                card.route_step = book.step(&step.key).map(|s| s.key.as_str());
                card
            };
            if let Some(s) = group
                .iter()
                .find(|s| !s.bench.is_empty() && !progress.experimented.contains(&s.key))
            {
                return Ok(Some(about(GuidanceCode::Experiment, s, None, home, None)));
            }
            if let Some(s) = group
                .iter()
                .find(|s| s.has_pilot() && !progress.piloted.contains(&s.key))
            {
                return Ok(Some(about(GuidanceCode::Pilot, s, None, home, None)));
            }
            let needs: Vec<&Vec<String>> = group.iter().flat_map(|s| &s.needs).collect();
            let target = self.suited_region(home, &needs)?;
            let unfound = missing.iter().copied().find(|&f| match f {
                Facility::Mine(mineral) => self.found_deposit(target, mineral).is_none(),
                _ => false,
            });
            // The first thing still to build (none: the stage's facility has
            // lost its setting, so it is built anew).
            let first = missing.first().copied().unwrap_or(own.facility);
            if let Some(mine) = unfound {
                let mut card = about(GuidanceCode::FindResource, step, Some(mine), target, None);
                card.resource = Some("limestone");
                return Ok(Some(card));
            }
            let cost = missing
                .iter()
                .map(|f| {
                    self.great_work_data()
                        .construction_silver
                        .get(f.code())
                        .copied()
                        .unwrap_or(0)
                })
                .fold(0, u64::saturating_add);
            if self.economy().funds() < cost {
                return Ok(Some(about(
                    GuidanceCode::Funds,
                    step,
                    Some(first),
                    target,
                    None,
                )));
            }
            let position = self.great_work_site(target, first)?;
            return Ok(Some(about(
                GuidanceCode::Build,
                step,
                Some(first),
                target,
                position,
            )));
        }
        Ok(None)
    }

    /// The card of built facilities of which one kind is all stopped: traced
    /// to what is short, else 「止まっています」.
    fn stopped_step(
        &self,
        home: RegionNumber,
        item: &str,
        links: &[(Facility, Vec<(RegionNumber, Built)>)],
    ) -> Result<GuidanceStep> {
        for (facility, all) in links {
            if let Some(shortage) = self.trace_shortage(item, *facility, all, 0)? {
                return Ok(shortage);
            }
        }
        let stopped = links
            .iter()
            .find(|(_, all)| !all.is_empty() && all.iter().all(|(_, b)| b.stopped))
            .or_else(|| links.last());
        let facility = stopped.map(|(f, _)| *f);
        let at = stopped.and_then(|(_, all)| all.first());
        Ok(Self::great_work_step(
            GuidanceCode::Stopped,
            item,
            facility,
            at.map_or(home, |(n, _)| *n),
            at.map(|(_, b)| b.position),
        ))
    }

    /// The guidance card of the chosen great work (None: none chosen, or the
    /// chosen one is complete). `progress` is what the research notebook says
    /// was tried.
    pub fn great_work_guidance(
        &self,
        progress: &StepProgress,
    ) -> Result<Option<GreatWorkGuidance>> {
        let Some(state) = self.great_works() else {
            return Ok(None);
        };
        let Some(key) = state.selected.as_deref() else {
            return Ok(None);
        };
        let Some(work) = self.great_work_data().work(key) else {
            return Ok(None);
        };
        if state.completed_day(key).is_some() {
            return Ok(None);
        }
        let book = RouteBook::bundled();
        let home = work.region;
        let mut goods = Vec::new();
        let mut action = None;
        let mut waiting = None;
        for good in &work.goods {
            let required = good.required_ug();
            let remaining = required
                .saturating_sub(state.delivered_ug(key, &good.item))
                .saturating_sub(state.in_transit_ug(key, &good.item));
            let passing = match (self.regions().get(&home), CityGood::from_code(&good.item)) {
                (Some(r), Some(city_good)) => {
                    r.industry()
                        .city_stock(city_good, good.min_fraction)?
                        .passing_ug
                }
                _ => 0,
            };
            // The facilities that make the good itself, on any of its routes.
            let mut finals: Vec<Facility> = Vec::new();
            for route in book.routes.iter().filter(|r| r.product == good.item) {
                let last = route.steps.last().and_then(|k| book.step(k));
                if let Some(want) = last.and_then(|s| Want::of(&s.facility))
                    && !finals.contains(&want.facility)
                {
                    finals.push(want.facility);
                }
            }
            let mut made = Vec::new();
            for &facility in &finals {
                made.push((
                    facility,
                    self.great_work_facilities(home, facility, &good.item)?,
                ));
            }
            let all_made = || made.iter().flat_map(|(_, all)| all);
            let rate: f64 = all_made().map(|(_, b)| b.kg_per_day).sum();
            let to_make = remaining.saturating_sub(passing) as f64 / UG_PER_KG;
            goods.push(GuidanceGood {
                item: good.item.clone(),
                kg_per_day: rate,
                days_left: (rate > 0.0).then(|| (to_make / rate).ceil() as u64),
            });
            if remaining < GREAT_WORK_TOLERANCE_UG {
                continue;
            }
            // The route the card follows: the chosen one, else the one whose
            // product's facility is built.
            let mut route = self.great_work_route(key, &good.item);
            if route.is_none() && all_made().next().is_some() {
                let open = || {
                    book.routes
                        .iter()
                        .filter(|r| r.available && r.product == good.item)
                };
                let last_want = |r: &Route| {
                    r.steps
                        .last()
                        .and_then(|k| book.step(k))
                        .and_then(|s| Want::of(&s.facility))
                };
                for candidate in open() {
                    if let Some(want) = last_want(candidate)
                        && !self.great_work_wanted(home, want, &good.item)?.is_empty()
                    {
                        route = Some(candidate);
                        break;
                    }
                }
                route = route.or_else(|| {
                    open().find(|r| {
                        last_want(r).is_some_and(|w| {
                            made.iter()
                                .any(|(f, all)| *f == w.facility && !all.is_empty())
                        })
                    })
                });
            }
            // PH3d: nothing chosen and nothing built: the first route listed.
            let mut default_route = None;
            if route.is_none() {
                route = book
                    .routes
                    .iter()
                    .find(|r| r.available && r.product == good.item);
                default_route = route.map(|r| r.key.as_str());
            }
            // The facilities of that route, upstream first.
            let mut links = Vec::new();
            if let Some(route) = route {
                let mut wants: Vec<Want> = Vec::new();
                for want in book.steps_of(route).flat_map(wants_of) {
                    if !wants.contains(&want) {
                        wants.push(want);
                    }
                }
                for want in wants {
                    links.push((
                        want.facility,
                        self.great_work_wanted(home, want, &good.item)?,
                    ));
                }
            }
            let step = |code, facility: Option<Facility>, at: Option<(RegionNumber, Position)>| {
                Self::great_work_step(
                    code,
                    &good.item,
                    facility,
                    at.map_or(home, |a| a.0),
                    at.map(|a| a.1),
                )
            };
            // LOG1: a good or a material another region could send.
            // LOG1b: enough on the way (a shipment that stopped itself) is
            // not asked for again.
            let enough_coming = u128::from(passing)
                .saturating_add(self.coming_ug(home, &good.item)?)
                >= u128::from(remaining.saturating_sub(GREAT_WORK_TOLERANCE_UG));
            let shipped = if passing < remaining.min(WORTH_SENDING_UG) && !enough_coming {
                self.ship_step(&good.item, None, &good.item, good.min_fraction, home)?
            } else {
                None
            };
            // PH3d: a card that rests on the default route says so.
            let followed = |mut card: GuidanceStep| {
                card.default_route = default_route;
                card
            };
            let shipped = match shipped {
                Some(s) => Some(s),
                None => self.ship_material_step(&good.item, &links)?.map(followed),
            };
            let hard_water = if good.item == "soap" {
                self.hard_water_stop(home)?
            } else {
                None
            };
            let running = all_made().any(|(_, b)| !b.stopped);
            let next = if !state.daily && passing >= remaining.min(WORTH_SENDING_UG) {
                step(GuidanceCode::Deliver, None, None)
            } else if let Some(shipped) = shipped {
                shipped
            } else if let Some((hardness, at)) = hard_water {
                let mut s = step(
                    GuidanceCode::HardWater,
                    Some(Facility::Works(WorksKind::SoapWorks)),
                    Some((home, at)),
                );
                s.hardness_mg_l = Some(hardness);
                s
            } else if running {
                // The good is made: only what is stopped is asked about (a
                // raw material may come from elsewhere).
                let mut shortage = None;
                for (facility, all) in &links {
                    shortage = self.trace_shortage(&good.item, *facility, all, 0)?;
                    if shortage.is_some() {
                        break;
                    }
                }
                let stopped = links
                    .iter()
                    .find(|(_, all)| !all.is_empty() && all.iter().all(|(_, b)| b.stopped));
                if let Some(shortage) = shortage {
                    shortage
                } else if let Some((facility, all)) = stopped {
                    step(
                        GuidanceCode::Stopped,
                        Some(*facility),
                        all.first().map(|(n, b)| (*n, b.position)),
                    )
                } else {
                    let product = made.iter().find(|(_, all)| !all.is_empty());
                    step(
                        GuidanceCode::Producing,
                        product.map(|(f, _)| *f),
                        product
                            .and_then(|(_, all)| all.first())
                            .map(|(n, b)| (*n, b.position)),
                    )
                }
            } else if let Some(route) = route {
                match self.route_guidance(home, &good.item, route, progress)? {
                    Some(next) => followed(next),
                    None => continue,
                }
            } else {
                continue;
            };
            if next.code.waits() {
                waiting.get_or_insert(next);
            } else if action.is_none() {
                action = Some(next);
            }
        }
        let surplus = if self.economy().funds() < self.great_work_data().low_funds_silver {
            self.great_work_surplus(work, state)?
        } else {
            None
        };
        Ok(Some(GreatWorkGuidance {
            work: key.to_owned(),
            goods,
            step: action.or(waiting),
            surplus,
        }))
    }
}
