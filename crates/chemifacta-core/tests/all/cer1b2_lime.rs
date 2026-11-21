//! CER1b-2: lime binders. Burning (USGS B2131 decomposition bound, the
//! hydraulic phases inside their stoichiometric bound), slaking, mortar,
//! curing (the Oliveira carbonation front, hydration under water) and the
//! strength series (Sabin 1896, NBS T308; hydraulic series not used).

use chemifacta_core::{
    element::ElementTable,
    lime::{
        Amounts, Level, LimeState,
        calcine::{self, CalcineSettings, Ventilation},
        carbonation, enthalpy_298, lots,
        mortar::{self, Curing, CuringKind, Shape},
        slake::{self, BinderForm, SlakeSettings},
        strength::{self, LBF_N, PSI_MPA, StrengthMode, StrengthReading, Unevaluated},
    },
    metallurgy::{Error, lot::Lot},
};

const DAY: f64 = 86_400.0;

fn k(c: f64) -> f64 {
    c + 273.15
}

fn elements() -> ElementTable {
    ElementTable::builtin().unwrap()
}

fn burn(lot: &Lot, c: f64, hours: f64, v: Ventilation) -> Result<calcine::CalcineResult, Error> {
    calcine::calcine(
        lot,
        CalcineSettings {
            temperature_k: k(c),
            hold_s: hours * 3600.0,
            ventilation: v,
        },
        &elements(),
    )
}

fn kg(lot: &Lot) -> f64 {
    lot.mass_kg(&elements()).unwrap()
}

/// Burnt oxides (CaO, SiO2, Al2O3, Fe2O3), mass % of their sum.
fn oxides(lot: &Lot) -> [f64; 4] {
    let a = Amounts::of(lot).unwrap();
    let (cao, sio2, al, fe) = (56.0774e-3, 60.0843e-3, 101.9613e-3, 159.6882e-3);
    let ca = a.calcite + a.lime + a.portlandite + 2.0 * (a.larnite + a.gehlenite) + 3.0 * a.csh;
    let si = a.quartz + a.clay_sio2 + 2.0 * a.kaolinite + a.larnite + a.gehlenite + 2.0 * a.csh;
    let alumina = a.clay_al2o3 + a.kaolinite + a.corundum + a.gehlenite;
    let v = [ca * cao, si * sio2, alumina * al, a.hematite * fe];
    let t: f64 = v.iter().sum();
    v.map(|x| 100.0 * x / t)
}

#[test]
fn usgs_heats_and_the_decomposition_pressure() {
    let h = enthalpy_298().unwrap();
    // LIME1a 2: -65.2 kJ/mol CaO; 1 kg CaO takes 0.321 kg water.
    assert!((h.slaking() + 65_200.0).abs() < 1.0, "{}", h.slaking());
    assert!((h.calcite - h.lime - h.carbon_dioxide + 178_800.0).abs() < 1.0);
    assert!((h.larnite - 2.0 * h.lime - h.quartz + 125_800.0).abs() < 1.0);
    assert!((h.gehlenite - 2.0 * h.lime - h.corundum - h.quartz + 128_400.0).abs() < 1.0);
    assert!(
        (h.carbonation() + 113_600.0).abs() < 1.0,
        "{}",
        h.carbonation()
    );
    let water_per_cao: f64 = 18.0153 / 56.0774;
    assert!((water_per_cao - 0.321).abs() < 0.001);
    // Calcite's 1-bar temperature (as MET1b-1, CER1b-1) and the pressure at
    // its last printed row.
    let t1 = calcine::decomposition_k(1.0).unwrap();
    assert!((t1 - 1161.4).abs() < 0.2, "{t1}");
    let p1200 = calcine::equilibrium_co2_bar(1200.0).unwrap().unwrap();
    assert!((p1200 - 1.74).abs() < 0.02, "{p1200}");
    assert!(calcine::equilibrium_co2_bar(1250.0).unwrap().is_none());
    // In room air (0.035 % CO2) calcite becomes unstable near 800 K.
    let t_room = calcine::decomposition_k(3.5e-4).unwrap();
    assert!((750.0..850.0).contains(&t_room), "{t_room}");
}

