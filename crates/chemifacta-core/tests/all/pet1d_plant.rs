//! PET1d: the refinery's day from the bench operations.
use chemifacta_core::{
    element::ElementTable,
    petroleum_refining::{
        Cut, OilOrigin, PetroleumLot, data,
        plant::{self, RefineForm},
        retort, stock, totals,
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

fn form(blend: u32, press: bool) -> RefineForm {
    RefineForm {
        cuts: vec![Cut::Naphtha, Cut::Kerosene, Cut::Heavy],
        naphtha_blend_percent: blend,
        press_wax: press,
        slow: false,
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

#[test]
fn the_naphtha_limit_is_where_the_fire_test_meets_the_standard() {
    let limit = plant::naphtha_limit_percent().unwrap();
    // 110 F from 125 F: 15 F of fall, between 3 % (12 F) and 5 % (19 F).
    assert!((limit - (3.0 + 3.0 / 7.0 * 2.0)).abs() < 1e-9, "{limit}");
    let volumes = plant::LampVolumes {
        naphtha_l: limit,
        kerosene_l: 100.0,
        unmeasured_l: 0.0,
        cracked_kerosene_l: 0.0,
    };
    let grade = plant::grade(&volumes).unwrap();
    assert!(grade.passes);
    let point = grade.burning_point_k.unwrap();
    assert!((point - plant::standard_burning_point_k().unwrap()).abs() < 1e-9);
    // Past the measured additions the burning point has no number, and the
    // oil does not pass.
    let beyond = plant::grade(&plant::LampVolumes {
        naphtha_l: 30.0,
        kerosene_l: 100.0,
        unmeasured_l: 0.0,
        cracked_kerosene_l: 0.0,
    })
    .unwrap();
    assert!(!beyond.passes && beyond.burning_point_k.is_none());
    // An unmeasured oil is judged by the same share.
    let other = plant::grade(&plant::LampVolumes {
        naphtha_l: 1.0,
        kerosene_l: 100.0,
        unmeasured_l: 100.0,
        cracked_kerosene_l: 0.0,
    })
    .unwrap();
    assert!(other.passes && other.burning_point_k.is_none());
}

#[test]
fn a_unit_charge_is_conserved_through_still_press_and_washes() {
    for origin in [
        OilOrigin::Paraffinic,
        OilOrigin::Naphthenic,
        OilOrigin::SourHeavy,
    ] {
        let charge = crude(origin);
        let f = plant::fractions(&charge, &form(10, true)).unwrap();
        conserved(
            &[&charge],
            &[
                &f.lamp, &f.naphtha, &f.wax, &f.heavy, &f.residue, &f.coke, &f.vent,
            ],
        );
        assert!(f.distill_j > 0.0);
        assert_eq!(origin == OilOrigin::Paraffinic, !f.wax.is_empty());
        assert_eq!(origin == OilOrigin::Paraffinic, f.chill_j > 0.0);
        let h2so4 = plant::wash_h2so4_kg(&f.lamp).unwrap();
        let washing = plant::wash_lamp(&f.lamp, 0.757).unwrap();
        let acid = stock::acid_lot(h2so4 / 0.757, 0.757);
        let mut soda = stock::soda_lot(0.0, 0.08);
        soda.add_chemical("NaOH", washing.soda_naoh_kg);
        soda.add_chemical("H2O", washing.soda_water_kg);
        conserved(
            &[&f.lamp, &acid, &soda],
            &[&washing.oil, &washing.sludge, &washing.spent],
        );
        assert!(washing.oil.chemicals_kg.is_empty());
        let r = plant::recover_acid(&washing.sludge).unwrap();
        let share = data::settings().unwrap().plant.recovery_h2so4_share;
        let in_sludge = washing.sludge.chemical_kg("H2SO4");
        assert!((r.acid_h2so4_kg - share * in_sludge).abs() < 1e-12);
        assert!((r.acid_h2so4_kg / (r.acid_h2so4_kg + r.acid_water_kg) - 0.645).abs() < 1e-9);
        // Water in = water in the acid, boiled off and dumped.
        let water_in = washing.sludge.chemical_kg("H2O") + r.dilution_water_kg;
        let water_out = r.acid_water_kg + r.evaporated_kg + r.dump.chemical_kg("H2O");
        assert!((water_in - water_out).abs() < 1e-12);
        assert!(r.heat_j > 0.0 && r.evaporated_kg > 0.0);
    }
}

#[test]
fn blending_naphtha_lowers_the_grade_at_the_measured_limit() {
    let charge = crude(OilOrigin::Paraffinic);
    let grade_at = |blend| {
        let f = plant::fractions(&charge, &form(blend, false)).unwrap();
        let w = plant::wash_lamp(&f.lamp, 0.757).unwrap();
        plant::grade(&plant::lamp_volumes(&w.oil).unwrap()).unwrap()
    };
    assert!(grade_at(0).passes);
    // The whole naphtha row is far past the measured range.
    assert!(!grade_at(100).passes);
    let passing = (0..=100).filter(|&b| grade_at(b).passes).max().unwrap();
    assert!((8..=20).contains(&passing), "{passing}");
    // Without a naphtha row the lamp oil holds all of the naphtha.
    let f = plant::fractions(
        &charge,
        &RefineForm {
            cuts: vec![Cut::Kerosene, Cut::Heavy],
            naphtha_blend_percent: 0,
            press_wax: false,
            slow: false,
        },
    )
    .unwrap();
    assert!(f.naphtha.is_empty());
    assert!(
        !plant::grade(&plant::lamp_volumes(&f.lamp).unwrap())
            .unwrap()
            .passes
    );
}

#[test]
fn the_form_is_refused_without_a_kerosene_row_or_out_of_order() {
    let bad = |cuts: Vec<Cut>, blend| {
        RefineForm {
            cuts,
            naphtha_blend_percent: blend,
            press_wax: false,
            slow: false,
        }
        .check()
        .is_err()
    };
    assert!(bad(vec![Cut::Naphtha, Cut::Heavy], 0));
    assert!(bad(vec![Cut::Heavy, Cut::Kerosene], 0));
    assert!(bad(vec![], 0));
    assert!(bad(vec![Cut::Kerosene, Cut::Residue], 0));
    assert!(bad(vec![Cut::Kerosene], 101));
    // The retort oil of the beds refines as any other.
    let water = stock::water_lot(10.0);
    let rock = {
        let b = &data::settings().unwrap().bench.shale;
        retort::RockSample::new(
            retort::RockGround {
                kind: OilOrigin::Shale,
                oil_l_per_t: b.oil_l_per_t as u32,
                ammonium_sulfate_g_per_t: b.ammonium_sulfate_g_per_t as u32,
            },
            "test",
            1.0,
            b.mineral_fraction,
            &b.organic,
        )
        .unwrap()
    };
    let run = retort::retort(&rock, &water).unwrap();
    let oil = run.oil.times(1.0 / run.oil.mass_kg());
    let f = plant::fractions(&oil, &form(0, true)).unwrap();
    assert!(!f.wax.is_empty() && !f.lamp.is_empty());
}
