//! NUC1d-2 (docs/process/NUC1d.md): the uranium works, the monazite works and
//! the radium room.
//!
//! Each working day a works takes its feed (the ore of the mines' lots, or the
//! radioactive residue of the warehouse for the radium room), runs it through
//! the flowsheet of `chemifacta_core::nuclear::works` with the reagents it buys
//! from the merchants, and puts the products in the warehouse: uranium yellow
//! (a colourant raw material), thorium nitrate solution (gas-mantle), a
//! rare-earth oxalate and a radium-barium chloride concentrate (luminous
//! paint). Nothing it makes goes further: no enrichment, no reprocessing.
//!
//! The solids that stay radioactive go to the residue item (the radium room's
//! feed), the solutions to the liquor item; the gas leaves by the stack (radon
//! as an inventory of the released lot, not as a dose). The lots keep their
//! nuclides and decay a day at a time (`decay_nuclide_lots`): decay changes the
//! elements, and the works' element account carries that as the elements that
//! come into being (inputs) and those that are gone (`decayed`).
//!
//! Doses: the external gamma dose of a worker a day is the dose rate of the
//! feed lot at the work distance for the hours of the settings, plus the
//! product's; the rolling year is kept and compared with a stated hypothetical
//! limit. It makes no illness. Radon is a concentration in the room's air from
//! the day's release and the air changes (the player's setting); no dose is
//! made from it.
//!
//! NUC1f (docs/process/NUC1f.md): safety. The player puts a flat shield (lead,
//! water or concrete) before the feed and the product, chooses the working
//! distances (farther takes more hands) and keeps a roster of radiation workers
//! larger than the crew. Each worker's dose of the rolling year is kept; the day's
//! crew is drawn from the least dosed, none who would pass the stated
//! hypothetical limit; with too few the works stands (`dose_limit`, the roster is
//! still paid). On a working day a spill (of the product or the liquor) or a dust
//! release (of the feed) may happen (rolled from the seed, the day and the works'
//! id); what falls stays on the works' floor with its nuclides, adds to the
//! workers' dose and lies there until it is cleaned up into the residue store.
//! No illness is modelled.
//!
//! [simplification] A day's batch is instantaneous at the day's end; the step
//! times of the bench (hours) are carried in the record, not played. The lot is
//! a point source without self-absorption. The reagents are the
//! merchants' and carry the freight of the road from the city.

use super::explosives::daily_uniform;
use super::*;
use chemifacta_core::nuclear::{
    DecayPropagator, NuclideTable,
    dose::{
        Shield, ShieldMaterial, gamma_dose_rate_msv_per_h, radon_concentration_bq_per_m3,
        shielded_dose_rate_msv_per_h,
    },
    radiation::RadiationTable,
    radiochem::{RadioSettings, RadiochemError},
    works::{NucBatch, NucFlow, NucMake, Product, run},
};
use std::sync::{Arc, OnceLock};

/// The material of the mines' lots the works take.
pub const ORE_URANINITE: &str = "material.uraninite_ore";
pub const ORE_MONAZITE: &str = "material.monazite_sand";

/// The settings of the economy's side (data/economy/works.toml `[nuc1]`).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Nuc1Settings {
    /// Silver a kg of each merchants' chemical, by the formula of the step's reagent.
    pub reagent_silver_per_kg: BTreeMap<String, f64>,
    pub work: Nuc1Work,
    /// NUC1e: the buyers' standards of the products.
    pub spec: Nuc1Spec,
    /// NUC1e: the disposal of the radioactive stores.
    pub disposal: Nuc1Disposal,
    /// NUC1f: shields, distances, the roster and the handling accidents.
    pub safety: Nuc1Safety,
}

/// NUC1f [暫定 but the lead price: data/economy/works.toml].
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Nuc1Safety {
    pub distance_max_m: f64,
    /// The extra hands per (distance / default distance - 1) of a station.
    pub distance_crew_factor: f64,
    pub roster_max_factor: f64,
    /// The face of the shield before each station, m2.
    pub feed_shield_m2: f64,
    pub product_shield_m2: f64,
    pub shield_silver_per_kg: BTreeMap<String, f64>,
    pub shield_max_cm: BTreeMap<String, f64>,
    pub spill_daily_probability: f64,
    pub dust_daily_probability: f64,
    /// What the drip tray (spills) and the enclosure (dust) multiply the chance by.
    pub safeguard_factor: f64,
    pub drip_tray_silver: u64,
    pub dust_enclosure_silver: u64,
    /// The share of the day's product or liquor a spill drops, and of the feed a
    /// dust release raises, and of the dust that leaves by the stack.
    pub spill_fraction: f64,
    pub dust_fraction: f64,
    pub dust_air_share: f64,
    /// A worker's distance to the contaminated floor and hours beside it a day.
    pub floor_distance_m: f64,
    pub floor_hours: f64,
    pub cleanup_silver_per_kg: f64,
}

impl Nuc1Safety {
    fn valid(&self, work: &Nuc1Work) -> bool {
        let share = |x: f64| (0.0..=1.0).contains(&x);
        let positive = |x: f64| x.is_finite() && x > 0.0;
        let by_material = |m: &BTreeMap<String, f64>| {
            m.len() == ShieldMaterial::ALL.len()
                && ShieldMaterial::ALL
                    .iter()
                    .all(|k| m.get(k.code()).is_some_and(|v| positive(*v)))
        };
        self.distance_max_m >= work.feed_distance_m
            && self.distance_max_m >= work.product_distance_m
            && self.distance_crew_factor.is_finite()
            && self.distance_crew_factor >= 0.0
            && self.roster_max_factor >= 1.0
            && self.roster_max_factor <= 20.0
            && positive(self.feed_shield_m2)
            && positive(self.product_shield_m2)
            && by_material(&self.shield_silver_per_kg)
            && by_material(&self.shield_max_cm)
            && share(self.spill_daily_probability)
            && share(self.dust_daily_probability)
            && share(self.safeguard_factor)
            && share(self.spill_fraction)
            && share(self.dust_fraction)
            && share(self.dust_air_share)
            && self.floor_distance_m >= chemifacta_core::nuclear::dose::MIN_DISTANCE_M
            && self.floor_hours >= 0.0
            && self.cleanup_silver_per_kg.is_finite()
            && self.cleanup_silver_per_kg >= 0.0
    }
}

/// NUC1f: the two places a worker handles a source at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NucStation {
    Feed,
    Product,
}

impl NucStation {
    pub fn code(self) -> &'static str {
        match self {
            Self::Feed => "feed",
            Self::Product => "product",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        [Self::Feed, Self::Product]
            .into_iter()
            .find(|s| s.code() == code)
    }
}

/// NUC1f: what lowers the chance of a handling accident.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NucSafeguard {
    DripTray,
    DustEnclosure,
}

impl NucSafeguard {
    pub fn code(self) -> &'static str {
        match self {
            Self::DripTray => "drip_tray",
            Self::DustEnclosure => "dust_enclosure",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        [Self::DripTray, Self::DustEnclosure]
            .into_iter()
            .find(|s| s.code() == code)
    }
}

/// NUC1f: the player's safety settings of a works; all absent as built.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NucSafety {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feed_shield: Option<Shield>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub product_shield: Option<Shield>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feed_distance_m: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub product_distance_m: Option<f64>,
    /// The roster over the hands the day takes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub roster_factor: Option<f64>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub drip_tray: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub dust_enclosure: bool,
}

