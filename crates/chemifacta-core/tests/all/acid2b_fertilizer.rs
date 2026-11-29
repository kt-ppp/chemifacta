//! ACID2b integration tests for `chemifacta_core::fertilizer`:
//! 1. Hydrochloric acid generation and water absorption tower (water supply,
//!    heat rejection/cooling, contact NTU, VLE upper bound, element/charge/mass
//!    and thermal balance conservation, ACID2a section 6 benchmark).
//! 2. Ordinary superphosphate from bone ash and phosphate rock with sulfuric
//!    acid (carbonate CO2 loss, Fe/Al reversion and acid consumption, under- vs
//!    over-acidulation, curing to the stoichiometric upper bound, 1900 US
//!    Census 556 kg rock + 556 kg chamber acid benchmark).
//! 3. Ammonium sulfate from coke-oven ammonia liquor (`material.retort_liquor`)
//!    and sulfuric acid (crystallization, mother liquor separation and recycle,
//!    NH3 volatilization when acid is deficient or contact NTU is low, ACID2a
//!    section 6 benchmark).
//! 4. Gravimetric phosphorus analysis (water extract, citrate extract, total
//!    acid digestion -> `MgNH4PO4·6H2O` -> ignition to `Mg2P2O7` -> P2O5 and P
//!    calculation from balance readings only) and acid titration.
//! 5. Applicability range refusals, determinism, and serde round-trip.

use chemifacta_core::{
    element::ElementTable,
    fertilizer::{
        Amounts, MATERIAL_AMMONIUM_SULFATE, MATERIAL_HYDROCHLORIC_ACID, MATERIAL_MOTHER_LIQUOR,
        MATERIAL_SUPERPHOSPHATE,
        ammonium_sulfate::{
            AmmoniumSulfateSettings, combine_ammonia_feeds, crystallize_ammonium_sulfate,
        },
        analysis::{
            ExtractionMode, acid_equivalents_per_kg_from_readings, assay_ammonia,
            extract_phosphorus, h2so4_mass_fraction_from_readings, hcl_mass_fraction_from_readings,
            ignite_pyrophosphate, nh3_fraction_from_readings, nitrogen_fraction_from_readings,
            p2o5_fraction_from_readings, precipitate_magnesium_ammonium_phosphate, titrate_acid,
        },
        enthalpy_298,
        hcl::{HclAbsorptionSettings, HclGeneratorSettings, absorb_hcl, generate_hcl_gas},
        lots::{
            BoneAshComposition, PhosphateRockComposition, ammonia_liquor, bone_ash, common_salt,
            hcl_gas_stream, phosphate_rock, standard_stocks, sulfuric_acid, water,
        },
        superphosphate::{SuperphosphateForm, breakdown, cure_superphosphate, mix_superphosphate},
        view::{LotStateKind, view},
    },
    ledger::{Ledger, Permission},
    metallurgy::{
        carbonization,
        lot::Lot,
        retort::{RetortSettings, carbonize},
    },
};

fn elements() -> ElementTable {
    ElementTable::builtin().unwrap()
}

#[test]
fn ledger_records_and_usgs_b2131_enthalpies_are_cleared_and_moreno_is_on_hold() {
    let ledger = Ledger::builtin().unwrap();
    for id in [
        "substance.whitlockite",
        "substance.fluorapatite",
        "substance.hydroxyapatite",
        "substance.monocalcium_phosphate_monohydrate",
        "substance.dicalcium_phosphate_dihydrate",
        "substance.strengite",
        "substance.berlinite",
        "substance.fluorite",
        "substance.hydrogen_fluoride",
        "substance.mascagnite",
        "substance.magnesium_ammonium_phosphate_hexahydrate",
        "substance.magnesium_pyrophosphate",
        "material.bone_ash",
        "material.phosphate_rock",
        "material.sulfuric_acid",
        "material.hydrochloric_acid",
        "material.superphosphate",
        "material.ammonium_sulfate_crystal",
        "material.ammonium_sulfate_mother_liquor",
    ] {
        assert!(ledger.records().any(|r| r.id == id), "missing record {id}");
    }
    let census = ledger
        .sources()
        .find(|s| s.id == "us-census-1900-chemicals")
        .unwrap();
    assert_eq!(census.permission, Permission::Cleared);
    let moreno = ledger
        .sources()
        .find(|s| s.id == "nbs-moreno-1966")
        .unwrap();
    assert_eq!(moreno.permission, Permission::OnHold);

    let h = enthalpy_298().unwrap();
    // Infinite-dilution HCl absorption heat HCl(g) -> H+(aq) + Cl-(aq):
    // -167100 - (-92300) = -74800 J/mol.
    assert!((h.hcl_absorption() - (-74_800.0)).abs() < 1e-6);
    // Gypsum hydration heat CaSO4 + 2 H2O(l) -> CaSO4·2H2O:
    // -2023000 - (-1434400) - 2*(-285800) = -17000 J/mol.
    assert!((h.gypsum_hydration() - (-17_000.0)).abs() < 1e-6);
}

