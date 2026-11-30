//! PET1c: refining crude and retort oil on the bench
//! (docs/process/PET1c.md).

use std::collections::BTreeMap;

use chemifacta_core::{
    element::ElementTable,
    ledger::{Ledger, Permission},
    petroleum_refining::{
        self as pr, Class, Cut, OilOrigin, PetroleumLot, RefineError, RockGround, RockSample, data,
        distill::{DistillRun, DistillSettings, distill, run_seconds},
        lamp, retort, stock, treat,
    },
};

fn els() -> ElementTable {
    ElementTable::builtin().unwrap()
}

fn settings() -> &'static data::Settings {
    data::settings().unwrap()
}

fn code<T: std::fmt::Debug>(r: Result<T, RefineError>) -> &'static str {
    match r.unwrap_err() {
        RefineError::Refused(c) => c,
        other => panic!("not a refusal: {other}"),
    }
}

fn close(a: f64, b: f64, tolerance: f64) {
    assert!((a - b).abs() <= tolerance, "{a} vs {b} (±{tolerance})");
}

fn crude(origin: OilOrigin, kg: f64) -> PetroleumLot {
    let bench = &settings().bench;
    let fractions = match origin {
        OilOrigin::Paraffinic => &bench.paraffinic,
        OilOrigin::Naphthenic => &bench.naphthenic,
        _ => &bench.sour_heavy,
    };
    stock::crude_lot(origin, kg, fractions).unwrap()
}

fn bench_rock(kind: OilOrigin, kg: f64) -> RockSample {
    let rock = if kind == OilOrigin::Shale {
        &settings().bench.shale
    } else {
        &settings().bench.cannel
    };
    RockSample::new(
        RockGround {
            kind,
            oil_l_per_t: rock.oil_l_per_t as u32,
            ammonium_sulfate_g_per_t: rock.ammonium_sulfate_g_per_t as u32,
        },
        "bench",
        kg,
        rock.mineral_fraction,
        &rock.organic,
    )
    .unwrap()
}

fn acid() -> PetroleumLot {
    stock::acid_lot(
        settings().bench.acid_kg,
        settings().bench.acid_mass_fraction,
    )
}

fn soda() -> PetroleumLot {
    stock::soda_lot(
        settings().bench.soda_kg,
        settings().treatment.soda_mass_fraction,
    )
}

/// The mass of stock that gives the middle of a dose range on `oil`.
fn dose_kg(oil: &PetroleumLot, range: [f64; 2], strength: f64) -> f64 {
    (range[0] + range[1]) / 2.0 * lamp::volume_l(oil).unwrap() / strength
}

/// Acid, then soda, at the middle of the sourced doses.
fn washed(oil: &PetroleumLot) -> (PetroleumLot, PetroleumLot, PetroleumLot) {
    let kg = dose_kg(
        oil,
        treat::acid_dose_range().unwrap(),
        settings().bench.acid_mass_fraction,
    );
    let sour = treat::wash_acid(oil, &acid(), kg).unwrap();
    let kg = dose_kg(
        &sour.oil,
        treat::soda_dose_range().unwrap(),
        settings().treatment.soda_mass_fraction,
    );
    let sweet = treat::wash_soda(&sour.oil, &soda(), kg).unwrap();
    (sweet.oil, sour.sludge, sweet.spent)
}

fn run(charge: &PetroleumLot, cuts: &[Cut]) -> DistillRun {
    distill(
        charge,
        &DistillSettings {
            cuts: cuts.to_vec(),
            slow: false,
        },
    )
    .unwrap()
}

fn all_cuts(origin: OilOrigin) -> Vec<Cut> {
    match origin {
        OilOrigin::Naphthenic => vec![Cut::Naphtha, Cut::Kerosene, Cut::Middle],
        OilOrigin::SourHeavy => vec![Cut::Kerosene, Cut::Middle],
        _ => vec![Cut::Naphtha, Cut::Kerosene, Cut::Heavy],
    }
}

