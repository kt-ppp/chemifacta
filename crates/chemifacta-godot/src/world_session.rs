//! Regional session boundary. Only explicit cartography and measured knowledge
//! reach the display DTO; the save wrapper privately retains physical samples.
use std::collections::BTreeMap;

use chemifacta_world::{
    AssayProtocol, Cell, Facility, FieldSample, Geology, Grams, MassInventory, Measurement,
    Position, Property, ProspectSign, Region, SignLevel, Site, SiteId, SiteKind, Substance,
    SurfaceObservation, SurveyId, SurveyMethod, SurveyReport, SurveyTarget, WaterLiters,
};
use godot::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const SAVE_VERSION: u32 = 1;
const MAX_SAVE_BYTES: usize = 32 * 1024 * 1024;
pub(crate) const SURVEY_DAYS: u64 = 2;
const SURVEY_RADIUS_M: u32 = 125;
const MAX_PENDING: usize = 16;
const MAX_SAMPLES: usize = 1024;
const MAX_ADVANCE_DAYS: i64 = 3650;
const ORE_SAMPLE_GRAMS: u64 = 1000;
const BRINE_SAMPLE_LITERS: u64 = 10;

fn assay() -> AssayProtocol {
    AssayProtocol {
        grade_resolution_ppm: 1000,
        salinity_resolution_mg_per_water_liter: 100,
    }
}

#[derive(Clone)]
pub(crate) struct WorldState {
    pub(crate) region: Region,
    samples: Vec<HeldSample>,
    pub(crate) industrial_ore: MassInventory,
    /// Days from sampling to the analysis result for new samples (W3): 2 at
    /// the central laboratory or a research station; more when the sample
    /// travels to the central laboratory. Not saved (set by the owner).
    pub(crate) analysis_days: u64,
    /// RES2: a planet region other than region 1 (its samples are not at the
    /// central laboratory unless they travelled). Not saved.
    remote: bool,
}

/// W3: the held field samples of a region other than region 1, saved in the
/// economy document beside the planet. The region itself lives in the planet
/// World; `WorldState::with_samples` joins them for surveys and validation.
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SampleLedger {
    samples: Vec<HeldSample>,
}

impl SampleLedger {
    pub(crate) fn is_empty(&self) -> bool {
        self.samples.is_empty()
    }
}

fn is_survey_days(days: &u64) -> bool {
    *days == SURVEY_DAYS
}
fn survey_days() -> u64 {
    SURVEY_DAYS
}
/// Longest sample journey to the central laboratory (validation bound).
const MAX_ANALYSIS_DAYS: u64 = SURVEY_DAYS + 3650;

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct HeldSample {
    id: SurveyId,
    requested_position: Position,
    requested_day: u64,
    due_day: u64,
    completed: bool,
    #[serde(default)]
    component_assay: bool,
    /// Sampling to result (W3). Omitted when it is the usual 2 days, so every
    /// earlier save keeps its bytes.
    #[serde(default = "survey_days", skip_serializing_if = "is_survey_days")]
    analysis_days: u64,
    #[serde(with = "sample_serde")]
    sample: FieldSample,
    /// MET1b-2: the land sample went to the metallurgy bench (once). Its
    /// record stays here as the ownership trail. Omitted when false.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    transferred: bool,
    /// RES2: a sample kept at a research station, sent on to the central
    /// laboratory. Omitted when never sent, so every earlier save keeps its
    /// bytes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    shipment: Option<Shipment>,
    /// RES2b: the day a remote sample was taken onto a bench (for the
    /// notebook's record). Omitted when not known, so earlier saves keep
    /// their bytes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    received_day: Option<u64>,
    /// RES3a: the exact solutes of a water sample (micrograms), taken from
    /// the environment when the sample was drawn. Omitted for land samples
    /// and for every water sample of an earlier save, so earlier saves keep
    /// their bytes (their composition is the parcel's grams).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    solutes: Option<chemifacta_economy::regional::WaterSolutes>,
}

/// RES2: the journey of a station's sample to the central laboratory.
#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Shipment {
    sent_day: u64,
    arrive_day: u64,
    /// RES2b: the freight paid (silver). Omitted when not recorded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    silver: Option<u64>,
}

/// RES3a: what the water bench takes from a water sample.
pub(crate) struct WaterLot {
    pub(crate) liters: f64,
    pub(crate) composition: chemifacta_core::water_analysis::Composition,
    pub(crate) taken_day: u64,
    /// Only the grams of four salts were kept (a sample of an earlier save).
    pub(crate) coarse: bool,
}

/// RES2: where a held sample is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Place {
    /// At the central laboratory (every region 1 sample; a remote sample
    /// that has arrived).
    Center,
    /// Kept at the region's research station, not sent.
    Station,
    /// On its way to the central laboratory; arrives on this day.
    Transit(u64),
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Save {
    #[serde(
        default = "chemifacta_core::ledger::current_stamp",
        skip_serializing_if = "Option::is_none",
        deserialize_with = "chemifacta_core::ledger::deserialize_stamp"
    )]
    ledger: Option<chemifacta_core::ledger::LedgerStamp>,
    version: u32,
    // This value comes from Region::save_json and is always restored through
    // Region::load_json. Region's private serde representation is never trusted.
    region: Value,
    samples: Vec<HeldSample>,
    #[serde(default)]
    industrial_ore: MassInventory,
}

// FieldSample has intentionally private fields. A strict wire mirror lets the
// adapter validate restored physical ownership without adding a truth/UI API.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SampleData {
    target: SurveyTarget,
    position: Position,
    day: u64,
    ore: Option<MassInventory>,
    water: Option<SampleWater>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    surface: Option<SurfaceObservation>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SampleWater {
    water: WaterLiters,
    salts: MassInventory,
}

mod sample_serde {
    use super::*;

    pub(super) fn serialize<S: serde::Serializer>(
        sample: &FieldSample,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        sample.serialize(serializer)
    }

    pub(super) fn deserialize<'de, D: serde::Deserializer<'de>>(
        deserializer: D,
    ) -> Result<FieldSample, D::Error> {
        let data = SampleData::deserialize(deserializer)?;
        let value = serde_json::to_value(data).map_err(serde::de::Error::custom)?;
        serde_json::from_value(value).map_err(serde::de::Error::custom)
    }
}

impl HeldSample {
    fn data(&self) -> Result<SampleData, String> {
        let value = serde_json::to_value(&self.sample).map_err(reason)?;
        serde_json::from_value(value).map_err(reason)
    }

    /// RES3a: the water of the sample as a bench lot. With the exact solutes
    /// kept at sampling the composition is exact (micrograms); an earlier
    /// sample has only the grams of its four salts (`coarse`).
    fn water_lot(&self) -> Result<WaterLot, &'static str> {
        use chemifacta_core::water_analysis::{Composition, Salt};
        let water = self
            .data()
            .map_err(|_| "not_reported")?
            .water
            .ok_or("land")?;
        let liters = water.water.0 as f64;
        if liters <= 0.0 {
            return Err("not_reported");
        }
        let salt_of = |formula: &str| match formula {
            "NaCl" => Some(Salt::NaCl),
            "KCl" => Some(Salt::KCl),
            "MgCl2" => Some(Salt::MgCl2),
            "CaCl2" => Some(Salt::CaCl2),
            "Na2SO4" => Some(Salt::Na2SO4),
            "Ca(HCO3)2" => Some(Salt::CaHco3),
            "Mg(HCO3)2" => Some(Salt::MgHco3),
            _ => None,
        };
        let mut composition = Composition::default();
        let coarse = self.solutes.is_none();
        if let Some(solutes) = &self.solutes {
            for (formula, ug) in &solutes.salts_ug {
                if let Some(salt) = salt_of(formula) {
                    // 1 µg = 0.001 mg
                    composition
                        .salts_mg_per_l
                        .insert(salt, *ug as f64 / 1000.0 / liters);
                }
            }
            composition.other_mg_per_l = solutes.other_ug as f64 / 1000.0 / liters;
        } else {
            for (substance, grams) in water.salts.components() {
                if let Some(salt) = salt_of(substance.formula()) {
                    composition
                        .salts_mg_per_l
                        .insert(salt, grams.0 as f64 * 1000.0 / liters);
                }
            }
        }
        Ok(WaterLot {
            liters,
            composition,
            taken_day: self.requested_day,
            coarse,
        })
    }

    fn report(&self) -> Result<SurveyReport, String> {
        let mut report = self.sample.analyse(self.id, assay()).map_err(reason)?;
        if self.component_assay
            && let Some(water) = self.data()?.water
        {
            // Identification is an explicit assay of the held sample, never
            // a read of the lake truth. Same integer quantization as ore.
            let total = u128::from(water.water.0) * 1000
                + u128::from(water.salts.total().map_err(reason)?.0);
            if let Some(ppm) =
                (u128::from(water.salts.amount(Substance::NaCl).0) * 1_000_000).checked_div(total)
            {
                let resolution = u64::from(assay().grade_resolution_ppm);
                let rounded = if ppm == 0 {
                    0
                } else {
                    ((ppm as u64 / resolution) * resolution + resolution / 2).min(1_000_000)
                };
                report.measurements.push(Measurement {
                    property: Property::MassFractionPpm(Substance::NaCl),
                    estimate: chemifacta_world::Estimate {
                        value: rounded,
                        absolute_uncertainty: resolution / 2 + 1,
                    },
                });
            }
        }
        // The sample was already debited on requested_day. Only the result's
        // availability date changes; analysis never queries current stock.
        report.day = self.due_day;
        if matches!(
            report.target,
            SurveyTarget::Lake(_) | SurveyTarget::River(_)
        ) {
            report.area.center = self.requested_position;
        }
        Ok(report)
    }
}

impl WorldState {
    pub(crate) fn generate(seed: i64) -> Result<Self, String> {
        let mut region =
            Region::generate(u64::from_le_bytes(seed.to_le_bytes())).map_err(reason)?;
        // Scenario placement of the existing M8/M9 pilot facility. Its position
        // belongs to Region and is saved there; Godot only draws/references it.
        let position = {
            let terrain = region.truth().terrain();
            let lake = region
                .truth()
                .lakes()
                .first()
                .ok_or(crate::translation::source("RUST_WORLD_ERROR_LAKE_MISSING"))?;
            let surface = terrain
                .lake_geometry(lake.stock.water)
                .map_err(reason)?
                .surface_elevation_mm;
            (lake.minimum.x..terrain.side())
                .map(|x| Cell {
                    x,
                    z: lake.minimum.z,
                })
                .find(|&cell| {
                    terrain
                        .elevation_mm(cell)
                        .is_some_and(|h| h > surface + 5000)
                })
                .and_then(|cell| terrain.position(cell))
                .ok_or(crate::translation::source(
                    "RUST_WORLD_ERROR_LAKE_SHORE_MISSING",
                ))?
        };
        region
            .place_site(Site {
                id: SiteId(2),
                position,
                kind: SiteKind::PilotPlant,
                facility_ids: Vec::new(),
            })
            .map_err(reason)?;
        region
            .place_facility(Facility {
                id: 1,
                site: SiteId(2),
                position,
            })
            .map_err(reason)?;
        Ok(Self {
            region,
            samples: Vec::new(),
            industrial_ore: MassInventory::default(),
            analysis_days: SURVEY_DAYS,
            remote: false,
        })
    }

