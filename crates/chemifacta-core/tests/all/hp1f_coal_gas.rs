//! HP1f-1: synthesis gas from coke (docs/process/HP1f-1.md). Sources are
//! reproduced or compared, never fitted, except the copper liquor's two
//! constants (data/hp/hp1f.toml).

use crate::cpu_time::CpuTimer;
use std::collections::BTreeMap;

use chemifacta_core::{
    element::ElementTable,
    high_pressure::{
        ATM_PA, Gas, GasCharge, Gases, HpError, Refusal,
        coal_gas::{
            self, CokeCharge, CopperLiquor, Generator, adiabatic_shift, co2_solubility_ratio,
            copper_loading, copper_pressure_pa, copper_wash, generate, kremser, lean_loading,
            ln_shift_constant, regenerate, scrub, shift, water_for_residual,
        },
        compression::{CompressionSettings, compress},
        eos, molar_mass_kg,
        purification::{DryingAgent, dry, mix},
        synthesis::{CatalystKind, ConverterSettings, convert},
        thermo::thermo,
    },
    ledger::Ledger,
    metallurgy::{
        lot::{Component, Lot},
        thermo::Species,
    },
};

const C: f64 = 273.15;
const MMHG: f64 = 133.322_387_415;

fn el() -> ElementTable {
    ElementTable::builtin().unwrap()
}

fn close(a: f64, b: f64, tolerance: f64, what: &str) {
    assert!(
        (a - b).abs() <= tolerance,
        "{what}: {a} vs {b} (tolerance {tolerance})"
    );
}

