//! CER1d: the kilns' fuel from the heat balance (docs/process/CER1d.md).
use chemifacta_core::{
    element::ElementTable,
    glass,
    kiln::{self, GlassFurnace},
    lime,
    metallurgy::{
        carbonization,
        lot::{Lot, species_molar_mass},
        thermo::Species,
    },
};

fn e() -> ElementTable {
    ElementTable::builtin().unwrap()
}

fn coal(sample: &str) -> Lot {
    let entry = carbonization::pilot()
        .unwrap()
        .entries
        .iter()
        .find(|x| x.sample == sample)
        .unwrap();
    Lot::coal(&entry.analysis(), 1.0, &e()).unwrap()
}

fn wood(sample: &str) -> Lot {
    let w = carbonization::wood_data()
        .unwrap()
        .woods
        .iter()
        .find(|w| w.sample == sample)
        .unwrap()
        .analysis();
    Lot::wood(&w, 1.0, &e()).unwrap()
}

/// Glass made per tonne of batch, kg (the reference batch, no cullet).
fn reference_glass_per_batch() -> f64 {
    let s = kiln::settings().unwrap();
    let batch = kiln::reference_batch(1000.0, s.glass.calibration.reference_glass, &e()).unwrap();
    1000.0 * 1000.0 / batch.mass_kg(&e()).unwrap()
}

/// Fuel per tonne of glass of a furnace making `glass_t` a day.
fn glass_fuel_per_t(furnace: GlassFurnace, glass_t: f64, fuel: &Lot) -> f64 {
    let s = kiln::settings().unwrap();
    let batch =
        kiln::reference_batch(glass_t * 1000.0, s.glass.calibration.reference_glass, &e()).unwrap();
    let batch_t = batch.mass_kg(&e()).unwrap() / 1000.0;
    let f = kiln::fuel(fuel, &e()).unwrap();
    let (melt, heat) = kiln::glass_day(&batch, furnace, batch_t, &f, &e()).unwrap();
    heat.fuel_kg / melt.product.mass_kg(&e()).unwrap()
}

/// Fuel per tonne of quicklime of a kiln making `lime_t` a day of pure
/// calcite.
fn lime_fuel_per_t(lime_t: f64, fuel: &Lot) -> f64 {
    let m = species_molar_mass(Species::Calcite, &e()).unwrap()
        / species_molar_mass(Species::Lime, &e()).unwrap();
    let stone = lime::lots::limestone(lime_t * 1000.0 * m, 1.0, "test", &e()).unwrap();
    let f = kiln::fuel(fuel, &e()).unwrap();
    let (r, heat) = kiln::lime_day(&stone, lime_t * m, &f).unwrap();
    heat.fuel_kg / r.product.mass_kg(&e()).unwrap()
}

#[test]
fn the_fuels_heat_agrees_with_the_measured_calorific_value() {
    // The B510 coals report their gross calorific value; the model's net
    // heat plus the latent heat of its water vapour (USGS: steam and liquid
    // water at 298.15 K) is the gross heat. The organic oxygen counted as CO
    // (MET1d-2's convention) is an approximation: within 4 % here.
    let latent = {
        let t = chemifacta_core::metallurgy::thermo::Thermochemistry::builtin().unwrap();
        t.at(Species::Steam, 298.15).unwrap().enthalpy_j_per_mol
            - lime::enthalpy_298().unwrap().water
    };
    for entry in &carbonization::pilot().unwrap().entries {
        let a = entry.analysis();
        let Some(cal) = a.calorific_value_cal_per_g else {
            continue;
        };
        let lot = Lot::coal(&a, 1.0, &e()).unwrap();
        let f = kiln::fuel(&lot, &e()).unwrap();
        let gross = f.combustion_j_per_kg + f.steam_mol_per_kg * latent;
        let measured = cal * 4.1868 * 1000.0;
        assert!(
            (gross / measured - 1.0).abs() < 0.04,
            "{}: model {gross} measured {measured}",
            entry.sample
        );
    }
    // Dry wood: a positive heat; the flue gas of 1 kg takes less than its
    // heat even at the hottest furnace.
    for sample in ["usgs-sir2004-5292-pine", "usgs-sir2004-5292-poplar"] {
        let f = kiln::fuel(&wood(sample), &e()).unwrap();
        assert!(f.combustion_j_per_kg > 15e6 && f.combustion_j_per_kg < 23e6);
        assert!(f.net_j_per_kg(1773.15).unwrap() > 0.0);
    }
    // Outside the model: a carbonate, a metal.
    let stone = lime::lots::limestone(1.0, 1.0, "x", &e()).unwrap();
    assert!(kiln::fuel(&stone, &e()).is_err());
}

