use chemifacta_core::{
    element::ElementTable,
    kiln,
    metallurgy::carbonization,
    soap::{
        Ion, lots,
        works::{
            SoapBatchInput, SoapWorksSettings, WORKS_SOURCE, extra_salt_to_grain, run_batch,
            works_settings,
        },
    },
};

fn fat_lot_blend(
    fat_kg: f64,
    tallow_pct: u32,
    e: &ElementTable,
) -> chemifacta_core::metallurgy::lot::Lot {
    let t_frac = f64::from(tallow_pct) / 100.0;
    if tallow_pct == 100 {
        lots::fat("tallow", fat_kg, 0.0, "test", e).unwrap().0
    } else if tallow_pct == 0 {
        lots::fat("coconut_oil", fat_kg, 0.0, "test", e).unwrap().0
    } else {
        let t = lots::fat("tallow", fat_kg * t_frac, 0.0, "test", e)
            .unwrap()
            .0;
        let c = lots::fat("coconut_oil", fat_kg * (1.0 - t_frac), 0.0, "test", e)
            .unwrap()
            .0;
        chemifacta_core::metallurgy::lot::Lot::new(
            chemifacta_core::soap::MATERIAL_MIX,
            "test",
            t.components.into_iter().chain(c.components).collect(),
        )
    }
}

fn quicklime_lot(lime_kg: f64, e: &ElementTable) -> chemifacta_core::metallurgy::lot::Lot {
    chemifacta_core::metallurgy::lot::Lot::new(
        chemifacta_core::soap::QUICKLIME_RECORD,
        "test",
        vec![chemifacta_core::metallurgy::lot::Component::Phase {
            species: chemifacta_core::metallurgy::thermo::Species::Lime,
            mol: lime_kg
                / chemifacta_core::metallurgy::lot::species_molar_mass_formula("CaO", e).unwrap(),
        }],
    )
}

