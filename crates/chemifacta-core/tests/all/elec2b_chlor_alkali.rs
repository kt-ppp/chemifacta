//! ELEC2b: the static diaphragm salt cell, the bleaching powder chamber and
//! their analyses. Historical numbers are compared, never fitted.

use std::collections::BTreeMap;

use chemifacta_core::{
    electro::{
        ATMOSPHERIC_PRESSURE_PA, Error, FARADAY_C_PER_MOL,
        cell::{ElectrolysisCell, ThermalMode},
        check_conservation,
        chlor_alkali::{
            AnodeMaterial, DiaphragmCell, DiaphragmRunReport, DiaphragmStop, assay, bleach, lots,
        },
        ict, lots as elec_lots,
        params::ElectrodeMaterial,
    },
    element::ElementTable,
    metallurgy::lot::{Component, Lot},
};

const T_GEN1: f64 = 358.15;
/// Lab cell: 150 A/m2 on 0.01 m2.
const AREA: f64 = 0.01;
const CURRENT: f64 = 1.5;

fn elements() -> ElementTable {
    ElementTable::builtin().unwrap()
}

fn brine(water_kg: f64, salt_kg: f64, e: &ElementTable) -> Lot {
    lots::prepare_brine(
        &lots::water(water_kg).unwrap(),
        &lots::salt(salt_kg).unwrap(),
        298.15,
        e,
    )
    .unwrap()
}

fn anode_lot(anode: AnodeMaterial) -> Lot {
    match anode {
        AnodeMaterial::Carbon => lots::carbon_anode(0.2).unwrap(),
        AnodeMaterial::Magnetite => lots::magnetite_anode(0.4).unwrap(),
    }
}

/// The Griesheim charge: crude brine of about 170 g/L in the cathode
/// compartment, saturated brine and solid salt in the anode box.
fn gen1(anode: AnodeMaterial, e: &ElementTable) -> DiaphragmCell {
    DiaphragmCell::new(
        &anode_lot(anode),
        &lots::iron_cathode(0.3).unwrap(),
        &brine(0.55, 0.1045, e),
        &brine(0.4, 0.2, e),
        Some(&lots::salt(0.4).unwrap()),
        AREA,
        298.15,
        ATMOSPHERIC_PRESSURE_PA,
        e,
    )
    .unwrap()
}

fn element_totals(lots: &[&Lot], e: &ElementTable) -> BTreeMap<String, f64> {
    let mut out = BTreeMap::new();
    for l in lots {
        for (k, v) in l.element_mol(e).unwrap() {
            *out.entry(k).or_insert(0.0) += v;
        }
    }
    out
}

fn close(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol * a.abs().max(b.abs()).max(1e-9)
}

/// Electrons make hydrogen at the cathode and, at the anode, chlorine,
/// oxygen, carbon dioxide (the oxygen that burnt carbon) and chlorate.
fn assert_electron_balance(r: &DiaphragmRunReport) {
    assert!(close(2.0 * r.h2_mol, r.electrons_mol, 1e-9), "cathode");
    // Chlorine taken up again by returning hydroxide ends as chloride or
    // chlorate; the oxygen set free then needs no further electrons: the
    // chloride it came from is chloride again. The chlorine lost that way
    // costs the hydroxide, so the anode's electrons are those of the gases,
    // the chlorate and the hydroxide that came back and the free acid.
    let anode = 2.0 * r.cl2_mol + 4.0 * (r.o2_mol + r.co2_mol) + 6.0 * r.chlorate_formed_mol;
    let returned = r.hydroxide_migrated_mol + r.hydroxide_diffused_mol;
    assert!(anode <= r.electrons_mol * (1.0 + 1e-9) + returned);
}

