//! ORG1d: the dyeing bench: a few weeks of work on wool and cotton, its
//! clock, conservation (checked by the bench on every step), the player's
//! view, replay, saved benches and refusals.

use chemifacta_core::{
    dyeing::{
        Dyestuff, Fibre, Mordant,
        fastness::StatementCode,
        view::{DyeView, LiquorKind, Shade},
    },
    element::ElementTable,
    ledger::Ledger,
};
use chemifacta_lab::{
    Bench, ConservedTotals, ExperimentRecord, Lab, ObservationKind, Operation, StepResult,
    dyeing::{self, COTTON_STOCK, WASTE, WOOL_STOCK, operation_seconds, refusal_code},
    organic,
};

fn run(lab: &mut Lab, op: Operation) -> StepResult {
    let before = lab.state().elapsed_s;
    let expected = operation_seconds(lab.state(), &op).expect("a dyeing operation");
    let r = lab
        .execute(op.clone())
        .unwrap_or_else(|e| panic!("{op:?}: {e}"));
    assert!(
        (lab.state().elapsed_s - before - expected).abs() < 1e-6,
        "{op:?} {expected}"
    );
    r
}

fn cut(fibre: Fibre, to: &str, grams: f64) -> Operation {
    Operation::CutCloth {
        fibre,
        to: to.into(),
        mass_kg: grams * 1e-3,
    }
}

fn oil(cloth: &str, spent: &str) -> Operation {
    Operation::OilCloth {
        cloth: cloth.into(),
        spent: spent.into(),
    }
}

fn mordant(cloth: &str, m: Mordant, owf: f64, tartar: f64, spent: &str) -> Operation {
    Operation::MordantCloth {
        cloth: cloth.into(),
        mordant: m,
        mordant_owf: owf,
        tartar_owf: tartar,
        spent: spent.into(),
    }
}

fn dye(cloth: &str, dyestuff: Dyestuff, owf: f64, lime: f64, spent: &str) -> Operation {
    Operation::DyeCloth {
        cloth: cloth.into(),
        dyestuff,
        dye_owf: owf,
        lime_share: lime,
        low_temperature: false,
        spent: spent.into(),
    }
}

fn soap(cloth: &str, spent: &str) -> Operation {
    Operation::SoapCloth {
        cloth: cloth.into(),
        spent: spent.into(),
    }
}

fn light(cloth: &str, piece: &str, weeks: u32) -> Operation {
    Operation::TestLightFastness {
        cloth: cloth.into(),
        piece: piece.into(),
        piece_kg: 0.001,
        weeks,
    }
}

fn washing(cloth: &str, piece: &str) -> Operation {
    Operation::TestWashingFastness {
        cloth: cloth.into(),
        piece: piece.into(),
        piece_kg: 0.001,
    }
}

fn rubbing(cloth: &str, piece: &str) -> Operation {
    Operation::TestRubbingFastness {
        cloth: cloth.into(),
        piece: piece.into(),
        piece_kg: 0.001,
    }
}

fn look(target: &str) -> Operation {
    Operation::ObserveDye {
        target: target.into(),
    }
}

