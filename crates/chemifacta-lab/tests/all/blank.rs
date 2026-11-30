//! NOTE2d: every blank test reads nothing within the apparatus' own error,
//! takes the analysis' time, touches nothing on the bench and replays.

use chemifacta_core::soap::analysis::Method;
use chemifacta_lab::blank::{blank_seconds, has_blank};
use chemifacta_lab::*;

fn blank(of: Operation) -> Operation {
    Operation::Blank { of: Box::new(of) }
}

/// Run the blank of `of` and return its readings of `instruments`, each
/// within its own error of nothing.
fn run(lab: &mut Lab, of: Operation, instruments: &[&str]) {
    let before = lab.state().clone();
    let result = lab.execute(blank(of.clone())).unwrap();
    for id in instruments {
        let read: Vec<&Measurement> = result
            .measurements
            .iter()
            .filter(|m| m.instrument == *id)
            .collect();
        assert!(!read.is_empty(), "{id} of {of:?}");
        for m in read {
            assert!(
                m.value.abs() <= m.maximum_error * (1.0 + 1e-9) && m.maximum_error > 0.0,
                "{m:?}"
            );
        }
    }
    let seconds = blank_seconds(&of).unwrap();
    assert!(seconds > 0.0);
    let after = lab.state();
    assert!((after.elapsed_s - before.elapsed_s - seconds).abs() < 1e-6);
    // Nothing of the bench is used up.
    let mut waited = after.clone();
    waited.elapsed_s = before.elapsed_s;
    assert_eq!(waited.lots, before.lots);
    assert_eq!(waited.organic_lots, before.organic_lots);
    assert_eq!(waited.pressure_gases, before.pressure_gases);
}

fn replays(lab: &Lab) {
    let record = lab.record();
    assert_eq!(Lab::replay(&record).unwrap().record(), record);
    let bytes = serde_json::to_vec(&record).unwrap();
    let back: ExperimentRecord = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(back, record);
}

#[test]
fn every_blank_reads_nothing_and_replays() {
    use chemifacta_lab::{chlor_alkali as salt, fertilizer, high_pressure as hp, metallurgy};
    use chemifacta_lab::{rubber, soap};
    let mut lab = metallurgy::metallurgy_lab(7).unwrap();
    run(
        &mut lab,
        Operation::CalculateIronFraction {
            balance: metallurgy::BALANCE.into(),
            residue_kg: 0.0003,
            sample_kg: 0.0005,
        },
        &[metallurgy::ANALYSIS],
    );
    replays(&lab);

    let mut lab = fertilizer::fertilizer_lab(7).unwrap();
    for as_p2o5 in [true, false] {
        run(
            &mut lab,
            Operation::CalculatePhosphorusFraction {
                pyrophosphate_kg: 0.0002,
                sample_kg: 0.001,
                as_p2o5,
            },
            &[fertilizer::PHOSPHORUS_ANALYSIS],
        );
    }
    run(
        &mut lab,
        Operation::TitrateFertilizerAcid {
            lot: "any".into(),
            sample_kg: 0.001,
        },
        &[fertilizer::BURETTE],
    );
    replays(&lab);

    let mut lab = soap::soap_lab(7).unwrap();
    for method in [Method::Acid, Method::FreeAlkali, Method::Saponification] {
        let worked = match method {
            Method::Saponification => soap::SAPONIFICATION_VALUE,
            Method::Acid => soap::ACID_VALUE,
            Method::FreeAlkali => soap::FREE_ALKALI,
        };
        let readings: &[&str] = if method == Method::Saponification {
            // The burettes stand at the method's blank, not at nothing.
            &[soap::SAPONIFICATION_VALUE]
        } else {
            &[worked, soap::BURETTE]
        };
        run(
            &mut lab,
            Operation::TitrateLot {
                lot: "any".into(),
                sample_kg: 0.002,
                method,
            },
            readings,
        );
    }
    replays(&lab);

    let mut lab = salt::chlor_alkali_lab(7).unwrap();
    run(
        &mut lab,
        Operation::TitrateCatholyte {
            lot: "any".into(),
            sample_kg: 0.005,
        },
        &[
            salt::NAOH_FRACTION,
            salt::NACL_FRACTION,
            salt::NAOH_CONCENTRATION,
            salt::NACL_CONCENTRATION,
            salt::BURETTE,
        ],
    );
    run(
        &mut lab,
        Operation::AssayAvailableChlorine {
            lot: "any".into(),
            sample_kg: 0.002,
        },
        &[salt::AVAILABLE_CHLORINE],
    );
    run(
        &mut lab,
        Operation::AnalyseCellGas {
            gas_lot: "any".into(),
        },
        &[
            salt::GAS_CHLORINE_SHARE,
            salt::GAS_CARBON_DIOXIDE_SHARE,
            salt::GAS_OXYGEN_SHARE,
            salt::GAS_RESIDUE_SHARE,
        ],
    );
    replays(&lab);

    let mut lab = hp::high_pressure_lab(7).unwrap();
    run(
        &mut lab,
        Operation::HpTitrateAmmonia {
            gas: "any".into(),
            sample_m3: 0.003,
            acid_m3: 10e-6,
        },
        &[hp::AMMONIA_FRACTION],
    );
    run(
        &mut lab,
        Operation::HpMeasureGasWater {
            gas: "any".into(),
            sample_m3: 0.005,
        },
        &[hp::WATER_FRACTION],
    );
    run(
        &mut lab,
        Operation::HpAnalyseGas { gas: "any".into() },
        &[
            hp::CARBON_DIOXIDE_FRACTION,
            hp::OXYGEN_FRACTION,
            hp::HYDROGEN_FRACTION,
            hp::RESIDUE_FRACTION,
        ],
    );
    replays(&lab);

    let mut lab = rubber::rubber_lab(7).unwrap();
    run(
        &mut lab,
        Operation::AssayCombinedSulphur {
            lot: "any".into(),
            sample_kg: 0.001,
            extract_to: "x".into(),
        },
        &[rubber::SULPHUR_ASSAY],
    );
    replays(&lab);
}

/// The back titration of the ammonia assay has no blank here, a blank of a
/// blank and of another operation is refused, and the wrong bench refuses.
#[test]
fn operations_without_a_blank_are_refused() {
    let assay = Operation::AssayAmmonia {
        lot: "any".into(),
        sample_kg: 0.001,
    };
    let twice = blank(Operation::HpAnalyseGas { gas: "any".into() });
    for of in [assay, twice, Operation::ObserveSoap { lot: "any".into() }] {
        assert!(!has_blank(&of));
        let mut lab = chemifacta_lab::fertilizer::fertilizer_lab(1).unwrap();
        let before = lab.record();
        assert!(lab.execute(blank(of)).is_err());
        assert_eq!(lab.record(), before);
    }
    let mut lab = chemifacta_lab::soap::soap_lab(1).unwrap();
    let of = Operation::HpAnalyseGas { gas: "any".into() };
    assert!(has_blank(&of));
    assert!(lab.execute(blank(of)).is_err());
}