#[test]
fn ict_tables_reproduce_the_print_and_refuse_outside() {
    let t = ict::tables().unwrap();
    // kappa = lambda c (S/m with lambda in S m2/mol and c in mol/m3).
    let k = |lambda: f64, c: f64| lambda * 1e-4 * c * 1000.0;
    let nacl = |c, tk| t.sodium_chloride_kappa(c, tk).unwrap();
    assert!(close(nacl(1.0, 291.15), k(74.19, 1.0), 1e-12));
    assert!(close(nacl(3.0, 373.15), k(184.1, 3.0), 1e-12));
    assert!(close(nacl(4.0, 373.15), k(164.6, 4.0), 1e-12));
    assert!(close(nacl(5.5, 273.15), k(24.6, 5.5), 1e-12));
    let naoh = |c, tk| t.sodium_hydroxide_kappa(c, tk).unwrap();
    assert!(close(naoh(1.0, 323.15), k(260.6, 1.0), 1e-12));
    assert!(close(naoh(5.0, 373.15), k(247.0, 5.0), 1e-12));
    // Between concentrations the equivalent conductivity is linear.
    assert!(close(
        naoh(2.5, 291.15),
        k((129.4 + 104.2) / 2.0, 2.5),
        1e-12
    ));
    // The estimate above 3 mol/L at 18 C against the printed value at 18 C
    // that does not fit its printed concentration (42.6, judged to belong to
    // 5000 mol/m3): within 4 %.
    assert!(close(nacl(5.0, 291.15), k(42.6, 5.0), 0.04));
    // The temperature polynomial against a tabulated temperature it did not
    // use: NaCl at 0.5 mol/L and 50 C (141.9), from 0, 18 and 100 C.
    let half = [(273.15, 51.8), (291.15, 80.76), (373.15, 274.4)];
    let row = ict::Row {
        mol_per_l: 0.5,
        tabulated: half.to_vec(),
        estimated: vec![],
    };
    assert!(close(row.at(323.15), 141.9, 0.02), "{}", row.at(323.15));
    // Transport numbers from the ion conductances at 18 C.
    assert!(close(
        t.hydroxide_transport_number,
        173.8 / (173.8 + 43.16),
        1e-12
    ));
    // Mixed: the shares add to one; no hydroxide, no hydroxide current.
    let m = t.mixed(4.0, 0.0, T_GEN1).unwrap();
    assert!(m.t_oh == 0.0 && close(m.t_na + m.t_cl, 1.0, 1e-12));
    let m = t.mixed(4.0, 0.5, T_GEN1).unwrap();
    assert!(m.hydroxide_part_share > 0.5 && close(m.t_na + m.t_cl + m.t_oh, 1.0, 1e-12));
    for (c, tk) in [(0.99, T_GEN1), (5.51, T_GEN1), (3.0, 273.0), (3.0, 373.2)] {
        assert!(
            matches!(t.mixed(c, 0.3, tk), Err(Error::Range(_))),
            "{c} {tk}"
        );
    }
}

