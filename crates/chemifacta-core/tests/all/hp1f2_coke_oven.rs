//! HP1f-2b: coke-oven gas cryogenic separation (docs/process/HP1f-2.md,
//! TOM25 Castrop-Rauxel, Greenwood pp.168-174).

use chemifacta_core::{
    high_pressure::{
        ATM_PA, Gas, GasCharge, HpError, Refusal,
        coke_oven::{
            SeparateSettings, ammonia_wash, dry_co_fraction, henry_pa, raw_coke_oven_gas, separate,
            stp_m3, synthesis_grade, water_wash,
        },
        coke_oven_eos::{self, C2H4, C2H6, CH4, Mix, N},
        coke_oven_params::coke_oven_params,
        eos::critical,
        purification::{DryingAgent, dry},
        synthesis::{CatalystKind, ConverterSettings, convert},
        thermo::{MINIMUM_K, thermo},
    },
    ledger::Ledger,
};

const C: f64 = 273.15;

#[test]
fn nasa_and_ict_data_for_ethylene_ethane_and_h2s_are_consistent() {
    let ledger = Ledger::builtin().unwrap();
    let th = thermo().unwrap();
    for (gas, slug) in [
        (Gas::Ethylene, "ethylene"),
        (Gas::Ethane, "ethane"),
        (Gas::HydrogenSulfide, "hydrogen_sulfide"),
    ] {
        let hf = ledger
            .property(&format!("cokeoven.nasa.{slug}.formation_enthalpy"))
            .unwrap()
            .values[0];
        let pt = th.ideal(gas, 298.15).unwrap();
        assert!((pt.h - hf).abs() < 1.0, "{slug}: {} vs {hf}", pt.h);
        let lo = th.ideal(gas, 1000.0).unwrap();
        let hi = th.ideal(gas, 1000.0 + 1e-6).unwrap();
        assert!((lo.h - hi.h).abs() < 1.0, "{slug} 1000 K continuity");
    }
    let crit = critical().unwrap();
    assert!((crit[&Gas::Ethylene].temperature_k - (9.7 + C)).abs() < 1e-9);
    assert!((crit[&Gas::Ethane].temperature_k - (32.1 + C)).abs() < 1e-9);
    assert!((crit[&Gas::HydrogenSulfide].temperature_k - (100.4 + C)).abs() < 1e-9);

    // Pure boiling points at 1 atm from PR EOS vs ICT III normal boiling points.
    let eos = coke_oven_eos::model().unwrap();
    let mut c2h4 = [0.0; N];
    c2h4[C2H4] = 1.0;
    let tb_c2h4 = coke_oven_eos::bubble_temperature(eos, &c2h4, ATM_PA).unwrap();
    assert!((tb_c2h4 - (C - 103.8)).abs() < 2.0, "C2H4 Tb {tb_c2h4} K");
    let mut c2h6 = [0.0; N];
    c2h6[C2H6] = 1.0;
    let tb_c2h6 = coke_oven_eos::bubble_temperature(eos, &c2h6, ATM_PA).unwrap();
    assert!((tb_c2h6 - (C - 88.62)).abs() < 2.0, "C2H6 Tb {tb_c2h6} K");
    let mut ch4 = [0.0; N];
    ch4[CH4] = 1.0;
    let tb_ch4 = coke_oven_eos::bubble_temperature(eos, &ch4, ATM_PA).unwrap();
    assert!((tb_ch4 - (C - 161.5)).abs() < 2.0, "CH4 Tb {tb_ch4} K");
    // H2S aqueous Henry constant at 25 C matches ICT p.259 (4.138e5 mmHg).
    let kh = henry_pa(Gas::HydrogenSulfide, C + 25.0).unwrap();
    assert!((kh / 133.322_387_415 - 413_800.0).abs() < 10.0);
}

fn washed_and_dried(mol: f64, p_atm: f64) -> (GasCharge, f64) {
    let raw = raw_coke_oven_gas(mol, C + 20.0).unwrap();
    // TOM25 ratio: ~100 m3 water / 8,000 m3 gas -> ~15.6 mol H2O / mol gas.
    let water_mol = 15.6 * mol;
    let ww = water_wash(&raw, p_atm * ATM_PA, C + 15.0, water_mol).unwrap();
    // TOM25 ratio: ~10 m3 3% NH3 water / 8,000 m3 gas -> ~0.028 kg / mol gas.
    let aw = ammonia_wash(&ww.gas, 0.03 * mol, C + 20.0).unwrap();
    let dr = dry(&aw.gas, DryingAgent::CausticSoda, 0.05 * mol).unwrap();
    (dr.gas, ww.net_electric_j())
}