#[test]
fn soap_works_runs_all_fat_blends_and_conserves_elements() {
    let e = ElementTable::builtin().unwrap();
    let s = works_settings().unwrap();
    let f = &s.formulation;
    let fat_kg = s.works.reference_fat_kg_per_batch;
    let coal_entry = &carbonization::pilot().unwrap().entries[0];
    let coal_lot =
        chemifacta_core::metallurgy::lot::Lot::coal(&coal_entry.analysis(), 1.0, &e).unwrap();
    let coal = kiln::fuel(&coal_lot, &e).unwrap();

    for tallow_pct in [100u32, 60, 0] {
        let t_frac = f64::from(tallow_pct) / 100.0;
        let fat = if tallow_pct == 100 {
            lots::fat("tallow", fat_kg, 0.0, "test", &e).unwrap().0
        } else if tallow_pct == 0 {
            lots::fat("coconut_oil", fat_kg, 0.0, "test", &e).unwrap().0
        } else {
            let t = lots::fat("tallow", fat_kg * t_frac, 0.0, "test", &e)
                .unwrap()
                .0;
            let c = lots::fat("coconut_oil", fat_kg * (1.0 - t_frac), 0.0, "test", &e)
                .unwrap()
                .0;
            chemifacta_core::metallurgy::lot::Lot::new(
                chemifacta_core::soap::MATERIAL_MIX,
                "test",
                t.components.into_iter().chain(c.components).collect(),
            )
        };
        let soda = lots::soda_ash(fat_kg * f.soda_ash_per_fat_kg, "test", &e).unwrap();
        let lime = chemifacta_core::metallurgy::lot::Lot::new(
            chemifacta_core::soap::QUICKLIME_RECORD,
            "test",
            vec![chemifacta_core::metallurgy::lot::Component::Phase {
                species: chemifacta_core::metallurgy::thermo::Species::Lime,
                mol: fat_kg * f.quicklime_per_fat_kg
                    / chemifacta_core::metallurgy::lot::species_molar_mass_formula("CaO", &e)
                        .unwrap(),
            }],
        );
        let salt = lots::salt(fat_kg * f.salt_per_fat_kg, "test", &e).unwrap();
        let water_c = lots::water(fat_kg * f.causticize_water_per_fat_kg, "test", &e).unwrap();
        let water_k = lots::water(fat_kg * f.kettle_water_per_fat_kg, "test", &e).unwrap();

        let out = run_batch(
            SoapBatchInput {
                fat: &fat,
                soda_ash: &soda,
                quicklime: &lime,
                salt: &salt,
                water_causticize: &water_c,
                water_kettle: &water_k,
                caustic: None,
            },
            &e,
        )
        .unwrap();
        let soap_kg = out.soap.mass_kg(&e).unwrap();
        let coal_kg = out.heat.fuel_kg(&coal).unwrap();
        let coal_per_t = coal_kg / (soap_kg / 1000.0);
        let fat_per_t = fat_kg / (soap_kg / 1000.0);
        let soda_per_t = (fat_kg * f.soda_ash_per_fat_kg) / (soap_kg / 1000.0);
        let sap_amt = chemifacta_core::soap::Amounts::of(&out.soap, &e).unwrap();
        eprintln!(
            "pct={tallow_pct} soap_kg={soap_kg:.2} fat_per_t={fat_per_t:.2} active={:.4} soda_per_t={soda_per_t:.2} coal_per_t={coal_per_t:.2} caust={:.3} causticizers={} free_alkali={:.4} fat_chains_left={:.3} ca_loss={:.4}",
            out.active_fraction,
            out.causticize_causticity,
            out.causticizers,
            out.free_alkali_oh_mol_per_kg,
            sap_amt.fat_chains(),
            out.hardness_loss_soap_kg
        );
        assert!(
            soap_kg > 1500.0 && soap_kg < 2500.0,
            "pct={tallow_pct}: soap={soap_kg}"
        );
        assert!(
            out.active_fraction > 0.50 && out.active_fraction < 0.80,
            "pct={tallow_pct}: active={}",
            out.active_fraction
        );
        assert!(
            coal_per_t > 80.0 && coal_per_t < 250.0,
            "pct={tallow_pct}: coal_per_t={coal_per_t}, fat_per_t={fat_per_t}"
        );
        assert!(out.effluent_aq.water > 0.0 && out.effluent_aq.glycerol > 0.0);
        assert!(out.effluent_aq.soap.is_empty());
        assert!(out.hardness_loss_soap_kg < 1.0);
        assert!(!out.heat.reaction_heat_evaluated);
        // Hard water loses 1:2 soap into mud_scum
        let hw = lots::hard_water(fat_kg * f.kettle_water_per_fat_kg, 0.01, 0.0, "hw", &e).unwrap();
        let out_hw = run_batch(
            SoapBatchInput {
                fat: &fat,
                soda_ash: &soda,
                quicklime: &lime,
                salt: &salt,
                water_causticize: &water_c,
                water_kettle: &hw,
                caustic: None,
            },
            &e,
        )
        .unwrap();
        assert!(out_hw.hardness_loss_soap_kg > out.hardness_loss_soap_kg + 1.0);
        assert!(out_hw.effluent_aq.ion(Ion::Calcium) == 0.0);
    }
}

#[test]
fn soap_works_rejects_out_of_range_and_non_salt_inputs() {
    let e = ElementTable::builtin().unwrap();
    let f = &works_settings().unwrap().formulation;
    let fat_kg = 1_360.0;
    let fat = fat_lot_blend(fat_kg, 60, &e);
    let soda = lots::soda_ash(fat_kg * f.soda_ash_per_fat_kg, "t", &e).unwrap();
    let lime = quicklime_lot(fat_kg * f.quicklime_per_fat_kg, &e);
    let water_c = lots::water(fat_kg * f.causticize_water_per_fat_kg, "t", &e).unwrap();
    let water_k = lots::water(fat_kg * f.kettle_water_per_fat_kg, "t", &e).unwrap();
    let bad_salt = lots::soda_ash(10.0, "not-salt", &e).unwrap();
    assert!(
        run_batch(
            SoapBatchInput {
                fat: &fat,
                soda_ash: &soda,
                quicklime: &lime,
                salt: &bad_salt,
                water_causticize: &water_c,
                water_kettle: &water_k,
                caustic: None,
            },
            &e,
        )
        .is_err()
    );
    let bad_toml = WORKS_SOURCE.replace("batch_days = 4", "batch_days = 3");
    assert!(SoapWorksSettings::from_toml(&bad_toml).is_err());
}