    /// A planet region's world with its held samples (W3). `industrial_ore`
    /// is the region's factory extraction (from its M14 runtime).
    pub(crate) fn with_samples(
        region: Region,
        ledger: SampleLedger,
        industrial_ore: MassInventory,
        analysis_days: u64,
    ) -> Self {
        Self {
            region,
            samples: ledger.samples,
            industrial_ore,
            analysis_days,
            remote: true,
        }
    }

    pub(crate) fn ledger(&self) -> SampleLedger {
        SampleLedger {
            samples: self.samples.clone(),
        }
    }

    /// Analysis due day of the newest sample (W3 messages).
    pub(crate) fn last_due_day(&self) -> Option<u64> {
        self.samples.last().map(|s| s.due_day)
    }

    fn request_survey(&mut self, x_m: i64, z_m: i64) -> Result<SurveyId, String> {
        self.request_survey_with(x_m, z_m, false, |region, position, amount| {
            region
                .sample_surface(position, Grams(ORE_SAMPLE_GRAMS), amount)
                .map_err(reason)
        })
    }

    pub(crate) fn request_survey_with(
        &mut self,
        x_m: i64,
        z_m: i64,
        component_assay: bool,
        mut extract: impl FnMut(&mut Region, Position, WaterLiters) -> Result<FieldSample, String>,
    ) -> Result<SurveyId, String> {
        ensure(
            self.samples.len() < MAX_SAMPLES,
            crate::translation::source("RUST_WORLD_ERROR_SURVEY_LIMIT"),
        )?;
        ensure(
            self.samples.iter().filter(|s| !s.completed).count() < MAX_PENDING,
            crate::translation::source("RUST_WORLD_ERROR_PENDING_LIMIT"),
        )?;
        let position = Position {
            x_m: u32::try_from(x_m).map_err(|_| {
                crate::translation::source("RUST_WORLD_ERROR_SURVEY_POSITION").to_string()
            })?,
            z_m: u32::try_from(z_m).map_err(|_| {
                crate::translation::source("RUST_WORLD_ERROR_SURVEY_POSITION").to_string()
            })?,
        };
        let truth = self.region.truth();
        let target = self.region.surface_target(position).map_err(|_| {
            crate::translation::source("RUST_WORLD_ERROR_SURVEY_POSITION").to_string()
        })?;
        let day = truth.day();
        ensure(
            (SURVEY_DAYS..=MAX_ANALYSIS_DAYS).contains(&self.analysis_days),
            crate::translation::source("RUST_WORLD_ERROR_SURVEY_DAY_RANGE"),
        )?;
        let due_day = day
            .checked_add(self.analysis_days)
            .ok_or(crate::translation::source(
                "RUST_WORLD_ERROR_SURVEY_DAY_RANGE",
            ))?;
        ensure(
            due_day <= i64::MAX as u64,
            crate::translation::source("RUST_WORLD_ERROR_SURVEY_DAY_RANGE"),
        )?;
        let mut region = self.region.clone();
        let sample = if matches!(target, SurveyTarget::Lake(_) | SurveyTarget::River(_)) {
            extract(&mut region, position, WaterLiters(BRINE_SAMPLE_LITERS))
        } else {
            region
                .sample_surface(
                    position,
                    Grams(ORE_SAMPLE_GRAMS),
                    WaterLiters(BRINE_SAMPLE_LITERS),
                )
                .map_err(reason)
        }?;
        let id = SurveyId(self.samples.len() as u64 + 1);
        let held = HeldSample {
            id,
            requested_position: position,
            requested_day: day,
            due_day,
            completed: false,
            component_assay,
            analysis_days: self.analysis_days,
            sample,
            transferred: false,
            shipment: None,
            received_day: None,
            solutes: None,
        };
        held.report()?;
        self.region = region;
        self.samples.push(held);
        Ok(id)
    }

    fn advance_days(&mut self, days: i64) -> Result<(), String> {
        ensure(
            (0..=MAX_ADVANCE_DAYS).contains(&days),
            crate::translation::source("RUST_WORLD_ERROR_DAY_INPUT"),
        )?;
        let end = self.region.truth().day().checked_add(days as u64);
        ensure(
            end.is_some_and(|day| day <= i64::MAX as u64),
            crate::translation::source("RUST_WORLD_ERROR_DAY_RANGE"),
        )?;
        let mut next = self.clone();
        for _ in 0..days {
            next.region.advance_day().map_err(reason)?;
            next.publish_surveys()?;
        }
        *self = next;
        Ok(())
    }

    pub(crate) fn publish_surveys(&mut self) -> Result<(), String> {
        let day = self.region.truth().day();
        for held in &mut self.samples {
            if !held.completed && held.due_day <= day {
                self.region.apply_survey(held.report()?).map_err(reason)?;
                held.completed = true;
            }
        }
        Ok(())
    }

    pub(crate) fn save_json(&self) -> Result<String, String> {
        let region =
            serde_json::from_slice(&self.region.save_json().map_err(reason)?).map_err(reason)?;
        let saved = serde_json::to_string(&Save {
            ledger: Some(chemifacta_core::ledger::LedgerStamp::current()),
            version: SAVE_VERSION,
            region,
            samples: self.samples.clone(),
            industrial_ore: self.industrial_ore.clone(),
        })
        .map_err(reason)?;
        ensure(
            saved.len() <= MAX_SAVE_BYTES,
            crate::translation::source("RUST_WORLD_ERROR_SAVE_LIMIT"),
        )?;
        Ok(saved)
    }

    fn load_json(input: &str) -> Result<Self, String> {
        ensure(
            input.len() <= MAX_SAVE_BYTES,
            crate::translation::source("RUST_WORLD_ERROR_SAVE_LIMIT"),
        )?;
        let saved: Save = serde_json::from_str(input).map_err(reason)?;
        ensure(
            saved.version == SAVE_VERSION,
            crate::translation::source("RUST_WORLD_ERROR_SAVE_VERSION"),
        )?;
        let region_json = serde_json::to_vec(&saved.region).map_err(reason)?;
        let state = Self {
            region: Region::load_json(&region_json).map_err(reason)?,
            samples: saved.samples,
            industrial_ore: saved.industrial_ore,
            analysis_days: SURVEY_DAYS,
            remote: false,
        };
        state.validate_samples()?;
        // Reject values that Godot cannot represent before replacing any state.
        state.view()?;
        Ok(state)
    }

    pub(crate) fn last_sample_ore(&self) -> Result<Option<MassInventory>, String> {
        self.samples
            .last()
            .map(HeldSample::data)
            .transpose()
            .map(|sample| {
                sample.and_then(|s| {
                    matches!(s.target, SurveyTarget::Deposit(_))
                        .then_some(s.ore)
                        .flatten()
                })
            })
    }

    /// RES3a: keep the exact solutes of the water sample just drawn.
    pub(crate) fn set_last_sample_solutes(
        &mut self,
        solutes: chemifacta_economy::regional::WaterSolutes,
    ) -> Result<(), String> {
        let held = self.samples.last_mut().ok_or("sample")?;
        ensure(!held.sample.is_land(), "sample")?;
        held.solutes = Some(solutes);
        Ok(())
    }

