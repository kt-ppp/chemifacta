use chemifacta_core::{
    electro::{
        ATMOSPHERIC_PRESSURE_PA, Amounts, Error, FARADAY_C_PER_MOL, MATERIAL_CHALCANTHITE,
        MATERIAL_CUSO4_SOLUTION, MATERIAL_DILUTE_H2SO4, MATERIAL_GOSLARITE,
        MATERIAL_K2SO4_SOLUTION, MATERIAL_KCL_SOLUTION, MATERIAL_NA2SO4_SOLUTION, MATERIAL_WATER,
        MATERIAL_ZNSO4_SOLUTION, REFERENCE_K,
        cell::{
            BatteryLoadMode, DaniellCell, ElectrolysisCell, ElectrolysisDriveMode, ThermalMode,
            battery_ocv_and_resistance, discharge_battery, electrolyze_with_battery,
            gas_volume_ratio_check,
        },
        conductivity::{ElectrolyteComposition, evaluate_conductivity},
        gas_volume_dry_m3, gas_volume_wet_m3,
        lots::{
            aqueous_salt_solution, dissolve_sulfate_crystal, metal_plate, salt_crystal_lot,
            standard_stocks,
        },
        params::{ElectrodeMaterial, params},
        thermo::standard_potentials,
        view::{AppearanceKind, GasRateKind, view_daniell_cell, view_electrolysis_cell, view_lot},
    },
    element::ElementTable,
    formula::Formula,
    metallurgy::lot::{Component, Lot},
};

fn elements() -> ElementTable {
    ElementTable::builtin().unwrap()
}

fn molar_mass(formula: &str, el: &ElementTable) -> f64 {
    Formula::parse(formula, el)
        .unwrap()
        .molar_mass(el)
        .unwrap()
        .0
}

fn make_daniell(
    el: &ElementTable,
    zn_kg: f64,
    cu_kg: f64,
    cuso4_m: f64,
    cuso4_kg: f64,
) -> DaniellCell {
    let p = params().unwrap().cell_defaults.clone();
    DaniellCell::new(
        metal_plate(ElectrodeMaterial::Zinc, zn_kg, "test", el).unwrap(),
        metal_plate(ElectrodeMaterial::Copper, cu_kg, "test", el).unwrap(),
        aqueous_salt_solution(MATERIAL_ZNSO4_SOLUTION, cuso4_kg, 1.0, "test", el).unwrap(),
        aqueous_salt_solution(MATERIAL_CUSO4_SOLUTION, cuso4_kg, cuso4_m, "test", el).unwrap(),
        p.daniell_area_m2,
        p.daniell_gap_m,
        p.daniell_diaphragm_ohm,
        REFERENCE_K,
        ATMOSPHERIC_PRESSURE_PA,
        ThermalMode::Isothermal,
        el,
    )
    .unwrap()
}

fn make_water_cell(
    el: &ElementTable,
    anode_mat: ElectrodeMaterial,
    cathode_mat: ElectrodeMaterial,
    bath_material: &str,
    bath_m: f64,
    thermal_mode: ThermalMode,
) -> ElectrolysisCell {
    let p = params().unwrap().cell_defaults.clone();
    ElectrolysisCell::new(
        metal_plate(anode_mat, 0.020, "test", el).unwrap(),
        metal_plate(cathode_mat, 0.020, "test", el).unwrap(),
        aqueous_salt_solution(bath_material, 0.250, bath_m, "test", el).unwrap(),
        p.electrolysis_area_m2,
        p.electrolysis_gap_m,
        p.electrolysis_diaphragm_ohm,
        REFERENCE_K,
        ATMOSPHERIC_PRESSURE_PA,
        false,
        thermal_mode,
        el,
    )
    .unwrap()
}

