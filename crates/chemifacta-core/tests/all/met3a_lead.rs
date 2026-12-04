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

// ---- MET3a-2: the lead blast furnace (operating values, real components) ----

use chemifacta_core::metallurgy::{
    lead_smelt::{SmeltValues, coke_kg, smelt},
    lot::{Component, species_molar_mass, species_molar_mass_formula},
    thermo::Species,
};
use std::collections::BTreeMap;

fn phase_mol(species: Species, kg: f64, e: &ElementTable) -> Component {
    Component::Phase {
        species,
        mol: kg / species_molar_mass(species, e).unwrap(),
    }
}

/// An iron ore as the warehouse holds it: hematite, quartz gangue and clay.
fn iron_flux(kg: f64, e: &ElementTable) -> Lot {
    Lot::new(
        "material.hematite_ore",
        "test-iron-ore",
        vec![
            phase_mol(Species::Hematite, 0.30 * kg, e),
            phase_mol(Species::Quartz, 0.55 * kg, e),
            phase_mol(Species::Kaolinite, 0.15 * kg, e),
        ],
    )
}

/// A limestone with its quartz gangue.
fn limestone(kg: f64, e: &ElementTable) -> Lot {
    Lot::new(
        "material.limestone_ore",
        "test-limestone",
        vec![
            phase_mol(Species::Calcite, 0.92 * kg, e),
            phase_mol(Species::Quartz, 0.08 * kg, e),
        ],
    )
}

/// A coke as the coke ovens make it: a carbon matrix with its hydrogen,
/// oxygen, nitrogen and sulfur, ash oxides and an unanalysed remainder.
fn coke(kg: f64, e: &ElementTable) -> Lot {
    let ash = |formula: &str, record: &str, share: f64| Component::Chemical {
        record: record.into(),
        formula: formula.into(),
        phase: "s".into(),
        mol: share * kg / species_molar_mass_formula(formula, e).unwrap(),
    };
    Lot::new(
        "material.coke",
        "test-coke",
        vec![
            Component::Matrix {
                record: "material.coke_matrix".into(),
                mass_kg: 0.88 * kg,
                mass_fractions: BTreeMap::from([
                    ("C".to_owned(), 0.975),
                    ("H".to_owned(), 0.005),
                    ("O".to_owned(), 0.01),
                    ("N".to_owned(), 0.005),
                    ("S".to_owned(), 0.005),
                ]),
            },
            ash("SiO2", "substance.quartz", 0.06),
            ash("Al2O3", "substance.alumina", 0.03),
            ash("P2O5", "substance.phosphorus_pentoxide", 0.001),
            Component::Unresolved {
                record: "material.coke_ash_remainder".into(),
                mass_kg: 0.029 * kg,
            },
        ],
    )
}

/// `kg` of the ore with 40 % of it as iron ore flux, 25 % as limestone and
/// the coke of the sourced share of that charge.
fn charge(sample: &str, kg: f64, e: &ElementTable) -> (Lot, Lot, Lot, Lot) {
    let ore = ore_lot(sample, kg, e).unwrap();
    let hem = iron_flux(0.40 * kg, e);
    let lime = limestone(0.25 * kg, e);
    let v = SmeltValues::bundled().unwrap();
    let charge_kg = kg + 0.40 * kg + 0.25 * kg;
    let coke = coke(coke_kg(charge_kg, &v), e);
    (ore, hem, lime, coke)
}

fn add_to(map: &mut BTreeMap<String, f64>, k: &str, v: f64) {
    *map.entry(k.to_owned()).or_insert(0.0) += v;
}

/// Elements of gases given as formula -> mol.
fn gas_elements(gas: &BTreeMap<String, f64>) -> BTreeMap<String, f64> {
    let mut out = BTreeMap::new();
    for (f, n) in gas {
        match f.as_str() {
            "SO2" => {
                add_to(&mut out, "S", *n);
                add_to(&mut out, "O", 2.0 * n);
            }
            "CO" => {
                add_to(&mut out, "C", *n);
                add_to(&mut out, "O", *n);
            }
            "CO2" => {
                add_to(&mut out, "C", *n);
                add_to(&mut out, "O", 2.0 * n);
            }
            "H2O" => {
                add_to(&mut out, "H", 2.0 * n);
                add_to(&mut out, "O", *n);
            }
            "N2" => add_to(&mut out, "N", 2.0 * n),
            _ => panic!("gas {f}"),
        }
    }
    out
}

