//! ADV1d: electric-furnace silicon, the alkali assay, chlorination and rectification. Modern boiling points and furnace
//! energies are compared as ranges, never fitted.

use std::collections::BTreeMap;

use chemifacta_core::{
    element::ElementTable,
    silicon::{
        Inv, Sp, assay,
        chlorination::{self, Reagent},
        furnace::{self, FurnaceSettings, Limit, stock_inv},
        params::params,
        rectify::{self, ColumnSettings, Stop},
        thermo::{
            HclReaction, Volatile, boiling_point_k, hcl_ln_k, hcl_reaction_data, vapour_pressure_pa,
        },
    },
};

fn e() -> ElementTable {
    ElementTable::builtin().unwrap()
}

type Elements = BTreeMap<String, f64>;

fn el(inv: &Inv, t: &ElementTable) -> Elements {
    inv.element_mol(t).unwrap()
}

fn add(a: &mut Elements, b: &Elements, sign: f64) {
    for (k, v) in b {
        *a.entry(k.clone()).or_insert(0.0) += sign * v;
    }
}

fn assert_closed(a: &Elements, b: &Elements, what: &str) {
    for k in a.keys().chain(b.keys()) {
        let (x, y) = (
            a.get(k).copied().unwrap_or(0.0),
            b.get(k).copied().unwrap_or(0.0),
        );
        let scale = x.abs().max(y.abs()).max(1e-9);
        assert!(
            (x - y).abs() <= 1e-9 * scale + 1e-12,
            "{what}: element {k}: {x} against {y}"
        );
    }
}

fn charge(quartz_kg: f64, coke_kg: f64, t: &ElementTable) -> Inv {
    let b = params().unwrap().bench;
    let mut inv = stock_inv(
        quartz_kg,
        &[
            (Sp::Quartz, b.quartz_sio2),
            (Sp::Al2O3, b.quartz_al2o3),
            (Sp::Fe2O3, b.quartz_fe2o3),
            (Sp::CaO, b.quartz_cao),
            (Sp::B2O3, b.quartz_b2o3),
            (Sp::P2O5, b.quartz_p2o5),
        ],
        t,
    )
    .unwrap();
    inv.merge(
        &stock_inv(
            coke_kg,
            &[
                (Sp::Carbon, b.coke_carbon),
                (Sp::Quartz, b.coke_sio2),
                (Sp::Al2O3, b.coke_al2o3),
                (Sp::Fe2O3, b.coke_fe2o3),
                (Sp::CaO, b.coke_cao),
                (Sp::B2O3, b.coke_b2o3),
                (Sp::P2O5, b.coke_p2o5),
            ],
            t,
        )
        .unwrap(),
    );
    inv
}

fn settings(power_kw: f64, hours: f64, k: f64) -> FurnaceSettings {
    FurnaceSettings {
        power_w: power_kw * 1000.0,
        duration_s: hours * 3600.0,
        operating_k: k,
    }
}

/// Everything that came out of a run in lots, as elements.
fn furnace_out(run: &furnace::FurnaceRun, t: &ElementTable) -> Elements {
    let mut out = Elements::new();
    for inv in [&run.metal, &run.carbide, &run.residue, &run.fume] {
        add(&mut out, &el(inv, t), 1.0);
    }
    out
}

#[test]
fn boiling_points_follow_the_nbs_rows() {
    // The vapour pressures are estimates from the NBS formation free energies; modern boiling points are only a check.
    let cases = [
        (Volatile::Bcl3, 285.7, 4.0),
        (Volatile::Sihcl3, 305.0, 2.0),
        (Volatile::Sicl4, 330.8, 3.0),
        (Volatile::Pcl3, 349.1, 3.0),
    ];
    for (v, modern, tol) in cases {
        let bp = boiling_point_k(v, 101_325.0).unwrap();
        assert!(
            (bp - modern).abs() < tol,
            "{v:?}: {bp} K against {modern} K"
        );
    }
    // Outside the validated range nothing is returned.
    assert!(vapour_pressure_pa(Volatile::Sicl4, 260.0).is_err());
    assert!(vapour_pressure_pa(Volatile::Sicl4, 360.0).is_err());
}