fn is_washable(origin: OilOrigin, cut: Cut) -> bool {
    let w = &settings().washable;
    let list = match origin {
        OilOrigin::Paraffinic => &w.paraffinic,
        OilOrigin::Naphthenic => &w.naphthenic,
        OilOrigin::SourHeavy => &w.sour_heavy,
        _ => &w.retort,
    };
    list.iter().any(|c| c == cut.code())
}

fn element_sum(lots: &[&PetroleumLot]) -> BTreeMap<String, f64> {
    pr::totals(lots, &[], &els()).unwrap()
}

fn mass(lot: Option<&PetroleumLot>) -> f64 {
    lot.map_or(0.0, PetroleumLot::mass_kg)
}

#[test]
fn the_ledger_holds_the_numbers_of_the_data_file() {
    let ledger = Ledger::builtin().unwrap();
    let data = data::sourced().unwrap();
    for id in &data.sources {
        let source = ledger.sources().find(|s| &s.id == id).unwrap();
        assert_eq!(source.permission, Permission::Cleared, "{id}");
        assert_eq!(source.sha256.len(), 64);
    }
    let values = |id: &str| ledger.property(id).unwrap().values.clone();
    let t = &data.tables;
    let p = &t.paraffinic;
    assert_eq!(
        values("pet1c.yield.paraffinic"),
        [
            p.naphtha,
            p.kerosene,
            p.heavy,
            p.wax,
            p.loss,
            p.coke,
            p.still_loss
        ]
    );
    let mut gravity = vec![p.crude_baume, p.kerosene_baume, p.heavy_baume];
    for part in &p.naphtha_parts {
        gravity.extend([part.percent, part.baume]);
    }
    assert_eq!(values("pet1c.gravity.paraffinic"), gravity);
    let n = &t.naphthenic;
    let ranges: Vec<f64> = [
        n.naphtha_range,
        n.kerosene_range,
        n.middle_range,
        n.residue_range,
    ]
    .concat();
    assert_eq!(values("pet1c.yield.naphthenic"), ranges);
    let g = values("pet1c.gravity.naphthenic");
    assert_eq!(
        g[2..],
        [
            n.naphtha_specific_gravity,
            n.kerosene_specific_gravity,
            n.middle_specific_gravity,
            n.residue_specific_gravity
        ]
    );
    close((g[0] + g[1]) / 2.0, n.crude_specific_gravity, 1e-12);
    let s = &t.sour_heavy;
    assert_eq!(
        values("pet1c.yield.sour_heavy"),
        [
            s.crude_baume,
            s.kerosene,
            s.middle,
            s.residue,
            s.loss,
            s.residue_baume
        ]
    );
    let r = &t.retort_oil;
    assert_eq!(
        values("pet1c.yield.retort_oil"),
        [r.naphtha, r.kerosene, r.heavy, r.wax, r.loss]
    );
    assert_eq!(
        values("pet1c.retort_oil.properties"),
        [
            r.crude_specific_gravity_range,
            r.naphtha_specific_gravity_range,
            r.coke_range,
            r.nitrogen_range
        ]
        .concat()
    );
    let f = &data.fire_test;
    let triples: Vec<f64> = (0..f.added_percent.len())
        .flat_map(|i| {
            [
                f.added_percent[i],
                f.burning_point_f[i],
                f.flashing_point_f[i],
            ]
        })
        .collect();
    assert_eq!(values("pet1c.fire_test.naphtha"), triples);
    assert_eq!(values("pet1c.fire_test.base"), [f.base_burning_point_f]);
    let a = &data.treatment;
    assert_eq!(
        values("pet1c.treatment"),
        [
            a.acid_volume_percent_low,
            a.acid_fluid_ounces_per_gallon_high,
            a.soda_volume_percent_low,
            a.soda_volume_percent_high,
            a.soda_baume,
            a.acid_hours,
            a.soda_hours
        ]
    );
    let w = &data.wax;
    assert_eq!(
        values("pet1c.wax.pressing"),
        [
            w.chill_temperature_f,
            w.chill_days,
            w.scale_pounds_per_gallon
        ]
    );
    let r = &data.retort;
    assert_eq!(
        values("pet1c.retort.scottish"),
        [
            r.oil_temperature_f,
            r.steam_temperature_f,
            r.passage_hours,
            r.steam_gallons_per_ton[0],
            r.steam_gallons_per_ton[1],
            r.condensate_liquor_percent
        ]
    );
}