#[test]
fn only_the_diaphragm_system_is_opened_to_chloride() {
    let e = elements();
    let salt_water = brine(0.5, 0.1, &e);
    // ELEC1b cells still refuse chloride.
    let r = ElectrolysisCell::new(
        elec_lots::metal_plate(ElectrodeMaterial::Graphite, 0.05, "t", &e).unwrap(),
        elec_lots::metal_plate(ElectrodeMaterial::Platinum, 0.01, "t", &e).unwrap(),
        salt_water.clone(),
        4.0e-4,
        0.03,
        0.05,
        298.15,
        ATMOSPHERIC_PRESSURE_PA,
        false,
        ThermalMode::Isothermal,
        &e,
    );
    assert!(r.is_err());
    // Other chloride and sulfate solutions are not the diaphragm system.
    let kcl = elec_lots::aqueous_salt_solution(
        chemifacta_core::electro::MATERIAL_KCL_SOLUTION,
        0.5,
        1.0,
        "t",
        &e,
    )
    .unwrap();
    let na2so4 = elec_lots::aqueous_salt_solution(
        chemifacta_core::electro::MATERIAL_NA2SO4_SOLUTION,
        0.5,
        0.5,
        "t",
        &e,
    )
    .unwrap();
    let make = |anode: &Lot, cathode: &Lot, catholyte: &Lot| {
        DiaphragmCell::new(
            anode,
            cathode,
            catholyte,
            &brine(0.4, 0.2, &e),
            None,
            AREA,
            298.15,
            ATMOSPHERIC_PRESSURE_PA,
            &e,
        )
    };
    let magnetite = lots::magnetite_anode(0.4).unwrap();
    let iron = lots::iron_cathode(0.3).unwrap();
    assert!(matches!(
        make(&magnetite, &iron, &kcl),
        Err(Error::Range(_))
    ));
    assert!(matches!(
        make(&magnetite, &iron, &na2so4),
        Err(Error::Range(_))
    ));
    let platinum = elec_lots::metal_plate(ElectrodeMaterial::Platinum, 0.05, "t", &e).unwrap();
    assert!(make(&platinum, &iron, &salt_water).is_err());
    assert!(make(&magnetite, &platinum, &salt_water).is_err());
    // Out of range temperature and pressure; too dilute a brine.
    let mut cell = make(&magnetite, &iron, &salt_water).unwrap();
    assert!(matches!(
        cell.run(CURRENT, 60.0, 373.2, &e),
        Err(Error::Range(_))
    ));
    assert!(cell.run(CURRENT, -1.0, T_GEN1, &e).is_err());
    assert!(cell.run(0.0, 60.0, T_GEN1, &e).is_err());
    let mut weak = make(&magnetite, &iron, &brine(0.5, 0.02, &e)).unwrap();
    let before = weak.clone();
    assert!(matches!(
        weak.run(CURRENT, 60.0, T_GEN1, &e),
        Err(Error::Range(_))
    ));
    assert_eq!(weak, before, "a refused run changes nothing");
    assert!(
        DiaphragmCell::new(
            &magnetite,
            &iron,
            &salt_water,
            &salt_water,
            None,
            AREA,
            298.15,
            200_000.0,
            &e,
        )
        .is_err()
    );
}

#[test]
fn a_run_conserves_elements_charge_and_energy() {
    let e = elements();
    for anode in [AnodeMaterial::Carbon, AnodeMaterial::Magnetite] {
        let mut cell = gen1(anode, &e);
        let before = cell.lots();
        let r = cell.run(CURRENT, 24.0 * 3600.0, T_GEN1, &e).unwrap();
        assert_eq!(r.stopped, None);
        assert!(close(r.run_s, 24.0 * 3600.0, 1e-12));
        let after = cell.lots();
        let mut all: Vec<&Lot> = after.iter().collect();
        all.push(&r.anode_gas);
        all.push(&r.cathode_gas);
        let a = element_totals(&before.iter().collect::<Vec<_>>(), &e);
        let b = element_totals(&all, &e);
        for key in ["Na", "Cl", "O", "H", "C", "Fe"] {
            let (x, y) = (
                a.get(key).copied().unwrap_or(0.0),
                b.get(key).copied().unwrap_or(0.0),
            );
            assert!(close(x, y, 1e-9), "{key}: {x} {y}");
        }
        check_conservation(
            &before.iter().collect::<Vec<_>>(),
            &all,
            &BTreeMap::new(),
            "test",
            &e,
        )
        .unwrap();
        assert!(cell.charge(&e).unwrap().abs() < 1e-9);
        // Electric charge.
        assert!(close(r.charge_c, CURRENT * 24.0 * 3600.0, 1e-12));
        assert!(close(
            r.electrons_mol,
            r.charge_c / FARADAY_C_PER_MOL,
            1e-12
        ));
        assert_electron_balance(&r);
        // The caustic gained is the cathode's less what went back.
        assert!(close(
            r.naoh_gain_mol,
            r.electrons_mol - r.hydroxide_migrated_mol - r.hydroxide_diffused_mol,
            1e-9
        ));
        // Energy: electrical work = mean voltage x charge, and the heat is the
        // work less the enthalpy change; the enthalpy change per charge lies
        // near the thermoneutral voltage with evaporation (about 2.3-2.7 V).
        assert!(close(
            r.electric_energy_j,
            r.mean_voltage_v * r.charge_c,
            1e-12
        ));
        assert!(close(
            r.heat_released_j + r.enthalpy_change_j,
            r.electric_energy_j,
            1e-12
        ));
        let thermoneutral = r.enthalpy_change_j / r.charge_c;
        assert!((2.2..2.8).contains(&thermoneutral), "{thermoneutral}");
        assert!(r.heat_released_j > 0.0);
        // The anode gas of carbon carries carbon dioxide; magnetite's none.
        match anode {
            AnodeMaterial::Carbon => {
                assert!(r.co2_mol > 0.0 && r.carbon_sludge_mol > 0.0);
                assert!(close(
                    r.anode_used_mol,
                    r.co2_mol + r.carbon_sludge_mol,
                    1e-9
                ));
            }
            AnodeMaterial::Magnetite => {
                assert_eq!(r.co2_mol, 0.0);
                assert!(r.anode_used_mol > 0.0 && r.carbon_sludge_mol == 0.0);
            }
        }
    }
}