#[test]
fn hcl_reaction_data_agree_with_the_free_energies() {
    // Si + 3 HCl = SiHCl3 + H2: dG(298) from H and S against the formation free energies (NBS -115.2, USGS HCl -95.3 kJ/mol).
    let (dh, ds, _) = hcl_reaction_data(HclReaction::Trichlorosilane).unwrap();
    let dg = dh - 298.15 * ds;
    let via_gf = -115.2 * 4.184 * 1000.0 + 3.0 * 95.3e3;
    assert!((dg - via_gf).abs() < 2.0e3, "{dg} against {via_gf}");
    // At the reactor's temperatures the trichlorosilane forms.
    assert!(hcl_ln_k(HclReaction::Trichlorosilane, 600.0).unwrap() > 10.0);
    assert!(hcl_ln_k(HclReaction::Trichlorosilane, 300.0).is_err());
}

#[test]
fn furnace_closes_elements_and_energy() {
    let t = e();
    let inv = charge(20.0, 9.0, &t);
    for (kw, h, k) in [
        (50.0, 4.0, 2150.0),
        (30.0, 6.0, 1950.0),
        (80.0, 2.0, 2300.0),
    ] {
        let run = furnace::run(&inv, settings(kw, h, k), &t).unwrap();
        // The lots that came out equal the charge plus what crossed into or out of the furnace: the electrode carbon and the
        // air's oxygen for the fume came in; the carbon monoxide went out.
        let mut input = el(&inv, &t);
        add(&mut input, &run.report.atmosphere_exchange(), 1.0);
        let out = furnace_out(&run, &t);
        assert_closed(&input, &out, "furnace");
        let r = &run.report;
        let sum = r.reaction_j + r.lining_j + r.loss_j + r.surplus_j;
        assert!(
            (sum - r.electricity_j).abs() < 1e-6 * r.electricity_j,
            "energy {sum} against {}",
            r.electricity_j
        );
    }
}

#[test]
fn furnace_specific_energy_is_in_the_range_of_practice() {
    let t = e();
    // A big charge on a high power: the specific energy is near the modern 11-13 kWh/kg; the bench is allowed above it.
    let inv = charge(26.0, 13.0, &t);
    let run = furnace::run(&inv, settings(100.0, 2.0, 2150.0), &t).unwrap();
    let kwh = run.report.specific_kwh_per_kg.unwrap();
    assert!((9.0..25.0).contains(&kwh), "{kwh} kWh/kg");
    // A small run on a small power wastes more.
    let small = furnace::run(&charge(3.0, 1.5, &t), settings(10.0, 3.0, 2150.0), &t).unwrap();
    if let Some(s) = small.report.specific_kwh_per_kg {
        assert!(s > kwh, "{s} against {kwh}");
    }
}

#[test]
fn carbon_ratio_and_temperature_choose_carbide_or_silicon() {
    let t = e();
    // Quartz 10 kg = 166 mol SiO2: 1.0 ratio needs 333 mol C = 4 kg C.
    let lean = charge(10.0, 3.6, &t);
    let rich = charge(10.0, 8.0, &t);
    let a = furnace::run(&lean, settings(60.0, 3.0, 2250.0), &t)
        .unwrap()
        .report;
    assert!(a.carbide_fraction < 0.05, "{}", a.carbide_fraction);
    let b = furnace::run(&rich, settings(60.0, 3.0, 1950.0), &t)
        .unwrap()
        .report;
    assert!(b.carbide_fraction > 0.5, "{}", b.carbide_fraction);
    assert!(b.carbide_mol > b.silicon_mol);
    // More SiO leaves when hotter.
    assert!(a.sio_fraction > b.sio_fraction);
}

#[test]
fn furnace_says_what_limited_it() {
    let t = e();
    // Little power: energy limits.
    let r = furnace::run(&charge(20.0, 9.0, &t), settings(15.0, 1.5, 2100.0), &t).unwrap();
    assert!(
        matches!(r.report.limit, Limit::Energy | Limit::NotHot),
        "{:?}",
        r.report.limit
    );
    // Lots of power and time, little carbon: carbon limits.
    let c = furnace::run(&charge(20.0, 1.2, &t), settings(60.0, 2.0, 2100.0), &t).unwrap();
    assert_eq!(c.report.limit, Limit::Carbon);
    // Lots of everything: the quartz is used up.
    let q = furnace::run(&charge(5.0, 4.0, &t), settings(100.0, 6.0, 2150.0), &t).unwrap();
    assert_eq!(q.report.limit, Limit::Quartz);
    assert!(q.report.surplus_j > 0.0);
}