#[test]
fn burning_limestone_is_bounded_by_the_gas_and_conserves() {
    let e = elements();
    let stone = lots::limestone(0.010, 1.0, "t", &e).unwrap();
    // Under a lid below 888 C nothing decomposes; above, all may.
    let lidded = burn(&stone, 850.0, 2.0, Ventilation::Covered).unwrap();
    assert_eq!(lidded.decomposed_mol, 0.0);
    assert_eq!(
        calcine::burnt_view(&lidded.product)
            .unwrap()
            .unwrap()
            .unburnt,
        Some(Level::Many)
    );
    let hot = burn(&stone, 950.0, 1.0, Ventilation::Covered).unwrap();
    let a = Amounts::of(&hot.product).unwrap();
    assert_eq!(a.calcite, 0.0);
    assert_eq!(hot.product.material, "material.quicklime");
    // Pure calcite: 0.560 CaO and 0.440 CO2 per kg (LIME1a 1).
    let co2_kg = hot.off_gas_mol["CO2"]
        * chemifacta_core::metallurgy::lot::species_molar_mass_formula("CO2", &e).unwrap();
    assert!((kg(&hot.product) / 0.010 - 0.5603).abs() < 2e-4);
    assert!((co2_kg / 0.010 - 0.4397).abs() < 2e-4);
    assert!((kg(&hot.product) + co2_kg - 0.010).abs() < 1e-14);
    assert!((hot.heat.decomposition_298_j / hot.decomposed_mol - 178_800.0).abs() < 1.0);
    assert!(hot.heat.off_gas_sensible_j > 0.0 && !hot.heat.solids_heat_evaluated);
    assert!(!hot.kinetics_evaluated);
    // In the furnace air: the air carries off what the equilibrium allows,
    // more with time and heat.
    let small = burn(&stone, 600.0, 1.0, Ventilation::FurnaceAir).unwrap();
    let more = burn(&stone, 600.0, 4.0, Ventilation::FurnaceAir).unwrap();
    let warm = burn(&stone, 800.0, 1.0, Ventilation::FurnaceAir).unwrap();
    assert!(small.decomposed_mol > 0.0);
    assert!((more.decomposed_mol / small.decomposed_mol - 4.0).abs() < 1e-9);
    assert!(warm.decomposed_mol > 10.0 * small.decomposed_mol);
    assert!(small.decomposed_mol < 0.01 * Amounts::of(&stone).unwrap().calcite);
    assert_eq!(
        calcine::burnt_view(&small.product)
            .unwrap()
            .unwrap()
            .unburnt,
        Some(Level::Many)
    );
    // Above 1200 K (calcite's rows end) the bound is the whole charge.
    let hard = burn(&stone, 1300.0, 0.5, Ventilation::Covered).unwrap();
    assert!(hard.equilibrium_co2_bar.is_none());
    assert_eq!(Amounts::of(&hard.product).unwrap().calcite, 0.0);
    // Determinism (bits).
    let again = burn(&stone, 800.0, 1.0, Ventilation::FurnaceAir).unwrap();
    assert_eq!(format!("{again:?}"), format!("{warm:?}"));
    // Range: above the USGS rows, at room temperature; a siliceous charge
    // above the hydraulic data; a wet or slaked charge.
    assert!(matches!(
        burn(&stone, 1600.0, 1.0, Ventilation::Covered),
        Err(Error::Range(_))
    ));
    assert!(matches!(
        burn(&stone, 25.0, 1.0, Ventilation::Covered),
        Err(Error::Range(_))
    ));
    let impure = lots::limestone(0.010, 0.99, "t", &e).unwrap();
    assert!(matches!(
        burn(&impure, 1250.0, 1.0, Ventilation::Covered),
        Err(Error::Range(_))
    ));
    let hydrate = lots::dry_hydrate(0.01, "t", &e).unwrap();
    assert!(burn(&hydrate, 900.0, 1.0, Ventilation::Covered).is_err());
}