impl NucSafety {
    fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

/// NUC1f: the hands a day takes and the roster they are drawn from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NucStaffing {
    pub needed: u64,
    pub roster: u64,
}

/// NUC1f: a spill or a dust release of a day.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NucAccident {
    pub kind: IncidentKind,
    pub floor_kg: f64,
    pub air_kg: f64,
    /// The activity that fell on the floor, Bq.
    pub floor_bq: f64,
}

/// NUC1f: what lies on a works' floor (it stays when the works is demolished).
#[derive(Debug, Clone, PartialEq)]
pub struct NucContamination {
    pub works: u64,
    pub position: Position,
    pub kg: f64,
    pub bq: BTreeMap<String, f64>,
    /// External gamma dose rate at the workers' distance, mSv/h.
    pub dose_msv_per_h: f64,
    pub first_day: u64,
    pub last_day: u64,
}

const FLOOR_PORT: &str = "nuc1-floor";
const SPILL_TAG: u64 = 0x4e55_4331_6601_0001;
const SPILL_SOURCE_TAG: u64 = 0x4e55_4331_6601_0002;
const DUST_TAG: u64 = 0x4e55_4331_6601_0003;

/// NUC1e: what the buyers take [暫定: no source of the buyers' standards was read].
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Nuc1Spec {
    /// Uranium yellow: the uranium's share of the mass at least.
    pub uranium_yellow_u_mass_min: f64,
    /// Thorium nitrate: thorium over thorium and rare earths (mol) at least.
    pub thorium_th_share_min: f64,
    /// Rare-earth oxalate: thorium over thorium and rare earths (mol) at most.
    pub oxalate_th_share_max: f64,
    /// Radium chloride: the radium's share of the radium and barium (mol) at least.
    pub radium_share_min: f64,
}

/// NUC1e: the disposal of the radioactive residue and liquor [暫定].
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Nuc1Disposal {
    /// Silver a kg of the stores disposed (the carting, the evaporation of the
    /// liquor and the burying).
    pub silver_per_kg: f64,
    /// The distance the dose rate of a site is given at, m.
    pub site_distance_m: f64,
    /// The share of the radon the radium of a site makes that leaves the ground
    /// (the emanation of an uncovered heap) [暫定]. ENV2: also the share of the
    /// radon that a lot on the land gives to the air (a game with `radon_to_air`).
    pub emanation: f64,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Nuc1Work {
    pub feed_distance_m: f64,
    pub feed_hours: f64,
    pub product_distance_m: f64,
    pub product_hours: f64,
    pub shift_hours: f64,
    pub room_m3: f64,
    pub ventilation_per_hour: f64,
    pub ventilation_min_per_hour: f64,
    pub ventilation_max_per_hour: f64,
    pub annual_limit_msv: f64,
    pub year_days: u64,
    pub store_limit_kg: f64,
}

impl Nuc1Settings {
    pub(super) fn validate(&self) -> Result<()> {
        let w = &self.work;
        let positive = |x: f64| x.is_finite() && x > 0.0;
        ensure(
            !self.reagent_silver_per_kg.is_empty()
                && self
                    .reagent_silver_per_kg
                    .values()
                    .all(|p| p.is_finite() && *p >= 0.0)
                && w.feed_distance_m >= chemifacta_core::nuclear::dose::MIN_DISTANCE_M
                && w.product_distance_m >= chemifacta_core::nuclear::dose::MIN_DISTANCE_M
                && w.feed_hours >= 0.0
                && w.product_hours >= 0.0
                && positive(w.shift_hours)
                && positive(w.room_m3)
                && positive(w.ventilation_min_per_hour)
                && w.ventilation_min_per_hour <= w.ventilation_per_hour
                && w.ventilation_per_hour <= w.ventilation_max_per_hour
                && positive(w.annual_limit_msv)
                && (1..=3660).contains(&w.year_days)
                && positive(w.store_limit_kg)
                && self.spec.uranium_yellow_u_mass_min > 0.0
                && (0.0..=1.0).contains(&self.spec.thorium_th_share_min)
                && (0.0..=1.0).contains(&self.spec.oxalate_th_share_max)
                && (0.0..=1.0).contains(&self.spec.radium_share_min)
                && self.disposal.silver_per_kg.is_finite()
                && self.disposal.silver_per_kg >= 0.0
                && self.disposal.site_distance_m >= chemifacta_core::nuclear::dose::MIN_DISTANCE_M
                && (0.0..=1.0).contains(&self.disposal.emanation)
                && self.safety.valid(w),
            "invalid NUC1 works settings",
        )
    }

    fn price(&self, formula: &str) -> Result<f64> {
        self.reagent_silver_per_kg
            .get(formula)
            .copied()
            .ok_or_else(|| error(format!("no price for the merchant's {formula}")))
    }
}

/// A NUC1d works' state: the room's air changes (the player's setting) and
/// the dose of a worker a day over the rolling year.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NucWorksState {
    pub ventilation_per_hour: f64,
    /// (day, mSv a worker) of the days kept; at most the year of the settings.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dose_days: Vec<(u64, f64)>,
    /// NUC1f: the player's safety settings.
    #[serde(default, skip_serializing_if = "NucSafety::is_default")]
    pub safety: NucSafety,
    /// NUC1f: who worked each day of `dose_days`, as ranges [from, to) of the
    /// roster's numbers. A day without them (a record from before) was the crew.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub shifts: BTreeMap<u64, Vec<(u32, u32)>>,
}

impl NucWorksState {
    pub fn new(settings: &Nuc1Settings) -> Self {
        Self {
            ventilation_per_hour: settings.work.ventilation_per_hour,
            dose_days: Vec::new(),
            safety: NucSafety::default(),
            shifts: BTreeMap::new(),
        }
    }

    pub fn distance_m(&self, station: NucStation, work: &Nuc1Work) -> f64 {
        match station {
            NucStation::Feed => self.safety.feed_distance_m.unwrap_or(work.feed_distance_m),
            NucStation::Product => self
                .safety
                .product_distance_m
                .unwrap_or(work.product_distance_m),
        }
    }

    pub fn shield(&self, station: NucStation) -> Option<Shield> {
        match station {
            NucStation::Feed => self.safety.feed_shield,
            NucStation::Product => self.safety.product_shield,
        }
    }

    /// The hands and the roster of a works whose crew is `crew`.
    pub fn staffing(&self, crew: u64, settings: &Nuc1Settings) -> NucStaffing {
        let w = &settings.work;
        let farther = (self.distance_m(NucStation::Feed, w) / w.feed_distance_m - 1.0)
            + (self.distance_m(NucStation::Product, w) / w.product_distance_m - 1.0);
        let up = |x: f64| (x - 1e-9).ceil().max(0.0) as u64;
        let needed = up(crew as f64 * (1.0 + settings.safety.distance_crew_factor * farther));
        let roster = up(needed as f64 * self.safety.roster_factor.unwrap_or(1.0));
        NucStaffing {
            needed,
            roster: roster.max(needed),
        }
    }

