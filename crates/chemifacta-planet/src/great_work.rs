//! PH1b (docs/design/ph1-phases.md, docs/process/PH1.md): the great works
//! (大事業) of the civilisation's phases. A city asks for goods; the player
//! chooses a great work, sends goods of the warehouse of that city's region,
//! and when every good has arrived the work is complete and, for a work of the
//! current phase, the next phase begins. PH2b: the reward is paid in
//! installments, in step with the goods as they arrive; completion pays what
//! is left, so the payments add up to the reward.
//!
//! - The state is created when the player first chooses a great work. A game
//!   that never chose one saves and runs as before.
//! - Delivered goods take the road of a sale (freight and days), leave the
//!   warehouse on the day they set out, and count on the day they arrive.
//!   They never enter a market and never come back.
//! - Goods of another region are first shipped to the work's region by the
//!   ordinary inter-region freight.
//! - A great work never opens a reaction, process, facility or measurement
//!   (AGENTS.md 10).
//! - PH1c: what a phase opens in the society (the regions a survey party may
//!   go to, the institute's researchers, the size of special orders) holds
//!   only in a game that turned the phase limits on at its start. Older saves
//!   and games without them are not limited. The flag is the economy's
//!   `society_scale`, so every save form carries it.
//! - No display text: phases, works, goods and refusals are keys.
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, OnceLock};

use chemifacta_core::routes::RouteBook;
use chemifacta_economy::{
    Economy, LedgerCategory, SocietyScale,
    regional::{
        RegionalIndustry,
        works::delivery::{CityGood, CityStock},
    },
    saved,
};
use chemifacta_world::Region;
use serde::{Deserialize, Serialize};

use crate::{PlanetError, RegionNumber, Result, World, ensure, ledger_region};

/// Arrived deliveries kept in the record.
pub const GREAT_WORK_LOG_LIMIT: usize = 200;
/// A good counts as delivered within this of the amount asked (1 g): lots are
/// split in whole micrograms or in kg, so the last part may miss by a hair.
pub const GREAT_WORK_TOLERANCE_UG: u64 = 1_000_000;

const UG_PER_KG: u64 = 1_000_000_000;

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PhaseData {
    pub number: u8,
    /// PH1c: the regions an expedition may survey.
    pub survey_regions: Vec<RegionNumber>,
    /// PH1c: the institute's researchers, all laboratories together.
    pub researcher_limit: u32,
    /// PH1c: the factor on the size of special orders.
    pub order_multiplier: u32,
}