#[test]
fn clayey_limestone_forms_hydraulic_phases_inside_their_bound() {
    let e = elements();
    let [_, clayey, ..] = lots::standard_stocks(&e).unwrap();
    let charge = clayey.split(0.02).unwrap().0;
    // Burnt composition of the standard stone (a comparison with Eckel 1905
    // Table 73, Teil lime before slaking: SiO2 20.33-26.4, Al2O3 1.00-4.38,
    // CaO 65.16-77.87 %).
    let r = burn(&charge, 1000.0, 3.0, Ventilation::Covered).unwrap();
    let [cao, sio2, al, fe] = oxides(&r.product);
    assert!((20.33..=26.4).contains(&sio2), "{sio2}");
    assert!((1.0..=4.38).contains(&al), "{al}");
    assert!((65.16..=77.87).contains(&cao), "{cao}");
    assert!((fe - 1.6).abs() < 0.1);
    // Eckel's Cementation Index of the burnt lime (no MgO), in the band of
    // his Teil analyses (0.749-1.155): used only to compare.
    let ci = (2.8 * sio2 + 1.1 * al + 0.7 * fe) / cao;
    assert!((0.749..=1.155).contains(&ci), "{ci}");
    let h = r.hydraulic;
    assert!(h.larnite_mol > 0.0 && h.gehlenite_mol > 0.0);
    assert!(h.larnite_mol <= h.larnite_bound_mol && h.gehlenite_mol <= h.gehlenite_bound_mol);
    assert!((h.formed_share - 0.6 * (1.0 - (-3.0f64).exp())).abs() < 1e-12);
    let a = Amounts::of(&r.product).unwrap();
    let before = Amounts::of(&charge).unwrap();
    assert_eq!(a.kaolinite, 0.0);
    // Ca, Si, Al used once: the remaining oxides and the phases add up.
    let si_in = before.quartz + 2.0 * before.kaolinite;
    assert!((a.quartz + a.clay_sio2 + a.larnite + a.gehlenite - si_in).abs() < 1e-15);
    assert!((a.clay_al2o3 + a.gehlenite - before.kaolinite).abs() < 1e-15);
    assert!((a.calcite + a.lime + 2.0 * (a.larnite + a.gehlenite) - before.calcite).abs() < 1e-14);
    // Steam from the clay: 2 mol per kaolinite.
    assert!((r.off_gas_mol["H2O"] - 2.0 * before.kaolinite).abs() < 1e-18);
    assert!(r.heat.phase_formation_298_j < 0.0);
    // Below 850 C no hydraulic phase; the clay has lost its water above 550 C.
    let cool = burn(&charge, 800.0, 3.0, Ventilation::FurnaceAir).unwrap();
    let c = Amounts::of(&cool.product).unwrap();
    assert_eq!(c.larnite + c.gehlenite, 0.0);
    assert_eq!(c.kaolinite, 0.0);
    let cold = burn(&charge, 500.0, 3.0, Ventilation::FurnaceAir).unwrap();
    assert!(Amounts::of(&cold.product).unwrap().kaolinite > 0.0);
    // A second burn adds to the phases and keeps the hottest burn.
    let twice = burn(&r.product, 950.0, 1.0, Ventilation::Covered).unwrap();
    let b = Amounts::of(&twice.product).unwrap();
    assert!(b.larnite > a.larnite);
    let Some(LimeState::Burnt(burnt)) = &twice.product.lime else {
        panic!()
    };
    assert_eq!(burnt.temperature_k, k(1000.0));
    assert_eq!(burnt.stone_calcite_mol, before.calcite);
}

#[test]
fn slaking_heat_water_and_overburning() {
    let e = elements();
    let water = lots::water(1.0, "w", &e).unwrap();
    let stone = lots::limestone(0.10, 1.0, "s", &e).unwrap();
    let soft = burn(&stone, 1000.0, 2.0, Ventilation::Covered)
        .unwrap()
        .product;
    let hard = burn(&stone, 1300.0, 2.0, Ventilation::Covered)
        .unwrap()
        .product;
    let cao = Amounts::of(&soft).unwrap().lime;
    let w = water.split(0.06 / 1.0).unwrap().0;
    let slake = |lot: &Lot, minutes: f64| {
        slake::slake(
            lot,
            &w,
            SlakeSettings {
                wait_s: minutes * 60.0,
            },
            &e,
        )
        .unwrap()
    };
    let s = slake(&soft, 600.0);
    // Full slaking: Ca(OH)2 and 0.321 kg water per kg CaO bound.
    assert!((s.slaked_mol - cao).abs() < 1e-12 * cao);
    assert!((s.heat_298_j - cao * enthalpy_298().unwrap().slaking()).abs() < 1e-6);
    let a = Amounts::of(&s.product).unwrap();
    assert!((a.water - (Amounts::of(&w).unwrap().water - cao)).abs() < 1e-12);
    assert!((kg(&s.product) - kg(&soft) - kg(&w)).abs() < 1e-15);
    let view = slake::slaked_view(&s.product, &e).unwrap().unwrap();
    assert_eq!(view.unslaked, Level::None);
    assert!(view.heated);
    assert_eq!(view.form, BinderForm::Putty);
    assert!(!s.temperature_evaluated && !s.hydrate_heat_evaluated);
    // Overburnt lime slakes slower: after 10 minutes much is left.
    let quick_soft = slake(&soft, 10.0);
    let quick_hard = slake(&hard, 10.0);
    assert!(quick_hard.time_constant_s > 10.0 * quick_soft.time_constant_s);
    assert!(quick_hard.unslaked_mol > quick_soft.unslaked_mol);
    assert_eq!(
        slake::slaked_view(&quick_hard.product, &e)
            .unwrap()
            .unwrap()
            .unslaked,
        Level::Many
    );
    // Slaking again finishes it.
    let more = slake::slake(
        &quick_hard.product,
        &lots::water(0.001, "w", &e).unwrap(),
        SlakeSettings { wait_s: 2.0 * DAY },
        &e,
    )
    .unwrap();
    assert_eq!(
        slake::slaked_view(&more.product, &e)
            .unwrap()
            .unwrap()
            .unslaked,
        Level::None
    );
    // Too little water: what water there is is bound; a dry powder.
    let little = lots::water(0.3 * 0.321 * kg(&soft), "w", &e).unwrap();
    let dry = slake::slake(&soft, &little, SlakeSettings { wait_s: DAY }, &e).unwrap();
    assert!(dry.unslaked_mol > 0.6 * cao);
    assert_eq!(Amounts::of(&dry.product).unwrap().water, 0.0);
    assert_eq!(
        slake::binder_form(&dry.product, &e).unwrap(),
        BinderForm::Dry
    );
    // Not a lime, or not water: refused.
    assert!(slake::slake(&stone, &w, SlakeSettings { wait_s: 60.0 }, &e).is_err());
    assert!(slake::slake(&soft, &stone, SlakeSettings { wait_s: 60.0 }, &e).is_err());
}