    /// The dose of each of the first `workers` numbers over the days kept from
    /// `day` back a year, mSv.
    pub fn worker_year_doses(&self, workers: u64, crew: u64, day: u64, year_days: u64) -> Vec<f64> {
        let mut out = vec![0.0; workers as usize];
        let legacy = [(0, u32::try_from(crew).unwrap_or(u32::MAX))];
        for (d, msv) in &self.dose_days {
            if *d + year_days <= day {
                continue;
            }
            for (from, to) in self.shifts.get(d).map_or(&legacy[..], Vec::as_slice) {
                let to = (*to as usize).min(out.len());
                for dose in out.iter_mut().take(to).skip(*from as usize) {
                    *dose += msv;
                }
            }
        }
        out
    }
}

/// The least dosed `needed` workers who stay within the limit with `today`, as
/// ranges of their numbers; None when there are too few.
fn assign(year: &[f64], needed: u64, today: f64, limit: f64) -> Option<Vec<(u32, u32)>> {
    let mut free: Vec<(f64, u32)> = year
        .iter()
        .enumerate()
        .filter(|(_, d)| **d + today <= limit)
        .map(|(i, d)| (*d, i as u32))
        .collect();
    if (free.len() as u64) < needed {
        return None;
    }
    free.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    let mut chosen: Vec<u32> = free.iter().take(needed as usize).map(|x| x.1).collect();
    chosen.sort_unstable();
    let mut ranges: Vec<(u32, u32)> = Vec::new();
    for i in chosen {
        match ranges.last_mut() {
            Some(r) if r.1 == i => r.1 += 1,
            _ => ranges.push((i, i + 1)),
        }
    }
    Some(ranges)
}

/// What a NUC1d works made and what its workers got on its last working day.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NucRecord {
    /// The feed taken, kg.
    pub feed_kg: f64,
    /// The merchants' chemicals by formula, kg, and their silver.
    pub reagent_kg: BTreeMap<String, f64>,
    pub reagent_silver: u64,
    /// The solids to the residue store, the solutions to the liquor store and the gas
    /// to the stack, kg.
    pub residue_kg: f64,
    pub liquor_kg: f64,
    pub gas_kg: f64,
    /// The bench's working time of the steps, h (not played).
    pub step_hours: f64,
    /// External gamma dose rate of the feed at the work distance, mSv/h.
    pub feed_msv_per_h: f64,
    /// The dose of a worker today (feed, product and floor), mSv; the highest
    /// rolling year's sum among today's crew; whether any of the roster is above
    /// the stated hypothetical limit.
    pub dose_msv: f64,
    pub dose_year_msv: f64,
    pub over_limit: bool,
    /// Radon (Rn-222 and Rn-220) in the room's air from today's release, Bq/m3, and the
    /// air changes an hour it was computed with.
    pub radon_bq_per_m3: f64,
    pub ventilation_per_hour: f64,
    /// NUC1f: today's hands and the roster; the floor's part of the dose, mSv;
    /// the day's accidents.
    #[serde(default, skip_serializing_if = "is_none_of")]
    pub needed: u64,
    #[serde(default, skip_serializing_if = "is_none_of")]
    pub roster: u64,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub floor_msv: f64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub accidents: Vec<NucAccident>,
}

/// A record from before NUC1f has no hands counted.
fn is_none_of(x: &u64) -> bool {
    *x == 0
}

fn is_zero(x: &f64) -> bool {
    *x == 0.0
}

struct Tables {
    nuclides: Arc<NuclideTable>,
    radiation: Arc<RadiationTable>,
    radio: Arc<RadioSettings>,
    flow: Arc<NucFlow>,
}

fn tables() -> Result<&'static Tables> {
    static T: OnceLock<std::result::Result<Tables, String>> = OnceLock::new();
    T.get_or_init(|| {
        let e = |x: &dyn std::fmt::Display| x.to_string();
        Ok(Tables {
            nuclides: NuclideTable::builtin().map_err(|x| e(&x))?,
            radiation: RadiationTable::builtin().map_err(|x| e(&x))?,
            radio: RadioSettings::builtin().map_err(|x| e(&x))?,
            flow: NucFlow::builtin().map_err(|x| e(&x))?,
        })
    })
    .as_ref()
    .map_err(|e| error(e.clone()))
}

fn day_propagator() -> Result<&'static DecayPropagator> {
    static P: OnceLock<std::result::Result<DecayPropagator, String>> = OnceLock::new();
    P.get_or_init(|| {
        let t = NuclideTable::builtin().map_err(|e| e.to_string())?;
        DecayPropagator::new(&t, 86_400.0).map_err(|e| e.to_string())
    })
    .as_ref()
    .map_err(|e| error(e.clone()))
}

fn make_of(kind: WorksKind) -> Result<NucMake> {
    match kind {
        WorksKind::UraniumWorks => Ok(NucMake::Uranium),
        WorksKind::MonaziteWorks => Ok(NucMake::Monazite),
        WorksKind::RadiumRoom => Ok(NucMake::Radium),
        _ => Err(error("not a NUC1d works")),
    }
}

/// The warehouse item a product is kept as.
pub fn product_item(p: Product) -> &'static str {
    match p {
        Product::UraniumYellow => URANIUM_YELLOW,
        Product::ThoriumNitrate => THORIUM_NITRATE,
        Product::RareEarthOxalate => RARE_EARTH_OXALATE,
        Product::RadiumChloride => RADIUM_CHLORIDE,
    }
}

fn kg_of(lot: &Lot) -> Result<f64> {
    lot_kg(lot)
}

impl RegionalIndustry {
    /// What the radioactive stores hold, kg.
    fn nuc1_store_kg(&self) -> Result<f64> {
        Ok(self.works_item_kg(RADIOACTIVE_RESIDUE)? + self.works_item_kg(RADIOACTIVE_LIQUOR)?)
    }

    pub(super) fn nuc1_works_ready(
        &self,
        works: &Works,
    ) -> Result<std::result::Result<(), WorksReason>> {
        let settings = &WorksSettings::bundled()?.nuc1;
        match works.kind {
            WorksKind::UraniumWorks => {
                if self.furnace_lots(ORE_URANINITE).is_empty() {
                    return Ok(Err(WorksReason::NoOre));
                }
            }
            WorksKind::MonaziteWorks => {
                if self.furnace_lots(ORE_MONAZITE).is_empty() {
                    return Ok(Err(WorksReason::NoOre));
                }
            }
            _ => {
                if self.works_item_kg(RADIOACTIVE_RESIDUE)? <= 0.0 {
                    return Ok(Err(WorksReason::NoRadioactiveResidue));
                }
                return Ok(Ok(()));
            }
        }
        if self.nuc1_store_kg()? >= settings.work.store_limit_kg {
            return Ok(Err(WorksReason::WasteFull));
        }
        Ok(Ok(()))
    }

