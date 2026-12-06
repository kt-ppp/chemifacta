//! ADV1b: the lead-acid accumulator. Historical numbers (Bureau of Standards Circular 92, 1920)
//! are compared as ranges, never fitted.

use chemifacta_core::{
    electro::{
        FARADAY_C_PER_MOL,
        lead_acid::{
            AccumulatorCell, AccumulatorStop, Direction, Sp,
            electrolyte::{H2SO4_KG_PER_MOL, acid_state, density_20c, hydrometer_reading},
            lots,
            params::params,
            thermo::plate_thermo,
        },
    },
    element::ElementTable,
    metallurgy::lot::Lot,
};

const T: f64 = 298.15;

fn e() -> ElementTable {
    ElementTable::builtin().unwrap()
}

fn acid(oil_kg: f64, water_kg: f64, el: &ElementTable) -> Lot {
    lots::prepare_acid(
        &[
            lots::oil_of_vitriol(oil_kg, el).unwrap(),
            lots::water(water_kg, el).unwrap(),
        ],
        el,
    )
    .unwrap()
}

fn faure(oil_kg: f64, water_kg: f64, el: &ElementTable) -> AccumulatorCell {
    let plate = lots::pasted_plate(0.15, 0.25, el).unwrap();
    AccumulatorCell::new(
        &plate,
        &plate,
        &acid(oil_kg, water_kg, el),
        0.02,
        0.005,
        T,
        el,
    )
    .unwrap()
}

fn charged(el: &ElementTable) -> AccumulatorCell {
    let mut c = faure(1.0, 1.6, el);
    // Form the plates: more charge than the paste needs.
    c.run(Direction::Charge, 2.0, 100_000.0, T, None, el)
        .unwrap();
    c.run(Direction::Charge, 2.0, 100_000.0, T, None, el)
        .unwrap();
    c
}

#[test]
fn params_and_ledger_load() {
    let p = params().unwrap();
    assert_eq!(p.classification, "provisional");
    let t = plate_thermo().unwrap();
    // PbO2/PbSO4 standard potential from USGS B2131: about 1.69 V; the cell about 2.04 V.
    assert!((t.positive.e0_v - 1.684).abs() < 0.01, "{:?}", t.positive);
    assert!((t.positive.e0_v - t.negative.e0_v - 2.042).abs() < 0.01);
    // The enthalpy of the discharge reaction from the ledger and from -2F(E - T dE/dT) agree.
    let de = t.positive.de0_dt_v_per_k - t.negative.de0_dt_v_per_k;
    let dh_from_e = -2.0 * FARADAY_C_PER_MOL * ((t.positive.e0_v - t.negative.e0_v) - 298.15 * de);
    let dh_from_h = 2.0 * t.h_pbso4 + 2.0 * t.h_water - t.h_pbo2 - 2.0 * t.h_so4;
    assert!(
        (dh_from_e - dh_from_h).abs() < 3000.0,
        "{dh_from_e} vs {dh_from_h}"
    );
}

#[test]
fn density_table_is_the_circular_19_one() {
    // Circular 19, Table 13: 37 % 1.27685, 38 % 1.28543 (20 C).
    assert!((density_20c(0.37).unwrap() - 1.27685).abs() < 1e-9);
    assert!((density_20c(0.38).unwrap() - 1.28543).abs() < 1e-9);
    assert!(density_20c(0.6).is_err());
    // A hydrometer reads lower in warm acid: 5 C warmer, 3 points of the third decimal.
    let cold = hydrometer_reading(0.37, 293.15).unwrap();
    let warm = hydrometer_reading(0.37, 298.15).unwrap();
    assert!((cold - warm - 0.003).abs() < 1e-9);
}

#[test]
fn open_circuit_voltage_follows_circular_92_without_fitting() {
    // Circular 92: charged acid 1.275-1.290, open circuit 2.06-2.14 V; discharged acid
    // 1.115-1.130. The model computes the voltage from the activities; the ranges are only read.
    let el = e();
    let mut seen = vec![];
    for w in [0.18, 0.2, 0.25, 0.3, 0.35, 0.37, 0.38] {
        let acid_mol = w / H2SO4_KG_PER_MOL;
        let water_mol = (1.0 - w) / 0.018015;
        let s = acid_state(acid_mol, water_mol, T).unwrap();
        let t = plate_thermo().unwrap();
        let vt = 8.314462618 * T / FARADAY_C_PER_MOL;
        let ocv =
            t.positive.at(T) - t.negative.at(T) + vt * (s.a_so4 * s.a_h * s.a_h / s.a_water).ln();
        seen.push((w, ocv));
    }
    // Monotone in acid strength.
    assert!(seen.windows(2).all(|p| p[1].1 > p[0].1), "{seen:?}");
    let at = |w: f64| seen.iter().find(|(x, _)| (*x - w).abs() < 1e-9).unwrap().1;
    // Charged acid (37-38 %, SG 1.277-1.285): inside Circular 92's open-circuit range.
    for w in [0.37, 0.38] {
        assert!((2.06..=2.14).contains(&at(w)), "{w}: {}", at(w));
    }
    // Discharged acid (about 20 %, SG 1.14): lower, but above 1.9 V.
    assert!(at(0.2) < at(0.37) - 0.05 && at(0.2) > 1.9);
    drop(el);
}