#[test]
fn the_static_diaphragm_loses_efficiency_as_the_caustic_strengthens() {
    let e = elements();
    let mut cell = gen1(AnodeMaterial::Carbon, &e);
    let mut electrons = 0.0;
    let mut naoh = 0.0;
    let mut energy = 0.0;
    let mut last_instant = 1.0;
    let mut at_two_normal = None;
    for _ in 0..10 {
        let r = cell.run(CURRENT, 4.0 * 3600.0, T_GEN1, &e).unwrap();
        assert_eq!(r.stopped, None);
        assert!(r.end_instant_efficiency < last_instant);
        last_instant = r.end_instant_efficiency;
        electrons += r.electrons_mol;
        naoh += r.naoh_gain_mol;
        energy += r.electric_energy_j;
        let strength = cell.catholyte_state().unwrap().hydroxide_mol_per_l;
        if strength >= 2.0 && at_two_normal.is_none() {
            // J per kg NaOH / 3.6e6 = MWh per t.
            at_two_normal = Some((naoh / electrons, energy / (naoh * 0.039_997) / 3.6e6));
        }
    }
    // Drawn off at about 2 mol/L: the historical Griesheim cell about 70 %,
    // 3.0-3.4 (carbon) MWh of direct current per t NaOH. Direction and order
    // only: nothing is fitted.
    let (efficiency, mwh_per_t) = at_two_normal.expect("reaches 2 mol/L");
    assert!((0.55..0.80).contains(&efficiency), "{efficiency}");
    assert!((2.4..3.8).contains(&mwh_per_t), "{mwh_per_t}");
}

#[test]
fn voltage_parts_add_up_and_magnetite_needs_more() {
    let e = elements();
    let mut volts = Vec::new();
    for anode in [AnodeMaterial::Carbon, AnodeMaterial::Magnetite] {
        let mut cell = gen1(anode, &e);
        cell.run(CURRENT, 24.0 * 3600.0, T_GEN1, &e).unwrap();
        let v = cell.voltage(CURRENT).unwrap();
        let sum = v.reversible_v()
            + v.anode_overpotential_v
            + v.cathode_overpotential_v
            + v.anolyte_drop_v
            + v.catholyte_drop_v
            + v.diaphragm_drop_v
            + v.contact_drop_v
            + v.anode_body_drop_v;
        assert!(close(sum, v.terminal_v, 1e-9));
        // Reversible about the historical 2.23-2.45 V decomposition voltage.
        assert!(
            (1.9..2.4).contains(&v.reversible_v()),
            "{}",
            v.reversible_v()
        );
        assert!((2.5..4.2).contains(&v.terminal_v));
        assert!(v.anode_oxygen_share < 0.1);
        // More current, more voltage.
        assert!(cell.voltage(2.0 * CURRENT).unwrap().terminal_v > v.terminal_v);
        volts.push(v.terminal_v);
    }
    assert!(volts[1] > volts[0] + 0.1, "{volts:?}");
}