    /// One working day of a uranium works, a monazite works or a radium room.
    pub(super) fn nuc1_day(
        &mut self,
        settings: &WorksSettings,
        works: &mut Works,
        day: u64,
        _emissions: &mut Vec<chemifacta_environment::Emission>,
        at: Today<'_>,
    ) -> Result<std::result::Result<(WorksRecord, u64), WorksReason>> {
        let make = make_of(works.kind)?;
        let t = tables()?;
        let e = elements()?;
        let nuc = &settings.nuc1;
        let pos = works.position;
        let rate_kg = works.grams_per_day as f64 / 1000.0;
        let item_feed_missing = match make {
            NucMake::Radium => WorksReason::NoRadioactiveResidue,
            _ => WorksReason::NoOre,
        };

        // The feed: a draw of the mines' lots, or a plan of the residue item.
        enum Feed {
            Ore(Box<Draw>),
            Residue(ItemPlan),
        }
        let (preview, feed_freight, feed) = match make {
            NucMake::Uranium | NucMake::Monazite => {
                let material = if make == NucMake::Uranium {
                    ORE_URANINITE
                } else {
                    ORE_MONAZITE
                };
                let draw = self.draw(material, rate_kg, at.road, at.region, pos)?;
                let Some(lot) = draw.lot.clone() else {
                    return Ok(Err(WorksReason::NoOre));
                };
                let freight = draw.freight(1.0);
                (lot, freight, Feed::Ore(Box::new(draw)))
            }
            NucMake::Radium => {
                let held = self.works_item_kg(RADIOACTIVE_RESIDUE)?;
                let plan = self.plan_item(
                    at.road,
                    at.region,
                    RADIOACTIVE_RESIDUE,
                    rate_kg.min(held),
                    pos,
                )?;
                let Some(lot) = self.dry_store_take(RADIOACTIVE_RESIDUE, plan.kg)? else {
                    return Ok(Err(item_feed_missing));
                };
                if plan.kg <= 0.0 {
                    return Ok(Err(item_feed_missing));
                }
                let freight = plan.freight;
                (lot, freight, Feed::Residue(plan))
            }
        };
        let batch = match run(make, &preview, &t.flow, &t.radio, &t.nuclides, e) {
            Ok(b) => b,
            Err(RadiochemError::Missing(_) | RadiochemError::Input(_)) => {
                return Ok(Err(item_feed_missing));
            }
            Err(err) => return Err(error(err.to_string())),
        };

        // The day's price: the merchants' chemicals and the freight of all.
        let mut reagent_silver = 0u64;
        let mut reagent_total_kg = 0.0;
        for (formula, kg) in &batch.reagent_kg {
            reagent_silver = reagent_silver
                .checked_add(charge_value(kg * nuc.price(formula)?)?)
                .ok_or_else(|| error("NUC1 reagent silver overflow"))?;
            reagent_total_kg += kg;
        }
        let mut freight = feed_freight;
        if reagent_total_kg > 0.0 {
            let city = at.road.city;
            let Some(rate) = at.road.per_kg(at.region, city, pos)? else {
                return Ok(Err(WorksReason::NoReagentRoad));
            };
            freight += reagent_total_kg * rate;
        }
        let freight_silver = charge_value(freight)?;
        if reagent_silver > at.available {
            return Ok(Err(WorksReason::NoReagentFunds));
        }
        if reagent_silver + freight_silver > at.available {
            return Ok(Err(WorksReason::OperatingFunds));
        }

        // NUC1f: the doses of today from the lots planned and the floor, and who
        // may take them.
        let w = &nuc.work;
        let safety = &nuc.safety;
        let state = works
            .nuc
            .as_mut()
            .ok_or_else(|| error("NUC1 works without its state"))?;
        let feed_rate = match preview.nuclides.as_deref() {
            Some(inv) => shielded_dose_rate_msv_per_h(
                inv,
                &t.nuclides,
                &t.radiation,
                state.distance_m(NucStation::Feed, w),
                state.shield(NucStation::Feed),
            )
            .map_err(error)?,
            None => 0.0,
        };
        let mut product_rate = 0.0_f64;
        for (_, lot) in &batch.products {
            if let Some(inv) = lot.nuclides.as_deref() {
                product_rate = product_rate.max(
                    shielded_dose_rate_msv_per_h(
                        inv,
                        &t.nuclides,
                        &t.radiation,
                        state.distance_m(NucStation::Product, w),
                        state.shield(NucStation::Product),
                    )
                    .map_err(error)?,
                );
            }
        }
        let floor = match self.works_released.get(&floor_key(works.id)) {
            Some(r) => match r.lot.nuclides.as_deref() {
                Some(inv) => {
                    gamma_dose_rate_msv_per_h(
                        inv,
                        &t.nuclides,
                        &t.radiation,
                        safety.floor_distance_m,
                    )
                    .map_err(error)?
                        * safety.floor_hours
                }
                None => 0.0,
            },
            None => 0.0,
        };
        let dose = feed_rate * w.feed_hours + product_rate * w.product_hours + floor;
        let staffing = state.staffing(works.crew_count, nuc);
        let year = state.worker_year_doses(staffing.roster, works.crew_count, day, w.year_days);
        let Some(shift) = assign(&year, staffing.needed, dose, w.annual_limit_msv) else {
            return Ok(Err(WorksReason::DoseLimit));
        };
        let highest = shift
            .iter()
            .flat_map(|(from, to)| &year[*from as usize..*to as usize])
            .fold(0.0_f64, |a, b| a.max(*b))
            + dose;
        let over_limit = year.iter().any(|d| *d > w.annual_limit_msv);
        state.dose_days.retain(|(d, _)| *d + w.year_days > day);
        state.dose_days.push((day, dose));
        state.shifts.insert(day, shift);
        state.shifts.retain(|d, _| *d + w.year_days > day);
        let ventilation = state.ventilation_per_hour;
        let (drip_tray, dust_enclosure) = (state.safety.drip_tray, state.safety.dust_enclosure);

        // Take the feed (the lot of the day is the one the warehouse gives).
        let mut taken = match &feed {
            Feed::Ore(draw) => {
                let lot = self
                    .take_draw(draw, 1.0)?
                    .ok_or_else(|| error("NUC1 works ore"))?;
                self.works_account.inputs.add_lot(&lot)?;
                lot
            }
            Feed::Residue(plan) => self
                .store_take_parts(RADIOACTIVE_RESIDUE, &plan.parts)?
                .ok_or_else(|| error("NUC1 works residue"))?,
        };
        let feed_kg = kg_of(&taken)?;
        let chance = |base: f64, guarded: bool| {
            if guarded {
                base * safety.safeguard_factor
            } else {
                base
            }
        };
        let mut accidents = Vec::new();
        let (spill_roll, dust_roll) = nuc_accident_rolls(self.seed, day, works.id);
        // A dust release takes its share of the feed before the works.
        if dust_roll < chance(safety.dust_daily_probability, dust_enclosure) {
            let (dust, rest) = taken.split(safety.dust_fraction).map_err(error)?;
            taken = rest;
            let (up, fallen) = dust.split(safety.dust_air_share).map_err(error)?;
            let air_kg = kg_of(&up)?;
            let mut up = up;
            self.strip_stack_radon(works.id, "nuc1-dust-stack", pos, &mut up, day)?;
            self.release_lot(works.id, "nuc1-dust-stack", ReleaseTo::Air, pos, up, day)?;
            let mut accident = self.drop_on_floor(works.id, pos, fallen, day)?;
            accident.kind = IncidentKind::RadioactiveDust;
            accident.air_kg = air_kg;
            accidents.push(accident);
        }
        let mut batch = run(make, &taken, &t.flow, &t.radio, &t.nuclides, e)
            .map_err(|err| error(err.to_string()))?;
        // A spill drops its share of the day's product or liquor.
        if spill_roll < chance(safety.spill_daily_probability, drip_tray) {
            let of_products = batch.liquors.is_empty()
                || (!batch.products.is_empty()
                    && daily_uniform(self.seed, day, SPILL_SOURCE_TAG, works.id) < 0.5);
            let lots: Vec<&mut Lot> = if of_products {
                batch.products.iter_mut().map(|(_, l)| l).collect()
            } else {
                batch.liquors.iter_mut().collect()
            };
            let mut total = NucAccident {
                kind: IncidentKind::RadioactiveSpill,
                floor_kg: 0.0,
                air_kg: 0.0,
                floor_bq: 0.0,
            };
            for lot in lots {
                let (spilt, rest) = lot.split(safety.spill_fraction).map_err(error)?;
                *lot = rest;
                let fallen = self.drop_on_floor(works.id, pos, spilt, day)?;
                total.floor_kg += fallen.floor_kg;
                total.floor_bq += fallen.floor_bq;
            }
            accidents.push(total);
        }

        // The radon, from the day's gases.
        let mut radon = 0.0;
        for id in ["Rn-222", "Rn-220"] {
            let atoms: f64 = batch
                .gases
                .iter()
                .filter_map(|l| l.nuclides.as_deref())
                .map(|inv| inv.amount(id))
                .sum::<f64>()
                * AVOGADRO;
            if atoms > 0.0 {
                let lambda = t
                    .nuclides
                    .get(id)
                    .map_err(error)?
                    .decay_constant()
                    .ok_or_else(|| error("radon is stable"))?;
                radon += radon_concentration_bq_per_m3(
                    atoms,
                    w.shift_hours * 3600.0,
                    lambda,
                    w.room_m3,
                    ventilation,
                )
                .map_err(error)?;
            }
        }

        // The account and the stores.
        for lot in &batch.charged {
            self.works_account.inputs.add_lot(lot)?;
        }
        let NucBatch {
            products,
            residues,
            liquors,
            gases,
            reagent_kg,
            seconds,
            ..
        } = batch;
        let mut record = WorksRecord::empty(day);
        record.input_kg = feed_kg;
        let (mut residue_kg, mut liquor_kg, mut gas_kg) = (0.0, 0.0, 0.0);
        for (product, lot) in products {
            let item = product_item(product);
            let kg = kg_of(&lot)?;
            if kg > 0.0 {
                *record.outputs_kg.entry(item.into()).or_default() += kg;
            }
            self.store_add_at(item, lot, Some(pos))?;
        }
        for lot in residues {
            residue_kg += kg_of(&lot)?;
            self.store_add_at(RADIOACTIVE_RESIDUE, lot, Some(pos))?;
        }
        for lot in liquors {
            liquor_kg += kg_of(&lot)?;
            self.store_add_at(RADIOACTIVE_LIQUOR, lot, Some(pos))?;
        }
        for mut lot in gases {
            gas_kg += kg_of(&lot)?;
            self.strip_stack_radon(works.id, "nuc1-stack", pos, &mut lot, day)?;
            self.release_lot(works.id, "nuc1-stack", ReleaseTo::Air, pos, lot, day)?;
        }
        record.nuc = Some(NucRecord {
            feed_kg,
            reagent_kg,
            reagent_silver,
            residue_kg,
            liquor_kg,
            gas_kg,
            step_hours: seconds / 3600.0,
            feed_msv_per_h: feed_rate,
            dose_msv: dose,
            dose_year_msv: highest,
            over_limit,
            radon_bq_per_m3: radon,
            ventilation_per_hour: ventilation,
            needed: staffing.needed,
            roster: staffing.roster,
            floor_msv: floor,
            accidents,
        });
        Ok(Ok((record, freight_silver)))
    }

