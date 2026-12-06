//! NUC1b.1 boundary of the radiation bench: samples, detectors, counting.
//! Operations come in as JSON (`chemifacta_lab::Operation`), readings and
//! refusal KEYS go out (`measure.not_equipped`, `nuclear.out_of_scope`, ...);
//! the screen's words are NUC1c. No text of any language is made here, no
//! true rate or composition is returned: a reading is its value, its
//! statistical uncertainty and its unit. The record replays on restore.

use chemifacta_lab::{Lab, LabError, Operation, nuclear};
use godot::prelude::*;
use serde_json::{Value, json};

/// The key of a refusal of the radiation bench (`None`: an internal problem).
pub(crate) fn refusal_key(error: &LabError) -> Option<String> {
    match error {
        LabError::Invalid(m) => {
            let key = m.split(':').next()?;
            (key.starts_with("measure.")
                || key.starts_with("nuclear.")
                || key.starts_with("radiochem."))
            .then(|| key.to_string())
        }
        LabError::MissingEquipment(_) => Some("measure.unknown_instrument".into()),
        LabError::MissingVessel(_) => Some("measure.unknown_sample".into()),
        _ => None,
    }
}

fn failure(error: &LabError) -> Value {
    json!({"ok": false, "error": {"kind": "nuclear", "key": refusal_key(error)}})
}

/// Runs one operation given as JSON on the bench.
pub(crate) fn run_operation(lab: &mut Lab, operation: &str) -> Value {
    let op: Operation = match serde_json::from_str(operation) {
        Ok(op) => op,
        Err(_) => {
            return json!({"ok": false, "error": {"kind": "nuclear", "key": "measure.invalid_parameter"}});
        }
    };
    let seconds = nuclear::operation_seconds(&op);
    match lab.execute(op) {
        Ok(r) => json!({
            "ok": true,
            "seconds": seconds,
            "readings": r.measurements.iter().map(|m| json!({
                "instrument": m.instrument,
                "sample": m.vessel,
                "time_s": m.time_s,
                "value": m.value,
                "unit": m.unit,
                "uncertainty": m.standard_uncertainty,
            })).collect::<Vec<_>>(),
        }),
        Err(e) => failure(&e),
    }
}

#[derive(GodotClass)]
#[class(base=RefCounted)]
pub(crate) struct NuclearSession {
    lab: Option<Lab>,
    #[allow(dead_code)]
    base: Base<RefCounted>,
}

#[godot_api]
impl IRefCounted for NuclearSession {
    fn init(base: Base<RefCounted>) -> Self {
        Self { lab: None, base }
    }
}

#[godot_api]
impl NuclearSession {
    /// Opens a fresh radiation bench (no detector set up, no sample).
    #[func]
    fn open_bench(&mut self, seed: i64) -> VarDictionary {
        match nuclear::nuclear_lab(seed as u64) {
            Ok(lab) => {
                self.lab = Some(lab);
                crate::lab_session::dictionary(json!({"ok": true}))
            }
            Err(e) => crate::lab_session::dictionary(failure(&e)),
        }
    }

    /// Time an operation takes, s, without running it (operation as JSON).
    #[func]
    fn operation_seconds(&self, operation: GString) -> VarDictionary {
        let v = match serde_json::from_str::<Operation>(&operation.to_string()) {
            Ok(op) => json!({"ok": true, "seconds": nuclear::operation_seconds(&op)}),
            Err(_) => {
                json!({"ok": false, "error": {"kind": "nuclear", "key": "measure.invalid_parameter"}})
            }
        };
        crate::lab_session::dictionary(v)
    }

    /// Runs one operation (as JSON) and returns readings or a refusal key.
    #[func]
    fn run(&mut self, operation: GString) -> VarDictionary {
        let v = match self.lab.as_mut() {
            Some(lab) => run_operation(lab, &operation.to_string()),
            None => {
                json!({"ok": false, "error": {"kind": "nuclear", "key": "measure.not_equipped"}})
            }
        };
        crate::lab_session::dictionary(v)
    }

    /// The experiment record as JSON, for saving.
    #[func]
    fn export_record(&self) -> GString {
        let text = self
            .lab
            .as_ref()
            .and_then(|l| serde_json::to_string(&l.record()).ok())
            .unwrap_or_default();
        GString::from(text.as_str())
    }

