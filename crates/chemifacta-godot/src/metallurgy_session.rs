//! MET1b-1 orchestration boundary: the metallurgy bench (crucible furnace,
//! laboratory retort, gravimetric iron assay). Returns numbers and codes
//! only, and for every operation the time it needs (for the RT1 research
//! time model). No panel uses it yet (MET1c). The complete laboratory record
//! stays in this backend archive and is replay-validated on restore; lot
//! compositions and model results are never returned.
use chemifacta_lab::{
    ExperimentRecord, Lab, Operation, Selection,
    metallurgy::{self as met, FurnaceSettings, operation_seconds},
};
use godot::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct MetallurgyFile {
    serial: u64,
    experiment: Option<ExperimentRecord>,
}

#[derive(GodotClass)]
#[class(base=RefCounted)]
pub(crate) struct MetallurgySession {
    file: MetallurgyFile,
    live_lab: Option<Lab>,
    base: Base<RefCounted>,
}

#[godot_api]
impl IRefCounted for MetallurgySession {
    fn init(base: Base<RefCounted>) -> Self {
        Self {
            file: MetallurgyFile::default(),
            live_lab: None,
            base,
        }
    }
}

fn reason(error: impl std::fmt::Display) -> String {
    error.to_string()
}

/// Containers on the bench: IDs and kinds only (no amounts or compositions;
/// the player weighs).
fn public_state(lab: Option<&Lab>) -> Value {
    let Some(lab) = lab else {
        return json!({"ok": true, "bench": null});
    };
    let state = lab.state();
    let lots: Vec<Value> = state
        .lots
        .iter()
        .map(|(id, lot)| json!({"id": id, "material": lot.material}))
        .collect();
    let vessels: Vec<Value> = state
        .vessels
        .iter()
        .map(|(id, v)| json!({"id": id, "kind": v.spec.kind, "empty": v.inventory.is_empty()}))
        .collect();
    json!({"ok": true, "bench": {"elapsed_s": state.elapsed_s, "lots": lots, "vessels": vessels}})
}

impl MetallurgySession {
    fn fresh_bench(&mut self) -> Result<(), String> {
        let serial = self
            .file
            .serial
            .checked_add(1)
            .ok_or("experiment ID overflow")?;
        let lab = met::metallurgy_lab(serial).map_err(reason)?;
        self.file.serial = serial;
        self.file.experiment = Some(lab.record());
        self.live_lab = Some(lab);
        Ok(())
    }

    fn step(&mut self, op: Operation) -> Result<Value, String> {
        if self.live_lab.is_none() {
            self.fresh_bench()?;
        }
        let lab = self.live_lab.as_mut().ok_or("no active laboratory")?;
        let seconds = operation_seconds(&op);
        let result = lab.execute(op).map_err(reason)?;
        self.file.experiment = Some(lab.record());
        let view = result.player_view();
        let measurements: Vec<Value> = view
            .measurements
            .iter()
            .map(|m| {
                json!({"container": m.vessel, "instrument": m.instrument, "value": m.value,
                    "unit": m.unit, "standard_uncertainty": m.standard_uncertainty,
                    "maximum_error": m.maximum_error, "resolution": m.resolution})
            })
            .collect();
        let mut out = public_state(self.live_lab.as_ref());
        out["seconds"] = json!(seconds);
        out["measurements"] = json!(measurements);
        out["notices"] = json!(view.notices);
        out["observations"] = json!(view.observations);
        Ok(out)
    }
}

#[godot_api]
impl MetallurgySession {
    #[func]
    fn get_state(&self) -> VarDictionary {
        dictionary(public_state(self.live_lab.as_ref()))
    }

    /// Start a fresh standard bench (a new experiment record).
    #[func]
    fn new_bench(&mut self) -> VarDictionary {
        response(
            self.fresh_bench()
                .map(|()| public_state(self.live_lab.as_ref())),
        )
    }

    /// Time an operation needs, s, without running it (operation as JSON).
    #[func]
    fn operation_seconds(&self, operation: GString) -> VarDictionary {
        response((|| {
            let op: Operation = serde_json::from_str(&operation.to_string()).map_err(reason)?;
            Ok(json!({"ok": true, "seconds": operation_seconds(&op)}))
        })())
    }

    #[func]
    fn sample(&mut self, from: GString, to: GString, grams: f64) -> VarDictionary {
        response(self.step(Operation::SampleLot {
            from: from.to_string(),
            to: to.to_string(),
            mass_kg: grams * 1e-3,
        }))
    }

    /// MET1b-2: put a completed survey land sample (`survey_id` of `world`)
    /// on the bench in the empty container `to`. Returns the bench ids and
    /// times only, never the sample's composition.
    #[func]
    fn receive_survey_sample(
        &mut self,
        mut world: Gd<crate::world_session::WorldSession>,
        survey_id: i64,
        to: GString,
    ) -> VarDictionary {
        response((|| {
            let id = u64::try_from(survey_id).map_err(reason)?;
            let lot = world.bind().sample_lot(id)?;
            let out = self.step(Operation::ReceiveLot {
                to: to.to_string(),
                lot,
            })?;
            world.bind_mut().mark_sample_transferred(id)?;
            Ok(out)
        })())
    }

    /// Crucible furnace on the standard containers (settings as JSON).
    #[func]
    fn fire_crucible(&mut self, settings: GString) -> VarDictionary {
        response((|| {
            let settings: FurnaceSettings =
                serde_json::from_str(&settings.to_string()).map_err(reason)?;
            let packed = settings.atmosphere == met::FurnaceAtmosphere::Charcoal;
            self.step(Operation::FireCrucible {
                charge: met::CHARGE.into(),
                pack: packed.then(|| met::PACK.into()),
                product: met::PRODUCT.into(),
                pack_residue: packed.then(|| met::PACK_RESIDUE.into()),
                settings,
            })
        })())
    }