#[test]
fn every_table_closes_over_its_crude() {
    for origin in [
        OilOrigin::Paraffinic,
        OilOrigin::Naphthenic,
        OilOrigin::SourHeavy,
        OilOrigin::Shale,
        OilOrigin::Cannel,
    ] {
        let t = stock::table(origin).unwrap();
        close(t.sum(), 1.0, 1e-12);
        assert!(t.gas >= 0.0 && t.coke >= 0.0 && t.wax >= 0.0);
        assert!(t.tar.values().all(|v| *v > 0.0));
        for cut in t.tar.keys() {
            assert!(is_washable(origin, *cut));
        }
    }
    let p = stock::table(OilOrigin::Paraffinic).unwrap();
    // 45 B crude and 45 B burning oil: the burning oil's mass share is its
    // volume share.
    close(p.finished[&Cut::Kerosene], 0.54, 1e-12);
    close(p.finished[&Cut::Naphtha], 0.1448, 1e-4);
    close(p.finished[&Cut::Heavy], 0.1890, 1e-4);
    close(p.wax, 0.0225, 1e-12);
    // Cannel is retorted by the shale table [analogy].
    assert_eq!(
        stock::table(OilOrigin::Shale).unwrap(),
        stock::table(OilOrigin::Cannel).unwrap()
    );
}

#[test]
fn a_crude_lot_is_all_of_its_elements() {
    for origin in [
        OilOrigin::Paraffinic,
        OilOrigin::Naphthenic,
        OilOrigin::SourHeavy,
    ] {
        let lot = crude(origin, 2.0);
        lot.validate(&els()).unwrap();
        close(lot.mass_kg(), 2.0, 1e-12);
        let fractions = match origin {
            OilOrigin::Paraffinic => &settings().bench.paraffinic,
            OilOrigin::Naphthenic => &settings().bench.naphthenic,
            _ => &settings().bench.sour_heavy,
        };
        for (e, x) in fractions {
            let kg: f64 = lot
                .parts
                .iter()
                .map(|p| p.elements_kg.get(e).copied().unwrap_or(0.0))
                .sum();
            close(kg, 2.0 * x, 1e-12);
        }
    }
    // A composition without the paraffin's hydrogen is refused.
    let carbon: BTreeMap<String, f64> = [("C".to_owned(), 1.0)].into();
    assert_eq!(
        code(stock::crude_lot(OilOrigin::Paraffinic, 1.0, &carbon)),
        "composition"
    );
    assert_eq!(
        code(stock::crude_lot(OilOrigin::Shale, 1.0, &carbon)),
        "composition"
    );
}