    /// Restores a saved record (replayed and validated).
    #[func]
    fn restore_record(&mut self, record: GString) -> VarDictionary {
        let result = serde_json::from_str(&record.to_string())
            .map_err(|_| ())
            .and_then(|r| Lab::replay(&r).map_err(|_| ()));
        let v = match result {
            Ok(lab) => {
                self.lab = Some(lab);
                json!({"ok": true})
            }
            Err(()) => {
                json!({"ok": false, "error": {"kind": "nuclear", "key": "measure.invalid_parameter"}})
            }
        };
        crate::lab_session::dictionary(v)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chemifacta_core::nuclear::measure::Setup;
    use chemifacta_lab::nuclear::{GEIGER_COUNTER, NuclearStock};

    fn op(o: &Operation) -> String {
        serde_json::to_string(o).unwrap()
    }

    #[test]
    fn refusals_leave_as_keys_and_the_bench_is_unchanged() {
        let mut lab = nuclear::nuclear_lab(7).unwrap();
        let sample = Operation::ReceiveNuclearSample {
            into: "ore".into(),
            stock: NuclearStock::Uranium,
            mol: 1e-5,
            age_years: 1e7,
        };
        assert_eq!(run_operation(&mut lab, &op(&sample))["ok"], true);
        let measure = Operation::MeasureNuclearSample {
            instrument: GEIGER_COUNTER.into(),
            sample: "ore".into(),
            setup: Setup::default(),
            seconds: 60.0,
        };
        let before = lab.state().clone();
        let v = run_operation(&mut lab, &op(&measure));
        assert_eq!(v["error"]["key"], "measure.not_equipped");
        assert_eq!(lab.state(), &before);
        let install = Operation::InstallNuclearDetector {
            instrument: GEIGER_COUNTER.into(),
        };
        assert_eq!(run_operation(&mut lab, &op(&install))["ok"], true);
        let v = run_operation(&mut lab, &op(&measure));
        assert_eq!(v["ok"], true);
        assert_eq!(v["seconds"], 60.0);
        assert_eq!(v["readings"][0]["unit"], "PerSecond");
        assert!(v["readings"][0]["value"].as_f64().unwrap() > 0.0);
        assert!(v.get("true_rate").is_none());
        // Other keys.
        let bad = Operation::ReceiveNuclearSample {
            into: "x".into(),
            stock: NuclearStock::Thorium,
            mol: -1.0,
            age_years: 0.0,
        };
        assert_eq!(
            run_operation(&mut lab, &op(&bad))["error"]["key"],
            "measure.out_of_range"
        );
        assert_eq!(
            run_operation(&mut lab, "{\"nonsense\":1}")["error"]["key"],
            "measure.invalid_parameter"
        );
        let missing = Operation::InstallNuclearDetector {
            instrument: "none".into(),
        };
        assert_eq!(
            run_operation(&mut lab, &op(&missing))["error"]["key"],
            "measure.unknown_instrument"
        );
        // The record replays to the same state.
        let replayed = Lab::replay(&lab.record()).unwrap();
        assert_eq!(replayed.state(), lab.state());
    }

    #[test]
    fn ore_steps_leave_as_keys_and_the_lots_follow() {
        use chemifacta_core::element::ElementTable;
        use chemifacta_core::metallurgy::lot::{Component, Lot, species_molar_mass_formula};
        use chemifacta_core::nuclear::{NuclideTable, ore::OreSeries, radiochem::OreStep};
        let el = ElementTable::builtin().unwrap();
        let t = NuclideTable::builtin().unwrap();
        let mol = |f: &str, kg: f64| kg / species_molar_mass_formula(f, &el).unwrap();
        let chem = |f: &str, kg: f64| Component::Chemical {
            record: format!("test.{f}"),
            formula: f.into(),
            phase: "s".into(),
            mol: mol(f, kg),
        };
        let ore = Lot::new(
            "material.uraninite_ore",
            "test",
            vec![chem("UO2", 1e-6), chem("SiO2", 9e-6)],
        )
        .with_series_nuclides(&t, OreSeries::Uranium, &el)
        .unwrap();
        let mut lab = nuclear::nuclear_lab(11).unwrap();
        let receive = Operation::ReceiveNuclearLot {
            into: "ore".into(),
            lot: Box::new(ore),
        };
        assert_eq!(run_operation(&mut lab, &op(&receive))["ok"], true);
        // The digestion of monazite on a uranium ore: a refusal with its key.
        let wrong = Operation::RunOreStep {
            step: OreStep::DigestMonazite {
                sulfuric_mol: 1.0,
                water_kg: 1.0,
            },
            from: "ore".into(),
            liquid: "a".into(),
            solid: "b".into(),
            gas: "c".into(),
        };
        let before = lab.state().clone();
        let v = run_operation(&mut lab, &op(&wrong));
        assert_eq!(v["error"]["key"], "radiochem.missing_material");
        assert_eq!(lab.state(), &before);
        // The leach runs and takes eight hours.
        let u = mol("UO2", 1e-6);
        let leach = Operation::RunOreStep {
            step: OreStep::LeachUranium {
                sulfuric_mol: 3.0 * u,
                oxidant_mol: 1.2 * u,
                water_kg: 0.0001,
            },
            from: "ore".into(),
            liquid: "liquor".into(),
            solid: "residue".into(),
            gas: "gas".into(),
        };
        let v = run_operation(&mut lab, &op(&leach));
        assert_eq!(v["ok"], true);
        assert_eq!(v["seconds"], 8.0 * 3600.0);
        // A name already taken is a key, not a panic.
        let again = Operation::RunOreStep {
            step: OreStep::DissolveResidue {
                hcl_mol: 1.0,
                water_kg: 1.0,
            },
            from: "residue".into(),
            liquid: "liquor".into(),
            solid: "s".into(),
            gas: "g".into(),
        };
        assert_eq!(
            run_operation(&mut lab, &op(&again))["error"]["key"],
            "measure.sample_exists"
        );
        let replayed = Lab::replay(&lab.record()).unwrap();
        assert_eq!(replayed.state(), lab.state());
    }
}