/// Sabin's paste: 40 parts quicklime slaked with 80 of water (the 120 of
/// his note less the 40 poured off), soft burnt.
fn sabin_paste(lime_g: f64) -> Lot {
    let e = elements();
    let ql = lots::quicklime(lime_g * 1e-3, k(1050.0), "q", &e).unwrap();
    let w = lots::water(2.0 * lime_g * 1e-3, "w", &e).unwrap();
    slake::slake(&ql, &w, SlakeSettings { wait_s: 3.0 * DAY }, &e)
        .unwrap()
        .product
}

fn mix(parts: &[&Lot]) -> Lot {
    let e = elements();
    let mut m = None;
    for p in parts {
        m = Some(mortar::add_to_mortar(m, p, &e).unwrap());
    }
    m.unwrap()
}

fn briquettes(m: &Lot, count: u32, demould_h: f64) -> Vec<Lot> {
    mortar::mould(
        m,
        Shape::Briquette,
        count,
        demould_h * 3600.0,
        0.0,
        &elements(),
    )
    .unwrap()
    .0
}

fn cure(lot: &Lot, curing: Curing, to_days: f64) -> Lot {
    let placed = mortar::place(lot, curing).unwrap();
    mortar::cure_to(&placed, to_days * DAY, &elements())
        .unwrap()
        .0
}

fn tension(lot: &Lot, days: f64) -> mortar::TestResult {
    mortar::test(lot, StrengthMode::Tension, days * DAY, &elements())
        .unwrap()
        .1
}

