//! POLY1d-1 lab bench tests:
//! element conservation, CS2 retort & electric synthesis, sulfite & soda pulping,
//! alkali purification, viscose steep/age/xanthate (using bench-synthesized CS2)/ripen/spin,
//! cellophane glycerin plasticizing vs brittle film, cuprammonium Cu/NH3 equipment recovery,
//! redaction of `Warning::Cellulose` in `player_view()`, deterministic `replay()`,
//! and JSON serialization round-trip.

use chemifacta_core::cellulose::{
    Cs2Route, PulpMethod, SpinningBathSpec, view::IdentificationMethod,
};
use chemifacta_lab::{
    ExperimentRecord, Lab, ObservationKind, Operation, StepResult, Unit, Warning,
    cellulose::{
        BROADLEAF_WOOD, CHARCOAL, CONIFER_WOOD, DISSOLVING_PULP, cellulose_lab, operation_seconds,
        refusal_code,
    },
};

fn run(lab: &mut Lab, op: Operation) -> StepResult {
    lab.execute(op).expect("cellulose bench op")
}

fn seen(r: &StepResult) -> (&str, &str, &str, bool) {
    r.observations
        .iter()
        .find_map(|o| match &o.kind {
            ObservationKind::Cellulose(c) => Some((
                c.trial.as_str(),
                c.appearance_code.as_str(),
                c.verdict_code.as_str(),
                c.density_measured,
            )),
            _ => None,
        })
        .expect("cellulose observation")
}

