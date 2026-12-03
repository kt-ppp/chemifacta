//! HP1f-2a: the air separation (docs/process/HP1f-2.md). The measured
//! equilibria of ICT vol. III pp.351-352 check the Peng-Robinson model; only
//! two oxygen-nitrogen isotherms fix its one interaction coefficient.

#![allow(
    clippy::needless_range_loop,
    clippy::type_complexity,
    clippy::manual_is_multiple_of
)]

use chemifacta_core::{
    high_pressure::{
        ATM_PA, HpError, Refusal,
        air_eos::{self, Eos, Mix},
        air_params::air_params,
        air_separation::{
            self, Columns, LiquefierSettings, LiquidDraw, Machine, PlantSettings, boil_off,
            fit_interaction, liquefy, separate, separate_with_draw,
        },
    },
    ledger::Ledger,
};

const C: f64 = 273.15;

fn rows(id: &str) -> Vec<f64> {
    Ledger::builtin()
        .unwrap()
        .property(id)
        .unwrap_or_else(|| panic!("missing {id}"))
        .values
        .clone()
}

/// (t K, [(x_O2, p atm)], [(x_O2, y_O2)]) of the oxygen-nitrogen table.
fn oxygen_nitrogen() -> Vec<(f64, Vec<(f64, f64)>, Vec<(f64, f64)>)> {
    let p = rows("airsep.ict3.oxygen_nitrogen.pressure");
    let c = rows("airsep.ict3.oxygen_nitrogen.vapour");
    let x = [0.0, 0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9, 1.0];
    let xv = [0.0, 0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9, 0.95, 1.0];
    p.chunks(12)
        .zip(c.chunks(13))
        .map(|(pr, cr)| {
            assert_eq!(pr[0], cr[0]);
            (
                pr[0] + C,
                x.iter().zip(&pr[1..]).map(|(x, p)| (*x, *p)).collect(),
                xv.iter()
                    .zip(&cr[1..])
                    .map(|(x, y)| (*x, *y / 100.0))
                    .collect(),
            )
        })
        .collect()
}

/// Mean and rms relative pressure error, and mean vapour error, of the
/// bubble pressures of one isotherm (the two pure ends excluded).
fn isotherm_error(eos: &Eos, t: f64, p: &[(f64, f64)], y: &[(f64, f64)]) -> (f64, f64, f64) {
    let mut e = Vec::new();
    let mut ey = Vec::new();
    for (x, pm) in p {
        if *x <= 0.0 || *x >= 1.0 {
            continue;
        }
        let m: Mix = [1.0 - x, *x, 0.0];
        let b = air_eos::bubble_pressure(eos, &m, t).unwrap();
        e.push((b.p / ATM_PA - pm) / pm);
        let ym = y.iter().find(|(xx, _)| (xx - x).abs() < 1e-9).unwrap().1;
        ey.push(b.y[1] - ym);
    }
    let n = e.len() as f64;
    (
        e.iter().sum::<f64>() / n,
        (e.iter().map(|v| v * v).sum::<f64>() / n).sqrt(),
        ey.iter().sum::<f64>() / n,
    )
}

fn n(m: &Mix) -> f64 {
    m.iter().sum()
}

#[test]
fn interaction_coefficient_is_the_fit() {
    let fitted = fit_interaction().unwrap();
    let used = air_params().unwrap().equilibrium.kij_nitrogen_oxygen;
    assert!((fitted - used).abs() < 2e-4, "fit {fitted} data {used}");
}

#[test]
fn the_oxygen_nitrogen_isotherms_are_reproduced() {
    let eos = air_eos::model().unwrap();
    let fit = &air_params().unwrap().equilibrium.fit_isotherms_c;
    let mut checked = 0;
    for (t, p, y) in oxygen_nitrogen() {
        let c = t - C;
        if fit.iter().any(|f| (f - c).abs() < 1e-6) {
            continue;
        }
        // The coldest isotherm sits where the pressures are a few mmHg; the
        // warmest is above the range of the model (refused).
        match std::panic::catch_unwind(|| isotherm_error(eos, t, &p, &y)) {
            Ok((mean, rms, dy)) => {
                let bound = if c < -190.0 { 0.06 } else { 0.03 };
                assert!(rms < bound, "{c} C: rms {rms}");
                assert!(mean.abs() < bound, "{c} C: mean {mean}");
                assert!(dy.abs() < 0.03, "{c} C: vapour {dy}");
                checked += 1;
            }
            Err(_) => assert!(c > -150.0, "{c} C refused"),
        }
    }
    assert!(checked >= 3);
}

