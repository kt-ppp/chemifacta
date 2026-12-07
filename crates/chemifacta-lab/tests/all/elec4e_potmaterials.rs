//! ELEC4e bench of anodes and fluorides: every element is accounted (hood and tap are the
//! exchange), the player is warned about hydrogen fluoride, and the record replays.

use std::collections::BTreeMap;

use chemifacta_core::{
    anode::AnodeAppearance, element::ElementTable, fluoride::FluorideAppearance,
};
use chemifacta_lab::{
    ExperimentRecord, Lab, ObservationKind, Operation, PlayerNotice, StepResult, Warning,
    electro::{ElectroEvaluation, ElectroObservation},
    potmaterials::{
        ALUMINA_STOCK, ASSAY_ALUMINA, ASSAY_ALUMINIUM_FLUORIDE, ASSAY_ASH, ASSAY_CRYOLITE,
        ASSAY_HYDROFLUORIC, ASSAY_VOLATILE, FLUORSPAR_STOCK, OVEN_COKE_STOCK, PETROLEUM_COKE_STOCK,
        PITCH_STOCK, PotMaterialsEvaluation, PotMaterialsView, SODA_STOCK, SULFURIC_STOCK,
        WATER_STOCK, operation_seconds, potmaterials_lab,
    },
};

fn truth(r: &StepResult) -> Option<&PotMaterialsEvaluation> {
    r.warnings.iter().find_map(|w| match w {
        Warning::Electro(e) => match e.as_ref() {
            ElectroEvaluation::PotMaterials(c) => Some(c.as_ref()),
            _ => None,
        },
        _ => None,
    })
}

fn elements(lab: &Lab) -> BTreeMap<String, f64> {
    let e = ElementTable::builtin().unwrap();
    let mut out = BTreeMap::new();
    for lot in lab.state().lots.values() {
        for (k, v) in lot.element_mol(&e).unwrap() {
            *out.entry(k).or_insert(0.0) += v;
        }
    }
    out
}

/// Run an operation: the clock moves by its time and the bench's elements change only by
/// what the operation exchanges with the surroundings.
fn run(lab: &mut Lab, op: Operation) -> StepResult {
    let seconds =
        operation_seconds(&op).or_else(|| chemifacta_lab::electro::operation_seconds(&op));
    let (before_s, before) = (lab.state().elapsed_s, elements(lab));
    let r = lab
        .execute(op.clone())
        .unwrap_or_else(|e| panic!("{op:?}: {e}"));
    if let Some(s) = seconds {
        assert!(
            (lab.state().elapsed_s - before_s - s).abs() < 1e-6,
            "{op:?}"
        );
    }
    let exchange = truth(&r)
        .map(|t| t.atmosphere_exchange())
        .unwrap_or_default();
    let after = elements(lab);
    for k in before.keys().chain(after.keys()).chain(exchange.keys()) {
        let x = before.get(k).copied().unwrap_or(0.0) + exchange.get(k).copied().unwrap_or(0.0);
        let y = after.get(k).copied().unwrap_or(0.0);
        assert!(
            (x - y).abs() <= 1e-8 * x.abs().max(1.0),
            "{op:?} {k}: {x} {y}"
        );
    }
    r
}

fn mass(lab: &Lab, id: &str) -> f64 {
    let e = ElementTable::builtin().unwrap();
    lab.state().lots[id].mass_kg(&e).unwrap()
}

fn read(r: &StepResult, instrument: &str) -> f64 {
    r.measurements
        .iter()
        .find(|m| m.instrument == instrument)
        .unwrap_or_else(|| panic!("no reading {instrument}"))
        .value
}

fn look(lab: &mut Lab, target: &str) -> PotMaterialsView {
    let r = run(
        lab,
        Operation::ObserveElectro {
            target: target.into(),
        },
    );
    r.observations
        .iter()
        .find_map(|o| match &o.kind {
            ObservationKind::Electro(ElectroObservation::PotMaterialsLot(l)) => Some(*l),
            _ => None,
        })
        .expect("a lot of this bench")
}

fn warned(r: &StepResult) -> bool {
    r.player_view()
        .notices
        .contains(&PlayerNotice::HydrofluoricAcidHazard)
}

fn calcine(stock: &str, into: &str) -> Operation {
    Operation::CalcineCoke {
        lot: stock.into(),
        lot_kg: 1.0,
        temperature_k: 1473.15,
        duration_s: 14_400.0,
        into: into.into(),
    }
}

fn acid() -> Operation {
    Operation::MakeHydrofluoricAcid {
        spar: FLUORSPAR_STOCK.into(),
        spar_kg: 0.5,
        acid: SULFURIC_STOCK.into(),
        acid_kg: 0.75,
        water: WATER_STOCK.into(),
        water_kg: 1.5,
        temperature_k: 503.15,
        duration_s: 14_400.0,
        acid_into: "hf".into(),
        residue_into: "gypsum".into(),
    }
}

fn replays(lab: &Lab) {
    let record = lab.record();
    let text = serde_json::to_string(&record).unwrap();
    let back: ExperimentRecord = serde_json::from_str(&text).unwrap();
    assert_eq!(back, record);
    let replayed = Lab::replay(&back).unwrap();
    assert_eq!(replayed.state(), lab.state());
    assert_eq!(replayed.record(), record);
}

