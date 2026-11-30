//! PET1e: slow (destructive) distillation of the paraffinic crude by its
//! record (Redwood II p.39), the fire test of cracked kerosene, and what has
//! no record.
use chemifacta_core::{
    element::ElementTable,
    ledger::Ledger,
    petroleum_refining::{
        Cut, OilOrigin, PetroleumLot, RefineError, data, distill, lamp,
        plant::{self, RefineForm},
        stock, totals, treat,
    },
};

fn crude(origin: OilOrigin) -> PetroleumLot {
    let b = &data::settings().unwrap().bench;
    let fractions = match origin {
        OilOrigin::Paraffinic => &b.paraffinic,
        OilOrigin::Naphthenic => &b.naphthenic,
        _ => &b.sour_heavy,
    };
    stock::crude_lot(origin, 1.0, fractions).unwrap()
}

fn code<T: std::fmt::Debug>(r: Result<T, RefineError>) -> &'static str {
    match r.unwrap_err() {
        RefineError::Refused(c) => c,
        other => panic!("{other:?}"),
    }
}

fn conserved(inputs: &[&PetroleumLot], outputs: &[&PetroleumLot]) {
    let e = ElementTable::builtin().unwrap();
    let a = totals(inputs, &[], &e).unwrap();
    let b = totals(outputs, &[], &e).unwrap();
    for k in a.keys().chain(b.keys()) {
        let (x, y) = (
            a.get(k).copied().unwrap_or(0.0),
            b.get(k).copied().unwrap_or(0.0),
        );
        assert!((x - y).abs() < 1e-9, "{k}: {x} {y}");
    }
}

fn close(a: f64, b: f64, tolerance: f64) {
    assert!((a - b).abs() <= tolerance, "{a} {b}");
}

#[test]
fn the_ledger_holds_the_cracking_numbers_of_the_data_file() {
    let ledger = Ledger::builtin().unwrap();
    let values = |id: &str| ledger.property(id).unwrap().values.clone();
    let t = &data::sourced().unwrap().tables.paraffinic_cracking;
    assert_eq!(
        values("pet1e.yield.paraffinic_cracking"),
        [
            t.naphtha,
            t.kerosene,
            t.residue_range[0],
            t.residue_range[1],
            t.coke_range[0],
            t.coke_range[1],
            t.burning_point_f
        ]
    );
    assert_eq!(
        values("pet1e.gravity.paraffinic_cracking"),
        [
            t.kerosene_baume,
            t.residue_baume_range[0],
            t.residue_baume_range[1]
        ]
    );
}

#[test]
fn slow_distillation_gives_the_records_rows_and_conserves_the_elements() {
    let charge = crude(OilOrigin::Paraffinic);
    assert!(distill::has_cracking_record(&charge).unwrap());
    let run = distill::distill_slowly(&charge).unwrap();
    let [naphtha, kerosene, residue] =
        <[PetroleumLot; 3]>::try_from(run.receivers.clone()).unwrap();
    let coke = run.residue.clone().unwrap();
    let gas = run.vent.clone().unwrap();
    conserved(&[&charge], &[&naphtha, &kerosene, &residue, &coke, &gas]);
    assert!(
        [&naphtha, &kerosene, &residue, &coke, &gas]
            .iter()
            .all(|lot| lot.parts.iter().all(|p| p.cracked))
    );
    // The finished products of the rows, by mass of the crude (volume percent
    // times gravity over the crude's): naphtha 10.5, kerosene 75.0 and
    // residue 7.6 %, coke 1.25 %; the acid's share 3 % of them, and about
    // 2.9 % of gas.
    let table = stock::cracking_table().unwrap();
    close(table.finished[&Cut::Naphtha], 0.1053, 5e-4);
    close(table.finished[&Cut::Kerosene], 0.750, 1e-12);
    close(table.finished[&Cut::Residue], 0.0756, 5e-4);
    close(table.coke, 0.0125, 1e-12);
    close(table.tar.values().sum(), 0.0279, 5e-4);
    close(table.gas, 0.0287, 5e-4);
    close(table.sum(), 1.0, 1e-12);
    let distillate = |lot: &PetroleumLot, cut: Cut| lot.cut_kg(cut);
    close(
        distillate(&kerosene, Cut::Kerosene),
        table.finished[&Cut::Kerosene] + table.tar[&Cut::Kerosene],
        1e-9,
    );
    close(gas.mass_kg(), table.gas, 1e-9);
    assert!(run.heat.burner_j > 0.0);
    // Only the whole crude has the record: no other oil, nothing taken from
    // it, and nothing cracked twice.
    for refused in [
        crude(OilOrigin::Naphthenic),
        crude(OilOrigin::SourHeavy),
        kerosene.clone(),
        {
            let mut topped = charge.clone();
            topped.parts.retain(|p| p.cut != Cut::Naphtha);
            topped
        },
    ] {
        assert_eq!(
            code(distill::distill_slowly(&refused)),
            "no_cracking_record"
        );
    }
    // Its heavy oil has no paraffin record.
    let chill = treat::chill_temperature_k().unwrap();
    assert_eq!(code(treat::press(&residue, chill)), "cracked_wax");
    assert_eq!(code(treat::press(&kerosene, chill)), "not_wax_stock");
}