#[test]
fn determinism_of_runs() {
    let e = elements();
    let run = || {
        let mut cell = gen1(AnodeMaterial::Carbon, &e);
        let a = cell.run(CURRENT, 7200.0, T_GEN1, &e).unwrap();
        (cell, a)
    };
    let (mut c1, r1) = run();
    let (c2, r2) = run();
    assert_eq!(c1, c2);
    assert_eq!(r1, r2);
    // A copy continues exactly like the original (the JSON round trip is in
    // the laboratory's tests).
    let mut loaded = c1.clone();
    loaded.validate(&e).unwrap();
    let a = c1.run(CURRENT, 3600.0, T_GEN1, &e).unwrap();
    let b = loaded.run(CURRENT, 3600.0, T_GEN1, &e).unwrap();
    assert_eq!(a, b);
    assert_eq!(c1, loaded);
}

#[test]
fn runs_stop_before_leaving_the_range() {
    let e = elements();
    // Long runs stop when the catholyte passes 5.5 mol/L, keeping the state
    // inside the range.
    let mut cell = gen1(AnodeMaterial::Magnetite, &e);
    let r = cell.run(CURRENT, 10.0 * 86400.0, T_GEN1, &e).unwrap();
    assert_eq!(r.stopped, Some(DiaphragmStop::ConcentrationRange));
    assert!(r.run_s > 48.0 * 3600.0 && r.run_s < r.requested_s);
    cell.catholyte_state().unwrap();
    cell.anolyte_state().unwrap();
    // A carbon anode that is nearly used up ends the run.
    let mut cell = DiaphragmCell::new(
        &lots::carbon_anode(2.0e-5).unwrap(),
        &lots::iron_cathode(0.3).unwrap(),
        &brine(0.55, 0.1045, &e),
        &brine(0.4, 0.2, &e),
        Some(&lots::salt(0.4).unwrap()),
        AREA,
        298.15,
        ATMOSPHERIC_PRESSURE_PA,
        &e,
    )
    .unwrap();
    let r = cell.run(CURRENT, 86400.0, T_GEN1, &e).unwrap();
    assert_eq!(r.stopped, Some(DiaphragmStop::AnodeConsumed));
    assert!(cell.anode_mol <= 1e-12);
    // Without solid salt the anode box runs short and the run stops.
    let mut cell = DiaphragmCell::new(
        &lots::magnetite_anode(0.4).unwrap(),
        &lots::iron_cathode(0.3).unwrap(),
        &brine(0.55, 0.1045, &e),
        &brine(0.1, 0.012, &e),
        None,
        AREA,
        298.15,
        ATMOSPHERIC_PRESSURE_PA,
        &e,
    )
    .unwrap();
    let r = cell.run(CURRENT, 86400.0, T_GEN1, &e).unwrap();
    assert_eq!(r.stopped, Some(DiaphragmStop::SaltExhausted), "{r:?}");
}

fn chlorine(mol: f64) -> Lot {
    Lot::new(
        "material.chlor_alkali_anode_gas",
        "",
        vec![Component::Chemical {
            record: "substance.chlorine".into(),
            formula: "Cl2".into(),
            phase: "g".into(),
            mol,
        }],
    )
}