#[test]
fn standard_potentials_and_conductivity_match_usgs_and_kcl_benchmarks() {
    let el = elements();
    let std = standard_potentials(REFERENCE_K).unwrap();
    // USGS B2131: E0(Cu2+/Cu) = +0.33736 V, E0(Zn2+/Zn) = -0.76333 V -> 1.10069 V
    assert!((std.cu_2plus_to_cu_v - 0.33736).abs() < 1e-4);
    assert!((std.zn_2plus_to_zn_v - (-0.76333)).abs() < 1e-4);
    assert!((std.daniell_e0_v - 1.10069).abs() < 1e-4);
    // Water electrolysis: V_rev° ~ 1.2287 V, V_tn° ~ 1.4810 V
    assert!((std.water_v_rev_std_v - 1.22868).abs() < 1e-4);
    assert!((std.water_v_tn_std_v - 1.48105).abs() < 1e-4);

    // USGS PHREEQC specific conductance on KCl 1.0 mol/kgw (~10.81 S/m vs NIST 10.862 S/m)
    let kcl_1 = aqueous_salt_solution(MATERIAL_KCL_SOLUTION, 1.0, 1.0, "test", &el).unwrap();
    let rep_kcl_1 = evaluate_conductivity(
        &ElectrolyteComposition::from_lot(&kcl_1, &el).unwrap(),
        REFERENCE_K,
        ATMOSPHERIC_PRESSURE_PA,
    )
    .unwrap();
    assert!((rep_kcl_1.kappa_s_per_m - 10.813).abs() < 0.05);

    let kcl_01 = aqueous_salt_solution(MATERIAL_KCL_SOLUTION, 1.0, 0.1, "test", &el).unwrap();
    let rep_kcl_01 = evaluate_conductivity(
        &ElectrolyteComposition::from_lot(&kcl_01, &el).unwrap(),
        REFERENCE_K,
        ATMOSPHERIC_PRESSURE_PA,
    )
    .unwrap();
    assert!((rep_kcl_01.kappa_s_per_m - 1.288).abs() < 0.02);

    let h2so4_1 = aqueous_salt_solution(MATERIAL_DILUTE_H2SO4, 1.0, 1.0, "test", &el).unwrap();
    let rep_h2so4 = evaluate_conductivity(
        &ElectrolyteComposition::from_lot(&h2so4_1, &el).unwrap(),
        REFERENCE_K,
        ATMOSPHERIC_PRESSURE_PA,
    )
    .unwrap();
    let rep_h2so4_warm = evaluate_conductivity(
        &ElectrolyteComposition::from_lot(&h2so4_1, &el).unwrap(),
        313.15,
        ATMOSPHERIC_PRESSURE_PA,
    )
    .unwrap();
    assert!(rep_h2so4.kappa_s_per_m > 25.0);
    assert!(rep_h2so4_warm.kappa_s_per_m > rep_h2so4.kappa_s_per_m);
    assert!(rep_h2so4.ph < 0.5);

    // Concentrated divalent sulfate emits the missing Jones-Dole viscosity notice.
    let cuso4_1 = aqueous_salt_solution(MATERIAL_CUSO4_SOLUTION, 1.0, 1.0, "test", &el).unwrap();
    let rep_cu1 = evaluate_conductivity(
        &ElectrolyteComposition::from_lot(&cuso4_1, &el).unwrap(),
        REFERENCE_K,
        ATMOSPHERIC_PRESSURE_PA,
    )
    .unwrap();
    assert!(!rep_cu1.warnings.is_empty());
}