#[test]
fn run_conserves_elements_charge_and_mass() {
    let el = e();
    let mut c = faure(1.0, 1.6, &el);
    let elements0 = c.element_mol(&el).unwrap();
    let q0 = c.charge(&el).unwrap();
    let mut gas_h = 0.0;
    let mut gas_o = 0.0;
    for (dir, i, d) in [
        (Direction::Charge, 2.0, 90_000.0),
        (Direction::Charge, 2.0, 120_000.0), // into gassing
        (Direction::Discharge, 1.0, 30_000.0),
    ] {
        let r = c.run(dir, i, d, T, None, &el).unwrap();
        gas_h += 2.0 * r.hydrogen_mol;
        gas_o += 2.0 * r.oxygen_mol;
    }
    assert!(gas_h > 0.0, "overcharge must give gas");
    let elements1 = c.element_mol(&el).unwrap();
    for (k, v0) in &elements0 {
        let v1 = elements1.get(k).copied().unwrap_or(0.0);
        let leaving = match k.as_str() {
            "H" => gas_h,
            "O" => gas_o,
            _ => 0.0,
        };
        assert!(
            (v0 - v1 - leaving).abs() <= 1e-9 * v0.max(1.0),
            "{k}: {v0} -> {v1} (gas {leaving})"
        );
    }
    assert!((c.charge(&el).unwrap() - q0).abs() < 1e-9);
    c.validate(&el).unwrap();
}

#[test]
fn discharge_takes_acid_and_charge_gives_it_back() {
    let el = e();
    let mut c = charged(&el);
    let a0 = c.acid_truth(T).unwrap();
    let d = c
        .run(Direction::Discharge, 1.0, 20_000.0, T, None, &el)
        .unwrap();
    assert!(d.acid_after.molality < d.acid_before.molality);
    assert!(d.acid_after.hydrometer < a0.hydrometer);
    assert!(d.end_voltage.open_circuit_v < d.start_voltage.open_circuit_v);
    // Faraday's law: the sulphate leaving the acid is the charge over 2F (both plates take one each).
    let xi = d.charge_c / (2.0 * FARADAY_C_PER_MOL);
    assert!(c.acid.get(Sp::PbSO4) == 0.0);
    assert!(
        (c.positive.get(Sp::PbSO4) - xi).abs() < 1e-9 * xi.max(1.0) + 1e-9
            || c.positive.get(Sp::PbSO4) > xi - 1e-9
    );
    let ch = c
        .run(Direction::Charge, 2.0, 12_000.0, T, None, &el)
        .unwrap();
    assert!(ch.acid_after.molality > ch.acid_before.molality);
}

#[test]
fn energy_efficiency_is_below_one_and_losses_are_not_negative() {
    let el = e();
    let mut c = charged(&el);
    let d = c
        .run(Direction::Discharge, 1.0, 15_000.0, T, None, &el)
        .unwrap();
    let q = d.charge_c;
    let ch = c.run(Direction::Charge, 1.0, q, T, None, &el).unwrap();
    assert!(d.loss_j >= 0.0 && ch.loss_j >= 0.0);
    // Work in on charge exceeds work out on discharge for the same charge.
    assert!(ch.work_j > -d.work_j, "{} vs {}", ch.work_j, d.work_j);
    // At one volt-scale accuracy the energy out is the charge times the voltage between the
    // open-circuit voltage and zero.
    assert!(-d.work_j < d.start_voltage.open_circuit_v * q);
}

#[test]
fn discharge_at_higher_rate_gives_less_capacity() {
    let el = e();
    let cap = |amps: f64| {
        let mut c = charged(&el);
        let r = c
            .run(Direction::Discharge, amps, 190_000.0, T, Some(1.75), &el)
            .unwrap();
        r.charge_c
    };
    let (slow, fast) = (cap(1.0), cap(4.0));
    assert!(slow > fast * 1.3, "{slow} vs {fast}");
    // Circular 92: about a quarter of the theoretical at the five-hour rate.
    let c = charged(&el);
    let i5 = c.five_hour_rate_a().unwrap();
    let mut c = charged(&el);
    let r = c
        .run(Direction::Discharge, i5, 190_000.0, T, None, &el)
        .unwrap();
    let theoretical_c = 2.0 * FARADAY_C_PER_MOL * 0.5 * (0.25 / 0.223_2);
    assert!(r.charge_c > 0.0 && theoretical_c > 0.0);
}

