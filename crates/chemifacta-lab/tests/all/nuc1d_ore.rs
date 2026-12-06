//! NUC1d: the uranium ore chemistry on the radiation bench.

use chemifacta_core::element::ElementTable;
use chemifacta_core::metallurgy::lot::{Component, Lot, species_molar_mass_formula};
use chemifacta_core::nuclear::NuclideTable;
use chemifacta_core::nuclear::measure::Setup;
use chemifacta_core::nuclear::ore::OreSeries;
use chemifacta_core::nuclear::radiochem::OreStep;
use chemifacta_lab::{
    Lab, Operation,
    nuclear::{self, GEIGER_COUNTER},
};

fn run(lab: &mut Lab, op: Operation) -> chemifacta_lab::StepResult {
    lab.execute(op).unwrap()
}

fn chemical(el: &ElementTable, formula: &str, kg: f64) -> Component {
    Component::Chemical {
        record: format!("test.{formula}"),
        formula: formula.into(),
        phase: "s".into(),
        mol: kg / species_molar_mass_formula(formula, el).unwrap(),
    }
}

/// 10 mg of uranium ore, 10 % uraninite, series at equilibrium (a gram would
/// saturate the counter).
fn ore() -> Lot {
    let el = ElementTable::builtin().unwrap();
    let t = NuclideTable::builtin().unwrap();
    Lot::new(
        "material.uraninite_ore",
        "test",
        vec![chemical(&el, "UO2", 1e-6), chemical(&el, "SiO2", 9e-6)],
    )
    .with_series_nuclides(&t, OreSeries::Uranium, &el)
    .unwrap()
}

fn uo2_mol(lot: &Lot) -> f64 {
    chemifacta_core::nuclear::radiochem::mol_of(lot, "UO2")
}

fn bench(seed: u64) -> Lab {
    let mut lab = nuclear::nuclear_lab(seed).unwrap();
    run(
        &mut lab,
        Operation::InstallNuclearDetector {
            instrument: GEIGER_COUNTER.into(),
        },
    );
    run(
        &mut lab,
        Operation::ReceiveNuclearLot {
            into: "ore".into(),
            lot: Box::new(ore()),
        },
    );
    lab
}

/// Counts for `seconds`; right after a step the short-lived products are
/// growing back, so the window must be short or the bench refuses it.
fn count(lab: &mut Lab, sample: &str, seconds: f64) -> f64 {
    let r = run(
        lab,
        Operation::MeasureNuclearSample {
            instrument: GEIGER_COUNTER.into(),
            sample: sample.into(),
            setup: Setup::default(),
            seconds,
        },
    );
    r.measurements[0].value
}

fn leach(lab: &mut Lab) {
    let u = uo2_mol(&ore());
    run(
        lab,
        Operation::RunOreStep {
            step: OreStep::LeachUranium {
                sulfuric_mol: 3.0 * u,
                oxidant_mol: 1.2 * u,
                water_kg: 0.00005,
            },
            from: "ore".into(),
            liquid: "liquor".into(),
            solid: "residue".into(),
            gas: "gas".into(),
        },
    );
}

#[test]
fn an_ore_is_leached_and_counted_and_the_record_replays() {
    let mut lab = bench(1904);
    let ore_rate = count(&mut lab, "ore", 300.0);
    assert!(ore_rate > 0.0);
    leach(&mut lab);
    // Protactinium-234m (70 s) that was parted from its thorium decays at once;
    // an hour later the readings are steady enough to count.
    run(&mut lab, Operation::WaitNuclear { seconds: 3600.0 });
    // The ore is used up; the liquor and the residue are lots on the bench.
    let nb = lab.state().nuclear.as_ref().unwrap();
    assert!(nb.lot("ore").is_none());
    assert!(nb.lot("liquor").is_some() && nb.lot("residue").is_some());
    let (liquor, residue) = (
        count(&mut lab, "liquor", 10.0),
        count(&mut lab, "residue", 10.0),
    );
    assert!(liquor >= 0.0 && residue >= 0.0);
    // A long window on a lot whose products are growing back is refused.
    let e = lab
        .execute(Operation::MeasureNuclearSample {
            instrument: GEIGER_COUNTER.into(),
            sample: "residue".into(),
            setup: Setup::default(),
            seconds: 3.0e5,
        })
        .unwrap_err()
        .to_string();
    assert!(e.contains("measure."), "{e}");
    // The record replays to the same state and the same bytes.
    let replayed = Lab::replay(&lab.record()).unwrap();
    assert_eq!(replayed.state(), lab.state());
    assert_eq!(
        serde_json::to_string(&replayed.record()).unwrap(),
        serde_json::to_string(&lab.record()).unwrap()
    );
    // The same seed and steps give the same record.
    let mut other = bench(1904);
    count(&mut other, "ore", 300.0);
    leach(&mut other);
    run(&mut other, Operation::WaitNuclear { seconds: 3600.0 });
    count(&mut other, "liquor", 10.0);
    count(&mut other, "residue", 10.0);
    assert_eq!(
        serde_json::to_string(&other.record()).unwrap(),
        serde_json::to_string(&lab.record()).unwrap()
    );
}

#[test]
fn the_lots_keep_decaying_while_the_bench_waits() {
    let mut lab = bench(7);
    leach(&mut lab);
    let before = lab
        .state()
        .nuclear
        .as_ref()
        .unwrap()
        .lot("residue")
        .unwrap()
        .clone();
    run(
        &mut lab,
        Operation::WaitNuclear {
            seconds: 30.0 * 86_400.0,
        },
    );
    let after = lab
        .state()
        .nuclear
        .as_ref()
        .unwrap()
        .lot("residue")
        .unwrap()
        .clone();
    assert_ne!(before, after);
    // The radium of the residue has grown its radon again within the month.
    let inv = after.nuclides.as_ref().unwrap();
    assert!(inv.amount("Rn-222") > 0.0);
}

#[test]
fn refusals_change_nothing_and_carry_keys() {
    let mut lab = bench(3);
    let before = lab.state().clone();
    // A name already taken, an unknown lot, a step the ore cannot take.
    let taken = Operation::RunOreStep {
        step: OreStep::LeachUranium {
            sulfuric_mol: 1.0,
            oxidant_mol: 1.0,
            water_kg: 1.0,
        },
        from: "ore".into(),
        liquid: "ore".into(),
        solid: "b".into(),
        gas: "c".into(),
    };
    let unknown = Operation::RunOreStep {
        step: OreStep::DissolveResidue {
            hcl_mol: 1.0,
            water_kg: 1.0,
        },
        from: "nothing".into(),
        liquid: "a".into(),
        solid: "b".into(),
        gas: "c".into(),
    };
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
    for op in [taken, unknown, wrong] {
        let e = lab.execute(op).unwrap_err().to_string();
        assert!(e.contains("measure.") || e.contains("radiochem."), "{e}");
        assert_eq!(lab.state(), &before);
    }
    // A lot without nuclides cannot be received.
    let plain = Lot::new("material.hematite_ore", "t", vec![]);
    let e = lab
        .execute(Operation::ReceiveNuclearLot {
            into: "plain".into(),
            lot: Box::new(plain),
        })
        .unwrap_err()
        .to_string();
    assert!(e.contains("measure."), "{e}");
}

#[test]
fn a_bench_without_lots_keeps_its_bytes() {
    let lab = nuclear::nuclear_lab(5).unwrap();
    let json = serde_json::to_string(lab.state()).unwrap();
    assert!(!json.contains("\"lots\""), "{json}");
}
