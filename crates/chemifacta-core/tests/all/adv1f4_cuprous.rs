//! ADV1f-4: the sourced rows of cuprite, which oxide the air gives, and the balances of the
//! reactions of the cuprous oxide model.

use chemifacta_core::{
    cuprous::{
        Amounts, Cs, OxideThermo, TestReagent, cuprous_params, dissolution_test, hydrogen_reduce,
        oxidize, reduce,
    },
    element::ElementTable,
    ledger::Ledger,
};

/// Printed -(G-H298)/T of cuprite (B2131 printed p.189), as a check of the transcription.
const PRINTED_GIBBS_FUNCTION: [(f64, f64); 5] = [
    (298.15, 92.40),
    (500.0, 99.79),
    (800.0, 116.95),
    (1200.0, 137.68),
    (1500.0, 151.16),
];

#[test]
fn the_cuprite_rows_agree_with_the_printed_gibbs_function() {
    let ledger = Ledger::builtin().unwrap();
    let at = |q: &str, t: f64| {
        let p = ledger.property(&format!("usgs.cuprite.{q}")).unwrap();
        p.values
            .as_chunks::<2>()
            .0
            .iter()
            .find(|r| r[0] == t)
            .unwrap()[1]
    };
    for (t, printed) in PRINTED_GIBBS_FUNCTION {
        let computed = at("entropy", t) - at("enthalpy_increment", t) / t;
        assert!(
            (computed - printed).abs() < 0.03,
            "{t}: {computed} {printed}"
        );
    }
}

#[test]
fn the_black_oxide_stands_in_air_up_to_about_1310_kelvin() {
    let t = OxideThermo::builtin().unwrap();
    assert!(t.black_is_stable(1273.15, 0.21).unwrap());
    assert!(t.black_is_stable(1300.0, 0.21).unwrap());
    assert!(!t.black_is_stable(1320.0, 0.21).unwrap());
}

fn same_elements(a: &Amounts, b: &Amounts, exchange: &[(&str, f64)]) {
    let e = ElementTable::builtin().unwrap();
    let (before, after) = (a.element_mol(&e).unwrap(), b.element_mol(&e).unwrap());
    for k in before.keys().chain(after.keys()) {
        let x = before.get(k).copied().unwrap_or(0.0)
            + exchange
                .iter()
                .filter(|(n, _)| n == k)
                .map(|(_, v)| v)
                .sum::<f64>();
        let y = after.get(k).copied().unwrap_or(0.0);
        assert!((x - y).abs() <= 1e-12 + 1e-9 * x.abs(), "{k}: {x} {y}");
    }
}

fn amounts(parts: &[(Cs, f64)]) -> Amounts {
    let mut a = Amounts::default();
    for (s, n) in parts {
        a.add(*s, *n);
    }
    a
}

#[test]
fn the_sugar_reduction_keeps_elements_and_charge() {
    let mix = amounts(&[
        (Cs::CopperTwo, 0.02),
        (Cs::Sulfate, 0.02),
        (Cs::SodiumIon, 0.20),
        (Cs::PotassiumIon, 0.06),
        (Cs::Tartrate, 0.03),
        (Cs::Hydroxide, 0.20),
        (Cs::Sugar, 0.002),
        (Cs::Water, 8.0),
    ]);
    assert!(mix.net_charge().abs() < 1e-12);
    for (t, s) in [(298.15, 3600.0), (353.15, 600.0), (373.15, 7200.0)] {
        let (after, report) = reduce(&mix, t, s).unwrap();
        same_elements(&mix, &after, &[]);
        assert!(after.net_charge().abs() < 1e-12);
        // Five copper to a hexose, and the sugar is what runs out.
        assert!(report.reduced_mol <= 0.01 * (1.0 + 1e-12));
        assert!(after.0.values().all(|n| *n >= 0.0));
    }
}

#[test]
fn the_furnace_takes_the_oxygen_it_reports() {
    let plate = amounts(&[(Cs::Copper, 0.787)]);
    for (t, s, quench) in [
        (773.15, 3600.0, true),
        (1273.15, 600.0, false),
        (1350.0, 600.0, true),
    ] {
        let (after, report) = oxidize(&plate, t, s, quench).unwrap();
        same_elements(&plate, &after, &[("O", 2.0 * report.oxygen_mol)]);
        assert!(report.oxygen_mol > 0.0 && report.heat_release_j > 0.0);
        assert!(report.black_m <= report.scale_m);
    }
    // A thin plate left long is oxidised through and no further.
    let p = cuprous_params().unwrap().oxidation;
    let thin = amounts(&[(Cs::Copper, 0.001)]);
    let (after, _) = oxidize(&thin, p.maximum_k, p.maximum_s, true).unwrap();
    assert_eq!(after.get(Cs::Copper), 0.0);
    assert!(oxidize(&after, 1273.15, 60.0, true).is_err());
}

#[test]
fn the_tubes_and_the_hydrogen_keep_elements_and_charge() {
    let e = ElementTable::builtin().unwrap();
    let sample = amounts(&[
        (Cs::Copper, 2e-4),
        (Cs::CuprousOxide, 4e-4),
        (Cs::CupricOxide, 2e-4),
        (Cs::CuprousHydrate, 2e-4),
        (Cs::CupricHydroxide, 2e-4),
    ]);
    let water = amounts(&[(Cs::Water, 5.0)]);
    for (reagent, which) in [
        (
            amounts(&[
                (Cs::HydrogenIon, 0.04),
                (Cs::Sulfate, 0.02),
                (Cs::Water, 1.0),
            ]),
            TestReagent::SulfuricAcid,
        ),
        (
            amounts(&[
                (Cs::HydrogenIon, 0.1),
                (Cs::Chloride, 0.1),
                (Cs::Water, 0.8),
            ]),
            TestReagent::HydrochloricAcid,
        ),
        (
            amounts(&[(Cs::Ammonia, 0.1), (Cs::Water, 1.0)]),
            TestReagent::Ammonia,
        ),
    ] {
        let (tube, report) = dissolution_test(&sample, &reagent, &water, &e).unwrap();
        assert_eq!(report.reagent, which);
        let mut before = sample.clone();
        before.merge(&reagent);
        before.merge(&water);
        same_elements(&before, &tube, &[("O", 2.0 * report.oxygen_mol)]);
        assert!(tube.net_charge().abs() < 1e-12, "{which:?}");
    }
    let (residue, report) = hydrogen_reduce(&sample, 723.15).unwrap();
    let exchange: Vec<(&str, f64)> = report
        .exchange_mol
        .iter()
        .map(|(k, v)| (k.as_str(), *v))
        .collect();
    same_elements(&sample, &residue, &exchange);
    // No sourced heat for the hydrates.
    assert!(report.heat_release_j.is_none());
    let dry = amounts(&[(Cs::CuprousOxide, 1.0)]);
    let heat = hydrogen_reduce(&dry, 723.15).unwrap().1.heat_release_j;
    // Cu2O + H2 -> 2 Cu + H2O(g): about 71 kJ given off (B2131).
    assert!((heat.unwrap() - 71_200.0).abs() < 300.0, "{heat:?}");
}
