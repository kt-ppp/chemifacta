//! ADV1f-1: the Leclanche cell: conservation of elements, mass, charge and energy, refusals outside
//! the ranges, determinism, and the behaviour Bureau of Standards Circular 79 describes.

use std::collections::BTreeMap;

use chemifacta_core::{
    electro::{
        FARADAY_C_PER_MOL, check_conservation,
        leclanche::{DryCell, DryCellStop, Sp, lots, params::params, thermo::dry_cell_thermo},
    },
    element::ElementTable,
    metallurgy::lot::Lot,
};

const T: f64 = 293.15;

fn elements() -> ElementTable {
    ElementTable::builtin().unwrap()
}

fn liquor(water: f64, sal: f64, zinc: f64) -> Lot {
    let e = elements();
    let mut parts = vec![
        lots::water(water, &e).unwrap(),
        lots::sal_ammoniac(sal, &e).unwrap(),
    ];
    if zinc > 0.0 {
        parts.push(lots::zinc_chloride(zinc, &e).unwrap());
    }
    lots::prepare_liquor(&parts, &e).unwrap()
}

/// A cell of the No. 6 size.
fn parts(ore_fe: f64, carbon_kg: f64) -> [Lot; 4] {
    let e = elements();
    [
        lots::zinc_can(0.2, &e).unwrap(),
        lots::manganese_ore(0.4, 0.80, ore_fe, &e).unwrap(),
        lots::carbon(carbon_kg, &e).unwrap(),
        liquor(0.2, 0.05, 0.02),
    ]
}

fn cell_with(ore_fe: f64, carbon_kg: f64) -> DryCell {
    let [zinc, ore, carbon, liquid] = parts(ore_fe, carbon_kg);
    DryCell::new(&zinc, &ore, &carbon, &liquid, T, &elements()).unwrap()
}

fn cell() -> DryCell {
    cell_with(0.02, 0.08)
}

#[test]
fn standard_values_come_from_the_ledger() {
    let t = dry_cell_thermo().unwrap();
    assert!((t.e0_v - 1.744).abs() < 0.002, "{}", t.e0_v);
    assert!(
        (t.cell_reaction_j + 297_300.0).abs() < 1_000.0,
        "{}",
        t.cell_reaction_j
    );
    assert!(
        (t.local_action_j + 92_500.0).abs() < 1_000.0,
        "{}",
        t.local_action_j
    );
    assert!(t.de0_dt_v_per_k < 0.0 && t.de0_dt_v_per_k > -1e-3);
}

#[test]
fn assembly_and_runs_conserve_elements_mass_charge_and_energy() {
    let e = elements();
    let p = parts(0.02, 0.08);
    let mut cell = DryCell::new(&p[0], &p[1], &p[2], &p[3], T, &e).unwrap();
    let after = cell.lots();
    check_conservation(
        &p.iter().collect::<Vec<_>>(),
        &after.iter().collect::<Vec<_>>(),
        &BTreeMap::new(),
        "assembly",
        &e,
    )
    .unwrap();
    for load in [Some(4.0), None, Some(4.0), Some(32.0)] {
        let before = cell.lots();
        let r = cell.run(load, 20_000.0, T, None, &e).unwrap();
        let now = cell.lots();
        // The hydrogen of local action leaves the cell.
        let gone = BTreeMap::from([("H2".to_string(), r.hydrogen_mol)]);
        check_conservation(
            &before.iter().collect::<Vec<_>>(),
            &now.iter().collect::<Vec<_>>(),
            &gone,
            "run",
            &e,
        )
        .unwrap();
        assert!(cell.charge(&e).unwrap().abs() < 1e-9);
        // Faraday: the charge through the load is two electrons per zinc used by the current.
        assert!((r.charge_c - 2.0 * FARADAY_C_PER_MOL * r.zinc_current_mol).abs() < 1e-6);
        let h = r.zinc_current_mol * dry_cell_thermo().unwrap().cell_reaction_j
            + r.zinc_local_action_mol * dry_cell_thermo().unwrap().local_action_j;
        assert!((r.enthalpy_change_j - h).abs() < 1e-6);
        assert!((r.heat_j + r.work_j + r.enthalpy_change_j).abs() < 1e-6);
        assert!(r.work_j >= 0.0 && r.work_j <= -r.enthalpy_change_j);
        // The reduced oxide matches the bixbyite formed.
        assert!((cell.surface_mol + cell.bulk_mol - 2.0 * cell.mix.get(Sp::Mn2O3)).abs() < 1e-9);
    }
}

