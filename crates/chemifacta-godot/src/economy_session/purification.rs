//! PROC5c: brine purification condition parsing and actual daily ledger usage.
use super::*;
use chemifacta_core::brine_purification::{PurificationMethod, PurificationSettings};
use chemifacta_economy::regional::Factory;
use chemifacta_process::soda::PurificationMetrics;

/// Actual purification reagents consumed and sludge emitted on one committed
/// production day of an ammonia-route factory (`produced_days > 0`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct FactoryPurificationUsage {
    pub(crate) factory_id: u64,
    pub(crate) day: u64,
    #[serde(default = "home_region", skip_serializing_if = "is_home_region")]
    pub(crate) region: u32,
    pub(crate) lime_kg_per_day: f64,
    pub(crate) soda_recycled_kg_per_day: f64,
    pub(crate) sludge_kg_per_day: f64,
}

impl FactoryPurificationUsage {
    pub(crate) fn view(&self) -> Value {
        json!({
            "factory_id": self.factory_id,
            "region": self.region,
            "day": self.day,
            "lime_kg_per_day": self.lime_kg_per_day,
            "soda_recycled_kg_per_day": self.soda_recycled_kg_per_day,
            "sludge_kg_per_day": self.sludge_kg_per_day,
        })
    }

    fn validate(&self, current_day: u64) -> Result<(), String> {
        let valid_mass = |v: f64| v.is_finite() && v >= 0.0;
        if self.factory_id == 0
            || self.region == 0
            || self.day == 0
            || self.day >= current_day
            || !valid_mass(self.lime_kg_per_day)
            || !valid_mass(self.soda_recycled_kg_per_day)
            || !valid_mass(self.sludge_kg_per_day)
        {
            return Err(crate::translation::source("RUST_COMMON_ERROR_INPUT").into());
        }
        Ok(())
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PurificationInput {
    method: PurificationMethod,
    #[serde(default)]
    lime_stoichiometric_ratio: Option<f64>,
    #[serde(default)]
    soda_stoichiometric_ratio: Option<f64>,
    #[serde(default)]
    settling_time_s: Option<f64>,
    #[serde(default)]
    dissolved_salt: bool,
}

/// Parse player-chosen `PurificationSettings` and `dissolved_salt` choice from
/// confirmation JSON. All omitted fields keep bundled defaults (`dissolved_salt = false`).
pub(crate) fn parse_settings_and_salt(
    input: &str,
) -> Result<(Option<PurificationSettings>, bool), String> {
    let trimmed = input.trim();
    if trimmed.is_empty() || trimmed == "null" {
        return Ok((None, false));
    }
    let parsed: PurificationInput = serde_json::from_str(trimmed).map_err(|e| {
        crate::translation::diagnostic("Purification settings", &e);
        crate::translation::source("RUST_COMMON_ERROR_INPUT").to_string()
    })?;
    let mut settings = PurificationSettings::bundled().map_err(err)?;
    settings.method = parsed.method;
    let check_ratio = |v: f64| v.is_finite() && (1.0..=1.5).contains(&v);
    if let Some(lime) = parsed.lime_stoichiometric_ratio {
        if !check_ratio(lime) {
            return Err(crate::translation::source("RUST_COMMON_ERROR_INPUT").into());
        }
        settings.lime_stoichiometric_ratio = lime;
    }
    if let Some(soda) = parsed.soda_stoichiometric_ratio {
        if !check_ratio(soda) {
            return Err(crate::translation::source("RUST_COMMON_ERROR_INPUT").into());
        }
        settings.soda_stoichiometric_ratio = soda;
    }
    if let Some(time_s) = parsed.settling_time_s {
        if !time_s.is_finite() || !(3600.0..=86400.0).contains(&time_s) {
            return Err(crate::translation::source("RUST_COMMON_ERROR_INPUT").into());
        }
        settings.settling_time_s = time_s;
    }
    settings.validate().map_err(|e| {
        crate::translation::diagnostic("Purification settings", &e);
        crate::translation::source("RUST_COMMON_ERROR_INPUT").to_string()
    })?;
    Ok((Some(settings), parsed.dissolved_salt))
}

/// Parse player-chosen `PurificationSettings` from confirmation JSON. All other
/// fields keep the bundled defaults (`PurificationSettings::bundled()`).
#[cfg(test)]
pub(crate) fn parse_settings(input: &str) -> Result<Option<PurificationSettings>, String> {
    parse_settings_and_salt(input).map(|(settings, _)| settings)
}

pub(crate) fn record_usage(
    day: u64,
    region: u32,
    factory: &Factory,
    metrics: &PurificationMetrics,
) -> Result<FactoryPurificationUsage, String> {
    let t_per_day = factory.product_kg_per_day / 1000.0;
    let sludge_kg_per_day = factory
        .outputs
        .get("purification-sludge")
        .map(|s| s.total().map(|m| m.0 as f64 / 1e9))
        .transpose()
        .map_err(err)?
        .unwrap_or(0.0);
    let record = FactoryPurificationUsage {
        factory_id: factory.id,
        day,
        region,
        lime_kg_per_day: metrics.lime_kg_per_t * t_per_day,
        soda_recycled_kg_per_day: metrics.soda_recycled_kg_per_t * t_per_day,
        sludge_kg_per_day,
    };
    record.validate(day + 1)?;
    Ok(record)
}

pub(crate) fn upsert_usage(
    history: &mut Vec<FactoryPurificationUsage>,
    items: Vec<FactoryPurificationUsage>,
) {
    for item in items {
        if let Some(existing) = history
            .iter_mut()
            .find(|u| u.region == item.region && u.factory_id == item.factory_id)
        {
            *existing = item;
        } else {
            history.push(item);
        }
    }
    history.sort_by_key(|u| (u.region, u.factory_id));
}

pub(crate) fn validate_usage(
    history: &[FactoryPurificationUsage],
    current_day: u64,
) -> Result<(), String> {
    let mut previous = None;
    for item in history {
        item.validate(current_day)?;
        let key = (item.region, item.factory_id);
        if previous.is_some_and(|old| old >= key) {
            return Err(crate::translation::source("RUST_COMMON_ERROR_INPUT").into());
        }
        previous = Some(key);
    }
    Ok(())
}

pub(crate) fn add_actual(view: &mut Value, history: &[FactoryPurificationUsage], region: u32) {
    for row in view["factories"].as_array_mut().into_iter().flatten() {
        let operated = row["has_actual_operation"].as_bool() == Some(true);
        let active = row["purification_active"].as_bool() == Some(true);
        let actual = if operated && active {
            row["id"]
                .as_u64()
                .and_then(|id| {
                    history
                        .iter()
                        .find(|u| u.region == region && u.factory_id == id)
                })
                .map(FactoryPurificationUsage::view)
        } else {
            None
        };
        row["actual_purification"] = actual.unwrap_or(Value::Null);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_settings_accepts_bounds_and_keeps_bundled_defaults() {
        let defaults = PurificationSettings::bundled().unwrap();
        assert_eq!(parse_settings("").unwrap(), None);
        assert_eq!(parse_settings("null").unwrap(), None);

        let custom = parse_settings(
            r#"{"method":"lime_soda","lime_stoichiometric_ratio":1.25,"soda_stoichiometric_ratio":1.15,"settling_time_s":43200}"#,
        )
        .unwrap()
        .unwrap();
        assert_eq!(custom.method, PurificationMethod::LimeSoda);
        assert_eq!(custom.lime_stoichiometric_ratio, 1.25);
        assert_eq!(custom.soda_stoichiometric_ratio, 1.15);
        assert_eq!(custom.settling_time_s, 43200.0);
        assert_eq!(custom.liquid_depth_m, defaults.liquid_depth_m);
        assert_eq!(custom.settling_velocity_m_s, defaults.settling_velocity_m_s);
        assert_eq!(custom.filter_solid_capture, defaults.filter_solid_capture);
        assert_eq!(
            custom.sludge_liquid_fraction,
            defaults.sludge_liquid_fraction
        );
        assert_eq!(
            custom.wash_water_kg_per_kg_dry_solid,
            defaults.wash_water_kg_per_kg_dry_solid
        );

        let bypass = parse_settings(r#"{"method":"bypass"}"#).unwrap().unwrap();
        assert_eq!(bypass.method, PurificationMethod::Bypass);
        assert_eq!(
            bypass.lime_stoichiometric_ratio,
            defaults.lime_stoichiometric_ratio
        );
        assert_eq!(bypass.liquid_depth_m, defaults.liquid_depth_m);

        for bad in [
            r#"{"method":"lime_soda","lime_stoichiometric_ratio":0.99}"#,
            r#"{"method":"lime_soda","lime_stoichiometric_ratio":1.51}"#,
            r#"{"method":"lime_soda","soda_stoichiometric_ratio":0.99}"#,
            r#"{"method":"lime_soda","soda_stoichiometric_ratio":1.51}"#,
            r#"{"method":"lime_soda","settling_time_s":3599}"#,
            r#"{"method":"lime_soda","settling_time_s":86401}"#,
            r#"{"method":"lime_soda","liquid_depth_m":2.0}"#,
        ] {
            assert!(parse_settings(bad).is_err(), "{bad}");
        }

        let (_, default_salt) = parse_settings_and_salt(r#"{"method":"lime_soda"}"#).unwrap();
        assert!(!default_salt);
        let (ds_settings, dissolved_salt) =
            parse_settings_and_salt(r#"{"method":"lime_soda","dissolved_salt":true}"#).unwrap();
        assert!(dissolved_salt);
        assert_eq!(ds_settings.unwrap().method, PurificationMethod::LimeSoda);
    }
}