#[test]
fn cracked_kerosene_burns_at_the_standard_and_takes_no_naphtha() {
    let charge = crude(OilOrigin::Paraffinic);
    let form = |blend| RefineForm {
        cuts: vec![Cut::Naphtha, Cut::Kerosene, Cut::Heavy],
        naphtha_blend_percent: blend,
        press_wax: true,
        slow: true,
    };
    let grade_of = |blend| {
        let f = plant::fractions(&charge, &form(blend)).unwrap();
        assert!(f.wax.is_empty() && f.heavy.is_empty() && f.chill_j == 0.0);
        let washed = plant::wash_lamp(&f.lamp, 0.757).unwrap();
        (
            washed.oil.clone(),
            plant::grade(&plant::lamp_volumes(&washed.oil).unwrap()).unwrap(),
        )
    };
    let (oil, grade) = grade_of(0);
    close(oil.mass_kg(), 0.750, 1e-9);
    let standard = plant::standard_burning_point_k().unwrap();
    close(grade.burning_point_k.unwrap(), standard, 1e-9);
    assert!(grade.passes);
    // Any naphtha takes it below the standard.
    let (_, with_naphtha) = grade_of(1);
    assert!(!with_naphtha.passes);
    assert!(with_naphtha.burning_point_k.unwrap() < standard);
    // The fire test of the bench reads the same, and a mix with straight
    // kerosene takes the two by their kerosene volumes.
    let (cracked_sample, _) = oil.take_kg(0.5).unwrap();
    let reading = lamp::fire_test(&cracked_sample).unwrap();
    close(reading.burning_point_k, standard, 1e-9);
    let straight = plant::fractions(
        &charge,
        &RefineForm {
            slow: false,
            ..form(0)
        },
    )
    .unwrap();
    let washed = plant::wash_lamp(&straight.lamp, 0.757).unwrap().oil;
    let straight_litres = lamp::volume_l(&washed).unwrap();
    let cracked_litres = lamp::volume_l(&oil).unwrap();
    let mut mix = washed.clone();
    mix.merge(oil.clone());
    let grade = plant::grade(&plant::lamp_volumes(&mix).unwrap()).unwrap();
    let share = cracked_litres / (cracked_litres + straight_litres);
    let expected = 125.0 + share * (110.0 - 125.0);
    close(
        grade.burning_point_k.unwrap(),
        (expected - 32.0) * 5.0 / 9.0 + 273.15,
        1e-9,
    );
    // Straight kerosene reads as before.
    let straight_grade = plant::grade(&plant::lamp_volumes(&washed).unwrap()).unwrap();
    close(
        straight_grade.burning_point_k.unwrap(),
        (125.0 - 32.0) * 5.0 / 9.0 + 273.15,
        1e-9,
    );
}
