//! HP1b: gases at high pressure and ammonia synthesis
//! (docs/process/HP1b.md). Historical readings are compared, not fitted,
//! except the two rate and two poison points named in data/hp/hp1b.toml.

use chemifacta_core::{
    electro::{
        ATMOSPHERIC_PRESSURE_PA,
        chlor_alkali::{DiaphragmCell, lots as chlor_lots},
    },
    element::ElementTable,
    high_pressure::{
        ATM_PA, GAS_CONSTANT, Gas, GasCharge, Gases, HpError, Refusal,
        compression::{CompressionSettings, Drive, compress, drive_energy},
        eos,
        purification::{
            self, DryingAgent, RecoverySettings, air, burn_hydrogen, deoxidize, dry,
            electrolytic_hydrogen, mix, recover_hydrogen, wash,
        },
        separation::{condense, liquid_ammonia_enthalpy, saturated_ammonia_fraction, saturation},
        synthesis::{
            CatalystKind, ConverterSettings, convert, equilibrium, ln_equilibrium_constant,
            poison_activity,
        },
        synthesis_loop::{LoopSettings, MakeupPoint, solve},
        thermo::{NASA_SPECIES, thermo},
    },
    ledger::Ledger,
    metallurgy::lot::{Component, Lot},
};

const C: f64 = 273.15;

fn syngas(mol: f64) -> Gases {
    Gases::of(&[(Gas::Nitrogen, 0.25 * mol), (Gas::Hydrogen, 0.75 * mol)])
}