#[test]
fn a_fresh_cell_shows_about_one_and_a_half_volts() {
    let e = elements();
    let v = cell().voltage(None, T, &e).unwrap();
    assert!(v.terminal_v > 1.4 && v.terminal_v < 1.6, "{}", v.terminal_v);
    assert_eq!(v.current_a, 0.0);
}

#[test]
fn short_circuit_current_is_of_the_order_of_a_number_six_cell() {
    let e = elements();
    // Circular 79: the ammeter and leads of the test are 0.01 ohm; good No. 6 cells give about 30 A.
    let v = cell().voltage(Some(0.01), T, &e).unwrap();
    println!(
        "short circuit {:.1} A, internal {:.4} ohm",
        v.current_a, v.resistance_ohm
    );
    assert!(v.current_a > 10.0 && v.current_a < 60.0, "{}", v.current_a);
}

#[test]
fn rest_brings_the_voltage_back() {
    let e = elements();
    let mut c = cell();
    let r = c.run(Some(2.0), 14_400.0, T, None, &e).unwrap();
    assert!(r.end_voltage.terminal_v < r.start_voltage.terminal_v);
    let tired = c.voltage(None, T, &e).unwrap().terminal_v;
    c.run(None, 86_400.0, T, None, &e).unwrap();
    let rested = c.voltage(None, T, &e).unwrap().terminal_v;
    assert!(rested > tired + 0.02, "{tired} {rested}");
}

#[test]
fn a_lighter_load_gets_more_charge_to_the_same_cut_off() {
    let e = elements();
    let to_cut = |load: f64| {
        let mut c = cell();
        let r = c.run(Some(load), 3.0e7, T, Some(0.75), &e).unwrap();
        println!(
            "load {load} ohm: {:.1} h, {:.1} Ah, stop {:?}",
            r.run_s / 3600.0,
            r.charge_c / 3600.0,
            r.stopped
        );
        assert!(r.stopped.is_some());
        r.charge_c
    };
    let heavy = to_cut(1.0);
    let light = to_cut(32.0);
    assert!(light > heavy, "{light} {heavy}");
}

#[test]
fn iron_in_the_ore_wastes_zinc_on_the_shelf_and_little_carbon_raises_resistance() {
    let e = elements();
    let year = 3.0e7;
    let clean = cell_with(0.01, 0.08).run(None, year, T, None, &e).unwrap();
    let dirty = cell_with(0.08, 0.08).run(None, year, T, None, &e).unwrap();
    assert!(dirty.zinc_local_action_mol > 1.5 * clean.zinc_local_action_mol);
    assert!(dirty.hydrogen_mol == dirty.zinc_local_action_mol);
    let lean = cell_with(0.02, 0.025).voltage(Some(1.0), T, &e).unwrap();
    let full = cell_with(0.02, 0.08).voltage(Some(1.0), T, &e).unwrap();
    assert!(lean.resistance_ohm > 3.0 * full.resistance_ohm);
    assert!(lean.current_a < full.current_a);
}

#[test]
fn a_discharged_cell_stops_and_does_not_go_on() {
    let e = elements();
    let mut c = cell();
    let r = c.run(Some(1.0), 3.0e7, T, None, &e).unwrap();
    assert!(matches!(
        r.stopped,
        Some(DryCellStop::Exhausted | DryCellStop::ElectrolyteSpent | DryCellStop::ZincConsumed)
    ));
    assert!(c.mix.get(Sp::MnO2) >= 0.0 && c.paste.get(Sp::Ammonium) >= 0.0);
}

