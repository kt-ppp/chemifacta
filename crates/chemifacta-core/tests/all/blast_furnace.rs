//! MET1d-2: the blast furnace (MET1a case A), Bell (1872) parameters, the
//! slag window and the IRON1a section 5 comparison (reported, not fitted).

use std::collections::BTreeMap;

use chemifacta_core::{
    element::ElementTable,
    metallurgy::{
        Error,
        blast_furnace::{
            self as bf, Limit, Operation, Scale, charge_slag_window, data, fuel_needed,
            pig_iron_kg, plan, scale, slag_window, smelt,
        },
        carbonization::{self, carbonize_pilot, carbonize_wood},
        lot::{Component, Lot, species_molar_mass},
        retort::RetortSettings,
        thermo::{Species, Thermochemistry},
    },
};

fn els() -> ElementTable {
    ElementTable::builtin().unwrap()
}

fn thermo() -> Thermochemistry {
    Thermochemistry::builtin().unwrap()
}

/// Coke of the B510 No.390 coal at 900 C (the MET1d-1 oven program).
fn coke(kg: f64) -> Lot {
    let e = els();
    let entry = carbonization::pilot()
        .unwrap()
        .entries
        .iter()
        .find(|x| x.sample == "usbm-b510-390")
        .unwrap();
    let coal = Lot::coal(&entry.analysis(), 50.0, &e).unwrap();
    let program = RetortSettings {
        heating_rate_k_per_min: 2.430_555_6,
        final_temperature_k: 1173.15,
        hold_minutes: 120.0,
        pressure_pa: 101_325.0,
    };
    let coke = carbonize_pilot(&coal, &program, &e).unwrap().coke;
    let total = coke.mass_kg(&e).unwrap();
    coke.scaled(kg / total)
}

/// Charcoal of the USGS pine at `final_c` (the MET1d-1 kiln program).
fn charcoal(kg: f64, final_c: f64) -> Lot {
    let e = els();
    let wood = carbonization::wood_data()
        .unwrap()
        .woods
        .iter()
        .find(|w| w.sample.contains("pine"))
        .unwrap()
        .analysis();
    let charge = Lot::wood(&wood, 0.02, &e).unwrap();
    let program = RetortSettings {
        heating_rate_k_per_min: 20.0,
        final_temperature_k: final_c + 273.15,
        hold_minutes: 60.0,
        pressure_pa: 101_325.0,
    };
    let char = carbonize_wood(&charge, &program, &e).unwrap().coke;
    let total = char.mass_kg(&e).unwrap();
    char.scaled(kg / total)
}

fn mineral_lot(material: &str, parts: &[(Species, f64)]) -> Lot {
    let e = els();
    Lot::new(
        material,
        "test",
        parts
            .iter()
            .map(|(s, kg)| Component::Phase {
                species: *s,
                mol: kg / species_molar_mass(*s, &e).unwrap(),
            })
            .collect(),
    )
}

/// Ore of `kg` with `fe2o3` mass fraction, the rest quartz (the game's
/// hematite ironstone).
fn ore(kg: f64, fe2o3: f64) -> Lot {
    mineral_lot(
        "material.hematite_ore",
        &[
            (Species::Hematite, kg * fe2o3),
            (Species::Quartz, kg * (1.0 - fe2o3)),
        ],
    )
}

fn limestone(kg: f64) -> Lot {
    mineral_lot(
        "material.limestone_ore",
        &[(Species::Calcite, kg * 0.9), (Species::Quartz, kg * 0.1)],
    )
}

/// Limestone (90 % CaCO3) per kg of ore for CaO/SiO2 = `b2` in the slag
/// (before the pig iron's silicon).
fn limestone_for(fe2o3: f64, b2: f64) -> f64 {
    let cao_per_caco3 = 56.077 / 100.087;
    let silica = 1.0 - fe2o3;
    // CaO = b2 (SiO2 of ore + 0.1 L)  with CaO = 0.9 L cao_per_caco3.
    b2 * silica / (0.9 * cao_per_caco3 - 0.1 * b2)
}