fn seen(r: &StepResult, vessel: &str) -> DyeView {
    r.observations
        .iter()
        .find_map(|o| match &o.kind {
            ObservationKind::Dye(v) if o.vessel == vessel => Some(v.clone()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("nothing seen of {vessel}: {:?}", r.observations))
}

fn shade(view: DyeView) -> Option<Shade> {
    match view {
        DyeView::Cloth(c) => c.shade.map(|s| s.shade),
        other => panic!("not a cloth: {other:?}"),
    }
}

fn statements(view: DyeView) -> Vec<StatementCode> {
    match view {
        DyeView::Fastness(f) => f.statements.iter().map(|s| s.code).collect(),
        other => panic!("not a test: {other:?}"),
    }
}

/// Wool with alum and the bought paste; oiled cotton with alum and madder
/// (Turkey red), cleared; then the three tests and the baths.
fn day() -> Vec<Operation> {
    vec![
        cut(Fibre::Wool, "wool-1", 5.0),
        mordant("wool-1", Mordant::Alum, 0.08, 0.07, "mordant-1"),
        dye("wool-1", Dyestuff::AlizarinPaste, 0.10, 0.045, "bath-1"),
        look("bath-1"),
        washing("wool-1", "wash-1"),
        rubbing("wool-1", "rub-1"),
        light("wool-1", "light-1", 4),
        cut(Fibre::Cotton, "cotton-1", 5.0),
        oil("cotton-1", "oil-1"),
        mordant("cotton-1", Mordant::Alum, 0.20, 0.0, "mordant-2"),
        dye("cotton-1", Dyestuff::Madder, 0.80, 0.015, "bath-2"),
        soap("cotton-1", "clearing-1"),
        light("cotton-1", "light-2", 1),
        look("cotton-1"),
        look(WASTE),
    ]
}

fn worked(seed: u64) -> (Lab, Vec<StepResult>) {
    let mut lab = dyeing::dyeing_lab(seed).unwrap();
    let results = day().into_iter().map(|op| run(&mut lab, op)).collect();
    (lab, results)
}

fn same_totals(a: &ConservedTotals, b: &ConservedTotals) {
    for key in a.elements_mol.keys().chain(b.elements_mol.keys()) {
        let x = a.elements_mol.get(key).copied().unwrap_or(0.0);
        let y = b.elements_mol.get(key).copied().unwrap_or(0.0);
        assert!((x - y).abs() <= 1e-9 + 1e-9 * x.abs(), "{key}: {x} {y}");
    }
    assert!((a.charge_c - b.charge_c).abs() < 1e-7);
}

fn cloth_mass(lab: &Lab, id: &str) -> f64 {
    lab.state().dye_samples[id]
        .lot
        .mass_kg(
            &Ledger::builtin().unwrap(),
            &ElementTable::builtin().unwrap(),
        )
        .unwrap()
}

#[test]
fn a_few_weeks_of_dyeing_keep_every_element_on_the_bench() {
    let start = dyeing::dyeing_lab(7).unwrap().totals().unwrap();
    let (lab, results) = worked(7);
    same_totals(&start, &lab.totals().unwrap());
    // Colours after dyeing and clearing.
    assert_eq!(
        shade(seen(&results[2], "wool-1")),
        Some(Shade::VeryBluishRed)
    );
    assert_eq!(
        shade(seen(&results[10], "cotton-1")),
        Some(Shade::RedBeforeClearing)
    );
    assert_eq!(
        shade(seen(&results[11], "cotton-1")),
        Some(Shade::TurkeyRed)
    );
    // The mordant bath is a liquor; the dye bath with lime is spent.
    assert!(matches!(
        seen(&results[1], "mordant-1"),
        DyeView::Liquor(l) if l.kind == LiquorKind::Mordant
    ));
    assert!(matches!(
        seen(&results[3], "bath-1"),
        DyeView::Liquor(l) if l.kind == LiquorKind::DyeBath && !l.coloured && !l.root_residue
    ));
    assert!(matches!(
        seen(&results[10], "bath-2"),
        DyeView::Liquor(l) if l.root_residue
    ));
    assert!(matches!(
        seen(&results[14], WASTE),
        DyeView::Liquor(l) if l.kind == LiquorKind::Waste
    ));
    // The old books on the tests.
    assert!(statements(seen(&results[4], "wash-1")).contains(&StatementCode::BluerByMilling));
    assert_eq!(
        statements(seen(&results[5], "rub-1")),
        vec![StatementCode::ProneToRub]
    );
    assert_eq!(
        statements(seen(&results[6], "light-1")),
        vec![StatementCode::LightFast]
    );
    // Balance readings follow the cloth: each step reads the sample.
    for (r, id) in [
        (&results[0], "wool-1"),
        (&results[1], "wool-1"),
        (&results[2], "wool-1"),
    ] {
        assert_eq!(r.measurements.len(), 1);
        assert_eq!(r.measurements[0].vessel, id);
    }
    assert!(results[1].measurements[0].value > results[0].measurements[0].value);
    assert!(results[2].measurements[0].value > results[1].measurements[0].value);
    assert!(cloth_mass(&lab, "wool-1") < 0.005 + 0.001);
    // The stock cloths shrink by the samples and the white test cloth.
    assert!(cloth_mass(&lab, WOOL_STOCK) < 0.100 - 0.005);
    assert!(cloth_mass(&lab, COTTON_STOCK) < 0.100 - 0.005 - 0.002);
    // Weeks of work, mostly the oiling and the light.
    assert!(lab.state().elapsed_s > (14.0 + 28.0 + 7.0) * 86_400.0);
}

#[test]
fn the_player_sees_no_composition() {
    let (_, results) = worked(7);
    for r in &results {
        let json = serde_json::to_string(&r.player_view()).unwrap();
        for hidden in [
            "substance.",
            "species.",
            "reagent:",
            "fixed:",
            "bath:",
            "fibre:",
            ROOT,
            "\"mol\"",
            "element_mol",
        ] {
            assert!(!json.contains(hidden), "{hidden} in {json}");
        }
    }
}

const ROOT: &str = "madder_root_matter";

#[test]
fn saves_replay_and_prefixes_are_exact() {
    let (lab, _) = worked(7);
    let record = lab.record();
    let text = serde_json::to_string(&record).unwrap();
    let back: ExperimentRecord = serde_json::from_str(&text).unwrap();
    assert_eq!(back, record);
    let replayed = Lab::replay(&back).unwrap();
    assert_eq!(replayed.state(), lab.state());
    let half = Lab::replay_prefix(&back, 8).unwrap();
    assert_eq!(half.record().steps, record.steps[..8].to_vec());
    // The same seed and steps give the same record.
    assert_eq!(worked(7).0.record(), record);
    // The bench alone round-trips.
    let bench: Bench = serde_json::from_str(&serde_json::to_string(lab.state()).unwrap()).unwrap();
    assert_eq!(&bench, lab.state());
    // A record whose ledger fingerprint differs (a save from an older data
    // pack) still replays.
    let old = text.replace(
        &chemifacta_core::ledger::LedgerStamp::current().content_hash,
        "an-older-ledger",
    );
    assert_ne!(old, text);
    let old: ExperimentRecord = serde_json::from_str(&old).unwrap();
    assert_eq!(Lab::replay(&old).unwrap().state(), lab.state());
}

#[test]
fn other_benches_and_older_saves_have_no_cloth() {
    let organic = organic::organic_lab(3).unwrap().record();
    let text = serde_json::to_string(&organic).unwrap();
    assert!(!text.contains("dye_samples"));
    Lab::replay(&serde_json::from_str(&text).unwrap()).unwrap();
    // A bench saved before cloths existed loads without them.
    let bench: Bench =
        serde_json::from_str(&serde_json::to_string(&Bench::default()).unwrap()).unwrap();
    assert!(bench.dye_samples.is_empty());
    // Dyeing needs the dyeing bench.
    let mut lab = organic::organic_lab(3).unwrap();
    let before = lab.state().clone();
    assert!(lab.execute(cut(Fibre::Wool, "wool-1", 5.0)).is_err());
    assert_eq!(lab.state(), &before);
}

#[test]
fn refusals_leave_the_bench_unchanged() {
    let mut lab = dyeing::dyeing_lab(11).unwrap();
    run(&mut lab, cut(Fibre::Wool, "wool-1", 5.0));
    let before = lab.record();
    let refused = |lab: &mut Lab, op: Operation, code: &str| {
        let error = lab.execute(op.clone()).unwrap_err();
        assert_eq!(refusal_code(&error), Some(code), "{op:?}: {error}");
    };
    refused(&mut lab, cut(Fibre::Wool, "wool-1", 5.0), "occupied");
    refused(&mut lab, cut(Fibre::Wool, WOOL_STOCK, 5.0), "occupied");
    refused(&mut lab, cut(Fibre::Wool, "dye-water", 5.0), "occupied");
    refused(&mut lab, cut(Fibre::Wool, "wool-2", 25.0), "piece_size");
    refused(
        &mut lab,
        mordant(WOOL_STOCK, Mordant::Alum, 0.08, 0.07, "m"),
        "no_cloth",
    );
    refused(
        &mut lab,
        mordant("nothing", Mordant::Alum, 0.08, 0.07, "m"),
        "no_cloth",
    );
    refused(
        &mut lab,
        mordant("wool-1", Mordant::Alum, 0.08, 0.07, "wool-1"),
        "occupied",
    );
    refused(
        &mut lab,
        mordant("wool-1", Mordant::Alum, 0.3, 0.07, "m"),
        "mordant_range",
    );
    refused(&mut lab, oil("wool-1", "m"), "oil_only_cotton");
    refused(
        &mut lab,
        dye("wool-1", Dyestuff::Madder, 2.0, 0.0, "b"),
        "dye_range",
    );
    refused(&mut lab, soap("wool-1", "s"), "not_dyed");
    refused(&mut lab, light("wool-1", "p", 4), "not_dyed");
    refused(&mut lab, look("dye-water"), "nothing_to_see");
    assert_eq!(lab.record(), before);
    // A dyed sample: a wrong number of weeks leaves it whole.
    run(
        &mut lab,
        dye("wool-1", Dyestuff::Madder, 0.7, 0.0, "bath-1"),
    );
    let before = lab.record();
    refused(&mut lab, light("wool-1", "p", 3), "weeks");
    refused(&mut lab, washing("wool-1", "bath-1"), "occupied");
    assert_eq!(lab.record(), before);
    // The stock cloth runs short: after the first 5 g, 100 g gives four more
    // samples of 20 g, not a fifth.
    for i in 0..4 {
        run(&mut lab, cut(Fibre::Wool, &format!("w{i}"), 20.0));
    }
    let before = lab.record();
    refused(&mut lab, cut(Fibre::Wool, "w9", 20.0), "short");
    assert_eq!(lab.record(), before);
}

/// ORG1f: a works' 20 % paste joins the bench's paste stock (20 g of
/// alizarin in 100 g), a cloth dyes from it, and the record replays.
#[test]
fn a_works_paste_joins_the_bench_stock_and_replays() {
    let elements = ElementTable::builtin().unwrap();
    let ledger = Ledger::builtin().unwrap();
    let stock = "dye-alizarin-paste";
    let mut lab = dyeing::dyeing_lab(5).unwrap();
    let mass = |lab: &Lab| {
        lab.state().organic_lots[stock]
            .mass_kg(&ledger, &elements)
            .unwrap()
    };
    let before = mass(&lab);
    let m =
        |formula: &str| chemifacta_core::alizarin_works::molar_mass(formula, &elements).unwrap();
    let receive = Operation::ReceiveDyePaste {
        alizarin_mol: 0.020 / m("C14H8O4"),
        water_mol: 0.080 / m("H2O"),
    };
    let r = run(&mut lab, receive);
    assert!((mass(&lab) - before - 0.1).abs() < 1e-12);
    let reading = r.measurements.iter().find(|x| x.vessel == stock).unwrap();
    assert!((reading.value - 0.1).abs() < 0.001, "{}", reading.value);
    // Another strength is not the bench's paste; nothing changes.
    let kept = lab.record();
    let e = lab
        .execute(Operation::ReceiveDyePaste {
            alizarin_mol: 0.010 / m("C14H8O4"),
            water_mol: 0.090 / m("H2O"),
        })
        .unwrap_err();
    assert!(e.to_string().contains("paste strength"), "{e}");
    assert_eq!(lab.record(), kept);
    // A wool sample mordanted with alum and dyed from the joined stock.
    run(&mut lab, cut(Fibre::Wool, "w", 5.0));
    run(&mut lab, mordant("w", Mordant::Alum, 0.08, 0.07, "m"));
    run(&mut lab, dye("w", Dyestuff::AlizarinPaste, 0.1, 0.0, "d"));
    assert!(mass(&lab) < before + 0.1);
    let record = lab.record();
    let text = serde_json::to_string(&record).unwrap();
    let back: ExperimentRecord = serde_json::from_str(&text).unwrap();
    assert_eq!(Lab::replay(&back).unwrap().state(), lab.state());
}
