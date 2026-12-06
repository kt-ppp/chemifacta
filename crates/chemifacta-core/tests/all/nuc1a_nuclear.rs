//! NUC1a: decay core. Checks the table against NUBASE2020 values read from the
//! source file, the exact decay against closed forms, and conservation.

use chemifacta_core::nuclear::{
    AVOGADRO, DecayKind, DecayPropagator, NuclearError, NuclideInventory, NuclideTable,
};

const DAY: f64 = 86_400.0;
const YEAR: f64 = 31_557_600.0;

fn rel(a: f64, b: f64) -> f64 {
    ((a - b) / b).abs()
}

fn table() -> std::sync::Arc<NuclideTable> {
    NuclideTable::builtin().unwrap()
}

#[test]
fn table_matches_nubase2020_and_stays_in_scope() {
    let t = table();
    assert_eq!(t.len(), 50);
    assert_eq!(t.license, "CC BY 3.0");
    assert!(t.citation.contains("Kondev"));
    // Half-lives read from nubase_4.mas20.txt (2026-12-06), in seconds.
    for (id, years_or_s, unit) in [
        ("U-238", 4.463e9, YEAR),
        ("U-235", 704e6, YEAR),
        ("U-234", 245.5e3, YEAR),
        ("Th-232", 14.0e9, YEAR),
        ("Th-230", 75.4e3, YEAR),
        ("Ra-226", 1.600e3, YEAR),
        ("Ra-228", 5.75, YEAR),
        ("Pb-210", 22.20, YEAR),
        ("Rn-222", 3.8215, DAY),
        ("Ra-224", 3.6316, DAY),
        ("Th-234", 24.107, DAY),
        ("Po-210", 138.376, DAY),
        ("Po-218", 3.097, 60.0),
        ("Pa-234m", 1.159, 60.0),
        ("K-40", 1.248e9, YEAR),
        ("Rb-87", 49.7e9, YEAR),
        ("C-14", 5.70e3, YEAR),
    ] {
        let n = t.get(id).unwrap();
        assert!(
            rel(n.half_life_s.unwrap(), years_or_s * unit) < 1e-9,
            "{id}"
        );
    }
    for id in [
        "Pb-206", "Pb-207", "Pb-208", "He-4", "N-14", "Ar-40", "Ca-40", "Sr-87",
    ] {
        assert!(t.get(id).unwrap().is_stable(), "{id}");
    }
    // Scope: nothing above uranium, nothing about fission.
    for n in t.nuclides() {
        assert!(n.z <= 92, "{}", n.id);
        assert!(n.omitted_percent <= 0.03, "{}", n.id);
        if !n.is_stable() {
            let sum: f64 = n.modes.iter().map(|m| m.fraction).sum();
            assert!((sum - 1.0).abs() < 1e-12, "{}", n.id);
            for m in &n.modes {
                assert!(m.q_kev > 0.0);
            }
        }
    }
    // Alpha Q values from the atomic mass excesses (AME2020), MeV.
    let q = |id: &str| t.get(id).unwrap().modes[0].q_kev / 1e3;
    assert!((q("U-238") - 4.2698).abs() < 1e-3);
    assert!((q("Ra-226") - 4.8707).abs() < 1e-3);
    assert!((q("Rn-222") - 5.5904).abs() < 1e-3);
    assert!((q("Po-214") - 7.8335).abs() < 1e-3);
    assert_eq!(t.get("Ra-226").unwrap().modes[0].kind, DecayKind::Alpha);
    // Branches that exist but whose daughters are outside the table.
    assert!((t.get("Po-218").unwrap().omitted_percent - 0.02).abs() < 1e-9);
    let ac = t.get("Ac-227").unwrap();
    assert_eq!(ac.modes.len(), 2);
}

