//! R3c (docs/core/R3c.md, docs/design/r3-preheater.md): the ammonia-route
//! works' actual limestone per t of product, read on every production day
//! with the recovery readout (same rule: committed output only, never a
//! quote or a waiting day) and imported into the research notebook as
//! 「工場の実績（石灰石）」 with it. A prediction basis for the works'
//! estimates, never pilot evidence of a claim.
use super::*;
use chemifacta_lab::{Calibration, Measurement, Unit};
use chemifacta_research::preheater::FACTORY_LIMESTONE;

/// The works' limestone weigher [暫定, a game instrument as R1's recovery
/// readout]: kg CaCO3 per t of product, read to 0.1 kg/t, calibrated,
/// rectangular quantization uncertainty, no random error.
const RESOLUTION: f64 = 0.1;

/// One actual production day of an ammonia-route works.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct FactoryLimestoneMeasurement {
    factory_id: u64,
    day: u64,
    #[serde(default = "home_region", skip_serializing_if = "is_home_region")]
    region: u32,
    conditions: RecoveryConditions,
    limestone: Measurement,
}

impl FactoryLimestoneMeasurement {
    /// The day's readout: the limestone the works charged over the product
    /// it made (in the steady day model, the works' kg per t).
    pub(crate) fn read(
        factory_id: u64,
        day: u64,
        region: u32,
        conditions: RecoveryConditions,
        kg_per_t: f64,
    ) -> Result<Self, String> {
        let mut m = Self {
            factory_id,
            day,
            region,
            conditions,
            limestone: Measurement {
                vessel: String::new(),
                instrument: FACTORY_LIMESTONE.into(),
                time_s: 86_400.0,
                value: (kg_per_t / RESOLUTION).round() * RESOLUTION,
                unit: Unit::KilogramPerTonne,
                resolution: RESOLUTION,
                standard_uncertainty: RESOLUTION / 12.0_f64.sqrt(),
                maximum_error: RESOLUTION / 2.0,
                calibration: Calibration::Calibrated,
            },
        };
        m.limestone.vessel = m.aliquot();
        m.validate(day + 1)?;
        Ok(m)
    }
    pub(crate) fn region(&self) -> u32 {
        self.region
    }
    pub(crate) fn factory_id(&self) -> u64 {
        self.factory_id
    }
    fn aliquot(&self) -> String {
        if self.region == HOME_REGION {
            format!("limestone-factory-{}-day-{}", self.factory_id, self.day)
        } else {
            format!(
                "region-{}-limestone-factory-{}-day-{}",
                self.region, self.factory_id, self.day
            )
        }
    }
    /// 「実績の石灰石 {:.1} kg/t（第 {} 日〜第 {} 日）」.
    pub(crate) fn view(&self) -> Value {
        json!({"factory_id":self.factory_id,"region":self.region,"start_day":self.day,"end_day":self.day,
            "limestone_kg_per_t":self.limestone.value,"maximum_error":self.limestone.maximum_error,
            "display":crate::translation::format_source("RUST_ECONOMY_LIMESTONE_HISTORY", &[("{:.1}", format!("{:.1}", self.limestone.value)), ("{}", format!("{}", self.day)), ("{}", format!("{}", self.day))])})
    }
    fn validate(&self, current_day: u64) -> Result<(), String> {
        self.conditions.validate().map_err(err)?;
        let m = &self.limestone;
        if self.factory_id == 0
            || self.region == 0
            || self.day == 0
            || self.day >= current_day
            || m.vessel != self.aliquot()
            || m.instrument != FACTORY_LIMESTONE
            || m.time_s != 86_400.0
            || m.unit != Unit::KilogramPerTonne
            || !m.value.is_finite()
            || m.value <= 0.0
            || m.resolution != RESOLUTION
            || m.maximum_error != RESOLUTION / 2.0
            || m.standard_uncertainty != RESOLUTION / 12.0_f64.sqrt()
            || m.calibration != Calibration::Calibrated
        {
            return Err(crate::translation::source("RUST_COMMON_ERROR_INPUT").into());
        }
        Ok(())
    }
}

/// R3c: `region`'s works' limestone readouts on the regional view (as the
/// recovery readouts): every day's 「実績の石灰石」 and each works' latest.
pub(crate) fn add_history(view: &mut Value, history: &[FactoryLimestoneMeasurement], region: u32) {
    let history: Vec<_> = history.iter().filter(|h| h.region == region).collect();
    for row in view["factories"].as_array_mut().into_iter().flatten() {
        let actual = history
            .iter()
            .rev()
            .find(|h| row["id"].as_u64() == Some(h.factory_id));
        row["actual_limestone"] = actual.map_or(Value::Null, |h| h.view());
    }
    view["limestone_history"] = json!(history.iter().map(|h| h.view()).collect::<Vec<_>>());
}

pub(crate) fn validate_history(
    history: &[FactoryLimestoneMeasurement],
    current_day: u64,
) -> Result<(), String> {
    let mut previous = None;
    for m in history {
        m.validate(current_day)?;
        let key = (m.day, m.region, m.factory_id);
        if previous.is_some_and(|old| old >= key) {
            return Err(crate::translation::source("RUST_COMMON_ERROR_INPUT").into());
        }
        previous = Some(key);
    }
    Ok(())
}

/// Import the works' readouts not yet in `notebook` (by aliquot); a readout
/// whose record disagrees with it is refused. All or nothing.
pub(crate) fn import_limestone_measurements(
    history: &[FactoryLimestoneMeasurement],
    notebook: &mut Notebook,
) -> Result<Vec<RecordId>, String> {
    let mut note = notebook.clone();
    let mut records = Vec::new();
    for m in history {
        let aliquot = m.aliquot();
        if let Some(existing) = note.records().find(|r| r.metadata.aliquot == aliquot) {
            if note.limestone_factory_conditions(existing.metadata.id) != Some(&m.conditions)
                || existing.metadata.date.day != m.day
                || !existing
                    .steps
                    .iter()
                    .flat_map(|s| &s.report.measurements)
                    .any(|r| r == &m.limestone)
            {
                return Err(crate::translation::source("RUST_COMMON_ERROR_INPUT").into());
            }
            continue;
        }
        let id = RecordId(
            note.records()
                .map(|r| r.metadata.id.0)
                .max()
                .unwrap_or(0)
                .checked_add(1)
                .ok_or(crate::translation::source("RUST_COMMON_ERROR_INPUT"))?,
        );
        note.insert_limestone_factory(
            m.conditions,
            m.limestone.clone(),
            RecordMetadata {
                id,
                date: GameDateTime {
                    day: m.day,
                    second_of_day: 0,
                },
                purpose: crate::translation::saved::RECOVERY_PURPOSE.into(),
                method: crate::translation::saved::RECOVERY_PURPOSE.into(),
                aliquot,
                conditions: Default::default(),
                notes: String::new(),
            },
        )
        .map_err(err)?;
        records.push(id);
    }
    *notebook = note;
    Ok(records)
}