#[test]
fn daniell_cell_voltage_faraday_series_parallel_and_depletion() {
    let el = elements();
    let c = make_daniell(&el, 0.050, 0.050, 1.0, 0.250);
    let ocv = c.open_circuit_voltage(&el).unwrap();
    // Historical Daniell OCV benchmark: ~1.10 V (typically ~1.09-1.11 V with Nernst activities)
    assert!((ocv - 1.10).abs() < 0.03, "unexpected Daniell OCV {ocv}");

    let bd_open = c.operating_point(0.0, &el).unwrap();
    assert!((bd_open.v_terminal_v - ocv).abs() < 1e-12);
    let bd_load = c.operating_point(0.05, &el).unwrap();
    assert!(bd_load.v_terminal_v < ocv);
    assert!(bd_load.anode_overpotential_v > 0.0);
    assert!(bd_load.cathode_overpotential_v > 0.0);
    assert!(bd_load.ir_drop_v > 0.0);
    assert!(
        (bd_load.v_terminal_v
            - (bd_load.v_rev_v
                - bd_load.anode_overpotential_v
                - bd_load.cathode_overpotential_v
                - bd_load.ir_drop_v))
            .abs()
            < 1e-9
    );

    // Discharge single cell through 10 ohm resistor and check Faraday zinc loss & Cu gain
    let mut single = vec![vec![c.clone()]];
    let rep_single = discharge_battery(
        &mut single,
        0.0,
        BatteryLoadMode::ExternalResistor {
            resistance_ohm: 10.0,
        },
        300.0,
        &el,
    )
    .unwrap();
    assert!(rep_single.total_charge_c > 15.0);
    assert!(rep_single.electrical_work_delivered_j > 0.0);
    assert!(rep_single.net_heat_absorbed_from_bath_j < 0.0); // exothermic discharge
    let dm_zn = 0.050 - single[0][0].anode.mass_kg(&el).unwrap();
    let dm_cu = single[0][0].cathode.mass_kg(&el).unwrap() - 0.050;
    let q = rep_single.total_charge_c;
    assert!((dm_zn - q / (2.0 * FARADAY_C_PER_MOL) * molar_mass("Zn", &el)).abs() < 1e-12);
    assert!((dm_cu - q / (2.0 * FARADAY_C_PER_MOL) * molar_mass("Cu", &el)).abs() < 1e-12);

    // Series 3x doubles/triples OCV and R_int, parallel 2x keeps OCV and halves R_int
    let series3 = vec![vec![c.clone(), c.clone(), c.clone()]];
    let (ocv_s3, r_s3, _) = battery_ocv_and_resistance(&series3, 0.0, &el).unwrap();
    let r_1 = c.internal_resistance_ohm(&el).unwrap();
    assert!((ocv_s3 - 3.0 * ocv).abs() < 1e-12);
    assert!((r_s3 - 3.0 * r_1).abs() < 1e-12);

    let mut parallel2 = vec![vec![c.clone()], vec![c.clone()]];
    let (ocv_p2, r_p2, _) = battery_ocv_and_resistance(&parallel2, 0.0, &el).unwrap();
    assert!((ocv_p2 - ocv).abs() < 1e-12);
    assert!((r_p2 - 0.5 * r_1).abs() < 1e-12);

    // On a low resistor (2.0 ohm), 2 parallel cells deliver strictly more current than 1 cell
    let mut single_low = vec![vec![c.clone()]];
    let r_1low = discharge_battery(
        &mut single_low,
        0.0,
        BatteryLoadMode::ExternalResistor {
            resistance_ohm: 2.0,
        },
        60.0,
        &el,
    )
    .unwrap();
    let r_p2low = discharge_battery(
        &mut parallel2,
        0.0,
        BatteryLoadMode::ExternalResistor {
            resistance_ohm: 2.0,
        },
        60.0,
        &el,
    )
    .unwrap();
    assert!(r_p2low.total_charge_c > r_1low.total_charge_c);
    assert!(
        (parallel2[0][0].cumulative_charge_c - parallel2[1][0].cumulative_charge_c).abs() < 1e-9
    );

    // Limiting-reactant depletion halts cleanly with zero negative species (zinc-limited Daniell cell).
    let tiny_zn = make_daniell(&el, 2.0e-5, 0.050, 1.0, 0.250);
    let max_possible_q = (2.0e-5 / molar_mass("Zn", &el)) * 2.0 * FARADAY_C_PER_MOL;
    let mut bank_dep = vec![vec![tiny_zn]];
    let rep_dep = discharge_battery(
        &mut bank_dep,
        0.0,
        BatteryLoadMode::ExternalResistor {
            resistance_ohm: 1.0,
        },
        1_000.0,
        &el,
    )
    .unwrap();
    assert!(rep_dep.depleted);
    assert!(rep_dep.total_charge_c <= max_possible_q + 1e-9);
    assert!((rep_dep.total_charge_c - max_possible_q).abs() < 1e-6);
    assert!(view_daniell_cell(&bank_dep[0][0], &el).unwrap().depleted);
}

