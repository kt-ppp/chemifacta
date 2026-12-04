//! ELEC3b: electrolytic copper refining. Historical numbers (Ulke 1903) are
//! compared as ranges and orders, never fitted.

use chemifacta_core::{
    electro::{
        FARADAY_C_PER_MOL,
        copper_refining::{AnodeGradeName, RefiningCell, Sp, assay, lots, params::params},
    },
    element::ElementTable,
    metallurgy::lot::Lot,
};

const T: f64 = 318.15; // 45 C
const AREA: f64 = 0.01;
const GAP: f64 = 0.04;

fn elements() -> ElementTable {
    ElementTable::builtin().unwrap()
}

fn bath(acid_kg: f64, salt_kg: f64, hcl_kg: Option<f64>, e: &ElementTable) -> Lot {
    let mut parts = vec![
        lots::water(4.0, e).unwrap(),
        lots::chalcanthite(salt_kg, e).unwrap(),
    ];
    if acid_kg > 0.0 {
        parts.push(lots::oil_of_vitriol(acid_kg, e).unwrap());
    }
    if let Some(h) = hcl_kg {
        parts.push(lots::hydrochloric_acid(h, e).unwrap());
    }
    lots::prepare_bath(&parts, e).unwrap()
}

fn cell(grade: AnodeGradeName, b: &Lot, e: &ElementTable) -> RefiningCell {
    RefiningCell::new(
        &lots::crude_anode(grade, 0.2, e).unwrap(),
        &lots::starter_sheet(0.02, e).unwrap(),
        b,
        AREA,
        GAP,
        T,
        e,
    )
    .unwrap()
}

const DAY: f64 = 86_400.0;

#[test]
fn ledger_and_params_load() {
    let p = params().unwrap();
    assert_eq!(p.classification, "provisional");
    assert!(
        p.validity.minimum_current_density_a_per_m2 < p.validity.maximum_current_density_a_per_m2
    );
}

#[test]
fn run_conserves_elements_and_charge() {
    let e = elements();
    let b = bath(0.2, 0.6, None, &e);
    let mut c = cell(AnodeGradeName::Blister, &b, &e);
    let before = c.element_mol(&e).unwrap();
    let q0 = c.charge(&e).unwrap();
    let r = c.run(1.5, 2.0 * DAY, T, &e).unwrap();
    assert!(r.charge_c > 0.0);
    let after = c.element_mol(&e).unwrap();
    for (k, v) in &before {
        if k == "H" || k == "O" {
            continue; // hydrogen gas leaves, oxygen enters from the air
        }
        let a = after.get(k).copied().unwrap_or(0.0);
        assert!(
            (a - v).abs() <= 1e-9 * v.abs().max(1e-12),
            "{k}: {v} vs {a}"
        );
    }
    assert!((c.charge(&e).unwrap() - q0).abs() < 1e-9);
    c.validate(&e).unwrap();
}

#[test]
fn faraday_law_and_current_efficiency() {
    let e = elements();
    let b = bath(0.2, 0.6, None, &e);
    let mut c = cell(AnodeGradeName::FireRefined, &b, &e);
    let r = c.run(1.5, 2.0 * DAY, T, &e).unwrap();
    // Copper on the cathode is the Faraday amount times the copper share.
    let cu = 0.0635456;
    let expected = r.cathode_copper_efficiency * r.charge_c / FARADAY_C_PER_MOL / 2.0 * cu;
    let got = c.cathode.get(Sp::Cu) * cu - 0.02;
    assert!(
        (got - expected).abs() < 2e-3 * expected,
        "{got} vs {expected}"
    );
    // A clean acid bath puts nearly all the current into copper (Ulke: ~95 % in practice).
    assert!(
        r.cathode_copper_efficiency > 0.95,
        "{}",
        r.cathode_copper_efficiency
    );
    assert!(r.cathode_copper_efficiency <= 1.0 + 1e-12);
}

#[test]
fn cell_voltage_parts_add_up_and_follow_current_and_gap() {
    let e = elements();
    let b = bath(0.2, 0.6, None, &e);
    let c = cell(AnodeGradeName::FireRefined, &b, &e);
    let v = c.voltage_now(1.5, T, &e).unwrap();
    // The parts add up to the terminal voltage.
    let sum = v.reversible_v
        + v.anode_overpotential_v
        + v.cathode_overpotential_v
        + v.bath_ohmic_v
        + v.contact_and_film_v;
    assert!((sum - v.terminal_v).abs() < 1e-12, "{v:?}");
    assert!(v.terminal_v > 0.0 && v.bath_ohmic_v > 0.0);
    // The voltage rises with the current.
    let v2 = c.voltage_now(3.0, T, &e).unwrap();
    assert!(v2.terminal_v > v.terminal_v);
    // The bath's share is proportional to the gap and the current.
    let wide = RefiningCell::new(
        &lots::crude_anode(AnodeGradeName::FireRefined, 0.2, &e).unwrap(),
        &lots::starter_sheet(0.02, &e).unwrap(),
        &b,
        AREA,
        2.0 * GAP,
        T,
        &e,
    )
    .unwrap();
    let vw = wide.voltage_now(1.5, T, &e).unwrap();
    assert!((vw.bath_ohmic_v / v.bath_ohmic_v - 2.0).abs() < 1e-9);
    assert!((v2.bath_ohmic_v / v.bath_ohmic_v - 2.0).abs() < 1e-9);
    // A warmer bath conducts better.
    let hot = c.voltage_now(1.5, 333.15, &e).unwrap();
    assert!(hot.bath_ohmic_v < v.bath_ohmic_v);
}

