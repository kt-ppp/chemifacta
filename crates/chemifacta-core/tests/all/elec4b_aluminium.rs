//! ELEC4b: the aluminium cell. Historical numbers are compared as ranges, never fitted.

use chemifacta_core::{
    electro::{
        FARADAY_C_PER_MOL,
        aluminium::{
            SmelterCell, SmelterStop,
            bath::{Composition, conductivity_s_per_m, liquidus_k},
            cell::assay_bath,
            lots,
            params::params,
            thermo::{reaction_gibbs, reversible_voltage, thermoneutral_voltage},
        },
    },
    element::ElementTable,
    metallurgy::lot::Lot,
};

fn e() -> ElementTable {
    ElementTable::builtin().unwrap()
}

fn bath(cry: f64, alf3: f64, caf2: f64, al2o3: f64, el: &ElementTable) -> Lot {
    let mut parts = vec![lots::cryolite_powder(cry, el).unwrap()];
    if alf3 > 0.0 {
        parts.push(lots::aluminium_fluoride_powder(alf3, el).unwrap());
    }
    if caf2 > 0.0 {
        parts.push(lots::fluorspar_powder(caf2, el).unwrap());
    }
    if al2o3 > 0.0 {
        parts.push(lots::alumina_powder(al2o3, el).unwrap());
    }
    lots::prepare_bath(&parts, el).unwrap()
}

fn cell_of(alumina_kg: f64, el: &ElementTable) -> SmelterCell {
    SmelterCell::new(
        &bath(5.0, 0.62, 0.35, alumina_kg, el),
        &lots::carbon_anode(2.0, el).unwrap(),
        0.025,
        el,
    )
    .unwrap()
}

/// CR about 2.3, 5.6 wt% CaF2, 4 wt% alumina, held at `k` by the furnace.
fn hot_cell(k: f64, el: &ElementTable) -> SmelterCell {
    let mut c = cell_of(0.25, el);
    c.heat_to(k, el).unwrap();
    c
}

fn totals(c: &SmelterCell, el: &ElementTable) -> std::collections::BTreeMap<String, f64> {
    c.element_mol(el).unwrap()
}

#[test]
fn params_thermo_and_ledger_agree_with_the_overview_figures() {
    let p = params().unwrap();
    assert_eq!(p.classification, "provisional");
    // Reversible voltage with CO2 at about 960 C against saturated alumina: the overviews say
    // 1.19 V; the thermodynamic tables give it to a few millivolts.
    let v = reversible_voltage(1233.15, 1.0, 1.0).unwrap();
    assert!((v - 1.19).abs() < 0.03, "{v}");
    // The thermoneutral voltage (heat of the reaction supplied by the current): about 1.9 V.
    let n = thermoneutral_voltage(1233.15).unwrap();
    assert!((n - 1.90).abs() < 0.05, "{n}");
    // The reaction needs energy: a positive Gibbs energy at the cell temperature.
    assert!(reaction_gibbs(1233.15).unwrap() > 0.0);
    // Lower alumina activity raises the decomposition voltage.
    assert!(reversible_voltage(1233.15, 0.3, 1.0).unwrap() > v);
    // The voltage falls with the temperature of the cell (entropy of the products).
    assert!(reversible_voltage(1300.0, 1.0, 1.0).unwrap() < v);
    // Refusals.
    assert!(reversible_voltage(1233.15, 0.0, 1.0).is_err());
    assert!(reversible_voltage(1233.15, 1.5, 1.0).is_err());
    assert!(reversible_voltage(1233.15, 1.0, 0.0).is_err());
}

fn comp(cr: f64, al: f64, ca: f64) -> Composition {
    Composition {
        cryolite_ratio: cr,
        alumina_wt: al,
        calcium_fluoride_wt: ca,
        undissolved_alumina_kg: 0.0,
        mass_kg: 1.0,
    }
}