#[test]
fn whole_chain_energies_match_the_mass_tables() {
    let t = table();
    // U-238 -> Pb-206 + 8 He-4: 51.694 MeV; Th-232 -> Pb-208: 42.646; U-235 -> Pb-207: 46.396.
    for (from, mev) in [("U-238", 51.6939), ("Th-232", 42.6457), ("U-235", 46.3964)] {
        let q = t.main_chain_q_kev(from).unwrap() / 1e3;
        assert!((q - mev).abs() < 2e-4, "{from}: {q}");
    }
}

#[test]
fn out_of_scope_and_bad_input_are_refused() {
    let t = table();
    for id in [
        "Pu-239", "Np-237", "Am-241", "U-236", "Cs-137", "Sr-90", "Tc-99", "U-233",
    ] {
        let e = t.get(id).unwrap_err();
        assert_eq!(e, NuclearError::OutOfScope(id.to_string()), "{id}");
        assert_eq!(e.key(), "nuclear.out_of_scope");
    }
    for id in [
        "",
        "U",
        "U238",
        "uranium-238",
        "Xx-12",
        "U-",
        "238-U",
        "U-2380",
    ] {
        assert!(
            matches!(t.get(id), Err(NuclearError::InvalidId(_))),
            "{id:?}"
        );
    }
    let mut inv = NuclideInventory::new();
    assert!(inv.add(&t, "Pu-239", 1.0).is_err());
    assert_eq!(inv.add(&t, "U-238", -1.0), Err(NuclearError::InvalidAmount));
    assert_eq!(
        inv.add(&t, "U-238", f64::NAN),
        Err(NuclearError::InvalidAmount)
    );
    inv.add(&t, "U-238", 1.0).unwrap();
    let before = inv.clone();
    for d in [-1.0, f64::NAN, f64::INFINITY, 1e21] {
        assert_eq!(inv.decay(&t, d), Err(NuclearError::InvalidDuration), "{d}");
    }
    assert!(matches!(
        inv.take(&t, "U-238", 2.0),
        Err(NuclearError::Insufficient(_))
    ));
    assert_eq!(inv, before);
    // No natural composition is invented where the table lacks isotopes.
    for s in ["Pb", "K", "Pu", "Fe"] {
        assert!(NuclideInventory::natural(&t, s, 1.0).is_err(), "{s}");
    }
    // A saved inventory naming an unknown nuclide cannot be decayed.
    let bad: NuclideInventory =
        serde_json::from_str(r#"{"amounts":{"Pu-239":1.0},"emissions":{"alpha":0.0,"beta_minus":0.0,"electron_capture":0.0,"isomeric_transition":0.0,"released_mol_kev":0.0}}"#).unwrap();
    assert!(bad.validate(&t).is_err());
    let mut bad = bad;
    assert!(bad.decay(&t, DAY).is_err());
}

#[test]
fn natural_uranium_composition() {
    let t = table();
    let u = NuclideInventory::natural(&t, "U", 10.0).unwrap();
    assert!(rel(u.element_mol(&t, "U"), 10.0) < 1e-15);
    assert!(rel(u.amount("U-235") / 10.0, 0.007204) < 1e-9);
    assert!(rel(u.amount("U-238") / 10.0, 0.992742) < 1e-9);
    let th = NuclideInventory::natural(&t, "Th", 1.0).unwrap();
    // NUC1b.1: natural thorium is Th-232 alone (Th-230 comes from uranium by decay).
    assert_eq!(th.amount("Th-232"), 1.0);
    assert_eq!(th.amount("Th-230"), 0.0);
}

#[test]
fn single_nuclide_follows_the_decay_law() {
    let t = table();
    let hl = t.get("Th-234").unwrap().half_life_s.unwrap();
    for k in [0.25, 1.0, 2.0, 7.5] {
        let mut inv = NuclideInventory::new();
        inv.add(&t, "Th-234", 3.0).unwrap();
        inv.decay(&t, hl * k).unwrap();
        assert!(
            rel(inv.amount("Th-234"), 3.0 * 0.5_f64.powf(k)) < 1e-12,
            "{k}"
        );
    }
    // Half of U-238 is left after one half-life, to 1e-12, with no loss of nuclei.
    let hl = t.get("U-238").unwrap().half_life_s.unwrap();
    let mut u = NuclideInventory::new();
    u.add(&t, "U-238", 1.0).unwrap();
    u.decay(&t, hl).unwrap();
    assert!(rel(u.amount("U-238"), 0.5) < 1e-12);
    assert!((u.nuclei_excluding_helium(&t) - 1.0).abs() < 1e-13);
}

#[test]
fn radon_ingrowth_matches_the_two_member_bateman_solution() {
    let t = table();
    let lr = t.get("Ra-226").unwrap().decay_constant().unwrap();
    let ln = t.get("Rn-222").unwrap().decay_constant().unwrap();
    for days in [0.5, 1.0, 3.8215, 10.0, 30.0, 100.0] {
        let s = days * DAY;
        let mut inv = NuclideInventory::new();
        inv.add(&t, "Ra-226", 1.0).unwrap();
        inv.decay(&t, s).unwrap();
        let rn = lr / (ln - lr) * ((-lr * s).exp() - (-ln * s).exp());
        assert!(rel(inv.amount("Rn-222"), rn) < 1e-10, "{days} d");
        assert!(rel(inv.amount("Ra-226"), (-lr * s).exp()) < 1e-12);
    }
}

#[test]
fn thorium_x_experiment_decays_and_regrows() {
    // Rutherford and Soddy: Ra-224 (Th X) separated from thorium falls to half in 3.63 d.
    let t = table();
    let hl = t.get("Ra-224").unwrap().half_life_s.unwrap();
    assert!(rel(hl / DAY, 3.6316) < 1e-9);
    let mut x = NuclideInventory::new();
    x.add(&t, "Ra-224", 1.0).unwrap();
    x.decay(&t, hl).unwrap();
    assert!(rel(x.amount("Ra-224"), 0.5) < 1e-12);
    // The parent Th-228 (1.9125 y) regrows Ra-224 toward transient equilibrium.
    let mut th = NuclideInventory::new();
    th.add(&t, "Th-228", 1.0).unwrap();
    th.decay(&t, 60.0 * DAY).unwrap();
    let (l228, l224) = (
        t.get("Th-228").unwrap().decay_constant().unwrap(),
        t.get("Ra-224").unwrap().decay_constant().unwrap(),
    );
    let s = 60.0 * DAY;
    let ra = l228 / (l224 - l228) * ((-l228 * s).exp() - (-l224 * s).exp());
    assert!(rel(th.amount("Ra-224"), ra) < 1e-10);
}

#[test]
fn natural_uranium_reaches_secular_equilibrium_with_radium() {
    let t = table();
    let mut u = NuclideInventory::natural(&t, "U", 1.0).unwrap();
    u.decay(&t, 1e7 * YEAR).unwrap();
    // Activity of Ra-226 equals the activity of U-238 (the chain passes through U-234).
    let ratio = u.activity_bq(&t, "Ra-226").unwrap() / u.activity_bq(&t, "U-238").unwrap();
    assert!((ratio - 1.0).abs() < 1e-3, "{ratio}");
    // Radium per tonne of uranium: 0.340 g (1600 y / 4.463 Gy x 226/238).
    let mol_u = u.element_mol(&t, "U");
    let u_g = mol_u * 238.03;
    let ra_g = u.amount("Ra-226") * t.get("Ra-226").unwrap().molar_mass_g();
    let per_tonne = ra_g / u_g * 1e6;
    assert!(rel(per_tonne, 0.3404) < 0.01, "{per_tonne}");
    // Rn-222 is in equilibrium too.
    let r = u.activity_bq(&t, "Rn-222").unwrap() / u.activity_bq(&t, "Ra-226").unwrap();
    assert!((r - 1.0).abs() < 1e-9);
    // 1 g of radium: 3.66e10 Bq.
    let mut ra = NuclideInventory::new();
    ra.add(&t, "Ra-226", 1.0 / t.get("Ra-226").unwrap().molar_mass_g())
        .unwrap();
    assert!(rel(ra.activity_bq(&t, "Ra-226").unwrap(), 3.66e10) < 3e-3);
}

#[test]
fn complete_decay_gives_eight_helium_and_six_betas() {
    let t = table();
    let mut u = NuclideInventory::new();
    u.add(&t, "U-238", 1.0).unwrap();
    u.decay(&t, 1e12 * YEAR).unwrap();
    assert!(rel(u.amount("Pb-206"), 1.0) < 1e-12);
    assert!(u.amount("U-238") < 1e-60);
    assert!(rel(u.amount("He-4"), 8.0) < 1e-12);
    let e = u.emissions();
    assert!(rel(e.alpha, 8.0) < 1e-12);
    assert!(rel(e.beta_minus, 6.0) < 1e-12);
    // 51.694 MeV per atom of the full chain.
    assert!(rel(e.released_mol_kev, 51_693.873) < 1e-9);
    assert!((u.released_energy_j() / 4.987e12 - 1.0).abs() < 1e-3);
    // Thorium: 6 alpha, 4 beta. Potassium-40: beta to Ca-40 or capture to Ar-40.
    let mut th = NuclideInventory::new();
    th.add(&t, "Th-232", 1.0).unwrap();
    th.decay(&t, 1e13 * YEAR / 10.0).unwrap();
    assert!(rel(th.amount("Pb-208"), 1.0) < 1e-12);
    assert!(rel(th.amount("He-4"), 6.0) < 1e-12);
    let mut k = NuclideInventory::new();
    k.add(&t, "K-40", 1.0).unwrap();
    k.decay(&t, 1e11 * YEAR).unwrap();
    assert!(rel(k.amount("Ca-40"), 0.8928) < 1e-9);
    assert!(rel(k.amount("Ar-40"), 0.1072) < 1e-9);
    assert!(rel(k.emissions().electron_capture, 0.1072) < 1e-9);
}

#[test]
fn nuclei_mass_number_charge_and_energy_are_conserved() {
    let t = table();
    let mut inv = NuclideInventory::natural(&t, "U", 2.0).unwrap();
    inv.add(&t, "Th-232", 1.0).unwrap();
    inv.add(&t, "Ra-226", 0.01).unwrap();
    inv.add(&t, "K-40", 0.5).unwrap();
    inv.add(&t, "Ac-227", 0.2).unwrap();
    inv.add(&t, "Pb-210", 0.3).unwrap();
    inv.add(&t, "Rb-87", 0.4).unwrap();
    inv.add(&t, "C-14", 0.4).unwrap();
    let a0 = inv.mass_number_sum(&t);
    let n0 = inv.nuclei_excluding_helium(&t);
    let z0 = inv.charge_account(&t);
    let e0 = inv.mass_energy_account_mol_kev(&t);
    for dt in [
        1.0,
        60.0,
        DAY,
        30.0 * DAY,
        10.0 * YEAR,
        5e3 * YEAR,
        3e8 * YEAR,
        5e9 * YEAR,
    ] {
        inv.decay(&t, dt).unwrap();
        assert!(rel(inv.mass_number_sum(&t), a0) < 1e-12);
        assert!(rel(inv.nuclei_excluding_helium(&t), n0) < 1e-12);
        assert!(rel(inv.charge_account(&t), z0) < 1e-12);
        assert!((inv.mass_energy_account_mol_kev(&t) - e0).abs() < 1e-12 * e0.abs() + 1e-6);
        assert!(inv.iter().all(|(_, v)| v > 0.0 && v.is_finite()));
    }
}

#[test]
fn many_small_steps_equal_one_long_step() {
    let t = table();
    let mut start = NuclideInventory::new();
    start.add(&t, "Th-232", 1.0).unwrap();
    start.add(&t, "Ra-228", 0.2).unwrap();
    start.add(&t, "Ra-226", 0.3).unwrap();
    start.add(&t, "Th-234", 0.4).unwrap();
    let mut once = start.clone();
    once.decay(&t, 100.0 * DAY).unwrap();
    let mut daily = start.clone();
    let p = DecayPropagator::new(&t, DAY).unwrap();
    for _ in 0..100 {
        daily.decay_with(&t, &p).unwrap();
    }
    for (id, v) in once.iter() {
        let w = daily.amount(id);
        assert!(
            rel(w, v) < 1e-9 || (w - v).abs() < 1e-16,
            "{id}: {v} vs {w}"
        );
    }
    let (e1, e2) = (
        once.emissions().released_mol_kev,
        daily.emissions().released_mol_kev,
    );
    assert!(rel(e1, e2) < 1e-9);
}

#[test]
fn radium_heat_agrees_with_the_historical_value() {
    // Curie and Laborde (1903): about 100 gram-calories per hour per gram of
    // radium (0.116 W) with its short-lived products. Total Q (neutrino share
    // included) of Ra-226 .. Po-214 at equilibrium is a little higher.
    let t = table();
    let mut ra = NuclideInventory::new();
    ra.add(&t, "Ra-226", 1.0 / t.get("Ra-226").unwrap().molar_mass_g())
        .unwrap();
    ra.decay(&t, 100.0 * DAY).unwrap();
    let before = ra.released_energy_j();
    ra.decay(&t, DAY).unwrap();
    let watts = (ra.released_energy_j() - before) / DAY;
    assert!((0.14..0.20).contains(&watts), "{watts}");
}

#[test]
fn decay_is_deterministic_and_saves_round_trip_bit_for_bit() {
    let t = table();
    let make = || {
        let mut i = NuclideInventory::new();
        for id in ["Ra-226", "U-238", "Th-230", "Pb-210", "K-40"] {
            i.add(&t, id, 0.25).unwrap();
        }
        i
    };
    let mut reversed = NuclideInventory::new();
    for id in ["K-40", "Pb-210", "Th-230", "U-238", "Ra-226"] {
        reversed.add(&t, id, 0.25).unwrap();
    }
    let (mut a, mut b) = (make(), reversed);
    let p1 = DecayPropagator::new(&t, 12_345.678).unwrap();
    let p2 = DecayPropagator::new(&t, 12_345.678).unwrap();
    a.decay_with(&t, &p1).unwrap();
    b.decay_with(&t, &p2).unwrap();
    assert_eq!(
        serde_json::to_string(&a).unwrap(),
        serde_json::to_string(&b).unwrap()
    );
    let json = serde_json::to_string(&a).unwrap();
    let back: NuclideInventory = serde_json::from_str(&json).unwrap();
    assert_eq!(back, a);
    assert_eq!(serde_json::to_string(&back).unwrap(), json);
    for ((k1, v1), (k2, v2)) in a.iter().zip(back.iter()) {
        assert_eq!(k1, k2);
        assert_eq!(v1.to_bits(), v2.to_bits());
    }
    // The same inventory decays to the same bits whenever it is computed.
    let mut c = make();
    c.decay_with(&t, &p1).unwrap();
    assert_eq!(serde_json::to_string(&c).unwrap(), json);
}

#[test]
fn zero_duration_changes_nothing_and_unlisted_amounts_stay_unlisted() {
    let t = table();
    let mut inv = NuclideInventory::natural(&t, "U", 1.0).unwrap();
    let before = inv.clone();
    inv.decay(&t, 0.0).unwrap();
    assert_eq!(inv, before);
    // One day of fresh uranium makes no radium, lead or helium out of noise.
    let mut u = NuclideInventory::new();
    u.add(&t, "U-238", 1.0).unwrap();
    u.decay(&t, DAY).unwrap();
    assert_eq!(u.amount("Ra-226"), 0.0);
    assert_eq!(u.amount("Pb-206"), 0.0);
    assert!(u.amount("Th-234") > 4e-13 && u.amount("Th-234") < 5e-13);
    assert!(u.activity_bq(&t, "U-238").unwrap() > 0.0);
    let n = AVOGADRO;
    assert!(n > 6e23);
}