fn refusal<T: std::fmt::Debug>(r: Result<T, HpError>) -> Refusal {
    match r {
        Err(HpError::Refused(x)) => x,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

fn property(id: &str) -> Vec<f64> {
    Ledger::builtin()
        .unwrap()
        .property(id)
        .unwrap()
        .values
        .clone()
}

/// The dry shares of a gas, percent.
fn dry_percent(g: &Gases, gas: Gas) -> f64 {
    100.0 * g.get(gas) / (g.total() - g.water)
}

/// A coke of the bench's make-up (data/hp/hp1f.toml), `kg` of it.
fn bench_coke(kg: f64) -> CokeCharge {
    let b = coal_gas::params().unwrap().bench;
    let mut fractions = BTreeMap::new();
    for (e, share) in [
        ("C", b.coke_carbon),
        ("H", b.coke_hydrogen),
        ("O", b.coke_oxygen),
        ("N", b.coke_nitrogen),
        ("S", b.coke_sulfur),
        ("Si", b.coke_ash),
    ] {
        fractions.insert(e.to_owned(), share);
    }
    let lot = Lot::new(
        "material.coke",
        "test",
        vec![Component::Matrix {
            record: "material.coke".into(),
            mass_kg: kg,
            mass_fractions: fractions,
        }],
    );
    CokeCharge::from_lot(&lot, &el()).unwrap()
}

#[test]
fn nasa_fits_of_co_and_methane_reproduce_the_formation_enthalpies() {
    let t = thermo().unwrap();
    for (gas, slug) in [
        (Gas::CarbonMonoxide, "carbon_monoxide"),
        (Gas::Methane, "methane"),
    ] {
        let h = property(&format!("coalgas.nasa.{slug}.formation_enthalpy"))[0];
        let p = t.nasa_point(slug, 298.15).unwrap();
        close(p.h, h, 1.0, slug);
        close(t.ideal(gas, 298.15).unwrap().h, h, 1.0, slug);
    }
    // The equation of state's constants from the printed saturation rows.
    let c = eos::critical().unwrap();
    for (gas, tc, pc, omega) in [
        (Gas::CarbonMonoxide, 134.15, 35.0, 0.012),
        (Gas::Methane, 191.05, 45.8, 0.005),
    ] {
        close(c[&gas].temperature_k, tc, 0.01, "Tc");
        close(c[&gas].pressure_pa / ATM_PA, pc, 1e-6, "Pc");
        close(c[&gas].acentric, omega, 0.003, "omega");
    }
}

#[test]
fn the_shift_bed_reaches_equilibrium_at_its_exit() {
    // K = CO2 H2 / (CO H2O) from the NASA fits (docs/process/HP1f-1.md 2.3).
    for (c, k) in [(400.0, 12.2), (500.0, 5.11), (550.0, 3.61)] {
        close(
            ln_shift_constant(c + C).unwrap().exp(),
            k,
            0.02 * k,
            "shift K",
        );
    }
    // U.S. Ordnance Table III gas: CO2 4, CO 40, H2 38, N2 18.
    let mut feed = Gases::of(&[
        (Gas::CarbonDioxide, 4.0),
        (Gas::CarbonMonoxide, 40.0),
        (Gas::Hydrogen, 38.0),
        (Gas::Nitrogen, 18.0),
    ]);
    let charge = GasCharge::new(feed, ATM_PA, 298.15).unwrap();
    let s = shift(&charge, 3.0, 450.0 + C, 298.15).unwrap();
    close(s.outlet_k - C, 542.0, 2.0, "exit");
    close(
        dry_percent(&s.gas.amounts, Gas::CarbonMonoxide),
        2.24,
        0.05,
        "CO",
    );
    close(s.converted_mol / 40.0, 0.923, 0.002, "conversion");
    close(s.steam_fed_mol, 300.0, 1e-9, "steam");
    close(
        s.works_steam_mol().unwrap(),
        s.converted_mol + 0.35 * (300.0 - s.converted_mol),
        1e-9,
        "works steam",
    );
    // Less steam: a hotter bed and more CO left.
    feed.water = 140.0;
    let (hot, extent) = adiabatic_shift(&feed, 450.0 + C).unwrap();
    close(hot - C, 585.0, 3.0, "exit with 1.4 steam");
    assert!(extent / 40.0 < 0.82);
    assert_eq!(
        refusal(shift(&charge, 3.0, 380.0 + C, 298.15)),
        Refusal::TemperatureRange
    );
    assert_eq!(
        refusal(shift(&charge, 0.2, 450.0 + C, 298.15)),
        Refusal::SteamRange
    );
    assert_eq!(
        refusal(shift(&charge, 0.8, 550.0 + C, 298.15)),
        Refusal::ShiftOverheats
    );
}

#[test]
fn generators_close_on_the_coke_the_steam_and_the_air() {
    // The water gas of Greenwood's coke: 0.65 kg of 85 % carbon per Nm3.
    let per = coal_gas::water_gas_carbon_per_mol().unwrap();
    let coke_kg_per_stp_m3 = per * molar_mass_kg("C", &el()).unwrap()
        / 0.85
        / chemifacta_core::high_pressure::STP_MOLAR_VOLUME_M3;
    close(coke_kg_per_stp_m3, 0.652, 0.002, "coke per Nm3");
    let coke = bench_coke(1.0);
    let w = generate(Generator::WaterGas, &coke, 298.15).unwrap();
    let g = w.gas.amounts;
    for (gas, percent) in [
        (Gas::Hydrogen, 49.0),
        (Gas::CarbonMonoxide, 42.0),
        (Gas::CarbonDioxide, 4.0),
        (Gas::Methane, 0.5),
    ] {
        close(dry_percent(&g, gas), percent, 1e-9, "water gas");
    }
    close(
        dry_percent(&g, Gas::Nitrogen) + dry_percent(&g, Gas::Argon),
        4.5,
        1e-9,
        "inerts",
    );
    close(
        w.steam_fed_mol,
        2.0 * w.steam_decomposed_mol,
        1e-9,
        "excess",
    );
    close(w.hydrogen_sulfide_mol, coke.sulfur_mol, 1e-12, "sulphur");
    // The blow burns the carbon not in the gas.
    let blow_per = w.blow_gas.carbon_dioxide / (g.total() - g.water);
    assert!((0.5..0.65).contains(&blow_per), "{blow_per}");
    // Pure carbon, against the proposal of HP1f-1 2.1: the air the oxygen
    // needs brings the N2 and Ar.
    let carbon = CokeCharge {
        carbon_mol: 50.0,
        hydrogen_mol: 0.0,
        oxygen_mol: 0.0,
        nitrogen_mol: 0.0,
        sulfur_mol: 0.0,
        ash: Vec::new(),
    };
    let g = generate(Generator::ProducerGas, &carbon, 298.15)
        .unwrap()
        .gas
        .amounts;
    for (gas, percent, tolerance) in [
        (Gas::Hydrogen, 8.0, 0.2),
        (Gas::CarbonMonoxide, 29.0, 0.4),
        (Gas::CarbonDioxide, 5.0, 0.2),
        (Gas::Nitrogen, 57.5, 0.8),
        (Gas::Argon, 0.69, 0.05),
    ] {
        close(dry_percent(&g, gas), percent, tolerance, gas.formula());
    }
    let p = generate(Generator::ProducerGas, &coke, 298.15).unwrap();
    close(p.ash_carbon_mol, 0.05 * coke.carbon_mol, 1e-9, "ash loss");
    // A retort coke of the works (carbon and ash) works too.
    let lot = Lot::new(
        "material.coke",
        "works",
        vec![
            Component::Phase {
                species: Species::Carbon,
                mol: 50.0,
            },
            Component::Unresolved {
                record: "material.coal_ash".into(),
                mass_kg: 0.08,
            },
        ],
    );
    let works = CokeCharge::from_lot(&lot, &el()).unwrap();
    close(works.carbon_mol, 50.0, 1e-12, "carbon");
    let g = generate(Generator::WaterGas, &works, 298.15).unwrap();
    close(g.coke_carbon_mol, 50.0, 1e-12, "carbon");
    assert_eq!(g.ash_lot().components.len(), 1);
}

#[test]
fn co2_dissolves_as_the_ordnance_table_and_the_tower_follows_kremser() {
    // The table's points, as ratios to Henry's law.
    for (atm, c, ratio) in [(25.0, 0.0, 0.70), (25.0, 12.0, 0.71), (5.0, 12.0, 1.095)] {
        close(
            co2_solubility_ratio(atm * ATM_PA, c + C).unwrap(),
            ratio,
            0.012,
            "ratio",
        );
    }
    close(
        co2_solubility_ratio(0.0, 285.0).unwrap(),
        1.0,
        1e-12,
        "Henry",
    );
    // ICT p.260's 20 C measurement at 25 atm (not used): within 5 % of the
    // ratio held from 12 C.
    let measured = property("coalgas.ict3.carbon_dioxide.high_pressure_20c");
    let (p, v) = (measured[0], measured[1]);
    let k = property("coalgas.ict3.henry.carbon_dioxide")[9] * MMHG;
    let x = p * ATM_PA / k;
    // cm3 STP per cm3 solution to mole fraction (55.5 mol water per litre).
    let n = v / 22.414;
    let measured_x = n / (n + 55.4);
    close(
        measured_x / x,
        co2_solubility_ratio(p * ATM_PA, 293.15).unwrap(),
        0.05,
        "ICT 20 C",
    );
    close(kremser(1.0, 8), 8.0 / 9.0, 1e-12, "A = 1");
    close(kremser(0.01, 8), 0.01, 1e-4, "lean");
    assert!(kremser(2.0, 8) > 0.99);
    // The wash of a shifted gas at 25 atm and 15 C.
    let feed = GasCharge::new(
        Gases::of(&[
            (Gas::Hydrogen, 55.0),
            (Gas::Nitrogen, 14.0),
            (Gas::CarbonDioxide, 29.0),
            (Gas::CarbonMonoxide, 2.0),
        ]),
        ATM_PA,
        298.15,
    )
    .unwrap();
    let water = water_for_residual(&feed, 25.0 * ATM_PA, 288.15, 0.005).unwrap();
    let s = scrub(&feed, 25.0 * ATM_PA, 288.15, water).unwrap();
    close(
        dry_percent(&s.gas.amounts, Gas::CarbonDioxide),
        0.5,
        1e-6,
        "residual",
    );
    println!(
        "wash: {:.1} mol water per mol dry feed, A_CO2 {:.2}, ratio {:.3}, H2 lost {:.2} %, N2 lost {:.2} %, CO lost {:.2} %, work {:.0} J per mol feed (compressor {:.0}, pump {:.0}, wheel {:.0})",
        water / 100.0,
        s.co2_absorption_factor,
        s.co2_ratio,
        100.0 * s.released.hydrogen / 55.0,
        100.0 * s.released.nitrogen / 14.0,
        100.0 * s.released.carbon_monoxide / 2.0,
        s.net_work_j() / 100.0,
        s.compression_j / 100.0,
        s.pump_j / 100.0,
        s.turbine_j / 100.0,
    );
    // The doubled H2 and N2 loss: a few percent (U.S. Ordnance p.111 about
    // 10 % at its water rate).
    assert!(s.released.hydrogen / 55.0 > 0.02 && s.released.hydrogen / 55.0 < 0.10);
    // Colder water takes more up: less water for the same CO2 left.
    let cold = water_for_residual(&feed, 25.0 * ATM_PA, 278.15, 0.005).unwrap();
    assert!(cold < water);
    assert_eq!(
        refusal(scrub(&feed, 40.0 * ATM_PA, 288.15, water)),
        Refusal::PressureRange
    );
    assert_eq!(
        refusal(scrub(&feed, 25.0 * ATM_PA, 298.15, water)),
        Refusal::TemperatureRange
    );
}

#[test]
fn the_copper_fit_matches_the_measurements_and_washes_to_the_lean_loading() {
    let rows = property("coalgas.ict3.copper_liquor.carbon_monoxide");
    let copper = property("coalgas.ict3.copper_liquor.composition")[0];
    let capacity = copper * 22.414;
    let mut sum = 0.0;
    for r in rows.chunks(3) {
        let model = capacity * copper_loading(r[1] * MMHG, r[0] + C).unwrap();
        sum += ((model - r[2]) / r[2]).powi(2);
    }
    let rms = (sum / (rows.len() / 3) as f64).sqrt();
    assert!(rms < 0.06, "rms {rms}");
    // Regeneration at 70 C leaves about 0.1.
    close(lean_loading(343.15).unwrap(), 0.099, 0.002, "lean");
    let liquor = CopperLiquor::lean(5.0, 343.15).unwrap();
    close(liquor.litres().unwrap(), 5.0, 1e-9, "litres");
    let feed = GasCharge::new(
        Gases::of(&[
            (Gas::Hydrogen, 74.0),
            (Gas::Nitrogen, 23.0),
            (Gas::CarbonMonoxide, 2.5),
            (Gas::CarbonDioxide, 0.5),
        ]),
        200.0 * ATM_PA,
        283.15,
    )
    .unwrap();
    let w = copper_wash(&feed, &liquor, 283.15).unwrap();
    let out = w.gas.amounts.fraction(Gas::CarbonMonoxide);
    // HP1f-1 3.4: about 0.008 % CO at 10 C and 200 atm.
    close(100.0 * out, 0.008, 0.001, "outlet CO %");
    close(
        copper_pressure_pa(liquor.loading(), 283.15).unwrap() / feed.pressure_pa,
        out,
        1e-9,
        "equilibrium",
    );
    close(w.absorbed.hydrogen, 0.74, 1e-9, "H2 1 %");
    assert!(w.least_copper_mol > 0.0 && w.least_copper_mol < liquor.copper_mol);
    assert_eq!(
        refusal(copper_wash(
            &feed,
            &CopperLiquor::lean(0.1, 343.15).unwrap(),
            283.15
        )),
        Refusal::CopperLiquorShort
    );
    let low = GasCharge::new(feed.amounts, 10.0 * ATM_PA, 283.15).unwrap();
    assert_eq!(
        refusal(copper_wash(&low, &liquor, 283.15)),
        Refusal::PressureRange
    );
    let r = regenerate(&w.liquor, 343.15, 298.15).unwrap();
    close(
        r.liquor.loading(),
        lean_loading(343.15).unwrap(),
        1e-9,
        "lean",
    );
    close(
        r.released.carbon_monoxide,
        w.absorbed.carbon_monoxide,
        1e-9,
        "CO back",
    );
    close(r.released.nitrogen, w.absorbed.nitrogen, 1e-12, "N2 back");
    assert!(r.steam_kg > 0.0 && r.heat_j > 0.0);
    // Cooler regeneration keeps more CO in the liquor.
    assert!(lean_loading(333.15).unwrap() > lean_loading(353.15).unwrap());
}

#[test]
fn carbon_monoxide_poisons_the_synthesis_as_water_and_is_limited() {
    let syngas = |co: f64| {
        Gases::of(&[
            (Gas::Hydrogen, 0.75 * (1.0 - co)),
            (Gas::Nitrogen, 0.25 * (1.0 - co)),
            (Gas::CarbonMonoxide, co),
        ])
    };
    let settings = ConverterSettings {
        bed_k: 450.0 + C,
        catalyst: CatalystKind::FusedIron,
        space_velocity_per_h: 20_000.0,
    };
    let pure = convert(&syngas(0.0), 100.0 * ATM_PA, &settings).unwrap();
    assert_eq!(pure.methane_from_monoxide_mol, 0.0);
    let with = convert(&syngas(1.5e-4), 100.0 * ATM_PA, &settings).unwrap();
    close(with.methane_from_monoxide_mol, 1.5e-4, 1e-12, "methane");
    close(with.outlet.methane, 1.5e-4, 1e-12, "methane kept");
    assert_eq!(with.outlet.carbon_monoxide, 0.0);
    assert!(with.poison_activity < pure.poison_activity);
    assert!(with.outlet.ammonia < pure.outlet.ammonia);
    println!(
        "NH3 out at 450 C, 100 atm, SV 20000: pure {:.2} %, 0.015 % CO {:.2} %",
        100.0 * pure.outlet.fraction(Gas::Ammonia),
        100.0 * with.outlet.fraction(Gas::Ammonia)
    );
    assert_eq!(
        refusal(convert(&syngas(3.0e-4), 100.0 * ATM_PA, &settings)),
        Refusal::CarbonMonoxide
    );
}

#[test]
fn gases_leave_zero_co_and_methane_out_of_records() {
    let old = Gases::of(&[(Gas::Hydrogen, 3.0), (Gas::Nitrogen, 1.0)]);
    let text = serde_json::to_string(&old).unwrap();
    assert!(!text.contains("carbon_monoxide") && !text.contains("methane"));
    assert_eq!(serde_json::from_str::<Gases>(&text).unwrap(), old);
    let new = Gases::of(&[(Gas::Methane, 1.0)]);
    let text = serde_json::to_string(&new).unwrap();
    assert!(text.contains("\"methane\":1.0"));
    assert_eq!(serde_json::from_str::<Gases>(&text).unwrap(), new);
}

/// The whole train on 1 kmol of water gas, to synthesis gas; the coke per
/// tonne of ammonia the model comes to (reported, not fitted).
#[test]
fn the_train_makes_synthesis_gas_and_reports_the_coke_per_tonne() {
    let unit_water = generate(Generator::WaterGas, &bench_coke(1.0), 298.15).unwrap();
    let unit_producer = generate(Generator::ProducerGas, &bench_coke(1.0), 298.15).unwrap();
    // The producer coke per kg of water gas coke for H2 : N2 = 3, the CO
    // counted as the H2 it becomes (about 99 % with the CO returned).
    let h2 = |g: &Gases| g.hydrogen + 0.99 * g.carbon_monoxide;
    let (w, p) = (unit_water.gas.amounts, unit_producer.gas.amounts);
    let share = (h2(&w) - 3.0 * w.nitrogen) / (3.0 * p.nitrogen - h2(&p));
    let producer = generate(Generator::ProducerGas, &bench_coke(share), 298.15).unwrap();
    let mixed = mix(&unit_water.gas, &producer.gas).unwrap();
    let coke_kg = 1.0 + share;
    let water_gas_dry = w.total() - w.water;
    let producer_dry = producer.gas.amounts.total() - producer.gas.amounts.water;
    let s = shift(&mixed, 3.0, 450.0 + C, 298.15).unwrap();
    let water = water_for_residual(&s.gas, 25.0 * ATM_PA, 288.15, 0.005).unwrap();
    let washed = scrub(&s.gas, 25.0 * ATM_PA, 288.15, water).unwrap();
    let pressed = compress(
        &washed.gas,
        &CompressionSettings {
            outlet_pa: 200.0 * ATM_PA,
            stages: 4,
            cooling_k: 288.15,
        },
    )
    .unwrap();
    let litres = 2.0 * pressed.gas.amounts.carbon_monoxide / (0.84 * 0.7);
    let copper = copper_wash(
        &pressed.gas,
        &CopperLiquor::lean(litres, 343.15).unwrap(),
        283.15,
    )
    .unwrap();
    let mut warm = copper.gas.clone();
    warm.temperature_k = 298.15;
    let dried = dry(
        &warm,
        DryingAgent::CausticSoda,
        10.0 * copper.gas.amounts.carbon_dioxide + 20.0,
    )
    .unwrap();
    let g = dried.gas.amounts;
    let co = g.fraction(Gas::CarbonMonoxide);
    assert!(co < 2.0e-4, "CO {co}");
    assert!(g.fraction(Gas::CarbonDioxide) < 1.0e-5);
    // The returned CO of the regeneration is worth about 1 % more H2.
    let ratio = g.hydrogen / g.nitrogen;
    assert!((2.7..3.3).contains(&ratio), "H2:N2 {ratio}");
    // Ammonia at 99 % of the limiting gas (purge and leaks about 1 %), the
    // regeneration's CO counted back as H2.
    let back = copper.absorbed.carbon_monoxide;
    let nh3_mol = 0.99 * (2.0 / 3.0 * (g.hydrogen + back)).min(2.0 * g.nitrogen);
    let tonne = nh3_mol * molar_mass_kg("NH3", &el()).unwrap() / 1000.0;
    let water_t = water * molar_mass_kg("H2O", &el()).unwrap() / 1000.0 / tonne;
    println!(
        "per t NH3: coke {:.2} t (water gas : producer gas {:.2}), wash water {:.0} t, H2:N2 {:.2}, CO after wash {:.4} %, steam gen {:.2} t, shift {:.2} t",
        coke_kg / 1000.0 / tonne,
        water_gas_dry / producer_dry,
        water_t,
        ratio,
        100.0 * co,
        (unit_water.steam_fed_mol + producer.steam_fed_mol) * 0.018015 / 1000.0 / tonne,
        s.works_steam_mol().unwrap() * 0.018015 / 1000.0 / tonne,
    );
    let coke_t = coke_kg / 1000.0 / tonne;
    assert!((1.2..2.0).contains(&coke_t), "coke {coke_t}");
}

/// HP1f-1.1: the works' template per kg of coke, reported per tonne of
/// ammonia (not fitted to any works' figure).
#[test]
fn the_coal_works_template_closes_and_reports_per_tonne() {
    use chemifacta_core::high_pressure::{
        coal_plant::{CokeComposition, template},
        compression::Drive,
        plant::PlantConditions,
    };
    let coke = CokeComposition::reference().unwrap();
    let at = |pressure_atm, bed_c| PlantConditions {
        pressure_atm,
        bed_c,
    };
    for conditions in [at(200, 500), at(100, 450), at(300, 550)] {
        let started = CpuTimer::start();
        let t = template(conditions, coke).unwrap();
        let solved = started.elapsed();
        let elements = el();
        let kg = t.ammonia_kg_per_kg_coke(&elements).unwrap();
        let per_t = 1.0 / kg;
        let mol = |n: f64, f: &str| n * molar_mass_kg(f, &elements).unwrap() * per_t;
        let electric = t.drive_energy(Drive::Electric).unwrap().electric_j / 3.6e6 * per_t * 1000.0;
        let engine = t.drive_energy(Drive::Steam).unwrap().steam_kg * per_t;
        println!(
            "{} atm {} C: coke {:.3} t/t, producer share {:.3}, process steam {:.2} t/t, engine steam {:.2} t/t or {:.0} kWh/t, wash water {:.0} t/t, NaOH {:.1} kg/t, CO in {:.4} %, outlet NH3 {:.1} %, shift out {:.0} C, solved in {:?}",
            conditions.pressure_atm,
            conditions.bed_c,
            per_t,
            t.producer_share,
            t.process_steam_kg(&elements).unwrap() * per_t / 1.0,
            engine,
            electric,
            mol(t.scrub_water_mol, "H2O"),
            mol(2.0 * t.caustic_co2_mol, "NaOH") * 1000.0,
            100.0 * t.makeup_co_fraction,
            100.0 * t.outlet_ammonia_fraction,
            t.shift_outlet_k - C,
            solved,
        );
        close(t.makeup_h2_per_n2, 3.0, 1e-8, "H2:N2");
        assert!(t.makeup_co_fraction <= 2.0e-4);
        // Between the theory of the shift (0.53 t carbon) and the works'
        // 2.5 t.
        assert!((1.0..3.0).contains(&per_t), "coke {per_t}");
        // The same coke gives the same template.
        let again = template(conditions, coke).unwrap();
        assert_eq!(*t, *again);
    }
    assert_eq!(
        template(at(99, 500), coke).map(|_| ()).unwrap_err(),
        HpError::Refused(Refusal::PressureRange)
    );
    // A coke with half its carbon as other matter still closes.
    let mut poor = coke;
    poor.carbon_mol_per_kg *= 0.5;
    let t = template(at(200, 500), poor).unwrap();
    assert!(t.ammonia_kg_per_kg_coke(&el()).unwrap() > 0.0);
}