#[test]
fn a_block_is_made_from_coke_and_pitch_and_replays() {
    let mut lab = potmaterials_lab(5).unwrap();
    assert_eq!(
        look(&mut lab, PETROLEUM_COKE_STOCK),
        PotMaterialsView::Carbon(AnodeAppearance::RawCoke)
    );
    let raw = run(
        &mut lab,
        Operation::AssayAnodeCarbon {
            lot: OVEN_COKE_STOCK.into(),
            sample_kg: 0.01,
        },
    );
    assert!((read(&raw, ASSAY_ASH) - 0.10).abs() < 0.01);
    let c = run(&mut lab, calcine(OVEN_COKE_STOCK, "filler"));
    assert!(!warned(&c));
    let filler = mass(&lab, "filler");
    run(
        &mut lab,
        Operation::MixAnodePaste {
            filler: "filler".into(),
            filler_kg: filler,
            pitch: PITCH_STOCK.into(),
            pitch_kg: filler * 0.15 / 0.85,
            into: "green".into(),
        },
    );
    run(
        &mut lab,
        Operation::BakeAnode {
            lot: "green".into(),
            temperature_k: 873.15,
            duration_s: 28_800.0,
            into: "cold".into(),
        },
    );
    assert_eq!(
        look(&mut lab, "cold"),
        PotMaterialsView::Carbon(AnodeAppearance::UnderbakedBlock)
    );
    let a = run(
        &mut lab,
        Operation::AssayAnodeCarbon {
            lot: "cold".into(),
            sample_kg: 0.01,
        },
    );
    assert!(read(&a, ASSAY_VOLATILE) > 0.02);
    let whole = mass(&lab, "cold");
    run(
        &mut lab,
        Operation::BakeAnode {
            lot: "cold".into(),
            temperature_k: 1473.15,
            duration_s: 86_400.0,
            into: "anode".into(),
        },
    );
    assert!(mass(&lab, "anode") < whole);
    assert_eq!(
        look(&mut lab, "anode"),
        PotMaterialsView::Carbon(AnodeAppearance::Anode)
    );
    replays(&lab);
}

#[test]
fn fluorides_are_made_with_the_warning_and_replay() {
    let mut lab = potmaterials_lab(8).unwrap();
    let made = run(&mut lab, acid());
    assert!(warned(&made));
    assert_eq!(
        look(&mut lab, "hf"),
        PotMaterialsView::Fluoride(FluorideAppearance::HydrofluoricAcid)
    );
    let t = run(
        &mut lab,
        Operation::AssayHydrofluoricAcid {
            lot: "hf".into(),
            sample_kg: 0.02,
        },
    );
    assert!(warned(&t));
    let strength = read(&t, ASSAY_HYDROFLUORIC);
    assert!((0.05..0.25).contains(&strength), "{strength}");
    // Hydrogen fluoride in the acid, and the reagents in proportion to it.
    let acid_kg = mass(&lab, "hf");
    let hf = strength * acid_kg / 0.020_006;
    let grown = run(
        &mut lab,
        Operation::PrecipitateCryolite {
            acid: "hf".into(),
            acid_kg,
            alumina: ALUMINA_STOCK.into(),
            alumina_kg: hf / 12.0 / 0.95 * 0.101_961,
            soda: SODA_STOCK.into(),
            soda_kg: hf / 4.0 * 0.105_988,
            cryolite_into: "cryolite".into(),
            liquor_into: "liquor".into(),
        },
    );
    assert!(warned(&grown));
    let a = run(
        &mut lab,
        Operation::AssayFluorideSolid {
            lot: "cryolite".into(),
            sample_kg: 0.01,
        },
    );
    assert!(read(&a, ASSAY_CRYOLITE) > 0.93);
    assert!(!warned(&a));
    let tube = run(
        &mut lab,
        Operation::FluorinateAlumina {
            spar: FLUORSPAR_STOCK.into(),
            spar_kg: 0.5,
            acid: SULFURIC_STOCK.into(),
            acid_kg: 0.75,
            alumina: ALUMINA_STOCK.into(),
            alumina_kg: 0.18,
            temperature_k: 873.15,
            duration_s: 28_800.0,
            solid_into: "alf3".into(),
            residue_into: "gypsum-2".into(),
        },
    );
    assert!(warned(&tube));
    let b = run(
        &mut lab,
        Operation::AssayFluorideSolid {
            lot: "alf3".into(),
            sample_kg: 0.01,
        },
    );
    assert!(read(&b, ASSAY_ALUMINIUM_FLUORIDE) > 0.7);
    assert!(read(&b, ASSAY_ALUMINA) < 0.3);
    replays(&lab);
}

#[test]
fn the_bench_refuses_and_keeps_to_itself() {
    let mut lab = potmaterials_lab(2).unwrap();
    let state = lab.state().clone();
    let mut hot = acid();
    if let Operation::MakeHydrofluoricAcid { temperature_k, .. } = &mut hot {
        *temperature_k = 900.0;
    }
    let mut dry = acid();
    if let Operation::MakeHydrofluoricAcid { water_kg, .. } = &mut dry {
        *water_kg = 0.05;
    }
    for op in [
        hot,
        dry,
        calcine(PITCH_STOCK, "x"),
        Operation::AssayFluorideSolid {
            lot: ALUMINA_STOCK.into(),
            sample_kg: 1.0,
        },
    ] {
        assert!(lab.execute(op.clone()).is_err(), "{op:?}");
        assert_eq!(lab.state(), &state, "{op:?}");
    }
    let mut other = chemifacta_lab::bayer::bayer_lab(2).unwrap();
    assert!(other.execute(acid()).is_err());
}