impl PhaseData {
    fn scale(&self) -> SocietyScale {
        SocietyScale {
            phase: self.number,
            order_multiplier: self.order_multiplier,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GreatWorkGood {
    /// `salt`, `soda_ash` or a works item.
    pub item: String,
    pub kg: u64,
    /// Least share of the named solid on the dry basis.
    #[serde(default)]
    pub min_fraction: Option<f64>,
}

impl GreatWorkGood {
    pub fn required_ug(&self) -> u64 {
        self.kg.saturating_mul(UG_PER_KG)
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GreatWorkDefinition {
    pub key: String,
    pub phase: u8,
    /// The region whose city takes the goods.
    pub region: RegionNumber,
    pub reward: u64,
    pub goods: Vec<GreatWorkGood>,
}

/// `data/phase/great-works.toml`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GreatWorkData {
    pub schema: u32,
    pub classification: String,
    pub phases: Vec<PhaseData>,
    pub works: Vec<GreatWorkDefinition>,
    /// PH1d: the guidance card's reference construction costs, silver, by
    /// facility code (the funds check of 「建てる資金が足りません。」).
    #[serde(default)]
    pub construction_silver: BTreeMap<String, u64>,
    /// PH1g: below this many silver the card names a good to sell (0: never).
    #[serde(default)]
    pub low_funds_silver: u64,
}

impl GreatWorkData {
    pub fn from_toml(text: &str) -> Result<Self> {
        let data: Self = toml::from_str(text).map_err(|e| PlanetError::Invalid(e.to_string()))?;
        data.validate()?;
        Ok(data)
    }
    /// The bundled data, read once.
    pub fn bundled() -> Result<Arc<Self>> {
        static DATA: OnceLock<Arc<GreatWorkData>> = OnceLock::new();
        if let Some(data) = DATA.get() {
            return Ok(data.clone());
        }
        let data = Arc::new(Self::from_toml(include_str!(
            "../../../data/phase/great-works.toml"
        ))?);
        Ok(DATA.get_or_init(|| data).clone())
    }
    pub fn validate(&self) -> Result<()> {
        ensure(self.schema == 1, "great works schema")?;
        ensure(!self.phases.is_empty(), "no phase")?;
        for (i, phase) in self.phases.iter().enumerate() {
            ensure(
                usize::from(phase.number) == i + 1
                    && !phase.survey_regions.is_empty()
                    && phase.researcher_limit > 0
                    && phase.order_multiplier > 0,
                "phase",
            )?;
        }
        let mut keys = BTreeSet::new();
        for work in &self.works {
            ensure(
                !work.key.is_empty() && keys.insert(&work.key),
                "great work key",
            )?;
            ensure(
                (1..=self.last_phase()).contains(&work.phase) && !work.goods.is_empty(),
                "great work phase or goods",
            )?;
            let mut items = BTreeSet::new();
            for good in &work.goods {
                let known = CityGood::from_code(&good.item)
                    .ok_or_else(|| PlanetError::Invalid(format!("unknown good {}", good.item)))?;
                ensure(items.insert(&good.item), "great work good twice")?;
                ensure(
                    good.kg > 0 && good.kg <= u64::MAX / UG_PER_KG,
                    "great work amount",
                )?;
                if let Some(min) = good.min_fraction {
                    ensure(
                        known.has_grade() && min > 0.0 && min <= 1.0,
                        "great work quality condition",
                    )?;
                }
            }
        }
        Ok(())
    }
    pub fn last_phase(&self) -> u8 {
        u8::try_from(self.phases.len()).unwrap_or(u8::MAX)
    }
    pub fn phase(&self, number: u8) -> Option<&PhaseData> {
        self.phases.iter().find(|p| p.number == number)
    }
    /// PH1c: the researchers the institute may employ, all laboratories
    /// together (None: the game has no phase limits).
    pub fn researcher_limit(&self, economy: &Economy) -> Option<u32> {
        let scale = economy.society_scale()?;
        self.phase(scale.phase).map(|p| p.researcher_limit)
    }
    pub fn work(&self, key: &str) -> Option<&GreatWorkDefinition> {
        self.works.iter().find(|w| w.key == key)
    }
}

/// One lot on its way to a great work, or arrived (in the record).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GreatWorkShipment {
    pub work: String,
    pub item: String,
    pub micrograms: u64,
    pub freight_silver: u64,
    pub departure_day: u64,
    pub arrival_day: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GreatWorkProgress {
    /// µg arrived, by good.
    #[serde(default)]
    pub delivered: BTreeMap<String, u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub completed_day: Option<u64>,
    /// PH2b: silver of the reward already paid.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub paid: u64,
}

fn is_zero(silver: &u64) -> bool {
    *silver == 0
}

impl GreatWorkProgress {
    /// PH2b: the part of the reward earned by what has arrived: every good of
    /// the work carries an equal share of the reward, earned in proportion to
    /// the amount of it that has arrived.
    fn earned(&self, work: &GreatWorkDefinition) -> u64 {
        let sum: u128 = work
            .goods
            .iter()
            .map(|good| {
                let required = good.required_ug();
                let got = self.delivered.get(&good.item).copied().unwrap_or(0);
                u128::from(work.reward) * u128::from(got.min(required))
                    / u128::from(required.max(1))
            })
            .sum();
        // At most the reward, which is a u64.
        (sum / work.goods.len().max(1) as u128) as u64
    }
}

/// The saved state (absent until the player first chooses a great work).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GreatWorks {
    /// The current phase, from 1.
    pub phase: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub selected: Option<String>,
    /// 「毎日、倉庫にある分を送る」 for the selected great work.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub daily: bool,
    #[serde(default)]
    pub progress: BTreeMap<String, GreatWorkProgress>,
    /// On the way, in the order they set out.
    #[serde(default)]
    pub shipments: Vec<GreatWorkShipment>,
    /// Arrived, oldest first, at most `GREAT_WORK_LOG_LIMIT`.
    #[serde(default)]
    pub record: Vec<GreatWorkShipment>,
    /// PH3c: the route chosen for a good (「この製法で進める」), by
    /// [`route_mark`]. A good with one route has it without being written.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub routes: BTreeMap<String, String>,
}

/// PH3c: the key of `GreatWorks::routes`.
pub fn route_mark(work: &str, item: &str) -> String {
    format!("{work}/{item}")
}

impl GreatWorks {
    fn new() -> Self {
        Self {
            phase: 1,
            selected: None,
            daily: false,
            progress: BTreeMap::new(),
            shipments: Vec::new(),
            record: Vec::new(),
            routes: BTreeMap::new(),
        }
    }
    pub fn delivered_ug(&self, work: &str, item: &str) -> u64 {
        self.progress
            .get(work)
            .and_then(|p| p.delivered.get(item))
            .copied()
            .unwrap_or(0)
    }
    pub fn in_transit_ug(&self, work: &str, item: &str) -> u64 {
        self.shipments
            .iter()
            .filter(|s| s.work == work && s.item == item)
            .fold(0, |sum, s| sum.saturating_add(s.micrograms))
    }
    pub fn completed_day(&self, work: &str) -> Option<u64> {
        self.progress.get(work).and_then(|p| p.completed_day)
    }

    pub(crate) fn validate(&self, data: &GreatWorkData, today: u64) -> Result<()> {
        ensure(
            (1..=data.last_phase()).contains(&self.phase),
            "great works phase",
        )?;
        if let Some(key) = &self.selected {
            let work = data.work(key);
            ensure(
                work.is_some_and(|w| w.phase <= self.phase),
                "selected great work",
            )?;
        }
        ensure(!self.daily || self.selected.is_some(), "daily sending")?;
        // The good may have left the work since (the data is bundled).
        for (mark, route) in &self.routes {
            let fits = mark.split_once('/').is_some_and(|(work, item)| {
                data.work(work).is_some()
                    && RouteBook::bundled()
                        .route(route)
                        .is_some_and(|r| r.available && r.product == item)
            });
            ensure(fits, "chosen route")?;
        }
        for (key, progress) in &self.progress {
            ensure(data.work(key).is_some(), "great work progress")?;
            ensure(
                progress.completed_day.is_none_or(|d| d <= today),
                "great work completion day",
            )?;
        }
        ensure(
            self.record.len() <= GREAT_WORK_LOG_LIMIT,
            "great work record",
        )?;
        for s in &self.shipments {
            ensure(
                data.work(&s.work).is_some()
                    && s.micrograms > 0
                    && s.departure_day <= today
                    && s.arrival_day > today,
                "great work shipment",
            )?;
        }
        Ok(())
    }
}

/// Why a great work command was not carried out. The screens word them by
/// `key`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GreatWorkRefusal {
    UnknownWork,
    /// The work does not ask for that good.
    UnknownGood,
    /// The work belongs to a later phase.
    Locked,
    /// PH1c: no survey party goes to that region in the current phase.
    RegionLocked,
    Completed,
    /// Deliveries go to the chosen great work.
    NotSelected,
    /// The city of the work's region has no base yet.
    CityNotOpen,
    Amount,
    /// Everything asked of this good has arrived or is on the way.
    NothingRemaining,
    NothingHeld,
    /// What is held does not meet the quality condition.
    LowQuality {
        best: f64,
        required: f64,
    },
    NoRoad,
}

impl GreatWorkRefusal {
    pub fn key(self) -> &'static str {
        match self {
            Self::UnknownWork => "great_work.refusal.unknown_work",
            Self::UnknownGood => "great_work.refusal.unknown_good",
            Self::Locked => "great_work.refusal.locked",
            Self::RegionLocked => "great_work.refusal.region_locked",
            Self::Completed => "great_work.refusal.completed",
            Self::NotSelected => "great_work.refusal.not_selected",
            Self::CityNotOpen => "great_work.refusal.city_not_open",
            Self::Amount => "great_work.refusal.amount",
            Self::NothingRemaining => "great_work.refusal.nothing_remaining",
            Self::NothingHeld => "great_work.refusal.nothing_held",
            Self::LowQuality { .. } => "great_work.refusal.low_quality",
            Self::NoRoad => "great_work.refusal.no_road",
        }
    }
}

pub(crate) fn refuse(refusal: GreatWorkRefusal) -> PlanetError {
    PlanetError::GreatWork(refusal)
}

/// PH2b: silver of a reward paid on one day.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GreatWorkPayment {
    pub work: String,
    pub silver: u64,
    /// What was left, paid on completion (it may be 0).
    pub completion: bool,
}