    /// RES3a: a water sample as a lot for the water bench, or why not
    /// (`not_reported`, `already_received`, `land`, `at_station`,
    /// `in_transit`). The composition is the backend's own: it never reaches
    /// the screen except through an assay.
    pub(crate) fn bench_water_lot(&self, id: u64) -> Result<WaterLot, &'static str> {
        let held = self
            .samples
            .iter()
            .find(|h| h.id == SurveyId(id))
            .ok_or("not_reported")?;
        if held.transferred {
            return Err("already_received");
        }
        if !held.completed {
            return Err("not_reported");
        }
        if held.sample.is_land() {
            return Err("land");
        }
        match self.place(held) {
            Place::Center => {}
            Place::Station => return Err("at_station"),
            Place::Transit(_) => return Err("in_transit"),
        }
        held.water_lot()
    }

    /// RES3a: the water samples not yet on the water bench (region 1: every
    /// reported one; a remote region: with the place of each).
    pub(crate) fn water_samples(&self) -> Vec<Value> {
        self.samples
            .iter()
            .filter(|h| !h.transferred && !h.sample.is_land())
            .map(|h| {
                let (place, arrive) = match self.place(h) {
                    Place::Center => ("center", 0),
                    Place::Station => ("station", 0),
                    Place::Transit(day) => ("transit", day),
                };
                json!({"id": h.id.0, "day": h.requested_day, "reported": h.completed,
                    "place": place, "arrive_day": arrive})
            })
            .collect()
    }

    /// MET1c: the sample as a lot for the metallurgy bench, or why not
    /// (`not_reported`, `already_received`, `water`, `unsupported`).
    pub(crate) fn bench_sample_lot(
        &self,
        id: u64,
    ) -> Result<chemifacta_core::metallurgy::lot::Lot, &'static str> {
        let held = self
            .samples
            .iter()
            .find(|h| h.id == SurveyId(id))
            .ok_or("not_reported")?;
        if held.transferred {
            return Err("already_received");
        }
        if !held.completed {
            return Err("not_reported");
        }
        if !held.sample.is_land() {
            return Err("water");
        }
        match self.place(held) {
            Place::Center => {}
            Place::Station => return Err("at_station"),
            Place::Transit(_) => return Err("in_transit"),
        }
        held.sample.lot(&self.region).map_err(|_| "unsupported")
    }

    /// RES2: where the sample is today. Region 1 is the central laboratory.
    /// A remote sample taken without a research station travelled with its
    /// analysis (`analysis_days − 2` days, W3); one kept at a station stays
    /// until it is sent.
    fn place(&self, held: &HeldSample) -> Place {
        if !self.remote {
            return Place::Center;
        }
        let today = self.region.truth().day();
        let arrive = match held.shipment {
            Some(s) => s.arrive_day,
            None => {
                let travel = held.analysis_days.saturating_sub(SURVEY_DAYS);
                if travel == 0 {
                    return Place::Station;
                }
                held.requested_day.saturating_add(travel)
            }
        };
        if arrive <= today {
            Place::Center
        } else {
            Place::Transit(arrive)
        }
    }

    /// RES2: the remote region's samples not yet at a bench, with their
    /// place. Nothing of the composition.
    pub(crate) fn remote_bench_samples(&self) -> Vec<Value> {
        self.samples
            .iter()
            .filter(|h| !h.transferred && h.sample.is_land())
            .map(|h| {
                let (place, arrive) = match self.place(h) {
                    Place::Center => ("center", 0),
                    Place::Station => ("station", 0),
                    Place::Transit(day) => ("transit", day),
                };
                json!({"id": h.id.0, "day": h.requested_day, "reported": h.completed,
                    "place": place, "arrive_day": arrive})
            })
            .collect()
    }

    /// RES2 「中央研究所へ送る」: a reported sample (RES3a: land or water) kept at the station
    /// starts its journey of `days` days. Refusals: `not_reported`,
    /// `already_received`, `water`, `not_at_station`.
    pub(crate) fn ship_sample(
        &mut self,
        id: u64,
        days: u64,
        silver: u64,
    ) -> Result<u64, &'static str> {
        let today = self.region.truth().day();
        let at = self
            .samples
            .iter()
            .position(|h| h.id == SurveyId(id))
            .ok_or("not_reported")?;
        {
            let held = &self.samples[at];
            if held.transferred {
                return Err("already_received");
            }
            if !held.completed {
                return Err("not_reported");
            }
            if !self.remote || self.place(held) != Place::Station {
                return Err("not_at_station");
            }
        }
        let arrive_day = today.checked_add(days.max(1)).ok_or("not_at_station")?;
        self.samples[at].shipment = Some(Shipment {
            sent_day: today,
            arrive_day,
            silver: Some(silver),
        });
        Ok(arrive_day)
    }

    /// MET1c: the samples the metallurgy panel lists (not yet received):
    /// id, the day it was taken, whether the report has arrived, land or
    /// water. Nothing of the composition.
    pub(crate) fn bench_samples(&self) -> Value {
        Value::Array(
            self.samples
                .iter()
                .filter(|h| !h.transferred)
                .map(|h| {
                    json!({"id": h.id.0, "day": h.requested_day, "reported": h.completed,
                        "land": h.sample.is_land()})
                })
                .collect(),
        )
    }

    /// MET1b-2: record that the sample went to the metallurgy bench.
    pub(crate) fn mark_sample_transferred(&mut self, id: u64) -> Result<(), String> {
        let today = self.region.truth().day();
        let held = self
            .samples
            .iter_mut()
            .find(|h| h.id == SurveyId(id))
            .ok_or_else(|| crate::translation::source("RUST_COMMON_ERROR_INPUT"))?;
        held.transferred = true;
        if self.remote {
            held.received_day = Some(today);
        }
        Ok(())
    }

    /// RES2b: the journeys of a remote region's land samples for the
    /// notebook's 現地の記録: id, the day taken, and only what has happened
    /// (`sent_day`, `silver`, `arrive_day` once arrived, `received_day`).
    pub(crate) fn remote_sample_trips(&self) -> Vec<Value> {
        let today = self.region.truth().day();
        self.samples
            .iter()
            .filter(|h| h.sample.is_land())
            .filter_map(|h| {
                let mut trip = json!({"id": h.id.0, "day": h.requested_day});
                let arrive = match h.shipment {
                    Some(s) => {
                        trip["sent_day"] = json!(s.sent_day);
                        if let Some(silver) = s.silver {
                            trip["silver"] = json!(silver);
                        }
                        Some(s.arrive_day)
                    }
                    None => {
                        let travel = h.analysis_days.saturating_sub(SURVEY_DAYS);
                        (travel > 0).then(|| h.requested_day.saturating_add(travel))
                    }
                };
                if let Some(day) = arrive.filter(|&day| day <= today) {
                    trip["arrive_day"] = json!(day);
                }
                if let Some(day) = h.received_day {
                    trip["received_day"] = json!(day);
                }
                (trip.as_object().is_some_and(|o| o.len() > 2)).then_some(trip)
            })
            .collect()
    }

    pub(crate) fn validate_samples(&self) -> Result<(), String> {
        ensure(
            self.samples.len() <= MAX_SAMPLES,
            crate::translation::source("RUST_WORLD_ERROR_REPORT_LIMIT"),
        )?;
        ensure(
            self.samples.iter().filter(|s| !s.completed).count() <= MAX_PENDING,
            crate::translation::source("RUST_WORLD_ERROR_PENDING_SAVE_LIMIT"),
        )?;
        let truth = self.region.truth();
        let terrain = truth.terrain();
        let mut ore = BTreeMap::new();
        let mut salts = BTreeMap::new();
        let mut water = 0_u64;
        let mut surface_solids = BTreeMap::new();
        let mut river_salts = BTreeMap::new();
        let mut river_water = 0_u64;
        let reports = self.region.knowledge().reports();
        let mut completed = 0;
        let mut previous_day = 0;
        for (index, held) in self.samples.iter().enumerate() {
            ensure(
                held.id == SurveyId(index as u64 + 1),
                crate::translation::source("RUST_WORLD_ERROR_SAMPLE_ID"),
            )?;
            ensure(
                held.requested_day >= previous_day && held.requested_day <= truth.day(),
                crate::translation::source("RUST_WORLD_ERROR_SAMPLE_DAY"),
            )?;
            previous_day = held.requested_day;
            ensure(
                (SURVEY_DAYS..=MAX_ANALYSIS_DAYS).contains(&held.analysis_days)
                    && held.requested_day.checked_add(held.analysis_days) == Some(held.due_day)
                    && held.due_day <= i64::MAX as u64
                    && held.completed == (held.due_day <= truth.day()),
                crate::translation::source("RUST_WORLD_ERROR_SURVEY_STATUS"),
            )?;
            ensure(
                terrain.cell_at(held.requested_position).is_some(),
                crate::translation::source("RUST_WORLD_ERROR_SAMPLE_POSITION"),
            )?;
            if let Some(s) = held.shipment {
                ensure(
                    self.remote
                        && held.analysis_days == SURVEY_DAYS
                        && held.completed
                        && s.sent_day >= held.due_day
                        && s.sent_day <= truth.day()
                        && s.arrive_day > s.sent_day
                        && s.arrive_day - s.sent_day <= MAX_ANALYSIS_DAYS,
                    crate::translation::source("RUST_WORLD_ERROR_SURVEY_STATUS"),
                )?;
            }
            ensure(
                held.solutes.is_none() || !held.sample.is_land(),
                crate::translation::source("RUST_WORLD_ERROR_SURVEY_STATUS"),
            )?;
            if let Some(day) = held.received_day {
                ensure(
                    self.remote
                        && held.transferred
                        && day >= held.requested_day
                        && day <= truth.day(),
                    crate::translation::source("RUST_WORLD_ERROR_SURVEY_STATUS"),
                )?;
            }
            let data = held.data()?;
            ensure(
                data.day == held.requested_day,
                crate::translation::source("RUST_WORLD_ERROR_SAMPLE_DAY_MISMATCH"),
            )?;
            match (data.target, data.ore, data.water) {
                (SurveyTarget::Deposit(id), Some(sample), None) => {
                    let source = truth
                        .deposits()
                        .iter()
                        .find(|d| d.id == id)
                        .ok_or(crate::translation::source("RUST_WORLD_ERROR_ORE_SOURCE"))?;
                    ensure(
                        (data.position == source.position
                            || data.position == held.requested_position)
                            && distance_squared(held.requested_position, source.position)
                                <= u128::from(source.surface_radius_m).pow(2),
                        crate::translation::source("RUST_WORLD_ERROR_ORE_POSITION"),
                    )?;
                    ensure(
                        (1..=ORE_SAMPLE_GRAMS).contains(&sample.total().map_err(reason)?.0),
                        crate::translation::source("RUST_WORLD_ERROR_ORE_QUANTITY"),
                    )?;
                    ensure(
                        sample
                            .components()
                            .keys()
                            .all(|s| source.initial_stock.components().contains_key(s)),
                        crate::translation::source("RUST_WORLD_ERROR_ORE_COMPOSITION"),
                    )?;
                    tally(&mut ore, &sample)?;
                }
                (SurveyTarget::Lake(id), None, Some(sample)) => {
                    let source = truth
                        .lakes()
                        .iter()
                        .find(|l| l.id == id)
                        .ok_or(crate::translation::source("RUST_WORLD_ERROR_BRINE_SOURCE"))?;
                    ensure(
                        terrain.position(source.minimum) == Some(data.position)
                            || data.position == held.requested_position,
                        crate::translation::source("RUST_WORLD_ERROR_BRINE_POSITION"),
                    )?;
                    ensure(
                        sample.water.0 == BRINE_SAMPLE_LITERS,
                        crate::translation::source("RUST_WORLD_ERROR_BRINE_QUANTITY"),
                    )?;
                    ensure(
                        sample.salts.components().keys().all(|s| {
                            matches!(
                                s,
                                Substance::NaCl
                                    | Substance::MgCl2
                                    | Substance::CaCl2
                                    | Substance::Na2SO4
                            )
                        }),
                        crate::translation::source("RUST_WORLD_ERROR_BRINE_COMPOSITION"),
                    )?;
                    water = water
                        .checked_add(sample.water.0)
                        .ok_or(crate::translation::source(
                            "RUST_WORLD_ERROR_SAMPLE_WATER_LIMIT",
                        ))?;
                    tally(&mut salts, &sample.salts)?;
                }
                (SurveyTarget::Surface(cell), Some(sample), None) => {
                    ensure(
                        terrain.cell_at(held.requested_position) == Some(cell)
                            && data.position == held.requested_position
                            && matches!(data.surface, Some(SurfaceObservation::Ground(_)))
                            && sample.total().map_err(reason)?.0 == ORE_SAMPLE_GRAMS,
                        crate::translation::source("RUST_WORLD_ERROR_SAMPLE_CONTENT"),
                    )?;
                    tally(&mut surface_solids, &sample)?;
                }
                (SurveyTarget::River(id), None, Some(sample)) => {
                    ensure(
                        truth.rivers().iter().any(|r| r.id == id)
                            && data.position == held.requested_position
                            && data.surface == Some(SurfaceObservation::Water)
                            && sample.water.0 == BRINE_SAMPLE_LITERS,
                        crate::translation::source("RUST_WORLD_ERROR_SAMPLE_CONTENT"),
                    )?;
                    river_water = river_water.checked_add(sample.water.0).ok_or(
                        crate::translation::source("RUST_WORLD_ERROR_SAMPLE_WATER_LIMIT"),
                    )?;
                    tally(&mut river_salts, &sample.salts)?;
                }
                _ => {
                    return Err(
                        crate::translation::source("RUST_WORLD_ERROR_SAMPLE_CONTENT").into(),
                    );
                }
            }
            let expected = held.report()?;
            let actual = reports.iter().find(|r| r.id == held.id);
            if held.completed {
                ensure(
                    actual == Some(&expected),
                    crate::translation::source("RUST_WORLD_ERROR_REPORT_SAMPLE_MISMATCH"),
                )?;
                completed += 1;
            } else {
                ensure(
                    actual.is_none(),
                    crate::translation::source("RUST_WORLD_ERROR_PREMATURE_REPORT"),
                )?;
            }
        }
        ensure(
            completed == reports.len(),
            crate::translation::source("RUST_WORLD_ERROR_REPORT_SAMPLE_MISSING"),
        )?;
        let ledger = truth.ledger();
        tally(&mut ore, &self.industrial_ore)?;
        let water_matches = self.region.water_is_delegated()
            || (water == ledger.water_extracted.0
                && salts == *ledger.salts_extracted.components()
                && river_water == ledger.river_samples_extracted.water.0
                && river_salts == *ledger.river_samples_extracted.salts.components());
        ensure(
            water_matches
                && ore == *ledger.ore_extracted.components()
                && surface_solids == *ledger.surface_solids_extracted.components(),
            crate::translation::source("RUST_WORLD_ERROR_SAMPLE_LEDGER"),
        )?;
        Ok(())
    }

    pub(crate) fn view(&self) -> Result<Value, String> {
        let truth = self.region.truth();
        let terrain = truth.terrain();
        let lakes: Vec<_> = truth
            .lakes()
            .iter()
            .map(|lake| {
                let position = terrain
                    .position(lake.minimum)
                    .ok_or(crate::translation::source("RUST_WORLD_ERROR_LAKE_POSITION"))?;
                let geometry = terrain
                    .lake_geometry(self.region.lake_water_projection())
                    .map_err(reason)?;
                Ok(json!({"id":lake.id.0,"x_m":position.x_m,"z_m":position.z_m,
                "surface_elevation_m":f64::from(geometry.surface_elevation_mm)/1000.0,
                "surface_area_m2":geometry.surface_area_m2}))
            })
            .collect::<Result<_, String>>()?;
        let rivers: Vec<_> =
            truth
                .rivers()
                .iter()
                .map(|river| {
                    let path: Vec<_> =
                        river
                            .path
                            .iter()
                            .map(|&cell| {
                                let position = terrain.position(cell).ok_or(
                                    crate::translation::source("RUST_WORLD_ERROR_RIVER_POSITION"),
                                )?;
                                let elevation = terrain.elevation_mm(cell).ok_or(
                                    crate::translation::source("RUST_WORLD_ERROR_RIVER_ELEVATION"),
                                )?;
                                Ok(json!({"x_m":position.x_m,"z_m":position.z_m,
                    "elevation_m":f64::from(elevation)/1000.0}))
                            })
                            .collect::<Result<_, String>>()?;
                    Ok(json!({"id":river.id,"destination_lake_id":river.destination.0,"path":path}))
                })
                .collect::<Result<_, String>>()?;
        let cities: Vec<_> = truth
            .cities()
            .iter()
            .map(|city| {
                let demand: BTreeMap<_, _> = city
                    .demand_grams_per_day
                    .iter()
                    .map(|(s, amount)| (s.formula(), amount.0))
                    .collect();
                json!({"id":city.id,"x_m":city.position.x_m,"z_m":city.position.z_m,
                "population":city.population,"demand_grams_per_day":demand})
            })
            .collect();
        let sites: Vec<_> = truth
            .sites()
            .iter()
            .map(|site| {
                json!({
                    "id":site.id.0,"x_m":site.position.x_m,"z_m":site.position.z_m,
                    "kind":site_kind(site.kind),"facility_ids":site.facility_ids
                })
            })
            .collect();
        let facilities: Vec<_> = truth
            .facilities()
            .iter()
            .map(|facility| {
                json!({
                    "id":facility.id,"site_id":facility.site.0,
                    "x_m":facility.position.x_m,"z_m":facility.position.z_m
                })
            })
            .collect();
        let mut reports = Vec::new();
        let mut latest = BTreeMap::new();
        for report in self.region.knowledge().reports() {
            let measurements: Vec<_> = report.measurements.iter().map(measurement_view).collect();
            reports.push(json!({"id":report.id.0,"target":target_name(report.target),
                "x_m":report.area.center.x_m,"z_m":report.area.center.z_m,
                "radius_m":report.area.radius_m,"day":report.day,
                "method":method_name(report.method),"measurements":measurements,
                "surface":report.surface,"summary":survey_summary(report),
                "signs":report.surface.map_or_else(Vec::new, |_| self
                    .region
                    .prospect_signs(report.area.center)
                    .iter()
                    .map(sign_view)
                    .collect::<Vec<_>>())}));
            for measurement in &report.measurements {
                let mut estimate = measurement_view(measurement);
                estimate["target"] = json!(target_name(report.target));
                estimate["report_id"] = json!(report.id.0);
                estimate["day"] = json!(report.day);
                estimate["x_m"] = json!(report.area.center.x_m);
                estimate["z_m"] = json!(report.area.center.z_m);
                estimate["radius_m"] = json!(report.area.radius_m);
                latest.insert((report.target, measurement.property), estimate);
            }
        }
        let pending: Vec<_> = self
            .samples
            .iter()
            .filter(|sample| !sample.completed)
            .map(|sample| {
                Ok(json!({"id":sample.id.0,"x_m":sample.requested_position.x_m,
                "z_m":sample.requested_position.z_m,"requested_day":sample.requested_day,
                "due_day":sample.due_day,"status":"pending",
                "sample_kind":"surface"}))
            })
            .collect::<Result<_, String>>()?;
        let view = json!({
            "ok":true,"schema_version":1,
            "seed":i64::from_le_bytes(truth.seed().to_le_bytes()),"day":truth.day(),
            "terrain":{"side":terrain.side(),"spacing_m":terrain.spacing_m(),
                "extent_m":terrain.extent_m(),
                "elevations_m":terrain.elevations_mm().iter().map(|h|f64::from(*h)/1000.0).collect::<Vec<_>>(),
                "geology":terrain.geology_grid().iter().map(|g|geology_name(*g)).collect::<Vec<_>>(),
                "geology_source":crate::translation::source("RUST_WORLD_GEOLOGY_SOURCE")},
            "lakes":lakes,"water_body":water_body(&self.region, None),
            "rivers":rivers,"cities":cities,"sites":sites,"facilities":facilities,
            "knowledge":{"reports":reports,"estimates":latest.into_values().collect::<Vec<_>>()},
            "pending_surveys":pending,"survey_delay_days":self.analysis_days,"survey_radius_m":SURVEY_RADIUS_M,
            "limitations":[
                crate::translation::source("RUST_WORLD_NOTE_PROVISIONAL_MODEL"),
                crate::translation::source("RUST_WORLD_NOTE_PUBLIC_GEOLOGY"),
                crate::translation::source("RUST_WORLD_NOTE_SAMPLE_CUSTODY"),
                crate::translation::source("RUST_WORLD_NOTE_POINT_ANALYSIS"),
                crate::translation::source("RUST_WORLD_NOTE_RESOLUTION"),
                crate::translation::source("RUST_WORLD_NOTE_UNCERTAINTY"),
                crate::translation::source("RUST_WORLD_NOTE_SALT_CONVENTION"),
                crate::translation::source("RUST_WORLD_NOTE_LIMITS")
            ]
        });
        check_godot_numbers(&view)?;
        Ok(view)
    }
}