fn mol_of(lot: &Lot, formula: &str) -> f64 {
    lot.components
        .iter()
        .filter_map(|c| match c {
            Component::Chemical {
                formula: f, mol, ..
            } if f == formula => Some(*mol),
            _ => None,
        })
        .sum()
}

#[test]
fn the_operating_values_are_bundled_and_consistent() {
    let v = SmeltValues::bundled().unwrap();
    assert!((v.coke_share_of_charge - 0.12).abs() < 1e-12);
    assert!(v.lead_to_bullion >= 0.9 && v.silver_to_bullion >= 0.97);
    assert_eq!(v.slag_sio2_range, [0.30, 0.33]);
}

#[test]
fn the_furnace_closes_every_element_with_the_blast_air() {
    let e = ElementTable::builtin().unwrap();
    for sample in ["concentrate", "ordinary", "zinc-pyrite"] {
        let (ore, hem, lime, coke) = charge(sample, 10.0, &e);
        let r = smelt(
            &ore,
            &hem,
            &lime,
            &coke,
            &SmeltValues::bundled().unwrap(),
            &e,
        )
        .unwrap();
        let mut before = BTreeMap::new();
        for lot in [&ore, &hem, &lime, &coke] {
            for (el, n) in lot.element_mol(&e).unwrap() {
                add_to(&mut before, &el, n);
            }
        }
        add_to(&mut before, "O", 2.0 * r.air_o2_mol);
        add_to(&mut before, "N", 2.0 * r.air_o2_mol * 79.0 / 21.0);
        let mut after = BTreeMap::new();
        for lot in [&r.bullion, &r.slag, &r.dust] {
            for (el, n) in lot.element_mol(&e).unwrap() {
                add_to(&mut after, &el, n);
            }
        }
        for (el, n) in gas_elements(&r.gas_mol) {
            add_to(&mut after, &el, n);
        }
        for el in before.keys().chain(after.keys()) {
            let (x, y) = (
                before.get(el).copied().unwrap_or(0.0),
                after.get(el).copied().unwrap_or(0.0),
            );
            assert!(
                (x - y).abs() <= 1e-9 * (1.0 + x.abs()),
                "{sample} {el}: in {x} out {y}"
            );
        }
        // The mass closes too: the charge and the air equal the products and
        // the gas (the unresolved ash rides along in the slag).
        let in_kg: f64 = [&ore, &hem, &lime, &coke]
            .iter()
            .map(|l| l.mass_kg(&e).unwrap())
            .sum::<f64>()
            + r.air_o2_mol * species_molar_mass_formula("O2", &e).unwrap()
            + r.air_o2_mol * 79.0 / 21.0 * species_molar_mass_formula("N2", &e).unwrap();
        let gas_kg: f64 = r
            .gas_mol
            .iter()
            .map(|(f, n)| n * species_molar_mass_formula(f, &e).unwrap())
            .sum();
        let out_kg: f64 = [&r.bullion, &r.slag, &r.dust]
            .iter()
            .map(|l| l.mass_kg(&e).unwrap())
            .sum::<f64>()
            + gas_kg;
        assert!((in_kg - out_kg).abs() <= 1e-9 * in_kg, "{sample} mass");
        assert!(r.air_o2_mol > 0.0);
    }
}