#[test]
fn bleaching_powder_from_slaked_lime() {
    let e = elements();
    let lime = lots::slaked_lime(0.1).unwrap();
    let cool = bleach::BleachSettings {
        temperature_k: 308.15,
        exposure_s: 6.0 * 3600.0,
    };
    // Excess chlorine: the lime takes its fill and the rest passes.
    let r = bleach::absorb(&lime, &chlorine(1.5), cool, &e).unwrap();
    // Historical: 100 of slaked lime gives about 150 of 35-37 % powder.
    assert!((0.140..0.160).contains(&r.report.product_kg), "{r:?}");
    let g = r.report.available_chlorine_mass_fraction;
    assert!((0.35..0.37).contains(&g), "{g}");
    assert!(close(
        g,
        bleach::available_chlorine_fraction(&r.product, &e).unwrap(),
        1e-12
    ));
    check_conservation(
        &[&lime, &chlorine(1.5)],
        &[&r.product, &r.off_gas],
        &BTreeMap::new(),
        "test",
        &e,
    )
    .unwrap();
    // A short supply: 95 % of it is taken.
    let part = bleach::absorb(&lime, &chlorine(0.2), cool, &e).unwrap();
    assert!(close(part.report.chlorine_taken_mol, 0.19, 1e-12));
    // A second pass tops the powder up and no further.
    let more = bleach::absorb(&part.product, &chlorine(2.0), cool, &e).unwrap();
    assert!(close(more.report.available_chlorine_mass_fraction, g, 1e-9));
    // Up to 55 C the strength holds; above it falls.
    let at = |t: f64| {
        bleach::absorb(
            &lime,
            &chlorine(1.5),
            bleach::BleachSettings {
                temperature_k: t,
                exposure_s: 6.0 * 3600.0,
            },
            &e,
        )
        .unwrap()
        .report
    };
    assert_eq!(at(328.15).hypochlorite_decomposed_mol, 0.0);
    assert!(at(338.15).available_chlorine_mass_fraction < g - 0.03);
    assert!(
        at(353.15).available_chlorine_mass_fraction < at(338.15).available_chlorine_mass_fraction
    );
    // Carbon dioxide ends as carbonate; hydrogen and gas without chlorine are
    // refused.
    let mut with_co2 = chlorine(0.2);
    with_co2.components.push(Component::Chemical {
        record: "species.legacy_015".into(),
        formula: "CO2".into(),
        phase: "g".into(),
        mol: 0.05,
    });
    let r = bleach::absorb(&lime, &with_co2, cool, &e).unwrap();
    assert!(close(r.report.carbon_dioxide_taken_mol, 0.05, 1e-12));
    let mut hydrogen = chlorine(0.2);
    hydrogen.components.push(Component::Chemical {
        record: "substance.hydrogen".into(),
        formula: "H2".into(),
        phase: "g".into(),
        mol: 0.01,
    });
    assert!(bleach::absorb(&lime, &hydrogen, cool, &e).is_err());
    assert!(bleach::absorb(&lime, &chlorine(0.0), cool, &e).is_err());
    let hot = bleach::BleachSettings {
        temperature_k: 400.0,
        exposure_s: 1.0,
    };
    assert!(matches!(
        bleach::absorb(&lime, &chlorine(0.2), hot, &e),
        Err(Error::Range(_))
    ));
}

