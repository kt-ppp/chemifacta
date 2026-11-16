use chemifacta_core::{
    brine_data::BrineDatabase,
    brine_purification::{self as p, PurificationCharge, PurificationMethod, PurificationSettings},
    element::ElementTable,
    mixture::Mixture,
    pitzer::PitzerDatabase,
    species::{Phase, Species},
    units::AmountOfSubstance,
};
fn sample(e: &ElementTable, impurities: bool) -> Mixture {
    let mut m = Mixture::new();
    for (f, phase, n) in [
        ("H2O", Phase::Liquid, 55.508),
        ("NaCl", Phase::Aqueous, 1.0),
        ("MgCl2", Phase::Aqueous, if impurities { 0.05 } else { 0.0 }),
        ("CaCl2", Phase::Aqueous, if impurities { 0.01 } else { 0.0 }),
    ] {
        m.set_amount(Species::parse(f, phase, e).unwrap(), AmountOfSubstance(n))
            .unwrap();
    }
    m
}
fn check(raw: &Mixture, r: &p::PurificationResult, e: &ElementTable) {
    let mut before = raw.element_amounts().unwrap();
    for (k, n) in r.charge.element_amounts().unwrap() {
        before.entry(k).or_default().0 += n.0;
    }
    let mut after = r.clarified.element_amounts().unwrap();
    for (k, n) in r.sludge.element_amounts().unwrap() {
        after.entry(k).or_default().0 += n.0;
    }
    for (k, n) in before {
        assert!(
            (n.0 - after.get(&k).map_or(0.0, |n| n.0)).abs() < 1e-8,
            "{k}"
        );
    }
    let mass = raw.total_mass(e).unwrap().0 + r.charge.total_mass(e).unwrap().0;
    assert!(
        (mass - r.clarified.total_mass(e).unwrap().0 - r.sludge.total_mass(e).unwrap().0).abs()
            < 1e-9
    );
    assert!(r.clarified.total_charge().unwrap().0.abs() < 2e-6 * mass.max(1.0));
    assert!(r.sludge.total_charge().unwrap().0.abs() < 2e-6 * mass.max(1.0));
}
#[test]
fn balanced_reagents_precipitation_and_determinism() {
    let e = ElementTable::builtin().unwrap();
    let db = BrineDatabase::purification().unwrap();
    let pitzer = PitzerDatabase::builtin().unwrap();
    let s = PurificationSettings::bundled().unwrap();
    let raw = sample(&e, true);
    let charge = s.charge_for(&raw, &e).unwrap();
    let r = p::purify(&raw, charge, &s, &db, &pitzer, &e).unwrap();
    check(&raw, &r, &e);
    assert!(r.precipitable_solid_kg > 0.004);
    assert!(r.carried_solid_kg > 0.0);
    assert_eq!(r, p::purify(&raw, charge, &s, &db, &pitzer, &e).unwrap());
}
#[test]
fn bypass_zero_reagents_pure_brine_and_excess_limits() {
    let e = ElementTable::builtin().unwrap();
    let db = BrineDatabase::purification().unwrap();
    let pitzer = PitzerDatabase::builtin().unwrap();
    let s = PurificationSettings::bundled().unwrap();
    let raw = sample(&e, true);
    let bypass = PurificationSettings {
        method: PurificationMethod::Bypass,
        ..s
    };
    let r = p::purify(
        &raw,
        bypass.charge_for(&raw, &e).unwrap(),
        &bypass,
        &db,
        &pitzer,
        &e,
    )
    .unwrap();
    assert_eq!(r.clarified, raw);
    check(&raw, &r, &e);
    let zero = p::purify(&raw, PurificationCharge::default(), &s, &db, &pitzer, &e).unwrap();
    check(&raw, &zero, &e);
    assert!(zero.precipitable_solid_kg < 1e-7);
    let pure = sample(&e, false);
    let charge = s.charge_for(&pure, &e).unwrap();
    assert_eq!(charge, PurificationCharge::default());
    let r = p::purify(&pure, charge, &s, &db, &pitzer, &e).unwrap();
    check(&pure, &r, &e);
    let excess = PurificationSettings {
        lime_stoichiometric_ratio: 2.0,
        soda_stoichiometric_ratio: 2.0,
        ..s
    };
    let r = p::purify(
        &raw,
        excess.charge_for(&raw, &e).unwrap(),
        &excess,
        &db,
        &pitzer,
        &e,
    )
    .unwrap();
    check(&raw, &r, &e);
}
#[test]
fn finite_capture_washing_and_scale_invariance() {
    let e = ElementTable::builtin().unwrap();
    let db = BrineDatabase::purification().unwrap();
    let pitzer = PitzerDatabase::builtin().unwrap();
    let s = PurificationSettings::bundled().unwrap();
    let raw = sample(&e, true);
    let charge = s.charge_for(&raw, &e).unwrap();
    let r = p::purify(&raw, charge, &s, &db, &pitzer, &e).unwrap();
    let no_capture = PurificationSettings {
        settling_time_s: 0.0,
        filter_solid_capture: 0.0,
        ..s
    };
    let none = p::purify(&raw, charge, &no_capture, &db, &pitzer, &e).unwrap();
    assert!(none.carried_solid_kg > r.carried_solid_kg);
    let unwashed = p::purify(
        &raw,
        PurificationCharge {
            wash_water_kg: 0.0,
            ..charge
        },
        &s,
        &db,
        &pitzer,
        &e,
    )
    .unwrap();
    let na = Species::parse("Na+", Phase::Aqueous, &e).unwrap();
    assert!(r.sludge.amount(&na).0 < unwashed.sludge.amount(&na).0);
    let mut big = Mixture::new();
    for (sp, n) in raw.amounts() {
        big.set_amount(sp.clone(), AmountOfSubstance(n.0 * 100.0))
            .unwrap();
    }
    let b = p::purify(&big, s.charge_for(&big, &e).unwrap(), &s, &db, &pitzer, &e).unwrap();
    check(&big, &b, &e);
    assert!((b.precipitable_solid_kg / 100.0 - r.precipitable_solid_kg).abs() < 1e-8);
}
#[test]
fn regional_impurity_ratios_at_concentrated_process_strength() {
    let e = ElementTable::builtin().unwrap();
    let db = BrineDatabase::purification().unwrap();
    let pitzer = PitzerDatabase::builtin().unwrap();
    let s = PurificationSettings::bundled().unwrap();
    for (na, mg, ca, so4, k) in [
        (52.628, 17.840, 9.812, 15.164, 0.0),
        (24.802, 5.212, 1.183, 4.157, 0.789),
        (6.2852, 0.47615, 0.9523, 1.42845, 0.0),
        (0.21348, 0.21868, 0.02603, 0.02603, 0.0),
        (0.04528, 0.00501, 0.01155, 0.00501, 0.0),
    ] {
        let mut raw = Mixture::new();
        for (f, p, n) in [
            ("H2O", Phase::Liquid, 1.0 / 0.018015),
            ("NaCl", Phase::Aqueous, 6.0),
            ("MgCl2", Phase::Aqueous, mg / na * 6.0 * 58.44277 / 95.211),
            ("CaCl2", Phase::Aqueous, ca / na * 6.0 * 58.44277 / 110.984),
            (
                "Na2SO4",
                Phase::Aqueous,
                so4 / na * 6.0 * 58.44277 / 142.042,
            ),
            ("KCl", Phase::Aqueous, k / na * 6.0 * 58.44277 / 74.5513),
        ] {
            raw.set_amount(Species::parse(f, p, &e).unwrap(), AmountOfSubstance(n))
                .unwrap();
        }
        let r = p::purify(&raw, s.charge_for(&raw, &e).unwrap(), &s, &db, &pitzer, &e).unwrap();
        check(&raw, &r, &e);
    }
}