#[test]
fn furnace_stays_cold_and_refuses_what_it_cannot_do() {
    let t = e();
    let inv = charge(5.0, 2.5, &t);
    let cold = furnace::run(&inv, settings(5.0, 0.5, 2100.0), &t).unwrap();
    assert_eq!(cold.report.limit, Limit::NotHot);
    assert!(cold.metal.is_empty() && cold.report.silicon_mol == 0.0);
    assert_eq!(cold.residue, inv);
    for bad in [
        settings(1.0, 1.0, 2100.0),
        settings(500.0, 1.0, 2100.0),
        settings(50.0, 1.0, 1700.0),
        settings(50.0, 1.0, 2600.0),
        settings(50.0, 0.0, 2100.0),
    ] {
        assert!(furnace::run(&inv, bad, &t).is_err());
    }
    // No quartz, or something the furnace does not take.
    let mut no_quartz = inv.clone();
    no_quartz.0.remove(&Sp::Quartz);
    assert!(furnace::run(&no_quartz, settings(50.0, 1.0, 2100.0), &t).is_err());
    let mut odd = inv.clone();
    odd.add(Sp::SiCl4, 1.0);
    assert!(furnace::run(&odd, settings(50.0, 1.0, 2100.0), &t).is_err());
}

#[test]
fn furnace_is_deterministic() {
    let t = e();
    let inv = charge(20.0, 9.0, &t);
    let a = furnace::run(&inv, settings(50.0, 4.0, 2150.0), &t).unwrap();
    let b = furnace::run(&inv, settings(50.0, 4.0, 2150.0), &t).unwrap();
    assert_eq!(a.report, b.report);
    assert_eq!(a.metal, b.metal);
}

fn crude_silicon(t: &ElementTable) -> Inv {
    let run = furnace::run(&charge(20.0, 9.0, t), settings(60.0, 4.0, 2150.0), t).unwrap();
    assert!(run.metal.get(Sp::Si) > 1.0);
    run.metal
}

fn lye(t: &ElementTable) -> Inv {
    let mut l = Inv::default();
    let water_mol = 0.5 / Sp::Water.kg_per_mol(t).unwrap();
    l.add(Sp::Water, water_mol);
    l.add(Sp::NaPlus, 3.0);
    l.add(Sp::OhMinus, 3.0);
    l
}

#[test]
fn assay_closes_and_reads_hydrogen_with_aluminium_interference() {
    let t = e();
    let metal = crude_silicon(&t);
    // A 5 g sample of the metal.
    let kg = metal.mass_kg(&t).unwrap();
    let sample = metal.scaled(0.005 / kg);
    let l = lye(&t);
    let run = assay::run(&sample, &l, 3600.0, 363.15, &t).unwrap();
    let mut input = el(&sample, &t);
    add(&mut input, &el(&l, &t), 1.0);
    let mut out = el(&run.slurry, &t);
    out.insert(
        "H".into(),
        out.get("H").copied().unwrap_or(0.0) + assay::hydrogen_atoms(&run.report),
    );
    assert_closed(&input, &out, "assay");
    assert!((run.slurry.net_charge() - l.net_charge()).abs() < 1e-9);
    // The hydrogen over-reads the silicon by the aluminium and calcium: 2 H2 per Si, 1.5 per Al, 1 per Ca.
    let r = &run.report;
    assert!(
        (r.hydrogen_mol - (2.0 * r.silicon_dissolved_mol + 1.5 * r.aluminium_mol + r.calcium_mol))
            .abs()
            < 1e-12
    );
    // A long hot run dissolves nearly all; a short cold one far less.
    assert!(r.dissolving_fraction > 0.99, "{}", r.dissolving_fraction);
    let short = assay::run(&sample, &l, 60.0, 303.15, &t).unwrap();
    assert!(short.report.dissolving_fraction < 0.2);
    assert!(short.report.hydrogen_mol < r.hydrogen_mol);
    // The residue is the carbide-free iron, boron and phosphorus (and silicon not yet dissolved).
    assert!(r.residue_kg < 0.2 * sample.mass_kg(&t).unwrap());
    // Too little alkali is refused.
    let mut thin = l.clone();
    thin.set(Sp::OhMinus, 0.01);
    assert!(assay::run(&sample, &thin, 3600.0, 363.15, &t).is_err());
}

fn element_totals(parts: &[&Inv], gas: &BTreeMap<String, f64>, t: &ElementTable) -> Elements {
    let mut out = Elements::new();
    for p in parts {
        add(&mut out, &el(p, t), 1.0);
    }
    for (f, n) in gas {
        let mut m = Elements::new();
        chemifacta_core::silicon::species::add_elements(&mut m, f, *n, t).unwrap();
        add(&mut out, &m, 1.0);
    }
    out
}