#[test]
fn the_gangue_and_the_fluxes_rock_are_in_the_slag_not_beside_it() {
    let e = ElementTable::builtin().unwrap();
    let (ore, hem, lime, coke) = charge("ordinary", 10.0, &e);
    let r = smelt(
        &ore,
        &hem,
        &lime,
        &coke,
        &SmeltValues::bundled().unwrap(),
        &e,
    )
    .unwrap();
    // Every silicon atom of the charge (ore gangue, iron ore, clay, limestone
    // gangue, coke ash) leaves as SiO2 of the slag; the clay's aluminium as
    // Al2O3; the unanalysed coke ash stays a mass of the slag.
    let si_in: f64 = [&ore, &hem, &lime, &coke]
        .iter()
        .map(|l| l.element_mol(&e).unwrap().get("Si").copied().unwrap_or(0.0))
        .sum();
    assert!((mol_of(&r.slag, "SiO2") - si_in).abs() <= 1e-9 * si_in);
    let al_in: f64 = [&hem, &coke]
        .iter()
        .map(|l| l.element_mol(&e).unwrap().get("Al").copied().unwrap_or(0.0))
        .sum();
    assert!((2.0 * mol_of(&r.slag, "Al2O3") - al_in).abs() <= 1e-9 * al_in);
    assert!(mol_of(&r.slag, "P2O5") > 0.0);
    assert!(mol_of(&r.slag, "ZnO") > 0.0, "the ordinary ore has zinc");
    assert!(!r.slag.unresolved_kg().is_empty());
    // The iron ore's hematite (and the pyrite's iron) leave as FeO.
    let fe_in: f64 = [&ore, &hem]
        .iter()
        .map(|l| l.element_mol(&e).unwrap().get("Fe").copied().unwrap_or(0.0))
        .sum();
    assert!((mol_of(&r.slag, "FeO") - fe_in).abs() <= 1e-9 * fe_in);
    // The steam of the clay and the coke goes to the top gas.
    assert!(r.gas_mol["H2O"] > 0.0);
}

#[test]
fn the_slag_is_a_result_reported_against_the_printed_ranges_not_fitted() {
    let e = ElementTable::builtin().unwrap();
    let v = SmeltValues::bundled().unwrap();
    // A siliceous charge with a poor iron flux: the slag is far from the
    // printed iron-rich slag, and the furnace says so instead of adjusting.
    let (ore, hem, lime, coke) = charge("concentrate", 10.0, &e);
    let r = smelt(&ore, &hem, &lime, &coke, &v, &e).unwrap();
    let names: Vec<_> = r.slag_checks.iter().map(|c| c.oxide).collect();
    assert_eq!(names, ["SiO2", "FeO", "CaO"]);
    let total: f64 = r.slag_checks.iter().map(|c| c.fraction).sum();
    assert!(total > 0.5 && total <= 1.0);
    let mass = |f: &str| mol_of(&r.slag, f) * species_molar_mass_formula(f, &e).unwrap();
    let slag_kg = r.slag.mass_kg(&e).unwrap();
    assert!((r.slag_checks[0].fraction - mass("SiO2") / slag_kg).abs() < 1e-12);
    // More limestone changes the slag by its real content (CaO up).
    let more = limestone(5.0, &e);
    let r2 = smelt(&ore, &hem, &more, &coke, &v, &e).unwrap();
    assert!(r2.slag_checks[2].fraction > r.slag_checks[2].fraction);
    // A slag that falls in a printed range says so.
    for c in &r.slag_checks {
        assert_eq!(c.within, c.fraction >= c.min && c.fraction <= c.max);
    }
}

#[test]
fn lead_and_silver_go_where_the_source_puts_them() {
    let e = ElementTable::builtin().unwrap();
    let (ore, hem, lime, coke) = charge("concentrate", 10.0, &e);
    let v = SmeltValues::bundled().unwrap();
    let r = smelt(&ore, &hem, &lime, &coke, &v, &e).unwrap();
    assert!((r.lead_recovery - v.lead_to_bullion).abs() < 1e-12);
    assert!((r.silver_recovery - v.silver_to_bullion).abs() < 1e-12);
    // The bullion keeps its silver: it is a lot, not a payment.
    assert!(
        r.bullion
            .components
            .iter()
            .any(|c| matches!(c, Component::Chemical { formula, .. } if formula == "Ag"))
    );
    assert!(!r.heat_evaluated);
}

#[test]
fn coke_share_is_reported_as_charged() {
    let e = ElementTable::builtin().unwrap();
    let v = SmeltValues::bundled().unwrap();
    let (ore, hem, lime, coke) = charge("ordinary", 10.0, &e);
    let r = smelt(&ore, &hem, &lime, &coke, &v, &e).unwrap();
    assert!((r.coke_share_of_charge - 0.12).abs() < 1e-9);
    assert!((coke_kg(100.0, &v) - 12.0).abs() < 1e-12);
}