/// What one planet day did to the great works (report only).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct GreatWorkDay {
    pub arrived: Vec<GreatWorkShipment>,
    /// Sent by 「毎日、倉庫にある分を送る」.
    pub sent: Vec<GreatWorkShipment>,
    /// PH1d: (work, item, least fraction) of a good the daily sending left in
    /// the warehouse because its quality misses the condition.
    pub rejected: Vec<(String, String, f64)>,
    pub completed: Vec<String>,
    /// PH2b: installments of the reward, and the rest of it on completion.
    pub payments: Vec<GreatWorkPayment>,
    /// The new phase, when one began today.
    pub phase: Option<u8>,
}

/// One good of a great work, for the screens.
#[derive(Debug, Clone, PartialEq)]
pub struct GreatWorkGoodStatus {
    pub item: String,
    pub required_ug: u64,
    pub delivered_ug: u64,
    pub in_transit_ug: u64,
    pub min_fraction: Option<f64>,
    /// In the warehouse of the work's region today.
    pub stock: CityStock,
}

/// One great work, for the screens (read only).
#[derive(Debug, Clone, PartialEq)]
pub struct GreatWorkStatus {
    pub key: String,
    pub phase: u8,
    pub region: RegionNumber,
    pub reward: u64,
    /// PH2b: silver of the reward already received.
    pub paid: u64,
    pub unlocked: bool,
    pub selected: bool,
    pub city_open: bool,
    pub completed_day: Option<u64>,
    pub goods: Vec<GreatWorkGoodStatus>,
}