fn op(make: f64, blast_c: f64) -> Operation {
    let blast_k = (blast_c + 273.15).max(298.15);
    Operation {
        blast_k,
        stove: blast_k > 298.15,
        scale: scale(&thermo(), make).unwrap(),
    }
}

struct Case {
    fuel_per_t: f64,
    smelt: bf::Smelt,
}

/// One day of a furnace of `make` t/day charged with `ore_kg` (fuel solved).
fn run(ore_kg: f64, fe2o3: f64, b2: f64, fuel: &Lot, blast_c: f64, make: f64) -> Case {
    let (t, e) = (thermo(), els());
    let o = ore(ore_kg, fe2o3);
    let l = limestone(ore_kg * limestone_for(fe2o3, b2));
    let operation = op(make, blast_c);
    let kg = fuel_needed(&t, &o, Some(&l), fuel, &operation, &e)
        .unwrap()
        .expect("fuel closes the balances");
    let unit = fuel.mass_kg(&e).unwrap();
    let s = smelt(&t, &o, Some(&l), &fuel.scaled(kg / unit), &operation, &e).unwrap();
    let pig = s.pig_iron.mass_kg(&e).unwrap();
    Case {
        fuel_per_t: kg / pig,
        smelt: s,
    }
}

/// Ore per day for a furnace whose make is `make` t/day.
fn ore_for_make(make: f64, fe2o3: f64, b2: f64) -> f64 {
    let (t, e) = (thermo(), els());
    let per_kg = pig_iron_kg(
        &t,
        &ore(1000.0, fe2o3),
        Some(&limestone(1000.0 * limestone_for(fe2o3, b2))),
        &e,
    )
    .unwrap()
        / 1000.0;
    make * 1000.0 / per_kg
}

#[test]
fn bell_parameters_from_the_transcription() {
    let d = data().unwrap();
    let bell = &d.bell1872;
    // 2 long tons an hour.
    assert!((bell.reference_make_t_per_day() - 48.770_25).abs() < 1e-3);
    // 373,111 kcal/h through the walls and 397 cwt x 9.16 K of water.
    let (lower, upper) = bell.reference_loss_w(d.model.stack_loss_lower_share);
    let walls = 373_111.0 * 4.1868 / 3.6;
    let water = 397.0 * 50.802_345_44 * 9.16 * 4.1868 / 3.6;
    assert!((lower + upper - walls - water).abs() < 1e-6 * walls);
    // Reserve-zone gas of the Clarence pair (USGS W point at 1173.15 K).
    let t = thermo();
    let x_w = bf::wustite_iron_oxidation(&t, 1173.15).unwrap();
    assert!((x_w - 0.338).abs() < 0.002, "{x_w}");
    let omega = |id: &str| bell.reserve_zone_oxidation(bell.furnace(id).unwrap()) / x_w;
    assert!((omega("clarence-48") - 0.204).abs() < 0.005);
    assert!((omega("clarence-80") - 0.464).abs() < 0.005);
    // The reference furnace: 80 ft, ω of the 80 ft furnace.
    let s = scale(&t, bell.reference_make_t_per_day()).unwrap();
    assert!((s.height_m - 80.0 * 0.3048).abs() < 1e-9);
    assert!((s.gas_utilization - omega("clarence-80")).abs() < 1e-12);
    assert!(!s.utilization_held);
    assert!(
        (s.loss_lower_j_per_day + s.loss_upper_j_per_day - (lower + upper) * 86_400.0).abs() < 1.0
    );
    // A 4 t/day furnace is below 48 ft: ω held at the 48 ft value; its loss
    // scales with (make ratio)^(2/3).
    let small = scale(&t, 4.0).unwrap();
    assert!(small.utilization_held && (small.gas_utilization - omega("clarence-48")).abs() < 1e-12);
    let ratio = (4.0 / bell.reference_make_t_per_day()).powf(2.0 / 3.0);
    assert!(
        ((small.loss_lower_j_per_day + small.loss_upper_j_per_day)
            / (s.loss_lower_j_per_day + s.loss_upper_j_per_day)
            - ratio)
            .abs()
            < 1e-12
    );
}