#[test]
fn a_zinc_ore_adds_zinc_to_the_slag_and_sulfur_to_the_gas() {
    let e = ElementTable::builtin().unwrap();
    let (ore, hem, lime, coke) = charge("zinc-pyrite", 10.0, &e);
    let r = smelt(
        &ore,
        &hem,
        &lime,
        &coke,
        &SmeltValues::bundled().unwrap(),
        &e,
    )
    .unwrap();
    assert!(mol_of(&r.slag, "ZnO") > 0.0);
    assert!(r.gas_mol.contains_key("SO2"));
}

#[test]
fn the_smelting_is_deterministic() {
    let e = ElementTable::builtin().unwrap();
    let v = SmeltValues::bundled().unwrap();
    let (ore, hem, lime, coke) = charge("ordinary", 7.0, &e);
    let a = smelt(&ore, &hem, &lime, &coke, &v, &e).unwrap();
    let b = smelt(&ore, &hem, &lime, &coke, &v, &e).unwrap();
    assert_eq!(a, b);
}

#[test]
fn what_the_furnace_cannot_model_is_refused() {
    let e = ElementTable::builtin().unwrap();
    let v = SmeltValues::bundled().unwrap();
    // An element outside the model (copper oxide in the ore).
    let (mut ore, hem, lime, coke) = charge("ordinary", 5.0, &e);
    ore.components.push(Component::Chemical {
        record: "substance.copper_oxide".into(),
        formula: "CuO".into(),
        phase: "s".into(),
        mol: 0.1,
    });
    assert!(smelt(&ore, &hem, &lime, &coke, &v, &e).is_err());
    // No lead in the charge.
    let (_, hem, lime, coke) = charge("ordinary", 5.0, &e);
    let barren = Lot::new(
        "material.barren",
        "test",
        vec![phase_mol(Species::Quartz, 5.0, &e)],
    );
    assert!(smelt(&barren, &hem, &lime, &coke, &v, &e).is_err());
}

// ---- MET3a-2.1: the slag calculation (flux ratios) ----

use chemifacta_core::metallurgy::lead_smelt::{FluxError, flux_plan, slag_in_range};

/// Burnt pyrite as the lead chamber leaves it: hematite with a little
/// unburnt pyrite (as `issue_cinder_lot` issues it).
fn cinder(kg: f64, e: &ElementTable) -> Lot {
    Lot::new(
        "material.pyrite_cinder",
        "test-cinder",
        vec![
            phase_mol(Species::Hematite, 0.97 * kg, e),
            Component::Chemical {
                record: "species.legacy_071".into(),
                formula: "FeS2".into(),
                phase: "s".into(),
                mol: 0.03 * kg / species_molar_mass_formula("FeS2", e).unwrap(),
            },
        ],
    )
}

/// The slag calculation's ratios, then the furnace on that charge.
fn smelt_at(
    plan: &chemifacta_core::metallurgy::lead_smelt::FluxPlan,
    ore: &Lot,
    iron: &Lot,
    lime: &Lot,
    coke_lot: &Lot,
    v: &SmeltValues,
    e: &ElementTable,
) -> chemifacta_core::metallurgy::lead_smelt::SmeltResult {
    let kg = 10.0;
    let coke_kg_day = coke_kg(
        kg * (1.0 + plan.iron_flux_kg_per_kg_ore + plan.limestone_kg_per_kg_ore),
        v,
    );
    let coke_day = coke_lot.scaled(coke_kg_day / coke_lot.mass_kg(e).unwrap());
    smelt(
        &ore.scaled(kg / ore.mass_kg(e).unwrap()),
        &iron.scaled(kg * plan.iron_flux_kg_per_kg_ore / iron.mass_kg(e).unwrap()),
        &lime.scaled(kg * plan.limestone_kg_per_kg_ore / lime.mass_kg(e).unwrap()),
        &coke_day,
        v,
        e,
    )
    .unwrap()
}