#[test]
fn conductivity_reproduces_the_nine_rows_of_the_source_table_and_refuses_outside_it() {
    // Arkhipov & Tkacheva (2021), Table 1, kappa at 1293 K in S/cm (CR, Al2O3, CaF2).
    for (cr, al, ca, kappa) in [
        (3.0, 0.0, 0.0, 2.8351),
        (2.5, 0.0, 0.0, 2.5992),
        (2.3, 0.0, 0.0, 2.5045),
        (2.1, 0.0, 0.0, 2.4111),
        (2.1, 2.0, 0.0, 2.3518),
        (2.1, 4.0, 0.0, 2.2925),
        (2.1, 6.0, 0.0, 2.2324),
        (2.1, 2.0, 5.0, 2.1326),
        (2.1, 2.0, 8.0, 2.0022),
    ] {
        let got = conductivity_s_per_m(&comp(cr, al, ca), 1293.0).unwrap() / 100.0;
        assert!((got - kappa).abs() < 0.01 * kappa, "{cr} {al} {ca}: {got}");
    }
    // Conductivity rises with the temperature, falls with alumina and fluorspar.
    let base = conductivity_s_per_m(&comp(2.3, 3.0, 5.0), 1250.0).unwrap();
    assert!(conductivity_s_per_m(&comp(2.3, 3.0, 5.0), 1300.0).unwrap() > base);
    assert!(conductivity_s_per_m(&comp(2.3, 5.0, 5.0), 1250.0).unwrap() < base);
    assert!(conductivity_s_per_m(&comp(2.3, 3.0, 7.0), 1250.0).unwrap() < base);
    // Outside the measured range: refused, not extrapolated.
    assert!(conductivity_s_per_m(&comp(2.3, 3.0, 5.0), 1190.0).is_err());
    assert!(conductivity_s_per_m(&comp(2.3, 3.0, 5.0), 1340.0).is_err());
    assert!(conductivity_s_per_m(&comp(1.9, 3.0, 5.0), 1250.0).is_err());
    assert!(conductivity_s_per_m(&comp(3.2, 3.0, 5.0), 1250.0).is_err());
    assert!(conductivity_s_per_m(&comp(2.3, 3.0, 9.0), 1250.0).is_err());
    assert!(conductivity_s_per_m(&comp(2.3, 9.0, 5.0), 1250.0).is_err());
}

#[test]
fn liquidus_follows_the_table_and_alumina_lowers_it() {
    for (cr, t) in [(2.1, 1244.0), (2.3, 1258.0), (2.5, 1277.0), (3.0, 1281.0)] {
        assert!((liquidus_k(&comp(cr, 0.0, 0.0)).unwrap() - t).abs() < 1e-9);
    }
    assert!((liquidus_k(&comp(2.1, 2.0, 0.0)).unwrap() - 1222.0).abs() < 1e-9);
    assert!((liquidus_k(&comp(2.1, 4.0, 0.0)).unwrap() - 1210.0).abs() < 1e-9);
    assert!((liquidus_k(&comp(2.1, 6.0, 0.0)).unwrap() - 1200.0).abs() < 1e-9);
    assert!(liquidus_k(&comp(2.3, 3.0, 0.0)).unwrap() < liquidus_k(&comp(2.3, 1.0, 0.0)).unwrap());
}

#[test]
fn bath_mixing_checks_range_and_keeps_elements() {
    let el = e();
    let ok = bath(5.0, 0.62, 0.35, 0.25, &el);
    let a = assay_bath(&ok, &el).unwrap();
    assert!((a.cryolite_ratio - 2.29).abs() < 0.01, "{a:?}");
    assert!(a.alumina_fraction > 0.03 && a.alumina_fraction < 0.05);
    // Too much aluminium fluoride: the ratio is below the data.
    let low = [
        lots::cryolite_powder(1.0, &el).unwrap(),
        lots::aluminium_fluoride_powder(1.0, &el).unwrap(),
    ];
    assert!(lots::prepare_bath(&low, &el).is_err());
    // More than 8 wt% fluorspar.
    let spar = [
        lots::cryolite_powder(1.0, &el).unwrap(),
        lots::fluorspar_powder(0.3, &el).unwrap(),
    ];
    assert!(lots::prepare_bath(&spar, &el).is_err());
    // A carbon lot is not a bath ingredient; an empty list and non-positive masses fail.
    let carbon = [
        lots::cryolite_powder(1.0, &el).unwrap(),
        lots::carbon_anode(0.5, &el).unwrap(),
    ];
    assert!(lots::prepare_bath(&carbon, &el).is_err());
    assert!(lots::prepare_bath(&[], &el).is_err());
    assert!(lots::cryolite_powder(-1.0, &el).is_err());
    assert!(lots::alumina_powder(f64::NAN, &el).is_err());
}