fn gas_inv(sp: Sp, kg: f64, t: &ElementTable) -> Inv {
    let mut i = Inv::default();
    i.add(sp, kg / sp.kg_per_mol(t).unwrap());
    i
}

#[test]
fn chlorination_with_hcl_closes_and_sends_boron_and_phosphorus_with_the_vapour() {
    let t = e();
    let metal = crude_silicon(&t);
    let kg = metal.mass_kg(&t).unwrap();
    let sample = metal.scaled(0.3 / kg);
    let hcl_mol = 3.1 * sample.get(Sp::Si);
    let run = chlorination::run(&sample, Reagent::Hcl, hcl_mol, 600.0, 7200.0, 273.15, &t).unwrap();
    let mut input = el(&sample, &t);
    let mut hcl = Inv::default();
    hcl.add(Sp::Hcl, hcl_mol);
    add(&mut input, &el(&hcl, &t), 1.0);
    let out = element_totals(&[&run.condensate, &run.residue], &run.vent, &t);
    assert_closed(&input, &out, "chlorination (HCl)");
    let r = &run.report;
    assert!(r.conversion > 0.9);
    assert!(
        r.trichlorosilane_mol > 0.0 && r.tcs_share > 0.5,
        "{}",
        r.tcs_share
    );
    assert!(r.heat_released_j > 0.0);
    // Boron and phosphorus left the metal as volatile chlorides; the aluminium stayed behind (and a little as dust).
    assert!(run.condensate.get(Sp::BCl3) + run.vent.get("BCl3").copied().unwrap_or(0.0) > 0.0);
    assert!(run.condensate.get(Sp::PCl3) > 0.0);
    assert!(run.residue.get(Sp::AlCl3) > 0.0 && run.residue.get(Sp::FeCl2) > 0.0);
    assert_eq!(run.residue.get(Sp::B), 0.0);
    // Out of range temperatures are refused.
    assert!(chlorination::run(&sample, Reagent::Hcl, hcl_mol, 300.0, 600.0, 273.15, &t).is_err());
    assert!(chlorination::run(&sample, Reagent::Hcl, hcl_mol, 600.0, 600.0, 200.0, &t).is_err());
}

#[test]
fn chlorination_with_chlorine_makes_the_tetrachloride_and_closes() {
    let t = e();
    let metal = crude_silicon(&t);
    let kg = metal.mass_kg(&t).unwrap();
    let sample = metal.scaled(0.2 / kg);
    let cl_mol = 2.5 * sample.get(Sp::Si);
    let run = chlorination::run(&sample, Reagent::Cl2, cl_mol, 650.0, 7200.0, 273.15, &t).unwrap();
    let mut input = el(&sample, &t);
    let mut cl = Inv::default();
    cl.add(Sp::Cl2, cl_mol);
    add(&mut input, &el(&cl, &t), 1.0);
    let out = element_totals(&[&run.condensate, &run.residue], &run.vent, &t);
    assert_closed(&input, &out, "chlorination (Cl2)");
    assert!(run.report.tetrachlorosilane_mol > 0.0 && run.report.trichlorosilane_mol == 0.0);
    assert!(run.condensate.get(Sp::SiCl4) > 0.0);
    assert!(run.residue.get(Sp::FeCl3) > 0.0);
}

fn feed(t: &ElementTable) -> Inv {
    // 3 mol-ish scale feed: mostly trichlorosilane and tetrachloride, with a little BCl3 and PCl3 and some dust.
    let mut f = Inv::default();
    f.add(Sp::SiHCl3, 12.0);
    f.add(Sp::SiCl4, 5.0);
    f.add(Sp::BCl3, 0.3);
    f.add(Sp::PCl3, 0.05);
    f.add(Sp::AlCl3, 0.002);
    assert!(f.mass_kg(t).unwrap() < 10.0);
    f
}

fn column() -> ColumnSettings {
    ColumnSettings {
        stages: 15,
        reflux_ratio: 8.0,
        heater_w: 200.0,
        condenser_k: 275.0,
        equilibrate_s: 1800.0,
        head_limits_k: vec![304.2, 306.0],
        max_duration_s: 6.0 * 3600.0,
    }
}