#[test]
fn cellulose_bench_full_routes_conserve_redact_and_replay() {
    let mut lab = cellulose_lab(7).unwrap();

    // 1. CS2 via retort (no electricity meter) vs electric furnace (KilowattHour reading)
    let r_retort = run(
        &mut lab,
        Operation::MakeCs2Cellulose {
            charcoal: CHARCOAL.into(),
            charcoal_kg: 0.425,
            sulfur_kg: 0.930,
            route: Cs2Route::Retort,
            temperature_k: 1123.15,
            cs2_to: "cs2-retort".into(),
            residue_to: "cs2-retort-res".into(),
        },
    );
    assert!(
        !r_retort
            .measurements
            .iter()
            .any(|m| m.unit == Unit::KilowattHour)
    );
    let r_elec = run(
        &mut lab,
        Operation::MakeCs2Cellulose {
            charcoal: CHARCOAL.into(),
            charcoal_kg: 0.425,
            sulfur_kg: 0.930,
            route: Cs2Route::ElectricFurnace,
            temperature_k: 1173.15,
            cs2_to: "cs2-elec".into(),
            residue_to: "cs2-elec-res".into(),
        },
    );
    assert!(
        r_elec
            .measurements
            .iter()
            .any(|m| m.unit == Unit::KilowattHour && m.value > 0.5)
    );
    let json_retort = serde_json::to_string(&r_retort.player_view()).unwrap();
    assert!(!json_retort.contains("fed_reagent_elements"));
    assert!(
        r_retort
            .warnings
            .iter()
            .any(|w| matches!(w, Warning::Cellulose(_)))
    );

    // 2. Conifer sulfite & broadleaf soda pulping + purification
    run(
        &mut lab,
        Operation::CookPulpCellulose {
            wood: CONIFER_WOOD.into(),
            wood_kg: 2.0,
            method: PulpMethod::Sulfite,
            primary_reagent_kg: 0.24,
            limestone_kg: 0.30,
            water_kg: 10.0,
            temperature_k: 413.15,
            hours: 8.0,
            pulp_to: "pulp-sulfite".into(),
            liquor_to: "liq-sulfite".into(),
            offgas_to: Some("gas-sulfite".into()),
        },
    );
    run(
        &mut lab,
        Operation::CookPulpCellulose {
            wood: BROADLEAF_WOOD.into(),
            wood_kg: 2.0,
            method: PulpMethod::Soda,
            primary_reagent_kg: 0.42,
            limestone_kg: 0.0,
            water_kg: 10.0,
            temperature_k: 443.15,
            hours: 6.0,
            pulp_to: "pulp-soda".into(),
            liquor_to: "liq-soda".into(),
            offgas_to: None,
        },
    );
    run(
        &mut lab,
        Operation::PurifyPulpCellulose {
            pulp: "pulp-sulfite".into(),
            pulp_kg: 0.5,
            bleach_powder_kg: 0.08,
            naoh_kg: 0.04,
            water_kg: 3.0,
            purified_to: "pulp-pure".into(),
            effluent_to: "pulp-eff".into(),
        },
    );

    // 3. Viscose path using bench-synthesized CS2 from `cs2-retort`
    run(
        &mut lab,
        Operation::SteepAgeCellulose {
            pulp: "pulp-pure".into(),
            pulp_kg: 0.35,
            naoh_wt_pct: 0.18,
            steep_liquor_kg: 3.5,
            aging_temp_k: 295.15,
            aging_hours: 48.0,
            alkali_to: "alkali".into(),
            press_to: "press-lye".into(),
        },
    );
    run(
        &mut lab,
        Operation::XanthateCellulose {
            alkali: "alkali".into(),
            crumb_kg: 0.9,
            cs2: Some("cs2-retort".into()),
            cs2_kg: 0.095,
            temperature_k: 298.15,
            xanthate_to: "xanthate".into(),
        },
    );
    run(
        &mut lab,
        Operation::PourCellulose {
            from: "xanthate".into(),
            to: "xanthate-2".into(),
            mass_kg: 0.45,
        },
    );
    let ripe = run(
        &mut lab,
        Operation::DissolveRipenCellulose {
            xanthate: "xanthate".into(),
            xanthate_kg: 0.45,
            naoh_kg: 0.12,
            water_kg: 1.8,
            ripening_temp_k: 291.15,
            ripening_hours: 40.0,
            viscose_to: "viscose".into(),
        },
    );
    assert_eq!(seen(&ripe).2, "spinnable_viscose");

    let op_measure_dope = Operation::MeasureCellulose {
        lot: "viscose".into(),
        wet: false,
    };
    assert!(operation_seconds(lab.state(), &op_measure_dope).is_some());
    let dope_m = run(&mut lab, op_measure_dope);
    assert_eq!(seen(&dope_m).2, "viscosity_spinnable");
    assert!(
        dope_m
            .measurements
            .iter()
            .any(|m| m.instrument == chemifacta_lab::cellulose::SALT_METER)
    );

    let bath = SpinningBathSpec {
        h2so4_wt_pct: 0.09,
        na2so4_wt_pct: 0.16,
        znso4_wt_pct: 0.01,
        glucose_wt_pct: 0.02,
        temperature_k: 318.15,
        bath_kg: 4.0,
    };
    run(
        &mut lab,
        Operation::PourCellulose {
            from: "viscose".into(),
            to: "viscose-for-film".into(),
            mass_kg: 0.8,
        },
    );
    run(
        &mut lab,
        Operation::SpinViscoseRayonCellulose {
            viscose: "viscose".into(),
            viscose_kg: 1.0,
            bath,
            stretch_pct: 55.0,
            desulfur_na2s_kg: 0.02,
            rayon_to: "viscose-rayon".into(),
            offgas_to: "viscose-gas".into(),
            spent_bath_to: "viscose-bath".into(),
        },
    );
    let rayon_m = run(
        &mut lab,
        Operation::MeasureCellulose {
            lot: "viscose-rayon".into(),
            wet: false,
        },
    );
    assert!(seen(&rayon_m).3);
    assert!(
        rayon_m.measurements.iter().any(|m| m.unit == Unit::Pascal)
            && rayon_m
                .measurements
                .iter()
                .any(|m| m.unit == Unit::SpecificGravity)
    );

    // Cast cellophane with & without glycerin
    run(
        &mut lab,
        Operation::PourCellulose {
            from: "viscose-for-film".into(),
            to: "viscose-film-2".into(),
            mass_kg: 0.4,
        },
    );
    run(
        &mut lab,
        Operation::CastCellophaneCellulose {
            viscose: "viscose-for-film".into(),
            viscose_kg: 0.4,
            bath,
            glycerin_bath_wt_pct: 0.045,
            desulfur_na2s_kg: 0.01,
            film_to: "cellophane-soft".into(),
            offgas_to: "film-gas-1".into(),
            spent_bath_to: "film-bath-1".into(),
        },
    );
    run(
        &mut lab,
        Operation::CastCellophaneCellulose {
            viscose: "viscose-film-2".into(),
            viscose_kg: 0.4,
            bath,
            glycerin_bath_wt_pct: 0.0,
            desulfur_na2s_kg: 0.01,
            film_to: "cellophane-brittle".into(),
            offgas_to: "film-gas-2".into(),
            spent_bath_to: "film-bath-2".into(),
        },
    );
    let flex_soft = run(
        &mut lab,
        Operation::TestCelluloseIdentification {
            lot: "cellophane-soft".into(),
            method: IdentificationMethod::CellophaneFlex,
        },
    );
    let flex_brittle = run(
        &mut lab,
        Operation::TestCelluloseIdentification {
            lot: "cellophane-brittle".into(),
            method: IdentificationMethod::CellophaneFlex,
        },
    );
    assert_eq!(seen(&flex_soft).2, "pliable_sheet");
    assert_eq!(seen(&flex_brittle).2, "cracks_when_folded");

    // Over-ripened dope gels and refuses spinning
    let gel = run(
        &mut lab,
        Operation::DissolveRipenCellulose {
            xanthate: "xanthate-2".into(),
            xanthate_kg: 0.40,
            naoh_kg: 0.12,
            water_kg: 1.8,
            ripening_temp_k: 308.15,
            ripening_hours: 80.0,
            viscose_to: "viscose-gel".into(),
        },
    );
    assert_eq!(seen(&gel).2, "overripened_gel");
    let gel_err = lab
        .execute(Operation::SpinViscoseRayonCellulose {
            viscose: "viscose-gel".into(),
            viscose_kg: 1.0,
            bath,
            stretch_pct: 40.0,
            desulfur_na2s_kg: 0.02,
            rayon_to: "gel-fail".into(),
            offgas_to: "gel-fail-g".into(),
            spent_bath_to: "gel-fail-b".into(),
        })
        .unwrap_err();
    assert_eq!(refusal_code(&gel_err), Some("viscose_gelled"));

    // 4. Cuprammonium route & sulfuric acid color test
    run(
        &mut lab,
        Operation::PrepareCuprammoniumCellulose {
            pulp: DISSOLVING_PULP.into(),
            pulp_kg: 0.5,
            cuoh2_kg: 0.28,
            nh3_aq_kg: 1.8,
            nh3_wt_pct: 0.25,
            dope_to: "cuoxam".into(),
        },
    );
    run(
        &mut lab,
        Operation::SpinCuprammoniumCellulose {
            cuoxam: "cuoxam".into(),
            dope_kg: 1.0,
            h2so4_bath_kg: 0.45,
            wash_water_kg: 2.0,
            stretch_factor: 80.0,
            extra_recovery_vats: true,
            wash_temp_k: 328.15,
            rayon_to: "cupra-rayon".into(),
            recovery_to: "cupra-rec".into(),
            effluent_to: "cupra-eff".into(),
        },
    );
    let h2so4_v = run(
        &mut lab,
        Operation::TestCelluloseIdentification {
            lot: "viscose-rayon".into(),
            method: IdentificationMethod::ConcentratedSulfuricAcid,
        },
    );
    let h2so4_c = run(
        &mut lab,
        Operation::TestCelluloseIdentification {
            lot: "cupra-rayon".into(),
            method: IdentificationMethod::ConcentratedSulfuricAcid,
        },
    );
    assert_eq!(seen(&h2so4_v).2, "acid_reddish_brown");
    assert_eq!(seen(&h2so4_c).2, "acid_yellow_brown");

    // 5. Replay & serde round-trip
    let record = lab.record();
    let json = serde_json::to_string(&record).unwrap();
    let decoded: ExperimentRecord = serde_json::from_str(&json).unwrap();
    let replayed = Lab::replay(&decoded).unwrap();
    assert_eq!(replayed.state(), lab.state());
}