#[test]
fn slime_film_adds_resistance_as_the_anode_dissolves() {
    let e = elements();
    let b = bath(0.2, 0.6, None, &e);
    let mut c = cell(AnodeGradeName::Blister, &b, &e);
    let v0 = c.voltage_now(1.5, T, &e).unwrap();
    c.run(1.5, 3.0 * DAY, T, &e).unwrap();
    let v1 = c.voltage_now(1.5, T, &e).unwrap();
    assert!(v1.contact_and_film_v > v0.contact_and_film_v);
}

#[test]
fn silver_and_gold_stay_in_the_slime() {
    let e = elements();
    let b = bath(0.2, 0.6, Some(0.02), &e);
    let mut c = cell(AnodeGradeName::Blister, &b, &e);
    let r = c.run(1.5, 2.0 * DAY, T, &e).unwrap();
    assert!(r.slime_kg > 0.0);
    let slime = assay::solid_assay(&c.slime, &e).unwrap();
    let cathode = assay::solid_assay(&c.cathode, &e).unwrap();
    assert!(slime.silver > 0.05, "{}", slime.silver);
    assert!(slime.gold > 0.0);
    assert!(cathode.silver < 5e-4, "{}", cathode.silver);
    assert!(cathode.copper > 0.999 - 2e-3);
}

#[test]
fn neutral_bath_without_chloride_throws_silver_and_arsenic_on_the_cathode() {
    let e = elements();
    let good = bath(0.2, 0.6, Some(0.02), &e);
    let bad = bath(0.0, 0.6, None, &e); // neutral, no chloride
    let mut c1 = cell(AnodeGradeName::Blister, &good, &e);
    let mut c2 = cell(AnodeGradeName::Blister, &bad, &e);
    c1.run(1.5, 2.0 * DAY, T, &e).unwrap();
    c2.run(1.5, 2.0 * DAY, T, &e).unwrap();
    let a1 = assay::solid_assay(&c1.cathode, &e).unwrap();
    let a2 = assay::solid_assay(&c2.cathode, &e).unwrap();
    assert!(
        a2.silver > 3.0 * a1.silver,
        "{} vs {}",
        a2.silver,
        a1.silver
    );
    assert!(a2.copper < a1.copper);
    assert!(c2.was_nearly_neutral && !c1.was_nearly_neutral);
}

#[test]
fn nickel_stays_in_the_bath() {
    let e = elements();
    let b = bath(0.2, 0.6, None, &e);
    let mut c = cell(AnodeGradeName::Nickeliferous, &b, &e);
    c.run(1.5, 2.0 * DAY, T, &e).unwrap();
    let conc = c.bath_concentrations(T, &e).unwrap();
    assert!(conc.nickel_g_per_l > 0.5, "{}", conc.nickel_g_per_l);
    let cathode = assay::solid_assay(&c.cathode, &e).unwrap();
    assert!(cathode.nickel < 1e-6);
}

#[test]
fn bath_short_of_copper_codeposits_iron_and_arsenic() {
    let e = elements();
    let rich = bath(0.2, 0.6, Some(0.02), &e);
    let poor = bath(0.2, 0.02, Some(0.02), &e);
    let mut c1 = cell(AnodeGradeName::Blister, &rich, &e);
    let mut c2 = cell(AnodeGradeName::Blister, &poor, &e);
    c1.run(1.5, 2.0 * DAY, T, &e).unwrap();
    c2.run(1.5, 2.0 * DAY, T, &e).unwrap();
    assert!(c2.was_short_of_copper);
    assert!(!c1.was_short_of_copper);
    let a1 = assay::solid_assay(&c1.cathode, &e).unwrap();
    let a2 = assay::solid_assay(&c2.cathode, &e).unwrap();
    assert!(a2.arsenic + a2.iron > a1.arsenic + a1.iron);
}

#[test]
fn anode_is_consumed_and_the_run_stops() {
    let e = elements();
    let b = bath(0.2, 0.6, None, &e);
    let mut c = cell(AnodeGradeName::FireRefined, &b, &e);
    let r = c.run(5.0, 6.0 * DAY, T, &e).unwrap();
    assert!(r.stopped.is_some());
    assert!(c.anode.get(Sp::Cu) < 1e-9);
}

