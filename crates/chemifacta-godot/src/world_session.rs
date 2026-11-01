//! Regional session boundary. Only explicit cartography and measured knowledge
//! reach the display DTO; the save wrapper privately retains physical samples.
use std::collections::BTreeMap;

use chemifacta_world::{
    AssayProtocol, Cell, Facility, FieldSample, Geology, Grams, MassInventory, Measurement,
    Position, Property, Region, Site, SiteId, SiteKind, Substance, SurfaceObservation, SurveyId,
    SurveyMethod, SurveyReport, SurveyTarget, WaterLiters,
};
use godot::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const SAVE_VERSION: u32 = 1;
const MAX_SAVE_BYTES: usize = 32 * 1024 * 1024;
const SURVEY_DAYS: u64 = 2;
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
}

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
    #[serde(with = "sample_serde")]
    sample: FieldSample,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Save {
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
    fn generate(seed: i64) -> Result<Self, String> {
        let mut region =
            Region::generate(u64::from_le_bytes(seed.to_le_bytes())).map_err(reason)?;
        // Scenario placement of the existing M8/M9 pilot facility. Its position
        // belongs to Region and is saved there; Godot only draws/references it.
        let position = {
            let terrain = region.truth().terrain();
            let lake = region.truth().lakes().first().ok_or("塩湖がありません。")?;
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
                .ok_or("塩湖施設を置ける湖岸がありません。")?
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
        })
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
            "保存できる調査は1024件までです。",
        )?;
        ensure(
            self.samples.iter().filter(|s| !s.completed).count() < MAX_PENDING,
            "同時に進められる調査は16件までです。",
        )?;
        let position = Position {
            x_m: u32::try_from(x_m).map_err(|_| "ここは調査できません。".to_string())?,
            z_m: u32::try_from(z_m).map_err(|_| "ここは調査できません。".to_string())?,
        };
        let truth = self.region.truth();
        let target = self
            .region
            .surface_target(position)
            .map_err(|_| "ここは調査できません。".to_string())?;
        let day = truth.day();
        let due_day = day
            .checked_add(SURVEY_DAYS)
            .ok_or("調査日付が上限を超えます。")?;
        ensure(due_day <= i64::MAX as u64, "調査日付が上限を超えます。")?;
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
            sample,
        };
        held.report()?;
        self.region = region;
        self.samples.push(held);
        Ok(id)
    }

    fn advance_days(&mut self, days: i64) -> Result<(), String> {
        ensure(
            (0..=MAX_ADVANCE_DAYS).contains(&days),
            "日数は0〜3650日の整数で指定してください。",
        )?;
        let end = self.region.truth().day().checked_add(days as u64);
        ensure(
            end.is_some_and(|day| day <= i64::MAX as u64),
            "日付が上限を超えます。",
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

    fn save_json(&self) -> Result<String, String> {
        let region =
            serde_json::from_slice(&self.region.save_json().map_err(reason)?).map_err(reason)?;
        let saved = serde_json::to_string(&Save {
            version: SAVE_VERSION,
            region,
            samples: self.samples.clone(),
            industrial_ore: self.industrial_ore.clone(),
        })
        .map_err(reason)?;
        ensure(
            saved.len() <= MAX_SAVE_BYTES,
            "地域セーブの上限は32 MiBです。",
        )?;
        Ok(saved)
    }

    fn load_json(input: &str) -> Result<Self, String> {
        ensure(
            input.len() <= MAX_SAVE_BYTES,
            "地域セーブの上限は32 MiBです。",
        )?;
        let saved: Save = serde_json::from_str(input).map_err(reason)?;
        ensure(saved.version == SAVE_VERSION, "未対応の地域セーブ版です。")?;
        let region_json = serde_json::to_vec(&saved.region).map_err(reason)?;
        let state = Self {
            region: Region::load_json(&region_json).map_err(reason)?,
            samples: saved.samples,
            industrial_ore: saved.industrial_ore,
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

    pub(crate) fn validate_samples(&self) -> Result<(), String> {
        ensure(
            self.samples.len() <= MAX_SAMPLES,
            "調査記録の件数が上限を超えています。",
        )?;
        ensure(
            self.samples.iter().filter(|s| !s.completed).count() <= MAX_PENDING,
            "保留調査の件数が上限を超えています。",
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
                "試料IDの順序または重複が不正です。",
            )?;
            ensure(
                held.requested_day >= previous_day && held.requested_day <= truth.day(),
                "試料の採取日が不正です。",
            )?;
            previous_day = held.requested_day;
            ensure(
                held.requested_day.checked_add(SURVEY_DAYS) == Some(held.due_day)
                    && held.due_day <= i64::MAX as u64
                    && held.completed == (held.due_day <= truth.day()),
                "調査期日または保留状態が不正です。",
            )?;
            ensure(
                terrain.cell_at(held.requested_position).is_some(),
                "試料の調査座標が範囲外です。",
            )?;
            let data = held.data()?;
            ensure(
                data.day == held.requested_day,
                "試料の採取日が一致しません。",
            )?;
            match (data.target, data.ore, data.water) {
                (SurveyTarget::Deposit(id), Some(sample), None) => {
                    let source = truth
                        .deposits()
                        .iter()
                        .find(|d| d.id == id)
                        .ok_or("試料の鉱石採取元が存在しません。")?;
                    ensure(
                        (data.position == source.position
                            || data.position == held.requested_position)
                            && distance_squared(held.requested_position, source.position)
                                <= u128::from(source.surface_radius_m).pow(2),
                        "鉱石試料の採取位置が一致しません。",
                    )?;
                    ensure(
                        (1..=ORE_SAMPLE_GRAMS).contains(&sample.total().map_err(reason)?.0),
                        "鉱石試料量が不正です。",
                    )?;
                    ensure(
                        sample
                            .components()
                            .keys()
                            .all(|s| source.initial_stock.components().contains_key(s)),
                        "鉱石試料の成分が採取元と一致しません。",
                    )?;
                    tally(&mut ore, &sample)?;
                }
                (SurveyTarget::Lake(id), None, Some(sample)) => {
                    let source = truth
                        .lakes()
                        .iter()
                        .find(|l| l.id == id)
                        .ok_or("試料の鹹水採取元が存在しません。")?;
                    ensure(
                        terrain.position(source.minimum) == Some(data.position)
                            || data.position == held.requested_position,
                        "鹹水試料の採取元位置が不正です。",
                    )?;
                    ensure(
                        sample.water.0 == BRINE_SAMPLE_LITERS,
                        "鹹水試料量が不正です。",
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
                        "鹹水試料の塩類成分が不正です。",
                    )?;
                    water = water
                        .checked_add(sample.water.0)
                        .ok_or("試料水量が上限を超えています。")?;
                    tally(&mut salts, &sample.salts)?;
                }
                (SurveyTarget::Surface(cell), Some(sample), None) => {
                    ensure(
                        terrain.cell_at(held.requested_position) == Some(cell)
                            && data.position == held.requested_position
                            && matches!(data.surface, Some(SurfaceObservation::Ground(_)))
                            && sample.total().map_err(reason)?.0 == ORE_SAMPLE_GRAMS,
                        "試料の種類と内容が一致しません。",
                    )?;
                    tally(&mut surface_solids, &sample)?;
                }
                (SurveyTarget::River(id), None, Some(sample)) => {
                    ensure(
                        truth.rivers().iter().any(|r| r.id == id)
                            && data.position == held.requested_position
                            && data.surface == Some(SurfaceObservation::Water)
                            && sample.water.0 == BRINE_SAMPLE_LITERS,
                        "試料の種類と内容が一致しません。",
                    )?;
                    river_water = river_water
                        .checked_add(sample.water.0)
                        .ok_or("試料水量が上限を超えています。")?;
                    tally(&mut river_salts, &sample.salts)?;
                }
                _ => return Err("試料の種類と内容が一致しません。".into()),
            }
            let expected = held.report()?;
            let actual = reports.iter().find(|r| r.id == held.id);
            if held.completed {
                ensure(
                    actual == Some(&expected),
                    "完了調査報告と保存試料が一致しません。",
                )?;
                completed += 1;
            } else {
                ensure(actual.is_none(), "未完了調査の報告が先に公開されています。")?;
            }
        }
        ensure(
            completed == reports.len(),
            "保存試料のない調査報告があります。",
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
            "保持試料と採取済み在庫台帳が一致しません。",
        )?;
        Ok(())
    }

    fn view(&self) -> Result<Value, String> {
        let truth = self.region.truth();
        let terrain = truth.terrain();
        let lakes: Vec<_> = truth
            .lakes()
            .iter()
            .map(|lake| {
                let position = terrain.position(lake.minimum).ok_or("湖座標が不正です。")?;
                let geometry = terrain
                    .lake_geometry(self.region.lake_water_projection())
                    .map_err(reason)?;
                Ok(json!({"id":lake.id.0,"x_m":position.x_m,"z_m":position.z_m,
                "surface_elevation_m":f64::from(geometry.surface_elevation_mm)/1000.0,
                "surface_area_m2":geometry.surface_area_m2}))
            })
            .collect::<Result<_, String>>()?;
        let rivers: Vec<_> = truth
            .rivers()
            .iter()
            .map(|river| {
                let path: Vec<_> = river
                    .path
                    .iter()
                    .map(|&cell| {
                        let position = terrain.position(cell).ok_or("河道座標が不正です。")?;
                        let elevation = terrain.elevation_mm(cell).ok_or("河道標高が不正です。")?;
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
                "surface":report.surface,"summary":survey_summary(report)}));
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
                "geology_source":"シナリオの初期踏査による公開地表地質図。地下鉱床の所在・量・深さ・品位を示しません。"},
            "lakes":lakes,"rivers":rivers,"cities":cities,"sites":sites,"facilities":facilities,
            "knowledge":{"reports":reports,"estimates":latest.into_values().collect::<Vec<_>>()},
            "pending_surveys":pending,"survey_delay_days":SURVEY_DAYS,"survey_radius_m":SURVEY_RADIUS_M,
            "limitations":[
                "地理・地質・都市需要は創作シナリオの暫定モデルです。",
                "地表地質は初期踏査による公開地図です。地質だけで鉱床の存在を確定しません。",
                "採取命令時に鉱石1000 gまたは溶媒水換算10 Lの鹹水を実在庫から払い出し、試料を保持します。",
                "分析範囲は試料採取点のみ（半径0 m）です。周囲の資源量や深さを示しません。",
                "鉱石質量分率の分解能は1000 ppm、全保持塩類/溶媒水の分解能は100 mg/Lです。",
                "不確かさは量子化幅のみで、地質の不均質性・校正誤差・標本偏りは未対応です。",
                "塩類値は全保持塩類/溶媒水であり、全量が溶存するとは限りません。溶解平衡・析出は未計算です。",
                "同時調査16件、保持試料・調査記録1024件、1回の時間更新3650日、保存/読込32 MiBが上限です。"
            ]
        });
        check_godot_numbers(&view)?;
        Ok(view)
    }
}