    /// The player's setting of the room's air changes an hour, inside the
    /// settings' range; it counts from the next day.
    pub fn set_nuc_ventilation(&mut self, id: u64, per_hour: f64) -> Result<()> {
        let w = &WorksSettings::bundled()?.nuc1.work;
        if !(per_hour.is_finite()
            && per_hour >= w.ventilation_min_per_hour
            && per_hour <= w.ventilation_max_per_hour)
        {
            return Err(refusal(WorksRefusal::InvalidNucVentilation));
        }
        let works = self.works_mut(id)?;
        let state = works
            .nuc
            .as_mut()
            .ok_or_else(|| refusal(WorksRefusal::InvalidNucVentilation))?;
        state.ventilation_per_hour = per_hour;
        Ok(())
    }

    /// NUC1f: a nuclear works' state.
    fn nuc_state_mut(&mut self, id: u64, refused: WorksRefusal) -> Result<&mut NucWorksState> {
        self.works_mut(id)?
            .nuc
            .as_mut()
            .ok_or_else(|| refusal(refused))
    }

    /// NUC1f: the hands and the roster of a nuclear works.
    pub fn nuc_staffing(&self, id: u64) -> Result<NucStaffing> {
        let settings = &WorksSettings::bundled()?.nuc1;
        let works = self
            .works
            .get(&id)
            .ok_or_else(|| refusal(WorksRefusal::UnknownWorks))?;
        let state = works
            .nuc
            .as_ref()
            .ok_or_else(|| refusal(WorksRefusal::UnknownWorks))?;
        Ok(state.staffing(works.crew_count, settings))
    }

    /// NUC1f: the rolling year's dose of each of the roster, mSv.
    pub fn nuc_worker_doses(&self, id: u64) -> Result<Vec<f64>> {
        let year_days = WorksSettings::bundled()?.nuc1.work.year_days;
        let staffing = self.nuc_staffing(id)?;
        let works = &self.works[&id];
        let state = works
            .nuc
            .as_ref()
            .ok_or_else(|| refusal(WorksRefusal::UnknownWorks))?;
        Ok(state.worker_year_doses(staffing.roster, works.crew_count, self.day + 1, year_days))
    }

    /// NUC1f 「遮へいを置く」: the silver a shield costs over what stands there
    /// (a new material is paid whole, a thicker one by the added mass; nothing
    /// comes back).
    pub fn quote_nuc_shield(
        &self,
        id: u64,
        station: NucStation,
        shield: Option<Shield>,
    ) -> Result<u64> {
        let settings = &WorksSettings::bundled()?.nuc1;
        let state = self
            .works
            .get(&id)
            .and_then(|w| w.nuc.as_ref())
            .ok_or_else(|| refusal(WorksRefusal::InvalidNucShield))?;
        let Some(new) = shield else {
            return Ok(0);
        };
        let code = new.material.code();
        let max = settings.safety.shield_max_cm[code];
        let room = state.distance_m(station, &settings.work) * 100.0;
        if !(new.thickness_cm.is_finite()
            && new.thickness_cm > 0.0
            && new.thickness_cm <= max
            && new.thickness_cm <= room)
        {
            return Err(refusal(WorksRefusal::InvalidNucShield));
        }
        let added_cm = match state.shield(station) {
            Some(old) if old.material == new.material => {
                (new.thickness_cm - old.thickness_cm).max(0.0)
            }
            _ => new.thickness_cm,
        };
        let area = match station {
            NucStation::Feed => settings.safety.feed_shield_m2,
            NucStation::Product => settings.safety.product_shield_m2,
        };
        let kg = area * added_cm / 100.0 * new.material.density_kg_m3().map_err(error)?;
        charge_value(kg * settings.safety.shield_silver_per_kg[code])
    }