fn tally(total: &mut BTreeMap<Substance, Grams>, sample: &MassInventory) -> Result<(), String> {
    for (&substance, &grams) in sample.components() {
        ensure(
            grams.0 > 0,
            crate::translation::source("RUST_WORLD_ERROR_SAMPLE_COMPONENT_MASS"),
        )?;
        let previous = total.get(&substance).copied().unwrap_or_default();
        total.insert(
            substance,
            Grams(
                previous
                    .0
                    .checked_add(grams.0)
                    .ok_or(crate::translation::source(
                        "RUST_WORLD_ERROR_SAMPLE_MASS_RANGE",
                    ))?,
            ),
        );
    }
    Ok(())
}

fn forest_shares(region: &Region) -> Result<Vec<u8>, String> {
    let cell_m2 = u64::from(region.truth().terrain().spacing_m())
        .pow(2)
        .max(1);
    Ok(region
        .forest_cells()
        .map_err(reason)?
        .iter()
        .map(|c| (c.woodland_m2 * 100 / cell_m2).min(100) as u8)
        .collect())
}

fn distance_squared(a: Position, b: Position) -> u128 {
    u128::from(a.x_m.abs_diff(b.x_m)).pow(2) + u128::from(a.z_m.abs_diff(b.z_m)).pow(2)
}

fn target_name(target: SurveyTarget) -> String {
    match target {
        SurveyTarget::Lake(id) => format!("lake:{}", id.0),
        SurveyTarget::Deposit(id) => format!("deposit:{}", id.0),
        SurveyTarget::Surface(cell) => format!("surface:{}:{}", cell.x, cell.z),
        SurveyTarget::River(id) => format!("river:{id}"),
    }
}

fn method_name(method: SurveyMethod) -> &'static str {
    match method {
        SurveyMethod::SampleAnalysis => "SampleAnalysis",
        SurveyMethod::FieldMeasurement => "FieldMeasurement",
        SurveyMethod::DrillingEstimate => "DrillingEstimate",
    }
}

fn measurement_view(measurement: &Measurement) -> Value {
    let (property, substance, unit) = match measurement.property {
        Property::MassFractionPpm(s) => ("mass_fraction_ppm", s.formula(), "ppm"),
        Property::BulkSaltMgPerWaterLiter => {
            ("bulk_salt_mg_per_water_liter", "", "mg/L solvent water")
        }
        Property::DissolvedSaltMgPerWaterLiter => ("dissolved_salt_mg_per_water_liter", "", "mg/L"),
        Property::DissolvedComponentMgPerWaterLiter(s) => (
            "dissolved_component_mg_per_water_liter",
            s.formula(),
            "mg/L",
        ),
        Property::DepthMm => ("depth_mm", "", "mm"),
        Property::ResourceMassGrams => ("resource_mass_grams", "", "g"),
        Property::ElevationMm => ("elevation_mm", "", "mm"),
    };
    let estimate = &measurement.estimate;
    let (lower, upper) = estimate.interval();
    json!({"property":property,"substance":substance,"unit":unit,
        "value":estimate.value,"absolute_uncertainty":estimate.absolute_uncertainty,
        "lower":lower,"upper":upper})
}