#[test]
fn the_calibration_reproduces_its_own_point_and_nothing_else() {
    let g = kiln::glass_calibration().unwrap();
    // Marson: 7-8 long tons of glass and 40 long tons of coal a week.
    assert!((g.product_t_per_day - 7.5 * 1.0160469088 / 7.0).abs() < 1e-9);
    let per_t = g.fuel_kg_per_day / 1000.0 / g.product_t_per_day;
    assert!((per_t - 40.0 / 7.5).abs() < 1e-9);
    let coal = coal("usbm-b510-390");
    let model = glass_fuel_per_t(GlassFurnace::Crucible, g.product_t_per_day, &coal);
    assert!((model - per_t).abs() < 1e-9 * per_t, "{model} {per_t}");
    assert!(g.wall_w > 0.0 && g.process_j_per_day > 0.0);
    let l = kiln::lime_calibration().unwrap();
    let lime_per_t = l.fuel_kg_per_day / 1000.0 / l.product_t_per_day;
    assert!((lime_per_t - 1.0 / 2.92).abs() < 1e-9);
    assert!((lime_fuel_per_t(l.product_t_per_day, &coal) - lime_per_t).abs() < 1e-9);
}

#[test]
fn regenerators_and_size_save_fuel() {
    let coal = coal("usbm-b510-390");
    let small = glass_fuel_per_t(GlassFurnace::Crucible, 0.4, &coal);
    let marson = glass_fuel_per_t(GlassFurnace::Crucible, 1.09, &coal);
    let tank = glass_fuel_per_t(GlassFurnace::Regenerative, 1.09, &coal);
    let big_tank = glass_fuel_per_t(GlassFurnace::Regenerative, 3.69, &coal);
    assert!(small > marson && marson > tank && tank > big_tank);
    // The wall loss scales with the throughput's 2/3 power and the
    // temperature difference.
    let w1 = kiln::glass_wall_w(GlassFurnace::Crucible, 1.0).unwrap();
    let w8 = kiln::glass_wall_w(GlassFurnace::Crucible, 8.0).unwrap();
    assert!((w8 / w1 - 4.0).abs() < 1e-9);
    let hot = kiln::glass_wall_w(GlassFurnace::Regenerative, 1.0).unwrap();
    assert!((hot / w1 - (1773.15 - 298.15) / (1673.15 - 298.15)).abs() < 1e-12);
    // A charge share: the wall loss first.
    let f = kiln::fuel(&coal, &e()).unwrap();
    let batch = kiln::reference_batch(
        1000.0,
        kiln::settings().unwrap().glass.calibration.reference_glass,
        &e(),
    )
    .unwrap();
    let (_, heat) = kiln::glass_day(&batch, GlassFurnace::Crucible, 1.2, &f, &e()).unwrap();
    assert_eq!(heat.charge_share(heat.fuel_kg), 1.0);
    assert_eq!(
        heat.charge_share(heat.wall_j / heat.net_j_per_kg * 0.5),
        0.0
    );
    let half = (heat.wall_j + 0.5 * heat.process_j) / heat.net_j_per_kg;
    assert!((heat.charge_share(half) - 0.5).abs() < 1e-9);
    // Deterministic.
    let again = kiln::glass_day(&batch, GlassFurnace::Crucible, 1.2, &f, &e()).unwrap();
    assert_eq!(again.1, heat);
}

#[test]
fn the_glass_core_decides_whether_the_batch_melts() {
    // 80/10/10 melts above 1311 C (CER1b-1 4.3): both furnaces; a silica
    // batch without soda stays unmelted in the crucible furnace.
    let s = kiln::settings().unwrap();
    let coal = kiln::fuel(&coal("usbm-b510-390"), &e()).unwrap();
    let silica = kiln::reference_batch(
        1000.0,
        kiln::ReferenceGlass {
            sio2: 0.92,
            na2o: 0.04,
            cao: 0.04,
        },
        &e(),
    )
    .unwrap();
    let (melt, _) = kiln::glass_day(&silica, GlassFurnace::Crucible, 1.2, &coal, &e()).unwrap();
    assert_ne!(
        melt.product.glass.as_ref().unwrap().melt.state,
        glass::model::MeltState::Melted
    );
    let census = kiln::reference_batch(1000.0, s.glass.calibration.reference_glass, &e()).unwrap();
    let (melt, _) = kiln::glass_day(&census, GlassFurnace::Crucible, 1.2, &coal, &e()).unwrap();
    assert_eq!(
        melt.product.glass.as_ref().unwrap().melt.state,
        glass::model::MeltState::Melted
    );
}