#[test]
fn a_cell_refuses_what_is_outside_its_range() {
    let el = e();
    let b = bath(5.0, 0.62, 0.35, 0.25, &el);
    let anode = lots::carbon_anode(2.0, &el).unwrap();
    for gap in [0.0, 0.005, 0.1, f64::NAN] {
        assert!(SmelterCell::new(&b, &anode, gap, &el).is_err(), "{gap}");
    }
    let small = lots::carbon_anode(0.05, &el).unwrap();
    assert!(SmelterCell::new(&b, &small, 0.025, &el).is_err());
    // Anode and bath may not be swapped.
    assert!(SmelterCell::new(&anode, &b, 0.025, &el).is_err());
    let mut c = cell_of(0.25, &el);
    assert!(c.heat_to(200.0, &el).is_err());
    assert!(c.heat_to(1400.0, &el).is_err());
    assert!(c.heat_to(f64::NAN, &el).is_err());
    c.heat_to(1240.0, &el).unwrap();
    assert!(c.heat_to(1240.0, &el).is_err(), "already there");
    for (i, d, f) in [
        (-1.0, 100.0, 0.0),
        (500.0, 100.0, 0.0),
        (f64::NAN, 100.0, 0.0),
        (10.0, 0.0, 0.0),
        (10.0, 1.0e9, 0.0),
        (10.0, 100.0, -1.0),
        (10.0, 100.0, 1.0e6),
        // 4000 A/m2 per... above the density limit of the anode face.
        (390.0, 100.0, 0.0),
    ] {
        assert!(c.clone().run(i, d, f, &el).is_err(), "{i} {d} {f}");
    }
    // A cold bath is not molten: no current.
    let mut cold = cell_of(0.25, &el);
    assert!(cold.run(20.0, 100.0, 0.0, &el).is_err());
}

#[test]
fn a_run_keeps_elements_charge_faraday_and_energy() {
    let el = e();
    let mut c = hot_cell(1240.0, &el);
    let before = totals(&c, &el);
    assert!(c.charge(&el).unwrap().abs() < 1e-9);
    let r = c.run(40.0, 1800.0, 900.0, &el).unwrap();
    assert_eq!(r.stopped, None);
    let after = totals(&c, &el);
    // Elements: what the cell lost is exactly the gas and the fume.
    let gone = |sym: &str| match sym {
        "C" => r.carbon_dioxide_mol + r.carbon_monoxide_mol,
        "O" => 2.0 * r.carbon_dioxide_mol + r.carbon_monoxide_mol,
        "Na" | "Al" => r.fume_mol,
        "F" => 4.0 * r.fume_mol,
        _ => 0.0,
    };
    for (k, v0) in &before {
        let v1 = after.get(k).copied().unwrap_or(0.0);
        assert!(
            (v0 - v1 - gone(k)).abs() <= 1e-9 * v0.abs().max(1e-6),
            "{k}: {v0} {v1} {}",
            gone(k)
        );
    }
    assert!(c.charge(&el).unwrap().abs() < 1e-9);
    // Faraday: every electron made metal (net or burnt again).
    let f = FARADAY_C_PER_MOL;
    assert!(
        (3.0 * (r.aluminium_mol + r.reoxidised_mol) * f - r.charge_c).abs() < 1e-6 * r.charge_c
    );
    assert!((r.charge_c - 40.0 * r.run_s).abs() < 1e-6);
    // Carbon: a quarter mol per mol of electrons; CO2 + CO carry all of it.
    assert!((r.carbon_mol - r.charge_c / f / 4.0).abs() < 1e-9 * r.carbon_mol);
    assert!(((r.carbon_dioxide_mol + r.carbon_monoxide_mol) - r.carbon_mol).abs() < 1e-12);
    // Energy: work and furnace heat in = loss + enthalpy change + what left as gas.
    assert!(
        r.energy_residual_j.abs() < 1e-6 * r.work_j,
        "{}",
        r.energy_residual_j
    );
    // Specific energy and efficiency follow each other: 2.98 kAh per kg of metal.
    let kwh = r.specific_energy_kwh_per_kg.unwrap();
    let mean_v = r.work_j / r.charge_c;
    assert!(
        (kwh - mean_v * 2.9798 / r.current_efficiency).abs() < 0.01 * kwh,
        "{kwh}"
    );
    // Carbon per kg of metal: 0.334 (all CO2) to 0.667 (all CO).
    let kg_c = r.carbon_mol * 0.012011;
    let kg_al = r.aluminium_mol * 0.026982;
    assert!(
        kg_c / kg_al > 0.334 && kg_c / kg_al < 0.667,
        "{}",
        kg_c / kg_al
    );
    // The fume is 2 kg per 100 kg of metal.
    let kg_fume = r.fume_mol * (0.041988 + 0.083977);
    assert!((kg_fume / kg_al - 0.02).abs() < 1e-3, "{}", kg_fume / kg_al);
}