#[test]
fn conserves_elements_and_energy_and_closes_the_hearth() {
    let e = els();
    let c = run(30_000.0, 0.6, 1.0, &coke(1000.0), 15.0, 10.0);
    let s = &c.smelt;
    // The checks inside `smelt` passed; the balance closes.
    assert!(s.residual_j.abs() < 1e-6 * s.enthalpy_in_j.abs());
    assert!(s.lower_zone_surplus_j >= -1e-6 * s.enthalpy_in_j.abs());
    assert!(s.top_gas_k >= data().unwrap().model.top_gas_min_k - 1e-6);
    // Pig iron 4.0 % C, Si at most 1 %.
    let pig = s.pig_iron.mass_kg(&e).unwrap();
    let c_kg = s.pig_iron.phase_mol(Species::Carbon) * 0.012_011;
    assert!((c_kg / pig - 0.040).abs() < 1e-9);
    let si =
        s.pig_iron.phase_mol(Species::Silicon) * species_molar_mass(Species::Silicon, &e).unwrap();
    assert!(si / pig <= 0.010 + 1e-12);
    // The coke ash goes into the slag without heat data.
    let ash_in: f64 =
        coke(1000.0).unresolved_kg().values().sum::<f64>() * c.fuel_per_t * pig / 1000.0;
    let ash_out: f64 = s.slag.unresolved_kg().values().sum();
    assert!((ash_in - ash_out).abs() < 1e-6 * ash_in);
    assert_eq!(s.inert_without_heat_data_kg.values().sum::<f64>(), ash_out);
    // A cold-blast furnace has no stove.
    assert_eq!(s.stove_gas_share, 0.0);
    assert!(s.slag_window.flows && (s.slag_window.basicity - 1.0).abs() < 0.05);
    // The fuel is the least: 1 % less does not close the balances.
    let (t, e) = (thermo(), els());
    let o = ore(30_000.0, 0.6);
    let l = limestone(30_000.0 * limestone_for(0.6, 1.0));
    let fuel = coke(1000.0);
    let need = fuel_needed(&t, &o, Some(&l), &fuel, &op(10.0, 15.0), &e)
        .unwrap()
        .unwrap();
    let short = smelt(
        &t,
        &o,
        Some(&l),
        &fuel.scaled(0.99 * need / 1000.0),
        &op(10.0, 15.0),
        &e,
    );
    assert!(matches!(short, Err(Error::Range(_))), "{short:?}");
}

#[test]
fn hot_blast_lowers_the_fuel_through_the_heat_balance() {
    // A rich ore with little slag: the hearth sets the fuel.
    let fuel = coke(1000.0);
    let cold = run(15_000.0, 0.95, 1.0, &fuel, 15.0, 10.0);
    let warm = run(15_000.0, 0.95, 1.0, &fuel, 149.0, 10.0);
    let hot = run(15_000.0, 0.95, 1.0, &fuel, 500.0, 10.0);
    assert!(warm.fuel_per_t < cold.fuel_per_t && hot.fuel_per_t < warm.fuel_per_t);
    assert_eq!(cold.smelt.limit, Limit::Lower);
    assert!(hot.smelt.stove_gas_share > 0.0 && hot.smelt.stove_gas_share < 1.0);
    // The stove's heat is the blast's sensible heat above 298.15 K.
    assert!(hot.smelt.stove_heat_j > warm.smelt.stove_heat_j);
}

#[test]
fn a_larger_furnace_needs_less_fuel_per_tonne() {
    let fuel = coke(1000.0);
    let small = run(ore_for_make(4.0, 0.6, 1.0), 0.6, 1.0, &fuel, 15.0, 4.0);
    let large = run(ore_for_make(48.0, 0.6, 1.0), 0.6, 1.0, &fuel, 15.0, 48.0);
    assert!(large.fuel_per_t < small.fuel_per_t);
    assert!(large.smelt.indirect_share > small.smelt.indirect_share);
}

