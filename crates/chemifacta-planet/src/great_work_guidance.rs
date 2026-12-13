//! PH1d (docs/design/ph1d-screens.md 3): the guidance card of the chosen great
//! work: what is made of each good a day, and the one next thing to do
//! (方針のカード, 「次にやること」). Read only; codes only, the screens word
//! them.
//!
//! The goods not yet complete (arrived and on the way) are looked at from the
//! top. The first good with something for the player to do is shown; when all
//! of them only wait (「作っています」, or the research sentence of the later
//! phases), the first such good is.
//!
//! - Deliver: the work's region holds it and the daily sending is off.
//! - LOG1 (docs/design/log1-standing-shipments.md 5): the good, or a material
//!   a stopped works of its chain lacks, is in the warehouse of another region
//!   with a route and no standing shipment brings it.
//! - Works of phase 2 and later: the research sentence (their routes are
//!   decided with the A/B choice).
//! - Phase 1, the craft goods: the facility of the good and of its raw
//!   material. A mine cannot be built before its deposit is found, so
//!   「探しましょう」 comes before 「建てましょう」 for it.
//! - PH1g (docs/design/ph1g-friction.md 2, 4, 5): a facility stopped for want
//!   of a material or fuel is traced to what supplies it (the works to add,
//!   the order to place, the coal mine to build), a soap works without tallow
//!   to the river's hardness, and when the money runs low the card names a
//!   good of the warehouse that can be sold.
use chemifacta_core::provisions::works::GlueTarget;
use chemifacta_economy::regional::{
    FactoryProduct, FactoryStatus, RegionalIndustry,
    mine::{MineOutput, MineStatus},
    works::{KilnFuel, PreMethod, Works, WorksKind, WorksReason, WorksStatus, delivery::CityGood},
};
use chemifacta_world::{Mineral, Position};

use crate::{
    GREAT_WORK_TOLERANCE_UG, GreatWorkDefinition, GreatWorks, InterRegionNetwork, RegionNumber,
    Result, RouteKind, World,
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
    /// 「%sの作り方を研究しましょう。…」
    Research,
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
            Self::Research => "research",
            Self::Short => "short",
            Self::AddFacility => "add_facility",
            Self::Order => "order",
            Self::Coal => "coal",
            Self::HardWater => "hard_water",
            Self::ShipStanding => "ship_standing",
        }
    }
    /// Nothing for the player to do but wait (or study).
    fn waits(self) -> bool {
        matches!(self, Self::Producing | Self::Research)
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
            Self::Factory(_) => "soda_works",
            Self::Works(kind) => kind.code(),
            Self::Mine(Mineral::Coal) => "coal_mine",
            Self::Mine(_) => "limestone_mine",
        }
    }
}