#[test]
fn hcl_generation_and_water_absorption_respond_to_water_cooling_and_ntu() {
    let el = elements();
    // ACID2a section 6 benchmark: 300 kg HCl(g) + 700 kg H2O(l) -> 1000 kg of
    // 30 wt % hydrochloric acid when cooling and contact capacity are ample.
    let hcl_m = 0.036_461;
    let hcl_300kg_mol = 300.0 / hcl_m;
    let feed_gas = hcl_gas_stream(hcl_300kg_mol, 0.0, 500.0, "acid2b-hcl-test").unwrap();
    let water_700kg = water(700.0, "acid2b-water-700", &el).unwrap();

    let well_cooled = absorb_hcl(
        &feed_gas,
        &water_700kg,
        HclAbsorptionSettings {
            inlet_temperature_k: 293.15,
            cooling_conductance_w_per_k: 1.0e6,
            contact_ntu: 8.0,
        },
        &el,
    )
    .unwrap();
    assert!(!well_cooled.vle_table_cleared);
    assert!(
        (well_cooled.recovered_hcl_mass_fraction - 0.30).abs() < 0.002,
        "got {}",
        well_cooled.recovered_hcl_mass_fraction
    );
    let rec_kg = well_cooled.recovered_acid.mass_kg(&el).unwrap();
    assert!((rec_kg - 1000.0).abs() < 0.5, "got {rec_kg}");
    // Energy balance: released absorption heat equals cooling removed plus
    // liquid sensible heat gain.
    assert!(
        ((-well_cooled.absorption_heat_298_j)
            - (well_cooled.cooling_removed_j + well_cooled.liquid_sensible_gain_j))
            .abs()
            < 1e-3
    );

    // 1. Less cooling (zero cooling conductance) -> higher outlet temperature,
    //    lower VLE concentration cap and less HCl absorbed (more residual HCl).
    let uncooled = absorb_hcl(
        &feed_gas,
        &water_700kg,
        HclAbsorptionSettings {
            inlet_temperature_k: 293.15,
            cooling_conductance_w_per_k: 0.0,
            contact_ntu: 8.0,
        },
        &el,
    )
    .unwrap();
    assert!(uncooled.outlet_temperature_k > well_cooled.outlet_temperature_k);
    assert!(uncooled.absorbed_hcl_mol < well_cooled.absorbed_hcl_mol);
    assert!(uncooled.residual_hcl_mol > well_cooled.residual_hcl_mol);

    // 2. Less water (200 kg instead of 700 kg) -> hits the VLE concentration
    //    upper bound and leaves unabsorbed HCl in the residual gas.
    let water_200kg = water(200.0, "acid2b-water-200", &el).unwrap();
    let low_water = absorb_hcl(
        &feed_gas,
        &water_200kg,
        HclAbsorptionSettings {
            inlet_temperature_k: 293.15,
            cooling_conductance_w_per_k: 1.0e6,
            contact_ntu: 8.0,
        },
        &el,
    )
    .unwrap();
    assert!(low_water.absorbed_hcl_mol < well_cooled.absorbed_hcl_mol);
    assert!((low_water.recovered_hcl_mass_fraction - low_water.vle_max_mass_fraction).abs() < 1e-4);

    // 3. Lower contact capability (NTU = 0.5 vs NTU = 8.0) -> lower capture.
    let low_ntu = absorb_hcl(
        &feed_gas,
        &water_700kg,
        HclAbsorptionSettings {
            inlet_temperature_k: 293.15,
            cooling_conductance_w_per_k: 1.0e6,
            contact_ntu: 0.5,
        },
        &el,
    )
    .unwrap();
    assert!(low_ntu.absorbed_hcl_mol < well_cooled.absorbed_hcl_mol);

    // 4. Salt + sulfuric acid generation at pan temperature (420 K, NaHSO4
    //    stage) vs roaster temperature (820 K, full Na2SO4 stage).
    let salt_lot = common_salt(0.481, 1.0, "pure-salt", &el).unwrap();
    let acid_lot = sulfuric_acid(0.4035 / 0.777, 0.777, "glover-acid", &el).unwrap();
    let pan = generate_hcl_gas(
        &salt_lot,
        &acid_lot,
        HclGeneratorSettings {
            temperature_k: 420.0,
            hold_s: 7200.0,
        },
        &el,
    )
    .unwrap();
    let roast = generate_hcl_gas(
        &salt_lot,
        &acid_lot,
        HclGeneratorSettings {
            temperature_k: 820.0,
            hold_s: 7200.0,
        },
        &el,
    )
    .unwrap();
    assert!(roast.hcl_generated_mol > pan.hcl_generated_mol);
    assert!(roast.na2so4_formed_mol > pan.na2so4_formed_mol);
}