#[test]
fn the_warmest_isotherm_is_refused_not_guessed() {
    let eos = air_eos::model().unwrap();
    let r = air_eos::bubble_pressure(eos, &[0.5, 0.5, 0.0], 273.15 - 148.13);
    assert!(matches!(
        r,
        Err(HpError::Refused(Refusal::TemperatureRange))
    ));
}

#[test]
fn argon_pairs_are_checked_against_the_tables() {
    let eos = air_eos::model().unwrap();
    // Ar-O2 at 82.1 K: partial pressures at several liquid compositions.
    let rows = rows("airsep.ict3.argon_oxygen.partial_pressures");
    assert!(rows.len() >= 12 && rows.len() % 4 == 0);
    for r in rows.chunks(4) {
        let (xa, o2, ar) = (r[0] / 100.0, r[2], r[3]);
        if xa <= 0.0 || xa >= 0.9 {
            continue;
        }
        let b = air_eos::bubble_pressure(eos, &[0.0, 1.0 - xa, xa], 82.1).unwrap();
        let measured = (o2 + ar) / 760.0;
        let model = b.p / ATM_PA;
        assert!(
            ((model - measured) / measured).abs() < 0.10,
            "Ar {xa}: {model} vs {measured}"
        );
    }
    // Pure argon boils at 87.3 K under 1 atm.
    let b = air_eos::bubble_temperature(eos, &[0.0, 0.0, 1.0], ATM_PA).unwrap();
    assert!((b.t - 87.3).abs() < 0.5, "argon {}", b.t);
    let b = air_eos::bubble_temperature(eos, &[1.0, 0.0, 0.0], ATM_PA).unwrap();
    assert!((b.t - 77.35).abs() < 0.5, "nitrogen {}", b.t);
    let b = air_eos::bubble_temperature(eos, &[0.0, 1.0, 0.0], ATM_PA).unwrap();
    assert!((b.t - 90.19).abs() < 0.5, "oxygen {}", b.t);
}

fn liquefier(
    machine: Machine,
    atm: f64,
    precool: bool,
) -> Result<air_separation::Liquefied, HpError> {
    liquefy(&LiquefierSettings {
        machine,
        air_mol: 100.0,
        high_pressure_pa: atm * ATM_PA,
        ambient_k: 288.15,
        flow_mol_s: 1.2,
        engine_fraction: 0.3,
        engine_inlet_k: 230.0,
        precool,
    })
}

#[test]
fn linde_yield_rises_with_pressure_and_matches_the_classic_range() {
    // Greenwood p.82: Linde's plant turns a tenth of the air to liquid.
    let a = liquefier(Machine::Linde, 50.0, false);
    let b = liquefier(Machine::Linde, 200.0, false).unwrap();
    let share = n(&b.liquid) / 100.0;
    assert!((0.06..0.14).contains(&share), "yield {share}");
    if let Ok(a) = a {
        assert!(n(&a.liquid) < n(&b.liquid));
    }
    // Precooling gives more liquid.
    let c = liquefier(Machine::Linde, 200.0, true).unwrap();
    assert!(n(&c.liquid) > n(&b.liquid));
    // Every gas is accounted for; the liquid is oxygen-rich.
    let sum = air_eos::plus(&b.liquid, &b.gas_out);
    for i in 0..3 {
        assert!((sum[i] - b.pretreated.air[i]).abs() < 1e-9 * 100.0);
    }
    assert!(b.liquid[1] / n(&b.liquid) > 0.35);
    assert!((b.liquid_k - 81.0).abs() < 3.0);
}

#[test]
fn a_liquefier_without_enough_pressure_is_refused() {
    let r = liquefier(Machine::Linde, 10.0, false);
    assert!(
        matches!(r, Err(HpError::Refused(Refusal::ColdShort))),
        "{r:?}"
    );
}

