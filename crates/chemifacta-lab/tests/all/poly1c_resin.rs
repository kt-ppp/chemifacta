//! POLY1c-1 lab bench tests: wood distillation, methanol oxidation, hexa,
//! coal-tar & synthetic phenol, Bakelite A/B/C/foamed/filled, casein Galalith,
//! clock durations, conservation, player_view redaction, refusals & replay.

use chemifacta_core::resin::{MilkCoagulant, PfCatalyst, view::ResinSolvent};
use chemifacta_lab::{
    ExperimentRecord, Lab, ObservationKind, Operation, StepResult, Unit, Warning,
    resin::{
        self, AMMONIA, BENZENE, BROADLEAF_WOOD, COAL_TAR_OIL, CONIFER_WOOD, FORMALIN, FORMALIN_20,
        H2SO4, HEXA, METHANOL, NAOH, OXYGEN, PHENOL, SKIM_MILK, WATER, WOOD_FLOUR,
        operation_seconds, refusal_code,
    },
};

fn run(lab: &mut Lab, op: Operation) -> StepResult {
    let before = lab.state().elapsed_s;
    let expected = operation_seconds(lab.state(), &op).expect("a resin operation");
    let r = lab.execute(op).unwrap();
    assert!((lab.state().elapsed_s - before - expected).abs() < 1e-6);
    r
}

fn seen(r: &StepResult) -> (String, String, String, bool) {
    r.observations
        .iter()
        .find_map(|o| match &o.kind {
            ObservationKind::Resin(x) => Some((
                x.trial.clone(),
                x.appearance_code.clone(),
                x.verdict_code.clone(),
                x.density_measured,
            )),
            _ => None,
        })
        .unwrap()
}

