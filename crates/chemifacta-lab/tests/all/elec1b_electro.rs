use chemifacta_core::electro::{
    FARADAY_C_PER_MOL,
    cell::{BatteryLoadMode, ElectrolysisDriveMode, ThermalMode},
    params::params,
    view::{AppearanceKind, GasRateKind},
};
use chemifacta_lab::{
    Calibration, Lab, ObservationKind, Operation, PlayerNotice, Unit, Warning,
    electro::{
        self, AMMETER, BALANCE, CHALCANTHITE, COPPER_PLATE, CUSO4_1M, CUSO4_005M,
        ElectroObservation, ElectrodeSide, GAS_BURETTE, H2SO4_1M, PLATINUM_STRIP, THERMOMETER,
        VOLTMETER, WATER, ZINC_PLATE, ZNSO4_1M, electro_lab, operation_seconds,
    },
};

fn build_daniell(lab: &mut Lab, id: &str) {
    let p = &params().unwrap().cell_defaults;
    let res = lab
        .execute(Operation::AssembleDaniellCell {
            id: id.into(),
            zinc_stock: ZINC_PLATE.into(),
            zinc_kg: 0.050,
            copper_stock: COPPER_PLATE.into(),
            copper_kg: 0.050,
            anolyte_stock: ZNSO4_1M.into(),
            anolyte_kg: 0.250,
            catholyte_stock: CUSO4_1M.into(),
            catholyte_kg: 0.250,
            area_m2: p.daniell_area_m2,
            gap_m: p.daniell_gap_m,
            diaphragm_ohm: p.daniell_diaphragm_ohm,
            thermal_mode: ThermalMode::Isothermal,
        })
        .unwrap();
    assert!(!res.measurements.is_empty());
}