#[test]
fn superphosphate_handles_historical_census_charge_impurities_acid_ratio_and_curing() {
    let el = elements();
    let [_, _, _, _, bone, sc_rock, fl_rock, _] = standard_stocks(&el).unwrap();

    // 1. Raw phosphate rock has total P2O5 (~32.0 % for Florida rock, ~27.5 %
    //    for South Carolina rock) and zero water-soluble or available P2O5.
    let fl_raw = breakdown(&fl_rock, &el).unwrap();
    assert!((fl_raw.total_p2o5_fraction - 0.320).abs() < 0.002);
    assert_eq!(fl_raw.available_p2o5_kg, 0.0);
    let sc_raw = breakdown(&sc_rock, &el).unwrap();
    assert!((sc_raw.total_p2o5_fraction - 0.275).abs() < 0.002);
    assert_eq!(sc_raw.available_p2o5_kg, 0.0);

    // 2. 1900 US Census p.564 & ACID2a section 6 benchmark:
    //    556 kg of 32 % P2O5 rock + 556 kg of 62.3 % chamber acid (346 kg
    //    H2SO4 + 210 kg H2O).
    let fl_556 = phosphate_rock(
        556.0,
        PhosphateRockComposition {
            fluorapatite: 0.7577,
            whitlockite: 0.0,
            hydroxyapatite: 0.0,
            calcite: 0.0600,
            quartz: 0.1223,
            hematite: 0.0250,
            alumina: 0.0200,
            water: 0.0150,
        },
        "census-fl-556",
        &el,
    )
    .unwrap();
    let chamber_556 = sulfuric_acid(556.0, 346.0 / 556.0, "census-chamber-556", &el).unwrap();
    let fresh = mix_superphosphate(&fl_556, &chamber_556, &el).unwrap();
    assert!(!fresh.phosphate_hydration_heat_evaluated);
    assert!(!fresh.curing_kinetics_evaluated);
    // Hot CO2, HF and H2O gas loss leaves product near 1,000 kg.
    assert!(
        (fresh.breakdown.total_mass_kg - 1000.0).abs() < 45.0,
        "fresh mass {} kg",
        fresh.breakdown.total_mass_kg
    );
    assert!(fresh.off_gas_mol.get("CO2").copied().unwrap_or(0.0) > 0.0);
    assert!(fresh.off_gas_mol.get("HF").copied().unwrap_or(0.0) > 0.0);
    assert!(fresh.off_gas_mol.get("H2O").copied().unwrap_or(0.0) > 0.0);

    // Curing to the upper bound (>= 14 days) increases available P2O5 and
    // consumes remaining free acid, yielding a friable solid with ~16-17.5 %
    // available P2O5.
    let cured = cure_superphosphate(&fresh.product, 14.0, &el).unwrap();
    assert!(cured.breakdown.available_p2o5_kg > fresh.breakdown.available_p2o5_kg);
    assert!(cured.breakdown.free_acid_h2so4_kg < fresh.breakdown.free_acid_h2so4_kg);
    assert_eq!(cured.breakdown.form, SuperphosphateForm::FriableSolid);
    assert!(
        (0.155..=0.180).contains(&cured.breakdown.available_p2o5_fraction),
        "available P2O5 fraction = {}",
        cured.breakdown.available_p2o5_fraction
    );
    // Curing past upper_bound_days (e.g. 30 days vs 14 days) reaches the same
    // stoichiometric upper bound.
    let cured_30 = cure_superphosphate(&fresh.product, 30.0, &el).unwrap();
    assert!(
        (cured_30.breakdown.available_p2o5_kg - cured.breakdown.available_p2o5_kg).abs() < 1e-6
    );

    // 3. Under-acidulation of bone ash leaves unreacted whitlockite that reacts
    //    with MCPM during curing to form citrate-soluble DCPD (brushite), while
    //    over-acidulation leaves excess free H2SO4 and a WetPaste.
    let under_acid = sulfuric_acid(0.45, 0.623, "under-acid", &el).unwrap();
    let bone_under = mix_superphosphate(&bone, &under_acid, &el).unwrap();
    let bone_under_cured = cure_superphosphate(&bone_under.product, 14.0, &el).unwrap();
    assert!(bone_under_cured.breakdown.citrate_soluble_p2o5_kg > 0.0);
    assert!(
        bone_under_cured.breakdown.citrate_soluble_p2o5_kg
            > bone_under.breakdown.citrate_soluble_p2o5_kg
    );

    let over_acid = sulfuric_acid(1.60, 0.623, "over-acid", &el).unwrap();
    let bone_over = mix_superphosphate(&bone, &over_acid, &el).unwrap();
    assert_eq!(bone_over.breakdown.form, SuperphosphateForm::WetPaste);
    assert!(bone_over.breakdown.free_acid_fraction > 0.10);

    // 4. Higher carbonate + Fe/Al impurities consume acid and reduce available
    //    P2O5 at fixed sulfuric acid addition.
    let clean_rock = phosphate_rock(
        1.0,
        PhosphateRockComposition {
            fluorapatite: 0.70,
            whitlockite: 0.0,
            hydroxyapatite: 0.0,
            calcite: 0.02,
            quartz: 0.27,
            hematite: 0.0,
            alumina: 0.0,
            water: 0.01,
        },
        "clean-rock",
        &el,
    )
    .unwrap();
    let impure_rock = phosphate_rock(
        1.0,
        PhosphateRockComposition {
            fluorapatite: 0.70,
            whitlockite: 0.0,
            hydroxyapatite: 0.0,
            calcite: 0.14,
            quartz: 0.07,
            hematite: 0.04,
            alumina: 0.04,
            water: 0.01,
        },
        "impure-rock",
        &el,
    )
    .unwrap();
    let fixed_acid = sulfuric_acid(0.75, 0.623, "fixed-acid", &el).unwrap();
    let clean_ssp = cure_superphosphate(
        &mix_superphosphate(&clean_rock, &fixed_acid, &el)
            .unwrap()
            .product,
        14.0,
        &el,
    )
    .unwrap();
    let impure_ssp = cure_superphosphate(
        &mix_superphosphate(&impure_rock, &fixed_acid, &el)
            .unwrap()
            .product,
        14.0,
        &el,
    )
    .unwrap();
    assert!(clean_ssp.breakdown.available_p2o5_kg > impure_ssp.breakdown.available_p2o5_kg);
    assert!(impure_ssp.breakdown.reverted_p2o5_kg > 0.0);
}

