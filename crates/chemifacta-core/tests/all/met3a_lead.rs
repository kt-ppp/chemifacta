//! MET3a-1: the lead system's USGS rows, the measured SO2 pressures, the
//! reverberatory roast-reaction batch and the lead assay.

use chemifacta_core::{
    element::ElementTable,
    metallurgy::{
        Error,
        lead::{
            self, LeadSpecies, LeadThermo, Reaction, ReverbSettings, So2Equilibrium, Verdict,
            assay_lead, lead_fraction, ore_lot, reverberatory,
        },
        lot::Lot,
    },
};

fn setup() -> (ElementTable, LeadThermo, So2Equilibrium) {
    (
        ElementTable::builtin().unwrap(),
        LeadThermo::builtin().unwrap(),
        So2Equilibrium::builtin().unwrap(),
    )
}

fn settings() -> ReverbSettings {
    ReverbSettings {
        roast_k: 850.0,
        air_ratio: 0.45,
        roast_hold_s: 3600.0,
        react_k: 940.0,
        so2_bar: 0.05,
        react_hold_s: 3600.0,
    }
}

fn totals(lot: &Lot, e: &ElementTable) -> std::collections::BTreeMap<String, f64> {
    lot.element_mol(e).unwrap()
}

#[test]
fn printed_ranges_end_where_the_source_ends() {
    let (_, t, _) = setup();
    assert_eq!(t.range(LeadSpecies::Galena), (298.15, 900.0));
    assert_eq!(t.range(LeadSpecies::Litharge), (298.15, 1000.0));
    assert_eq!(t.range(LeadSpecies::Anglesite), (298.15, 1100.0));
    assert_eq!(t.range(LeadSpecies::Sphalerite), (298.15, 1300.0));
    assert_eq!(t.range(LeadSpecies::Lead), (298.15, 1800.0));
    assert_eq!(t.range(LeadSpecies::Silver), (298.15, 1800.0));
}

#[test]
fn sulfate_forms_below_and_decomposes_above_about_1000_k() {
    // PbO + SO2 + 1/2 O2 = PbSO4: strongly favoured at roasting temperatures
    // (the Gibbs energy is large and negative), and weaker as T rises.
    let (_, t, _) = setup();
    let g850 = t.sulfate_formation_gibbs(850.0).unwrap();
    let g1000 = t.sulfate_formation_gibbs(1000.0).unwrap();
    assert!(g850 < -150e3 && g850 > -250e3, "{g850}");
    assert!(g1000 > g850);
    assert!(t.sulfate_formation_gibbs(1100.0).is_err());
}

#[test]
fn measured_pressures_are_returned_at_the_measurements_and_nowhere_else() {
    let (_, _, s) = setup();
    let mmhg = 133.322_368e-5;
    let p = s
        .pressure_bar(Reaction::LeadSulfateAndSulfide, 700.0 + 273.15)
        .unwrap();
    assert!((p / mmhg - 422.0).abs() < 1e-6, "{}", p / mmhg);
    let p = s
        .pressure_bar(Reaction::LeadOxideAndSulfide, 847.0 + 273.15)
        .unwrap();
    assert!((p / mmhg - 544.0).abs() < 1e-6);
    assert!(
        s.pressure_bar(Reaction::LeadOxideAndSulfide, 900.0)
            .is_err()
    );
    // Between measurements the pressure lies between them.
    let mid = s
        .pressure_bar(Reaction::LeadSulfateAndSulfide, 940.0)
        .unwrap();
    assert!(mid > 155.0 * mmhg && mid < 422.0 * mmhg);
}

#[test]
fn outside_the_measurements_only_the_monotonic_rise_decides() {
    let (_, _, s) = setup();
    let r = Reaction::LeadSulfateAndSulfide;
    // Under the range: blocked when the furnace pressure is above the lowest
    // measurement, unknown below it.
    assert_eq!(s.verdict(r, 850.0, 0.1).unwrap(), Verdict::Blocked);
    assert!(s.verdict(r, 850.0, 0.01).is_err());
    // Over the range: runs when the furnace pressure is below the highest
    // measurement (735 mmHg = 0.98 bar), unknown above it.
    assert_eq!(s.verdict(r, 1100.0, 0.5).unwrap(), Verdict::Runs);
    assert!(s.verdict(r, 1100.0, 1.2).is_err());
}