#[test]
fn water_electrolysis_ratio_endothermic_transition_and_daniell_drive() {
    let el = elements();

    // 1. Acidic and neutral salt water electrolysis both yield 2:1 H2:O2 molar & volume ratio
    for (mat, m) in [
        (MATERIAL_DILUTE_H2SO4, 1.0),
        (MATERIAL_NA2SO4_SOLUTION, 0.5),
        (MATERIAL_K2SO4_SOLUTION, 0.5),
    ] {
        let mut cell = make_water_cell(
            &el,
            ElectrodeMaterial::Platinum,
            ElectrodeMaterial::Platinum,
            mat,
            m,
            ThermalMode::Isothermal,
        );
        let rep = cell
            .run(
                ElectrolysisDriveMode::ConstantCurrent { current_a: 0.25 },
                120.0,
                &el,
            )
            .unwrap();
        let ratio_mol = rep.h2_evolved_mol / rep.o2_evolved_mol;
        assert!(
            (ratio_mol - 2.0).abs() < 1e-9,
            "H2:O2 mol ratio={ratio_mol}"
        );
        let ratio_dry = gas_volume_ratio_check(
            rep.h2_evolved_mol,
            rep.o2_evolved_mol,
            REFERENCE_K,
            ATMOSPHERIC_PRESSURE_PA,
        )
        .unwrap()
        .unwrap();
        assert!((ratio_dry - 2.0).abs() < 1e-9);
        let v_h2_wet =
            gas_volume_wet_m3(rep.h2_evolved_mol, REFERENCE_K, ATMOSPHERIC_PRESSURE_PA).unwrap();
        let v_o2_wet =
            gas_volume_wet_m3(rep.o2_evolved_mol, REFERENCE_K, ATMOSPHERIC_PRESSURE_PA).unwrap();
        assert!(
            v_h2_wet
                > gas_volume_dry_m3(rep.h2_evolved_mol, REFERENCE_K, ATMOSPHERIC_PRESSURE_PA)
                    .unwrap()
        );
        assert!((v_h2_wet / v_o2_wet - 2.0).abs() < 1e-9);
        assert!((rep.charge_passed_c - 2.0 * FARADAY_C_PER_MOL * rep.h2_evolved_mol).abs() < 1e-9);
        let v = view_electrolysis_cell(&cell, &el).unwrap();
        assert_ne!(v.cathode_gas, GasRateKind::None);
        assert_ne!(v.anode_gas, GasRateKind::None);
    }

    // 2. Endothermic cooling (V_rev < V < V_tn) vs exothermic heating (V > V_tn)
    let mut endo = make_water_cell(
        &el,
        ElectrodeMaterial::Platinum,
        ElectrodeMaterial::Platinum,
        MATERIAL_DILUTE_H2SO4,
        1.0,
        ThermalMode::Adiabatic,
    );
    let rep_endo = endo
        .run(
            ElectrolysisDriveMode::ConstantVoltage { voltage_v: 1.40 },
            600.0,
            &el,
        )
        .unwrap();
    assert!(rep_endo.current_a > 0.0);
    assert!(rep_endo.final_temperature_k < REFERENCE_K);

    let mut exo = make_water_cell(
        &el,
        ElectrodeMaterial::Platinum,
        ElectrodeMaterial::Platinum,
        MATERIAL_DILUTE_H2SO4,
        1.0,
        ThermalMode::Adiabatic,
    );
    let rep_exo = exo
        .run(
            ElectrolysisDriveMode::ConstantVoltage { voltage_v: 2.60 },
            120.0,
            &el,
        )
        .unwrap();
    assert!(rep_exo.final_temperature_k > REFERENCE_K);

    // 3. Electrode material catalysis: Pt needs lower voltage than Graphite/Cu at same current
    let pt_pt = make_water_cell(
        &el,
        ElectrodeMaterial::Platinum,
        ElectrodeMaterial::Platinum,
        MATERIAL_DILUTE_H2SO4,
        1.0,
        ThermalMode::Isothermal,
    )
    .operating_point(0.10, &el)
    .unwrap();
    let gr_cu = make_water_cell(
        &el,
        ElectrodeMaterial::Graphite,
        ElectrodeMaterial::Copper,
        MATERIAL_DILUTE_H2SO4,
        1.0,
        ThermalMode::Isothermal,
    )
    .operating_point(0.10, &el)
    .unwrap();
    assert!(pt_pt.v_terminal_v < gr_cu.v_terminal_v);

    // 4. Direct coupling to Daniell bank: 1 cell (<1.23 V) yields zero current/gas; 3s decomposes water
    let c = make_daniell(&el, 0.050, 0.050, 1.0, 0.250);
    let mut cell1 = make_water_cell(
        &el,
        ElectrodeMaterial::Platinum,
        ElectrodeMaterial::Platinum,
        MATERIAL_DILUTE_H2SO4,
        1.0,
        ThermalMode::Isothermal,
    );
    let mut bat1 = vec![vec![c.clone()]];
    let (r1, b1) = electrolyze_with_battery(&mut cell1, &mut bat1, 0.05, 60.0, &el).unwrap();
    assert_eq!(r1.h2_evolved_mol, 0.0);
    assert_eq!(b1.total_charge_c, 0.0);

    let mut cell3 = make_water_cell(
        &el,
        ElectrodeMaterial::Platinum,
        ElectrodeMaterial::Platinum,
        MATERIAL_DILUTE_H2SO4,
        1.0,
        ThermalMode::Isothermal,
    );
    let mut bat3 = vec![vec![c.clone(), c.clone(), c]];
    let (r3, b3) = electrolyze_with_battery(&mut cell3, &mut bat3, 0.05, 120.0, &el).unwrap();
    assert!(r3.current_a > 0.05);
    assert!((r3.h2_evolved_mol / r3.o2_evolved_mol - 2.0).abs() < 1e-9);
    assert!((r3.charge_passed_c - b3.total_charge_c / 1.0).abs() < 1e-9);
}