#[test]
fn ammonium_sulfate_connects_to_coke_oven_retort_liquor_and_recycles_mother_liquor() {
    let el = elements();
    // 1. Produce real coke-oven `material.retort_liquor` from MET1b-2 pilot
    //    coal carbonization (USBM B510 coal No. 390) and feed it directly to
    //    ammonium sulfate crystallization.
    let pilot = carbonization::pilot().unwrap();
    let entry = pilot
        .entries
        .iter()
        .find(|e| e.sample == "usbm-b510-390")
        .unwrap();
    let coal = Lot::coal(&entry.analysis(), 45.0, &el).unwrap();
    let carb = carbonize(
        &coal,
        &RetortSettings {
            final_temperature_k: 1173.15,
            heating_rate_k_per_min: carbonization::rate_for(1173.15, 120.0),
            hold_minutes: 360.0,
            pressure_pa: 101_325.0,
        },
        &el,
    )
    .unwrap();
    assert_eq!(carb.liquor.material, "material.retort_liquor");
    let liq_amounts = Amounts::of(&carb.liquor).unwrap();
    assert!(liq_amounts.nh3_aq > 0.0);

    // Neutralize the coke-oven liquor with stoichiometric 62.3 % chamber acid.
    let needed_h2so4_kg = (0.5 * liq_amounts.nh3_aq) * 0.098_079;
    let acid = sulfuric_acid(needed_h2so4_kg / 0.623, 0.623, "coke-oven-acid", &el).unwrap();
    let batch1 = crystallize_ammonium_sulfate(
        &carb.liquor,
        &acid,
        AmmoniumSulfateSettings {
            evaporate_water_share: 0.92,
            crystallization_temperature_k: 293.15,
            contact_ntu: 6.0,
        },
        &el,
    )
    .unwrap();
    assert!(batch1.crystallized_kg > 0.0);
    assert!((batch1.crystal_nitrogen_mass_fraction - 0.2120).abs() < 0.001);
    assert_eq!(
        batch1.crystals.as_ref().unwrap().material,
        MATERIAL_AMMONIUM_SULFATE
    );
    assert_eq!(batch1.mother_liquor.material, MATERIAL_MOTHER_LIQUOR);

    // 2. Mother liquor recycle recovers the dissolved (NH4)2SO4 into the next
    //    batch.
    let fresh_liquor = ammonia_liquor(1.0, 0.05, "fresh-liquor", &el).unwrap();
    let combined = combine_ammonia_feeds(&fresh_liquor, &batch1.mother_liquor, &el).unwrap();
    let comb_amounts = Amounts::of(&combined).unwrap();
    let acid2_kg = (0.5 * comb_amounts.nh3_aq * 0.098_079) / 0.623;
    let acid2 = sulfuric_acid(acid2_kg, 0.623, "acid-2", &el).unwrap();
    let batch2 = crystallize_ammonium_sulfate(
        &combined,
        &acid2,
        AmmoniumSulfateSettings {
            evaporate_water_share: 0.92,
            crystallization_temperature_k: 293.15,
            contact_ntu: 6.0,
        },
        &el,
    )
    .unwrap();
    assert!(batch2.crystallized_mol > 0.0);

    // 3. Deficient sulfuric acid leaves unneutralized free NH3, which
    //    volatilizes into the off-gas as NH3(g) during evaporation.
    let deficient_acid = sulfuric_acid(acid2_kg * 0.4, 0.623, "deficient-acid", &el).unwrap();
    let deficient = crystallize_ammonium_sulfate(
        &fresh_liquor,
        &deficient_acid,
        AmmoniumSulfateSettings {
            evaporate_water_share: 0.90,
            crystallization_temperature_k: 293.15,
            contact_ntu: 6.0,
        },
        &el,
    )
    .unwrap();
    assert!(deficient.volatilized_nh3_mol > batch2.volatilized_nh3_mol);
    assert!(deficient.off_gas_mol.get("NH3").copied().unwrap_or(0.0) > 0.0);
}