#[test]
fn distilling_and_washing_gives_the_products_of_the_table() {
    let retorted = retort::retort(&bench_rock(OilOrigin::Shale, 2.0), &stock::water_lot(5.0))
        .unwrap()
        .oil;
    for (origin, charge) in [
        (OilOrigin::Paraffinic, crude(OilOrigin::Paraffinic, 2.0)),
        (OilOrigin::Naphthenic, crude(OilOrigin::Naphthenic, 2.0)),
        (OilOrigin::SourHeavy, crude(OilOrigin::SourHeavy, 2.0)),
        (OilOrigin::Shale, retorted),
    ] {
        let kg = charge.mass_kg();
        let table = stock::table(origin).unwrap();
        let cuts = all_cuts(origin);
        let out = run(&charge, &cuts);
        for (cut, receiver) in cuts.iter().zip(&out.receivers) {
            assert_eq!(receiver.record, cut.material());
            let product = if is_washable(origin, *cut) {
                let (oil, sludge, _) = washed(receiver);
                assert!(oil.chemicals_kg.is_empty());
                assert_eq!(oil.class_kg(Class::Tar), 0.0);
                close(sludge.class_kg(Class::Tar), table.tar[cut] * kg, 1e-9);
                oil.mass_kg()
            } else {
                receiver.mass_kg()
            };
            close(product, table.product(*cut) * kg, 1e-9);
        }
        close(
            out.residue.as_ref().map_or(0.0, |r| r.cut_kg(Cut::Residue)),
            table.finished.get(&Cut::Residue).copied().unwrap_or(0.0) * kg,
            1e-9,
        );
        close(
            out.residue.as_ref().map_or(0.0, |r| r.cut_kg(Cut::Coke)),
            table.coke * kg,
            1e-9,
        );
        close(mass(out.vent.as_ref()), table.gas * kg, 1e-9);
        // Mass and heat close.
        let products: f64 = out.receivers.iter().map(PetroleumLot::mass_kg).sum::<f64>()
            + mass(out.residue.as_ref())
            + mass(out.vent.as_ref());
        close(products, kg, 1e-9);
        close(out.heat.residual_j(), 0.0, 1e-6);
        assert!(out.heat.condenser_j > 0.0 && out.heat.held_j >= 0.0);
        assert!(run_seconds(&out).unwrap() > 3600.0);
        // Determinism.
        assert_eq!(out, run(&charge, &cuts));
    }
}

#[test]
fn a_run_stopped_early_keeps_the_rest_and_can_be_taken_up_again() {
    let charge = crude(OilOrigin::Paraffinic, 2.0);
    let whole = run(&charge, &[Cut::Naphtha, Cut::Kerosene, Cut::Heavy]);
    let first = run(&charge, &[Cut::Naphtha]);
    let rest = first.residue.clone().unwrap();
    assert_eq!(rest.record, "material.petroleum_still_residue");
    assert!(rest.cut_kg(Cut::Kerosene) > 0.0 && rest.cut_kg(Cut::Gas) > 0.0);
    let second = run(&rest, &[Cut::Kerosene, Cut::Heavy]);
    let same = |a: &PetroleumLot, b: &PetroleumLot| {
        close(a.mass_kg(), b.mass_kg(), 1e-12);
        let (x, y) = (element_sum(&[a]), element_sum(&[b]));
        for (e, n) in &x {
            close(*n, y[e], 1e-9);
        }
    };
    same(&first.receivers[0], &whole.receivers[0]);
    same(&second.receivers[0], &whole.receivers[1]);
    same(&second.receivers[1], &whole.receivers[2]);
    close(
        mass(first.vent.as_ref()) + mass(second.vent.as_ref()),
        mass(whole.vent.as_ref()),
        1e-12,
    );
    // Neighbouring rows may share a receiver.
    let wide = run(&charge, &[Cut::Kerosene]);
    assert_eq!(
        wide.receivers[0].record,
        "material.petroleum_mixed_distillate"
    );
    close(
        wide.receivers[0].mass_kg(),
        whole.receivers[0].mass_kg() + whole.receivers[1].mass_kg(),
        1e-12,
    );
}

#[test]
fn the_still_refuses_what_it_cannot_do() {
    let charge = crude(OilOrigin::Paraffinic, 2.0);
    let try_cuts = |charge: &PetroleumLot, cuts: &[Cut]| {
        distill(
            charge,
            &DistillSettings {
                cuts: cuts.to_vec(),
                slow: false,
            },
        )
    };
    assert_eq!(code(try_cuts(&charge, &[])), "cut_order");
    assert_eq!(
        code(try_cuts(&charge, &[Cut::Kerosene, Cut::Naphtha])),
        "cut_order"
    );
    assert_eq!(code(try_cuts(&charge, &[Cut::Residue])), "cut_order");
    assert_eq!(code(try_cuts(&charge, &[Cut::Middle])), "cut_absent");
    assert_eq!(
        code(try_cuts(&crude(OilOrigin::SourHeavy, 2.0), &[Cut::Naphtha])),
        "cut_absent"
    );
    assert_eq!(
        code(try_cuts(
            &crude(OilOrigin::Paraffinic, 0.02),
            &[Cut::Naphtha]
        )),
        "charge_range"
    );
    assert_eq!(
        code(try_cuts(
            &crude(OilOrigin::Paraffinic, 6.0),
            &[Cut::Naphtha]
        )),
        "charge_range"
    );
    assert_eq!(
        code(try_cuts(&stock::water_lot(1.0), &[Cut::Naphtha])),
        "not_oil"
    );
}