#[test]
fn analyses_recover_the_composition_from_their_readings() {
    let e = elements();
    let mut cell = gen1(AnodeMaterial::Carbon, &e);
    let r = cell.run(CURRENT, 20.0 * 3600.0, T_GEN1, &e).unwrap();
    // Catholyte titrations on a 10 g sample.
    let [_, _, _, catholyte] = cell.lots();
    let share = 0.01 / catholyte.mass_kg(&e).unwrap();
    let (sample, _) = catholyte.split(share).unwrap();
    let t = assay::titrate_catholyte(&sample, &e).unwrap();
    let naoh = assay::sodium_hydroxide_fraction_from_readings(t.sample_kg, t.acid_l).unwrap();
    let nacl =
        assay::sodium_chloride_fraction_from_readings(t.sample_kg, t.silver_nitrate_l).unwrap();
    let mass = sample.mass_kg(&e).unwrap();
    let mol = |formula: &str| -> f64 {
        sample
            .components
            .iter()
            .filter_map(|c| match c {
                Component::Chemical {
                    formula: f, mol, ..
                } if f == formula => Some(*mol),
                _ => None,
            })
            .sum()
    };
    assert!(close(naoh, mol("OH-") * 0.039_997 / mass, 1e-4), "{naoh}");
    assert!(close(
        nacl,
        (mol("Cl-") + mol("NaCl")) * 0.058_44 / mass,
        1e-3
    ));
    assert!(t.acid_l > 0.001 && t.acid_l < 0.05);
    assert!(t.silver_nitrate_l > 0.001 && t.silver_nitrate_l < 0.05);
    assert!(
        assay::titrate_catholyte(&catholyte, &e).is_err(),
        "too large"
    );
    // Gas: absorptions give the dry composition; hydrogen burns.
    let g = assay::analyse_gas(&r.anode_gas, 293.15, ATMOSPHERIC_PRESSURE_PA, &e).unwrap();
    let f = assay::gas_fractions_from_readings(
        g.sample_m3,
        g.after_chlorine_m3,
        g.after_carbon_dioxide_m3,
        g.after_oxygen_m3,
    );
    let dry = r.cl2_mol + r.co2_mol + r.o2_mol;
    assert!(close(f[0], r.cl2_mol / dry, 1e-9));
    assert!(close(f[1], r.co2_mol / dry, 1e-9));
    assert!(close(f[2], r.o2_mol / dry, 1e-9));
    assert!(!g.residue_burns && f[3].abs() < 1e-9);
    let h = assay::analyse_gas(&r.cathode_gas, 293.15, ATMOSPHERIC_PRESSURE_PA, &e).unwrap();
    assert!(h.residue_burns);
    assert!(close(h.after_oxygen_m3, h.sample_m3, 1e-12));
    // Bleaching powder: Bunsen's method counts the hypochlorite only.
    let lime = lots::slaked_lime(0.1).unwrap();
    let hot = bleach::absorb(
        &lime,
        &chlorine(1.5),
        bleach::BleachSettings {
            temperature_k: 338.15,
            exposure_s: 3600.0 * 6.0,
        },
        &e,
    )
    .unwrap();
    let share = 0.005 / hot.product.mass_kg(&e).unwrap();
    let (sample, _) = hot.product.split(share).unwrap();
    let t = assay::titrate_bleach(&sample, &e).unwrap();
    let found = assay::available_chlorine_from_readings(t.sample_kg, t.thiosulfate_l).unwrap();
    assert!(close(
        found,
        hot.report.available_chlorine_mass_fraction,
        1e-4
    ));
}