    /// NUC1f: put (or take away) the shield of a station; the silver paid.
    pub fn set_nuc_shield(
        &mut self,
        id: u64,
        station: NucStation,
        shield: Option<Shield>,
        economy: &mut crate::Economy,
        ledger_region: crate::LedgerRegion,
    ) -> Result<u64> {
        let cost = self.quote_nuc_shield(id, station, shield)?;
        let mut next = self.clone();
        let state = next.nuc_state_mut(id, WorksRefusal::InvalidNucShield)?;
        match station {
            NucStation::Feed => state.safety.feed_shield = shield,
            NucStation::Product => state.safety.product_shield = shield,
        }
        next.nuc_build(id, cost, economy, ledger_region)?;
        *self = next;
        Ok(cost)
    }

    /// Books a safety fitting's silver as construction of the works.
    fn nuc_build(
        &mut self,
        id: u64,
        cost: u64,
        economy: &mut crate::Economy,
        ledger_region: crate::LedgerRegion,
    ) -> Result<()> {
        if cost == 0 {
            return Ok(());
        }
        let works = self.works_mut(id)?;
        works.construction_silver = works
            .construction_silver
            .checked_add(cost)
            .ok_or_else(|| error("construction overflow"))?;
        economy.expense_in(
            LedgerCategory::Construction,
            cost,
            crate::saved::LEDGER_CONSTRUCTION,
            ledger_region,
        )?;
        Ok(())
    }

    /// NUC1f: the working distance of a station, from the distance as built to
    /// the settings' farthest; it must clear the shield. Counts from the next day.
    pub fn set_nuc_distance(&mut self, id: u64, station: NucStation, metres: f64) -> Result<()> {
        let settings = &WorksSettings::bundled()?.nuc1;
        let state = self.nuc_state_mut(id, WorksRefusal::InvalidNucDistance)?;
        let base = match station {
            NucStation::Feed => settings.work.feed_distance_m,
            NucStation::Product => settings.work.product_distance_m,
        };
        let shield_m = state
            .shield(station)
            .map_or(0.0, |s| s.thickness_cm / 100.0);
        if !(metres.is_finite()
            && metres >= base
            && metres <= settings.safety.distance_max_m
            && metres >= shield_m)
        {
            return Err(refusal(WorksRefusal::InvalidNucDistance));
        }
        let value = (metres != base).then_some(metres);
        match station {
            NucStation::Feed => state.safety.feed_distance_m = value,
            NucStation::Product => state.safety.product_distance_m = value,
        }
        Ok(())
    }

    /// NUC1f: the roster over the hands a day takes, 1 to the settings' most.
    pub fn set_nuc_roster(&mut self, id: u64, factor: f64) -> Result<()> {
        let max = WorksSettings::bundled()?.nuc1.safety.roster_max_factor;
        if !(factor.is_finite() && (1.0..=max).contains(&factor)) {
            return Err(refusal(WorksRefusal::InvalidNucRoster));
        }
        let state = self.nuc_state_mut(id, WorksRefusal::InvalidNucRoster)?;
        state.safety.roster_factor = (factor != 1.0).then_some(factor);
        Ok(())
    }

    /// NUC1f: fit a drip tray or a dust enclosure; the silver paid.
    pub fn add_nuc_safeguard(
        &mut self,
        id: u64,
        safeguard: NucSafeguard,
        economy: &mut crate::Economy,
        ledger_region: crate::LedgerRegion,
    ) -> Result<u64> {
        let s = &WorksSettings::bundled()?.nuc1.safety;
        let mut next = self.clone();
        let state = next.nuc_state_mut(id, WorksRefusal::InvalidNucSafeguard)?;
        let (fitted, cost) = match safeguard {
            NucSafeguard::DripTray => (&mut state.safety.drip_tray, s.drip_tray_silver),
            NucSafeguard::DustEnclosure => {
                (&mut state.safety.dust_enclosure, s.dust_enclosure_silver)
            }
        };
        if *fitted {
            return Err(refusal(WorksRefusal::InvalidNucSafeguard));
        }
        *fitted = true;
        next.nuc_build(id, cost, economy, ledger_region)?;
        *self = next;
        Ok(cost)
    }

    /// Puts a lot on a works' floor, with the account of what fell.
    fn drop_on_floor(
        &mut self,
        works: u64,
        position: Position,
        mut lot: Lot,
        day: u64,
    ) -> Result<NucAccident> {
        let t = tables()?;
        let kg = kg_of(&lot)?;
        let mut bq = 0.0;
        if let Some(inv) = lot.nuclides.as_deref() {
            for (id, _) in inv.iter() {
                bq += inv.activity_bq(&t.nuclides, id).map_err(error)?;
            }
        }
        lot.material = chemifacta_core::nuclear::works::RESIDUE_MATERIAL.into();
        self.release_lot(works, FLOOR_PORT, ReleaseTo::Land, position, lot, day)?;
        Ok(NucAccident {
            kind: IncidentKind::RadioactiveSpill,
            floor_kg: kg,
            air_kg: 0.0,
            floor_bq: bq,
        })
    }

    /// NUC1f: the contaminated floors, from the state.
    pub fn nuc_contamination(&self) -> Result<Vec<NucContamination>> {
        let t = tables()?;
        let distance = WorksSettings::bundled()?.nuc1.safety.floor_distance_m;
        let mut out = Vec::new();
        for r in self.works_released.values() {
            if r.port != FLOOR_PORT {
                continue;
            }
            let mut bq = BTreeMap::new();
            let mut dose = 0.0;
            if let Some(inv) = r.lot.nuclides.as_deref() {
                for (id, _) in inv.iter() {
                    let a = inv.activity_bq(&t.nuclides, id).map_err(error)?;
                    if a > 0.0 {
                        bq.insert(id.to_owned(), a);
                    }
                }
                dose = gamma_dose_rate_msv_per_h(inv, &t.nuclides, &t.radiation, distance)
                    .map_err(error)?;
            }
            out.push(NucContamination {
                works: r.works,
                position: r.position,
                kg: lot_kg(&r.lot)?,
                bq,
                dose_msv_per_h: dose,
                first_day: r.first_day,
                last_day: r.last_day,
            });
        }
        Ok(out)
    }

    /// NUC1f 「床を片づける」: what lies on a works' floor goes into the
    /// radioactive residue store; the silver paid.
    pub fn clean_nuc_floor(
        &mut self,
        region: &Region,
        works: u64,
        economy: &mut crate::Economy,
        ledger_region: crate::LedgerRegion,
    ) -> Result<u64> {
        let price = WorksSettings::bundled()?.nuc1.safety.cleanup_silver_per_kg;
        let mut next = self.clone();
        let Some(held) = next.works_released.remove(&floor_key(works)) else {
            return Err(refusal(WorksRefusal::NoContamination));
        };
        let cost = charge_value(lot_kg(&held.lot)? * price)?;
        let mut account = economy.clone();
        if cost > 0 {
            account.expense_in(
                LedgerCategory::Disposal,
                cost,
                crate::saved::LEDGER_DISPOSAL,
                ledger_region,
            )?;
        }
        next.store_add_at(RADIOACTIVE_RESIDUE, held.lot, Some(held.position))?;
        next.validate(region)?;
        *self = next;
        *economy = account;
        Ok(cost)
    }