/// The independent comparisons (docs/process/CER1d.md, GLMKT1a 3-5). Run
/// with `--ignored --nocapture`.
#[test]
#[ignore]
fn report_numbers() {
    let coal = coal("usbm-b510-390");
    let pine = wood("usgs-sir2004-5292-pine");
    let g = kiln::glass_calibration().unwrap();
    let l = kiln::lime_calibration().unwrap();
    println!(
        "glass calibration: glass {:.3} t/day, batch {:.3} t/day, coal {:.3} t/day, process {:.2} GJ/day, net {:.2} MJ/kg, wall {:.0} kW",
        g.product_t_per_day,
        g.size_t_per_day,
        g.fuel_kg_per_day / 1000.0,
        g.process_j_per_day / 1e9,
        g.net_j_per_kg / 1e6,
        g.wall_w / 1000.0
    );
    println!(
        "lime calibration: lime {:.3} t/day, stone {:.3} t/day, coal {:.3} t/day, process {:.2} GJ/day, net {:.2} MJ/kg, wall {:.0} kW",
        l.product_t_per_day,
        l.size_t_per_day,
        l.fuel_kg_per_day / 1000.0,
        l.process_j_per_day / 1e9,
        l.net_j_per_kg / 1e6,
        l.wall_w / 1000.0
    );
    let c = kiln::fuel(&coal, &e()).unwrap();
    let w = kiln::fuel(&pine, &e()).unwrap();
    for (name, f) in [("coal 390", c), ("dry pine", w)] {
        println!(
            "{name}: combustion {:.2} MJ/kg, net at 1400 C {:.2}, 1500 C {:.2}, 500 C {:.2}, 300 C {:.2}",
            f.combustion_j_per_kg / 1e6,
            f.net_j_per_kg(1673.15).unwrap() / 1e6,
            f.net_j_per_kg(1773.15).unwrap() / 1e6,
            f.net_j_per_kg(773.15).unwrap() / 1e6,
            f.net_j_per_kg(573.15).unwrap() / 1e6
        );
    }
    let per_batch = reference_glass_per_batch();
    println!("glass per t of reference batch: {per_batch:.1} kg");
    for (label, furnace, t, fuel) in [
        (
            "small crucible works 0.40 t/day, coal",
            GlassFurnace::Crucible,
            0.40,
            &coal,
        ),
        (
            "Marson size 1.09 t/day, coal (calibration)",
            GlassFurnace::Crucible,
            1.0886,
            &coal,
        ),
        (
            "Marinha Grande 0.82 t/day, dry pine",
            GlassFurnace::Crucible,
            300.0 / 365.0,
            &pine,
        ),
        (
            "Siemens tank 3.36 t/day, coal",
            GlassFurnace::Regenerative,
            3.36,
            &coal,
        ),
        (
            "Siemens tank 3.69 t/day, coal",
            GlassFurnace::Regenerative,
            3.69,
            &coal,
        ),
        (
            "Siemens tank 4.02 t/day, coal",
            GlassFurnace::Regenerative,
            4.02,
            &coal,
        ),
        (
            "regenerative 0.40 t/day, coal",
            GlassFurnace::Regenerative,
            0.40,
            &coal,
        ),
        (
            "regenerative 1.09 t/day, coal",
            GlassFurnace::Regenerative,
            1.0886,
            &coal,
        ),
        (
            "regenerative 10 t/day, coal",
            GlassFurnace::Regenerative,
            10.0,
            &coal,
        ),
        (
            "crucible 3.69 t/day, coal",
            GlassFurnace::Crucible,
            3.69,
            &coal,
        ),
    ] {
        println!(
            "{label}: {:.3} t fuel / t glass",
            glass_fuel_per_t(furnace, t, fuel)
        );
    }
    for (label, t, fuel) in [
        (
            "NBS natural draft 10.61 t/day, coal (calibration)",
            11.7 * 0.90718474,
            &coal,
        ),
        (
            "NBS forced draft 11.43 t/day, coal",
            12.6 * 0.90718474,
            &coal,
        ),
        (
            "NBS producer gas 9.43 t/day, coal",
            10.4 * 0.90718474,
            &coal,
        ),
        ("NBS wood 10.4 t/day, dry pine", 11.5 * 0.90718474, &pine),
        ("Indiana pot kiln 6.5 t/day, coal", 6.5, &coal),
        ("small kiln 2.5 t/day, coal", 2.5, &coal),
    ] {
        println!(
            "{label}: {:.3} t fuel / t quicklime",
            lime_fuel_per_t(t, fuel)
        );
    }
}