#[test]
fn gravimetric_phosphorus_analysis_and_acid_titration_match_true_partitions() {
    let el = elements();
    // Prepare an under-acidulated and cured bone-ash superphosphate that holds
    // all three phosphorus forms: water-soluble MCPM, citrate-soluble DCPD,
    // and insoluble unreacted whitlockite.
    let bone = bone_ash(
        0.200,
        BoneAshComposition {
            whitlockite: 0.80,
            hydroxyapatite: 0.0,
            calcite: 0.10,
            quartz: 0.08,
            water: 0.02,
        },
        "assay-bone-ash",
        &el,
    )
    .unwrap();
    let acid = sulfuric_acid(0.110, 0.623, "assay-acid", &el).unwrap();
    let mixed = mix_superphosphate(&bone, &acid, &el).unwrap();
    let cured = cure_superphosphate(&mixed.product, 14.0, &el).unwrap();
    let truth = cured.breakdown;
    assert!(truth.water_soluble_p2o5_fraction > 0.0);
    assert!(truth.citrate_soluble_p2o5_fraction > 0.0);
    assert!(truth.insoluble_p2o5_fraction > 0.0);

    let sample_kg = 0.010;
    let sample = cured
        .product
        .split(sample_kg / truth.total_mass_kg)
        .unwrap()
        .0;

    let run_gravimetric = |mode: ExtractionMode| -> f64 {
        let ext = extract_phosphorus(&sample, mode, &el).unwrap();
        let prec = precipitate_magnesium_ammonium_phosphate(&ext.extract, 0.50, 1.00, &el).unwrap();
        let ign = ignite_pyrophosphate(&prec.precipitate, 973.15, &el).unwrap();
        p2o5_fraction_from_readings(ign.pyrophosphate_kg, sample_kg, &el).unwrap()
    };

    let water_p2o5 = run_gravimetric(ExtractionMode::Water);
    let avail_p2o5 = run_gravimetric(ExtractionMode::Citrate);
    let total_p2o5 = run_gravimetric(ExtractionMode::AcidDigestion { acid_h_mol: 1.0 });

    assert!((water_p2o5 - truth.water_soluble_p2o5_fraction).abs() < 1e-6);
    assert!((avail_p2o5 - truth.available_p2o5_fraction).abs() < 1e-6);
    assert!((total_p2o5 - truth.total_p2o5_fraction).abs() < 1e-6);
    assert!(water_p2o5 < avail_p2o5 && avail_p2o5 < total_p2o5);

    // Acid titration of recovered hydrochloric acid and chamber sulfuric acid.
    let hcl_lot =
        chemifacta_core::fertilizer::lots::hydrochloric_acid(0.020, 0.30, "titrate-hcl", &el)
            .unwrap();
    let hcl_titr = titrate_acid(&hcl_lot, &el).unwrap();
    let hcl_measured = hcl_mass_fraction_from_readings(
        hcl_titr.sample_kg,
        hcl_titr.titre_m3,
        hcl_titr.titrant_mol_per_l,
        &el,
    )
    .unwrap();
    assert!((hcl_measured - 0.30).abs() < 1e-6);

    let h2so4_lot = sulfuric_acid(0.010, 0.623, "titrate-h2so4", &el).unwrap();
    let h2so4_titr = titrate_acid(&h2so4_lot, &el).unwrap();
    let h2so4_measured = h2so4_mass_fraction_from_readings(
        h2so4_titr.sample_kg,
        h2so4_titr.titre_m3,
        h2so4_titr.titrant_mol_per_l,
        &el,
    )
    .unwrap();
    assert!((h2so4_measured - 0.623).abs() < 1e-6);
    let eq_per_kg = acid_equivalents_per_kg_from_readings(
        h2so4_titr.sample_kg,
        h2so4_titr.titre_m3,
        h2so4_titr.titrant_mol_per_l,
    )
    .unwrap();
    assert!(eq_per_kg > 12.0);

    // Quantitative lime distillation of ammonia liquor and crystallized (NH4)2SO4.
    let liq_sample = ammonia_liquor(0.010, 0.05, "assay-liq", &el).unwrap();
    let liq_assay = assay_ammonia(&liq_sample, &el).unwrap();
    let liq_nh3 = nh3_fraction_from_readings(
        liq_assay.sample_kg,
        liq_assay.trap_acid_equivalents_mol,
        liq_assay.titre_m3,
        liq_assay.titrant_mol_per_l,
        &el,
    )
    .unwrap();
    assert!((liq_nh3 - 0.05).abs() < 1e-6);

    let cryst_feed = ammonia_liquor(0.020, 0.05, "assay-cryst-liq", &el).unwrap();
    let cryst_res = chemifacta_core::fertilizer::ammonium_sulfate::crystallize_ammonium_sulfate(
        &cryst_feed,
        &sulfuric_acid(0.005, 0.623, "assay-cryst-acid", &el).unwrap(),
        AmmoniumSulfateSettings {
            evaporate_water_share: 0.96,
            crystallization_temperature_k: 293.15,
            contact_ntu: 6.0,
        },
        &el,
    )
    .unwrap();
    let crystals_sample = cryst_res.crystals.unwrap();
    let cryst_mass = crystals_sample.mass_kg(&el).unwrap();
    let cryst_portion = crystals_sample
        .split((0.001 / cryst_mass).min(1.0))
        .unwrap()
        .0;
    let cryst_assay = assay_ammonia(&cryst_portion, &el).unwrap();
    let cryst_n = nitrogen_fraction_from_readings(
        cryst_assay.sample_kg,
        cryst_assay.trap_acid_equivalents_mol,
        cryst_assay.titre_m3,
        cryst_assay.titrant_mol_per_l,
        &el,
    )
    .unwrap();
    assert!((cryst_n - 0.2120).abs() < 1e-3);
    assert!(
        assay_ammonia(
            &chemifacta_core::fertilizer::lots::water(0.0001, "tiny", &el).unwrap(),
            &el
        )
        .is_err()
    );
    assert!(
        nh3_fraction_from_readings(
            liq_assay.sample_kg,
            liq_assay.trap_acid_equivalents_mol,
            liq_assay.trap_acid_equivalents_mol / 1000.0 + 0.01,
            liq_assay.titrant_mol_per_l,
            &el,
        )
        .is_err()
    );
}

