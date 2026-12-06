//! NUC1b: detectors, counting statistics, the nuclear bench, the exposure
//! record. Conservation, seeded reproducibility, refusals.

use std::collections::BTreeMap;

use chemifacta_core::nuclear::measure::{
    self, Absorber, DetectorKind, MeasureError, ReadingUnit, Rng, Setup,
};
use chemifacta_core::nuclear::radiation::RadiationTable;
use chemifacta_core::nuclear::{
    ExposureEntry, ExposureLog, NuclearBench, NuclideInventory, NuclideTable,
    scale_dose_rate_by_distance,
};

const DAY: f64 = 86_400.0;
const YEAR: f64 = 31_557_600.0;

fn table() -> std::sync::Arc<NuclideTable> {
    NuclideTable::builtin().unwrap()
}

/// Expected response with the built-in tables; `depth` picks the detector
/// (2 cm chamber, 3 cm Geiger tube, 6 cm electroscope).
fn er(
    t: &NuclideTable,
    inv: &NuclideInventory,
    setup: &Setup,
    depth: f64,
) -> Result<measure::Response, MeasureError> {
    let kind = if depth == 2.0 {
        DetectorKind::IonizationChamber
    } else if depth == 3.0 {
        DetectorKind::GeigerCounter
    } else {
        DetectorKind::Electroscope
    };
    measure::expected_response(
        t,
        &RadiationTable::builtin().unwrap(),
        inv,
        setup,
        kind,
        &measure::DetectorSpecs::default(),
    )
}

fn thorium_aged(mol: f64) -> NuclideInventory {
    let t = table();
    let mut inv = NuclideInventory::natural(&t, "Th", mol).unwrap();
    inv.decay(&t, 100.0 * YEAR).unwrap();
    inv
}

fn bench_with_all(seed: u64) -> NuclearBench {
    let mut b = NuclearBench::new(seed);
    for k in [
        DetectorKind::Electroscope,
        DetectorKind::IonizationChamber,
        DetectorKind::GeigerCounter,
    ] {
        b.install(k);
    }
    b
}

fn paper() -> Absorber {
    // ~80 g/m² paper, effective A of cellulose ≈ 6.7.
    Absorber {
        areal_mg_cm2: 8.0,
        a_eff: 6.7,
    }
}

#[test]
fn alpha_lines_come_from_the_mass_tables_and_are_in_range() {
    let t = table();
    let lines = measure::alpha_lines(&t);
    assert!(lines.len() >= 20);
    let (lo, hi) = measure::ALPHA_ENERGY_RANGE_MEV;
    for l in &lines {
        assert!(
            (lo..=hi).contains(&l.energy_mev),
            "{}",
            t.nuclides()[l.nuclide].id
        );
    }
    let e = |id: &str| {
        let i = t.index_of(id).unwrap();
        lines.iter().find(|l| l.nuclide == i).unwrap().energy_mev
    };
    // Known alpha energies (main lines): U-238 4.198, Ra-226 4.784, Po-214 7.687.
    assert!((e("U-238") - 4.198).abs() < 0.01);
    assert!((e("Ra-226") - 4.784).abs() < 0.01);
    assert!((e("Po-214") - 7.687).abs() < 0.02);
    // Geiger's rule: Ra-226 alpha ~3.3 cm, Po-214 alpha ~6.9 cm in air.
    assert!((measure::alpha_range_air_cm(4.784) - 3.33).abs() < 0.1);
    assert!((measure::alpha_range_air_cm(7.687) - 6.9).abs() < 0.3);
    // The inverse of the range rule.
    let e0 = 5.5;
    assert!(
        (measure::alpha_energy_for_range_mev(measure::alpha_range_air_cm(e0)) - e0).abs() < 1e-12
    );
}

#[test]
fn poisson_counts_have_variance_equal_to_mean_and_are_reproducible() {
    for lambda in [0.5, 10.0, 250.0, 3_000.0] {
        let mut r = Rng::new(12345);
        let n = 4000;
        let xs: Vec<f64> = (0..n).map(|_| r.poisson(lambda).unwrap()).collect();
        let mean = xs.iter().sum::<f64>() / n as f64;
        let var = xs.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / (n - 1) as f64;
        // mean within 5 standard errors, index of dispersion near 1.
        assert!(
            (mean - lambda).abs() < 5.0 * (lambda / n as f64).sqrt(),
            "{lambda}: {mean}"
        );
        assert!((var / mean - 1.0).abs() < 0.12, "{lambda}: {}", var / mean);
    }
    let mut a = Rng::for_measurement(7, 3);
    let mut b = Rng::for_measurement(7, 3);
    assert_eq!(a.poisson(100.0).unwrap(), b.poisson(100.0).unwrap());
    let mut c = Rng::for_measurement(7, 4);
    let xs: Vec<f64> = (0..5)
        .map(|_| Rng::for_measurement(7, 3).poisson(1e3).unwrap())
        .collect();
    assert!(xs.windows(2).all(|w| w[0] == w[1]));
    assert_ne!(Rng::for_measurement(7, 3).next_u64(), c.next_u64());
    assert_eq!(
        Rng::new(1).poisson(-1.0).unwrap_err().key(),
        "measure.invalid_parameter"
    );
    assert_eq!(
        Rng::new(1).poisson(f64::NAN).unwrap_err().key(),
        "measure.invalid_parameter"
    );
    // Large means use the normal approximation but stay non-negative.
    assert!(Rng::new(2).poisson(5e6).unwrap() > 4.9e6);
}