#[test]
fn coconut_only_batch_with_impure_quicklime_grains_when_extra_salt_is_added() {
    let e = ElementTable::builtin().unwrap();
    let f = &works_settings().unwrap().formulation;
    let fat_kg = 500.0;
    let fat = fat_lot_blend(fat_kg, 0, &e);
    let soda = lots::soda_ash(fat_kg * f.soda_ash_per_fat_kg, "t", &e).unwrap();
    // Impure quicklime (~57 % free CaO + larnite, weighed by free CaO per BUG2).
    let cao_mm = chemifacta_core::metallurgy::lot::species_molar_mass_formula("CaO", &e).unwrap();
    let quartz_mm = chemifacta_core::metallurgy::lot::species_molar_mass(
        chemifacta_core::metallurgy::thermo::Species::Quartz,
        &e,
    )
    .unwrap();
    let cao_kg = fat_kg * f.quicklime_per_fat_kg;
    let lime = chemifacta_core::metallurgy::lot::Lot::new(
        chemifacta_core::soap::QUICKLIME_RECORD,
        "test",
        vec![
            chemifacta_core::metallurgy::lot::Component::Phase {
                species: chemifacta_core::metallurgy::thermo::Species::Lime,
                mol: cao_kg / cao_mm,
            },
            chemifacta_core::metallurgy::lot::Component::Phase {
                species: chemifacta_core::metallurgy::thermo::Species::Quartz,
                mol: (cao_kg * 0.75) / quartz_mm,
            },
        ],
    );
    // Wet solar salt (~85 % NaCl, ~15 % H2O, as from an un-dried solar
    // saltworks in W3) leaves the 0.250 kg/kg coconut batch short of graining.
    let wet_salt = |kg: f64| {
        let nacl_mm =
            chemifacta_core::metallurgy::lot::species_molar_mass_formula("NaCl", &e).unwrap();
        let h2o_mm =
            chemifacta_core::metallurgy::lot::species_molar_mass_formula("H2O", &e).unwrap();
        chemifacta_core::metallurgy::lot::Lot::new(
            chemifacta_core::soap::MATERIAL_SALT,
            "solar-salt",
            vec![
                chemifacta_core::metallurgy::lot::Component::Chemical {
                    record: chemifacta_core::soap::SALT_RECORD.into(),
                    formula: "NaCl".into(),
                    phase: "s".into(),
                    mol: (0.85 * kg) / nacl_mm,
                },
                chemifacta_core::metallurgy::lot::Component::Chemical {
                    record: chemifacta_core::metallurgy::lot::WATER_RECORD.into(),
                    formula: "H2O".into(),
                    phase: "l".into(),
                    mol: (0.15 * kg) / h2o_mm,
                },
            ],
        )
    };
    let base_salt_kg = fat_kg * f.salt_per_fat_kg;
    let base_salt = wet_salt(base_salt_kg);
    let water_c = lots::water(fat_kg * f.causticize_water_per_fat_kg, "t", &e).unwrap();
    let water_k = lots::water(fat_kg * f.kettle_water_per_fat_kg, "t", &e).unwrap();

    let base_input = SoapBatchInput {
        fat: &fat,
        soda_ash: &soda,
        quicklime: &lime,
        salt: &base_salt,
        water_causticize: &water_c,
        water_kettle: &water_k,
        caustic: None,
    };
    let base_out = run_batch(base_input, &e).unwrap();
    assert!(
        !base_out.grained,
        "base salt leaves coconut kettle ungrained"
    );
    assert_eq!(base_out.effluent_aq.glycerol, 0.0);

    let sample = wet_salt(1.0);
    let extra = extra_salt_to_grain(base_input, &sample, &e)
        .unwrap()
        .expect("salting threshold is reachable");
    assert!(extra > 0.0, "extra salt={extra}");

    let grain_salt = wet_salt(base_salt_kg + extra);
    let grained_out = run_batch(
        SoapBatchInput {
            salt: &grain_salt,
            ..base_input
        },
        &e,
    )
    .unwrap();
    assert!(grained_out.grained);
    assert!(grained_out.effluent_aq.glycerol > 0.0);
    assert!(grained_out.active_fraction > 0.45 && grained_out.active_fraction < 0.75);

    // Tallow already grains on the base salt: zero extra needed.
    let tallow_fat = fat_lot_blend(fat_kg, 100, &e);
    assert_eq!(
        extra_salt_to_grain(
            SoapBatchInput {
                fat: &tallow_fat,
                ..base_input
            },
            &sample,
            &e,
        )
        .unwrap(),
        Some(0.0)
    );
}