#[test]
fn refuses_what_the_model_cannot_compute() {
    let (t, e) = (thermo(), els());
    let fuel = coke(1000.0);
    // Pyrites cinder with FeS2: no heat data for pyrite (decision Q3 A).
    let mut cinder = ore(1000.0, 0.9);
    cinder.components.push(Component::Chemical {
        record: "species.legacy_071".into(),
        formula: "FeS2".into(),
        phase: "s".into(),
        mol: 0.5,
    });
    let r = fuel_needed(&t, &cinder, None, &fuel, &op(5.0, 15.0), &e);
    assert!(matches!(r, Err(Error::Range(_))), "{r:?}");
    // Blast hotter than the stove's range, or heated without a stove.
    let max = data().unwrap().model.stove_max_blast_k;
    let mut too_hot = op(5.0, 15.0);
    too_hot.blast_k = max + 1.0;
    too_hot.stove = true;
    assert!(matches!(
        fuel_needed(&t, &ore(1000.0, 0.9), None, &fuel, &too_hot, &e),
        Err(Error::Input(_))
    ));
    let mut no_stove = op(5.0, 15.0);
    no_stove.blast_k = 500.0;
    assert!(matches!(
        fuel_needed(&t, &ore(1000.0, 0.9), None, &fuel, &no_stove, &e),
        Err(Error::Input(_))
    ));
    // A fuel with an element outside the model.
    let odd = Lot::new(
        "material.coke",
        "test",
        vec![Component::Matrix {
            record: "material.coke".into(),
            mass_kg: 1.0,
            mass_fractions: [("C".to_owned(), 0.9), ("Cl".to_owned(), 0.1)]
                .into_iter()
                .collect(),
        }],
    );
    assert!(matches!(
        fuel_needed(&t, &ore(1000.0, 0.9), None, &odd, &op(5.0, 15.0), &e),
        Err(Error::Range(_))
    ));
    // An ore without iron.
    let sand = mineral_lot("material.hematite_ore", &[(Species::Quartz, 100.0)]);
    assert!(matches!(
        fuel_needed(&t, &sand, None, &fuel, &op(5.0, 15.0), &e),
        Err(Error::Range(_))
    ));
    // A negative make.
    assert!(matches!(scale(&t, -1.0), Err(Error::Input(_))));
}

#[test]
fn slag_window_on_the_four_oxides() {
    // IRON1a points (projected to the four oxides): inside.
    for (cao, sio2, al2o3, feo) in [
        (30.99, 41.85, 14.73, 2.63),
        (41.26, 39.40, 13.30, 0.95),
        (42.88, 34.58, 14.67, 1.23),
    ] {
        assert!(slag_window(cao, sio2, al2o3, feo).unwrap().flows);
    }
    // Boundaries of B2 and FeO; no silica.
    assert!(!slag_window(51.0, 100.0, 0.0, 0.0).unwrap().flows);
    assert!(slag_window(52.0, 100.0, 0.0, 0.0).unwrap().flows);
    assert!(slag_window(136.0, 100.0, 0.0, 0.0).unwrap().flows);
    assert!(!slag_window(137.0, 100.0, 0.0, 0.0).unwrap().flows);
    assert!(
        slag_window(50.0, 50.0, 0.0, 9.0 / 91.0 * 100.0 - 1e-6)
            .unwrap()
            .flows
    );
    assert!(!slag_window(50.0, 50.0, 0.0, 11.0).unwrap().flows);
    assert!(!slag_window(50.0, 0.0, 0.0, 0.0).unwrap().flows);
    // A charge without limestone gives an acid slag outside the window, the
    // same composition enough heat cannot change.
    let (t, e) = (thermo(), els());
    let w = charge_slag_window(&t, &ore(1000.0, 0.6), None, &e).unwrap();
    assert!(!w.flows && w.basicity == 0.0);
    let fuel = coke(1000.0);
    let o = ore(1000.0, 0.6);
    let need = fuel_needed(&t, &o, None, &fuel, &op(5.0, 15.0), &e)
        .unwrap()
        .unwrap();
    let s = smelt(
        &t,
        &o,
        None,
        &fuel.scaled(2.0 * need / 1000.0),
        &op(5.0, 15.0),
        &e,
    );
    // More fuel than needed only heats the top gas (or is refused).
    if let Ok(s) = s {
        assert!(!s.slag_window.flows);
    }
}