    /// Laboratory retort on the standard containers (program as JSON).
    #[func]
    fn carbonize(&mut self, settings: GString) -> VarDictionary {
        response((|| {
            let settings = serde_json::from_str(&settings.to_string()).map_err(reason)?;
            self.step(Operation::CarbonizeInRetort {
                charge: met::RETORT_CHARGE.into(),
                coke: met::COKE.into(),
                tar: met::TAR.into(),
                liquor: met::LIQUOR.into(),
                gas: met::GAS.into(),
                settings,
            })
        })())
    }

    #[func]
    fn digest(&mut self, acid_ml: f64, minutes: f64) -> VarDictionary {
        response(self.step(Operation::DigestInAcid {
            sample: met::ASSAY_SAMPLE.into(),
            acid: met::ACID.into(),
            beaker: met::BEAKER.into(),
            acid_m3: acid_ml * 1e-6,
            seconds: minutes * 60.0,
        }))
    }

    #[func]
    fn filter(&mut self, from: GString, filtrate: GString, paper: GString) -> VarDictionary {
        response(self.step(Operation::Filter {
            from: from.to_string(),
            filtrate: filtrate.to_string(),
            paper: paper.to_string(),
        }))
    }

    /// Pour aqueous ammonia from its stock into a vessel.
    #[func]
    fn add_ammonia(&mut self, to: GString, ml: f64) -> VarDictionary {
        response(self.step(Operation::Transfer {
            from: met::AMMONIA.into(),
            to: to.to_string(),
            fraction: ml * 1e-6 / met::AMMONIA_STOCK_M3,
            selection: Selection::Liquid,
        }))
    }

    #[func]
    fn ignite(&mut self, paper: GString, temperature_c: f64, minutes: f64) -> VarDictionary {
        response(self.step(Operation::IgnitePrecipitate {
            paper: paper.to_string(),
            crucible: met::CRUCIBLE.into(),
            temperature_k: temperature_c + 273.15,
            seconds: minutes * 60.0,
        }))
    }

    #[func]
    fn weigh(&mut self, vessel: GString, tare_g: f64) -> VarDictionary {
        response(self.step(Operation::Measure {
            vessel: vessel.to_string(),
            instrument: met::BALANCE.into(),
            tare_kg: tare_g * 1e-3,
        }))
    }

    #[func]
    fn measure_ph(&mut self, vessel: GString) -> VarDictionary {
        response(self.step(Operation::Measure {
            vessel: vessel.to_string(),
            instrument: met::PH_METER.into(),
            tare_kg: 0.0,
        }))
    }

    /// Iron mass fraction from the player's own weighings.
    #[func]
    fn calculate_iron(&mut self, residue_g: f64, sample_g: f64) -> VarDictionary {
        response(self.step(Operation::CalculateIronFraction {
            balance: met::BALANCE.into(),
            residue_kg: residue_g * 1e-3,
            sample_kg: sample_g * 1e-3,
        }))
    }

    #[func]
    fn export_json(&self) -> GString {
        GString::from(&serde_json::to_string(&self.file).unwrap_or_default())
    }

    #[func]
    fn restore_json(&mut self, input: GString) -> VarDictionary {
        response((|| {
            let input = input.to_string();
            if input.len() > 8 * 1024 * 1024 {
                return Err("metallurgy archive too large".into());
            }
            let file: MetallurgyFile = serde_json::from_str(&input).map_err(reason)?;
            if file.serial > i64::MAX as u64 {
                return Err("invalid metallurgy archive".into());
            }
            self.live_lab = file
                .experiment
                .as_ref()
                .map(Lab::replay)
                .transpose()
                .map_err(reason)?;
            self.file = file;
            Ok(public_state(self.live_lab.as_ref()))
        })())
    }
}

fn response(value: Result<Value, String>) -> VarDictionary {
    match value {
        Ok(value) => dictionary(value),
        Err(error) => {
            godot_warn!("MET1b-1 diagnostic: {error}");
            dictionary(json!({"ok": false, "error": {"kind": "Metallurgy",
                "message": crate::translation::source("RUST_COMMON_ERROR_INPUT")}}))
        }
    }
}

fn dictionary(value: Value) -> VarDictionary {
    crate::lab_session::dictionary(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn public_state_holds_no_lot_composition_and_reports_time() {
        let mut lab = met::metallurgy_lab(1).unwrap();
        lab.execute(Operation::SampleLot {
            from: met::ORE.into(),
            to: met::ASSAY_SAMPLE.into(),
            mass_kg: 0.0005,
        })
        .unwrap();
        let state = public_state(Some(&lab)).to_string();
        for secret in ["Hematite", "Quartz", "mol", "mass_fractions", "Carbon"] {
            assert!(!state.contains(secret), "{secret}");
        }
        let file = MetallurgyFile {
            serial: 1,
            experiment: Some(lab.record()),
        };
        let text = serde_json::to_string(&file).unwrap();
        let back: MetallurgyFile = serde_json::from_str(&text).unwrap();
        assert!(Lab::replay(back.experiment.as_ref().unwrap()).is_ok());
        let op = Operation::DigestInAcid {
            sample: met::ASSAY_SAMPLE.into(),
            acid: met::ACID.into(),
            beaker: met::BEAKER.into(),
            acid_m3: 1e-5,
            seconds: 1800.0,
        };
        let json = serde_json::to_string(&op).unwrap();
        let parsed: Operation = serde_json::from_str(&json).unwrap();
        assert_eq!(operation_seconds(&parsed), Some(1800.0));
    }
}