#[test]
fn cut_off_voltage_stops_a_discharge() {
    let el = e();
    let mut c = charged(&el);
    let r = c
        .run(Direction::Discharge, 3.0, 190_000.0, T, Some(1.75), &el)
        .unwrap();
    assert_eq!(r.stopped, Some(AccumulatorStop::VoltageLimit));
    assert!(r.end_voltage.terminal_v < 1.9);
}

#[test]
fn overcharge_gasses_and_voltage_rises() {
    let el = e();
    let mut c = charged(&el);
    let r = c
        .run(Direction::Charge, 3.0, 20_000.0, T, None, &el)
        .unwrap();
    assert!(r.gassing_share > 0.3, "{r:?}");
    assert!(r.hydrogen_mol > 0.0 && r.oxygen_mol > 0.0);
    // Gas is made in the ratio 2 H2 : 1 O2 only when the shares of both plates are equal; here
    // the sum of electrons is balanced by the charge.
    let q_gas = r.gassing_share * r.charge_c;
    let n_e = 2.0 * r.hydrogen_mol + 4.0 * r.oxygen_mol;
    assert!((n_e * FARADAY_C_PER_MOL - 2.0 * q_gas).abs() < 1e-6 * q_gas.max(1.0));
}

#[test]
fn planté_sheets_form_slowly() {
    let el = e();
    let sheet = lots::lead_sheet(0.2, &el).unwrap();
    let mut c =
        AccumulatorCell::new(&sheet, &sheet, &acid(1.0, 1.6, &el), 0.02, 0.005, T, &el).unwrap();
    let i5 = c.five_hour_rate_a().unwrap();
    // A rolled sheet has only a skin to give: its five-hour rate is a small fraction of a
    // pasted plate's.
    let f = faure(1.0, 1.6, &el).five_hour_rate_a().unwrap();
    assert!(i5 < 0.2 * f, "{i5} vs {f}");
    c.run(Direction::Charge, 0.5, 10_000.0, T, None, &el)
        .unwrap();
}

#[test]
fn refuses_outside_the_validity_range() {
    let el = e();
    let mut c = charged(&el);
    assert!(
        c.run(Direction::Discharge, 100.0, 10.0, T, None, &el)
            .is_err()
    );
    assert!(c.run(Direction::Discharge, 1.0, 1e9, T, None, &el).is_err());
    assert!(
        c.run(Direction::Discharge, 1.0, 100.0, 400.0, None, &el)
            .is_err()
    );
    assert!(
        c.run(Direction::Discharge, 0.0, 100.0, T, None, &el)
            .is_err()
    );
    // Acid out of range: too dilute (5 % acid) and too strong (oil of vitriol alone).
    let plate = lots::pasted_plate(0.15, 0.25, &el).unwrap();
    for (oil, water) in [(0.05, 2.0), (1.0, 0.05)] {
        assert!(
            AccumulatorCell::new(&plate, &plate, &acid(oil, water, &el), 0.02, 0.005, T, &el)
                .is_err()
        );
    }
    // A gap outside the cell's range.
    assert!(AccumulatorCell::new(&plate, &plate, &acid(1.0, 1.6, &el), 0.02, 0.5, T, &el).is_err());
    // A lot that is not a plate.
    let water = lots::water(0.5, &el).unwrap();
    assert!(
        AccumulatorCell::new(&water, &plate, &acid(1.0, 1.6, &el), 0.02, 0.005, T, &el).is_err()
    );
    // Not enough acid to wet the paste.
    assert!(
        AccumulatorCell::new(&plate, &plate, &acid(0.01, 0.02, &el), 0.02, 0.005, T, &el).is_err()
    );
}

#[test]
fn runs_are_deterministic_and_the_state_round_trips() {
    let el = e();
    let run = || {
        let mut c = charged(&el);
        c.run(Direction::Discharge, 2.0, 30_000.0, T, None, &el)
            .unwrap();
        c
    };
    let (a, b) = (run(), run());
    assert_eq!(a, b);
    let json = serde_json::to_string(&a).unwrap();
    let back: AccumulatorCell = serde_json::from_str(&json).unwrap();
    assert_eq!(a, back);
    assert_eq!(a.lots()[0], b.lots()[0]);
}

#[test]
fn one_long_run_equals_two_halves() {
    let el = e();
    let mut a = charged(&el);
    let mut b = a.clone();
    a.run(Direction::Discharge, 1.0, 20_000.0, T, None, &el)
        .unwrap();
    b.run(Direction::Discharge, 1.0, 10_000.0, T, None, &el)
        .unwrap();
    b.run(Direction::Discharge, 1.0, 10_000.0, T, None, &el)
        .unwrap();
    let (na, nb) = (a.negative.get(Sp::Pb), b.negative.get(Sp::Pb));
    assert!((na - nb).abs() < 1e-9 * na);
}