#[test]
fn sulfur_and_phosphorus_follow_their_coefficients() {
    let (t, e) = (thermo(), els());
    let o = ore(10_000.0, 0.8);
    let l = limestone(10_000.0 * limestone_for(0.8, 1.0));
    // A fuel with phosphorus (not in any game material yet).
    let mut fuel = coke(1000.0);
    fuel.components.push(Component::Matrix {
        record: "material.test_phosphorus".into(),
        mass_kg: 2.0,
        mass_fractions: [("C".to_owned(), 0.5), ("P".to_owned(), 0.5)]
            .into_iter()
            .collect(),
    });
    let operation = op(5.0, 15.0);
    let kg = fuel_needed(&t, &o, Some(&l), &fuel, &operation, &e)
        .unwrap()
        .unwrap();
    let unit = fuel.mass_kg(&e).unwrap();
    let charged = fuel.scaled(kg / unit);
    let s = smelt(&t, &o, Some(&l), &charged, &operation, &e).unwrap();
    let element =
        |lot: &Lot, el: &str| lot.element_mol(&e).unwrap().get(el).copied().unwrap_or(0.0);
    let p_in = element(&charged, "P");
    assert!((element(&s.pig_iron, "P") - 0.95 * p_in).abs() < 1e-9 * p_in);
    let s_in = element(&charged, "S");
    let s_pig = element(&s.pig_iron, "S");
    let s_slag = element(&s.slag, "S");
    assert!((s_pig + s_slag - s_in).abs() < 1e-9 * s_in);
    // (S in slag %)/(S in pig %) is 20 on the masses before the sulfur.
    let pig = s.pig_iron.mass_kg(&e).unwrap();
    let slag = s.slag.mass_kg(&e).unwrap();
    let ratio = (s_slag / slag) / (s_pig / pig);
    assert!((ratio - 20.0).abs() < 0.5, "{ratio}");
    // No S in the top gas.
    assert!(s.top_gas_mol.keys().all(|g| g.atoms("S") == 0.0));
}

#[test]
fn deterministic_and_the_plan_fits_the_fuel() {
    let (t, e) = (thermo(), els());
    let o = ore(20_000.0, 0.6);
    let l = limestone(20_000.0 * limestone_for(0.6, 1.0));
    let fuel = charcoal(1000.0, 400.0);
    let operation = op(6.0, 15.0);
    let need = fuel_needed(&t, &o, Some(&l), &fuel, &operation, &e)
        .unwrap()
        .unwrap();
    let a = smelt(
        &t,
        &o,
        Some(&l),
        &fuel.scaled(need / 1000.0),
        &operation,
        &e,
    );
    let b = smelt(
        &t,
        &o,
        Some(&l),
        &fuel.scaled(need / 1000.0),
        &operation,
        &e,
    );
    assert_eq!(format!("{a:?}"), format!("{b:?}"));
    assert!(a.is_ok(), "{a:?}");
    // With half the fuel the whole charge needs, a share of the charge fits.
    let held = fuel.scaled(0.5 * need / 1000.0);
    let (share, kg) = plan(&t, &o, Some(&l), &held, &operation, &e)
        .unwrap()
        .unwrap();
    assert!(share < 0.5 && share > 0.05, "{share}");
    assert!(kg <= held.mass_kg(&e).unwrap() * (1.0 + 1e-12));
    let unit = held.mass_kg(&e).unwrap();
    smelt(
        &t,
        &o.scaled(share),
        Some(&l.scaled(share)),
        &held.scaled(kg / unit),
        &operation,
        &e,
    )
    .unwrap();
    // The whole charge when the fuel suffices.
    let (share, kg) = plan(
        &t,
        &o,
        Some(&l),
        &fuel.scaled(2.0 * need / 1000.0),
        &operation,
        &e,
    )
    .unwrap()
    .unwrap();
    assert_eq!(share, 1.0);
    assert!((kg - need).abs() < 1e-9 * need);
    // Too little fuel for even a hundredth of the charge.
    assert_eq!(
        plan(&t, &o, Some(&l), &fuel.scaled(1e-6), &operation, &e).unwrap(),
        None
    );
}