    /// One day of decay of every lot that has nuclides (the warehouse and the
    /// released lots). The elements that come into being are inputs of the
    /// account and those that are gone are `decayed`.
    /// ENV2: the day's radon of the lots that lie in the open goes to the
    /// region's air (the environment's radon ledger). What a lot in the air
    /// holds leaves whole; what a lot on the land holds leaves at the rate that
    /// makes the share `emanation` of what its radium makes leave: the lot
    /// loses radon to the air at `kappa = e * lambda / (1 - e)` and decays at
    /// `lambda`, so that at balance `kappa / (kappa + lambda) = e` [estimate].
    /// Only the radon-222 goes; the lots keep their other nuclides. A save that
    /// has not turned it on (`radon_to_air`) keeps its radon in the lots.
    pub(super) fn exhale_radon(&mut self, day: u64) -> Result<()> {
        if !self.radon_to_air {
            return Ok(());
        }
        let t = tables()?;
        let lambda = t
            .nuclides
            .get("Rn-222")
            .map_err(error)?
            .decay_constant()
            .ok_or_else(|| error("radon is stable"))?;
        let e = WorksSettings::bundled()?.nuc1.disposal.emanation;
        if !(0.0..1.0).contains(&e) {
            return Err(error("radon emanation outside 0 to 1"));
        }
        let kappa = e * lambda / (1.0 - e);
        let land_share = -(-kappa * 86_400.0).exp_m1();
        let keys: Vec<String> = self
            .works_released
            .iter()
            .filter(|(_, r)| r.lot.nuclides.is_some())
            .map(|(k, _)| k.clone())
            .collect();
        for key in keys {
            let share = match self.works_released[&key].release {
                ReleaseTo::Air => 1.0,
                ReleaseTo::Land => land_share,
                ReleaseTo::River => continue,
            };
            let r = self.works_released.get_mut(&key).expect("released lot");
            let atoms = r.lot.take_radon(&t.nuclides, share).map_err(error)?;
            let (works, port, position) = (r.works, r.port.clone(), r.position);
            self.book_radon(day, works, &port, position, atoms);
        }
        Ok(())
    }

    /// ENV2: the radon a lot that goes up a stack carries leaves with it.
    pub(super) fn strip_stack_radon(
        &mut self,
        works: u64,
        port: &str,
        position: Position,
        lot: &mut Lot,
        day: u64,
    ) -> Result<()> {
        if !self.radon_to_air {
            return Ok(());
        }
        let atoms = lot.take_radon(&tables()?.nuclides, 1.0).map_err(error)?;
        self.book_radon(day, works, port, position, atoms);
        Ok(())
    }

    /// ENV2: radon atoms into the environment's day (merged by place and port)
    /// and, as elements, into the works' account as emitted.
    fn book_radon(&mut self, day: u64, works: u64, port: &str, position: Position, atoms: u128) {
        if atoms == 0 {
            return;
        }
        self.works_account.emitted.add_elements(&BTreeMap::from([(
            "Rn".to_owned(),
            atoms as f64 / AVOGADRO,
        )]));
        let port = format!("radon:{port}");
        if let Some(r) = self
            .radon_today
            .iter_mut()
            .find(|r| r.facility_id == works && r.port == port)
        {
            r.atoms += atoms;
            return;
        }
        self.radon_today
            .push(chemifacta_environment::RadonEmission {
                day,
                facility_id: works,
                port,
                position: chemifacta_environment::Point {
                    x_m: i64::from(position.x_m),
                    z_m: i64::from(position.z_m),
                },
                atoms,
            });
    }

    /// ENV2: radon goes to the air from the first nuclear works of a game that
    /// holds nothing nuclear yet.
    pub(super) fn start_radon_to_air(&mut self) {
        let nuclear = self.works.values().any(|w| w.nuc.is_some())
            || self.works_store.values().any(|l| l.nuclides.is_some())
            || self
                .works_released
                .values()
                .any(|r| r.lot.nuclides.is_some());
        if !nuclear {
            self.radon_to_air = true;
        }
    }

    pub(super) fn decay_nuclide_lots(&mut self) -> Result<()> {
        let any = self.works_store.values().any(|l| l.nuclides.is_some())
            || self
                .works_released
                .values()
                .any(|r| r.lot.nuclides.is_some());
        if !any {
            return Ok(());
        }
        let t = tables()?;
        let p = day_propagator()?;
        let e = elements()?;
        let mut changes: Vec<BTreeMap<String, f64>> = Vec::new();
        for lot in self.works_store.values_mut() {
            if lot.nuclides.is_some() {
                changes.push(lot.decay(&t.nuclides, p, e).map_err(error)?);
            }
        }
        for r in self.works_released.values_mut() {
            if r.lot.nuclides.is_some() {
                changes.push(r.lot.decay(&t.nuclides, p, e).map_err(error)?);
            }
        }
        for change in changes {
            for (el, n) in change {
                if n > 0.0 {
                    self.works_account
                        .inputs
                        .add_elements(&BTreeMap::from([(el, n)]));
                } else if n < 0.0 {
                    self.works_account
                        .decayed
                        .add_elements(&BTreeMap::from([(el, -n)]));
                }
            }
        }
        Ok(())
    }
}

/// NUC1f: the day's draws of a works' spill and dust (a number below the day's
/// chance means it happens).
pub fn nuc_accident_rolls(seed: u64, day: u64, works: u64) -> (f64, f64) {
    (
        daily_uniform(seed, day, SPILL_TAG, works),
        daily_uniform(seed, day, DUST_TAG, works),
    )
}

fn floor_key(works: u64) -> String {
    format!("{works}:{FLOOR_PORT}")
}

/// Avogadro constant, 1/mol (exact since 2019).
const AVOGADRO: f64 = 6.022_140_76e23;

/// NUC1e: where radioactive stores were put, from the state (nothing is saved
/// for it). The radon figure is the share of the radium's radon that would
/// leave an uncovered heap; the radon stays in the lot and is not moved to the
/// air (a later step).
#[derive(Debug, Clone, PartialEq)]
pub struct RadioactiveSite {
    pub position: Position,
    pub kg: f64,
    /// Bq of each nuclide with any activity.
    pub bq: BTreeMap<String, f64>,
    /// External gamma dose rate at the settings' distance, mSv/h.
    pub dose_msv_per_h: f64,
    /// Rn-222 that would leave the ground, Bq/s.
    pub radon_exhalation_bq_per_s: f64,
    /// Distance to the city's warehouse, m.
    pub warehouse_distance_m: f64,
    pub first_day: u64,
    pub last_day: u64,
}

fn mol_of_element(lot: &Lot, symbol: &str, e: &ElementTable) -> Result<f64> {
    Ok(lot
        .element_mol(e)
        .map_err(error)?
        .get(symbol)
        .copied()
        .unwrap_or(0.0))
}

fn mass_of_element(lot: &Lot, symbol: &str, e: &ElementTable) -> Result<f64> {
    let mol = mol_of_element(lot, symbol, e)?;
    Ok(mol
        * chemifacta_core::metallurgy::lot::species_molar_mass_formula(symbol, e).map_err(error)?)
}