#[test]
fn the_treatment_wants_distillate_the_right_order_and_the_sourced_dose() {
    let charge = crude(OilOrigin::Paraffinic, 2.0);
    let out = run(&charge, &[Cut::Naphtha, Cut::Kerosene]);
    let kerosene = out.receivers[1].clone();
    let range = treat::acid_dose_range().unwrap();
    let strength = settings().bench.acid_mass_fraction;
    let right = dose_kg(&kerosene, range, strength);
    assert_eq!(
        code(treat::wash_acid(&charge, &acid(), right)),
        "not_distillate"
    );
    assert_eq!(
        code(treat::wash_acid(
            out.residue.as_ref().unwrap(),
            &acid(),
            right
        )),
        "not_distillate"
    );
    for weak in [0.6, 0.739] {
        assert_eq!(
            code(treat::wash_acid(
                &kerosene,
                &stock::acid_lot(1.0, weak),
                right
            )),
            "acid_weak"
        );
    }
    // At the limit a weaker acid serves, and more of it is needed for the
    // same H2SO4.
    let least = settings().treatment.minimum_acid_mass_fraction;
    close(least, 0.74, 1e-12);
    let kg = dose_kg(&kerosene, range, least);
    assert!(kg > right);
    treat::wash_acid(&kerosene, &stock::acid_lot(1.0, least), kg).unwrap();
    assert_eq!(
        code(treat::wash_acid(&kerosene, &soda(), right)),
        "not_acid"
    );
    let litres = lamp::volume_l(&kerosene).unwrap();
    for dose in [range[0] * 0.9, range[1] * 1.1] {
        assert_eq!(
            code(treat::wash_acid(
                &kerosene,
                &acid(),
                dose * litres / strength
            )),
            "acid_dose"
        );
    }
    // The sourced limits themselves are taken.
    for dose in range {
        treat::wash_acid(&kerosene, &acid(), dose * litres / strength).unwrap();
    }
    assert_eq!(
        code(treat::wash_soda(&kerosene, &soda(), 0.02)),
        "acid_first"
    );
    let sour = treat::wash_acid(&kerosene, &acid(), right).unwrap();
    assert!(sour.oil.chemical_kg("H2SO4") > 0.0);
    close(
        sour.oil.mass_kg() + sour.sludge.mass_kg() + sour.acid_left.mass_kg(),
        kerosene.mass_kg() + settings().bench.acid_kg,
        1e-12,
    );
    assert_eq!(
        code(treat::wash_acid(&sour.oil, &acid(), right)),
        "already_acid_washed"
    );
    assert_eq!(
        code(treat::wash_soda(&sour.oil, &stock::water_lot(1.0), 0.02)),
        "not_soda"
    );
    assert_eq!(
        code(treat::wash_soda(&sour.oil, &soda(), 0.001)),
        "soda_dose"
    );
    let kg = dose_kg(
        &sour.oil,
        treat::soda_dose_range().unwrap(),
        settings().treatment.soda_mass_fraction,
    );
    let sweet = treat::wash_soda(&sour.oil, &soda(), kg).unwrap();
    assert!(sweet.spent.chemical_kg("Na2SO4") > 0.0);
    assert!(sweet.spent.chemical_kg("NaOH") > 0.0);
    close(
        sweet.oil.mass_kg() + sweet.spent.mass_kg() + sweet.soda_left.mass_kg(),
        sour.oil.mass_kg() + settings().bench.soda_kg,
        1e-12,
    );
    assert_eq!(code(treat::wash_soda(&sweet.oil, &soda(), kg)), "not_sour");
    assert_eq!(
        code(treat::wash_acid(&sweet.oil, &acid(), right)),
        "nothing_to_wash"
    );
}