#[test]
fn copper_coulometer_and_competing_her_regime() {
    let el = elements();
    let p = params().unwrap().cell_defaults.clone();
    let m_cu = molar_mass("Cu", &el);

    // 1. Copper coulometer: Cu anode | 1.0 m CuSO4 | Cu cathode at moderate 0.05 A -> ~100% CE
    let mut coulometer = ElectrolysisCell::new(
        metal_plate(ElectrodeMaterial::Copper, 0.025, "test", &el).unwrap(),
        metal_plate(ElectrodeMaterial::Copper, 0.025, "test", &el).unwrap(),
        aqueous_salt_solution(MATERIAL_CUSO4_SOLUTION, 0.250, 1.0, "test", &el).unwrap(),
        1.0e-3,
        0.03,
        p.electrolysis_diaphragm_ohm,
        REFERENCE_K,
        ATMOSPHERIC_PRESSURE_PA,
        false,
        ThermalMode::Isothermal,
        &el,
    )
    .unwrap();
    let rep_coul = coulometer
        .run(
            ElectrolysisDriveMode::ConstantCurrent { current_a: 0.05 },
            600.0,
            &el,
        )
        .unwrap();
    assert!(rep_coul.average_cu_current_efficiency > 0.9999);
    assert_eq!(rep_coul.h2_evolved_mol, 0.0);
    assert!(rep_coul.terminal_voltage_v < 0.6); // Cu refining symmetric V_rev ~ 0 + small IR + eta
    let expected_dm_cu = rep_coul.charge_passed_c / (2.0 * FARADAY_C_PER_MOL) * m_cu;
    let actual_dm_cu = coulometer.cathode.mass_kg(&el).unwrap() - 0.025;
    assert!((actual_dm_cu - expected_dm_cu).abs() < 1e-12);
    let anode_loss = 0.025 - coulometer.anode.mass_kg(&el).unwrap();
    assert!((anode_loss - actual_dm_cu).abs() < 1e-12);

    // 2. Mass-transport limited dilute CuSO4 (0.02 m) at 0.30 A -> HER competes alongside Cu deposition
    let mut dilute = ElectrolysisCell::new(
        metal_plate(ElectrodeMaterial::Platinum, 0.020, "test", &el).unwrap(),
        metal_plate(ElectrodeMaterial::Copper, 0.025, "test", &el).unwrap(),
        aqueous_salt_solution(MATERIAL_CUSO4_SOLUTION, 0.250, 0.02, "test", &el).unwrap(),
        1.0e-3,
        0.03,
        p.electrolysis_diaphragm_ohm,
        REFERENCE_K,
        ATMOSPHERIC_PRESSURE_PA,
        false,
        ThermalMode::Isothermal,
        &el,
    )
    .unwrap();
    let rep_dil = dilute
        .run(
            ElectrolysisDriveMode::ConstantCurrent { current_a: 0.30 },
            120.0,
            &el,
        )
        .unwrap();
    assert!(rep_dil.average_cu_current_efficiency < 0.95);
    assert!(rep_dil.average_her_current_efficiency > 0.05);
    assert!(
        (rep_dil.average_cu_current_efficiency + rep_dil.average_her_current_efficiency - 1.0)
            .abs()
            < 1e-9
    );
    assert!(rep_dil.h2_evolved_mol > 0.0);
    assert!(rep_dil.o2_evolved_mol > 0.0);
    let q_check = 2.0 * FARADAY_C_PER_MOL * (rep_dil.cu_deposited_mol + rep_dil.h2_evolved_mol);
    assert!((q_check - rep_dil.charge_passed_c).abs() < 1e-8);
    // Anode O2 acidifies the bath simultaneously with Cu2+ plating
    let bath_a = Amounts::of(&dilute.bath).unwrap();
    assert!(bath_a.h_plus > 0.0);
    assert!(bath_a.net_charge_eq().abs() < 1e-12);
}