/// Take up to `max_ug` of a good for `work` and describe the lot, or say why
/// none can go.
fn take(
    region: &Region,
    industry: &mut RegionalIndustry,
    work: &str,
    good: &GreatWorkGood,
    max_ug: u64,
    today: u64,
) -> Result<GreatWorkShipment> {
    let city_good =
        CityGood::from_code(&good.item).ok_or_else(|| refuse(GreatWorkRefusal::UnknownGood))?;
    let taken = industry.take_for_city(region, city_good, max_ug, good.min_fraction)?;
    if taken.micrograms == 0 {
        let stock = industry.city_stock(city_good, good.min_fraction)?;
        return Err(refuse(match (stock.best_fraction, good.min_fraction) {
            (Some(best), Some(required)) if stock.passing_ug == 0 && stock.held_ug > 0 => {
                GreatWorkRefusal::LowQuality { best, required }
            }
            _ if taken.no_road => GreatWorkRefusal::NoRoad,
            _ => GreatWorkRefusal::NothingHeld,
        }));
    }
    Ok(GreatWorkShipment {
        work: work.to_owned(),
        item: good.item.clone(),
        micrograms: taken.micrograms,
        freight_silver: taken.freight_silver,
        departure_day: today,
        arrival_day: today.checked_add(taken.days).ok_or(PlanetError::Overflow)?,
    })
}

impl World {
    /// The great works state (None until the player first chooses one).
    pub fn great_works(&self) -> Option<&GreatWorks> {
        self.great_works.as_ref()
    }
    /// PH3i.1: what the city's merchants of the region ask now for a kg of a
    /// chemical the works buy themselves (the FERM2 and ADV1e merchants'
    /// codes); None when the region has no such price.
    pub fn works_merchant_price_per_kg(&self, number: RegionNumber, code: &str) -> Option<f64> {
        let prices = self.region(number).ok()?.industry().input_prices().ok()?;
        prices.ferm2_price(code).ok().filter(|p| p.is_finite())
    }

    pub fn great_work_data(&self) -> &GreatWorkData {
        &self.great_work_data
    }
    /// Tests only: other amounts and conditions for the same keys.
    #[doc(hidden)]
    pub fn set_great_work_data(&mut self, data: GreatWorkData) -> Result<()> {
        data.validate()?;
        self.great_work_data = Arc::new(data);
        Ok(())
    }
    /// The current phase (1 before any choice).
    pub fn great_work_phase(&self) -> u8 {
        self.great_works.as_ref().map_or(1, |g| g.phase)
    }