#[test]
fn downstream_temperature_estimates_match_reference_and_reject_outside_envelope() {
    use chemifacta_core::units::Temperature;
    let db = BrineDatabase::purification().unwrap();
    for (id, k, h) in [
        ("brucite", -10.88, 20292.4),
        ("portlandite", -5.190, -17000.0),
    ] {
        assert!((db.log10_k(id, Temperature(298.15)).unwrap() - k).abs() < 1e-12);
        for t in [288.15, 303.15, 308.15] {
            let expected =
                k - h / (8.31446261815324 * std::f64::consts::LN_10) * (1.0 / t - 1.0 / 298.15);
            assert!((db.log10_k(id, Temperature(t)).unwrap() - expected).abs() < 1e-12);
        }
        assert!(db.log10_k(id, Temperature(288.149)).is_err());
        assert!(db.log10_k(id, Temperature(308.151)).is_err());
    }
}

#[test]
fn bypass_cancels_declared_charge_residual_via_h_only_and_rejects_excess() {
    use chemifacta_core::units::FARADAY_CONSTANT_C_PER_MOL;
    let e = ElementTable::builtin().unwrap();
    let db = BrineDatabase::purification().unwrap();
    let pitzer = PitzerDatabase::builtin().unwrap();
    let bypass = PurificationSettings {
        method: PurificationMethod::Bypass,
        ..PurificationSettings::bundled().unwrap()
    };
    let solid = Species::parse("CCaO3", Phase::Solid, &e).unwrap();
    for (ion, phase, sign_err_c) in [
        ("Cl-", Phase::Aqueous, -1e-4_f64),
        ("Na+", Phase::Aqueous, 1e-4_f64),
    ] {
        let mut raw = sample(&e, true);
        raw.set_amount(solid.clone(), AmountOfSubstance(0.002))
            .unwrap();
        let excess_mol = sign_err_c.abs() / FARADAY_CONSTANT_C_PER_MOL;
        raw.set_amount(
            Species::parse(ion, phase, &e).unwrap(),
            AmountOfSubstance(excess_mol),
        )
        .unwrap();
        let q = raw.total_charge().unwrap().0;
        let bound = p::chained_charge_bound(&raw).unwrap();
        assert!(q.abs() > bound);
        assert!(
            p::purify_with_input_charge_tolerance(
                &raw,
                PurificationCharge::default(),
                &bypass,
                &db,
                &pitzer,
                &e,
                0.0,
            )
            .is_err()
        );
        let res = p::purify_with_input_charge_tolerance(
            &raw,
            PurificationCharge::default(),
            &bypass,
            &db,
            &pitzer,
            &e,
            q.abs(),
        )
        .unwrap();
        assert!(res.clarified.total_charge().unwrap().0.abs() <= bound);
        assert_eq!(res.clarified.amount(&solid), raw.amount(&solid));
        let before = raw.element_amounts().unwrap();
        let after = res.clarified.element_amounts().unwrap();
        for (el, n) in &before {
            if el == "H" {
                let expected_h = n.0 - q / FARADAY_CONSTANT_C_PER_MOL;
                assert!((after["H"].0 - expected_h).abs() < 1e-12);
            } else {
                assert!((after[el].0 - n.0).abs() < 1e-14, "{el}");
            }
        }
        // Exceeding brine::equilibrate's 2e-9 relative H allowance still fails
        // even when a large charge tolerance is declared.
        let mut huge = sample(&e, false);
        let big_mol = 1e-5;
        huge.set_amount(
            Species::parse(ion, phase, &e).unwrap(),
            AmountOfSubstance(big_mol),
        )
        .unwrap();
        let big_q = huge.total_charge().unwrap().0;
        assert!(
            p::purify_with_input_charge_tolerance(
                &huge,
                PurificationCharge::default(),
                &bypass,
                &db,
                &pitzer,
                &e,
                big_q.abs(),
            )
            .is_err()
        );
    }
}