#[test]
#[ignore]
fn report_fat1a_unit_ratios() {
    let e = ElementTable::builtin().unwrap();
    let settings = works_settings().unwrap();
    let f = &settings.formulation;
    let fat_kg = settings.works.reference_fat_kg_per_batch;
    let coal_entry = &carbonization::pilot().unwrap().entries[0];
    let coal_lot =
        chemifacta_core::metallurgy::lot::Lot::coal(&coal_entry.analysis(), 1.0, &e).unwrap();
    let coal = kiln::fuel(&coal_lot, &e).unwrap();
    let wood_entry = carbonization::wood_data().unwrap().woods[0].analysis();
    let wood_lot = chemifacta_core::metallurgy::lot::Lot::wood(&wood_entry, 1.0, &e).unwrap();
    let wood = kiln::fuel(&wood_lot, &e).unwrap();
    let mm_na2co3 =
        chemifacta_core::metallurgy::lot::species_molar_mass_formula("Na2CO3", &e).unwrap();
    let mm_naoh = chemifacta_core::metallurgy::lot::species_molar_mass_formula("NaOH", &e).unwrap();
    for tallow_pct in [100u32, 60, 0] {
        let fat = fat_lot_blend(fat_kg, tallow_pct, &e);
        let soda_kg = fat_kg * f.soda_ash_per_fat_kg;
        let soda = lots::soda_ash(soda_kg, "t", &e).unwrap();
        let lime = quicklime_lot(fat_kg * f.quicklime_per_fat_kg, &e);
        let salt = lots::salt(fat_kg * f.salt_per_fat_kg, "t", &e).unwrap();
        let water_c = lots::water(fat_kg * f.causticize_water_per_fat_kg, "t", &e).unwrap();
        let water_k = lots::water(fat_kg * f.kettle_water_per_fat_kg, "t", &e).unwrap();
        let out = run_batch(
            SoapBatchInput {
                fat: &fat,
                soda_ash: &soda,
                quicklime: &lime,
                salt: &salt,
                water_causticize: &water_c,
                water_kettle: &water_k,
                caustic: None,
            },
            &e,
        )
        .unwrap();
        let soap_kg = out.soap.mass_kg(&e).unwrap();
        let soap_t = soap_kg / 1000.0;
        let naoh_eq_kg = (soda_kg / mm_na2co3) * 2.0 * mm_naoh;
        let coal_kg = out.heat.fuel_kg(&coal).unwrap();
        let wood_kg = out.heat.fuel_kg(&wood).unwrap();
        println!(
            "BLEND tallow={}%: soap_kg={:.2}, active={:.4}, mm={:.4}, fat_per_t={:.2}, soda_per_t={:.2}, naoh_eq_per_t={:.2}, lime_per_t={:.2}, salt_per_t={:.2}, coal_per_t={:.2}, wood_per_t={:.2}, heat_MJ={:.2}, causticizers={}",
            tallow_pct,
            soap_kg,
            out.active_fraction,
            out.mean_soap_molar_mass_kg_per_mol,
            fat_kg / soap_t,
            soda_kg / soap_t,
            naoh_eq_kg / soap_t,
            (fat_kg * f.quicklime_per_fat_kg) / soap_t,
            (fat_kg * f.salt_per_fat_kg) / soap_t,
            coal_kg / soap_t,
            wood_kg / soap_t,
            out.heat.total_j / 1e6,
            out.causticizers
        );
    }
}