    /// PH1c: turn the phase limits on (one replayed economy command), at the
    /// start of a new game only: never for an older save. Returns whether
    /// they were off.
    pub fn start_society_limits(&mut self) -> Result<bool> {
        if self.economy().society_scale().is_some() {
            return Ok(false);
        }
        let scale = self.phase_data()?.scale();
        Ok(self.economy_mut().set_society_scale(scale)?)
    }
    /// PH1c: what the current phase opens, in a game with phase limits (None:
    /// nothing is limited).
    pub fn society_limits(&self) -> Option<&PhaseData> {
        self.economy().society_scale()?;
        self.great_work_data.phase(self.great_work_phase())
    }
    fn phase_data(&self) -> Result<&PhaseData> {
        self.great_work_data
            .phase(self.great_work_phase())
            .ok_or(PlanetError::Missing("phase"))
    }
    /// Keep the economy's copy of the phase's order scale up to date (a new
    /// phase, or revised phase data). A game without phase limits is left
    /// alone.
    fn sync_society(&mut self) -> Result<()> {
        if self.economy().society_scale().is_some() {
            let scale = self.phase_data()?.scale();
            self.economy_mut().set_society_scale(scale)?;
        }
        Ok(())
    }

    /// 「この大事業を選ぶ」: any great work of the current or an earlier phase
    /// that is not complete. Choosing another one stops the daily sending.
    pub fn select_great_work(&mut self, key: &str) -> Result<()> {
        let work = self
            .great_work_data
            .work(key)
            .ok_or_else(|| refuse(GreatWorkRefusal::UnknownWork))?;
        if work.phase > self.great_work_phase() {
            return Err(refuse(GreatWorkRefusal::Locked));
        }
        if self
            .great_works
            .as_ref()
            .is_some_and(|g| g.completed_day(key).is_some())
        {
            return Err(refuse(GreatWorkRefusal::Completed));
        }
        let state = self.great_works.get_or_insert_with(GreatWorks::new);
        if state.selected.as_deref() != Some(key) {
            state.selected = Some(key.to_owned());
            state.daily = false;
            self.stop_standing_for_other_works(key);
        }
        Ok(())
    }

    /// PH3c 「この製法で進める」: the route of a good of a great work of the
    /// current or an earlier phase. It unlocks nothing: the guidance card
    /// follows its steps.
    pub fn select_great_work_route(&mut self, key: &str, item: &str, route: &str) -> Result<()> {
        let work = self
            .great_work_data
            .work(key)
            .ok_or_else(|| refuse(GreatWorkRefusal::UnknownWork))?;
        if work.phase > self.great_work_phase() {
            return Err(refuse(GreatWorkRefusal::Locked));
        }
        let book = RouteBook::bundled();
        if !work.goods.iter().any(|g| g.item == item)
            || !book
                .route(route)
                .is_some_and(|r| r.available && r.product == item)
        {
            return Err(refuse(GreatWorkRefusal::UnknownGood));
        }
        // A good with one route needs no note.
        if book.routes_of(item).filter(|r| r.available).count() < 2 {
            return Ok(());
        }
        self.great_works
            .get_or_insert_with(GreatWorks::new)
            .routes
            .insert(route_mark(key, item), route.to_owned());
        Ok(())
    }

    /// 「毎日、倉庫にある分を送る」 on or off, for the chosen great work.
    pub fn set_great_work_daily(&mut self, on: bool) -> Result<()> {
        let state = self
            .great_works
            .as_mut()
            .filter(|g| g.selected.is_some())
            .ok_or_else(|| refuse(GreatWorkRefusal::NotSelected))?;
        let key = state.selected.clone().unwrap_or_default();
        if on && state.completed_day(&key).is_some() {
            return Err(refuse(GreatWorkRefusal::Completed));
        }
        state.daily = on;
        Ok(())
    }

    /// The work and good of a delivery of the chosen great work, and the µg
    /// that may still set out (at most `max_ug`).
    fn delivery_order(
        &self,
        key: &str,
        item: &str,
        max_ug: u64,
    ) -> Result<(RegionNumber, GreatWorkGood, u64)> {
        let work = self
            .great_work_data
            .work(key)
            .ok_or_else(|| refuse(GreatWorkRefusal::UnknownWork))?;
        let state = self
            .great_works
            .as_ref()
            .filter(|g| g.selected.as_deref() == Some(key))
            .ok_or_else(|| refuse(GreatWorkRefusal::NotSelected))?;
        if state.completed_day(key).is_some() {
            return Err(refuse(GreatWorkRefusal::Completed));
        }
        let good = work
            .goods
            .iter()
            .find(|g| g.item == item)
            .ok_or_else(|| refuse(GreatWorkRefusal::UnknownGood))?;
        let remaining = good
            .required_ug()
            .saturating_sub(state.delivered_ug(key, item))
            .saturating_sub(state.in_transit_ug(key, item));
        if remaining < GREAT_WORK_TOLERANCE_UG {
            return Err(refuse(GreatWorkRefusal::NothingRemaining));
        }
        if !self.regions().contains_key(&work.region) {
            return Err(refuse(GreatWorkRefusal::CityNotOpen));
        }
        Ok((work.region, good.clone(), remaining.min(max_ug)))
    }