#[test]
fn salt_dissolution_views_range_rejections_and_determinism() {
    let el = elements();
    let stocks = standard_stocks(&el).unwrap();
    assert_eq!(stocks.len(), 15);
    let v_blue = view_lot(&stocks[4], &el).unwrap();
    assert_eq!(v_blue.appearance, AppearanceKind::DeepBlueLiquid);
    let v_pale = view_lot(&stocks[6], &el).unwrap();
    assert_eq!(v_pale.appearance, AppearanceKind::PaleBlueLiquid);
    let v_pt = view_lot(&stocks[2], &el).unwrap();
    assert_eq!(v_pt.appearance, AppearanceKind::SilveryWhiteMetal);

    // Dissolve CuSO4.5H2O crystals into water and build an active solution
    let water = aqueous_salt_solution(MATERIAL_WATER, 0.200, 0.0, "test", &el).unwrap();
    let crystals = salt_crystal_lot(MATERIAL_CHALCANTHITE, 0.050, "test", &el).unwrap();
    let dissolved = dissolve_sulfate_crystal(&water, &crystals, &el).unwrap();
    let d_a = Amounts::of(&dissolved).unwrap();
    assert!(d_a.cu_2plus > 0.20);
    let _gos = salt_crystal_lot(MATERIAL_GOSLARITE, 0.010, "test", &el).unwrap();

    // Range & invalid rejections:
    assert!(matches!(standard_potentials(260.0), Err(Error::Range(_))));
    assert!(matches!(standard_potentials(390.0), Err(Error::Range(_))));
    assert!(matches!(
        gas_volume_dry_m3(1.0, REFERENCE_K, 20_000.0),
        Err(Error::Range(_))
    ));
    let conc_kcl = aqueous_salt_solution(MATERIAL_KCL_SOLUTION, 1.0, 3.0, "test", &el).unwrap();
    assert!(matches!(
        evaluate_conductivity(
            &ElectrolyteComposition::from_lot(&conc_kcl, &el).unwrap(),
            REFERENCE_K,
            ATMOSPHERIC_PRESSURE_PA,
        ),
        Err(Error::Range(_))
    ));

    // Reject KCl in water electrolysis cell (Cl2 competition is out of ELEC1b scope)
    let p = params().unwrap().cell_defaults.clone();
    let kcl_1 = aqueous_salt_solution(MATERIAL_KCL_SOLUTION, 0.250, 1.0, "test", &el).unwrap();
    assert!(matches!(
        ElectrolysisCell::new(
            metal_plate(ElectrodeMaterial::Platinum, 0.020, "test", &el).unwrap(),
            metal_plate(ElectrodeMaterial::Platinum, 0.020, "test", &el).unwrap(),
            kcl_1,
            p.electrolysis_area_m2,
            p.electrolysis_gap_m,
            p.electrolysis_diaphragm_ohm,
            REFERENCE_K,
            ATMOSPHERIC_PRESSURE_PA,
            false,
            ThermalMode::Isothermal,
            &el,
        ),
        Err(Error::Range(_))
    ));

    // Reject non-neutral lot
    let non_neutral = Lot::new(
        MATERIAL_CUSO4_SOLUTION,
        "bad",
        vec![Component::Chemical {
            record: "species.legacy_003".into(),
            formula: "H+".into(),
            phase: "aq".into(),
            mol: 0.1,
        }],
    );
    assert!(ElectrolyteComposition::from_lot(&non_neutral, &el).is_err());

    // Exact bit-for-bit determinism
    let mut a = make_water_cell(
        &el,
        ElectrodeMaterial::Platinum,
        ElectrodeMaterial::Platinum,
        MATERIAL_DILUTE_H2SO4,
        1.0,
        ThermalMode::Adiabatic,
    );
    let mut b = a.clone();
    let ra = a
        .run(
            ElectrolysisDriveMode::ConstantVoltage { voltage_v: 2.3 },
            95.0,
            &el,
        )
        .unwrap();
    let rb = b
        .run(
            ElectrolysisDriveMode::ConstantVoltage { voltage_v: 2.3 },
            95.0,
            &el,
        )
        .unwrap();
    assert_eq!(ra.charge_passed_c.to_bits(), rb.charge_passed_c.to_bits());
    assert_eq!(
        ra.final_temperature_k.to_bits(),
        rb.final_temperature_k.to_bits()
    );
    assert_eq!(a, b);
}