/// The facilities of a good, its raw material's first, its own last.
fn chain(item: &str) -> Vec<Facility> {
    use Facility::{Factory, Mine, Works};
    match item {
        "salt" => vec![Factory(FactoryProduct::Salt)],
        "soda_ash" => vec![Factory(FactoryProduct::SodaAsh)],
        "preserved_food" => vec![Works(WorksKind::PreservingWorks)],
        "quicklime" => vec![Mine(Mineral::Limestone), Works(WorksKind::LimeKiln)],
        "charcoal" => vec![
            Works(WorksKind::LoggingCamp),
            Works(WorksKind::CharcoalKiln),
        ],
        "dried_starch" => vec![Works(WorksKind::StarchSugarWorks)],
        "animal_glue" => vec![Works(WorksKind::GlueWorks)],
        "glass" => vec![Works(WorksKind::Glassworks)],
        "pig_iron" => vec![Works(WorksKind::BlastFurnace)],
        "coke" => vec![Works(WorksKind::CokeOvens)],
        "soap" => vec![Works(WorksKind::SoapWorks)],
        _ => Vec::new(),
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
    Ok(match facility {
        Facility::Factory(product) => industry
            .factories()
            .values()
            .filter(|f| f.product() == product)
            .map(|f| {
                Ok(Built {
                    id: f.id,
                    position: f.position,
                    stopped: !f.enabled || f.status == FactoryStatus::Stopped,
                    kg_per_day: f.last_output_kg()?,
                    fresh: false,
                    exhausted: false,
                    reason: None,
                    separated: false,
                })
            })
            .collect::<Result<_>>()?,
        Facility::Works(kind) => industry
            .works()
            .values()
            .filter(|w| works_of(w, kind))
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
        let today = self.today();
        let mut out = Vec::new();
        let mut numbers: Vec<RegionNumber> = self.regions().keys().copied().collect();
        numbers.sort_by_key(|&n| (n != home, n));
        for number in numbers {
            let state = self.region(number)?;
            for one in built(state.industry(), facility, item, today)? {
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

    /// The guidance card of the chosen great work (None: none chosen, or the
    /// chosen one is complete).
    pub fn great_work_guidance(&self) -> Result<Option<GreatWorkGuidance>> {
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
            let mut links = Vec::new();
            for facility in chain(&good.item) {
                links.push((
                    facility,
                    self.great_work_facilities(home, facility, &good.item)?,
                ));
            }
            let rate: f64 = links
                .last()
                .map_or(0.0, |(_, all)| all.iter().map(|(_, b)| b.kg_per_day).sum());
            let to_make = remaining.saturating_sub(passing) as f64 / UG_PER_KG;
            goods.push(GuidanceGood {
                item: good.item.clone(),
                kg_per_day: rate,
                days_left: (rate > 0.0).then(|| (to_make / rate).ceil() as u64),
            });
            if remaining < GREAT_WORK_TOLERANCE_UG {
                continue;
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
            let own = links.last();
            let first_of = |facility: Facility, all: &[(RegionNumber, Built)]| {
                (facility, all.first().map(|(n, b)| (*n, b.position)))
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
            let shipped = match shipped {
                Some(s) => Some(s),
                None => self.ship_material_step(&good.item, &links)?,
            };
            let next = if !state.daily && passing >= remaining.min(WORTH_SENDING_UG) {
                step(GuidanceCode::Deliver, None, None)
            } else if let Some(shipped) = shipped {
                shipped
            } else if work.phase > 1 {
                match self.hard_water_stop(home)? {
                    Some((hardness, at)) if good.item == "soap" => {
                        let mut s = step(
                            GuidanceCode::HardWater,
                            Some(Facility::Works(WorksKind::SoapWorks)),
                            Some((home, at)),
                        );
                        s.hardness_mg_l = Some(hardness);
                        s
                    }
                    _ => step(GuidanceCode::Research, None, None),
                }
            } else {
                let Some((product, made)) = own else {
                    continue;
                };
                let running = made.iter().any(|(_, b)| !b.stopped);
                // A raw material's facility is not asked for while the good's
                // own one works (its stock may come from elsewhere).
                let missing: Vec<Facility> = links
                    .iter()
                    .filter(|(_, all)| all.is_empty())
                    .map(|(f, _)| *f)
                    .collect();
                let stopped = links
                    .iter()
                    .find(|(_, all)| !all.is_empty() && all.iter().all(|(_, b)| b.stopped));
                if made.is_empty() || (!running && !missing.is_empty()) {
                    let unfound = missing.iter().any(|&f| match f {
                        Facility::Mine(mineral) => self.regions().get(&home).is_none_or(|r| {
                            r.industry().found_deposits(r.region(), mineral).is_empty()
                        }),
                        _ => false,
                    });
                    let cost: u64 = missing
                        .iter()
                        .map(|f| {
                            self.great_work_data()
                                .construction_silver
                                .get(f.code())
                                .copied()
                                .unwrap_or(0)
                        })
                        .fold(0, u64::saturating_add);
                    // The first thing still to build, and its place.
                    let first = missing.first().copied().unwrap_or(*product);
                    if unfound {
                        let mut s = step(GuidanceCode::FindResource, Some(first), None);
                        s.resource = Some("limestone");
                        s
                    } else if self.economy().funds() < cost {
                        step(GuidanceCode::Funds, Some(first), None)
                    } else {
                        let at = self.great_work_site(home, first)?.map(|p| (home, p));
                        step(GuidanceCode::Build, Some(first), at)
                    }
                } else if let Some(shortage) = {
                    let mut found = None;
                    for (facility, all) in &links {
                        found = self.trace_shortage(&good.item, *facility, all, 0)?;
                        if found.is_some() {
                            break;
                        }
                    }
                    found
                } {
                    shortage
                } else if let Some((facility, all)) = stopped {
                    let (facility, at) = first_of(*facility, all);
                    step(GuidanceCode::Stopped, Some(facility), at)
                } else {
                    let (facility, at) = first_of(*product, made);
                    step(GuidanceCode::Producing, Some(facility), at)
                }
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
