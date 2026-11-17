use chemifacta_core::{
    brine::{
        BRINE_IONIC_STRENGTH_CUTOFF_MOL_PER_KG, dissolve_evaporite_solids,
        partition_supersaturated_brine,
    },
    mixture::Mixture,
    species::Phase,
    units::{AmountOfSubstance, Temperature},
};
use chemifacta_process::{
    MolarFlow, ProcessError, ProcessModel, Scale, Stream,
    salt::{
        SaltSettings, SaltworksClimate, SaltworksResult, SaltworksSettings, evaluate_saltworks,
        metrics, preconcentration_before_halite, trace_evaporation_sequence,
    },
};

fn add_g(model: &ProcessModel, stream: &mut Stream, formula: &str, phase: Phase, grams: f64) {
    let sp = model.species(formula, phase).unwrap();
    let mw = sp.formula().molar_mass(&model.elements).unwrap().0;
    let mol = grams * 0.001 / mw;
    let prev = stream.rates.amount(&sp).0;
    stream.set_flow(sp, MolarFlow(prev + mol)).unwrap();
}

/// Regional brine compositions derived from `data/world/seawater.toml`, `data/planet/planet.toml`,
/// `data/world/region.toml`, and `chemifacta_world::generation` (nominal per 1 kg solvent H2O).
struct RegionCase {
    region: u8,
    name: &'static str,
    climate: SaltworksClimate,
    feed_g_per_kg_h2o: Vec<(&'static str, f64)>,
}

fn region_cases() -> Vec<RegionCase> {
    vec![
        RegionCase {
            region: 1,
            name: "R1 salt_lake_basin",
            climate: SaltworksClimate {
                annual_evaporation_mm: 1250.0,
                annual_precipitation_mm: 280.0,
                ambient_temperature_k: Temperature(292.15),
            },
            // E=1250, P=280 -> conc=892; geology: Vol 0.28, SS 0.21, Evap 0.11, Carb 0.07
            feed_g_per_kg_h2o: vec![
                ("NaCl", 51.7),
                ("MgCl2", 18.7),
                ("CaCl2", 10.7),
                ("Na2SO4", 14.3),
            ],
        },
        RegionCase {
            region: 2,
            name: "R2 coastal_port (seawater)",
            climate: SaltworksClimate {
                annual_evaporation_mm: 1000.0,
                annual_precipitation_mm: 700.0,
                ambient_temperature_k: Temperature(287.15),
            },
            // Exact data/world/seawater.toml (Millero et al. 2008)
            feed_g_per_kg_h2o: vec![
                ("NaCl", 24.802),
                ("MgCl2", 5.212),
                ("CaCl2", 1.183),
                ("KCl", 0.789),
                ("Na2SO4", 4.157),
            ],
        },
        RegionCase {
            region: 3,
            name: "R3 coal_iron_hills",
            climate: SaltworksClimate {
                annual_evaporation_mm: 1000.0,
                annual_precipitation_mm: 420.0,
                ambient_temperature_k: Temperature(285.15),
            },
            // E=1000, P=420 -> conc=476; geology: Coal 0.33, SS 0.26, Evap 0.09, Carb 0.06
            feed_g_per_kg_h2o: vec![
                ("NaCl", 29.5),
                ("MgCl2", 2.4),
                ("CaCl2", 5.2),
                ("Na2SO4", 6.7),
            ],
        },
        RegionCase {
            region: 6,
            name: "R6 arid_plateau (seed 8141 raw stock)",
            climate: SaltworksClimate {
                annual_evaporation_mm: 1800.0,
                annual_precipitation_mm: 120.0,
                ambient_temperature_k: Temperature(284.15),
            },
            // Seed 8141 generated R6 total stock per kg H2O (requires supersaturated partition)
            feed_g_per_kg_h2o: vec![
                ("NaCl", 7864.1),
                ("MgCl2", 1387.8),
                ("CaCl2", 385.5),
                ("Na2SO4", 2235.9),
            ],
        },
    ]
}

fn stream_from_spec(
    model: &ProcessModel,
    temp: Temperature,
    water_kg_s: f64,
    salts_g_per_kg_h2o: &[(&str, f64)],
) -> Stream {
    let mut s = model.empty_stream();
    s.temperature = temp;
    add_g(model, &mut s, "H2O", Phase::Liquid, 1000.0 * water_kg_s);
    for &(f, g) in salts_g_per_kg_h2o {
        add_g(model, &mut s, f, Phase::Aqueous, g * water_kg_s);
    }
    s.rates = dissolve_evaporite_solids(&s.rates, &model.elements).unwrap();
    s
}

fn assert_saltworks_invariants(model: &ProcessModel, res: &SaltworksResult, label: &str) {
    let bal = res.balance(model).unwrap();
    assert!(bal.closes(1e-8, 1e-8), "{label} balance failed: {bal:?}");
    assert!(
        res.final_mother_liquor_ionic_strength <= BRINE_IONIC_STRENGTH_CUTOFF_MOL_PER_KG + 1e-9,
        "{label} exceeded I_cut: {}",
        res.final_mother_liquor_ionic_strength
    );
    assert!(res.pond_area_m2.is_finite() && res.pond_area_m2 >= 0.0);
    assert!(res.fuel.0.is_finite() && res.fuel.0 >= 0.0);
}

#[test]
fn conservation_determinism_and_scale_independence() {
    let model = ProcessModel::builtin().unwrap();
    let cases = region_cases();
    let r2 = &cases[1];
    let feed = stream_from_spec(
        &model,
        r2.climate.ambient_temperature_k,
        1.0,
        &r2.feed_g_per_kg_h2o,
    );

    let mut base = None;
    for scale in [Scale::Lab, Scale::Pilot, Scale::Industry] {
        let mut s =
            SaltworksSettings::improved_for(&model, &feed, &r2.climate, scale, 0.85, "coal")
                .unwrap();
        s.pan_temperature_k = Temperature(348.15);
        let a = evaluate_saltworks(&model, &feed, &s, &r2.climate).unwrap();
        let b = evaluate_saltworks(&model, &feed, &s, &r2.climate).unwrap();
        assert_eq!(a, b, "non-deterministic result at {scale:?}");
        assert_saltworks_invariants(&model, &a, "scale_check");

        if let Some(prev) = &base {
            let p: &SaltworksResult = prev;
            assert_eq!(p.product.rates, a.product.rates);
            assert_eq!(p.bittern.rates, a.bittern.rates);
            assert_eq!(p.pond_area_m2.to_bits(), a.pond_area_m2.to_bits());
            assert_eq!(p.fuel.0.to_bits(), a.fuel.0.to_bits());
            assert_eq!(p.assay, a.assay);
        } else {
            base = Some(a);
        }
    }

    // Extensive quantities scale linearly with throughput while intensive properties stay invariant.
    let feed_2x = stream_from_spec(
        &model,
        r2.climate.ambient_temperature_k,
        2.5,
        &r2.feed_g_per_kg_h2o,
    );
    let s1 =
        SaltworksSettings::improved_for(&model, &feed, &r2.climate, Scale::Industry, 0.85, "coal")
            .unwrap();
    let s2 = SaltworksSettings::improved_for(
        &model,
        &feed_2x,
        &r2.climate,
        Scale::Industry,
        0.85,
        "coal",
    )
    .unwrap();
    let r_1 = evaluate_saltworks(&model, &feed, &s1, &r2.climate).unwrap();
    let r_2 = evaluate_saltworks(&model, &feed_2x, &s2, &r2.climate).unwrap();
    assert!((r_2.pond_area_m2 / r_1.pond_area_m2 - 2.5).abs() < 1e-6);
    assert!((r_2.fuel.0 / r_1.fuel.0 - 2.5).abs() < 1e-6);
    assert!(
        (r_2.product.mass_flow(&model).unwrap().0 / r_1.product.mass_flow(&model).unwrap().0 - 2.5)
            .abs()
            < 1e-6
    );
    assert!(
        (r_2.assay.as_ref().unwrap().dry_basis.purity
            - r_1.assay.as_ref().unwrap().dry_basis.purity)
            .abs()
            < 1e-9
    );
}

#[test]
fn extreme_operating_limits_and_boundaries() {
    let model = ProcessModel::builtin().unwrap();
    let cases = region_cases();
    let r1 = &cases[0];
    let r2 = &cases[1];
    let feed_r1 = stream_from_spec(
        &model,
        r1.climate.ambient_temperature_k,
        1.0,
        &r1.feed_g_per_kg_h2o,
    );
    let feed_r2 = stream_from_spec(
        &model,
        r2.climate.ambient_temperature_k,
        1.0,
        &r2.feed_g_per_kg_h2o,
    );

    // 1. Zero evaporation (preconc=0, cryst=0, dry=0)
    let mut s_zero =
        SaltworksSettings::traditional_for(&model, &feed_r2, Scale::Lab, "coal").unwrap();
    s_zero.preconcentration_water_removal_fraction = 0.0;
    s_zero.crystallization_water_removal_fraction = 0.0;
    s_zero.drying_fraction = 0.0;
    let res_zero = evaluate_saltworks(&model, &feed_r2, &s_zero, &r2.climate).unwrap();
    assert_saltworks_invariants(&model, &res_zero, "evap=0");
    assert_eq!(res_zero.total_evaporated_water_kg_s, 0.0);
    assert_eq!(res_zero.pond_area_m2, 0.0);
    assert_eq!(res_zero.fuel.0, 0.0);
    assert_eq!(res_zero.product.mass_flow(&model).unwrap().0, 0.0);
    assert!(res_zero.assay.is_none());

    // 2. Zero wash vs active wash (continuous purification)
    let mut s_no_wash =
        SaltworksSettings::traditional_for(&model, &feed_r2, Scale::Pilot, "coal").unwrap();
    s_no_wash.wash_water_per_solid_mass = 0.0;
    let res_no_wash = evaluate_saltworks(&model, &feed_r2, &s_no_wash, &r2.climate).unwrap();
    assert_saltworks_invariants(&model, &res_no_wash, "wash=0");
    assert_eq!(res_no_wash.wash_water.mass_flow(&model).unwrap().0, 0.0);
    assert_eq!(res_no_wash.wash_effluent.mass_flow(&model).unwrap().0, 0.0);

    let mut s_wash = s_no_wash.clone();
    s_wash.wash_water_per_solid_mass = 0.30;
    let res_wash = evaluate_saltworks(&model, &feed_r2, &s_wash, &r2.climate).unwrap();
    assert_saltworks_invariants(&model, &res_wash, "wash=0.30");
    assert!(res_wash.wash_effluent.mass_flow(&model).unwrap().0 > 0.0);
    assert!(
        res_wash.assay.as_ref().unwrap().dry_basis.purity
            > res_no_wash.assay.as_ref().unwrap().dry_basis.purity,
        "washing must improve dry-basis purity"
    );

    // 3. Bittern purge extreme: purge = 0 vs purge = 1.0
    // 3a. purge=0 with retained_liquor=0.10 converges with bittern=0 (retained acts as bittern bleed)
    let mut s_p0_ret = s_no_wash.clone();
    s_p0_ret.bittern_purge_fraction = 0.0;
    let res_p0_ret = evaluate_saltworks(&model, &feed_r2, &s_p0_ret, &r2.climate).unwrap();
    assert_saltworks_invariants(&model, &res_p0_ret, "purge=0,alpha=0.10");
    assert_eq!(res_p0_ret.bittern.mass_flow(&model).unwrap().0, 0.0);
    assert!(res_p0_ret.nacl_recovery > res_no_wash.nacl_recovery);

    // 3b. purge=0 AND retained=0 on pure NaCl converges cleanly at 0 bittern, high recovery
    let pure_nacl = stream_from_spec(
        &model,
        r1.climate.ambient_temperature_k,
        1.0,
        &[("NaCl", 100.0)],
    );
    let mut s_pure_p0 = SaltworksSettings::improved_for(
        &model,
        &pure_nacl,
        &r1.climate,
        Scale::Industry,
        0.0,
        "coal",
    )
    .unwrap();
    s_pure_p0.preconcentration_water_removal_fraction = 0.0;
    s_pure_p0.bittern_purge_fraction = 0.0;
    s_pure_p0.retained_liquor_fraction = 0.0;
    s_pure_p0.wash_water_per_solid_mass = 0.0;
    let res_pure_p0 = evaluate_saltworks(&model, &pure_nacl, &s_pure_p0, &r1.climate).unwrap();
    assert_saltworks_invariants(&model, &res_pure_p0, "pure NaCl purge=0");
    assert_eq!(res_pure_p0.bittern.mass_flow(&model).unwrap().0, 0.0);
    assert!(res_pure_p0.nacl_recovery > 0.999);
    assert!(!res_pure_p0.forced_bittern_purge_boundary);

    // 3c. purge=0 AND retained=0 on seawater (Mg-bearing) hits I_cut and triggers forced purge boundary
    let mut s_mg_p0 = s_no_wash.clone();
    s_mg_p0.bittern_purge_fraction = 0.0;
    s_mg_p0.retained_liquor_fraction = 0.0;
    let res_mg_p0 = evaluate_saltworks(&model, &feed_r2, &s_mg_p0, &r2.climate).unwrap();
    assert_saltworks_invariants(&model, &res_mg_p0, "seawater purge=0,alpha=0");
    assert!(res_mg_p0.forced_bittern_purge_boundary);
    assert!(res_mg_p0.hit_ionic_strength_limit);
    assert!(res_mg_p0.bittern.mass_flow(&model).unwrap().0 > 0.0);

    // 4. Solar-only vs Pan-only
    let mut s_solar = SaltworksSettings::improved_for(
        &model,
        &feed_r1,
        &r1.climate,
        Scale::Industry,
        1.0,
        "coal",
    )
    .unwrap();
    s_solar.drying_fraction = 0.0;
    s_solar.wash_water_per_solid_mass = 0.0;
    let res_solar = evaluate_saltworks(&model, &feed_r1, &s_solar, &r1.climate).unwrap();
    assert_saltworks_invariants(&model, &res_solar, "solar_only R1");
    assert_eq!(res_solar.fuel.0, 0.0);
    assert_eq!(res_solar.co2.0, 0.0);
    assert_eq!(res_solar.evaporated_water_pan_kg_s, 0.0);
    assert!(res_solar.evaporated_water_solar_kg_s > 0.0);
    assert!(res_solar.pond_area_m2 > 0.0);

    // Solar-only stalls physically when a_w * E <= P (Region 5 climate on pre-saturated halite brine)
    let r5_climate = SaltworksClimate {
        annual_evaporation_mm: 1000.0,
        annual_precipitation_mm: 900.0,
        ambient_temperature_k: Temperature(289.15),
    };
    let conc_nacl = stream_from_spec(
        &model,
        r5_climate.ambient_temperature_k,
        1.0,
        &[("NaCl", 300.0)],
    );
    let mut s_r5_solar =
        SaltworksSettings::improved_for(&model, &conc_nacl, &r5_climate, Scale::Lab, 1.0, "coal")
            .unwrap();
    s_r5_solar.preconcentration_water_removal_fraction = 0.0;
    s_r5_solar.crystallization_water_removal_fraction = 0.5;
    s_r5_solar.drying_fraction = 0.0;
    let res_r5_solar = evaluate_saltworks(&model, &conc_nacl, &s_r5_solar, &r5_climate).unwrap();
    assert_saltworks_invariants(&model, &res_r5_solar, "solar_stall R5");
    assert!(res_r5_solar.solar_stalled);
    assert_eq!(res_r5_solar.evaporated_water_solar_kg_s, 0.0);

    // Pan-only has zero pond area even in Region 2 / humid climate
    let s_pan = SaltworksSettings::traditional_for(&model, &feed_r2, Scale::Lab, "coal").unwrap();
    let res_pan = evaluate_saltworks(&model, &feed_r2, &s_pan, &r2.climate).unwrap();
    assert_saltworks_invariants(&model, &res_pan, "pan_only R2");
    assert_eq!(res_pan.pond_area_m2, 0.0);
    assert_eq!(res_pan.evaporated_water_solar_kg_s, 0.0);
    assert!(res_pan.fuel.0 > 0.0);

    // 5. Rejects pan temperature > 373.15 K and hits I_cut <= 11.5 smoothly under extreme evap
    let mut s_bad_t = s_pan.clone();
    s_bad_t.pan_temperature_k = Temperature(380.0);
    assert!(matches!(
        evaluate_saltworks(&model, &feed_r2, &s_bad_t, &r2.climate),
        Err(ProcessError::Invalid(_))
    ));

    let mut s_extreme_evap = s_pan.clone();
    s_extreme_evap.crystallization_water_removal_fraction = 0.99;
    let res_ext = evaluate_saltworks(&model, &feed_r2, &s_extreme_evap, &r2.climate).unwrap();
    assert_saltworks_invariants(&model, &res_ext, "extreme_evap_I_cut");
    assert!(res_ext.hit_ionic_strength_limit);
    assert!(
        res_ext.final_mother_liquor_ionic_strength <= BRINE_IONIC_STRENGTH_CUTOFF_MOL_PER_KG + 1e-9
    );

    println!("\n=== SALT1b-1 Extreme Limits Summary ===");
    for (lbl, r) in [
        ("evap=0 (R2)", &res_zero),
        ("wash=0 (R2 Trad)", &res_no_wash),
        ("wash=0.30 (R2)", &res_wash),
        ("purge=0,alpha=0.10 (R2)", &res_p0_ret),
        ("purge=0,alpha=0 (NaCl)", &res_pure_p0),
        ("purge=0,alpha=0 (R2 forced)", &res_mg_p0),
        ("solar=1 (R1)", &res_solar),
        ("solar=1 stall (R5)", &res_r5_solar),
        ("pan=1 (R2)", &res_pan),
    ] {
        let pur = r.assay.as_ref().map_or(0.0, |a| a.dry_basis.purity * 100.0);
        println!(
            "{:<28} | prod={:.4} pur={:.2}% bit={:.4} evap={:.4} A={:.1} fuel={:.5} I={:.2} icut={} forced={} stall={} warn={:?}",
            lbl,
            r.product.mass_flow(&model).unwrap().0,
            pur,
            r.bittern.mass_flow(&model).unwrap().0,
            r.total_evaporated_water_kg_s,
            r.pond_area_m2,
            r.fuel.0,
            r.final_mother_liquor_ionic_strength,
            r.hit_ionic_strength_limit,
            r.forced_bittern_purge_boundary,
            r.solar_stalled,
            r.warnings.last()
        );
    }
}

#[test]
fn regional_compositions_and_usiglio_sequence_tables() {
    let model = ProcessModel::builtin().unwrap();
    println!("\n=== SALT1b-1 Regional Saltworks Results (1.0 kg/s H2O feed basis) ===");
    println!(
        "{:<34} | {:<11} | {:>6} | {:>6} | {:>6} | {:>6} | {:>7} | {:>7} | {:>7} | {:>9} | {:>7} | {:>5}",
        "Region",
        "Mode",
        "f_pre",
        "Prodkg",
        "Pur%",
        "Moist%",
        "Gypskg",
        "Bitkg",
        "Evapkg",
        "Pond_m2",
        "Fuelkg",
        "I_mol"
    );

    for case in region_cases() {
        if case.region <= 3 {
            let feed = stream_from_spec(
                &model,
                case.climate.ambient_temperature_k,
                1.0,
                &case.feed_g_per_kg_h2o,
            );
            let trad =
                SaltworksSettings::traditional_for(&model, &feed, Scale::Industry, "coal").unwrap();
            let res_trad = evaluate_saltworks(&model, &feed, &trad, &case.climate).unwrap();
            assert_saltworks_invariants(&model, &res_trad, case.name);
            print_row(
                case.name,
                "Traditional",
                trad.preconcentration_water_removal_fraction,
                &model,
                &res_trad,
            );

            // Traditional unwashed/undried salt retains moisture & Mg/bittern impurities
            assert!(res_trad.assay.as_ref().unwrap().moisture_mass_fraction > 0.0);

            // Hybrid solar preconcentration + pan crystallization + wash + dry
            let hyb = SaltworksSettings::improved_for(
                &model,
                &feed,
                &case.climate,
                Scale::Industry,
                0.85,
                "coal",
            )
            .unwrap();
            let res_hyb = evaluate_saltworks(&model, &feed, &hyb, &case.climate).unwrap();
            assert_saltworks_invariants(&model, &res_hyb, case.name);
            print_row(
                case.name,
                "Hybrid0.85",
                hyb.preconcentration_water_removal_fraction,
                &model,
                &res_hyb,
            );
            assert!(
                res_hyb.assay.as_ref().unwrap().dry_basis.purity
                    > res_trad.assay.as_ref().unwrap().dry_basis.purity
            );
            assert_eq!(res_hyb.assay.as_ref().unwrap().moisture_mass_fraction, 0.0);
        } else {
            // Region 6: partition raw seed 8141 lake stock -> feed diluted redissolved evaporite (e.g. 5% salt load per 1 kg H2O) AND direct partitioned liquid
            let raw = stream_from_spec(
                &model,
                case.climate.ambient_temperature_k,
                1.0,
                &case.feed_g_per_kg_h2o,
            );
            let part = partition_supersaturated_brine(
                &raw.rates,
                case.climate.ambient_temperature_k,
                &model.equilibrium_data,
                &model.pitzer,
                &model.elements,
                1e-8,
            )
            .unwrap();
            assert!(part.equilibrated_fraction < 1.0);
            assert!(part.ionic_strength_mol_per_kg <= BRINE_IONIC_STRENGTH_CUTOFF_MOL_PER_KG);

            // Feed A: saturated lake mother liquor directly (already near I_cut)
            let mut feed_liq = model.empty_stream();
            feed_liq.temperature = case.climate.ambient_temperature_k;
            feed_liq.rates = part.liquid.clone();
            let trad_liq =
                SaltworksSettings::traditional_for(&model, &feed_liq, Scale::Industry, "coal")
                    .unwrap();
            let res_liq = evaluate_saltworks(&model, &feed_liq, &trad_liq, &case.climate).unwrap();
            assert_saltworks_invariants(&model, &res_liq, "R6 partitioned liquid");
            print_row(
                "R6 sat. mother liquor",
                "Traditional",
                trad_liq.preconcentration_water_removal_fraction,
                &model,
                &res_liq,
            );

            // Feed B: dissolving R6 evaporite crust at 5% load (1 kg H2O basis -> unsaturated)
            let mut feed_dissolved = model.empty_stream();
            feed_dissolved.temperature = case.climate.ambient_temperature_k;
            let mut d_mix = Mixture::new();
            let h2o = model.species("H2O", Phase::Liquid).unwrap();
            d_mix
                .set_amount(h2o.clone(), AmountOfSubstance(raw.rates.amount(&h2o).0))
                .unwrap();
            for (sp, n) in raw.rates.amounts() {
                if sp != &h2o {
                    d_mix
                        .set_amount(sp.clone(), AmountOfSubstance(0.05 * n.0))
                        .unwrap();
                }
            }
            feed_dissolved.rates = dissolve_evaporite_solids(&d_mix, &model.elements).unwrap();

            let trad_d = SaltworksSettings::traditional_for(
                &model,
                &feed_dissolved,
                Scale::Industry,
                "coal",
            )
            .unwrap();
            let res_trad_d =
                evaluate_saltworks(&model, &feed_dissolved, &trad_d, &case.climate).unwrap();
            assert_saltworks_invariants(&model, &res_trad_d, "R6 5%-dissolved Trad");
            print_row(
                "R6 5%-dissolved crust",
                "Traditional",
                trad_d.preconcentration_water_removal_fraction,
                &model,
                &res_trad_d,
            );

            let sol_d = SaltworksSettings::improved_for(
                &model,
                &feed_dissolved,
                &case.climate,
                Scale::Industry,
                1.0,
                "coal",
            )
            .unwrap();
            let res_sol_d =
                evaluate_saltworks(&model, &feed_dissolved, &sol_d, &case.climate).unwrap();
            assert_saltworks_invariants(&model, &res_sol_d, "R6 5%-dissolved Solar");
            print_row(
                "R6 5%-dissolved crust",
                "Solar1.0",
                sol_d.preconcentration_water_removal_fraction,
                &model,
                &res_sol_d,
            );
            assert!(res_sol_d.pond_area_m2 > 0.0);
        }
    }

    // Usiglio (1849) precipitation order comparison on Region 2 seawater (298.15 K)
    let r2 = &region_cases()[1];
    let sw = stream_from_spec(&model, Temperature(298.15), 1.0, &r2.feed_g_per_kg_h2o);
    let pre_halite = preconcentration_before_halite(&model, &sw, Temperature(298.15)).unwrap();
    let seq = trace_evaporation_sequence(&model, &sw, Temperature(298.15), 400).unwrap();

    println!("\n=== Usiglio (1849) Order Check on Seawater (298.15 K) ===");
    println!(
        "Preconcentration cutoff right before halite onset: {:.4}",
        pre_halite
    );
    let mut first_gypsum = None;
    let mut first_halite = None;
    let mut first_bittern_salt = None;
    for pt in &seq {
        for (phase_id, kg) in &pt.solid_masses_kg_per_kg_water {
            if *kg <= 0.0 {
                continue;
            }
            if (phase_id == "gypsum" || phase_id == "anhydrite") && first_gypsum.is_none() {
                first_gypsum = Some((
                    pt.water_evaporated_fraction,
                    pt.water_activity,
                    pt.ionic_strength_mol_per_kg,
                ));
            }
            if phase_id == "halite" && first_halite.is_none() {
                first_halite = Some((
                    pt.water_evaporated_fraction,
                    pt.water_activity,
                    pt.ionic_strength_mol_per_kg,
                ));
            }
            if matches!(
                phase_id.as_str(),
                "epsomite" | "carnallite" | "mirabilite" | "thenardite" | "sylvite"
            ) && first_bittern_salt.is_none()
            {
                first_bittern_salt = Some((
                    phase_id.clone(),
                    pt.water_evaporated_fraction,
                    pt.water_activity,
                    pt.ionic_strength_mol_per_kg,
                ));
            }
        }
    }
    println!("First CaSO4/gypsum: {first_gypsum:?}");
    println!("First halite (NaCl): {first_halite:?}");
    println!("First bittern salt (before I_cut=11.5): {first_bittern_salt:?}");
    let last = seq.last().unwrap();
    println!(
        "Sequence end (before I_cut=11.5): f_evap={:.4}, aw={:.4}, I={:.4}, solids={:?}",
        last.water_evaporated_fraction,
        last.water_activity,
        last.ionic_strength_mol_per_kg,
        last.solid_masses_kg_per_kg_water
    );

    // Check high-K / high-SO4 concentrated bittern continuation past halite toward bittern crystallization
    let r2_enriched = stream_from_spec(
        &model,
        Temperature(298.15),
        1.0,
        &[
            ("NaCl", 24.802),
            ("MgCl2", 5.212),
            ("CaCl2", 1.183),
            ("KCl", 4.0),
            ("Na2SO4", 12.0),
        ],
    );
    let seq_enr =
        trace_evaporation_sequence(&model, &r2_enriched, Temperature(298.15), 400).unwrap();
    let mut seq_enr_first = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for pt in &seq_enr {
        for (id, kg) in &pt.solid_masses_kg_per_kg_water {
            if *kg > 0.0 && seen.insert(id.clone()) {
                seq_enr_first.push((
                    id.clone(),
                    pt.water_evaporated_fraction,
                    pt.ionic_strength_mol_per_kg,
                ));
            }
        }
    }
    println!("Enriched seawater precipitation order before I_cut=11.5: {seq_enr_first:?}");

    let g_ev = first_gypsum.expect("gypsum/anhydrite must precipitate from seawater");
    let h_ev = first_halite.expect("halite must precipitate from seawater");
    assert!(
        g_ev.0 < h_ev.0,
        "gypsum ({}) must precipitate before halite ({})",
        g_ev.0,
        h_ev.0
    );
    if let Some((_, b_f, _, _)) = &first_bittern_salt {
        assert!(
            *b_f >= h_ev.0,
            "bittern salts must not precipitate before halite"
        );
    }
}

fn print_row(region: &str, mode: &str, f_pre: f64, model: &ProcessModel, res: &SaltworksResult) {
    let prod = res.product.mass_flow(model).unwrap().0;
    let gyps = res.gypsum_sludge.mass_flow(model).unwrap().0;
    let bit = res.bittern.mass_flow(model).unwrap().0;
    let (pur, moist) = match &res.assay {
        Some(a) => (a.dry_basis.purity * 100.0, a.moisture_mass_fraction * 100.0),
        None => (0.0, 0.0),
    };
    println!(
        "{:<34} | {:<11} | {:>6.4} | {:>6.4} | {:>5.2}% | {:>5.2}% | {:>7.5} | {:>7.4} | {:>7.4} | {:>9.1} | {:>7.5} | {:>5.2}",
        region,
        mode,
        f_pre,
        prod,
        pur,
        moist,
        gyps,
        bit,
        res.total_evaporated_water_kg_s,
        res.pond_area_m2,
        res.fuel.0,
        res.final_mother_liquor_ionic_strength
    );
}

#[test]
fn legacy_m7_salt_settings_and_metrics_stay_unchanged() {
    let model = ProcessModel::builtin().unwrap();
    let settings = SaltSettings::default();
    let g = settings.flowsheet(&model).unwrap();
    let steady = g.solve(&model, Default::default()).unwrap();
    let m = metrics(&model, &g, &steady).unwrap();
    assert!(m.assay.purity > 0.90 && m.assay.purity <= 1.0);
    assert!(m.nacl_recovery > 0.5 && m.nacl_recovery <= 1.0);
}