#[test]
fn chilling_presses_the_paraffin_out_of_heavy_oil() {
    let out = run(
        &crude(OilOrigin::Paraffinic, 2.0),
        &[Cut::Naphtha, Cut::Kerosene, Cut::Heavy],
    );
    let heavy = washed(&out.receivers[2]).0;
    let cold = treat::chill_temperature_k().unwrap();
    close(cold, 269.82, 0.01);
    for warm in [cold + 2.0, cold - 2.0, f64::NAN] {
        assert_eq!(code(treat::press(&heavy, warm)), "press_temperature");
    }
    assert_eq!(code(treat::press(&out.receivers[1], cold)), "not_wax_stock");
    let pressed = treat::press(&heavy, cold).unwrap();
    close(
        pressed.scale.mass_kg() + pressed.oil.mass_kg(),
        heavy.mass_kg(),
        1e-12,
    );
    assert!(pressed.heat.cooling_j > 0.0 && pressed.heat.burner_j == 0.0);
    assert_eq!(code(treat::press(&pressed.oil, cold)), "no_wax");
    close(
        treat::press_seconds().unwrap(),
        7.0 * 86_400.0 + 3600.0,
        1e-9,
    );

    // Compared, not fitted: 3/4 lb of scale a gallon of heavy oil (p.45)
    // against the wax of Table LXXIV.
    let share = pressed.scale.mass_kg() / heavy.mass_kg();
    let gallon_kg = lamp::specific_gravity(&heavy).unwrap() * 3.785_411_784;
    let page = data::sourced().unwrap().wax.scale_pounds_per_gallon * 0.453_592_37 / gallon_kg;
    close(share, 0.1064, 5e-4);
    close(page, 0.1035, 1e-3);
}

#[test]
fn retorting_conserves_the_rock_and_gives_its_oil() {
    for kind in [OilOrigin::Shale, OilOrigin::Cannel] {
        let charge = bench_rock(kind, 2.0);
        let water = stock::water_lot(5.0);
        let out = retort::retort(&charge, &water).unwrap();
        let oil_l = f64::from(charge.ground.oil_l_per_t) * 0.002;
        close(out.oil.mass_kg(), oil_l * 0.9, 1e-9);
        // The ammonia is that of the stated sulfate.
        let sulfate = f64::from(charge.ground.ammonium_sulfate_g_per_t) * 0.002 / 1000.0;
        close(
            out.liquor.chemical_kg("NH3"),
            sulfate * 34.06 / 132.14,
            1e-5,
        );
        close(
            out.water_used.mass_kg(),
            2.0 * retort::steam_kg_per_kg_rock().unwrap(),
            1e-12,
        );
        close(retort::steam_kg_per_kg_rock().unwrap(), 0.4474, 1e-4);
        let table = els();
        let into = charge.mass_kg(&table).unwrap() + out.water_used.mass_kg();
        let out_kg = out.oil.mass_kg()
            + out.liquor.mass_kg()
            + out.vent.mass_kg()
            + out.spent.mass_kg(&table).unwrap();
        close(into, out_kg, 1e-9);
        pr::audit(
            &pr::totals(&[&out.water_used], &[&charge.lot], &table).unwrap(),
            &pr::totals(&[&out.oil, &out.liquor, &out.vent], &[&out.spent], &table).unwrap(),
        )
        .unwrap();
        close(out.heat.residual_j(), 0.0, 1e-6);
        assert!(out.vent.mass_kg() > 0.0);
        assert_eq!(out.spent.material, retort::SPENT_SHALE_RECORD);
        out.spent.validate(&table).unwrap();
        assert_eq!(out, retort::retort(&charge, &water).unwrap());

        // Compared, not fitted: the first condensate was 75 % liquor and
        // 25 % oil (p.105), by what measure the page does not say.
        let liquor_l = out.liquor.mass_kg();
        let percent = 100.0 * liquor_l / (liquor_l + oil_l);
        let page = data::sourced().unwrap().retort.condensate_liquor_percent;
        assert!((percent - page).abs() < 10.0, "{kind:?}: {percent}");
    }
}