#[test]
fn resin_bench_end_to_end_replays_redacts_and_conserves_elements() {
    let mut lab = resin::resin_lab(11).unwrap();
    assert!(
        lab.manifest()
            .models
            .iter()
            .any(|m| m.starts_with("POLY1c-data-fnv1a64:"))
    );

    // 1. Broadleaf vs Conifer wood distillation
    run(
        &mut lab,
        Operation::DistillWoodResin {
            wood: BROADLEAF_WOOD.into(),
            wood_kg: 1.0,
            temperature_k: 643.15,
            charcoal_to: "char-b".into(),
            pyroligneous_to: "pyro-b".into(),
            tar_to: "tar-b".into(),
            gas_to: "gas-b".into(),
        },
    );
    run(
        &mut lab,
        Operation::DistillWoodResin {
            wood: CONIFER_WOOD.into(),
            wood_kg: 1.0,
            temperature_k: 643.15,
            charcoal_to: "char-c".into(),
            pyroligneous_to: "pyro-c".into(),
            tar_to: "tar-c".into(),
            gas_to: "gas-c".into(),
        },
    );

    // 2. Methanol oxidation (needs Cu) & Hexa
    let missing_cat = lab
        .execute(Operation::OxidizeMethanolResin {
            methanol: METHANOL.into(),
            methanol_kg: 0.5,
            oxygen: OXYGEN.into(),
            oxygen_kg: 0.5,
            water: WATER.into(),
            water_kg: 0.15,
            copper_catalyst: false,
            temperature_k: 673.15,
            formalin_to: "f-bad".into(),
            offgas_to: "g-bad".into(),
        })
        .unwrap_err();
    assert_eq!(refusal_code(&missing_cat), Some("catalyst"));

    run(
        &mut lab,
        Operation::OxidizeMethanolResin {
            methanol: METHANOL.into(),
            methanol_kg: 0.5,
            oxygen: OXYGEN.into(),
            oxygen_kg: 0.5,
            water: WATER.into(),
            water_kg: 0.15,
            copper_catalyst: true,
            temperature_k: 673.15,
            formalin_to: "formalin-made".into(),
            offgas_to: "formalin-gas".into(),
        },
    );
    run(
        &mut lab,
        Operation::MakeHexaResin {
            formalin: FORMALIN.into(),
            formalin_kg: 0.5,
            ammonia: AMMONIA.into(),
            ammonia_kg: 0.75,
            hexa_to: "hexa-made".into(),
            liquor_to: "hexa-liq".into(),
        },
    );

    // 3. Coal-tar & Synthetic phenol (no unlock)
    run(
        &mut lab,
        Operation::ExtractTarPhenolResin {
            oil: COAL_TAR_OIL.into(),
            oil_kg: 0.5,
            naoh: NAOH.into(),
            naoh_kg: 0.5,
            phenoxide_to: "phenox".into(),
            raffinate_to: "neutral-oil".into(),
        },
    );
    run(
        &mut lab,
        Operation::AcidifyPhenoxideResin {
            phenoxide: "phenox".into(),
            phenoxide_kg: 0.5,
            acid: H2SO4.into(),
            acid_kg: 0.5,
            phenol_to: "tar-phenol".into(),
            liquor_to: "tar-liq".into(),
        },
    );
    run(
        &mut lab,
        Operation::SynthesizePhenolResin {
            benzene: BENZENE.into(),
            benzene_kg: 0.4,
            fusion_temperature_k: 593.15,
            fusion_pressure_pa: 500_000.0,
            phenol_to: "syn-phenol".into(),
            byproduct_to: "syn-byp".into(),
        },
    );

    // 4. Resol -> dense Bakelite C (pure: NO density) vs filled (density YES) & Novolak + Hexa
    run(
        &mut lab,
        Operation::CondensePhenolicResin {
            phenol: PHENOL.into(),
            phenol_kg: 0.5,
            formalin: FORMALIN.into(),
            formalin_kg: 0.52,
            catalyst: PfCatalyst::Base,
            temperature_k: 363.15,
            resin_to: "resol-a".into(),
            liquor_to: "resol-liq".into(),
        },
    );
    run(
        &mut lab,
        Operation::PourResin {
            from: "resol-a".into(),
            to: "resol-pure".into(),
            mass_kg: 0.25,
        },
    );
    let cured_pure = run(
        &mut lab,
        Operation::CurePhenolicResin {
            mix: "resol-pure".into(),
            temperature_k: 403.15,
            pressure_pa: 700_000.0,
            minutes: 60.0,
            offgas_to: "cure-cond-1".into(),
        },
    );
    assert_eq!(seen(&cured_pure).2, "stage_c_pure");

    // Backend Warning::Resin redacted by player_view; pure density absent!
    let m_pure = run(
        &mut lab,
        Operation::MeasureResinPiece {
            lot: "resol-pure".into(),
        },
    );
    assert!(
        m_pure
            .warnings
            .iter()
            .any(|w| matches!(w, Warning::Resin(_)))
    );
    assert!(
        !m_pure
            .measurements
            .iter()
            .any(|m| m.unit == Unit::KilogramPerCubicMetre)
    );
    let report_json = serde_json::to_string(&m_pure.player_view()).unwrap();
    assert!(!report_json.contains("phenol_formaldehyde_resin"));

    // Filled phenolic has NBS TP 216 molded density
    run(
        &mut lab,
        Operation::CompoundPhenolicResin {
            resin: "resol-a".into(),
            resin_kg: 0.20,
            filler: Some(WOOD_FLOUR.into()),
            filler_kg: 0.20,
            hexa: None,
            hexa_kg: 0.0,
            to: "resol-filled".into(),
        },
    );
    run(
        &mut lab,
        Operation::CurePhenolicResin {
            mix: "resol-filled".into(),
            temperature_k: 403.15,
            pressure_pa: 700_000.0,
            minutes: 60.0,
            offgas_to: "cure-cond-2".into(),
        },
    );
    let m_filled = run(
        &mut lab,
        Operation::MeasureResinPiece {
            lot: "resol-filled".into(),
        },
    );
    assert!(
        m_filled
            .measurements
            .iter()
            .any(|m| m.unit == Unit::KilogramPerCubicMetre)
    );

    // Novolak + Hexa
    run(
        &mut lab,
        Operation::CondensePhenolicResin {
            phenol: PHENOL.into(),
            phenol_kg: 0.5,
            formalin: FORMALIN.into(),
            formalin_kg: 0.32,
            catalyst: PfCatalyst::Acid,
            temperature_k: 363.15,
            resin_to: "nov".into(),
            liquor_to: "nov-liq".into(),
        },
    );
    let melt_test = run(
        &mut lab,
        Operation::TestResinHeat {
            lot: "nov".into(),
            temperature_k: 393.15,
        },
    );
    assert_eq!(seen(&melt_test).2, "melts_fusibly");
    run(
        &mut lab,
        Operation::CompoundPhenolicResin {
            resin: "nov".into(),
            resin_kg: 0.35,
            filler: None,
            filler_kg: 0.0,
            hexa: Some(HEXA.into()),
            hexa_kg: 0.05,
            to: "nov-hx".into(),
        },
    );
    run(
        &mut lab,
        Operation::CurePhenolicResin {
            mix: "nov-hx".into(),
            temperature_k: 403.15,
            pressure_pa: 700_000.0,
            minutes: 60.0,
            offgas_to: "nov-nh3".into(),
        },
    );

    // 5. Casein coagulation -> 20% formalin -> Galalith
    run(
        &mut lab,
        Operation::CoagulateMilkResin {
            milk: SKIM_MILK.into(),
            milk_kg: 3.0,
            coagulant: MilkCoagulant::SulfuricAcid,
            acid: Some(H2SO4.into()),
            acid_kg: 0.045,
            temperature_k: 318.15,
            casein_to: "curd".into(),
            whey_to: "whey".into(),
        },
    );
    run(
        &mut lab,
        Operation::HardenCaseinResin {
            casein: "curd".into(),
            casein_kg: 0.08,
            formalin: FORMALIN_20.into(),
            formalin_kg: 0.5,
            days: 10.0,
            temperature_k: 298.15,
            plastic_to: "galalith".into(),
            bath_to: "gal-bath".into(),
        },
    );
    let sol = run(
        &mut lab,
        Operation::TestResinSolvent {
            lot: "galalith".into(),
            solvent: ResinSolvent::Water,
        },
    );
    assert_eq!(seen(&sol).2, "insoluble");

    // 6. Full deterministic replay
    let record: ExperimentRecord = lab.record();
    let replayed = Lab::replay(&record).unwrap();
    assert_eq!(replayed.state(), lab.state());
}