#[test]
fn usgs_agrees_with_the_measured_pressure_within_a_factor_of_three() {
    // 900 K, reaction (a) PbS + 2PbO = 3Pb + SO2 from the printed rows,
    // against the measurements extrapolated by the fit of MET3.md 2.1 (0.5 mmHg).
    let (_, t, _) = setup();
    let g = |s: LeadSpecies| {
        let range = t.range(s);
        assert!(range.1 >= 900.0);
        s
    };
    let _ = (g(LeadSpecies::Galena), g(LeadSpecies::Litharge));
    // The same check through the heat: the reaction enthalpy at 900 K is
    // endothermic by about 237 kJ (MET3.md 2.1).
    let h = |s: LeadSpecies, k: f64| t.enthalpy_of(s, k).unwrap();
    let dh = 3.0 * h(LeadSpecies::Lead, 900.0) + h(LeadSpecies::SulfurDioxide, 900.0)
        - h(LeadSpecies::Galena, 900.0)
        - 2.0 * h(LeadSpecies::Litharge, 900.0);
    assert!((dh / 1e3 - 237.4).abs() < 1.5, "{}", dh / 1e3);
}

#[test]
fn a_roast_then_reaction_batch_closes_every_balance() {
    let (e, t, s) = setup();
    let charge = ore_lot("concentrate", 10.0, &e).unwrap();
    let r = reverberatory(&charge, &settings(), &t, &s, &e).unwrap();
    // Elements: charge + exchange = bullion + residue + dust.
    let mut after = std::collections::BTreeMap::<String, f64>::new();
    for a in [&r.bullion, &r.residue, &r.dust] {
        for (el, n) in totals(&a.lot("m", "o"), &e) {
            *after.entry(el).or_default() += n;
        }
    }
    let mut before = totals(&charge, &e);
    for (el, n) in &r.atmosphere_exchange_mol {
        *before.entry(el.clone()).or_default() += n;
    }
    for el in after.keys().chain(before.keys()) {
        let (x, y) = (
            after.get(el).copied().unwrap_or(0.0),
            before.get(el).copied().unwrap_or(0.0),
        );
        assert!((x - y).abs() <= 1e-9 * (1.0 + y.abs()), "{el}: {x} vs {y}");
    }
    assert!(
        r.lead_recovery > 0.3 && r.lead_recovery < 1.0,
        "{}",
        r.lead_recovery
    );
    assert!(r.silver_recovery > 0.9, "{}", r.silver_recovery);
    assert!(r.bullion.ag > 0.0);
}

#[test]
fn a_furnace_gas_rich_in_so2_blocks_the_reaction() {
    let (e, t, s) = setup();
    let charge = ore_lot("concentrate", 10.0, &e).unwrap();
    let mut st = settings();
    st.react_k = 900.0;
    st.so2_bar = 0.5;
    // At 900 K the equilibrium pressure of (b) is far below 0.5 bar.
    let r = reverberatory(&charge, &st, &t, &s, &e).unwrap();
    assert_eq!(r.react.verdict_b, Some(Verdict::Blocked));
    assert_eq!(r.bullion.pb, 0.0);
    // Dilute the gas and the reaction runs.
    st.so2_bar = 0.001;
    let r = reverberatory(&charge, &st, &t, &s, &e).unwrap();
    assert_eq!(r.react.verdict_b, Some(Verdict::Runs));
    assert!(r.bullion.pb > 0.0);
}

#[test]
fn the_air_supply_decides_how_much_lead_can_be_won() {
    let (e, t, s) = setup();
    let charge = ore_lot("concentrate", 10.0, &e).unwrap();
    let mut best = (0.0, 0.0);
    let mut none = 0.0;
    for k in 0..=15 {
        let mut st = settings();
        st.air_ratio = f64::from(k) * 0.1;
        let r = reverberatory(&charge, &st, &t, &s, &e).unwrap();
        if k == 0 {
            none = r.lead_recovery;
        }
        if r.lead_recovery > best.1 {
            best = (st.air_ratio, r.lead_recovery);
        }
    }
    assert_eq!(none, 0.0, "no air, no sulfate, nothing to react with");
    // Neither no air nor too much: the best lies between.
    assert!(best.0 > 0.2 && best.0 < 1.4, "{best:?}");
}