#[test]
fn sabin_and_nbs_series_are_read_only_where_they_apply() {
    let e = elements();
    // Sabin row 1: paste 700 (lime 238) and 700 standard sand.
    let paste = sabin_paste(80.0);
    let sand = lots::sand(80.0 * 700.0 / 238.0 * 1e-3, "s", &e).unwrap();
    let m = mix(&[&paste, &sand]);
    let b = briquettes(&m, 4, 55.0);
    let room = Curing::room().unwrap();
    let t = tension(&cure(&b[0], room, 28.0), 28.0);
    match &t.reading {
        StrengthReading::Load {
            newtons,
            series,
            row,
        } => {
            assert_eq!(
                (series.as_str(), *row),
                ("sabin-1896-series72-standard-sand", 1)
            );
            assert!((newtons - 46.0 * LBF_N).abs() < 1e-9);
        }
        other => panic!("{other:?}"),
    }
    // The same briquette at 91 days: row 7; at 20 days nothing.
    let t = tension(&cure(&b[1], room, 91.0), 91.0);
    assert!(matches!(t.reading, StrengthReading::Load { row: 7, .. }));
    let t = tension(&cure(&b[2], room, 20.0), 20.0);
    assert_eq!(
        t.reading,
        StrengthReading::Unevaluated(Unevaluated::OutsideSeries)
    );
    // Under water, or in compression: not evaluated (not zero).
    let t = tension(&cure(&b[3], Curing::Water, 28.0), 28.0);
    assert_eq!(t.reading, StrengthReading::Unevaluated(Unevaluated::Curing));
    let c = mortar::test(
        &cure(&b[0], room, 28.0),
        StrengthMode::Compression,
        28.0 * DAY,
        &e,
    )
    .unwrap()
    .1;
    assert_eq!(
        c.reading,
        StrengthReading::Unevaluated(Unevaluated::NoSeries)
    );
    // Twice the sand: row 2 (62 lbf at 28 days).
    let sand2 = lots::sand(80.0 * 1100.0 / 187.0 * 1e-3, "s", &e).unwrap();
    let m2 = mix(&[&sabin_paste(80.0), &sand2]);
    let t = tension(&cure(&briquettes(&m2, 1, 50.0)[0], room, 28.0), 28.0);
    assert!(
        matches!(t.reading, StrengthReading::Load { row: 2, .. }),
        "{t:?}"
    );
    // NBS T308: dry hydrate 15 : sand 85 by weight, out of the mould at 24 h,
    // 7 days: 30.6 psi.
    let hydrate = lots::dry_hydrate(0.150, "h", &e).unwrap();
    let sand3 = lots::sand(0.850, "s", &e).unwrap();
    let water = lots::water(0.150, "w", &e).unwrap();
    let m3 = mix(&[&hydrate, &sand3, &water]);
    let b3 = briquettes(&m3, 2, 24.0);
    let t = tension(&cure(&b3[0], room, 7.0), 7.0);
    match t.reading {
        StrengthReading::Stress {
            megapascals, row, ..
        } => {
            assert_eq!(row, 1);
            assert!((megapascals - 30.6 * PSI_MPA).abs() < 1e-12);
        }
        other => panic!("{other:?}"),
    }
    // CER1c-2: NBS prints one value per age, so the machine's spread is the
    // series' lowest and highest (30.6 and 33.5 psi), in Pa, read to 0.1 psi.
    let s = strength::spread(&t.reading).unwrap().unwrap();
    assert!(!s.load);
    assert!((s.value - 30.6 * PSI_MPA * 1e6).abs() < 1e-6);
    assert!((s.lowest - 30.6 * PSI_MPA * 1e6).abs() < 1e-6);
    assert!((s.highest - 33.5 * PSI_MPA * 1e6).abs() < 1e-6);
    assert!((s.resolution - 0.1 * PSI_MPA * 1e6).abs() < 1e-6);
    assert_eq!(
        strength::spread(&StrengthReading::Unevaluated(Unevaluated::NoSeries)).unwrap(),
        None
    );
    // The same mortar at 28 days is outside (NBS's 28-day maximum was 20:80).
    let t = tension(&cure(&b3[1], room, 28.0), 28.0);
    assert_eq!(
        t.reading,
        StrengthReading::Unevaluated(Unevaluated::OutsideSeries)
    );
    // A hydraulic binder: not evaluated (the hydraulic series are not used).
    let [_, clayey, ..] = lots::standard_stocks(&e).unwrap();
    let burnt = burn(
        &clayey.split(0.1).unwrap().0,
        1000.0,
        3.0,
        Ventilation::Covered,
    )
    .unwrap()
    .product;
    let need = Amounts::of(&burnt).unwrap().lime * 18.0153e-3;
    let slaked = slake::slake(
        &burnt,
        &lots::water(need * 1.05, "w", &e).unwrap(),
        SlakeSettings { wait_s: DAY },
        &e,
    )
    .unwrap()
    .product;
    let m4 = mix(&[
        &slaked,
        &lots::sand(0.2, "s", &e).unwrap(),
        &lots::water(0.04, "w", &e).unwrap(),
    ]);
    let t = tension(&cure(&briquettes(&m4, 1, 24.0)[0], room, 7.0), 7.0);
    assert_eq!(t.reading, StrengthReading::Unevaluated(Unevaluated::Binder));
    // A broken briquette is not broken twice.
    let (broken, _) = mortar::test(
        &cure(&b3[0], room, 7.0),
        StrengthMode::Tension,
        7.0 * DAY,
        &e,
    )
    .unwrap();
    assert!(mortar::test(&broken, StrengthMode::Tension, 8.0 * DAY, &e).is_err());
}

#[test]
fn strength_data_match_their_tables() {
    let s = strength::series().unwrap();
    let sabin = s
        .iter()
        .find(|x| x.id == "sabin-1896-series72-standard-sand")
        .unwrap();
    // Eckel (1905) Table 42 reprints Sabin's standard-sand rows (parts sand
    // to 1 lime; 28 days then 3 months; mean, highest, lowest).
    let eckel = [
        (3.0, 46.0, 58.0, 26.0),
        (6.0, 62.0, 69.0, 50.0),
        (8.8, 47.0, 62.0, 37.0),
        (11.8, 39.0, 54.0, 30.0),
        (17.7, 20.0, 32.0, 8.0),
        (3.0, 47.0, 52.0, 42.0),
        (6.0, 47.0, 59.0, 40.0),
        (8.8, 52.0, 60.0, 46.0),
        (11.8, 47.0, 63.0, 39.0),
        (17.7, 36.0, 40.0, 34.0),
    ];
    assert_eq!(sabin.points.len(), eckel.len());
    for (p, (g, mean, hi, lo)) in sabin.points.iter().zip(eckel) {
        assert_eq!(p.sand_per_lime, Some(g));
        assert_eq!((p.mean, p.highest, p.lowest), (mean, Some(hi), Some(lo)));
        // The printed ratio and the grams agree; paste = lime + water.
        let (paste, lime, water, sand) = (
            p.paste_g.unwrap(),
            p.lime_g.unwrap(),
            p.paste_water_g.unwrap(),
            p.sand_g.unwrap(),
        );
        assert_eq!(paste, lime + water);
        assert!((sand / lime - g).abs() <= 0.03 * g, "{}", p.row);
        assert!(lo <= mean && mean <= hi);
    }
    let nbs = s.iter().find(|x| x.id == "nbs-t308-1926-greatest").unwrap();
    for p in &nbs.points {
        assert_eq!(p.lime_percent.unwrap() + p.sand_percent.unwrap(), 100.0);
    }
    // Strengths read as SI (LIME1a 4).
    assert!((30.6 * PSI_MPA - 0.211).abs() < 5e-4);
    assert!((33.5 * PSI_MPA - 0.231).abs() < 5e-4);
    // The hydraulic series are kept with their reason and not used.
    for x in s.iter().filter(|x| !x.usable) {
        assert!(!x.reason.is_empty());
    }
    assert!(s.iter().filter(|x| x.usable).count() == 2);
}