fn row(label: &str, c: &Case, make: f64) -> String {
    format!(
        "| {label} | {make:.2} | {:.0} | {:.2} | {:.2} | {:.2} | {:.0} | {:.2} | {:?} |",
        c.smelt.blast_k - 273.15,
        c.fuel_per_t,
        c.smelt.indirect_share,
        c.smelt.scale.gas_utilization,
        c.smelt.top_gas_k - 273.15,
        c.smelt.slag.mass_kg(&els()).unwrap() / c.smelt.pig_iron.mass_kg(&els()).unwrap(),
        c.smelt.limit,
    )
}

/// IRON1a section 5: predictions printed for docs/process/MET1d-2.md. The
/// model is not fitted to these; the test only prints.
#[test]
#[ignore]
fn report_comparison_table() {
    let coke = coke(1000.0);
    let charcoal = charcoal(1000.0, 400.0);
    let mut out = vec!["| case | make t/d | blast C | fuel t/t | indirect | omega | top gas C | slag t/t | limit |".to_owned()];
    // Small charcoal furnace, 9-11 m: make of a 10 m furnace by similarity.
    let ten_m = 48.770_25 * (10.0 / 0.3048 / 80.0f64).powi(3);
    for fe in [0.6, 0.95] {
        out.push(row(
            &format!("charcoal cold, Fe2O3 {fe}"),
            &run(
                ore_for_make(ten_m, fe, 1.0),
                fe,
                1.0,
                &charcoal,
                15.0,
                ten_m,
            ),
            ten_m,
        ));
    }
    // Clyde 1829 -> 1830, 5.36 -> 7.84 t per furnace-day; same furnace and
    // ore, blast 15 C -> 149 C.
    for fe in [0.6, 0.95] {
        let ore_kg = ore_for_make(5.36, fe, 1.0);
        out.push(row(
            &format!("Clyde coke cold, Fe2O3 {fe}"),
            &run(ore_kg, fe, 1.0, &coke, 15.0, 5.36),
            5.36,
        ));
        out.push(row(
            &format!("Clyde coke 149 C, Fe2O3 {fe}"),
            &run(ore_kg, fe, 1.0, &coke, 149.0, 5.36),
            5.36,
        ));
    }
    // Neuberg charcoal hot blast 200 -> 500 C (size not in the source: the
    // Pine Grove make, 13.9 t/d, is used).
    for fe in [0.6, 0.95] {
        let ore_kg = ore_for_make(13.9, fe, 1.0);
        for blast in [200.0, 500.0] {
            out.push(row(
                &format!("Neuberg charcoal {blast} C, Fe2O3 {fe}"),
                &run(ore_kg, fe, 1.0, &charcoal, blast, 13.9),
                13.9,
            ));
        }
    }
    // 1895 coke: Lowmoor cold 50.8 t/d, Eston 145 t/d, Dowlais 203 t/d 704 C.
    for fe in [0.6, 0.95] {
        for (label, make, blast) in [
            ("Lowmoor cold", 50.8, 15.0),
            ("Eston hot 704 C", 145.0, 704.0),
            ("Dowlais 704 C", 203.0, 704.0),
        ] {
            out.push(row(
                &format!("{label}, Fe2O3 {fe}"),
                &run(ore_for_make(make, fe, 1.0), fe, 1.0, &coke, blast, make),
                make,
            ));
        }
    }
    // Basicity sweep for the slag window and the fuel.
    for b2 in [0.6, 1.0, 1.3] {
        out.push(row(
            &format!("coke cold B2 {b2}, Fe2O3 0.6"),
            &run(ore_for_make(10.0, 0.6, b2), 0.6, b2, &coke, 15.0, 10.0),
            10.0,
        ));
    }
    let s = scale(&thermo(), 10.0).unwrap();
    out.push(format!("scale 10 t/d: {s:?}"));
    let mut totals: BTreeMap<&str, f64> = BTreeMap::new();
    totals.insert(
        "x_w",
        bf::wustite_iron_oxidation(&thermo(), 1173.15).unwrap(),
    );
    out.push(format!("{totals:?}"));
    let unused: Option<Scale> = None;
    let _ = unused;
    println!("{}", out.join("\n"));
}