#[test]
fn outside_the_ranges_is_refused() {
    let e = elements();
    let [zinc, ore, carbon, liquid] = parts(0.02, 0.08);
    for t in [260.0, 330.0, f64::NAN] {
        assert!(DryCell::new(&zinc, &ore, &carbon, &liquid, t, &e).is_err());
    }
    // Too weak, too strong, and too little liquid.
    for bad in [
        liquor(0.2, 0.002, 0.0),
        liquor(0.2, 0.1, 0.0),
        liquor(0.02, 0.004, 0.0),
    ] {
        assert!(DryCell::new(&zinc, &ore, &carbon, &bad, T, &e).is_err());
    }
    // Wrong things in the wrong places.
    assert!(DryCell::new(&carbon, &ore, &carbon, &liquid, T, &e).is_err());
    assert!(DryCell::new(&zinc, &carbon, &carbon, &liquid, T, &e).is_err());
    assert!(DryCell::new(&zinc, &ore, &zinc, &liquid, T, &e).is_err());
    assert!(DryCell::new(&zinc, &ore, &carbon, &ore, T, &e).is_err());
    let mut c = cell();
    let untouched = c.clone();
    assert!(c.run(Some(0.001), 10.0, T, None, &e).is_err());
    assert!(c.run(Some(1e6), 10.0, T, None, &e).is_err());
    assert!(c.run(Some(4.0), 1.0e9, T, None, &e).is_err());
    assert!(c.run(Some(4.0), 0.0, T, None, &e).is_err());
    assert!(c.run(Some(4.0), 10.0, 340.0, None, &e).is_err());
    assert!(c.run(None, 10.0, T, Some(1.0), &e).is_err());
    assert_eq!(c, untouched);
    assert!(lots::manganese_ore(1.0, 0.9, 0.2, &e).is_err());
    assert!(lots::prepare_liquor(&[zinc], &e).is_err());
    assert!(params().unwrap().validity.minimum_load_ohm == 0.01);
}

#[test]
fn the_same_inputs_give_the_same_bytes() {
    let e = elements();
    let go = || {
        let mut c = cell();
        let a = c.run(Some(4.0), 36_000.0, T, None, &e).unwrap();
        let b = c.run(None, 36_000.0, 303.15, None, &e).unwrap();
        serde_json::to_string(&(c, a, b)).unwrap()
    };
    assert_eq!(go(), go());
}

#[test]
fn a_used_mix_and_paste_can_be_packed_again() {
    let e = elements();
    let mut c = cell();
    c.run(Some(8.0), 36_000.0, T, None, &e).unwrap();
    let [_, mix, paste] = c.lots();
    let [zinc, _, _, _] = parts(0.02, 0.08);
    let nothing = lots::carbon(0.001, &e).unwrap();
    let again = DryCell::new(&zinc, &mix, &nothing, &paste, T, &e).unwrap();
    assert!((again.surface_mol + again.bulk_mol - c.surface_mol - c.bulk_mol).abs() < 1e-9);
}

/// Hours on a fixed resistance against Bureau of Standards Circular 79 (No. 6 cells, 25 C). These
/// are not independent of the calibration (the same circular's table 11); they only keep the order.
#[test]
fn hours_on_a_resistance_keep_the_order_of_circular_79() {
    let e = elements();
    for (load, cut, historical_h) in [
        (5.0, 0.75, 85.0),
        (2.0, 1.2, 2.2),
        (8.0, 1.2, 44.0),
        (64.0, 1.2, 1056.0),
        (2.0, 0.5, 60.0),
        (4.0, 0.5, 94.0),
        (8.0, 0.5, 260.0),
        (16.0, 0.5, 700.0),
    ] {
        let r = cell()
            .run(Some(load), 3.0e7, 298.15, Some(cut), &e)
            .unwrap();
        let h = r.run_s / 3600.0;
        println!(
            "{load} ohm to {cut} V: {h:.1} h ({:.1} Ah, {:?}); circular {historical_h} h",
            r.charge_c / 3600.0,
            r.stopped
        );
        assert!(h > historical_h / 5.0 && h < historical_h * 5.0);
    }
}