#[test]
fn carbonation_front_follows_the_oliveira_series() {
    let e = elements();
    // The measured points (3 days sealed): 36 mm at 10, 21, 90 days.
    for (age, depth) in [(10.0, 3.9), (21.0, 6.0), (90.0, 12.3)] {
        let (d, within) = carbonation::front_mm(age - 3.0, 36.0).unwrap();
        assert!((d - depth).abs() < 0.11, "{age}: {d}");
        assert!(within);
    }
    let (d86, _) = carbonation::front_mm(7.0, 86.0).unwrap();
    assert!((d86 - 1.8).abs() < 1e-12);
    let (_, outside) = carbonation::front_mm(200.0, 36.0).unwrap();
    assert!(!outside);
    let (_, small) = carbonation::front_mm(7.0, 20.0).unwrap();
    assert!(!small);
    // A 36 mm cylinder of air-lime mortar, 3 days in its mould, 87 in air.
    let hydrate = lots::dry_hydrate(0.25, "h", &e).unwrap();
    let m = mix(&[
        &hydrate,
        &lots::sand(0.75, "s", &e).unwrap(),
        &lots::water(0.2, "w", &e).unwrap(),
    ]);
    let cyl = Shape::Cylinder {
        diameter_m: 0.036,
        height_m: 0.072,
    };
    let (specs, rest) = mortar::mould(&m, cyl, 3, 3.0 * DAY, 0.0, &e).unwrap();
    assert!(rest.is_some());
    let room = Curing::room().unwrap();
    let placed = mortar::place(&specs[0], room).unwrap();
    let (at90, aging) = mortar::cure_to(&placed, 90.0 * DAY, &e).unwrap();
    let Some(LimeState::Specimen(s)) = &at90.lime else {
        panic!()
    };
    assert!((s.front_m * 1000.0 - 12.3).abs() < 1e-9);
    assert_eq!(
        s.history.iter().map(|g| g.kind).collect::<Vec<_>>(),
        [CuringKind::Mould, CuringKind::Air]
    );
    // CO2 taken from the room, water given to it; elements conserved by
    // `cure_to`; the mass changes by CO2 in, water out.
    assert!(aging.co2_from_room_mol > 0.0 && aging.water_to_room_mol > 0.0);
    let mm = |f: &str| chemifacta_core::metallurgy::lot::species_molar_mass_formula(f, &e).unwrap();
    let dm = mm("CO2") * aging.co2_from_room_mol - mm("H2O") * aging.water_to_room_mol;
    assert!((kg(&at90) - kg(&placed) - dm).abs() < 1e-12);
    // The share carbonated is the share behind the front times 76.49 %.
    let start = Amounts::of(&placed).unwrap().portlandite;
    let behind = cyl.share_behind(s.front_m).unwrap();
    assert!((s.carbonated_mol / start - 0.7649 * behind).abs() < 1e-12);
    assert!(aging.heat_298_j < 0.0 && !aging.hydration_heat_evaluated);
    // Curing in steps gives the same specimen.
    let mut stepped = placed.clone();
    for day in [3.5, 10.0, 21.0, 50.0, 90.0] {
        stepped = mortar::cure_to(&stepped, day * DAY, &e).unwrap().0;
    }
    let (a1, a2) = (Amounts::of(&stepped).unwrap(), Amounts::of(&at90).unwrap());
    assert!(
        (a1.calcite - a2.calcite).abs() < 1e-15 && (a1.portlandite - a2.portlandite).abs() < 1e-15
    );
    // Sealed or under water nothing carbonates.
    for c in [Curing::Sealed, Curing::Water, Curing::Moist] {
        let (x, a) =
            mortar::cure_to(&mortar::place(&specs[1], c).unwrap(), 30.0 * DAY, &e).unwrap();
        assert_eq!(a.co2_from_room_mol, 0.0, "{c:?}");
        assert_eq!(Amounts::of(&x).unwrap().calcite, 0.0);
    }
    // Thin and thick: an 8 mm slab exposed on both faces is wholly behind
    // the front long before a 40 mm prism.
    let slab = Shape::Slab {
        thickness_m: 0.008,
        side_m: 0.038,
        faces: 2,
    };
    let thin = mortar::mould(&m, slab, 1, 3.0 * DAY, 0.0, &e).unwrap().0;
    let prism = Shape::Prism {
        a_m: 0.04,
        b_m: 0.04,
        c_m: 0.16,
    };
    let thick = mortar::mould(&m, prism, 1, 3.0 * DAY, 0.0, &e).unwrap().0;
    let share = |lot: &Lot| {
        let (x, _) = mortar::cure_to(&mortar::place(lot, room).unwrap(), 21.0 * DAY, &e).unwrap();
        let Some(LimeState::Specimen(s)) = &x.lime else {
            panic!()
        };
        s.carbonated_mol / (s.carbonated_mol + Amounts::of(&x).unwrap().portlandite)
    };
    assert!((share(&thin[0]) - 0.7649).abs() < 1e-12);
    assert!(share(&thick[0]) < 0.6);
    // Accelerated (4 % CO2), warm or humid air: outside the data, refused.
    for bad in [
        Curing::Air {
            temperature_k: 293.15,
            relative_humidity: 0.6,
            co2_fraction: 0.04,
        },
        Curing::Air {
            temperature_k: 313.15,
            relative_humidity: 0.6,
            co2_fraction: 3.5e-4,
        },
        Curing::Air {
            temperature_k: 293.15,
            relative_humidity: 0.9,
            co2_fraction: 3.5e-4,
        },
    ] {
        assert!(matches!(
            mortar::place(&specs[2], bad),
            Err(Error::Range(_))
        ));
    }
}