#[test]
#[ignore]
fn report_numbers() {
    let el = elements();
    let std = standard_potentials(REFERENCE_K).unwrap();
    let c = make_daniell(&el, 0.050, 0.050, 1.0, 0.250);
    let ocv = c.open_circuit_voltage(&el).unwrap();
    let r_int = c.internal_resistance_ohm(&el).unwrap();
    let kcl1 = aqueous_salt_solution(MATERIAL_KCL_SOLUTION, 1.0, 1.0, "rep", &el).unwrap();
    let k_rep = evaluate_conductivity(
        &ElectrolyteComposition::from_lot(&kcl1, &el).unwrap(),
        REFERENCE_K,
        ATMOSPHERIC_PRESSURE_PA,
    )
    .unwrap();
    let mut cell = make_water_cell(
        &el,
        ElectrodeMaterial::Platinum,
        ElectrodeMaterial::Platinum,
        MATERIAL_DILUTE_H2SO4,
        1.0,
        ThermalMode::Isothermal,
    );
    let w_rep = cell
        .run(
            ElectrolysisDriveMode::ConstantCurrent { current_a: 0.5 },
            600.0,
            &el,
        )
        .unwrap();
    println!(
        "STD E0_daniell={:.5} V, daniell_ocv={:.5} V, daniell_R_int={:.3} ohm",
        std.daniell_e0_v, ocv, r_int
    );
    println!(
        "Water V_rev°={:.5} V, V_tn°={:.5} V | KCl 1.0m kappa={:.4} S/m",
        std.water_v_rev_std_v, std.water_v_tn_std_v, k_rep.kappa_s_per_m
    );
    println!(
        "Water electrolysis 0.5A 600s: V_cell={:.4} V (V_rev={:.4}, eta_a={:.4}, eta_c={:.4}, IR={:.4}), Q={:.2} C, H2={:.6} mol, O2={:.6} mol, ratio={:.6}, dH_bath={:.2} J",
        w_rep.terminal_voltage_v,
        w_rep.final_breakdown.v_rev_v,
        w_rep.final_breakdown.anode_overpotential_v,
        w_rep.final_breakdown.cathode_overpotential_v,
        w_rep.final_breakdown.ir_drop_v,
        w_rep.charge_passed_c,
        w_rep.h2_evolved_mol,
        w_rep.o2_evolved_mol,
        w_rep.h2_evolved_mol / w_rep.o2_evolved_mol,
        w_rep.net_heat_absorbed_from_bath_j
    );
}
