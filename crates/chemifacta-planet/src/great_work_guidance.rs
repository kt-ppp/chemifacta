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
//! - Works of phase 2 and later: the research sentence (their routes are
//!   decided with the A/B choice).
//! - Phase 1, the craft goods: the facility of the good and of its raw
//!   material. A mine cannot be built before its deposit is found, so
//!   「探しましょう」 comes before 「建てましょう」 for it.
use chemifacta_economy::regional::{
    FactoryProduct, FactoryStatus, RegionalIndustry,
    mine::MineStatus,
    works::{PreMethod, Works, WorksKind, WorksStatus, delivery::CityGood},
};
use chemifacta_world::{Mineral, Position};

use crate::{GREAT_WORK_TOLERANCE_UG, RegionNumber, Result, World};

const UG_PER_KG: f64 = 1e9;
/// Less than this in the warehouse is not worth a trip (1 kg).
const WORTH_SENDING_UG: u64 = 1_000_000_000;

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
    /// works kind, `saltworks`, `limestone_mine` or `soda_works`.
    pub facility: Option<&'static str>,
    /// The raw material to look for.
    pub resource: Option<&'static str>,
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

/// One built facility as the card sees it.
struct Built {
    position: Position,
    stopped: bool,
    kg_per_day: f64,
}

fn works_of(works: &Works, kind: WorksKind) -> bool {
    works.kind == kind
        && (kind != WorksKind::StarchSugarWorks
            || works
                .ferm
                .as_ref()
                .is_some_and(|f| f.pre == Some(PreMethod::StarchExtraction)))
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
                    position: f.position,
                    stopped: !f.enabled || f.status == FactoryStatus::Stopped,
                    kg_per_day: f.last_output_kg()?,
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
                Built {
                    position: w.position,
                    stopped,
                    kg_per_day: kg,
                }
            })
            .collect(),
        Facility::Mine(mineral) => industry
            .mines()
            .values()
            .filter(|m| m.mineral == mineral)
            .map(|m| Built {
                position: m.position,
                stopped: matches!(m.status(today), MineStatus::Stopped(_) | MineStatus::Paused),
                kg_per_day: 0.0,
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
                region
                    .forest_cells()?
                    .into_iter()
                    .filter(|f| f.woodland_m2 > 0 && f.stock_g > 0)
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
                GuidanceStep {
                    code,
                    item: good.item.clone(),
                    facility: facility.map(Facility::code),
                    resource: None,
                    region: at.map_or(home, |a| a.0),
                    position: at.map(|a| a.1),
                }
            };
            let own = links.last();
            let first_of = |facility: Facility, all: &[(RegionNumber, Built)]| {
                (facility, all.first().map(|(n, b)| (*n, b.position)))
            };
            let next = if !state.daily && passing >= remaining.min(WORTH_SENDING_UG) {
                step(GuidanceCode::Deliver, None, None)
            } else if work.phase > 1 {
                step(GuidanceCode::Research, None, None)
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
        Ok(Some(GreatWorkGuidance {
            work: key.to_owned(),
            goods,
            step: action.or(waiting),
        }))
    }
}