fn tally(total: &mut BTreeMap<Substance, Grams>, sample: &MassInventory) -> Result<(), String> {
    for (&substance, &grams) in sample.components() {
        ensure(grams.0 > 0, "試料の成分質量は正数でなければなりません。")?;
        let previous = total.get(&substance).copied().unwrap_or_default();
        total.insert(
            substance,
            Grams(
                previous
                    .0
                    .checked_add(grams.0)
                    .ok_or("試料質量が上限を超えています。")?,
            ),
        );
    }
    Ok(())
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

// This formatter accepts observed knowledge only, never RegionTruth or samples.
fn survey_summary(report: &SurveyReport) -> String {
    let measurement = |property| report.measurements.iter().find(|m| m.property == property);
    match report.surface {
        Some(SurfaceObservation::Ore(mineral)) => {
            let component = mineral.principal_component();
            let Some(m) = measurement(Property::MassFractionPpm(component)) else {
                return String::new();
            };
            let name = match mineral {
                chemifacta_world::Mineral::Limestone => "石灰岩",
                chemifacta_world::Mineral::Coal => "石炭",
                chemifacta_world::Mineral::NativeSulfur => "自然硫黄",
            };
            format!(
                "{name}の鉱石を見つけました。主成分 {} {:.2}%（±{:.2}）。",
                component.formula(),
                m.estimate.value as f64 / 10_000.0,
                m.estimate.absolute_uncertainty as f64 / 10_000.0
            )
        }
        Some(SurfaceObservation::Ground(geology)) => {
            let name = match geology {
                Geology::Evaporite => "蒸発岩",
                Geology::Alluvium => "沖積層",
                Geology::CarbonateHills => "炭酸塩岩",
                Geology::CoalBearingSediments => "夾炭堆積層",
                Geology::Sandstone => "砂岩",
                Geology::Volcanic => "火山岩",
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
            format!("地表は{name}です。主な成分：{components}。")
        }
        Some(SurfaceObservation::Water) => {
            let Some(m) = measurement(Property::DissolvedSaltMgPerWaterLiter) else {
                return String::new();
            };
            format!(
                "水の試料：塩分 {} mg/L（±{}）。",
                m.estimate.value, m.estimate.absolute_uncertainty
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

fn check_godot_numbers(value: &Value) -> Result<(), String> {
    match value {
        Value::Number(n) if n.is_u64() && n.as_i64().is_none() => {
            Err("表示値がGodotの整数範囲を超えています。".into())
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

fn reason(error: impl std::fmt::Display) -> String {
    error.to_string()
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

    #[func]
    fn get_view(&self) -> VarDictionary {
        response(
            self.state
                .as_ref()
                .ok_or_else(no_region)
                .and_then(WorldState::view),
        )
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
    "地域を生成または読み込んでください。".into()
}

impl WorldSession {
    pub(crate) fn public_view(&self) -> Result<Value, String> {
        self.state.as_ref().ok_or_else(no_region)?.view()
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
            .ok_or("施設がまだありません。「施設」の画面で建ててください。")?
            .position;
        let target = truth
            .cities()
            .first()
            .ok_or("この地域には取引できる都市がありません。")?
            .position;
        let nearest = |position: Position| {
            network
                .nodes()
                .values()
                .min_by_key(|n| distance_squared(position, n.position))
                .map(|n| n.id)
                .ok_or("運ぶ道がありません。道路をつないでください。".to_string())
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
                .contains("初期踏査")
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
                .starts_with("水の試料：塩分 ")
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
        assert!(report["summary"].as_str().unwrap().starts_with("地表は"));
        assert!(report["summary"].as_str().unwrap().contains("主な成分："));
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
            sample,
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