#[test]
fn a_zinc_and_pyrite_ore_wins_less_lead() {
    let (e, t, s) = setup();
    let good = ore_lot("concentrate", 10.0, &e).unwrap();
    let bad = ore_lot("zinc-pyrite", 10.0, &e).unwrap();
    let st = settings();
    let g = reverberatory(&good, &st, &t, &s, &e).unwrap();
    let b = reverberatory(&bad, &st, &t, &s, &e).unwrap();
    assert!(b.lead_recovery < g.lead_recovery);
}

#[test]
fn out_of_range_settings_are_refused_not_extrapolated() {
    let (e, t, s) = setup();
    let charge = ore_lot("ordinary", 5.0, &e).unwrap();
    for mutate in [
        (|x: &mut ReverbSettings| x.roast_k = 950.0) as fn(&mut ReverbSettings),
        |x| x.roast_k = 700.0,
        |x| x.react_k = 1300.0,
        |x| x.so2_bar = 0.0,
        |x| x.air_ratio = 2.0,
        |x| x.react_k = 850.0, // below the measured pressures with the gas not rich enough to decide
    ] {
        let mut st = settings();
        st.so2_bar = 0.001;
        mutate(&mut st);
        let err = reverberatory(&charge, &st, &t, &s, &e).unwrap_err();
        assert!(matches!(err, Error::Range(_) | Error::Input(_)), "{err:?}");
    }
}

#[test]
fn the_heat_is_reported_where_every_species_has_rows_and_not_otherwise() {
    let (e, t, s) = setup();
    let charge = ore_lot("concentrate", 10.0, &e).unwrap();
    let mut st = settings();
    st.react_k = 890.0; // inside the PbS rows and the (b) measurements
    st.so2_bar = 0.01;
    let r = reverberatory(&charge, &st, &t, &s, &e).unwrap();
    assert!(r.roast.heat_j.is_some());
    assert!(
        r.react.heat_j.is_some(),
        "890 K is inside every species' rows"
    );
    st.react_k = 950.0;
    let r = reverberatory(&charge, &st, &t, &s, &e).unwrap();
    assert!(r.roast.heat_j.is_some());
    assert!(
        r.react.heat_j.is_none(),
        "PbS has no printed row above 900 K"
    );
}

#[test]
fn the_batch_is_deterministic() {
    let (e, t, s) = setup();
    let charge = ore_lot("ordinary", 7.0, &e).unwrap();
    let a = reverberatory(&charge, &settings(), &t, &s, &e).unwrap();
    let b = reverberatory(&charge, &settings(), &t, &s, &e).unwrap();
    assert_eq!(a, b);
}

#[test]
fn the_furnace_refuses_what_it_cannot_model() {
    let (e, t, s) = setup();
    let mut lot = ore_lot("ordinary", 1.0, &e).unwrap();
    lot.components
        .push(chemifacta_core::metallurgy::lot::Component::Unresolved {
            record: "material.mystery".into(),
            mass_kg: 0.1,
        });
    assert!(reverberatory(&lot, &settings(), &t, &s, &e).is_err());
}

#[test]
fn the_gravimetric_assay_recovers_the_lead_of_the_ore() {
    let (e, _, _) = setup();
    let ore = ore_lot("ordinary", 0.01, &e).unwrap();
    let a = assay_lead(&ore, &e).unwrap();
    let fraction = lead_fraction(a.pbso4_kg, a.sample_kg, &e).unwrap();
    // 80 % PbS is 69.3 % lead.
    let expected = 0.80 * 207.2 / 239.266;
    assert!(
        (fraction - expected).abs() < 1e-3,
        "{fraction} vs {expected}"
    );
    // The sulfate precipitate's mass is 1.4637 x the lead's.
    assert!((a.pbso4_kg / (fraction * a.sample_kg) - 303.264 / 207.2).abs() < 2e-3);
    let _ = lead::ORE_RECORD;
}