#[test]
fn rectification_conserves_and_separates() {
    let t = e();
    let f = feed(&t);
    let run = rectify::run(&f, &column(), &t).unwrap();
    // Every chloride is somewhere: receivers, pot, vent.
    let mut total = Inv::default();
    for r in &run.receivers {
        total.merge(r);
    }
    total.merge(&run.pot);
    for (v, n) in &run.report.vent_mol {
        total.add(v.species(), *n);
    }
    for sp in [Sp::SiHCl3, Sp::SiCl4, Sp::BCl3, Sp::PCl3, Sp::AlCl3] {
        let (a, b) = (f.get(sp), total.get(sp));
        assert!(
            (a - b).abs() <= 1e-9 * a.max(1e-12) + 1e-12,
            "{sp:?}: {a} against {b}"
        );
    }
    // The first receiver (the light fore-run) has the BCl3; the main cut is mostly trichlorosilane; the pot has the PCl3 and
    // the tetrachloride; the dust stays in the pot.
    let fore = &run.receivers[0];
    let main = &run.receivers[1];
    let share = |inv: &Inv, sp: Sp| {
        inv.get(sp)
            / (inv.get(Sp::SiHCl3) + inv.get(Sp::SiCl4) + inv.get(Sp::BCl3) + inv.get(Sp::PCl3))
    };
    let bcl3_in_fore = fore.get(Sp::BCl3) + run.report.vent_mol[&Volatile::Bcl3];
    assert!(bcl3_in_fore > 0.5 * f.get(Sp::BCl3), "{bcl3_in_fore}");
    assert!(share(main, Sp::BCl3) < 0.02, "{}", share(main, Sp::BCl3));
    assert!(
        share(main, Sp::SiHCl3) > 0.97,
        "{}",
        share(main, Sp::SiHCl3)
    );
    assert!(share(main, Sp::PCl3) < 0.01 * share(&f, Sp::PCl3).max(1e-9) + 1e-5);
    assert!(run.pot.get(Sp::PCl3) > 0.9 * f.get(Sp::PCl3));
    assert_eq!(run.pot.get(Sp::AlCl3), f.get(Sp::AlCl3));
    assert!(matches!(
        run.report.stop,
        Stop::LastCut | Stop::PotLow | Stop::Time
    ));
    // The heat of the heater is split into boiling and a loss; the condenser took the vapour's heat, roughly.
    let r = &run.report;
    assert!((r.boil_j + r.loss_j - r.heater_j).abs() < 1e-6 * r.heater_j);
    assert!(r.condenser_j > 0.4 * r.boil_j && r.condenser_j < 1.6 * r.boil_j);
}

#[test]
fn more_stages_and_reflux_purify_better_and_the_run_is_deterministic() {
    let t = e();
    let f = feed(&t);
    let few = ColumnSettings {
        stages: 4,
        reflux_ratio: 1.5,
        ..column()
    };
    let many = column();
    let a = rectify::run(&f, &few, &t).unwrap();
    let b = rectify::run(&f, &many, &t).unwrap();
    let phos = |r: &rectify::RectifyRun| -> f64 {
        r.receivers[1].get(Sp::SiCl4) / (r.receivers[1].get(Sp::SiHCl3) + 1e-12)
    };
    assert!(
        phos(&b) <= phos(&a) + 1e-9,
        "{} against {}",
        phos(&b),
        phos(&a)
    );
    let c = rectify::run(&f, &many, &t).unwrap();
    assert_eq!(b.report, c.report);
    assert_eq!(b.pot, c.pot);
    assert_eq!(b.receivers, c.receivers);
}

#[test]
fn rectification_refuses_what_it_cannot_do() {
    let t = e();
    let f = feed(&t);
    for bad in [
        ColumnSettings {
            stages: 1,
            ..column()
        },
        ColumnSettings {
            stages: 100,
            ..column()
        },
        ColumnSettings {
            reflux_ratio: 0.0,
            ..column()
        },
        ColumnSettings {
            heater_w: 1.0,
            ..column()
        },
        ColumnSettings {
            condenser_k: 200.0,
            ..column()
        },
        ColumnSettings {
            head_limits_k: vec![310.0, 302.0],
            ..column()
        },
        ColumnSettings {
            head_limits_k: vec![],
            ..column()
        },
        ColumnSettings {
            head_limits_k: vec![400.0],
            ..column()
        },
    ] {
        assert!(rectify::run(&f, &bad, &t).is_err());
    }
    // A feed too small for the holdup of the column.
    let mut tiny = Inv::default();
    tiny.add(Sp::SiHCl3, 1.0);
    assert!(rectify::run(&tiny, &column(), &t).is_err());
    // Something that is not a chlorosilane.
    let mut odd = f.clone();
    odd.add(Sp::Water, 1.0);
    assert!(rectify::run(&odd, &column(), &t).is_err());
    let _ = gas_inv(Sp::Hcl, 0.1, &t);
}