fn mineral_name(mineral: chemifacta_world::Mineral) -> &'static str {
    match mineral {
        chemifacta_world::Mineral::Limestone => {
            crate::translation::source("RUST_WORLD_MINERAL_LIMESTONE")
        }
        chemifacta_world::Mineral::Coal => crate::translation::source("RUST_WORLD_MINERAL_COAL"),
        chemifacta_world::Mineral::NativeSulfur => {
            crate::translation::source("RUST_WORLD_MINERAL_SULFUR")
        }
        chemifacta_world::Mineral::Hematite => {
            crate::translation::source("RUST_WORLD_MINERAL_HEMATITE")
        }
        chemifacta_world::Mineral::Pyrite => {
            crate::translation::source("RUST_WORLD_MINERAL_PYRITE")
        }
        chemifacta_world::Mineral::Pumice => {
            crate::translation::source("RUST_WORLD_MINERAL_PUMICE")
        }
        chemifacta_world::Mineral::Clay => crate::translation::source("RUST_WORLD_MINERAL_CLAY"),
        chemifacta_world::Mineral::RiverSand => {
            crate::translation::source("RUST_WORLD_MINERAL_RIVER_SAND")
        }
        chemifacta_world::Mineral::Nitratine => {
            crate::translation::source("RUST_WORLD_MINERAL_NITRATINE")
        }
        chemifacta_world::Mineral::Borax => crate::translation::source("RUST_WORLD_MINERAL_BORAX"),
        chemifacta_world::Mineral::Atacamite => {
            crate::translation::source("RUST_WORLD_MINERAL_ATACAMITE")
        }
        // MET3a-2: the name is a TODO until the coordinator writes it.
        chemifacta_world::Mineral::Galena => {
            crate::translation::source("RUST_WORLD_MINERAL_GALENA")
        }
        // MET2b-2: the name is a TODO until the coordinator writes it.
        chemifacta_world::Mineral::Chalcopyrite => {
            crate::translation::source("RUST_WORLD_MINERAL_CHALCOPYRITE")
        }
        // NUC1d: the names are TODO until the coordinator writes them.
        chemifacta_world::Mineral::Uraninite => {
            crate::translation::source("RUST_WORLD_MINERAL_URANINITE")
        }
        chemifacta_world::Mineral::Monazite => {
            crate::translation::source("RUST_WORLD_MINERAL_MONAZITE")
        }
        // ADV1f: the names are TODO until the coordinator writes them.
        chemifacta_world::Mineral::Pyrolusite => {
            crate::translation::source("RUST_WORLD_MINERAL_PYROLUSITE")
        }
        chemifacta_world::Mineral::Millerite => {
            crate::translation::source("RUST_WORLD_MINERAL_MILLERITE")
        }
        // ELEC4d: the name is a TODO until the coordinator writes it.
        chemifacta_world::Mineral::Bauxite => {
            crate::translation::source("RUST_WORLD_MINERAL_BAUXITE")
        }
        // MET4: the name is a TODO until the coordinator writes it.
        chemifacta_world::Mineral::Sphalerite => {
            crate::translation::source("RUST_WORLD_MINERAL_SPHALERITE")
        }
        // MET5: the names are TODOs until the coordinator writes them.
        chemifacta_world::Mineral::Cassiterite => {
            crate::translation::source("RUST_WORLD_MINERAL_CASSITERITE")
        }
        // GEO1c: TODO text until the coordinator writes it.
        chemifacta_world::Mineral::CassiteriteSand => {
            crate::translation::source("RUST_WORLD_MINERAL_CASSITERITE_SAND")
        }
        chemifacta_world::Mineral::Cinnabar => {
            crate::translation::source("RUST_WORLD_MINERAL_CINNABAR")
        }
        // MET6: the name is a TODO until the coordinator writes it.
        chemifacta_world::Mineral::Acanthite => {
            crate::translation::source("RUST_WORLD_MINERAL_ACANTHITE")
        }
        // GEO1d-4: TODO text until the coordinator writes it.
        chemifacta_world::Mineral::Pegmatite => {
            crate::translation::source("RUST_WORLD_MINERAL_PEGMATITE")
        }
    }
}

const BEARING_KEYS: [&str; 8] = [
    "RUST_WORLD_BEARING_N",
    "RUST_WORLD_BEARING_NE",
    "RUST_WORLD_BEARING_E",
    "RUST_WORLD_BEARING_SE",
    "RUST_WORLD_BEARING_S",
    "RUST_WORLD_BEARING_SW",
    "RUST_WORLD_BEARING_W",
    "RUST_WORLD_BEARING_NW",
];

/// FIX13: the signs seen at a report's sampling point, derived on every view
/// from the saved positions; nothing is stored.
fn sign_view(sign: &ProspectSign) -> Value {
    let key = match sign.level {
        SignLevel::Outcrop => "RUST_WORLD_SIGN_OUTCROP",
        SignLevel::Near => "RUST_WORLD_SIGN_NEAR",
        SignLevel::River => "RUST_WORLD_SIGN_RIVER",
        SignLevel::Far => "RUST_WORLD_SIGN_FAR",
    };
    let text = crate::translation::format_source(
        key,
        &[
            ("{name}", mineral_name(sign.mineral).to_string()),
            (
                "{dir}",
                crate::translation::source(BEARING_KEYS[usize::from(sign.bearing % 8)]).to_string(),
            ),
            ("{m}", sign.distance_m.unwrap_or_default().to_string()),
        ],
    );
    json!({"level":sign.level.code(),"bearing":sign.bearing,"text":text,
        "outcrop":sign.outcrop.map(|p| json!({"x_m":p.x_m,"z_m":p.z_m}))})
}

// This formatter accepts observed knowledge only, never RegionTruth or samples.
fn survey_summary(report: &SurveyReport) -> String {
    let measurement = |property| report.measurements.iter().find(|m| m.property == property);
    match report.surface {
        Some(SurfaceObservation::Ore(mineral)) => {
            let component = mineral.principal_component();
            let Some(m) = measurement(Property::MassFractionPpm(component)) else {
                return String::new();
            };
            let name = mineral_name(mineral);
            crate::translation::format_source(
                "RUST_WORLD_SURVEY_ORE_SUMMARY",
                &[
                    ("{name}", name.to_string()),
                    ("{}", component.formula().to_string()),
                    (
                        "{:.2}",
                        format!("{:.2}", m.estimate.value as f64 / 10_000.0),
                    ),
                    (
                        "{:.2}",
                        format!("{:.2}", m.estimate.absolute_uncertainty as f64 / 10_000.0),
                    ),
                ],
            )
        }
        Some(SurfaceObservation::Ground(geology)) => {
            let name = match geology {
                Geology::Evaporite => crate::translation::source("RUST_WORLD_GEOLOGY_EVAPORITE"),
                Geology::Alluvium => crate::translation::source("RUST_WORLD_GEOLOGY_ALLUVIUM"),
                Geology::CarbonateHills => {
                    crate::translation::source("RUST_WORLD_GEOLOGY_CARBONATE")
                }
                Geology::CoalBearingSediments => {
                    crate::translation::source("RUST_WORLD_GEOLOGY_COAL_SEDIMENTS")
                }
                Geology::Sandstone => crate::translation::source("RUST_WORLD_GEOLOGY_SANDSTONE"),
                Geology::Volcanic => crate::translation::source("RUST_WORLD_GEOLOGY_VOLCANIC"),
                Geology::Granite => crate::translation::source("RUST_WORLD_GEOLOGY_GRANITE"),
            };
            let components = report
                .measurements
                .iter()
                .filter_map(|m| {
                    if let Property::MassFractionPpm(s) = m.property {
                        Some(format!(
                            "{} {:.2}%（±{:.2}）",
                            s.formula(),
                            m.estimate.value as f64 / 10_000.0,
                            m.estimate.absolute_uncertainty as f64 / 10_000.0
                        ))
                    } else {
                        None
                    }
                })
                .collect::<Vec<_>>()
                .join("、");
            crate::translation::format_source(
                "RUST_WORLD_SURVEY_GROUND_SUMMARY",
                &[
                    ("{name}", name.to_string()),
                    ("{components}", components.to_string()),
                ],
            )
        }
        Some(SurfaceObservation::Water) => {
            let Some(m) = measurement(Property::DissolvedSaltMgPerWaterLiter) else {
                return String::new();
            };
            crate::translation::format_source(
                "RUST_WORLD_SURVEY_WATER_SUMMARY",
                &[
                    ("{}", format!("{}", m.estimate.value)),
                    ("{}", format!("{}", m.estimate.absolute_uncertainty)),
                ],
            )
        }
        None => String::new(),
    }
}

fn geology_name(geology: Geology) -> &'static str {
    match geology {
        Geology::Evaporite => "Evaporite",
        Geology::Alluvium => "Alluvium",
        Geology::CarbonateHills => "CarbonateHills",
        Geology::CoalBearingSediments => "CoalBearingSediments",
        Geology::Sandstone => "Sandstone",
        Geology::Volcanic => "Volcanic",
        Geology::Granite => "Granite",
    }
}

fn site_kind(kind: SiteKind) -> &'static str {
    match kind {
        SiteKind::CentralLaboratory => "CentralLaboratory",
        SiteKind::FieldStation => "FieldStation",
        SiteKind::PilotPlant => "PilotPlant",
        SiteKind::IndustrialPlant => "IndustrialPlant",
    }
}

/// W3.1: a lake holding at least this much salt per litre of its water is
/// shown as a salt lake (the white evaporite band on its shore and its legend
/// line in the 3D region view). Display only; the simulation never reads it.
/// 50 g/L is above seawater (about 36 g/L) and below every generated salt-basin
/// lake (region 1 about 95 g/L, region 6 several kg/L of held salts), and far
/// above the brackish or fresh lakes of regions 3–5 (at most about 11 g/L).
pub(crate) const SALT_LAKE_MIN_G_PER_L: u64 = 50;