#[test]
fn net_rate_and_dead_time_formulas() {
    let (n, s) = measure::net_rate(10.0, 0.3, 2.0, 0.4);
    assert_eq!(n, 8.0);
    assert!((s - 0.5).abs() < 1e-12);
    assert!(measure::significant(8.0, 0.5, 3.0));
    assert!(!measure::significant(1.0, 0.5, 3.0));
    let tau = 150e-6;
    for t in [1.0, 100.0, 3000.0] {
        let m = measure::observed_rate(t, tau);
        assert!(m < t);
        assert!((measure::true_rate(m, tau).unwrap() - t).abs() < 1e-9 * t);
    }
    assert_eq!(
        measure::true_rate(0.5 / tau, tau).unwrap_err(),
        MeasureError::DeadTimeSaturated
    );
}

#[test]
fn half_life_fit_recovers_a_known_decay() {
    let tau_half = 3.0 * DAY;
    let lam = std::f64::consts::LN_2 / tau_half;
    let mut rng = Rng::new(99);
    let pts: Vec<(f64, f64, f64)> = (0..12)
        .map(|k| {
            let t = k as f64 * DAY;
            let n = rng.poisson(40_000.0 * (-lam * t).exp()).unwrap();
            (t, n, n.sqrt())
        })
        .collect();
    let f = measure::fit_half_life(&pts).unwrap();
    assert!((f.half_life_s - tau_half).abs() < 4.0 * f.sigma_s, "{f:?}");
    assert!(f.sigma_s / f.half_life_s < 0.01);
    assert!(f.chi2_per_dof > 0.2 && f.chi2_per_dof < 3.0, "{f:?}");
    assert_eq!(
        measure::fit_half_life(&pts[..2]).unwrap_err(),
        MeasureError::InsufficientData
    );
    // A growing series is not a decay.
    let up: Vec<_> = (0..6)
        .map(|k| (k as f64, 100.0 + 50.0 * k as f64, 5.0))
        .collect();
    assert_eq!(
        measure::fit_half_life(&up).unwrap_err(),
        MeasureError::InsufficientData
    );
    // Points too noisy to use are dropped.
    let bad: Vec<_> = (0..6).map(|k| (k as f64, 1.0, 5.0)).collect();
    assert_eq!(
        measure::fit_half_life(&bad).unwrap_err(),
        MeasureError::InsufficientData
    );
}

#[test]
fn paper_stops_alpha_and_distance_shortens_the_reach() {
    let t = table();
    let mut inv = NuclideInventory::new();
    inv.add(&t, "Ra-226", 1e-9).unwrap();
    let open = Setup::default();
    let r0 = er(&t, &inv, &open, 3.0).unwrap();
    assert!(r0.reach_per_s > 0.0);
    // 1 nmol Ra-226: activity 3.66e4 Bq/ug..: check the emission rate itself.
    let act = inv.total_activity_bq(&t);
    assert!((r0.reach_per_s - 0.5 * act).abs() < 1e-9 * act);
    // Ra-226's own alpha (3.3 cm in air) does not cross 3.4 cm of air.
    let far = Setup {
        gap_cm: 3.4,
        ..Setup::default()
    };
    assert_eq!(er(&t, &inv, &far, 3.0).unwrap().reach_per_s, 0.0);
    let wrapped = Setup {
        absorbers: vec![paper()],
        ..Setup::default()
    };
    assert!(wrapped.path_air_cm() > 7.0);
    // Even the 7.7 MeV alpha of a full chain is stopped by the paper.
    let mut uranium = NuclideInventory::natural(&t, "U", 1e-6).unwrap();
    uranium.decay(&t, 5e7 * YEAR).unwrap();
    assert_eq!(er(&t, &uranium, &wrapped, 3.0).unwrap().reach_per_s, 0.0);
    // The 8.8 MeV alpha of Po-212 (thorium chain) crosses that paper; thick card stops it.
    let chain = thorium_aged(1e-6);
    let after = er(&t, &chain, &wrapped, 2.0).unwrap();
    assert!(after.reach_per_s > 0.0);
    let card = Setup {
        absorbers: vec![Absorber {
            areal_mg_cm2: 20.0,
            a_eff: 6.7,
        }],
        ..Setup::default()
    };
    assert_eq!(er(&t, &chain, &card, 3.0).unwrap().reach_per_s, 0.0);
    assert!(er(&t, &chain, &open, 3.0).unwrap().reach_per_s > 0.0);
    // A thin foil lets only the longer-range alphas through: fewer than open.
    let foil = Setup {
        absorbers: vec![Absorber {
            areal_mg_cm2: 4.0,
            a_eff: 27.0,
        }],
        ..Setup::default()
    };
    let some = er(&t, &chain, &foil, 3.0).unwrap().reach_per_s;
    let all = er(&t, &chain, &open, 3.0).unwrap().reach_per_s;
    assert!(some > 0.0 && some < all);
}