#[test]
fn electro_bench_daniell_water_copper_coulometer_calibration_and_replay() {
    let mut lab = electro_lab(42).unwrap();
    let p = &params().unwrap().cell_defaults;

    // 1. Build 3 Daniell cells and measure single vs 3-in-series OCV + 2-parallel OCV
    build_daniell(&mut lab, "bat1");
    build_daniell(&mut lab, "bat2");
    build_daniell(&mut lab, "bat3");

    let op_ocv3 = Operation::MeasureOpenCircuitVoltage {
        strings: vec![vec!["bat1".into(), "bat2".into(), "bat3".into()]],
        wiring_ohm: 0.05,
    };
    let expected_dt = operation_seconds(&op_ocv3).unwrap();
    let t_before = lab.state().elapsed_s;
    let r_ocv3 = lab.execute(op_ocv3).unwrap();
    assert!((lab.state().elapsed_s - t_before - expected_dt).abs() < 1e-9);
    let m_v3 = r_ocv3
        .measurements
        .iter()
        .find(|m| m.unit == Unit::Volt)
        .unwrap();
    assert!((m_v3.value - 3.306).abs() < 0.05);

    // 2. Assemble Pt/Pt water electrolysis cell and drive with 3s Daniell bank, collecting H2 and O2
    lab.execute(Operation::AssembleElectrolysisCell {
        id: "water-cell".into(),
        anode_stock: PLATINUM_STRIP.into(),
        anode_kg: 0.015,
        cathode_stock: PLATINUM_STRIP.into(),
        cathode_kg: 0.015,
        bath_stock: H2SO4_1M.into(),
        bath_kg: 0.250,
        area_m2: 1.0e-3,
        gap_m: p.electrolysis_gap_m,
        stirred: false,
        thermal_mode: ThermalMode::Adiabatic,
    })
    .unwrap();

    let r_elec = lab
        .execute(Operation::ElectrolyzeWithBattery {
            cell: "water-cell".into(),
            strings: vec![vec!["bat1".into(), "bat2".into(), "bat3".into()]],
            wiring_ohm: 0.05,
            duration_s: 900.0,
            h2_collector: Some("gas-h2".into()),
            o2_collector: Some("gas-o2".into()),
        })
        .unwrap();
    assert!(
        r_elec
            .measurements
            .iter()
            .any(|m| m.instrument == AMMETER && m.unit == Unit::Ampere && m.value > 0.05)
    );
    assert!(
        r_elec
            .measurements
            .iter()
            .any(|m| m.instrument == THERMOMETER && m.unit == Unit::Kelvin)
    );

    // Measure collected gas volumes with gas burette (wet over water -> 2:1 volume ratio within burette bounds!)
    let r_vh2 = lab
        .execute(Operation::MeasureElectroGasVolume {
            gas_lot: "gas-h2".into(),
            wet_over_water: true,
        })
        .unwrap();
    let r_vo2 = lab
        .execute(Operation::MeasureElectroGasVolume {
            gas_lot: "gas-o2".into(),
            wet_over_water: true,
        })
        .unwrap();
    let mh2 = r_vh2
        .measurements
        .iter()
        .find(|m| m.instrument == GAS_BURETTE && m.unit == Unit::CubicMetre)
        .unwrap();
    let mo2 = r_vo2
        .measurements
        .iter()
        .find(|m| m.instrument == GAS_BURETTE && m.unit == Unit::CubicMetre)
        .unwrap();
    let (vh2, vo2) = (mh2.value, mo2.value);
    assert!((vh2 / vo2 - 2.0).abs() < 0.15, "vh2={vh2} vo2={vo2}");
    assert!((vh2 - 2.0 * vo2).abs() <= mh2.maximum_error + 2.0 * mo2.maximum_error);

    // 3. Weigh Daniell Zn anode and Cu cathode before/after discharge
    let w_zn_before = lab
        .execute(Operation::WeighElectroElectrode {
            cell: "bat1".into(),
            side: ElectrodeSide::Anode,
        })
        .unwrap()
        .measurements[0]
        .value;
    let w_cu_before = lab
        .execute(Operation::WeighElectroElectrode {
            cell: "bat1".into(),
            side: ElectrodeSide::Cathode,
        })
        .unwrap()
        .measurements[0]
        .value;
    assert!(w_zn_before < 0.050);
    assert!(w_cu_before > 0.050);

    // 4. Prepare CuSO4 solution from blue vitriol + water and run copper coulometer + power supply
    lab.execute(Operation::PrepareElectroSolution {
        solvent: WATER.into(),
        solvent_kg: 0.250,
        salt: CHALCANTHITE.into(),
        salt_kg: 0.040,
        into: "fresh-cuso4".into(),
    })
    .unwrap();
    lab.execute(Operation::AssembleElectrolysisCell {
        id: "cu-coulometer".into(),
        anode_stock: COPPER_PLATE.into(),
        anode_kg: 0.030,
        cathode_stock: COPPER_PLATE.into(),
        cathode_kg: 0.030,
        bath_stock: CUSO4_1M.into(),
        bath_kg: 0.250,
        area_m2: 1.0e-3,
        gap_m: 0.03,
        stirred: false,
        thermal_mode: ThermalMode::Isothermal,
    })
    .unwrap();
    lab.execute(Operation::ElectrolyzeWithPowerSupply {
        cell: "cu-coulometer".into(),
        drive: ElectrolysisDriveMode::ConstantCurrent { current_a: 0.10 },
        duration_s: 300.0,
        h2_collector: None,
        o2_collector: None,
    })
    .unwrap();
    let w_coul_cat = lab
        .execute(Operation::WeighElectroElectrode {
            cell: "cu-coulometer".into(),
            side: ElectrodeSide::Cathode,
        })
        .unwrap()
        .measurements
        .iter()
        .find(|m| m.instrument == BALANCE && m.unit == Unit::Kilogram)
        .unwrap()
        .value;
    // Q = 30 C -> Δm_Cu ≈ 30 / (2 * F) * 0.063546 ≈ 0.00000988 kg (~9.88 mg)
    let dm_expected = 30.0 / (2.0 * FARADAY_C_PER_MOL) * 0.063546;
    assert!(((w_coul_cat - 0.030) - dm_expected).abs() < 2e-6);

    // Dilute CuSO4 also discharges gas to hood when uncollected (atmosphere exchange balanced)
    lab.execute(Operation::AssembleElectrolysisCell {
        id: "dilute-cu".into(),
        anode_stock: PLATINUM_STRIP.into(),
        anode_kg: 0.015,
        cathode_stock: COPPER_PLATE.into(),
        cathode_kg: 0.020,
        bath_stock: CUSO4_005M.into(),
        bath_kg: 0.250,
        area_m2: 1.0e-3,
        gap_m: 0.03,
        stirred: false,
        thermal_mode: ThermalMode::Isothermal,
    })
    .unwrap();
    let dil_step = lab
        .execute(Operation::ElectrolyzeWithPowerSupply {
            cell: "dilute-cu".into(),
            drive: ElectrolysisDriveMode::ConstantCurrent { current_a: 0.25 },
            duration_s: 60.0,
            h2_collector: None,
            o2_collector: None,
        })
        .unwrap();
    // Redacted player view holds NO backend formulas or Warning::Electro internals
    let view = dil_step.player_view();
    assert!(
        !view
            .notices
            .contains(&PlayerNotice::ReactionHeatUnevaluated)
    );
    assert!(
        dil_step
            .warnings
            .iter()
            .any(|w| matches!(w, Warning::Electro(_)))
    );

    // 5. Qualitative observation & disassembly
    let obs_cell = lab
        .execute(Operation::ObserveElectro {
            target: "bat1".into(),
        })
        .unwrap();
    assert!(matches!(
        obs_cell.observations[0].kind,
        ObservationKind::Electro(ElectroObservation::Cell(cv)) if cv.fresh_copper_deposit
    ));
    let obs_lot = lab
        .execute(Operation::ObserveElectro {
            target: "fresh-cuso4".into(),
        })
        .unwrap();
    assert!(matches!(
        obs_lot.observations[0].kind,
        ObservationKind::Electro(ElectroObservation::Lot(lv))
            if lv.appearance == AppearanceKind::DeepBlueLiquid
                || lv.appearance == AppearanceKind::PaleBlueLiquid
    ));

    lab.execute(Operation::DisassembleElectroCell {
        cell: "bat1".into(),
        anode_out: "used-zn".into(),
        cathode_out: "used-cu".into(),
        anolyte_out: "used-znso4".into(),
        catholyte_out: Some("used-cuso4".into()),
    })
    .unwrap();

    // 6. Discharge standalone parallel bank (bat2 || bat3) & uncalibrated voltmeter notice
    let mut bench_uncal = electro::standard_bench().unwrap();
    bench_uncal
        .instruments
        .get_mut(VOLTMETER)
        .unwrap()
        .calibration = Calibration::Uncalibrated;
    let mut lab_u = Lab::new_electro(bench_uncal, 7).unwrap();
    build_daniell(&mut lab_u, "u1");
    build_daniell(&mut lab_u, "u2");
    let u_ocv_uncal = lab_u
        .execute(Operation::MeasureOpenCircuitVoltage {
            strings: vec![vec!["u1".into()]],
            wiring_ohm: 0.0,
        })
        .unwrap();
    assert!(
        u_ocv_uncal
            .warnings
            .contains(&Warning::UncalibratedInstrument)
    );
    let v_uncal = u_ocv_uncal
        .measurements
        .iter()
        .find(|m| m.instrument == VOLTMETER)
        .unwrap()
        .value;
    assert!(v_uncal > 1.15); // ~1.102 V true OCV + 0.08 V uncalibrated bias

    let uncal_res = lab_u
        .execute(Operation::DischargeDaniellBattery {
            strings: vec![vec!["u1".into()], vec!["u2".into()]],
            wiring_ohm: 0.0,
            load_mode: BatteryLoadMode::ExternalResistor {
                resistance_ohm: 5.0,
            },
            duration_s: 30.0,
        })
        .unwrap();
    assert!(
        uncal_res
            .warnings
            .contains(&Warning::UncalibratedInstrument)
    );
    assert!(
        uncal_res
            .measurements
            .iter()
            .find(|m| m.instrument == AMMETER)
            .unwrap()
            .value
            > 0.12
    );
    lab_u
        .execute(Operation::Calibrate {
            instrument: VOLTMETER.into(),
            systematic_bias: 0.0,
        })
        .unwrap();
    let cal_res = lab_u
        .execute(Operation::MeasureOpenCircuitVoltage {
            strings: vec![vec!["u1".into()]],
            wiring_ohm: 0.0,
        })
        .unwrap();
    // Voltmeter is now calibrated, while ammeter remains uncalibrated until calibrated too.
    let vm = cal_res
        .measurements
        .iter()
        .find(|m| m.instrument == VOLTMETER)
        .unwrap();
    assert_eq!(vm.calibration, Calibration::Calibrated);
    assert!((v_uncal - vm.value - 0.08).abs() < 0.01);

    // 7. Strict replay & prefix replay verification
    let rec = lab.record();
    let replayed = Lab::replay(&rec).unwrap();
    assert_eq!(replayed.state(), lab.state());
    let prefix = Lab::replay_prefix(&rec, 4).unwrap();
    assert_eq!(prefix.state().elapsed_s, rec.steps[3].result.time_s);

    // 8. Non-discharging view check on gas rate
    let mut g_lab = electro_lab(9).unwrap();
    g_lab
        .execute(Operation::AssembleElectrolysisCell {
            id: "w".into(),
            anode_stock: PLATINUM_STRIP.into(),
            anode_kg: 0.010,
            cathode_stock: PLATINUM_STRIP.into(),
            cathode_kg: 0.010,
            bath_stock: H2SO4_1M.into(),
            bath_kg: 0.200,
            area_m2: p.electrolysis_area_m2,
            gap_m: p.electrolysis_gap_m,
            stirred: false,
            thermal_mode: ThermalMode::Isothermal,
        })
        .unwrap();
    g_lab
        .execute(Operation::ElectrolyzeWithPowerSupply {
            cell: "w".into(),
            drive: ElectrolysisDriveMode::ConstantCurrent { current_a: 0.2 },
            duration_s: 30.0,
            h2_collector: None,
            o2_collector: None,
        })
        .unwrap();
    let w_obs = g_lab
        .execute(Operation::ObserveElectro { target: "w".into() })
        .unwrap();
    assert!(matches!(
        w_obs.observations[0].kind,
        ObservationKind::Electro(ElectroObservation::Cell(cv)) if cv.cathode_gas != GasRateKind::None
    ));
}