#[test]
fn the_voltage_has_its_parts_and_they_add_up() {
    let el = e();
    let c = hot_cell(1240.0, &el);
    let v = c.voltage_at(40.0, 1240.0, &el).unwrap();
    let sum = v.reversible_v
        + v.anode_overpotential_v
        + v.cathode_overpotential_v
        + v.bubble_v
        + v.bath_ohmic_v
        + v.external_v
        + v.anode_effect_v;
    assert!((sum - v.terminal_v).abs() < 1e-12);
    assert!((v.bath_ohmic_v - 40.0 * v.bath_resistance_ohm).abs() < 1e-12);
    assert!(v.terminal_v > v.reversible_v);
    // The voltage rises with the current and with the gap.
    let v2 = c.voltage_at(80.0, 1240.0, &el).unwrap();
    assert!(v2.terminal_v > v.terminal_v);
    let wide = SmelterCell::new(
        &bath(5.0, 0.62, 0.35, 0.25, &el),
        &lots::carbon_anode(2.0, &el).unwrap(),
        0.05,
        &el,
    )
    .unwrap();
    assert!(wide.voltage_at(40.0, 1240.0, &el).unwrap().terminal_v > v.terminal_v);
    // No current: only the reversible part.
    let v0 = c.voltage_at(0.0, 1240.0, &el).unwrap();
    assert!((v0.terminal_v - v0.reversible_v).abs() < 1e-12);
}

#[test]
fn runs_are_deterministic_and_the_cell_round_trips_through_json() {
    let el = e();
    let mut a = hot_cell(1240.0, &el);
    let mut b = hot_cell(1240.0, &el);
    let ra = a.run(40.0, 900.0, 900.0, &el).unwrap();
    let rb = b.run(40.0, 900.0, 900.0, &el).unwrap();
    assert_eq!(ra, rb);
    assert_eq!(a, b);
    let json = serde_json::to_string(&a).unwrap();
    let back: SmelterCell = serde_json::from_str(&json).unwrap();
    assert_eq!(back, a);
    // Two runs of half the time equal one run of the whole time to a small error (the substeps
    // differ in length, the state is carried over).
    let mut c = hot_cell(1240.0, &el);
    let r1 = c.run(40.0, 450.0, 900.0, &el).unwrap();
    let r2 = c.run(40.0, 450.0, 900.0, &el).unwrap();
    assert!(
        (r1.aluminium_mol + r2.aluminium_mol - ra.aluminium_mol).abs() < 2e-3 * ra.aluminium_mol
    );
    assert!((c.temperature_k - a.temperature_k).abs() < 0.2);
}

#[test]
fn current_efficiency_rises_with_the_current_and_falls_with_the_temperature() {
    let el = e();
    let eff = |i: f64, k: f64| {
        let mut c = hot_cell(k, &el);
        c.run(i, 300.0, 900.0, &el).unwrap().current_efficiency
    };
    // The same loss rate spread over more metal.
    assert!(eff(80.0, 1240.0) > eff(40.0, 1240.0));
    assert!(eff(40.0, 1240.0) > eff(20.0, 1240.0));
    // A hotter bath dissolves more metal.
    assert!(eff(40.0, 1240.0) > eff(40.0, 1320.0));
    // Inside the historical range reported for small cells.
    let e40 = eff(40.0, 1240.0);
    assert!(e40 > 0.7 && e40 < 0.97, "{e40}");
}

#[test]
fn the_cell_cools_and_heats_with_the_energy_it_is_given() {
    let el = e();
    let mut c = hot_cell(1300.0, &el);
    // Standing without furnace or current: the cell cools.
    let r = c.run(0.0, 3600.0, 0.0, &el).unwrap();
    assert!(r.end_k < r.start_k);
    assert!(r.energy_residual_j.abs() < 1e-3, "{}", r.energy_residual_j);
    assert_eq!(r.work_j, 0.0);
    assert_eq!(r.aluminium_mol, 0.0);
    // A furnace above the loss warms it.
    let mut w = hot_cell(1240.0, &el);
    let r = w.run(0.0, 600.0, 3000.0, &el).unwrap();
    assert!(r.end_k > r.start_k);
    assert!(r.energy_residual_j.abs() < 1e-3);
    // Heating from room: the furnace gives more than the contents take (the walls take the rest).
    let mut h = cell_of(0.25, &el);
    let rep = h.heat_to(1250.0, &el).unwrap();
    assert!(rep.reached);
    assert!(rep.furnace_j > rep.enthalpy_change_j);
    assert!(
        rep.energy_residual_j.abs() < 1e-3,
        "{}",
        rep.energy_residual_j
    );
    assert!((h.temperature_k - 1250.0).abs() < 1e-9);
    // Elements stay.
    assert!(totals(&h, &el).get("F").copied().unwrap() > 0.0);
}

