//! CH1a laboratory entry: the bell jar runs on the shared core model.
use chemifacta_core::sulfuric_acid::SulfuricAcidModel;
use chemifacta_lab::sulfuric_acid::{
    BellJarObservation, BellJarSetup, PrecipitateObservation, precipitate_text, run_bell_jar,
    sulfate_fraction_from_titration,
};

#[test]
fn bench_units_map_to_the_core_model() {
    let model = SulfuricAcidModel::builtin().unwrap();
    let setup = BellJarSetup {
        nitre_g: 0.2,
        temperature_c: 25.0,
        ..BellJarSetup::default()
    };
    let run = run_bell_jar(&model, &setup).unwrap();
    let core = model.bell_jar(&setup.conditions()).unwrap();
    assert_eq!(run.backend_result(), &core);
    assert!(run.observation_texts().contains(&"赤褐色の気体が見える"));
}

#[test]
fn barium_test_distinguishes_sulfite_from_sulfate() {
    let model = SulfuricAcidModel::builtin().unwrap();
    let plain = run_bell_jar(&model, &BellJarSetup::default()).unwrap();
    assert_eq!(
        plain.barium_chloride_test(&model).unwrap(),
        PrecipitateObservation::Dissolved
    );
    let nitre = run_bell_jar(
        &model,
        &BellJarSetup {
            nitre_g: 0.2,
            ..BellJarSetup::default()
        },
    )
    .unwrap();
    let outcome = nitre.barium_chloride_test(&model).unwrap();
    assert_eq!(outcome, PrecipitateObservation::Remained);
    assert_eq!(precipitate_text(outcome), Some("沈殿は溶けずに残った"));
    assert!(
        nitre
            .observations()
            .contains(&BellJarObservation::BlueFlame)
    );
}

#[test]
fn titration_curve_rises_and_player_calculation_uses_readings_only() {
    let model = SulfuricAcidModel::builtin().unwrap();
    let run = run_bell_jar(
        &model,
        &BellJarSetup {
            nitre_g: 0.2,
            ..BellJarSetup::default()
        },
    )
    .unwrap();
    let mut last = f64::NEG_INFINITY;
    for naoh in [0.0, 0.005, 0.01, 0.02, 0.03, 0.04] {
        let ph = run.titration_ph(&model, naoh).unwrap();
        assert!(ph > last, "{naoh}: {ph}");
        last = ph;
    }
    // The helper divides the player's end point by the weighed sulfur.
    let f = sulfate_fraction_from_titration(0.02, 0.5).unwrap();
    assert!((f - 0.02 / 2.0 / (0.5e-3 / 0.03206)).abs() < 1e-3);
    assert!(sulfate_fraction_from_titration(-1.0, 0.5).is_err());
}
