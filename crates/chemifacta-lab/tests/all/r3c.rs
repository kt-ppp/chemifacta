//! R3c (docs/core/R3c.md): the mother-liquor pilot measures its total
//! recovery from readings only (R2's pilot formula).
use chemifacta_lab::{
    ammonia_recovery::{
        AbsorberConditions, ContactorDesign, PILOT_RECOVERED_CONCENTRATION, PILOT_TOTAL_RECOVERY,
        RecoveryConditions, TOWER_INLET_CONCENTRATION,
    },
    preheater::*,
    *,
};

fn r2_best(trays: u32) -> RecoveryConditions {
    let packed = Some(ContactorDesign::Packed { height_m: 4.0 });
    RecoveryConditions {
        lime_stage: Default::default(),
        contactor: packed,
        lime_stoichiometric_ratio: 1.0,
        temperature_k: 373.15,
        stages: 0,
        stage_efficiency: 0.65,
        steam_ratio_kg_per_kg_water: 0.3,
        contact_time_s: 1800.0,
        absorber: AbsorberConditions {
            contactor: packed,
            stages: 0,
            ..AbsorberConditions::default()
        },
        preheater_stages: trays,
    }
}

fn reading<'a>(pilot: &'a PreheaterPilotRecord, id: &str) -> &'a Measurement {
    pilot
        .readings()
        .iter()
        .find(|m| m.instrument == id)
        .unwrap_or_else(|| panic!("{id}"))
}

/// The model's recovery of the batch (tests only: never on a screen).
fn model_recovery(pilot: &PreheaterPilotRecord) -> f64 {
    pilot.record().steps[0]
        .result
        .warnings
        .iter()
        .find_map(|w| match w {
            Warning::AmmoniaRecovery(e) => Some(e.recovery_fraction),
            _ => None,
        })
        .unwrap()
}

#[test]
fn the_pilot_measures_its_total_recovery_from_readings() {
    for c in [
        RecoveryConditions {
            preheater_stages: 3,
            ..RecoveryConditions::improved()
        },
        RecoveryConditions {
            preheater_stages: 4,
            ..RecoveryConditions::default()
        },
        r2_best(0),
        r2_best(4),
    ] {
        let pilot = run_preheater_pilot(&c, 100.0, 21).unwrap();
        pilot.validate().unwrap();
        let inlet = reading(&pilot, TOWER_INLET_CONCENTRATION);
        let capture = reading(&pilot, PILOT_RECOVERED_CONCENTRATION);
        let total = reading(&pilot, PILOT_TOTAL_RECOVERY);
        assert_eq!(inlet.unit, Unit::MolPerKilogramWater);
        assert_eq!(total.unit, Unit::Fraction);
        assert_eq!(total.calibration, Calibration::Calibrated);
        // The formula over the readings and the known water: 10 kg of
        // mother-liquor water, the absorber's water ratio of it.
        let initial = &pilot.record().initial;
        let water = |id: &str| {
            initial.vessels[id]
                .inventory
                .iter()
                .filter(|a| a.formula == "H2O" && a.phase == chemifacta_lab::Phase::Liquid)
                .map(|a| a.mol)
                .sum::<f64>()
        };
        let water_ratio = water(chemifacta_lab::preheater::ABSORBER_FREE)
            / water(chemifacta_lab::ammonia_recovery::FLASK);
        assert!(
            (total.value - water_ratio * capture.value / inlet.value).abs() < 1e-12,
            "{c:?}"
        );
        // The model's value lies within the reading's maximum error.
        let truth = model_recovery(&pilot);
        assert!(
            (total.value - truth).abs() <= total.maximum_error,
            "{}: {} vs {truth} (±{})",
            c.preheater_stages,
            total.value,
            total.maximum_error
        );
        // The mother liquor is the works' (6.3877 mol total ammonia per kg).
        assert!((inlet.value - 6.3877).abs() < 0.001, "{}", inlet.value);
        eprintln!(
            "R3c pilot recovery: {:?} trays {}: {:.4} ± {:.5} (model {truth:.4})",
            c.contactor, c.preheater_stages, total.value, total.maximum_error
        );
        // Deterministic.
        assert_eq!(
            run_preheater_pilot(&c, 100.0, 21).unwrap().readings(),
            pilot.readings()
        );
    }
}

/// A pilot run before R3c had no ammonia meter: it replays as it was, and
/// the three R3a readings are the same with or without the meter.
#[test]
fn pilots_without_the_meter_replay_unchanged() {
    let c = RecoveryConditions {
        preheater_stages: 3,
        ..RecoveryConditions::improved()
    };
    let pilot = run_preheater_pilot(&c, 100.0, 5).unwrap();
    let mut old = pilot.record().clone();
    for bench in [&mut old.initial, &mut old.final_state] {
        assert!(
            bench
                .instruments
                .remove("recovery-concentration-meter")
                .is_some()
        );
    }
    let measurements = &mut old.steps[0].result.measurements;
    assert_eq!(measurements.len(), 6);
    measurements.truncate(3);
    let replayed = PreheaterPilotRecord::from_lab(old.clone()).unwrap();
    assert_eq!(replayed.readings(), &pilot.readings()[..3]);
    assert!(
        replayed
            .readings()
            .iter()
            .all(|m| m.instrument != PILOT_TOTAL_RECOVERY)
    );
    // The old record with a recovery reading added is not a replay.
    let mut forged = old;
    forged.steps[0]
        .result
        .measurements
        .push(pilot.readings()[5].clone());
    assert!(PreheaterPilotRecord::from_lab(forged).is_err());
}