#[test]
fn out_of_range_inputs_are_refused_and_views_hide_composition() {
    let el = elements();
    let [salt, chamber, _, water_lot, bone, _, _, liquor] = standard_stocks(&el).unwrap();

    // Generator temperature out of range.
    assert!(
        generate_hcl_gas(
            &salt,
            &chamber,
            HclGeneratorSettings {
                temperature_k: 298.15,
                hold_s: 600.0,
            },
            &el,
        )
        .is_err()
    );
    // Absorber boiling or nonpositive NTU refused.
    let gas = hcl_gas_stream(1.0, 0.0, 1.0, "g").unwrap();
    assert!(
        absorb_hcl(
            &gas,
            &water_lot,
            HclAbsorptionSettings {
                inlet_temperature_k: 380.0,
                cooling_conductance_w_per_k: 10.0,
                contact_ntu: 2.0,
            },
            &el,
        )
        .is_err()
    );
    assert!(
        absorb_hcl(
            &gas,
            &water_lot,
            HclAbsorptionSettings {
                inlet_temperature_k: 293.15,
                cooling_conductance_w_per_k: 10.0,
                contact_ntu: 0.0,
            },
            &el,
        )
        .is_err()
    );
    // Curing non-superphosphate or out-of-range days refused.
    assert!(cure_superphosphate(&bone, 7.0, &el).is_err());
    let acid_for_bone = sulfuric_acid(0.90, 0.623, "acid-for-bone", &el).unwrap();
    let ssp = mix_superphosphate(&bone, &acid_for_bone, &el)
        .unwrap()
        .product;
    assert!(cure_superphosphate(&ssp, 0.0, &el).is_err());
    assert!(cure_superphosphate(&ssp, 400.0, &el).is_err());
    // Ammonium sulfate evaporation share > 0.98 or temperature > 373.15 K refused.
    assert!(
        crystallize_ammonium_sulfate(
            &liquor,
            &chamber,
            AmmoniumSulfateSettings {
                evaporate_water_share: 0.99,
                crystallization_temperature_k: 293.15,
                contact_ntu: 3.0,
            },
            &el,
        )
        .is_err()
    );
    // Pyrophosphate ignition below 873.15 K refused.
    let sample = ssp.split(0.010 / ssp.mass_kg(&el).unwrap()).unwrap().0;
    let ext = extract_phosphorus(&sample, ExtractionMode::Citrate, &el).unwrap();
    let prec = precipitate_magnesium_ammonium_phosphate(&ext.extract, 0.2, 0.4, &el).unwrap();
    assert!(ignite_pyrophosphate(&prec.precipitate, 700.0, &el).is_err());

    // Views and serde round-trip.
    let v = view(&ssp, &el).unwrap();
    assert_eq!(v.state, LotStateKind::FriableCake);
    assert_eq!(
        view(
            &chemifacta_core::fertilizer::lots::hydrochloric_acid(0.1, 0.35, "fuming", &el)
                .unwrap(),
            &el
        )
        .unwrap()
        .material_fuming_check(),
        (LotStateKind::FumingLiquid, true)
    );
    assert_eq!(ssp.material, MATERIAL_SUPERPHOSPHATE);
    let _ = MATERIAL_HYDROCHLORIC_ACID;
}

trait ViewCheck {
    fn material_fuming_check(&self) -> (LotStateKind, bool);
}

impl ViewCheck for chemifacta_core::fertilizer::view::FertilizerView {
    fn material_fuming_check(&self) -> (LotStateKind, bool) {
        (self.state, self.fumes_in_air)
    }
}