#[test]
fn the_retort_refuses_what_the_rock_cannot_give() {
    let water = stock::water_lot(5.0);
    for kg in [0.05, 6.0] {
        assert_eq!(
            code(retort::retort(&bench_rock(OilOrigin::Shale, kg), &water)),
            "charge_range"
        );
    }
    let rock = bench_rock(OilOrigin::Shale, 2.0);
    assert_eq!(
        code(retort::retort(&rock, &stock::water_lot(0.5))),
        "water_short"
    );
    assert_eq!(code(retort::retort(&rock, &acid())), "not_water");
    // A lean rock claiming a rich yield has not the hydrogen for it.
    let mut rich = rock.clone();
    rich.ground.oil_l_per_t = 400;
    assert_eq!(code(retort::retort(&rich, &water)), "rock_yield");
    let mut nitrogen = rock.clone();
    nitrogen.ground.ammonium_sulfate_g_per_t = 100_000;
    assert_eq!(code(retort::retort(&nitrogen, &water)), "rock_yield");
    let mut wrong = rock.clone();
    wrong.ground.kind = OilOrigin::Cannel;
    assert_eq!(code(retort::retort(&wrong, &water)), "not_rock");
    // Taking a charge off a rock keeps its ground.
    let (taken, rest) = rock.take_kg(0.5, &els()).unwrap();
    close(taken.mass_kg(&els()).unwrap(), 0.5, 1e-9);
    close(rest.mass_kg(&els()).unwrap(), 1.5, 1e-9);
    assert_eq!(taken.ground, rock.ground);
    assert_eq!(code(rock.take_kg(2.5, &els())), "short");
}

#[test]
fn the_fire_test_follows_the_measured_naphtha() {
    let charge = crude(OilOrigin::Paraffinic, 2.0);
    let out = run(&charge, &[Cut::Naphtha, Cut::Kerosene]);
    let naphtha = washed(&out.receivers[0]).0;
    let kerosene = washed(&out.receivers[1]).0;
    let f = |k: f64| (k - 273.15) * 9.0 / 5.0 + 32.0;
    let blend = |percent: f64| {
        // `percent` by volume of naphtha added to the burning oil.
        let litres = lamp::volume_l(&kerosene).unwrap() * percent / 100.0;
        let kg = litres * lamp::specific_gravity(&naphtha).unwrap();
        let mut oil = kerosene.clone();
        if kg > 0.0 {
            oil.merge(naphtha.take_kg(kg).unwrap().0);
        }
        oil
    };
    for (added, fahrenheit) in [
        (0.0, 125.0),
        (1.0, 119.0),
        (3.0, 113.0),
        (4.0, 109.5),
        (5.0, 106.0),
        (10.0, 92.0),
    ] {
        let test = lamp::fire_test(&blend(added)).unwrap();
        close(test.naphtha_added_percent, added, 1e-9);
        close(f(test.burning_point_k), fahrenheit, 1e-9);
        close(test.burnt.mass_kg(), 0.02, 1e-12);
    }
    assert_eq!(code(lamp::fire_test(&blend(11.0))), "fire_test_range");
    assert_eq!(code(lamp::fire_test(&naphtha)), "not_lamp_oil");
    assert_eq!(code(lamp::fire_test(&charge)), "not_lamp_oil");
    let other = run(
        &crude(OilOrigin::Naphthenic, 2.0),
        &[Cut::Naphtha, Cut::Kerosene],
    );
    assert_eq!(
        code(lamp::fire_test(&other.receivers[1])),
        "fire_test_unmeasured"
    );
    assert_eq!(
        code(lamp::fire_test(&kerosene.take_kg(0.01).unwrap().0)),
        "short"
    );

    // Compared, not fitted: White's flashing points (another oil, another
    // test) fall with added naphtha as the burning point does here, and
    // oil No. 8 falls less than No. 7.
    let c = &data::sourced().unwrap().comparison;
    for (i, added) in c.white_added_percent.iter().enumerate().skip(1) {
        let white = c.white_flashing_point_f[0] - c.white_flashing_point_f[i];
        let here = lamp::burning_point_fall_f(*added).unwrap();
        assert!(
            here / white > 0.4 && here / white < 1.5,
            "{added}: {here} vs {white}"
        );
    }
    for (i, added) in c.oil_8_added_percent.iter().enumerate().skip(1) {
        let eight = c.oil_8_burning_point_f[0] - c.oil_8_burning_point_f[i];
        let here = lamp::burning_point_fall_f(*added).unwrap();
        assert!(eight > 0.0 && eight < here, "{added}: {here} vs {eight}");
    }
    // Distilling naphtha off raises both points (not modelled: the still
    // only cuts at the table's rows).
    assert!(
        c.removal
            .windows(2)
            .all(|w| w[1][1] > w[0][1] && w[1][2] > w[0][2])
    );
}