#[test]
fn hydraulic_lime_sets_under_water_and_fat_lime_does_not() {
    let e = elements();
    let [_, clayey, ..] = lots::standard_stocks(&e).unwrap();
    let burnt = burn(
        &clayey.split(0.2).unwrap().0,
        1000.0,
        3.0,
        Ventilation::Covered,
    )
    .unwrap()
    .product;
    let lime_mol = Amounts::of(&burnt).unwrap().lime;
    // Slaked with a little more water than the lime binds.
    let water = lots::water(lime_mol * 18.0153e-3 * 1.1, "w", &e).unwrap();
    let slaked = slake::slake(&burnt, &water, SlakeSettings { wait_s: DAY }, &e)
        .unwrap()
        .product;
    let fat = lots::dry_hydrate(0.1, "h", &e).unwrap();
    let firm_after = |binder: &Lot| -> Option<f64> {
        let m = mix(&[
            binder,
            &lots::sand(0.3, "s", &e).unwrap(),
            &lots::water(0.06, "w", &e).unwrap(),
        ]);
        let cube = Shape::Prism {
            a_m: 0.04,
            b_m: 0.04,
            c_m: 0.04,
        };
        let spec = mortar::mould(&m, cube, 1, DAY, 0.0, &e)
            .unwrap()
            .0
            .remove(0);
        let mut x = mortar::place(&spec, Curing::Water).unwrap();
        for day in 1..=40 {
            x = mortar::cure_to(&x, f64::from(day) * DAY, &e).unwrap().0;
            let v = mortar::view(&x, &e).unwrap();
            if v.firm {
                assert!(v.under_water && !v.cracked);
                return Some(f64::from(day));
            }
        }
        None
    };
    let days = firm_after(&slaked).expect("the hydraulic lime sets");
    println!("the standard hydraulic lime sets under water after {days} days");
    assert!((3.0..=20.0).contains(&days), "{days}");
    assert_eq!(firm_after(&fat), None);
}

#[test]
fn lime_slaking_after_moulding_cracks_the_specimen() {
    let e = elements();
    let stone = lots::limestone(0.05, 1.0, "s", &e).unwrap();
    let hard = burn(&stone, 1300.0, 2.0, Ventilation::Covered)
        .unwrap()
        .product;
    let w = lots::water(0.04, "w", &e).unwrap();
    let short = slake::slake(&hard, &w, SlakeSettings { wait_s: 600.0 }, &e)
        .unwrap()
        .product;
    let m = mix(&[&short, &lots::sand(0.1, "s", &e).unwrap()]);
    let b = briquettes(&m, 1, 24.0);
    let x = cure(&b[0], Curing::room().unwrap(), 7.0);
    let v = mortar::view(&x, &e).unwrap();
    assert!(v.cracked);
    // The strength is not evaluated: unslaked lime in the binder.
    let t = tension(&x, 7.0);
    assert_eq!(t.reading, StrengthReading::Unevaluated(Unevaluated::Binder));
}

#[test]
fn quicklime_is_slaked_before_mixing() {
    let e = elements();
    let ql = lots::quicklime(0.01, k(1050.0), "q", &e).unwrap();
    assert!(mortar::add_to_mortar(None, &ql, &e).is_err());
    let stone = lots::limestone(0.01, 1.0, "s", &e).unwrap();
    assert!(mortar::add_to_mortar(None, &stone, &e).is_err());
    // Sand and water alone make no specimen.
    let m = mix(&[
        &lots::sand(0.2, "s", &e).unwrap(),
        &lots::water(0.03, "w", &e).unwrap(),
    ]);
    assert!(mortar::mould(&m, Shape::Briquette, 1, DAY, 0.0, &e).is_err());
}