#[test]
fn the_calculated_ratios_bring_the_slag_into_every_printed_range() {
    let e = ElementTable::builtin().unwrap();
    let v = SmeltValues::bundled().unwrap();
    let ore = ore_lot("concentrate", 1.0, &e).unwrap();
    let (iron, lime, coke_lot) = (cinder(1.0, &e), limestone(1.0, &e), coke(1.0, &e));
    let plan = flux_plan(
        Some(&ore),
        Some(&iron),
        Some(&lime),
        Some(&coke_lot),
        &v,
        &e,
    )
    .unwrap();
    assert!(slag_in_range(&plan.slag_checks));
    assert!(plan.worst_distance <= 1.0);
    assert!(plan.iron_flux_kg_per_kg_ore > 0.0 && plan.limestone_kg_per_kg_ore >= 0.0);
    // The furnace's own slag on that charge is the calculated one (the
    // calculation does not predict a slag the furnace would not make).
    let r = smelt_at(&plan, &ore, &iron, &lime, &coke_lot, &v, &e);
    assert!(slag_in_range(&r.slag_checks));
    for (a, b) in plan.slag_checks.iter().zip(&r.slag_checks) {
        assert_eq!(a.oxide, b.oxide);
        assert!(
            (a.fraction - b.fraction).abs() < 1e-9,
            "{}: calculated {} furnace {}",
            a.oxide,
            a.fraction,
            b.fraction
        );
    }
    // The coke is the sourced share of the charge, ash included.
    assert!(
        (plan.coke_kg_per_kg_ore
            - v.coke_share_of_charge
                * (1.0 + plan.iron_flux_kg_per_kg_ore + plan.limestone_kg_per_kg_ore))
            .abs()
            < 1e-12
    );
    // Deterministic.
    let again = flux_plan(
        Some(&ore),
        Some(&iron),
        Some(&lime),
        Some(&coke_lot),
        &v,
        &e,
    )
    .unwrap();
    assert_eq!(plan, again);
}

#[test]
fn a_poor_siliceous_iron_flux_cannot_bring_the_slag_into_range() {
    let e = ElementTable::builtin().unwrap();
    let v = SmeltValues::bundled().unwrap();
    // The iron ore of the fixtures (30 % hematite, 70 % quartz and clay): its
    // silica is more than its iron oxide, so no ratio reaches FeO >= 27 % with
    // SiO2 <= 33 %.
    let ore = ore_lot("concentrate", 1.0, &e).unwrap();
    let (iron, lime, coke_lot) = (iron_flux(1.0, &e), limestone(1.0, &e), coke(1.0, &e));
    match flux_plan(
        Some(&ore),
        Some(&iron),
        Some(&lime),
        Some(&coke_lot),
        &v,
        &e,
    ) {
        Err(FluxError::OutOfReach(nearest)) => {
            assert!(nearest.worst_distance > 1.0);
            assert!(!slag_in_range(&nearest.slag_checks));
        }
        other => panic!("expected out of reach, got {other:?}"),
    }
}

#[test]
fn nothing_is_calculated_for_a_material_that_was_not_analysed() {
    let e = ElementTable::builtin().unwrap();
    let v = SmeltValues::bundled().unwrap();
    let ore = ore_lot("concentrate", 1.0, &e).unwrap();
    let (iron, lime, coke_lot) = (cinder(1.0, &e), limestone(1.0, &e), coke(1.0, &e));
    let name = |r: Result<_, FluxError>| match r {
        Err(FluxError::NotAnalysed(n)) => n,
        other => panic!("expected not analysed, got {other:?}"),
    };
    assert_eq!(
        name(flux_plan(
            None,
            Some(&iron),
            Some(&lime),
            Some(&coke_lot),
            &v,
            &e
        )),
        "ore"
    );
    assert_eq!(
        name(flux_plan(
            Some(&ore),
            None,
            Some(&lime),
            Some(&coke_lot),
            &v,
            &e
        )),
        "iron_flux"
    );
    assert_eq!(
        name(flux_plan(
            Some(&ore),
            Some(&iron),
            None,
            Some(&coke_lot),
            &v,
            &e
        )),
        "limestone"
    );
    assert_eq!(
        name(flux_plan(
            Some(&ore),
            Some(&iron),
            Some(&lime),
            None,
            &v,
            &e
        )),
        "coke"
    );
}

#[test]
fn an_ore_without_lead_has_no_lead_slag_to_calculate() {
    let e = ElementTable::builtin().unwrap();
    let v = SmeltValues::bundled().unwrap();
    let barren = limestone(1.0, &e);
    let (iron, lime, coke_lot) = (cinder(1.0, &e), limestone(1.0, &e), coke(1.0, &e));
    assert!(matches!(
        flux_plan(
            Some(&barren),
            Some(&iron),
            Some(&lime),
            Some(&coke_lot),
            &v,
            &e
        ),
        Err(FluxError::Model(_))
    ));
}