fn refusal<T: std::fmt::Debug>(r: Result<T, HpError>) -> Refusal {
    match r {
        Err(HpError::Refused(x)) => x,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

fn close(a: f64, b: f64, tolerance: f64, what: &str) {
    assert!(
        (a - b).abs() <= tolerance,
        "{what}: {a} vs {b} (tolerance {tolerance})"
    );
}

fn elements() -> ElementTable {
    ElementTable::builtin().unwrap()
}

fn same_elements(a: &Gases, b: &Gases, relative: f64) {
    let e = elements();
    let (a, b) = (a.element_mol(&e).unwrap(), b.element_mol(&e).unwrap());
    let scale = a.values().fold(1.0_f64, |m, v| m.max(v.abs()));
    for key in a.keys().chain(b.keys()) {
        let d = a.get(key).unwrap_or(&0.0) - b.get(key).unwrap_or(&0.0);
        assert!(d.abs() <= relative * scale, "{key}: {d}");
    }
}

#[test]
fn nasa_coefficients_reproduce_the_report_and_agree_with_b2131() {
    let t = thermo().unwrap();
    let ledger = Ledger::builtin().unwrap();
    for slug in NASA_SPECIES {
        let hf = ledger
            .property(&format!("nasa.{slug}.formation_enthalpy"))
            .unwrap()
            .values[0];
        let p = t.nasa_point(slug, 298.15).unwrap();
        close(p.h, hf, 1.0, slug);
        // Continuous at the interval join.
        let below = t.nasa_point(slug, 999.999_999).unwrap();
        let above = t.nasa_point(slug, 1_000.000_001).unwrap();
        close(below.h, above.h, 0.01, slug);
        close(below.s, above.s, 1e-4, slug);
    }
    // Printed entropies at 298.15 K (NASA TP appendix B).
    for (slug, s) in [
        ("nitric_oxide", 210.748),
        ("nitric_acid_vapour", 266.878),
        ("dinitrogen_tetroxide", 304.451),
        ("nitrogen_dioxide", 240.171),
        ("argon", 154.847),
    ] {
        close(t.nasa_point(slug, 298.15).unwrap().s, s, 0.002, slug);
    }
    for gas in [
        Gas::Hydrogen,
        Gas::Nitrogen,
        Gas::Oxygen,
        Gas::Ammonia,
        Gas::Water,
        Gas::CarbonDioxide,
    ] {
        let slug = match gas {
            Gas::Water => "water_vapour",
            Gas::CarbonDioxide => "carbon_dioxide",
            Gas::Hydrogen => "hydrogen",
            Gas::Nitrogen => "nitrogen",
            Gas::Oxygen => "oxygen",
            _ => "ammonia",
        };
        let base = t.ideal(gas, 298.15).unwrap();
        let nasa_base = t.nasa_point(slug, 298.15).unwrap();
        for kelvin in [500.0, 700.0, 900.0] {
            let b = t.ideal(gas, kelvin).unwrap();
            let n = t.nasa_point(slug, kelvin).unwrap();
            let (db, dn) = (b.h - base.h, n.h - nasa_base.h);
            close(db, dn, 0.006 * dn.abs(), slug);
            close(b.s - base.s, n.s - nasa_base.s, 0.4, slug);
        }
    }
}

#[test]
fn interpolation_keeps_the_rows_and_is_consistent_between_them() {
    let t = thermo().unwrap();
    // Printed rows (Bulletin 2131 p.121).
    let p = t.ideal(Gas::Ammonia, 700.0).unwrap();
    close(p.s, 227.78, 1e-9, "S 700");
    close(p.h, -45_900.0 + 700.0 * 24.08, 1.0, "H 700");
    assert!(!p.estimated);
    for gas in Gas::ALL {
        for kelvin in [250.0, 298.15, 450.0, 650.0, 751.0, 850.0] {
            let h = 1e-3;
            let (a, b) = (
                t.ideal(gas, kelvin - h).unwrap(),
                t.ideal(gas, kelvin + h).unwrap(),
            );
            let mid = t.ideal(gas, kelvin).unwrap();
            let cp = (b.h - a.h) / (2.0 * h);
            let t_ds = kelvin * (b.s - a.s) / (2.0 * h);
            close(cp, mid.cp, 0.2, "dH/dT");
            close(t_ds, cp, 0.2, "T dS/dT");
        }
    }
    assert_eq!(
        refusal(t.ideal(Gas::Nitrogen, 150.0)),
        Refusal::TemperatureRange
    );
}

#[test]
fn critical_constants_come_from_their_definitions() {
    let c = eos::critical().unwrap();
    // Acentric factors worked out from each publication's vapour pressure.
    for (gas, tc, pc_atm, omega) in [
        (Gas::Hydrogen, 33.24, 12.80, -0.2171),
        (Gas::Nitrogen, 126.02, 33.49, 0.049),
        (Gas::Argon, 150.71, 47.996, -0.0025),
        (Gas::Oxygen, 154.33, 49.713, 0.0293),
        (Gas::Ammonia, 405.55, 111.5, 0.2532),
    ] {
        let x = c[&gas];
        close(x.temperature_k, tc, 0.01, "Tc");
        close(x.pressure_pa / ATM_PA, pc_atm, 1e-6, "Pc");
        close(x.acentric, omega, 0.001, "omega");
    }
    // The ideal limit and the departures' consistency (dH/dP at constant T
    // against T and S).
    let gas = syngas(1.0);
    let low = eos::state(&gas, 700.0, 100.0).unwrap();
    close(low.compressibility, 1.0, 1e-5, "Z at 100 Pa");
    let h = |t: f64| eos::enthalpy(&gas, t, 2.0e7).unwrap();
    let s = |t: f64| eos::entropy(&gas, t, 2.0e7).unwrap();
    let d = 1e-3;
    close(
        (h(600.0 + d) - h(600.0 - d)) / (2.0 * d),
        600.0 * (s(600.0 + d) - s(600.0 - d)) / (2.0 * d),
        0.05,
        "real-gas dH/dT = T dS/dT",
    );
}

/// Ideal 3 H2 : N2 equilibrium mole fraction from K alone.
fn ideal_fraction(t: f64, pressure_atm: f64) -> f64 {
    let k = ln_equilibrium_constant(t).unwrap().exp();
    let a = pressure_atm * ATM_PA / 1e5 * (27.0 * k / 256.0).sqrt();
    // x / (1 - x)^2 = a
    ((2.0 * a + 1.0) - (4.0 * a + 1.0).sqrt()) / (2.0 * a)
}

#[test]
fn ideal_equilibrium_matches_the_1922_table_of_calculated_values() {
    // U.S. Ordnance (1922) Table IX p.115 (an ideal-gas calculation).
    for (celsius, values) in [
        (400.0, [10.7, 25.1, 36.3, 52.0]),
        (500.0, [3.6, 10.4, 17.6, 31.0]),
        (600.0, [1.4, 4.5, 8.2, 17.0]),
    ] {
        for (p, table) in [30.0, 100.0, 200.0, 500.0].into_iter().zip(values) {
            let model = 100.0 * ideal_fraction(celsius + C, p);
            close(model, table, 0.035 * table, "Table IX");
        }
    }
}

#[test]
fn real_equilibrium_against_the_measured_constants() {
    let ledger = Ledger::builtin().unwrap();
    let rows = &ledger.property("ict7.ammonia.synthesis_kp").unwrap().values;
    let mut worst: f64 = 0.0;
    for r in rows.chunks(3) {
        let (p, t, kp) = (r[0], r[1], r[2]);
        if p > 600.0 {
            continue;
        }
        // x / (1-x)^2 = (1/4)^(1/2) (3/4)^(3/2) Kp P for 3 H2 : N2.
        let a = 0.5 * 0.75f64.powf(1.5) * kp * p;
        let measured = 100.0 * ((2.0 * a + 1.0) - (4.0 * a + 1.0).sqrt()) / (2.0 * a);
        let eq = equilibrium(&syngas(1.0), t, p * ATM_PA).unwrap();
        let model = 100.0 * eq.fraction(Gas::Ammonia);
        let ideal = 100.0 * ideal_fraction(t, p);
        println!(
            "ICT {p:6.0} atm {t:6.1} K: measured {measured:6.2} PR {model:6.2} ideal {ideal:6.2}"
        );
        let limit = if p <= 300.0 { 1.5 } else { 3.0 };
        close(model, measured, limit, "ICT");
        if p <= 300.0 {
            worst = worst.max((model - measured).abs());
        }
    }
    println!("largest difference to 300 atm: {worst:.2} points");
}

#[test]
fn equilibrium_follows_pressure_temperature_and_inerts() {
    let at = |t: f64, p: f64, argon: f64| {
        let mut g = syngas(1.0);
        g.argon = argon;
        equilibrium(&g, t, p * ATM_PA)
            .unwrap()
            .fraction(Gas::Ammonia)
    };
    assert!(at(723.15, 200.0, 0.0) > at(723.15, 100.0, 0.0));
    assert!(at(673.15, 100.0, 0.0) > at(723.15, 100.0, 0.0));
    assert!(at(723.15, 100.0, 0.0) > at(723.15, 100.0, 0.1));
    // Ammonia above equilibrium decomposes.
    let mut rich = syngas(0.5);
    rich.ammonia = 0.5;
    let back = equilibrium(&rich, 773.15, 10.0 * ATM_PA).unwrap();
    assert!(back.ammonia < 0.1);
    same_elements(&rich, &back, 1e-12);
    // Refusals.
    assert_eq!(
        refusal(equilibrium(&syngas(1.0), 723.15, 700.0 * ATM_PA)),
        Refusal::PressureRange
    );
    assert_eq!(
        refusal(equilibrium(&syngas(1.0), 400.0, 100.0 * ATM_PA)),
        Refusal::TemperatureRange
    );
    let mut dirty = syngas(1.0);
    dirty.carbon_dioxide = 1e-3;
    assert_eq!(
        refusal(equilibrium(&dirty, 723.15, 100.0 * ATM_PA)),
        Refusal::CarbonDioxide
    );
}

/// Outlet ammonia, mol %, of 3 H2 : N2 over the fused catalyst.
fn outlet(celsius: f64, atm: f64, velocity: f64, water: f64) -> f64 {
    let mut feed = syngas(1.0 - water);
    feed.water = water;
    let r = convert(
        &feed,
        atm * ATM_PA,
        &ConverterSettings {
            bed_k: celsius + C,
            catalyst: CatalystKind::FusedIron,
            space_velocity_per_h: velocity,
        },
    )
    .unwrap();
    same_elements(&feed, &r.outlet, 1e-12);
    100.0 * r.outlet.fraction(Gas::Ammonia)
}

#[test]
fn rate_law_meets_its_two_points_and_is_checked_on_the_rest() {
    // Calibration points (Fig. 8 curves II and I).
    close(
        outlet(450.0, 100.0, 20_000.0, 0.0),
        10.0,
        0.02,
        "calibration II",
    );
    close(
        outlet(412.0, 100.0, 5_000.0, 0.0),
        12.5,
        0.02,
        "calibration I",
    );
    // Independent: curve III (pressure, 450 C, 5000).
    for (p, figure) in [
        (20.0, 4.0),
        (40.0, 7.0),
        (60.0, 10.0),
        (80.0, 12.6),
        (95.0, 14.8),
    ] {
        let model = outlet(450.0, p, 5_000.0, 0.0);
        println!("III {p} atm: figure {figure} model {model:.2}");
        close(model, figure, 0.6, "curve III");
    }
    // Curve II (space velocity).
    for (v, figure) in [
        (4_000.0, 15.0),
        (9_000.0, 13.0),
        (15_000.0, 11.0),
        (30_000.0, 8.0),
        (44_000.0, 6.5),
    ] {
        let model = outlet(450.0, 100.0, v, 0.0);
        println!("II {v}: figure {figure} model {model:.2}");
        close(model, figure, 1.1, "curve II");
    }
    // Curve I: the best temperature, and equilibrium-limited when hot.
    let best = (0..=30)
        .map(|i| 400.0 + 4.0 * f64::from(i))
        .max_by(|a, b| outlet(*a, 100.0, 5_000.0, 0.0).total_cmp(&outlet(*b, 100.0, 5_000.0, 0.0)))
        .unwrap();
    assert!((430.0..=470.0).contains(&best), "optimum {best}");
    for (t, figure) in [(445.0, 14.5), (460.0, 14.0), (500.0, 10.0), (590.0, 4.0)] {
        let model = outlet(t, 100.0, 5_000.0, 0.0);
        println!("I {t} C: figure {figure} model {model:.2}");
        close(model, figure, 1.2, "curve I");
    }
    // Ernst (1928) at 475 C and 300 atm: the model is about 5 points high.
    let slow = outlet(475.0, 300.0, 10_000.0, 0.0);
    let fast = outlet(475.0, 300.0, 100_000.0, 0.0);
    println!("Ernst 475 C 300 atm: 25 -> {slow:.2}, 10 -> {fast:.2}");
    close(slow, 25.0, 6.0, "Ernst 10k");
    close(fast, 10.0, 6.0, "Ernst 100k");
}

#[test]
fn water_poisons_reversibly_and_more_when_cold() {
    let at = |t: f64, y: f64| outlet(t, 100.0, 5_000.0, y);
    // Calibration: the 0.05 % points as ratios to dry gas.
    close(
        at(450.0, 5e-4) / at(450.0, 0.0),
        5.4 / 14.8,
        0.01,
        "poison 450",
    );
    close(
        at(500.0, 5e-4) / at(500.0, 0.0),
        8.9 / 10.5,
        0.01,
        "poison 500",
    );
    // Independent readings of curve IV.
    for (t, y, figure, dry_figure) in [
        (450.0, 1e-4, 9.4, 14.8),
        (450.0, 2e-4, 7.3, 14.8),
        (450.0, 1e-3, 4.4, 14.8),
        (500.0, 1e-3, 7.6, 10.5),
    ] {
        let ratio = at(t, y) / at(t, 0.0);
        println!(
            "IV {t} C {y}: figure {:.2} model {ratio:.2}",
            figure / dry_figure
        );
        close(ratio, figure / dry_figure, 0.12, "curve IV");
    }
    // 0.01 % matters a lot at 450 C and less at 500 C.
    assert!(at(450.0, 1e-4) < 0.85 * at(450.0, 0.0));
    assert!(at(500.0, 1e-4) / at(500.0, 0.0) > at(450.0, 1e-4) / at(450.0, 0.0));
    assert!(poison_activity(1e-3, 723.15).unwrap() < poison_activity(1e-4, 723.15).unwrap());
    // Oxygen becomes water on the catalyst and poisons like it.
    let mut with_oxygen = syngas(1.0);
    with_oxygen.oxygen = 5e-4;
    let r = convert(
        &with_oxygen,
        100.0 * ATM_PA,
        &ConverterSettings {
            bed_k: 723.15,
            catalyst: CatalystKind::FusedIron,
            space_velocity_per_h: 5_000.0,
        },
    )
    .unwrap();
    close(r.water_from_oxygen_mol, 1e-3, 1e-12, "O2 to water");
    assert!(r.poison_activity < 0.05);
    assert_eq!(r.outlet.oxygen, 0.0);
    same_elements(&with_oxygen, &r.outlet, 1e-12);
}

#[test]
fn catalysts_ranges_and_decomposition() {
    let settings = |t: f64, kind: CatalystKind, v: f64| ConverterSettings {
        bed_k: t,
        catalyst: kind,
        space_velocity_per_h: v,
    };
    let feed = syngas(10.0);
    let p = 100.0 * ATM_PA;
    let fused = convert(
        &feed,
        p,
        &settings(723.15, CatalystKind::FusedIron, 5_000.0),
    )
    .unwrap();
    let plain = convert(
        &feed,
        p,
        &settings(723.15, CatalystKind::ReducedIron, 5_000.0),
    )
    .unwrap();
    println!(
        "450 C 100 atm 5000/h: fused {:.2} % reduced iron {:.2} %",
        100.0 * fused.outlet.fraction(Gas::Ammonia),
        100.0 * plain.outlet.fraction(Gas::Ammonia)
    );
    assert!(plain.extent_mol < 0.8 * fused.extent_mol);
    assert!(fused.heat_removed_j > 0.0);
    // Slow flow approaches equilibrium from either side.
    let slow = convert(&feed, p, &settings(773.15, CatalystKind::FusedIron, 100.0)).unwrap();
    close(
        slow.outlet.fraction(Gas::Ammonia),
        slow.equilibrium_ammonia_fraction,
        1e-3,
        "approach",
    );
    let mut rich = syngas(5.0);
    rich.ammonia = 5.0;
    let back = convert(
        &rich,
        p,
        &settings(773.15, CatalystKind::FusedIron, 5_000.0),
    )
    .unwrap();
    assert!(back.extent_mol < 0.0 && back.outlet.ammonia < 5.0);
    assert!(back.heat_removed_j < 0.0);
    same_elements(&rich, &back.outlet, 1e-12);
    assert!(!fused.pressure_extrapolated);
    assert!(
        convert(
            &feed,
            15.0 * ATM_PA,
            &settings(723.15, CatalystKind::FusedIron, 5_000.0)
        )
        .unwrap()
        .pressure_extrapolated
    );
    for (feed, pressure, t, v, why) in [
        (feed, p, 600.0, 5_000.0, Refusal::TemperatureRange),
        (feed, p, 900.0, 5_000.0, Refusal::TemperatureRange),
        (feed, 5.0 * ATM_PA, 723.15, 5_000.0, Refusal::PressureRange),
        (
            feed,
            650.0 * ATM_PA,
            723.15,
            5_000.0,
            Refusal::PressureRange,
        ),
        (feed, p, 723.15, 10.0, Refusal::SpaceVelocityRange),
        (Gases::default(), p, 723.15, 5_000.0, Refusal::NoGas),
    ] {
        assert_eq!(
            refusal(convert(
                &feed,
                pressure,
                &settings(t, CatalystKind::FusedIron, v)
            )),
            why
        );
    }
}

#[test]
fn condensation_against_tables_and_measurements() {
    // AR Table X (ideal fraction p_sat / 200 atm).
    for (celsius, table) in [
        (0.0, 2.1),
        (-10.0, 1.4),
        (-20.0, 0.91),
        (-30.0, 0.58),
        (-40.0, 0.34),
    ] {
        let ideal = 100.0 * saturation(celsius + C).unwrap().pressure_pa / (200.0 * ATM_PA);
        close(ideal, table, 0.06, "Table X");
    }
    // Ernst (1928) measured about 5.5 % at 15 C and 1.5 % at -20 C under 300
    // atm: the model lies above them (and above the ideal fraction), by 1.4
    // to 1.8 times.
    let others = syngas(1.0);
    let mut previous = 1.0;
    for (celsius, measured) in [(15.0, 5.5), (-20.0, 1.5)] {
        let y = 100.0
            * saturated_ammonia_fraction(&others, celsius + C, 300.0 * ATM_PA)
                .unwrap()
                .unwrap();
        let ideal = 100.0 * saturation(celsius + C).unwrap().pressure_pa / (300.0 * ATM_PA);
        println!("sep 300 atm {celsius} C: model {y:.2} ideal {ideal:.2} Ernst {measured}");
        assert!(y > ideal && y < 1.8 * measured && y > measured);
        assert!(y < previous * 100.0);
        previous = y / 100.0;
    }
    // Condensing a converter outlet: elements, heat and refrigeration.
    let mut hot = syngas(80.0);
    hot.ammonia = 15.0;
    hot.argon = 3.0;
    let feed = GasCharge::new(hot, 200.0 * ATM_PA, 723.15).unwrap();
    let water_cooled = condense(&feed, 288.15, 288.15).unwrap();
    let chilled = condense(&feed, 253.15, 288.15).unwrap();
    assert!(chilled.liquid_ammonia_mol > water_cooled.liquid_ammonia_mol);
    assert!(water_cooled.refrigeration_work_j == 0.0);
    assert!(chilled.refrigeration_work_j > 0.0);
    assert!(chilled.heat_removed_j > water_cooled.heat_removed_j);
    let mut back = chilled.vapour.amounts;
    back.ammonia += chilled.liquid_ammonia_mol;
    same_elements(&hot, &back, 1e-12);
    // Gas too lean to condense stays gas.
    let mut lean = syngas(100.0);
    lean.ammonia = 0.5;
    let dry_gas = condense(
        &GasCharge::new(lean, 100.0 * ATM_PA, 300.0).unwrap(),
        288.15,
        288.15,
    )
    .unwrap();
    assert_eq!(dry_gas.liquid_ammonia_mol, 0.0);
    assert_eq!(
        refusal(condense(&feed, 200.0, 288.15)),
        Refusal::TemperatureRange
    );
}

#[test]
fn compression_conserves_and_needs_enough_stages() {
    let mut wet = syngas(100.0);
    wet.water = 100.0 * 0.031;
    let feed = GasCharge::new(wet, ATM_PA, 298.15).unwrap();
    let settings = |stages| CompressionSettings {
        outlet_pa: 200.0 * ATM_PA,
        stages,
        cooling_k: 298.15,
    };
    let r = compress(&feed, &settings(5)).unwrap();
    let mut out = r.gas.amounts;
    out.water += r.drain_water_mol;
    same_elements(&wet, &out, 1e-12);
    assert!(r.gas.amounts.fraction(Gas::Water) < 2e-4);
    assert!(r.stages.iter().all(|s| s.discharge_k <= 473.15));
    // Energy: enthalpy in + work = enthalpy out + drain + coolers.
    let h_in = eos::enthalpy(&wet, 298.15, ATM_PA).unwrap();
    let h_out = eos::enthalpy(&r.gas.amounts, 298.15, 200.0 * ATM_PA).unwrap()
        + r.drain_water_mol * thermo().unwrap().liquid_water_enthalpy(298.15).unwrap();
    close(
        h_in + r.indicated_j,
        h_out + r.cooler_heat_j,
        1e-6 * r.indicated_j,
        "energy",
    );
    let efficiency = r.isothermal_efficiency();
    println!("isothermal efficiency over 5 stages: {efficiency:.3}");
    assert!((0.55..=0.75).contains(&efficiency));
    assert!(r.indicated_j > r.isothermal_j * efficiency);
    assert_eq!(
        refusal(compress(&feed, &settings(3))),
        Refusal::DischargeTooHot
    );
    // Dry make-up gas for 1 t of ammonia (3 H2 : N2, 1 -> 200 atm): the
    // survey's estimate is about 660 kWh at the shaft (HP1a 3.6).
    let gas_mol = 2.0 * 1e6 / 17.031;
    let dry_gas = GasCharge::new(syngas(gas_mol), ATM_PA, 298.15).unwrap();
    let t = compress(&dry_gas, &settings(6)).unwrap();
    let kwh = t.shaft_j / 3.6e6;
    println!("make-up compression per t NH3: {kwh:.0} kWh shaft");
    assert!((550.0..=780.0).contains(&kwh));
    // Both drives: the motor takes electricity, the engine steam.
    let electric = drive_energy(t.indicated_j, Drive::Electric).unwrap();
    let steam = drive_energy(t.indicated_j, Drive::Steam).unwrap();
    close(electric.electric_j, t.indicated_j / 0.9 / 0.9, 1.0, "motor");
    assert_eq!(steam.electric_j, 0.0);
    // 24 lb per indicated horsepower hour over 0.81.
    let per_kwh = steam.steam_kg / (t.indicated_j / 3.6e6);
    close(per_kwh, 18.03, 0.1, "steam kg/kWh");
    // Refusals.
    for (s, why) in [
        (
            CompressionSettings {
                outlet_pa: 700.0 * ATM_PA,
                stages: 8,
                cooling_k: 298.15,
            },
            Refusal::PressureRange,
        ),
        (
            CompressionSettings {
                outlet_pa: 10.0 * ATM_PA,
                stages: 9,
                cooling_k: 298.15,
            },
            Refusal::StagesRange,
        ),
        (
            CompressionSettings {
                outlet_pa: 10.0 * ATM_PA,
                stages: 2,
                cooling_k: 350.0,
            },
            Refusal::TemperatureRange,
        ),
    ] {
        assert_eq!(refusal(compress(&feed, &s)), why);
    }
    let knallgas = GasCharge::new(
        Gases::of(&[(Gas::Hydrogen, 2.0), (Gas::Oxygen, 1.0)]),
        ATM_PA,
        298.15,
    )
    .unwrap();
    assert_eq!(
        refusal(compress(&knallgas, &settings(5))),
        Refusal::ExplosiveMixture
    );
}

#[test]
fn burnt_hydrogen_makes_synthesis_gas_with_the_airs_argon() {
    // H2 per mol of dry air for 3 H2 : N2 after burning the oxygen.
    let a = purification::dry_air().unwrap();
    let per_air = 3.0 * a.nitrogen + 2.0 * a.oxygen;
    close(per_air, 2.761, 0.002, "H2 per air");
    let hydrogen = GasCharge::new(
        Gases::of(&[(Gas::Hydrogen, per_air * 10.0)]),
        ATM_PA,
        298.15,
    )
    .unwrap();
    let burnt = burn_hydrogen(&hydrogen, &air(10.0, 298.15).unwrap(), 298.15).unwrap();
    let g = burnt.gas.amounts;
    close(g.hydrogen / g.nitrogen, 3.0, 1e-9, "3 : 1");
    assert!(burnt.liquid_water_mol > 0.0 && burnt.heat_released_j > 0.0);
    assert_eq!(g.oxygen, 0.0);
    let argon = g.argon / (g.hydrogen + g.nitrogen + g.argon);
    close(argon, 0.0030, 0.0002, "argon");
    // The same hydrogen gives 0.848 of the ammonia that bought nitrogen
    // would (HP1a check 11).
    let ammonia_here = 2.0 * g.nitrogen;
    let ammonia_with_pure_nitrogen = 2.0 / 3.0 * hydrogen.amounts.hydrogen;
    close(
        ammonia_here / ammonia_with_pure_nitrogen,
        0.848,
        0.002,
        "yield",
    );
    // Too little hydrogen leaves oxygen: refused.
    let short = GasCharge::new(Gases::of(&[(Gas::Hydrogen, 3.0)]), ATM_PA, 298.15).unwrap();
    assert_eq!(
        refusal(burn_hydrogen(&short, &air(10.0, 298.15).unwrap(), 298.15)),
        Refusal::OxygenLeft
    );
}

fn elec2_cathode_gas() -> Lot {
    let chemical = |record: &str, formula: &str, mol: f64| Component::Chemical {
        record: record.into(),
        formula: formula.into(),
        phase: "g".into(),
        mol,
    };
    Lot::new(
        "material.electrolysis_gas",
        "",
        vec![
            chemical("substance.hydrogen", "H2", 10.0),
            chemical("species.legacy_002", "H2O", 9.0),
        ],
    )
}

/// The ELEC2b first-generation cell run for an hour: its cathode gas.
fn salt_cell_hydrogen() -> (Lot, f64) {
    let e = elements();
    let brine = |water: f64, salt: f64| {
        chlor_lots::prepare_brine(
            &chlor_lots::water(water).unwrap(),
            &chlor_lots::salt(salt).unwrap(),
            298.15,
            &e,
        )
        .unwrap()
    };
    let mut cell = DiaphragmCell::new(
        &chlor_lots::carbon_anode(0.2).unwrap(),
        &chlor_lots::iron_cathode(0.3).unwrap(),
        &brine(0.55, 0.1045),
        &brine(0.4, 0.2),
        Some(&chlor_lots::salt(0.4).unwrap()),
        0.01,
        298.15,
        ATMOSPHERIC_PRESSURE_PA,
        &e,
    )
    .unwrap();
    let r = cell.run(1.5, 3600.0, 358.15, &e).unwrap();
    (r.cathode_gas, r.h2_mol)
}

#[test]
fn the_salt_cells_hydrogen_is_recovered() {
    let (lot, made) = salt_cell_hydrogen();
    let hot = purification::cathode_gas(&lot, 358.15).unwrap();
    close(hot.amounts.hydrogen, made, 1e-12, "cell hydrogen");
    assert!(hot.amounts.fraction(Gas::Water) > 0.4);
    let train = recover_hydrogen(
        &hot,
        &RecoverySettings {
            wash_water_mol: 10.0,
            water_k: 288.15,
            deoxidizer_k: 573.15,
            agent: DryingAgent::Quicklime,
            agent_mol: 0.1,
        },
    )
    .unwrap();
    close(
        train.dried.gas.amounts.hydrogen,
        0.95 * made,
        1e-12,
        "recovered",
    );
    assert!(train.dried.gas.amounts.fraction(Gas::Water) < 3e-4);
}

#[test]
fn electrolytic_hydrogen_is_washed_deoxidized_and_dried() {
    // The salt cell's cathode gas leaves hot and wet.
    let hot = purification::cathode_gas(&elec2_cathode_gas(), 358.15).unwrap();
    let washed = wash(&hot, 2000.0, 288.15).unwrap();
    assert!(washed.gas.amounts.fraction(Gas::Water) < 0.02);
    assert!(washed.water_out_k > 288.15 && washed.water_out_k < 298.15);
    assert!(washed.water_out_mol > 2000.0);
    assert_eq!(refusal(wash(&hot, 100.0, 288.15)), Refusal::WashWaterShort);
    // With the air drawn in on collection.
    let raw = electrolytic_hydrogen(100.0, 0.005, 298.15).unwrap();
    assert!(raw.amounts.oxygen > 0.0 && raw.amounts.nitrogen > 0.0);
    let oxygen_free = deoxidize(&raw, 573.15).unwrap();
    assert_eq!(oxygen_free.gas.amounts.oxygen, 0.0);
    assert!(oxygen_free.water_made_mol > 0.0);
    let mut rich = raw.clone();
    rich.amounts.oxygen = 3.0;
    assert_eq!(
        refusal(deoxidize(&rich, 573.15)),
        Refusal::DeoxidizerOverheats
    );
    assert_eq!(refusal(deoxidize(&raw, 400.0)), Refusal::TemperatureRange);
    // Drying agents.
    let cool = wash(&raw, 1000.0, 288.15).unwrap().gas;
    let lime = dry(&cool, DryingAgent::Quicklime, 5.0).unwrap();
    assert!(lime.gas.amounts.fraction(Gas::Water) < 3e-4);
    assert_eq!(lime.gas.amounts.carbon_dioxide, cool.amounts.carbon_dioxide);
    let soda = dry(&cool, DryingAgent::CausticSoda, 20.0).unwrap();
    assert_eq!(soda.gas.amounts.carbon_dioxide, 0.0);
    assert!(soda.spent.sodium_carbonate_mol > 0.0);
    assert_eq!(
        refusal(dry(&cool, DryingAgent::Quicklime, 0.01)),
        Refusal::DesiccantShort
    );
    // Drying under pressure leaves a smaller mole fraction.
    let pressed = compress(
        &lime.gas,
        &CompressionSettings {
            outlet_pa: 100.0 * ATM_PA,
            stages: 5,
            cooling_k: 288.15,
        },
    )
    .unwrap()
    .gas;
    let redried = dry(&pressed, DryingAgent::Quicklime, 5.0).unwrap();
    assert!(redried.gas.amounts.fraction(Gas::Water) < 5e-6);
    // The plant's train on the cell gas, losing 5 % of the hydrogen.
    let train = recover_hydrogen(
        &hot,
        &RecoverySettings {
            wash_water_mol: 2000.0,
            water_k: 288.15,
            deoxidizer_k: 573.15,
            agent: DryingAgent::Quicklime,
            agent_mol: 5.0,
        },
    )
    .unwrap();
    close(
        train.vented.hydrogen,
        0.05 * hot.amounts.hydrogen,
        1e-9,
        "loss",
    );
    close(
        train.dried.gas.amounts.hydrogen,
        0.95 * hot.amounts.hydrogen,
        1e-9,
        "recovered",
    );
    // Mixing keeps elements; an explosive mix is refused.
    let a = air(1.0, 298.15).unwrap();
    let blend = mix(
        &train.dried.gas,
        &GasCharge::new(Gases::of(&[(Gas::Nitrogen, 3.0)]), ATM_PA, 310.0).unwrap(),
    )
    .unwrap();
    assert!(blend.temperature_k > 288.15 && blend.temperature_k < 310.0);
    assert_eq!(
        refusal(mix(
            &GasCharge::new(Gases::of(&[(Gas::Hydrogen, 1.0)]), ATM_PA, 298.15).unwrap(),
            &a
        )),
        Refusal::ExplosiveMixture
    );
}

/// Make-up per hour from burnt hydrogen, dried and compressed to the loop.
fn makeup(pressure_atm: f64) -> GasCharge {
    let a = purification::dry_air().unwrap();
    let h = GasCharge::new(
        Gases::of(&[(Gas::Hydrogen, (3.0 * a.nitrogen + 2.0 * a.oxygen) * 10.0)]),
        ATM_PA,
        298.15,
    )
    .unwrap();
    let g = burn_hydrogen(&h, &air(10.0, 298.15).unwrap(), 288.15)
        .unwrap()
        .gas;
    let g = dry(&g, DryingAgent::CausticSoda, 20.0).unwrap().gas;
    compress(
        &g,
        &CompressionSettings {
            outlet_pa: pressure_atm * ATM_PA,
            stages: 6,
            cooling_k: 288.15,
        },
    )
    .unwrap()
    .gas
}

fn loop_settings(purge: f64, point: MakeupPoint) -> LoopSettings {
    LoopSettings {
        pressure_pa: 200.0 * ATM_PA,
        bed_k: 773.15,
        catalyst: CatalystKind::FusedIron,
        catalyst_volume_m3: 0.01,
        condenser_k: 263.15,
        cooling_water_k: 288.15,
        purge_fraction: purge,
        leak_per_makeup: 0.05,
        pressure_drop_pa: 10.0 * ATM_PA,
        makeup: point,
    }
}

#[test]
fn recycle_loop_holds_argon_down_with_the_purge_and_closes() {
    let feed = makeup(200.0);
    let purged = solve(&feed, &loop_settings(0.02, MakeupPoint::BeforeSeparator)).unwrap();
    println!(
        "loop: {} iterations, SV {:.0}, outlet NH3 {:.1} %, argon {:.1} %, yield {:.3} of the nitrogen",
        purged.iterations,
        purged.space_velocity_per_h,
        100.0 * purged.outlet_ammonia_fraction(),
        100.0 * purged.inert_fraction(),
        purged.liquid_ammonia_mol / (2.0 * feed.amounts.nitrogen)
    );
    let mut out = purged.purge.plus(&purged.leak);
    out.ammonia += purged.liquid_ammonia_mol;
    out.water += purged.liquid_water_mol;
    same_elements(&feed.amounts, &out, 1e-6);
    let e = elements();
    close(
        out.mass_kg(&e).unwrap(),
        feed.amounts.mass_kg(&e).unwrap(),
        1e-6 * feed.amounts.mass_kg(&e).unwrap(),
        "mass",
    );
    // Energy: make-up + recycle work + feed heating = purge and leak +
    // liquid + heat taken from the bed and the condenser.
    for point in [MakeupPoint::BeforeSeparator, MakeupPoint::BeforeConverter] {
        let settings = loop_settings(0.02, point);
        let r = solve(&feed, &settings).unwrap();
        let p = settings.pressure_pa;
        let t = thermo().unwrap();
        let into = eos::enthalpy(&feed.amounts, feed.temperature_k, p).unwrap()
            + r.recycle_indicated_j
            + r.feed_heating_j;
        let from = eos::enthalpy(&r.purge.plus(&r.leak), settings.condenser_k, p).unwrap()
            + r.liquid_ammonia_mol * liquid_ammonia_enthalpy(settings.condenser_k).unwrap()
            + r.liquid_water_mol * t.liquid_water_enthalpy(settings.condenser_k).unwrap()
            + r.converter_heat_removed_j
            + r.condenser_heat_j;
        close(into, from, 1e-6 * r.condenser_heat_j, "loop energy");
        assert!(r.converter_heat_removed_j > 0.0 && r.condenser_heat_j > 0.0);
        assert!(r.recycle_indicated_j > 0.0 && r.refrigeration_work_j > 0.0);
    }
    assert!(purged.outlet_ammonia_fraction() > 0.05);
    assert!(purged.inert_fraction() > feed.amounts.fraction(Gas::Argon));
    let tight = solve(&feed, &loop_settings(0.005, MakeupPoint::BeforeSeparator)).unwrap();
    assert!(tight.inert_fraction() > purged.inert_fraction());
    assert!(tight.liquid_ammonia_mol > purged.liquid_ammonia_mol);
    // Make-up through the separator reaches the converter drier.
    let direct = solve(&feed, &loop_settings(0.02, MakeupPoint::BeforeConverter)).unwrap();
    assert!(
        direct.converter_feed.fraction(Gas::Water) > purged.converter_feed.fraction(Gas::Water)
    );
    assert!(direct.poison_activity < purged.poison_activity);
    let mut sealed = loop_settings(0.0, MakeupPoint::BeforeSeparator);
    sealed.leak_per_makeup = 0.0;
    assert_eq!(refusal(solve(&feed, &sealed)), Refusal::InertsAccumulate);
    // Determinism: the same inputs give the same bits.
    let again = solve(&feed, &loop_settings(0.02, MakeupPoint::BeforeSeparator)).unwrap();
    assert_eq!(again, purged);
    // Save and reload.
    let text = serde_json::to_string(&purged).unwrap();
    let back: chemifacta_core::high_pressure::synthesis_loop::LoopState =
        serde_json::from_str(&text).unwrap();
    assert_eq!(back, purged);
}

#[test]
fn same_inputs_give_the_same_results_and_states_reload() {
    let feed = GasCharge::new(syngas(5.0), ATM_PA, 298.15).unwrap();
    let s = CompressionSettings {
        outlet_pa: 150.0 * ATM_PA,
        stages: 5,
        cooling_k: 293.15,
    };
    let a = compress(&feed, &s).unwrap();
    assert_eq!(a, compress(&feed, &s).unwrap());
    let text = serde_json::to_string(&a).unwrap();
    let back: chemifacta_core::high_pressure::compression::Compressed =
        serde_json::from_str(&text).unwrap();
    assert_eq!(back, a);
    let c = ConverterSettings {
        bed_k: 723.15,
        catalyst: CatalystKind::FusedIron,
        space_velocity_per_h: 7_000.0,
    };
    let first = convert(&a.gas.amounts, a.gas.pressure_pa, &c).unwrap();
    assert_eq!(
        first,
        convert(&a.gas.amounts, a.gas.pressure_pa, &c).unwrap()
    );
    // The gas constant of the model is the SI one.
    close(GAS_CONSTANT, 8.314_462_618, 1e-9, "R");
}