#[test]
fn beta_gamma_emitters_are_seen_by_the_counter_and_the_chamber() {
    let t = table();
    let mut inv = NuclideInventory::new();
    inv.add(&t, "K-40", 1e-3).unwrap();
    let r = er(&t, &inv, &Setup::default(), 3.0).unwrap();
    assert_eq!(r.reach_per_s, 0.0); // no alpha
    assert!(r.counted_per_s > 0.0 && r.beta_reach_per_s > 0.0);
    assert!(r.deposit_mev_per_s > 0.0);
    assert_eq!(r.unmodelled_bq, 0.0);
    // Beta from K-40 (E_max 1.31 MeV, mean 0.56): about half the beta decays
    // (2π) minus the window and air; with the window the count is below that.
    let act = inv.total_activity_bq(&t);
    assert!(r.beta_reach_per_s < 0.5 * act * 0.8927 && r.beta_reach_per_s > 0.2 * act);
}

#[test]
fn detectors_need_installing_and_refuse_bad_settings() {
    let t = table();
    let mut b = NuclearBench::new(1);
    b.add_sample(&t, "s", thorium_aged(1e-4)).unwrap();
    let frac: BTreeMap<String, f64> = [("Th".to_string(), 1.0)].into_iter().collect();
    b.separate(&t, "s", &frac, "ppt", "liquid").unwrap();
    b.add_sample(&t, "s", thorium_aged(1e-4)).unwrap();
    let setup = Setup::default();
    assert_eq!(
        b.measure(&t, DetectorKind::GeigerCounter, "s", &setup, 10.0)
            .unwrap_err(),
        MeasureError::NotEquipped(DetectorKind::GeigerCounter)
    );
    b.install(DetectorKind::GeigerCounter);
    b.install(DetectorKind::IonizationChamber);
    b.install(DetectorKind::Electroscope);
    let before = serde_json::to_string(&b).unwrap();
    let mut keys = Vec::new();
    for e in [
        b.measure(&t, DetectorKind::GeigerCounter, "nothing", &setup, 10.0)
            .unwrap_err(),
        b.measure(&t, DetectorKind::GeigerCounter, "s", &setup, 0.0)
            .unwrap_err(),
        b.measure(&t, DetectorKind::GeigerCounter, "s", &setup, f64::NAN)
            .unwrap_err(),
        b.measure(
            &t,
            DetectorKind::GeigerCounter,
            "s",
            &Setup {
                gap_cm: -1.0,
                ..Setup::default()
            },
            10.0,
        )
        .unwrap_err(),
        b.measure(
            &t,
            DetectorKind::GeigerCounter,
            "s",
            &Setup {
                source_fraction: 0.0,
                ..Setup::default()
            },
            10.0,
        )
        .unwrap_err(),
        b.measure(
            &t,
            DetectorKind::IonizationChamber,
            "s",
            &Setup {
                voltage_v: 0.0,
                ..Setup::default()
            },
            10.0,
        )
        .unwrap_err(),
        b.measure(
            &t,
            DetectorKind::IonizationChamber,
            "s",
            &Setup {
                voltage_v: 1e6,
                ..Setup::default()
            },
            10.0,
        )
        .unwrap_err(),
        // The radium-224 liquid changes by more than the tolerance in five days.
        b.measure(&t, DetectorKind::GeigerCounter, "liquid", &setup, 5.0 * DAY)
            .unwrap_err(),
    ] {
        keys.push(e.key());
    }
    assert_eq!(
        keys,
        [
            "measure.unknown_sample",
            "measure.out_of_range",
            "measure.out_of_range",
            "measure.out_of_range",
            "measure.out_of_range",
            "measure.out_of_range",
            "measure.out_of_range",
            "measure.count_window_too_long",
        ]
    );
    // A refused measurement changes nothing (clock, samples, log, counter).
    assert_eq!(before, serde_json::to_string(&b).unwrap());
    // A bench holding a nuclide outside the table is refused when loaded.
    let bad: NuclideInventory = serde_json::from_str(r#"{"amounts":{"Pu-239":1.0},"emissions":{"alpha":0.0,"beta_minus":0.0,"electron_capture":0.0,"isomeric_transition":0.0,"released_mol_kev":0.0}}"#).unwrap();
    assert_eq!(
        b.add_sample(&t, "bad", bad).unwrap_err().key(),
        "nuclear.out_of_scope"
    );
    assert_eq!(
        b.add_sample(&t, "s", NuclideInventory::new())
            .unwrap_err()
            .key(),
        "measure.sample_exists"
    );
}

#[test]
fn geiger_counter_saturates_on_a_hot_source_and_the_electroscope_discharges() {
    let t = table();
    let mut b = bench_with_all(5);
    let mut hot = NuclideInventory::new();
    hot.add(&t, "Ra-226", 1e-3).unwrap(); // 36 MBq
    b.add_sample(&t, "hot", hot).unwrap();
    assert_eq!(
        b.measure(
            &t,
            DetectorKind::GeigerCounter,
            "hot",
            &Setup::default(),
            1.0
        )
        .unwrap_err(),
        MeasureError::DeadTimeSaturated
    );
    assert_eq!(
        b.measure(
            &t,
            DetectorKind::Electroscope,
            "hot",
            &Setup::default(),
            100.0
        )
        .unwrap_err()
        .key(),
        "measure.out_of_range"
    );
    // The chamber still reads it (current, no dead time).
    let m = b
        .measure(
            &t,
            DetectorKind::IonizationChamber,
            "hot",
            &Setup::default(),
            1.0,
        )
        .unwrap();
    assert_eq!(m.unit, ReadingUnit::Ampere);
    assert!(m.value > 1e-9);
}

#[test]
fn chamber_current_saturates_with_voltage() {
    let specs = measure::DetectorSpecs::default();
    let f = |v| measure::collection_fraction(v, specs.chamber_saturation_v);
    assert!(f(1.0) < 0.01);
    assert!(f(10.0) < f(100.0) && f(100.0) < f(300.0) && f(300.0) < f(3000.0));
    assert!((f(300.0) - 1.0 / 1.01).abs() < 1e-12);
    assert!(f(3000.0) > 0.9999);
}

#[test]
fn ore_signal_is_proportional_to_uranium_and_stands_out_of_background() {
    let t = table();
    let ore = |mol: f64| {
        let mut inv = NuclideInventory::natural(&t, "U", mol).unwrap();
        inv.decay(&t, 5e7 * YEAR).unwrap();
        inv
    };
    let specs = measure::DetectorSpecs::default();
    let setup = Setup {
        source_fraction: 0.01,
        voltage_v: 300.0,
        ..Setup::default()
    };
    for kind in [DetectorKind::Electroscope, DetectorKind::IonizationChamber] {
        let bg = measure::expected_reading(
            kind,
            &specs,
            &er(&t, &NuclideInventory::new(), &setup, 6.0).unwrap(),
            &setup,
            true,
        )
        .unwrap();
        let sig = |mol: f64| {
            let d = if kind == DetectorKind::Electroscope {
                6.0
            } else {
                2.0
            };
            let r = er(&t, &ore(mol), &setup, d).unwrap();
            measure::expected_reading(kind, &specs, &r, &setup, false).unwrap()
        };
        let (a, b) = (sig(1e-3), sig(2e-3));
        assert!(a > 0.0 && ((b / a) - 2.0).abs() < 1e-9, "{kind:?}");
        assert!(a > bg, "{kind:?}: signal {a} vs natural leak {bg}");
    }
}

#[test]
fn discovery_flow_on_the_bench_background_then_sample() {
    let t = table();
    let mut b = bench_with_all(2026);
    let mut inv = NuclideInventory::natural(&t, "U", 1e-5).unwrap();
    inv.decay(&t, 5e7 * YEAR).unwrap();
    b.add_sample(&t, "ore", inv).unwrap();
    let setup = Setup {
        source_fraction: 0.01,
        ..Setup::default()
    };
    let bg = b
        .measure_background(&t, DetectorKind::GeigerCounter, &setup, 600.0)
        .unwrap();
    let on = b
        .measure(&t, DetectorKind::GeigerCounter, "ore", &setup, 600.0)
        .unwrap();
    let (net, sigma) = measure::net_rate(on.value, on.sigma, bg.value, bg.sigma);
    assert!(measure::significant(net, sigma, 3.0), "{net} ± {sigma}");
    assert!(bg.value > 0.3 && bg.value < 0.8);
    assert_eq!(bg.sample, None);
    assert_eq!(on.sample.as_deref(), Some("ore"));
    // Only Pa-234 (0.16 % of the Th-234 decays) has no radiation data.
    assert!(on.unmodelled_bq > 0.0 && on.unmodelled_bq < 1e-3 * 14.0 * 6.022e23 * 1e-5 * 4.92e-18);
    assert_eq!(b.log().len(), 2);
    assert!((b.elapsed_s() - 1200.0).abs() < 1e-9);
    // A thick ore layer gives few alpha (source_fraction 0.01); its beta and
    // gamma pass paper, so paper changes little, while 600 mg/cm² of
    // aluminium takes most of the beta away.
    let net_of = |m: &chemifacta_core::nuclear::Measurement| {
        measure::net_rate(m.value, m.sigma, bg.value, bg.sigma)
    };
    let paper_m = b
        .measure(
            &t,
            DetectorKind::GeigerCounter,
            "ore",
            &Setup {
                absorbers: vec![paper()],
                ..setup.clone()
            },
            600.0,
        )
        .unwrap();
    let al_m = b
        .measure(
            &t,
            DetectorKind::GeigerCounter,
            "ore",
            &Setup {
                absorbers: vec![Absorber {
                    areal_mg_cm2: 600.0,
                    a_eff: 27.0,
                }],
                ..setup.clone()
            },
            600.0,
        )
        .unwrap();
    let (np, sp) = net_of(&paper_m);
    let (na, sa) = net_of(&al_m);
    assert!(measure::significant(np, sp, 3.0));
    assert!(na < 0.5 * np, "{na} {np}");
    assert!(na > -4.0 * sa);
}

#[test]
fn same_seed_same_bench_different_seed_different_counts() {
    let t = table();
    let run = |seed: u64| {
        let mut b = bench_with_all(seed);
        b.add_sample(&t, "s", thorium_aged(1e-5)).unwrap();
        for _ in 0..3 {
            b.measure(
                &t,
                DetectorKind::GeigerCounter,
                "s",
                &Setup::default(),
                100.0,
            )
            .unwrap();
            b.wait(&t, DAY).unwrap();
        }
        b.measure(
            &t,
            DetectorKind::Electroscope,
            "s",
            &Setup {
                source_fraction: 0.01,
                ..Setup::default()
            },
            60.0,
        )
        .unwrap();
        b
    };
    let (a, b, c) = (run(11), run(11), run(12));
    let (ja, jb, jc) = (
        serde_json::to_string(&a).unwrap(),
        serde_json::to_string(&b).unwrap(),
        serde_json::to_string(&c).unwrap(),
    );
    assert_eq!(ja, jb);
    assert_ne!(ja, jc);
    // Save and load, then continue: identical to never having saved.
    let mut loaded: NuclearBench = serde_json::from_str(&ja).unwrap();
    assert_eq!(serde_json::to_string(&loaded).unwrap(), ja);
    let mut cont = run(11);
    let m1 = loaded
        .measure(
            &t,
            DetectorKind::GeigerCounter,
            "s",
            &Setup::default(),
            100.0,
        )
        .unwrap();
    let m2 = cont
        .measure(
            &t,
            DetectorKind::GeigerCounter,
            "s",
            &Setup::default(),
            100.0,
        )
        .unwrap();
    assert_eq!(m1, m2);
    assert_eq!(
        serde_json::to_string(&loaded).unwrap(),
        serde_json::to_string(&cont).unwrap()
    );
}

#[test]
fn separation_and_time_conserve_nuclei_mass_number_charge_and_energy() {
    let t = table();
    let inv = thorium_aged(1e-3);
    let totals = |parts: &[&NuclideInventory]| {
        (
            parts.iter().map(|p| p.mass_number_sum(&t)).sum::<f64>(),
            parts
                .iter()
                .map(|p| p.nuclei_excluding_helium(&t))
                .sum::<f64>(),
            parts.iter().map(|p| p.charge_account(&t)).sum::<f64>(),
            parts
                .iter()
                .map(|p| p.mass_energy_account_mol_kev(&t))
                .sum::<f64>(),
        )
    };
    let whole = totals(&[&inv]);
    let mut b = bench_with_all(1);
    b.add_sample(&t, "raw", inv.clone()).unwrap();
    let frac: BTreeMap<String, f64> = [("Th".to_string(), 0.97)].into_iter().collect();
    b.separate(&t, "raw", &frac, "ppt", "liq").unwrap();
    assert!(b.sample("raw").is_none());
    let (p, l) = (
        b.sample("ppt").unwrap().clone(),
        b.sample("liq").unwrap().clone(),
    );
    let close = |x: (f64, f64, f64, f64), y: (f64, f64, f64, f64)| {
        let r = |a: f64, b: f64| (a - b).abs() <= 1e-12 * a.abs().max(b.abs()).max(1.0);
        r(x.0, y.0) && r(x.1, y.1) && r(x.2, y.2) && r(x.3, y.3)
    };
    assert!(
        close(whole, totals(&[&p, &l])),
        "{whole:?} {:?}",
        totals(&[&p, &l])
    );
    // 97 % of the thorium (all its isotopes alike) is in the precipitate.
    let th = inv.element_mol(&t, "Th");
    assert!((p.element_mol(&t, "Th") - 0.97 * th).abs() < 1e-12 * th);
    assert!((l.element_mol(&t, "Th") - 0.03 * th).abs() < 1e-12 * th);
    assert_eq!(p.element_mol(&t, "Ra"), 0.0);
    // Each element's moles are split, none lost.
    for el in ["Th", "Ra", "Ac", "Pb", "Bi", "Po", "Rn", "Tl", "He"] {
        let sum = p.element_mol(&t, el) + l.element_mol(&t, el);
        let want = inv.element_mol(&t, el);
        assert!((sum - want).abs() <= 1e-12 * want.max(1e-30), "{el}");
    }
    // Measuring and waiting for weeks keeps the totals.
    b.measure(
        &t,
        DetectorKind::GeigerCounter,
        "liq",
        &Setup::default(),
        300.0,
    )
    .unwrap();
    b.wait(&t, 30.0 * DAY).unwrap();
    let (p2, l2) = (
        b.sample("ppt").unwrap().clone(),
        b.sample("liq").unwrap().clone(),
    );
    assert!(close(totals(&[&p, &l]), totals(&[&p2, &l2])));
    // Bad fractions are refused and change nothing.
    let mut bad = BTreeMap::new();
    bad.insert("Th".to_string(), 1.5);
    assert_eq!(
        b.separate(&t, "liq", &bad, "x", "y").unwrap_err().key(),
        "nuclear.invalid_amount"
    );
    assert!(b.sample("liq").is_some() && b.sample("x").is_none());
    assert_eq!(
        b.separate(&t, "none", &frac, "x", "y").unwrap_err().key(),
        "measure.unknown_sample"
    );
}

#[test]
fn thorium_x_is_separated_decays_with_ra224_half_life_and_the_thorium_recovers() {
    let t = table();
    let mut b = bench_with_all(1904);
    b.add_sample(&t, "thorium", thorium_aged(1e-4)).unwrap();
    // Ammonia precipitates the thorium; the liquid keeps radium and the rest.
    let frac: BTreeMap<String, f64> = [("Th".to_string(), 1.0)].into_iter().collect();
    b.separate(&t, "thorium", &frac, "hydroxide", "thorium-x")
        .unwrap();
    let setup = Setup::default();
    // Liquid: count every day for three weeks (600 s each), as Rutherford and Soddy did.
    let mut points = Vec::new();
    for _ in 0..24 {
        let m = b
            .measure(&t, DetectorKind::GeigerCounter, "thorium-x", &setup, 600.0)
            .unwrap();
        points.push((m.start_s, m.value, m.sigma));
        b.wait(&t, DAY - 600.0).unwrap();
    }
    // The daughters of Ra-224 (Pb-212 …) first grow in; from day 3 the whole
    // chain decays with the half-life of the radium.
    let late: Vec<_> = points
        .iter()
        .copied()
        .filter(|p| p.0 >= 3.0 * DAY - 1.0)
        .collect();
    let fit = measure::fit_half_life_with_floor(&late).unwrap();
    assert!(fit.floor > 0.0, "Ac-228 beta stays as a constant part");
    let ra224 = t.get("Ra-224").unwrap().half_life_s.unwrap();
    assert!(
        (fit.half_life_s / ra224 - 1.0).abs() < 0.05,
        "{} d vs {} d",
        fit.half_life_s / DAY,
        ra224 / DAY
    );
    // The early rate has not yet reached its decaying form (daughter ingrowth).
    assert!(points[0].1 > 0.0 && points[1].1 > 0.0);

    // Hydroxide: fraction of the full activity grows back.
    let mut rates = Vec::new();
    let mut b2 = bench_with_all(1905);
    b2.add_sample(&t, "thorium", thorium_aged(1e-4)).unwrap();
    b2.separate(&t, "thorium", &frac, "hydroxide", "liquid")
        .unwrap();
    for _ in 0..4 {
        let m = b2
            .measure(&t, DetectorKind::GeigerCounter, "hydroxide", &setup, 600.0)
            .unwrap();
        rates.push(m.value);
        b2.wait(&t, 10.0 * DAY - 600.0).unwrap();
    }
    assert!(rates.windows(2).all(|w| w[1] > w[0]), "{rates:?}");
    let growth = rates[3] / rates[0];
    assert!(growth > 2.5 && growth < 4.5, "{growth}");
}

#[test]
fn exposure_record_counts_and_flags_without_a_health_model() {
    let mut log = ExposureLog::default();
    assert_eq!(log.annual_limit_sv, 0.020);
    let e = |w: &str, start: f64, dur: f64, rate: f64| ExposureEntry {
        worker: w.into(),
        place: "room".into(),
        start_s: start,
        duration_s: dur,
        dose_rate_sv_per_h: rate,
    };
    log.record(e("a", 0.0, 7200.0, 1e-3)).unwrap();
    log.record(e("a", 10.0 * DAY, 3600.0, 5e-3)).unwrap();
    log.record(e("b", 0.0, 3600.0, 1e-3)).unwrap();
    assert!((log.dose_sv("a", 0.0, 100.0 * DAY) - 0.007).abs() < 1e-15);
    // A window cutting a stay takes only its overlap.
    assert!((log.dose_sv("a", 3600.0, 7200.0) - 0.001).abs() < 1e-15);
    let (d, over) = log.rolling_year("a", 20.0 * DAY);
    assert!((d - 0.007).abs() < 1e-15 && !over);
    log.record(e("a", 11.0 * DAY, 3.0 * 3600.0, 5e-3)).unwrap();
    assert!(log.rolling_year("a", 20.0 * DAY).1);
    // Over a year later the old stays have dropped out.
    assert!(!log.rolling_year("a", 800.0 * DAY).1);
    assert_eq!(log.rolling_year("c", 20.0 * DAY), (0.0, false));
    for bad in [
        e("", 0.0, 1.0, 0.0),
        e("a", -1.0, 1.0, 0.0),
        e("a", 0.0, f64::NAN, 0.0),
        e("a", 0.0, 1.0, -1.0),
    ] {
        assert_eq!(
            log.record(bad).unwrap_err().key(),
            "measure.invalid_exposure"
        );
    }
    let json = serde_json::to_string(&log).unwrap();
    assert_eq!(serde_json::from_str::<ExposureLog>(&json).unwrap(), log);
    // Inverse square, and a refusal inside 1 cm.
    assert!((scale_dose_rate_by_distance(4.0, 1.0, 2.0).unwrap() - 1.0).abs() < 1e-15);
    assert!(scale_dose_rate_by_distance(4.0, 1.0, 0.0).is_err());
}

#[test]
fn saved_forms_of_the_nuclide_inventory_and_the_bench_are_fixed() {
    let t = table();
    let mut inv = NuclideInventory::new();
    inv.add(&t, "Ra-226", 0.5).unwrap();
    // The NUC1a form is unchanged by NUC1b (byte-exact).
    assert_eq!(
        serde_json::to_string(&inv).unwrap(),
        r#"{"amounts":{"Ra-226":0.5},"emissions":{"alpha":0.0,"beta_minus":0.0,"electron_capture":0.0,"isomeric_transition":0.0,"released_mol_kev":0.0}}"#
    );
    // A fresh bench saves with these fields only (the propagator cache is not saved).
    let json = serde_json::to_string(&NuclearBench::new(3)).unwrap();
    assert!(
        json.starts_with(r#"{"seed":3,"elapsed_s":0.0,"next_index":0,"installed":[],"specs":{"#)
    );
    assert!(json.ends_with(r#""samples":{},"log":[]}"#));
}

#[test]
fn half_life_fit_with_a_constant_part() {
    let half = 3.6316 * DAY;
    let lam = std::f64::consts::LN_2 / half;
    let mut rng = Rng::new(5);
    let pts: Vec<(f64, f64, f64)> = (0..14)
        .map(|k| {
            let t = k as f64 * DAY;
            let n = rng
                .poisson(100_000.0 * (-lam * t).exp() + 30_000.0)
                .unwrap();
            (t, n, n.sqrt())
        })
        .collect();
    let f = measure::fit_half_life_with_floor(&pts).unwrap();
    assert!((f.half_life_s - half).abs() < 4.0 * f.sigma_s, "{f:?}");
    assert!((f.floor - 30_000.0).abs() < 1500.0, "{f:?}");
    assert_eq!(
        measure::fit_half_life_with_floor(&pts[..4]).unwrap_err(),
        MeasureError::InsufficientData
    );
}

#[test]
fn thorium_230_comes_from_the_uranium_by_decay_not_from_the_composition() {
    let t = table();
    let fresh = NuclideInventory::natural(&t, "U", 1.0).unwrap();
    assert_eq!(fresh.amount("Th-230"), 0.0);
    let mut ore = fresh.clone();
    ore.decay(&t, 5e7 * YEAR).unwrap();
    let ratio = ore.activity_bq(&t, "Th-230").unwrap() / ore.activity_bq(&t, "U-238").unwrap();
    assert!((ratio - 1.0).abs() < 1e-3, "{ratio}");
    // Natural thorium has none.
    let th = NuclideInventory::natural(&t, "Th", 1.0).unwrap();
    assert_eq!(th.element_mol(&t, "Th"), th.amount("Th-232"));
}

#[test]
fn radiation_data_balance_and_sources() {
    let t = table();
    let r = RadiationTable::builtin().unwrap();
    assert!(r.source.contains("nds.iaea.org") && r.citation.contains("ENSDF"));
    assert_eq!(r.iter().count(), 33);
    // Known values: K-40 beta mean 560 keV (89.3 %), gamma 1461 keV (10.7 %).
    let k = r.get("K-40").unwrap();
    assert!((k.beta[0].mean_kev - 560.18).abs() < 0.1 && (k.beta[0].percent - 89.27).abs() < 0.1);
    assert!(
        k.gamma
            .iter()
            .any(|g| (g.energy_kev - 1460.8).abs() < 0.5 && (g.percent - 10.66).abs() < 0.2)
    );
    // Bi-214 strongest gamma 609 keV 45 %; Pa-234m beta end point 2.27 MeV.
    let bi = r.get("Bi-214").unwrap();
    assert!(
        bi.gamma
            .iter()
            .any(|g| (g.energy_kev - 609.3).abs() < 0.5 && g.percent > 44.0 && g.percent < 47.0)
    );
    assert!(
        r.get("Pa-234m")
            .unwrap()
            .beta
            .iter()
            .any(|b| b.endpoint_kev > 2260.0 && b.endpoint_kev < 2290.0)
    );
    // Absolute intensities: the beta sum matches the beta branch, and what is
    // emitted never exceeds the decay energy (checked on load as well).
    for n in r.iter() {
        let nuc = t.get(&n.id).unwrap();
        let beta_branch: f64 = nuc
            .modes
            .iter()
            .filter(|m| m.kind == chemifacta_core::nuclear::DecayKind::BetaMinus)
            .map(|m| m.fraction)
            .sum::<f64>()
            * 100.0;
        let sum: f64 = n.beta.iter().map(|b| b.percent).sum::<f64>() + n.omitted_beta_percent;
        if beta_branch > 0.0 {
            assert!(
                sum <= 1.02 * beta_branch + 0.5 && sum >= 0.9 * beta_branch,
                "{}: {sum} vs {beta_branch}",
                n.id
            );
        } else {
            assert!(n.beta.is_empty(), "{}", n.id);
        }
    }
    // Photon coefficients of air-like matter at 1 MeV: Hubbell 1969, NSRDS-NBS 29 (0.0636, 0.0280).
    let (mu, mu_en) = r.air_coefficients(1.0).unwrap();
    assert!((mu - 0.0636).abs() < 5e-4 && (mu_en - 0.0280).abs() < 5e-4);
    assert!(r.air_coefficients(0.005).is_err() && r.air_coefficients(25.0).is_err());
}

#[test]
fn gamma_reaches_the_counter_and_the_chamber_and_aluminium_foil_barely_changes_it() {
    let t = table();
    let mut inv = NuclideInventory::new();
    inv.add(&t, "Bi-214", 1e-9).unwrap();
    let open = Setup {
        gap_cm: 5.0,
        ..Setup::default()
    };
    let r = er(&t, &inv, &open, 3.0).unwrap();
    assert!(r.counted_per_s > 0.0 && r.deposit_mev_per_s > 0.0);
    // 5 cm and a beta-stopping 800 mg/cm² aluminium sheet: only gamma remains.
    let sheet = Setup {
        gap_cm: 5.0,
        absorbers: vec![Absorber {
            areal_mg_cm2: 3000.0,
            a_eff: 27.0,
        }],
        ..Setup::default()
    };
    let g = er(&t, &inv, &sheet, 3.0).unwrap();
    assert!(g.counted_per_s > 0.0 && g.counted_per_s < r.counted_per_s);
    // Gamma falls with the inverse square of the distance.
    let near = er(
        &t,
        &inv,
        &Setup {
            gap_cm: 5.0,
            absorbers: sheet.absorbers.clone(),
            ..Setup::default()
        },
        3.0,
    )
    .unwrap();
    let far = er(
        &t,
        &inv,
        &Setup {
            gap_cm: 15.0,
            absorbers: sheet.absorbers.clone(),
            ..Setup::default()
        },
        3.0,
    )
    .unwrap();
    let ratio = near.counted_per_s / far.counted_per_s;
    let want = (16.5f64 / 6.5).powi(2);
    assert!((ratio / want - 1.0).abs() < 0.02, "{ratio} {want}");
    // Lead is refused: attenuation of high-Z sheets is not modelled yet.
    let lead = Setup {
        absorbers: vec![Absorber {
            areal_mg_cm2: 500.0,
            a_eff: 207.0,
        }],
        ..Setup::default()
    };
    assert_eq!(
        er(&t, &inv, &lead, 3.0).unwrap_err().key(),
        "measure.out_of_range"
    );
}