/// Display class of a region's water body for the 3D view: `sea` from the
/// terrain's open-sea boundary, `salt_lake` from the simulated lake salinity.
/// Once the lake belongs to the environment (a base was placed) its stock is
/// read there; without that environment `salt_lake` is null (unknown here).
pub(crate) fn water_body(
    region: &Region,
    environment: Option<&chemifacta_environment::Environment>,
) -> Value {
    let truth = region.truth();
    if truth.terrain().sea_level_mm().is_some() {
        return json!({"sea":true,"salt_lake":false});
    }
    let salt_lake = if !region.water_is_delegated() {
        truth.lakes().first().map(|lake| {
            let salts = lake.stock.salts.total().map_or(0, |g| u128::from(g.0));
            let water = u128::from(lake.stock.water.0);
            water > 0 && salts >= water * u128::from(SALT_LAKE_MIN_G_PER_L)
        })
    } else {
        environment.and_then(lake_is_salty)
    };
    json!({"sea":false,"salt_lake":salt_lake})
}

/// Salt-lake class of the environment's lake node (micrograms; 1 L of water
/// is 10⁹ µg, so g/L ≥ T means solutes ≥ water × T ÷ 1000).
pub(crate) fn lake_is_salty(environment: &chemifacta_environment::Environment) -> Option<bool> {
    let node = environment.water_nodes().get(&environment.lake_node()?)?;
    let total = node.stock.total().ok()?.0;
    let water = node.stock.water_mass().0;
    let solutes = total.checked_sub(water)?;
    Some(water > 0 && solutes * 1000 >= water * u128::from(SALT_LAKE_MIN_G_PER_L))
}

fn check_godot_numbers(value: &Value) -> Result<(), String> {
    match value {
        Value::Number(n) if n.is_u64() && n.as_i64().is_none() => {
            Err(crate::translation::source("RUST_WORLD_ERROR_INTEGER_RANGE").into())
        }
        Value::Array(values) => values.iter().try_for_each(check_godot_numbers),
        Value::Object(values) => values.values().try_for_each(check_godot_numbers),
        _ => Ok(()),
    }
}

fn ensure(condition: bool, message: &str) -> Result<(), String> {
    if condition {
        Ok(())
    } else {
        Err(message.into())
    }
}

/// Errors: upstream crates return English diagnostics only (no display text,
/// checked by tools/check-ui-text.py); those go to the developer log and the
/// screen gets the shared data-error text. Non-ASCII messages are the
/// adapter's own catalog wording and pass through.
fn reason(error: impl std::fmt::Display) -> String {
    let text = error.to_string();
    if text.is_ascii() {
        crate::translation::diagnostic("World diagnostic", &text);
        crate::translation::source("RUST_COMMON_ERROR_DATA").into()
    } else {
        text
    }
}

#[derive(GodotClass)]
#[class(base=RefCounted)]
pub(crate) struct WorldSession {
    state: Option<WorldState>,
    base: Base<RefCounted>,
}

#[godot_api]
impl IRefCounted for WorldSession {
    fn init(base: Base<RefCounted>) -> Self {
        Self { state: None, base }
    }
}

#[godot_api]
impl WorldSession {
    /// The caller's autoload owns this RefCounted across map/scene changes.
    #[func]
    fn generate_region(&mut self, seed: i64) -> VarDictionary {
        response((|| {
            let state = WorldState::generate(seed)?;
            let view = state.view()?;
            self.state = Some(state);
            Ok(view)
        })())
    }

    /// MET1c: the samples the metallurgy panel lists (`bench_samples`).
    #[func]
    fn metallurgy_samples(&self) -> VarDictionary {
        response(
            self.state
                .as_ref()
                .ok_or_else(no_region)
                .map(|s| json!({"ok": true, "samples": s.bench_samples()})),
        )
    }

    #[func]
    fn get_view(&self) -> VarDictionary {
        response(
            self.state
                .as_ref()
                .ok_or_else(no_region)
                .and_then(WorldState::view),
        )
    }

    /// FIX13: the woodland of each terrain cell for the map and the 3D view,
    /// percent of the cell (row-major, side²). Empty without a region.
    #[func]
    fn forest_shares(&self) -> PackedByteArray {
        self.state
            .as_ref()
            .and_then(|s| forest_shares(&s.region).ok())
            .map_or_else(PackedByteArray::new, |v| PackedByteArray::from(&v[..]))
    }

    #[func]
    fn request_survey(&mut self, x_m: i64, z_m: i64) -> VarDictionary {
        response((|| {
            let mut state = self.state.as_ref().ok_or_else(no_region)?.clone();
            let id = state.request_survey(x_m, z_m)?;
            let mut view = state.view()?;
            view["requested_survey_id"] = json!(id.0);
            self.state = Some(state);
            Ok(view)
        })())
    }

    #[func]
    fn advance_days(&mut self, days: i64) -> VarDictionary {
        response((|| {
            let mut state = self.state.as_ref().ok_or_else(no_region)?.clone();
            state.advance_days(days)?;
            let view = state.view()?;
            self.state = Some(state);
            Ok(view)
        })())
    }

    /// Persistence contains private world/sample state and is never a UI DTO.
    /// An empty string signals failure; the engine log carries its reason.
    #[func]
    fn save_json(&self) -> GString {
        match self
            .state
            .as_ref()
            .ok_or_else(no_region)
            .and_then(WorldState::save_json)
        {
            Ok(saved) => saved.as_str().into(),
            Err(error) => {
                godot_error!("WorldSession save_json: {error}");
                GString::new()
            }
        }
    }

    #[func]
    fn load_json(&mut self, json: GString) -> VarDictionary {
        response((|| {
            let state = WorldState::load_json(&json.to_string())?;
            let view = state.view()?;
            self.state = Some(state);
            Ok(view)
        })())
    }
}

fn no_region() -> String {
    crate::translation::source("RUST_WORLD_ERROR_NOT_STARTED").into()
}

impl WorldSession {
    pub(crate) fn public_view(&self) -> Result<Value, String> {
        self.state.as_ref().ok_or_else(no_region)?.view()
    }

    pub(crate) fn bench_sample_lot(
        &self,
        id: u64,
    ) -> Result<chemifacta_core::metallurgy::lot::Lot, &'static str> {
        self.state
            .as_ref()
            .ok_or("not_reported")?
            .bench_sample_lot(id)
    }

    pub(crate) fn bench_water_lot(&self, id: u64) -> Result<WaterLot, &'static str> {
        self.state
            .as_ref()
            .ok_or("not_reported")?
            .bench_water_lot(id)
    }

    pub(crate) fn mark_sample_transferred(&mut self, id: u64) -> Result<(), String> {
        self.state
            .as_mut()
            .ok_or_else(no_region)?
            .mark_sample_transferred(id)
    }

    pub(crate) fn world_snapshot(&self) -> Result<WorldState, String> {
        self.state.clone().ok_or_else(no_region)
    }

    pub(crate) fn replace_world(&mut self, world: WorldState) {
        self.state = Some(world);
    }

    pub(crate) fn region_snapshot(&self) -> Result<Region, String> {
        Ok(self.state.as_ref().ok_or_else(no_region)?.region.clone())
    }

    pub(crate) fn sandbox_market_population(&self) -> Result<u64, String> {
        self.state
            .as_ref()
            .ok_or_else(no_region)?
            .region
            .truth()
            .cities()
            .first()
            .map(|city| city.population)
            .ok_or_else(no_region)
    }

    /// A transport state built from this region's actual map. No duplicate world
    /// generation or camera-dependent route is used by the sandbox economy.
    pub(crate) fn sandbox_logistics(
        &self,
    ) -> Result<
        (
            chemifacta_logistics::LogisticsState,
            chemifacta_logistics::NodeId,
            chemifacta_logistics::NodeId,
        ),
        String,
    > {
        use chemifacta_logistics::{Catalog, LogisticsState, Network};
        let state = self.state.as_ref().ok_or_else(no_region)?;
        let truth = state.region.truth();
        let catalog = Catalog::bundled().map_err(reason)?;
        let network = Network::regional_roads(truth, &catalog).map_err(reason)?;
        let source = truth
            .facilities()
            .first()
            .ok_or(crate::translation::source(
                "RUST_ECONOMY_ERROR_FACILITY_MISSING",
            ))?
            .position;
        let target = truth
            .cities()
            .first()
            .ok_or(crate::translation::source(
                "RUST_ECONOMY_ERROR_CITY_MISSING",
            ))?
            .position;
        let nearest = |position: Position| {
            network
                .nodes()
                .values()
                .min_by_key(|n| distance_squared(position, n.position))
                .map(|n| n.id)
                .ok_or(crate::translation::source("RUST_ECONOMY_ERROR_TRANSPORT_ROAD").to_string())
        };
        let from = nearest(source)?;
        let to = nearest(target)?;
        let mut logistics = LogisticsState::new(catalog, network).map_err(reason)?;
        for _ in 0..truth.day() {
            logistics.advance_day().map_err(reason)?;
        }
        Ok((logistics, from, to))
    }
}

fn response(result: Result<Value, String>) -> VarDictionary {
    dictionary(result.unwrap_or_else(
        |message| json!({"ok":false,"reason":message,"error":{"kind":"world","message":message}}),
    ))
}

fn dictionary(value: Value) -> VarDictionary {
    let mut result = VarDictionary::new();
    if let Value::Object(values) = value {
        for (key, value) in values {
            result.set(key.as_str(), &variant(value));
        }
    }
    result
}