#[test]
fn a_run_stops_when_the_bath_freezes_or_overheats() {
    let el = e();
    // Not enough furnace: the cell loses more than it is given and falls to its liquidus.
    let mut c = hot_cell(1240.0, &el);
    let r = c.run(40.0, 20000.0, 0.0, &el).unwrap();
    assert_eq!(r.stopped, Some(SmelterStop::Frozen));
    assert!(r.run_s < 20000.0);
    // Cold again: another run is refused at once and nothing changes.
    let snapshot = c.clone();
    assert!(c.run(40.0, 100.0, 0.0, &el).is_err());
    assert_eq!(c, snapshot);
    // Overheating: the furnace warms an idle cell beyond the data, then no current is allowed.
    let mut h = hot_cell(1330.0, &el);
    h.run(0.0, 600.0, 3000.0, &el).unwrap();
    assert!(h.temperature_k > 1336.0);
    assert!(h.run(10.0, 100.0, 0.0, &el).is_err());
}

#[test]
fn an_anode_effect_ends_the_run_and_feeding_alumina_cures_it() {
    let el = e();
    // 1.5 wt% alumina: the run uses it up.
    let mut c = SmelterCell::new(
        &bath(5.0, 0.62, 0.35, 0.095, &el),
        &lots::carbon_anode(2.0, &el).unwrap(),
        0.025,
        &el,
    )
    .unwrap();
    c.heat_to(1260.0, &el).unwrap();
    let r = c.run(60.0, 20000.0, 900.0, &el).unwrap();
    assert_eq!(r.stopped, Some(SmelterStop::AnodeEffect));
    assert!(r.bath_after.composition.alumina_wt < 1.0 + 0.2);
    let jump = r.end_voltage.unwrap().anode_effect_v;
    assert!(jump > 1.0, "{jump}");
    // Now no more run without feeding.
    assert!(c.run(60.0, 100.0, 900.0, &el).is_err());
    // Feeding alumina (at room temperature: the cell cools by it) brings it back.
    let t_before = c.temperature_k;
    c.feed(&lots::alumina_powder(0.2, &el).unwrap(), &el)
        .unwrap();
    assert!(c.temperature_k < t_before);
    let r = c.run(40.0, 600.0, 900.0, &el).unwrap();
    assert_eq!(r.stopped, None);
    assert_eq!(r.end_voltage.unwrap().anode_effect_v, 0.0);
    // Feeding something that takes the bath out of the data's range is refused.
    let before = c.clone();
    assert!(
        c.feed(&lots::aluminium_fluoride_powder(5.0, &el).unwrap(), &el)
            .is_err()
    );
    assert_eq!(c, before);
}

#[test]
fn feeding_tapping_and_sampling_keep_elements() {
    let el = e();
    let mut c = hot_cell(1240.0, &el);
    c.run(40.0, 1800.0, 900.0, &el).unwrap();
    let before = totals(&c, &el);
    // A sample is a proportional part of the bath, cooled.
    let sample = c.sample_bath(0.2, &el).unwrap();
    let a = assay_bath(&sample, &el).unwrap();
    let truth = c.bath_truth(&el).unwrap().composition;
    assert!((a.cryolite_ratio - truth.cryolite_ratio).abs() < 1e-9);
    let after = totals(&c, &el);
    let s = sample.element_mol(&el).unwrap();
    for (k, v0) in &before {
        let v1 = after.get(k).copied().unwrap_or(0.0) + s.get(k).copied().unwrap_or(0.0);
        assert!((v0 - v1).abs() <= 1e-9 * v0.abs().max(1e-6), "{k}");
    }
    assert!(c.sample_bath(0.0, &el).is_err());
    assert!(c.sample_bath(100.0, &el).is_err());
    // Tapping gives the metal and leaves none.
    let metal = c.tap_metal().unwrap();
    let kg = metal.mass_kg(&el).unwrap();
    assert!(kg > 0.0);
    assert_eq!(c.metal_mol, 0.0);
    assert!(c.tap_metal().is_err());
    // The assay of something that is not a bath is refused.
    assert!(assay_bath(&metal, &el).is_err());
}

#[test]
fn the_fume_raises_the_cryolite_ratio_slowly() {
    let el = e();
    let mut c = hot_cell(1240.0, &el);
    let r0 = c.bath_truth(&el).unwrap().composition.cryolite_ratio;
    let r = c.run(60.0, 3000.0, 900.0, &el).unwrap();
    let r1 = c.bath_truth(&el).unwrap().composition.cryolite_ratio;
    assert!(r1 > r0 && r1 - r0 < 0.05, "{r0} {r1}");
    assert!(r.fume_mol > 0.0);
}