#[test]
#[ignore = "prints the numbers of docs/process/ELEC2b.md"]
fn report_numbers() {
    let e = elements();
    let t = ict::tables().unwrap();
    for c in [1.0, 2.0, 3.0, 4.0, 5.0, 5.5] {
        println!(
            "kappa S/m c={c}: NaCl 18 {:.2} 85 {:.2}; NaOH 85 {:.2}",
            t.sodium_chloride_kappa(c, 291.15).unwrap(),
            t.sodium_chloride_kappa(c, T_GEN1).unwrap(),
            t.sodium_hydroxide_kappa(c, T_GEN1).unwrap()
        );
    }
    println!(
        "NaCl 5 mol/L 18 C estimate/printed(42.6): {:.4}",
        t.sodium_chloride_kappa(5.0, 291.15).unwrap() / (42.6e-4 * 5000.0)
    );
    for anode in [AnodeMaterial::Carbon, AnodeMaterial::Magnetite] {
        let mut cell = gen1(anode, &e);
        println!("{anode:?} start: {:#?}", {
            let mut c = cell.clone();
            c.temperature_k = T_GEN1;
            c.voltage(CURRENT).unwrap()
        });
        let (mut electrons, mut naoh, mut energy, mut co2, mut o2, mut cl2) =
            (0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
        let mut chlorate = 0.0;
        let mut used = 0.0;
        let mut heat = 0.0;
        for k in 1..=24 {
            let r = cell.run(CURRENT, 2.0 * 3600.0, T_GEN1, &e).unwrap();
            electrons += r.electrons_mol;
            naoh += r.naoh_gain_mol;
            energy += r.electric_energy_j;
            co2 += r.co2_mol;
            o2 += r.o2_mol;
            cl2 += r.cl2_mol;
            chlorate += r.chlorate_formed_mol;
            used += r.anode_used_mol;
            heat += r.heat_released_j;
            let s = cell.catholyte_state().unwrap();
            let dry = r.cl2_mol + r.o2_mol + r.co2_mol;
            let kg = naoh * 0.039_997;
            println!(
                "{:3} h V {:.3} inst {:.3} mean {:.3} NaOH {:.2} mol/L {:.1} g/L NaCl {:.1} g/L | anode gas Cl2 {:.1} O2 {:.1} CO2 {:.1} % | DC {:.2} MWh/t H2 {:.2} kg/t Cl2 {:.3} t/t anode used {:.2} kg/t chlorate {:.4} heat {:.2} MWh/t",
                2 * k,
                r.end_voltage.terminal_v,
                r.end_instant_efficiency,
                naoh / electrons,
                s.hydroxide_mol_per_l,
                s.hydroxide_mol_per_l * 39.997,
                (s.electrolyte_mol_per_l - s.hydroxide_mol_per_l) * 58.44,
                100.0 * r.cl2_mol / dry,
                100.0 * r.o2_mol / dry,
                100.0 * r.co2_mol / dry,
                energy / kg / 3.6e6,
                electrons / 2.0 * 2.016e-3 / kg * 1000.0,
                cl2 * 0.070_906 / kg,
                used * match anode {
                    AnodeMaterial::Carbon => 0.012_011,
                    AnodeMaterial::Magnetite => 0.231_533,
                } / kg
                    * 1000.0,
                chlorate,
                heat / kg / 3.6e6,
            );
        }
        let _ = (co2, o2);
    }
    // Brochet's static diaphragm runs at 40 C (Allmand table LVII, p.359):
    // mean current efficiency from the start to the strength reached.
    let mut cell = gen1(AnodeMaterial::Carbon, &e);
    let brochet = [
        (0.12, 96.0),
        (0.45, 90.0),
        (0.84, 83.5),
        (1.17, 78.0),
        (1.47, 73.5),
        (1.76, 70.4),
    ];
    let (mut electrons, mut naoh) = (0.0, 0.0);
    let mut next = 0;
    while next < brochet.len() {
        let r = cell.run(CURRENT, 600.0, 313.15, &e).unwrap();
        electrons += r.electrons_mol;
        naoh += r.naoh_gain_mol;
        let strength = cell.catholyte_state().unwrap().hydroxide_mol_per_l;
        if strength >= brochet[next].0 {
            println!(
                "40 C NaOH {:.2} mol/L: mean CE model {:.1} % (Brochet {} %), instantaneous {:.1} %",
                strength,
                100.0 * naoh / electrons,
                brochet[next].1,
                100.0 * r.end_instant_efficiency
            );
            next += 1;
        }
    }
    // Voltage parts at about 2 mol/L, 85 C.
    for anode in [AnodeMaterial::Carbon, AnodeMaterial::Magnetite] {
        let mut cell = gen1(anode, &e);
        while cell.catholyte_state().unwrap().hydroxide_mol_per_l < 2.0 {
            cell.run(CURRENT, 600.0, T_GEN1, &e).unwrap();
        }
        println!(
            "{anode:?} at 2 mol/L: {:#?}",
            cell.voltage(CURRENT).unwrap()
        );
        println!("{:?}", cell.catholyte_state().unwrap());
        println!("{:?}", cell.anolyte_state().unwrap());
    }
    let lime = lots::slaked_lime(0.1).unwrap();
    for c in [35.0, 55.0, 65.0, 80.0] {
        let r = bleach::absorb(
            &lime,
            &chlorine(1.5),
            bleach::BleachSettings {
                temperature_k: 273.15 + c,
                exposure_s: 6.0 * 3600.0,
            },
            &e,
        )
        .unwrap();
        println!("bleach {c} C: {:?}", r.report);
    }
}