#[test]
fn the_caustic_tower_takes_the_carbon_dioxide() {
    let pt = air_separation::pretreat(1000.0).unwrap();
    assert!(pt.carbon_dioxide_mol > 0.0);
    assert!((pt.caustic_mol - 2.0 * pt.carbon_dioxide_mol).abs() < 1e-12);
    assert!((n(&pt.air) + pt.carbon_dioxide_mol - 1000.0).abs() < 1e-9);
}

fn plant(
    columns: Columns,
    machine: Machine,
    atm: f64,
    s1: usize,
    s2: usize,
) -> Result<air_separation::Plant, HpError> {
    separate(&PlantSettings {
        machine,
        columns,
        air_mol: 100.0,
        high_pressure_pa: atm * ATM_PA,
        ambient_k: 288.15,
        flow_mol_s: 1.2,
        stages_first: s1,
        stages_second: s2,
        engine_fraction: 0.3,
        engine_inlet_k: 230.0,
        precool: true,
        single_boil_up: 0.0,
    })
}

#[test]
fn the_double_column_makes_nearly_pure_products_and_keeps_every_mol() {
    let p = plant(Columns::Double, Machine::Linde, 60.0, 20, 30).unwrap();
    assert!(p.oxygen_purity > 0.96, "O2 {}", p.oxygen_purity);
    assert!(p.nitrogen_purity > 0.95, "N2 {}", p.nitrogen_purity);
    let sum = air_eos::plus(&p.nitrogen, &p.oxygen);
    for i in 0..3 {
        assert!((sum[i] - p.pretreated.air[i]).abs() < 1e-6 * 100.0);
    }
    assert!(
        p.minimum_approach_k >= 1.9,
        "approach {}",
        p.minimum_approach_k
    );
    // Electricity of the order of 0.2 to 0.3 kWh per m3 of air.
    let kwh_m3 = p.electric_j / 3.6e6 / (100.0 * 0.022414);
    assert!((0.1..0.5).contains(&kwh_m3), "{kwh_m3}");
}

#[test]
fn the_single_column_separates_only_what_the_liquefier_made() {
    let p = plant(Columns::Single, Machine::Linde, 150.0, 20, 0).unwrap();
    assert!(p.oxygen_purity > 0.9, "O2 {}", p.oxygen_purity);
    assert!(n(&p.waste) > 0.5 * 100.0, "the rest goes back as gas");
    let sum = air_eos::plus(&air_eos::plus(&p.nitrogen, &p.oxygen), &p.waste);
    for i in 0..3 {
        assert!((sum[i] - p.pretreated.air[i]).abs() < 1e-6 * 100.0);
    }
    // A double column recovers more of the oxygen.
    let d = plant(Columns::Double, Machine::Linde, 100.0, 20, 30).unwrap();
    assert!(d.oxygen_recovery > p.oxygen_recovery);
}

#[test]
fn more_stages_give_purer_products() {
    let few = plant(Columns::Single, Machine::Linde, 150.0, 3, 0).unwrap();
    let many = plant(Columns::Single, Machine::Linde, 150.0, 20, 0).unwrap();
    assert!(many.oxygen_purity > few.oxygen_purity);
    let few = plant(Columns::Double, Machine::Linde, 80.0, 5, 8).unwrap();
    let many = plant(Columns::Double, Machine::Linde, 80.0, 20, 30).unwrap();
    assert!(many.oxygen_purity + many.nitrogen_purity > few.oxygen_purity + few.nitrogen_purity);
}

#[test]
fn the_claude_machine_needs_the_double_column_and_a_dry_engine() {
    let r = plant(Columns::Single, Machine::Claude, 60.0, 20, 0);
    assert!(matches!(r, Err(HpError::Refused(Refusal::Input))), "{r:?}");
    let ok = plant(Columns::Double, Machine::Claude, 100.0, 20, 30).unwrap();
    assert!(ok.engine_work_j > 0.0);
    assert!(
        ok.feed_liquid_fraction
            > plant(Columns::Double, Machine::Linde, 100.0, 20, 30)
                .unwrap()
                .feed_liquid_fraction
    );
    // An engine that would make liquid is refused.
    let r = separate(&PlantSettings {
        engine_inlet_k: 130.0,
        ..PlantSettings {
            machine: Machine::Claude,
            columns: Columns::Double,
            air_mol: 100.0,
            high_pressure_pa: 100.0 * ATM_PA,
            ambient_k: 288.15,
            flow_mol_s: 1.2,
            stages_first: 20,
            stages_second: 30,
            engine_fraction: 0.3,
            engine_inlet_k: 130.0,
            precool: true,
            single_boil_up: 0.0,
        }
    });
    assert!(matches!(r, Err(HpError::Refused(_))), "{r:?}");
}