#[test]
fn tom25_flow_produces_synthesis_grade_hydrogen_and_cuts() {
    let feed_mol = 100.0;
    let (dry_feed, wash_electric_j) = washed_and_dried(feed_mol, 25.0);
    let sep = separate(
        &dry_feed,
        &SeparateSettings {
            flow_mol_s: 10.0,
            ethylene_k: C - 110.0,
            methane_k: C - 180.0,
            wash_k: C - 205.0,
            wash_stages: 8,
            liquid_nitrogen_mol: 4.0,
            expand_hydrogen: true,
            precool: false,
        },
    )
    .unwrap();

    // Ethylene cut contains C2H4, CH4, C2H6; methane cut is mostly CH4.
    assert!(sep.ethylene_cut.amounts.fraction(Gas::Ethylene) > 0.40);
    assert!(sep.methane_cut.amounts.fraction(Gas::Methane) > 0.65);
    // Hydrogen matches Greenwood pp.168-174 (97-97.5 %) and CO < 0.02 %.
    assert!(
        sep.hydrogen_purity > 0.96 && sep.hydrogen_purity < 0.99,
        "H2 purity {}",
        sep.hydrogen_purity
    );
    assert!(
        sep.hydrogen_recovery > 0.97,
        "H2 recovery {}",
        sep.hydrogen_recovery
    );
    assert!(
        synthesis_grade(&sep.hydrogen),
        "CO {}",
        sep.hydrogen_co_fraction
    );
    assert!(dry_co_fraction(&sep.hydrogen) < 2.0e-4);
    assert!(sep.warm_approach_k >= 2.0);
    assert!(sep.minimum_approach_k >= 0.0);

    // TOM25 comparison: ~300 kWh / 1,000 m3 coke-oven gas (wash + compression
    // is ~180-220 kWh before air separation for LN2).
    let kwh_per_1000_m3 = (wash_electric_j / 3.6e6) / (stp_m3(feed_mol) / 1000.0);
    assert!(
        (120.0..=320.0).contains(&kwh_per_1000_m3),
        "wash+compression kWh/1000m3 = {kwh_per_1000_m3}"
    );

    // Purified hydrogen + nitrogen makes ammonia over fused iron at 200 atm.
    let n2_needed = (sep.hydrogen.amounts.hydrogen / 3.0 - sep.hydrogen.amounts.nitrogen).max(0.0);
    let mut synth_mix = sep.hydrogen.amounts;
    synth_mix.nitrogen += n2_needed;
    let conv = convert(
        &synth_mix,
        200.0 * ATM_PA,
        &ConverterSettings {
            bed_k: C + 475.0,
            catalyst: CatalystKind::FusedIron,
            space_velocity_per_h: 10_000.0,
        },
    )
    .unwrap();
    assert!(conv.outlet.fraction(Gas::Ammonia) > 0.08);
}

#[test]
fn impurities_freezing_and_cold_short_are_refused() {
    let raw = raw_coke_oven_gas(50.0, C + 20.0).unwrap();
    let ww = water_wash(&raw, 25.0 * ATM_PA, C + 15.0, 500.0).unwrap();
    let default_s = SeparateSettings {
        flow_mol_s: 5.0,
        ethylene_k: C - 110.0,
        methane_k: C - 180.0,
        wash_k: C - 205.0,
        wash_stages: 8,
        liquid_nitrogen_mol: 2.0,
        expand_hydrogen: true,
        precool: false,
    };
    // Water-washed gas still has CO2 > 1e-5 -> refused.
    assert!(matches!(
        separate(&ww.gas, &default_s),
        Err(HpError::Refused(Refusal::CarbonDioxide))
    ));
    // Ammonia-washed but wet gas -> refused (water freezes).
    let aw = ammonia_wash(&ww.gas, 2.0, C + 20.0).unwrap();
    assert!(matches!(
        separate(&aw.gas, &default_s),
        Err(HpError::Refused(Refusal::WaterFreezes))
    ));
    // Dried with too little ammonia wash -> H2S remains -> refused.
    let aw_short = ammonia_wash(&ww.gas, 0.01, C + 20.0).unwrap();
    let dr_short = dry(&aw_short.gas, DryingAgent::CausticSoda, 5.0).unwrap();
    assert!(matches!(
        separate(&dr_short.gas, &default_s),
        Err(HpError::Refused(
            Refusal::CarbonDioxide | Refusal::HydrogenSulfide
        ))
    ));

    let (dry_feed, _) = washed_and_dried(50.0, 25.0);
    // Below nitrogen freezing point (63.15 K) is refused.
    let mut frozen = default_s;
    frozen.wash_k = C - 220.0;
    assert!(matches!(
        separate(&dry_feed, &frozen),
        Err(HpError::Refused(Refusal::TemperatureRange))
    ));
    // Too little LN2 without expander at low flow (high heat leak) -> ColdShort.
    let (dry_low_p, _) = washed_and_dried(50.0, 15.0);
    let mut cold_short = default_s;
    cold_short.flow_mol_s = 0.002;
    cold_short.liquid_nitrogen_mol = 0.75;
    cold_short.wash_k = 64.5;
    cold_short.expand_hydrogen = false;
    let res = separate(&dry_low_p, &cold_short);
    assert!(
        matches!(res, Err(HpError::Refused(Refusal::ColdShort))),
        "got {res:?}"
    );
}

#[test]
fn separation_is_deterministic_and_params_keep_kij_zero_provisional() {
    let p = coke_oven_params().unwrap();
    assert_eq!(p.equilibrium.kij_hydrogen_nitrogen, 0.0);
    assert_eq!(p.equilibrium.kij_hydrogen_methane, 0.0);
    assert_eq!(p.equilibrium.kij_hydrogen_carbon_monoxide, 0.0);
    let _ = MINIMUM_K;
    let _ = Mix::default();
    let (dry_feed, _) = washed_and_dried(40.0, 25.0);
    let s = SeparateSettings {
        flow_mol_s: 4.0,
        ethylene_k: C - 110.0,
        methane_k: C - 180.0,
        wash_k: C - 205.0,
        wash_stages: 8,
        liquid_nitrogen_mol: 1.6,
        expand_hydrogen: true,
        precool: false,
    };
    let a = separate(&dry_feed, &s).unwrap();
    let b = separate(&dry_feed, &s).unwrap();
    assert_eq!(a, b);
}