impl RegionalIndustry {
    /// NUC1e: whether the stock of a product meets the buyers' standard, by
    /// its true composition.
    pub fn nuc1_stock_meets_spec(&self, item: &str) -> Result<bool> {
        let Some(lot) = self.works_store.get(item) else {
            return Ok(false);
        };
        let e = elements()?;
        let spec = &WorksSettings::bundled()?.nuc1.spec;
        let total = lot_kg(lot)?;
        if total <= 0.0 {
            return Ok(false);
        }
        let th = mol_of_element(lot, "Th", e)?;
        let re: f64 = ["Ce", "La", "Nd"]
            .iter()
            .map(|s| mol_of_element(lot, s, e))
            .sum::<Result<f64>>()?;
        match item {
            URANIUM_YELLOW => {
                Ok(mass_of_element(lot, "U", e)? / total >= spec.uranium_yellow_u_mass_min)
            }
            THORIUM_NITRATE => Ok(th > 0.0 && th / (th + re) >= spec.thorium_th_share_min),
            RARE_EARTH_OXALATE => Ok(re > 0.0 && th / (th + re) <= spec.oxalate_th_share_max),
            RADIUM_CHLORIDE => {
                let ra = mol_of_element(lot, "Ra", e)?;
                let ba = mol_of_element(lot, "Ba", e)?;
                Ok(ra > 0.0 && ra / (ra + ba) >= spec.radium_share_min)
            }
            _ => Err(error("not a NUC1e product")),
        }
    }

    /// The shipping inspection of a NUC1e ware: refused unless it meets the standard.
    pub fn inspect_nuc1_stock(&self, item: &str, empty: WorksRefusal) -> Result<()> {
        if self.works_item_kg(item)? <= 0.0 {
            return Err(refusal(empty));
        }
        if self.nuc1_stock_meets_spec(item)? {
            Ok(())
        } else {
            Err(refusal(WorksRefusal::OffSpecification))
        }
    }

    /// The kg a NUC1e ware is sold by: the lot's mass, but for the radium chloride
    /// the radium's own mass (the barium goes with it).
    pub fn nuc1_sale_kg(&self, item: &str) -> Result<f64> {
        if item == RADIUM_CHLORIDE {
            let Some(lot) = self.works_store.get(item) else {
                return Ok(0.0);
            };
            return mass_of_element(lot, "Ra", elements()?);
        }
        self.works_item_kg(item)
    }

    /// NUC1e 「放射性の残渣を処分する」: the warehouse's radioactive residue and
    /// liquor are put on the land at `at` (the water of the liquor boils off to
    /// the air; the salts and solids lie there with their nuclides and keep
    /// decaying). Nothing goes to a river. Returns the silver paid.
    pub fn dispose_radioactive_stores(
        &mut self,
        region: &Region,
        economy: &mut crate::Economy,
        ledger_region: crate::LedgerRegion,
        at: Position,
    ) -> Result<u64> {
        self.check_land(at)?;
        let held =
            self.works_item_kg(RADIOACTIVE_RESIDUE)? + self.works_item_kg(RADIOACTIVE_LIQUOR)?;
        if held <= 0.0 {
            return Err(refusal(WorksRefusal::NoRadioactiveStore));
        }
        let settings = &WorksSettings::bundled()?.nuc1;
        let cost = charge_value(held * settings.disposal.silver_per_kg)?;
        let mut next = self.clone();
        let mut account = economy.clone();
        if cost > 0 {
            account.expense_in(
                LedgerCategory::Disposal,
                cost,
                crate::saved::LEDGER_DISPOSAL,
                ledger_region,
            )?;
        }
        let day = next.day + 1;
        for (item, kind) in [
            (RADIOACTIVE_RESIDUE, "residue"),
            (RADIOACTIVE_LIQUOR, "liquor"),
        ] {
            let port = format!("disposal-radioactive-{kind}@{},{}", at.x_m, at.z_m);
            for (_place, lot) in next.split_by_place(item)? {
                let (water, solid) = split_water(lot);
                if let Some(w) = water {
                    next.release_lot(
                        0,
                        "disposal-radioactive-evaporation",
                        ReleaseTo::Air,
                        at,
                        w,
                        day,
                    )?;
                }
                next.release_lot(0, &port, ReleaseTo::Land, at, solid, day)?;
            }
        }
        next.validate(region)?;
        *self = next;
        *economy = account;
        Ok(cost)
    }

    /// NUC1e: the sites radioactive stores were put at, from the released lots.
    pub fn radioactive_sites(&self, region: &Region) -> Result<Vec<RadioactiveSite>> {
        let t = tables()?;
        let settings = &WorksSettings::bundled()?.nuc1.disposal;
        let warehouse = self.warehouse_node(region)?;
        let city = self
            .logistics
            .network()
            .nodes()
            .get(&warehouse)
            .map(|n| n.position)
            .ok_or_else(|| error("warehouse position"))?;
        // The residue and the liquor's solids are two lots of one place: one site.
        type Acc = (f64, chemifacta_core::nuclear::NuclideInventory, u64, u64);
        let mut places: BTreeMap<(u32, u32), Acc> = BTreeMap::new();
        for r in self.works_released.values() {
            if !r.port.starts_with("disposal-radioactive-") || r.release != ReleaseTo::Land {
                continue;
            }
            let Some(inv) = r.lot.nuclides.as_deref() else {
                continue;
            };
            let kg = lot_kg(&r.lot)?;
            let key = (r.position.x_m, r.position.z_m);
            match places.get_mut(&key) {
                Some(acc) => {
                    acc.0 += kg;
                    acc.1 = acc.1.merged(inv);
                    acc.2 = acc.2.min(r.first_day);
                    acc.3 = acc.3.max(r.last_day);
                }
                None => {
                    places.insert(key, (kg, inv.clone(), r.first_day, r.last_day));
                }
            }
        }
        let mut out = Vec::new();
        for ((x_m, z_m), (kg, inv, first_day, last_day)) in places {
            let mut bq = BTreeMap::new();
            for (id, _) in inv.iter() {
                let a = inv.activity_bq(&t.nuclides, id).map_err(error)?;
                if a > 0.0 {
                    bq.insert(id.to_owned(), a);
                }
            }
            let ra226 = bq.get("Ra-226").copied().unwrap_or(0.0);
            let dx = f64::from(x_m) - f64::from(city.x_m);
            let dz = f64::from(z_m) - f64::from(city.z_m);
            out.push(RadioactiveSite {
                position: Position { x_m, z_m },
                kg,
                bq,
                dose_msv_per_h: gamma_dose_rate_msv_per_h(
                    &inv,
                    &t.nuclides,
                    &t.radiation,
                    settings.site_distance_m,
                )
                .map_err(error)?,
                radon_exhalation_bq_per_s: settings.emanation * ra226,
                warehouse_distance_m: (dx * dx + dz * dz).sqrt(),
                first_day,
                last_day,
            });
        }
        Ok(out)
    }
}

/// The water of a lot (formula H2O) apart from the rest; the nuclides stay
/// with the rest.
fn split_water(lot: Lot) -> (Option<Lot>, Lot) {
    let (water, rest): (Vec<Component>, Vec<Component>) = lot
        .components
        .iter()
        .cloned()
        .partition(|c| matches!(c, Component::Chemical { formula, .. } if formula == "H2O"));
    if water.is_empty() || rest.is_empty() {
        return (None, lot);
    }
    let mut solid = lot.clone();
    solid.components = rest;
    for c in &mut solid.components {
        if let Component::Chemical { phase, .. } = c
            && phase == "aq"
        {
            *phase = "s".into();
        }
    }
    let mut w = Lot::new(&lot.material, &lot.origin, water);
    w.nuclides = None;
    (Some(w), solid)
}