#[test]
fn run_is_deterministic_and_round_trips_through_json() {
    let e = elements();
    let b = bath(0.2, 0.6, None, &e);
    let mut c1 = cell(AnodeGradeName::Blister, &b, &e);
    let mut c2 = cell(AnodeGradeName::Blister, &b, &e);
    let r1 = c1.run(1.5, DAY, T, &e).unwrap();
    let r2 = c2.run(1.5, DAY, T, &e).unwrap();
    assert_eq!(r1, r2);
    assert_eq!(c1, c2);
    let json = serde_json::to_string(&c1).unwrap();
    let back: RefiningCell = serde_json::from_str(&json).unwrap();
    assert_eq!(back, c1);
    let mut c3 = back;
    let mut c4 = c1.clone();
    assert_eq!(
        c3.run(1.5, DAY, T, &e).unwrap(),
        c4.run(1.5, DAY, T, &e).unwrap()
    );
}

#[test]
fn out_of_range_inputs_are_refused() {
    let e = elements();
    let b = bath(0.2, 0.6, None, &e);
    let mut c = cell(AnodeGradeName::Blister, &b, &e);
    let before = c.clone();
    assert!(c.run(6.0, DAY, T, &e).is_err()); // 600 A/m2
    assert!(c.run(0.1, DAY, T, &e).is_err()); // 10 A/m2
    assert!(c.run(1.5, DAY, 380.0, &e).is_err());
    assert!(c.run(1.5, 30.0 * DAY, T, &e).is_err());
    assert_eq!(c, before);
}

#[test]
fn heat_is_work_minus_enthalpy_change() {
    let e = elements();
    let b = bath(0.2, 0.6, None, &e);
    let mut c = cell(AnodeGradeName::FireRefined, &b, &e);
    let r = c.run(1.5, DAY, T, &e).unwrap();
    assert!(r.work_j > 0.0);
    assert!((r.heat_j - (r.work_j - r.enthalpy_change_j)).abs() < 1e-9 * r.work_j.abs().max(1.0));
}

/// ELEC3d: the bath's voltage at the conditions of the historical works, as a record and
/// a range, never a fit. The Ulke refinery of pp.83-86 ran about 10 A/ft2 (108 A/m2) with
/// a 1.25 in (3.2 cm) gap and 0.3-0.4 V a tank; the Pembrey tank 0.3 V at 10 A/ft2.
/// The model's bath conductivity (about 12 S/m) is below the 25 S/m a 0.3 V tank with 3.2 cm
/// of bath would imply; the ohmic part is three quarters of the model's 0.38 V [unverified].
#[test]
fn the_bath_voltage_at_the_historical_works_is_recorded_not_fitted() {
    let e = elements();
    let b = bath(0.2, 0.6, None, &e);
    let c = RefiningCell::new(
        &lots::crude_anode(AnodeGradeName::FireRefined, 0.2, &e).unwrap(),
        &lots::starter_sheet(0.02, &e).unwrap(),
        &b,
        AREA,
        0.032,
        T,
        &e,
    )
    .unwrap();
    let v = c.voltage_now(108.0 * AREA, T, &e).unwrap();
    eprintln!("ELEC3D_VOLTAGE {v:?}");
    // The kinetic part comes from the exchange current of the refining bath (68.2 A/m2): the
    // two electrodes' overpotentials are far below the former 0.11 V each.
    assert!(v.anode_overpotential_v < 0.06, "{v:?}");
    assert!(v.cathode_overpotential_v < 0.06, "{v:?}");
    // The total is inside the range between the historical tank and the old default (0.74 V).
    assert!(v.terminal_v > 0.3 && v.terminal_v < 0.74, "{v:?}");
    assert!((v.bath_conductivity_s_per_m - 12.0).abs() < 3.0, "{v:?}");
    // At the conditions the 0.74 V of ELEC3b was recorded at (150 A/m2, 4 cm) the voltage is
    // lower with the refining bath's exchange current.
    let old = RefiningCell::new(
        &lots::crude_anode(AnodeGradeName::FireRefined, 0.2, &e).unwrap(),
        &lots::starter_sheet(0.02, &e).unwrap(),
        &b,
        AREA,
        0.04,
        T,
        &e,
    )
    .unwrap()
    .voltage_now(150.0 * AREA, T, &e)
    .unwrap();
    eprintln!("ELEC3D_VOLTAGE_OLD_CONDITIONS {old:?}");
    assert!(
        old.terminal_v < 0.74 && old.terminal_v > v.terminal_v,
        "{old:?}"
    );
    // The same works with the bath of Ulke's "nearly normal" composition (5-6 % free acid and
    // 15-20 % bluestone, p.27) in place of the bench's thinner one (3.9 % and 12.5 %): recorded.
    let normal = bath(0.30, 0.87, None, &e);
    let n = RefiningCell::new(
        &lots::crude_anode(AnodeGradeName::FireRefined, 0.2, &e).unwrap(),
        &lots::starter_sheet(0.02, &e).unwrap(),
        &normal,
        AREA,
        0.032,
        T,
        &e,
    )
    .unwrap()
    .voltage_now(108.0 * AREA, T, &e)
    .unwrap();
    eprintln!("ELEC3D_VOLTAGE_NORMAL_BATH {n:?}");
    assert!(
        n.bath_conductivity_s_per_m > 0.0 && n.terminal_v > 0.0,
        "{n:?}"
    );
}