fn variant(value: Value) -> Variant {
    match value {
        Value::Null => Variant::nil(),
        Value::Bool(value) => value.to_variant(),
        Value::String(value) => value.to_variant(),
        Value::Number(value) => value.as_i64().map_or_else(
            || value.as_f64().map_or_else(Variant::nil, |v| v.to_variant()),
            |value| value.to_variant(),
        ),
        Value::Array(values) => {
            let mut array = VarArray::new();
            for value in values {
                array.push(&variant(value));
            }
            array.to_variant()
        }
        Value::Object(_) => dictionary(value).to_variant(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// W3.1: the salt-lake class (shore band and legend) follows the
    /// simulated lake salinity, before and after the environment owns the
    /// lake; the coastal port's water body is the sea.
    #[test]
    fn water_body_class_follows_the_simulated_lake() {
        let config = chemifacta_planet::PlanetConfig::bundled().unwrap();
        let expected = [
            (1, false, true),
            (2, true, false),
            (3, false, false),
            (4, false, false),
            (5, false, false),
            (6, false, true),
        ];
        for seed in [8141, 1, 12345] {
            for (n, sea, salt_lake) in expected {
                let class = json!({"sea":sea,"salt_lake":salt_lake});
                let mut region = config.generate_region(seed, n).unwrap();
                assert_eq!(water_body(&region, None), class, "seed {seed} region {n}");
                let runtime =
                    chemifacta_economy::regional::RegionalIndustry::new(&mut region).unwrap();
                assert!(region.water_is_delegated());
                let unknown = if sea { json!(false) } else { Value::Null };
                assert_eq!(water_body(&region, None)["salt_lake"], unknown);
                assert_eq!(
                    water_body(&region, Some(runtime.environment())),
                    class,
                    "seed {seed} region {n} (environment)"
                );
            }
        }
    }

    /// MET1b-2: a completed land sample of the coal deposit goes to the
    /// metallurgy bench once, as the deposit's measured coal; the bench
    /// records it and replays; the world save keeps the hand-over.
    #[test]
    fn survey_land_sample_reaches_the_metallurgy_bench_once() {
        use chemifacta_core::element::ElementTable;
        let mut state = WorldState::generate(-42).unwrap();
        let coal = state
            .region
            .truth()
            .deposits()
            .iter()
            .find(|d| d.mineral == chemifacta_world::Mineral::Coal)
            .unwrap()
            .clone();
        let id = state
            .request_survey(i64::from(coal.position.x_m), i64::from(coal.position.z_m))
            .unwrap();
        // Not yet analysed at the central laboratory: refused.
        assert!(state.bench_sample_lot(id.0).is_err());
        while !state.samples.iter().all(|s| s.completed) {
            state.advance_days(1).unwrap();
        }
        let lot = state.bench_sample_lot(id.0).unwrap();
        let e = ElementTable::builtin().unwrap();
        let analysis = state.region.coal_analysis(coal.id, &e).unwrap().unwrap();
        assert_eq!(lot.coal_analysis.as_ref(), Some(&analysis));
        assert!((lot.mass_kg(&e).unwrap() - ORE_SAMPLE_GRAMS as f64 / 1000.0).abs() < 1e-9);
        let mut lab = chemifacta_lab::metallurgy::metallurgy_lab(1).unwrap();
        lab.execute(chemifacta_lab::Operation::ReceiveLot {
            to: "met-field-sample".into(),
            lot: lot.clone(),
        })
        .unwrap();
        let replayed = chemifacta_lab::Lab::replay(&lab.record()).unwrap();
        assert_eq!(replayed.state(), lab.state());
        state.mark_sample_transferred(id.0).unwrap();
        assert!(state.bench_sample_lot(id.0).is_err(), "only once");
        let saved = state.save_json().unwrap();
        let loaded = WorldState::load_json(&saved).unwrap();
        assert_eq!(loaded.save_json().unwrap(), saved);
        assert!(loaded.bench_sample_lot(id.0).is_err());
    }

    fn lake_position(state: &WorldState) -> Position {
        let truth = state.region.truth();
        truth.terrain().position(truth.lakes()[0].minimum).unwrap()
    }

    fn sample_lake(state: &mut WorldState) -> SurveyId {
        let p = lake_position(state);
        state
            .request_survey(i64::from(p.x_m), i64::from(p.z_m))
            .unwrap()
    }

    fn all_keys(value: &Value, keys: &mut Vec<String>) {
        match value {
            Value::Object(values) => {
                for (key, value) in values {
                    keys.push(key.clone());
                    all_keys(value, keys);
                }
            }
            Value::Array(values) => {
                for value in values {
                    all_keys(value, keys);
                }
            }
            _ => {}
        }
    }

    #[test]
    fn initial_view_is_cartography_and_public_settlements_without_resources() {
        let state = WorldState::generate(-42).unwrap();
        let original = state.save_json().unwrap();
        let view = state.view().unwrap();
        assert_eq!(view["seed"], -42);
        assert_eq!(view["day"], 0);
        // Cartography follows the current region configuration. Terrain
        // resolution is independently developed and is not an adapter contract.
        let terrain = state.region.truth().terrain();
        assert_eq!(view["terrain"]["side"], terrain.side());
        assert_eq!(view["terrain"]["spacing_m"], terrain.spacing_m());
        assert_eq!(view["terrain"]["extent_m"], terrain.extent_m());
        let grid_len = terrain.side() as usize * terrain.side() as usize;
        assert_eq!(
            view["terrain"]["elevations_m"].as_array().unwrap().len(),
            grid_len
        );
        assert_eq!(
            view["terrain"]["geology"].as_array().unwrap().len(),
            grid_len
        );
        assert!(
            view["terrain"]["geology_source"]
                .as_str()
                .unwrap()
                .contains(crate::translation::source("RUST_WORLD_GEOLOGY_SOURCE"))
        );
        assert!(view["knowledge"]["reports"].as_array().unwrap().is_empty());
        assert!(
            view["knowledge"]["estimates"]
                .as_array()
                .unwrap()
                .is_empty()
        );
        assert!(view["pending_surveys"].as_array().unwrap().is_empty());
        assert!(view["lakes"][0]["surface_elevation_m"].is_f64());
        assert!(view["cities"][0]["population"].as_u64().unwrap() > 0);
        assert!(view["sites"][0]["x_m"].is_u64());
        assert_eq!(view["facilities"][0]["id"], 1);
        assert_eq!(view["facilities"][0]["site_id"], 2);
        assert_eq!(view["sites"][1]["kind"], "PilotPlant");
        let mut keys = Vec::new();
        all_keys(&view, &mut keys);
        for forbidden in [
            "truth",
            "deposits",
            "stock",
            "initial_stock",
            "ore",
            "water",
            "sample",
            "samples",
            "depth_mm",
            "grade_ppm",
            "resource_mass_grams",
            "ledger",
            "save_json",
            "region",
        ] {
            assert!(
                !keys.iter().any(|key| key == forbidden),
                "leaked {forbidden}"
            );
        }
        assert_eq!(
            original,
            state.save_json().unwrap(),
            "reading maps never changes state"
        );
    }

    #[test]
    fn lake_click_debits_now_and_publishes_only_at_two_day_deadline() {
        let mut state = WorldState::generate(42).unwrap();
        let before = state.region.truth().lakes()[0].stock.water.0;
        let p = lake_position(&state);
        sample_lake(&mut state);
        assert_eq!(
            state.region.truth().lakes()[0].stock.water.0,
            before - BRINE_SAMPLE_LITERS
        );
        assert_eq!(
            state.region.truth().ledger().water_extracted.0,
            BRINE_SAMPLE_LITERS
        );
        let original_sample = serde_json::to_value(&state.samples[0].sample).unwrap();
        assert!(state.region.knowledge().reports().is_empty());
        assert_eq!(state.view().unwrap()["pending_surveys"][0]["due_day"], 2);
        state.advance_days(1).unwrap();
        assert!(state.region.knowledge().reports().is_empty());
        state.advance_days(1).unwrap();
        let report = &state.region.knowledge().reports()[0];
        assert_eq!(report.day, 2);
        assert_eq!(report.area.center, p);
        assert_eq!(report.area.radius_m, 0);
        assert_eq!(
            serde_json::to_value(&state.samples[0].sample).unwrap(),
            original_sample
        );
        assert_eq!(state.samples.len(), 1, "completed samples remain owned");
        let view = state.view().unwrap();
        assert!(view["pending_surveys"].as_array().unwrap().is_empty());
        assert!(
            view["knowledge"]["estimates"]
                .as_array()
                .unwrap()
                .iter()
                .any(|m| m["property"] == "bulk_salt_mg_per_water_liter")
        );
        assert!(
            view["knowledge"]["reports"][0]["summary"]
                .as_str()
                .unwrap()
                .starts_with(crate::translation::lead("RUST_WORLD_SURVEY_WATER_SUMMARY"))
        );
        assert!(state.region.conservation_audit().unwrap().is_balanced());
        state.validate_samples().unwrap();
    }

    #[test]
    fn ore_click_is_local_and_reports_only_sample_grade() {
        let mut state = WorldState::generate(42).unwrap();
        let deposit = state.region.truth().deposits()[0].clone();
        let p = deposit.position;
        state
            .request_survey(i64::from(p.x_m) + 126, i64::from(p.z_m))
            .unwrap();
        assert!(matches!(
            state.samples[0].data().unwrap().target,
            SurveyTarget::Surface(_)
        ));
        state
            .request_survey(i64::from(p.x_m) + 100, i64::from(p.z_m))
            .unwrap();
        assert_eq!(
            state.region.truth().deposits()[0].remaining().unwrap().0,
            deposit.remaining().unwrap().0 - ORE_SAMPLE_GRAMS
        );
        state.advance_days(2).unwrap();
        let report = &state.region.knowledge().reports()[1];
        assert_eq!(
            report.area.center,
            Position {
                x_m: p.x_m + 100,
                z_m: p.z_m
            },
            "coverage is the selected ore point"
        );
        assert_eq!(report.area.radius_m, 0);
        assert!(
            report
                .measurements
                .iter()
                .all(|m| matches!(m.property, Property::MassFractionPpm(_)))
        );
        assert!(state.region.conservation_audit().unwrap().is_balanced());
        state.validate_samples().unwrap();
    }

    #[test]
    fn arbitrary_surface_surveys_keep_private_samples_and_restore_their_ownership() {
        let mut state = WorldState::generate(42).unwrap();
        let at = Position {
            x_m: 1000,
            z_m: 1000,
        };
        assert!(matches!(
            state.region.surface_target(at).unwrap(),
            SurveyTarget::Surface(_)
        ));
        state
            .request_survey(i64::from(at.x_m), i64::from(at.z_m))
            .unwrap();
        assert!(state.last_sample_ore().unwrap().is_none());
        assert!(
            state.view().unwrap()["knowledge"]["reports"]
                .as_array()
                .unwrap()
                .is_empty()
        );
        assert_eq!(
            state.view().unwrap()["pending_surveys"][0]["sample_kind"],
            "surface"
        );
        let saved = state.save_json().unwrap();
        let mut restored = WorldState::load_json(&saved).unwrap();
        assert_eq!(restored.save_json().unwrap(), saved);
        let mut lost: Value = serde_json::from_str(&saved).unwrap();
        lost["samples"] = json!([]);
        assert!(
            WorldState::load_json(&lost.to_string()).is_err(),
            "background aliquots cannot disappear on restore"
        );
        state.advance_days(2).unwrap();
        restored.advance_days(2).unwrap();
        assert_eq!(state.save_json().unwrap(), restored.save_json().unwrap());
        let view = state.view().unwrap();
        let report = &view["knowledge"]["reports"][0];
        let summary = report["summary"].as_str().unwrap();
        assert!(summary.starts_with(crate::translation::lead("RUST_WORLD_SURVEY_GROUND_SUMMARY")));
        for piece in crate::translation::segments("RUST_WORLD_SURVEY_GROUND_SUMMARY") {
            assert!(summary.contains(piece));
        }
        assert!(
            report["measurements"]
                .as_array()
                .unwrap()
                .iter()
                .all(|m| m["absolute_uncertainty"].as_u64().unwrap() > 0)
        );
        assert!(state.region.conservation_audit().unwrap().is_balanced());
    }

    #[test]
    fn a_sample_near_the_coal_reports_its_signs_without_saving_them() {
        let mut state = WorldState::generate(8141).unwrap();
        // 600 m east of the coal deposit, on the ground.
        state.request_survey(14_100, 30_750).unwrap();
        state.advance_days(2).unwrap();
        let view = state.view().unwrap();
        let signs = view["knowledge"]["reports"][0]["signs"].as_array().unwrap();
        let first = &signs[0];
        assert_eq!(first["level"], "outcrop");
        assert_eq!(first["bearing"], 6);
        assert_eq!(first["outcrop"], json!({"x_m":13_500,"z_m":30_750}));
        let text = first["text"].as_str().unwrap();
        for piece in crate::translation::segments("RUST_WORLD_SIGN_OUTCROP") {
            assert!(text.contains(piece));
        }
        assert!(text.contains(crate::translation::source("RUST_WORLD_MINERAL_COAL")));
        assert!(!state.save_json().unwrap().contains("signs"));
        let forest = forest_shares(&state.region).unwrap();
        assert_eq!(forest.len(), 161 * 161);
        assert!(forest.iter().any(|&v| v > 0) && forest.contains(&0));
        assert!(forest.iter().all(|&v| v <= 100));
    }

    #[test]
    fn pending_and_completed_samples_roundtrip_and_resume_deterministically() {
        let mut state = WorldState::generate(i64::MIN).unwrap();
        sample_lake(&mut state);
        state.advance_days(1).unwrap();
        sample_lake(&mut state);
        let json = state.save_json().unwrap();
        let mut restored = WorldState::load_json(&json).unwrap();
        assert_eq!(restored.save_json().unwrap(), json);
        state.advance_days(1).unwrap();
        restored.advance_days(1).unwrap();
        assert_eq!(restored.save_json().unwrap(), state.save_json().unwrap());
        let mut restored = WorldState::load_json(&restored.save_json().unwrap()).unwrap();
        state.advance_days(100).unwrap();
        restored.advance_days(100).unwrap();
        assert_eq!(restored.save_json().unwrap(), state.save_json().unwrap());
        assert_eq!(state.view().unwrap()["seed"], i64::MIN);
        assert_eq!(state.region.knowledge().reports().len(), 2);
        let view = state.view().unwrap();
        assert_eq!(view["knowledge"]["estimates"][0]["report_id"], 2);
        assert_eq!(state.samples.len(), 2);
    }

    #[test]
    fn invalid_pending_metadata_samples_and_reports_are_rejected() {
        let mut state = WorldState::generate(42).unwrap();
        sample_lake(&mut state);
        let saved: Value = serde_json::from_str(&state.save_json().unwrap()).unwrap();
        let bad_values = [
            ("/version", json!(99)),
            ("/samples/0/id", json!(2)),
            ("/samples/0/requested_day", json!(1)),
            ("/samples/0/due_day", json!(3)),
            ("/samples/0/completed", json!(true)),
            ("/samples/0/requested_position/x_m", json!(40_001)),
            ("/samples/0/sample/position/x_m", json!(0)),
            ("/samples/0/sample/day", json!(1)),
            ("/samples/0/sample/water/water", json!(11)),
            ("/samples/0/sample/ore", json!({"C":1000})),
            ("/samples/0/sample/target", json!({"Lake":999})),
            ("/samples/0/sample/water/salts", json!({"C":1})),
            ("/samples/0/sample/water/salts", json!({"NaCl":0})),
        ];
        for (path, replacement) in bad_values {
            let mut invalid = saved.clone();
            *invalid.pointer_mut(path).unwrap() = replacement;
            assert!(
                WorldState::load_json(&invalid.to_string()).is_err(),
                "accepted {path}"
            );
        }
        for path in ["/samples/0/sample", "/samples/0/sample/water", "/samples/0"] {
            let mut invalid = saved.clone();
            invalid.pointer_mut(path).unwrap()["unexpected"] = json!(true);
            assert!(
                WorldState::load_json(&invalid.to_string()).is_err(),
                "accepted unknown {path}"
            );
        }
        let mut invalid = saved.clone();
        invalid["samples"] = json!([]);
        assert!(
            WorldState::load_json(&invalid.to_string()).is_err(),
            "lost extracted sample"
        );
        state.advance_days(2).unwrap();
        let mut invalid: Value = serde_json::from_str(&state.save_json().unwrap()).unwrap();
        invalid["region"]["region"]["knowledge"]["reports"][0]["measurements"][0]["estimate"]["value"] =
            json!(123);
        assert!(
            WorldState::load_json(&invalid.to_string()).is_err(),
            "report must match held sample"
        );
        assert_eq!(
            state.region.knowledge().reports().len(),
            1,
            "load rejection cannot mutate live state"
        );
    }

    #[test]
    fn invalid_coordinates_days_limits_and_overflow_leave_state_unchanged() {
        let mut state = WorldState::generate(42).unwrap();
        let original = state.save_json().unwrap();
        for (x, z) in [(-1, 0), (0, -1), (40_001, 0), (0, i64::MAX), (i64::MIN, 0)] {
            assert!(state.request_survey(x, z).is_err());
        }
        for days in [-1, MAX_ADVANCE_DAYS + 1, i64::MAX] {
            assert!(state.advance_days(days).is_err());
        }
        assert_eq!(state.save_json().unwrap(), original);
        for _ in 0..MAX_PENDING {
            sample_lake(&mut state);
        }
        let full = state.save_json().unwrap();
        let p = lake_position(&state);
        assert!(
            state
                .request_survey(i64::from(p.x_m), i64::from(p.z_m))
                .is_err()
        );
        assert_eq!(state.save_json().unwrap(), full);
        state.advance_days(2).unwrap();
        sample_lake(&mut state);
        state.validate_samples().unwrap();
        assert!(WorldState::load_json(&" ".repeat(MAX_SAVE_BYTES + 1)).is_err());
        assert!(check_godot_numbers(&json!({"nested":[u64::MAX]})).is_err());
    }
    #[test]
    fn integrated_survey_owns_samples_outside_the_single_lake_and_replays() {
        use chemifacta_economy::{Economy, regional::RegionalIndustry};
        let mut state = WorldState::generate(8141).unwrap();
        let lake = state.region.truth().lakes()[0].clone();
        let position = state
            .region
            .truth()
            .terrain()
            .position(lake.minimum)
            .unwrap();
        let mut runtime = RegionalIndustry::new(&mut state.region).unwrap();
        let node = runtime.environment().lake_node().unwrap();
        let before = runtime.environment().water_nodes()[&node]
            .stock
            .water_mass()
            .0;
        state
            .request_survey_with(
                i64::from(position.x_m),
                i64::from(position.z_m),
                true,
                |region, position, liters| {
                    let parcel = runtime
                        .extract_surface_water(region, position, liters)
                        .map_err(|e| e.to_string())?;
                    region
                        .surface_water_sample(position, parcel)
                        .map_err(reason)
                },
            )
            .unwrap();
        assert_eq!(
            before
                - runtime.environment().water_nodes()[&node]
                    .stock
                    .water_mass()
                    .0,
            10_000_000_000
        );
        let deposit = state.region.truth().deposits()[0].position;
        state
            .request_survey_with(
                i64::from(deposit.x_m),
                i64::from(deposit.z_m),
                true,
                |_, _, _| unreachable!(),
            )
            .unwrap();
        runtime
            .record_ore_survey(&state.last_sample_ore().unwrap().unwrap())
            .unwrap();
        runtime.validate(&state.region).unwrap();
        let mut economy = Economy::new(123).unwrap();
        for _ in 0..2 {
            runtime
                .advance_day(&mut state.region, &mut economy)
                .unwrap();
            state.publish_surveys().unwrap();
        }
        let report = &state.region.knowledge().reports()[0];
        assert!(
            report
                .measurements
                .iter()
                .any(|m| m.property == Property::MassFractionPpm(Substance::NaCl)
                    && m.estimate.value > 0)
        );
        assert!(
            report
                .measurements
                .iter()
                .any(|m| m.property == Property::BulkSaltMgPerWaterLiter)
        );
        assert!(runtime.conservation_audit(&state.region).unwrap().balanced);
        state.validate_samples().unwrap();
        let restored = WorldState::load_json(&state.save_json().unwrap()).unwrap();
        let resumed =
            RegionalIndustry::load_json(&runtime.save_json().unwrap(), &restored.region).unwrap();
        assert_eq!(resumed, runtime);
        assert_eq!(restored.view().unwrap(), state.view().unwrap());
        let mut corrupt: Value = serde_json::from_str(&state.save_json().unwrap()).unwrap();
        corrupt["industrial_ore"] =
            serde_json::to_value(state.last_sample_ore().unwrap().unwrap()).unwrap();
        assert!(WorldState::load_json(&serde_json::to_string(&corrupt).unwrap()).is_err());
    }
    #[test]
    fn component_assay_cannot_turn_absent_nacl_into_a_source() {
        let sample = serde_json::from_value(
            serde_json::to_value(SampleData {
                target: SurveyTarget::Lake(chemifacta_world::LakeId(1)),
                position: Position { x_m: 1, z_m: 1 },
                day: 0,
                ore: None,
                water: Some(SampleWater {
                    water: WaterLiters(10),
                    salts: MassInventory::new([(Substance::MgCl2, Grams(1000))]).unwrap(),
                }),
                surface: None,
            })
            .unwrap(),
        )
        .unwrap();
        let held = HeldSample {
            id: SurveyId(1),
            requested_position: Position { x_m: 1, z_m: 1 },
            requested_day: 0,
            due_day: 2,
            completed: false,
            component_assay: true,
            analysis_days: SURVEY_DAYS,
            sample,
            transferred: false,
            shipment: None,
            received_day: None,
            solutes: None,
        };
        let report = held.report().unwrap();
        let measured = report
            .measurements
            .iter()
            .find(|m| m.property == Property::MassFractionPpm(Substance::NaCl))
            .unwrap();
        assert_eq!(measured.estimate.value, 0);
        assert!(measured.estimate.absolute_uncertainty > 0);
    }
}