/// Numbers for docs/process/CER1b-2.md.
#[test]
#[ignore]
fn report_numbers() {
    let e = elements();
    for bar in [3.5e-4, 0.01, 0.1, 1.0] {
        println!(
            "calcite p_CO2 {bar} bar at {:.1} K",
            calcine::decomposition_k(bar).unwrap()
        );
    }
    let stone = lots::limestone(0.010, 1.0, "t", &e).unwrap();
    let n0 = Amounts::of(&stone).unwrap().calcite;
    for c in [600.0, 700.0, 750.0, 800.0, 850.0, 880.0] {
        for h in [1.0, 4.0] {
            let r = burn(&stone, c, h, Ventilation::FurnaceAir).unwrap();
            println!(
                "10 g calcite, open crucible {c} C {h} h: decomposed {:.4} (p_eq {:?})",
                r.decomposed_mol / n0,
                r.equilibrium_co2_bar
            );
        }
    }
    let [_, clayey, ..] = lots::standard_stocks(&e).unwrap();
    for (c, h) in [
        (900.0, 1.0),
        (900.0, 3.0),
        (1000.0, 3.0),
        (1100.0, 3.0),
        (1200.0, 6.0),
    ] {
        let r = burn(&clayey, c, h, Ventilation::Covered).unwrap();
        let a = Amounts::of(&r.product).unwrap();
        let m = a.masses(&e).unwrap();
        let t = kg(&r.product);
        println!(
            "clayey 1 kg {c} C {h} h: product {:.1} g, larnite {:.1} %, gehlenite {:.1} %, free CaO {:.1} %, share {:.3}, oxides {:?}, heat {:.0} kJ",
            1000.0 * t,
            100.0 * a.larnite * m.larnite_m / t,
            100.0 * a.gehlenite * m.gehlenite_m / t,
            100.0 * a.lime * m.lime_m / t,
            r.hydraulic.formed_share,
            oxides(&r.product).map(|x| (x * 10.0).round() / 10.0),
            r.heat.evaluated_j / 1000.0
        );
    }
    let p = chemifacta_core::lime::params::params().unwrap();
    for c in [
        900.0, 1000.0, 1050.0, 1100.0, 1150.0, 1200.0, 1300.0, 1400.0,
    ] {
        println!(
            "slaking tau after a burn at {c} C: {:.0} s",
            p.slaking.time_constant_s(k(c))
        );
    }
    for share in [0.1, 0.3, 0.5] {
        let h = p.hydration.firm_hydrated_share / share;
        println!(
            "binder {share} larnite: firm under water after {:.1} days",
            -p.hydration.time_constant_days * (1.0 - h).ln()
        );
    }
    let m = mix(&[
        &lots::dry_hydrate(0.25, "h", &e).unwrap(),
        &lots::sand(0.75, "s", &e).unwrap(),
        &lots::water(0.2, "w", &e).unwrap(),
    ]);
    for (name, shape) in [
        (
            "cylinder 36 x 72 mm",
            Shape::Cylinder {
                diameter_m: 0.036,
                height_m: 0.072,
            },
        ),
        ("briquette", Shape::Briquette),
        (
            "prism 40 x 40 x 160 mm",
            Shape::Prism {
                a_m: 0.04,
                b_m: 0.04,
                c_m: 0.16,
            },
        ),
    ] {
        let spec = mortar::mould(&m, shape, 1, 3.0 * DAY, 0.0, &e)
            .unwrap()
            .0
            .remove(0);
        let placed = mortar::place(&spec, Curing::room().unwrap()).unwrap();
        for day in [10.0, 21.0, 90.0, 365.0] {
            let (x, _) = mortar::cure_to(&placed, day * DAY, &e).unwrap();
            let Some(LimeState::Specimen(s)) = &x.lime else {
                panic!()
            };
            let ch = Amounts::of(&x).unwrap().portlandite + s.carbonated_mol;
            println!(
                "{name} day {day}: front {:.1} mm, Ca(OH)2 carbonated {:.3}, mass {:.2} -> {:.2} g",
                s.front_m * 1000.0,
                s.carbonated_mol / ch,
                1000.0 * kg(&spec),
                1000.0 * kg(&x)
            );
        }
    }
    for (air, size) in [
        (7.0, 36.0),
        (7.0, 60.0),
        (18.0, 36.0),
        (87.0, 36.0),
        (180.0, 36.0),
        (362.0, 36.0),
    ] {
        println!(
            "front {air} d air, {size} mm: {:?}",
            carbonation::front_mm(air, size).unwrap()
        );
    }
}