    fn max_ug(max_kg: f64) -> Result<u64> {
        if !(max_kg > 0.0 && max_kg.is_finite()) {
            return Err(refuse(GreatWorkRefusal::Amount));
        }
        // Saturates for very large requests; the need bounds it below.
        let ug = (max_kg * UG_PER_KG as f64).floor() as u64;
        if ug == 0 {
            return Err(refuse(GreatWorkRefusal::Amount));
        }
        Ok(ug)
    }

    /// What delivering up to `max_kg` of `item` would send today: amount,
    /// freight and arrival (read only).
    pub fn quote_great_work_delivery(
        &self,
        key: &str,
        item: &str,
        max_kg: f64,
    ) -> Result<GreatWorkShipment> {
        let (number, good, max_ug) = self.delivery_order(key, item, Self::max_ug(max_kg)?)?;
        let state = self.region(number)?;
        let mut industry = state.industry().clone();
        take(
            state.region(),
            &mut industry,
            key,
            &good,
            max_ug,
            self.today(),
        )
    }

    /// 「納品する」: the goods leave the warehouse of the work's region today,
    /// the freight is paid, and they count when they arrive. Atomic.
    pub fn deliver_great_work(
        &mut self,
        key: &str,
        item: &str,
        max_kg: f64,
    ) -> Result<GreatWorkShipment> {
        let max_ug = Self::max_ug(max_kg)?;
        self.send_to_great_work(key, item, max_ug)
    }

    fn send_to_great_work(
        &mut self,
        key: &str,
        item: &str,
        max_ug: u64,
    ) -> Result<GreatWorkShipment> {
        let (number, good, max_ug) = self.delivery_order(key, item, max_ug)?;
        let today = self.today();
        let shipment = self.with_region(number, |region, industry, economy| {
            let shipment = take(region, industry, key, &good, max_ug, today)?;
            if shipment.freight_silver > 0 {
                economy.expense_in(
                    LedgerCategory::Transport,
                    shipment.freight_silver,
                    saved::LEDGER_TRANSPORT,
                    ledger_region(number),
                )?;
            }
            Ok(shipment)
        })?;
        if let Some(state) = self.great_works.as_mut() {
            state.shipments.push(shipment.clone());
        }
        Ok(shipment)
    }

    /// The day's great works, after the regions, the economy and the freight
    /// of the day: arrivals count and pay their share of the reward, complete
    /// works pay the rest and may begin the next phase, then the daily sending sets out. A new phase's
    /// order scale holds from the next day's orders.
    pub(crate) fn advance_great_works(&mut self) -> Result<GreatWorkDay> {
        let day = self.arrive_and_send()?;
        self.sync_society()?;
        Ok(day)
    }