#[test]
fn stage_numbers_outside_the_range_are_refused() {
    let r = plant(Columns::Single, Machine::Linde, 150.0, 0, 0);
    assert!(
        matches!(r, Err(HpError::Refused(Refusal::StagesRange))),
        "{r:?}"
    );
}

#[test]
fn the_still_boils_nitrogen_off_first_and_keeps_every_mol() {
    let liq = liquefier(Machine::Linde, 200.0, true).unwrap();
    let b = boil_off(&liq.liquid, ATM_PA, 0.5, 40).unwrap();
    let sum = air_eos::plus(&b.vapour, &b.liquid);
    for i in 0..3 {
        assert!((sum[i] - liq.liquid[i]).abs() < 1e-9 * 100.0);
    }
    assert!(b.vapour[0] / n(&b.vapour) > liq.liquid[0] / n(&liq.liquid));
    assert!(b.end_k > b.start_k);
    assert!(b.heat_j > 0.0);
    // The same call gives the same answer.
    let again = boil_off(&liq.liquid, ATM_PA, 0.5, 40).unwrap();
    assert_eq!(b, again);
}

#[test]
fn the_plant_is_deterministic() {
    let a = plant(Columns::Double, Machine::Linde, 80.0, 20, 30).unwrap();
    let b = plant(Columns::Double, Machine::Linde, 80.0, 20, 30).unwrap();
    assert_eq!(a, b);
}

#[test]
fn liquid_draw_recovers_purity_and_closes_balance() {
    let base = PlantSettings {
        machine: Machine::Claude,
        columns: Columns::Double,
        air_mol: 100.0,
        high_pressure_pa: 100.0 * ATM_PA,
        ambient_k: 288.15,
        flow_mol_s: 1.2,
        stages_first: 20,
        stages_second: 30,
        engine_fraction: 0.30,
        engine_inlet_k: 230.0,
        precool: true,
        single_boil_up: 0.0,
    };
    let no_draw = separate(&base).unwrap();
    let with_o2 = separate_with_draw(
        &base,
        LiquidDraw {
            nitrogen_fraction: 0.0,
            oxygen_fraction: 0.70,
        },
    )
    .unwrap();
    assert!(
        with_o2.oxygen_purity > no_draw.oxygen_purity && with_o2.oxygen_purity > 0.90,
        "O2 purity {} vs no draw {}",
        with_o2.oxygen_purity,
        no_draw.oxygen_purity
    );
    assert!(n(&with_o2.liquid_oxygen) > 10.0);

    // Linde 150-200 atm and Claude 60-100 atm with liquid draw.
    // Linde 200 atm with liquid oxygen draw closes the balance and keeps high purity.
    let linde = separate_with_draw(
        &PlantSettings {
            machine: Machine::Linde,
            high_pressure_pa: 200.0 * ATM_PA,
            stages_first: 20,
            stages_second: 30,
            ..base
        },
        LiquidDraw {
            nitrogen_fraction: 0.0,
            oxygen_fraction: 0.40,
        },
    )
    .unwrap();
    assert!(linde.oxygen_purity > 0.97);
    assert!(linde.nitrogen_purity > 0.98);
    let sum = air_eos::plus(
        &air_eos::plus(&linde.nitrogen, &linde.liquid_nitrogen),
        &air_eos::plus(&linde.oxygen, &linde.liquid_oxygen),
    );
    for i in 0..3 {
        assert!((sum[i] - linde.pretreated.air[i]).abs() < 1e-6 * 100.0);
    }
    assert!(linde.minimum_approach_k >= 0.0);

    // Asking for more liquid than the cold balance supports is refused as ColdShort.
    let refused_cold = separate_with_draw(
        &base,
        LiquidDraw {
            nitrogen_fraction: 0.0,
            oxygen_fraction: 1.0,
        },
    );
    assert!(
        matches!(refused_cold, Err(HpError::Refused(Refusal::ColdShort))),
        "{refused_cold:?}"
    );
}