#[test]
fn the_gravity_of_the_cuts_is_the_gravity_of_the_sources() {
    let charge = crude(OilOrigin::Paraffinic, 2.0);
    close(lamp::specific_gravity(&charge).unwrap(), 0.8000, 1e-9);
    let out = run(&charge, &[Cut::Naphtha, Cut::Kerosene, Cut::Heavy]);
    close(
        lamp::specific_gravity(&washed(&out.receivers[0]).0).unwrap(),
        0.7020,
        1e-4,
    );
    close(
        lamp::specific_gravity(&washed(&out.receivers[1]).0).unwrap(),
        0.8000,
        1e-9,
    );
    let coke = out.residue.as_ref().unwrap();
    assert_eq!(code(lamp::specific_gravity(coke)), "not_liquid");
    assert_eq!(
        code(lamp::specific_gravity(&stock::water_lot(1.0))),
        "not_oil"
    );
}

#[test]
fn comparisons_with_other_works() {
    let c = &data::sourced().unwrap().comparison;
    let young = &data::sourced().unwrap().tables.retort_oil;
    // Broxburn against Young: [naphtha, burning oil (with its gas oil),
    // lubricating oil, wax, loss] by volume.
    let ours = [
        young.naphtha,
        young.kerosene,
        young.heavy,
        young.wax,
        young.loss,
    ];
    for (a, b) in ours.iter().zip(c.broxburn) {
        assert!((a - b).abs() < 10.0, "{a} vs {b}");
    }
    // The Baku average and the Nobel trial against the Balakhani table.
    let n = &data::sourced().unwrap().tables.naphthenic;
    let mid = |r: [f64; 2]| (r[0] + r[1]) / 2.0;
    let table = [
        mid(n.naphtha_range),
        mid(n.kerosene_range),
        mid(n.middle_range),
        mid(n.residue_range),
    ];
    for (a, b) in table.iter().zip(c.baku_average) {
        assert!((a - b).abs() <= 5.0, "{a} vs {b}");
    }
    assert!((table[0] - c.balakhani_trial[0]).abs() <= 1.0);
    assert!((table[1] - c.balakhani_trial[1]).abs() <= 4.0);
    // The 1880 census used 2.5 to 2.8 % of acid on the kerosene by mass
    // (PET1a 1.5), under the doses of p.41 and below the range taken here.
    // Recorded, not fitted.
    let kerosene_gravity = 0.80;
    let least = treat::acid_dose_range().unwrap()[0] / kerosene_gravity;
    let census = 0.028
        * data::settings()
            .unwrap()
            .treatment
            .source_acid_mass_fraction;
    assert!(
        census < least && census > 0.7 * least,
        "{census} vs {least}"
    );
}