    fn arrive_and_send(&mut self) -> Result<GreatWorkDay> {
        let mut day = GreatWorkDay::default();
        let today = self.today();
        let data = self.great_work_data.clone();
        let Some(state) = self.great_works.as_mut() else {
            return Ok(day);
        };
        let (arrived, moving): (Vec<_>, Vec<_>) = std::mem::take(&mut state.shipments)
            .into_iter()
            .partition(|s| s.arrival_day <= today);
        state.shipments = moving;
        for shipment in &arrived {
            let delivered = state
                .progress
                .entry(shipment.work.clone())
                .or_default()
                .delivered
                .entry(shipment.item.clone())
                .or_default();
            *delivered = delivered
                .checked_add(shipment.micrograms)
                .ok_or(PlanetError::Overflow)?;
            state.record.push(shipment.clone());
        }
        let excess = state.record.len().saturating_sub(GREAT_WORK_LOG_LIMIT);
        state.record.drain(..excess);
        day.arrived = arrived;
        let mut payments = Vec::new();
        for work in &data.works {
            let Some(progress) = state.progress.get_mut(&work.key) else {
                continue;
            };
            if progress.completed_day.is_some() {
                continue;
            }
            let complete = work.goods.iter().all(|good| {
                progress
                    .delivered
                    .get(&good.item)
                    .copied()
                    .unwrap_or(0)
                    .saturating_add(GREAT_WORK_TOLERANCE_UG)
                    > good.required_ug()
            });
            let due = if complete {
                work.reward
            } else if day.arrived.iter().any(|s| s.work == work.key) {
                progress.earned(work)
            } else {
                continue;
            };
            // Revised data may ask less than was already paid.
            let silver = due.saturating_sub(progress.paid);
            progress.paid = progress.paid.max(due);
            if silver > 0 || complete {
                payments.push((
                    work.region,
                    GreatWorkPayment {
                        work: work.key.clone(),
                        silver,
                        completion: complete,
                    },
                ));
            }
            if !complete {
                continue;
            }
            progress.completed_day = Some(today);
            day.completed.push(work.key.clone());
            if state.selected.as_deref() == Some(work.key.as_str()) {
                state.daily = false;
            }
            if work.phase == state.phase && state.phase < data.last_phase() {
                state.phase += 1;
                day.phase = Some(state.phase);
            }
        }
        let daily = state.selected.clone().filter(|_| state.daily);
        for (region, payment) in payments {
            if payment.silver > 0 {
                // The ledger's description is a key (worded by the screens).
                self.economy_mut().credit_in(
                    LedgerCategory::OrderReward,
                    payment.silver,
                    &format!("great_work.{}", payment.work),
                    ledger_region(region),
                )?;
            }
            day.payments.push(payment);
        }
        if let Some(key) = daily
            && let Some(work) = data.work(&key)
        {
            for good in &work.goods {
                match self.send_to_great_work(&key, &good.item, u64::MAX) {
                    Ok(shipment) => day.sent.push(shipment),
                    // Nothing to send today: the day goes on.
                    Err(PlanetError::GreatWork(_) | PlanetError::InsufficientFunds { .. }) => {}
                    Err(e) => return Err(e),
                }
                if let Some(min) = good.min_fraction
                    && let Some(city_good) = CityGood::from_code(&good.item)
                    && let Some(region) = self.regions().get(&work.region)
                {
                    let stock = region.industry().city_stock(city_good, Some(min))?;
                    if stock.held_ug.saturating_sub(stock.passing_ug) >= GREAT_WORK_TOLERANCE_UG {
                        day.rejected.push((key.clone(), good.item.clone(), min));
                    }
                }
            }
        }
        Ok(day)
    }

    /// Every great work of the data with its progress and the stock of its
    /// region (read only).
    pub fn great_work_statuses(&self) -> Result<Vec<GreatWorkStatus>> {
        let current = self.great_work_phase();
        let state = self.great_works.as_ref();
        self.great_work_data
            .works
            .iter()
            .map(|work| {
                let region = self.regions().get(&work.region);
                let goods = work
                    .goods
                    .iter()
                    .map(|good| {
                        let stock = match (region, CityGood::from_code(&good.item)) {
                            (Some(r), Some(city_good)) => {
                                r.industry().city_stock(city_good, good.min_fraction)?
                            }
                            _ => CityStock::default(),
                        };
                        Ok(GreatWorkGoodStatus {
                            item: good.item.clone(),
                            required_ug: good.required_ug(),
                            delivered_ug: state
                                .map_or(0, |g| g.delivered_ug(&work.key, &good.item)),
                            in_transit_ug: state
                                .map_or(0, |g| g.in_transit_ug(&work.key, &good.item)),
                            min_fraction: good.min_fraction,
                            stock,
                        })
                    })
                    .collect::<Result<Vec<_>>>()?;
                Ok(GreatWorkStatus {
                    key: work.key.clone(),
                    phase: work.phase,
                    region: work.region,
                    reward: work.reward,
                    // A work completed before PH2b was paid in one sum.
                    paid: state
                        .and_then(|g| g.progress.get(&work.key))
                        .map_or(0, |p| {
                            if p.completed_day.is_some() {
                                work.reward
                            } else {
                                p.paid
                            }
                        }),
                    unlocked: work.phase <= current,
                    selected: state.is_some_and(|g| g.selected.as_deref() == Some(&work.key)),
                    city_open: region.is_some(),
                    completed_day: state.and_then(|g| g.completed_day(&work.key)),
                    goods,
                })
            })
            .collect()
    }
}
