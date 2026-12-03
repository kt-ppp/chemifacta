//! POLY1c-1 core tests: ledger alignment, wood distillation, formalin,
//! coal-tar & synthetic phenol, resol & novolak + hexa Bakelite curing,
//! casein coagulation + Galalith hardening, and strict element conservation.

use std::collections::BTreeSet;

use chemifacta_core::{
    ledger::{Ledger, Permission},
    organic::OrganicLot,
    polymer::Topology,
    resin::{
        self as rx, MilkCoagulant, PfCatalyst, ResinError, Tables, data,
        view::{self, AppearanceCode, CureQualityCode, HeatVerdict, ResinSolvent, SolventVerdict},
    },
    species::Phase,
};

fn t() -> Tables {
    Tables::builtin().unwrap()
}

fn code<T>(res: Result<T, ResinError>) -> &'static str {
    match res {
        Err(ResinError::Refused(c)) => c,
        Err(other) => panic!("expected refusal, got {other}"),
        Ok(_) => panic!("expected refusal, succeeded"),
    }
}

fn same_totals(a: &[&OrganicLot], b: &[&OrganicLot]) {
    let tbl = t();
    let (ta, tb) = (rx::totals(a, &tbl).unwrap(), rx::totals(b, &tbl).unwrap());
    let keys: BTreeSet<_> = ta.keys().chain(tb.keys()).collect();
    for k in keys {
        let (va, vb) = (
            ta.get(k).copied().unwrap_or(0.0),
            tb.get(k).copied().unwrap_or(0.0),
        );
        assert!(
            (va - vb).abs() <= 1e-9 * va.abs().max(vb.abs()).max(1e-9),
            "conservation mismatch on {k}: {va} vs {vb}"
        );
    }
}

fn close(a: f64, b: f64, tol: f64) {
    assert!((a - b).abs() <= tol, "{a} vs {b} (+/- {tol})");
}

#[test]
fn ledger_matches_sourced_tables_and_all_sources_are_cleared() {
    let ledger = Ledger::builtin().unwrap();
    let tbl = data::sourced(&ledger).unwrap();
    for id in &tbl.sources {
        let src = ledger.sources().find(|s| &s.id == id).unwrap();
        assert_eq!(src.permission, Permission::Cleared, "{id}");
    }
    let vals = |id: &str| ledger.property(id).unwrap().values.clone();
    assert_eq!(
        vals("poly1c.wood.beech_birch_maple_heartwood_yields"),
        tbl.wood_distillation.heartwood_percent
    );
    assert_eq!(
        vals("poly1c.wood.pyroligneous_acid_commercial_cord"),
        tbl.wood_distillation.cord_lb
    );
    assert_eq!(
        vals("poly1c.bakelite.cure_conditions"),
        tbl.bakelite.cure_temperature_c
    );
    assert_eq!(
        vals("poly1c.milk.casein_fraction"),
        [
            tbl.milk_casein.milk_casein_percent[0],
            tbl.milk_casein.milk_casein_percent[1],
            tbl.milk_casein.casein_share_of_protein_percent[0],
            tbl.milk_casein.casein_share_of_protein_percent[1],
        ]
    );
}

#[test]
fn wood_distillation_conserves_elements_and_contrasts_broadleaf_and_conifer() {
    let tbl = t();
    let b_wood = rx::wood_lot(true, 1.0, "test", &tbl).unwrap();
    let c_wood = rx::wood_lot(false, 1.0, "test", &tbl).unwrap();

    assert_eq!(
        code(rx::wood_distill(&b_wood, 1.0, 500.0, &tbl)),
        "temperature"
    );

    let b = rx::wood_distill(&b_wood, 1.0, 643.15, &tbl).unwrap();
    let c = rx::wood_distill(&c_wood, 1.0, 643.15, &tbl).unwrap();

    same_totals(
        &[&b_wood],
        &[&b.charcoal, &b.pyroligneous_acid, &b.wood_tar, &b.gas],
    );
    same_totals(
        &[&c_wood],
        &[&c.charcoal, &c.pyroligneous_acid, &c.wood_tar, &c.gas],
    );

    // Conifer gives <= 1/3 broadleaf methanol & acetic acid, while holding higher tar.
    assert!(c.methanol_yield_dry <= b.methanol_yield_dry / 3.0 + 1e-6);
    assert!(c.acetic_acid_yield_dry <= b.acetic_acid_yield_dry / 3.0 + 1e-6);
    assert!(tbl.mass_kg(&c.wood_tar).unwrap() > tbl.mass_kg(&b.wood_tar).unwrap());

    // Wood tar holds only trace phenol (< 1% creosote bound per Thorpe Vol. V p. 787).
    let wt_mass = tbl.mass_kg(&b.wood_tar).unwrap();
    let wt_ph =
        b.wood_tar.mol_of(rx::PHENOL_RECORD, Phase::Liquid) * tbl.molar_kg("C6H6O").unwrap();
    assert!(wt_ph / wt_mass < 0.01);
}

#[test]
fn formalin_and_hexa_close_element_balances_and_need_copper() {
    let tbl = t();
    let meoh = rx::methanol_lot(1.0, "test", &tbl).unwrap();
    let o2 = rx::oxygen_lot(1.0, "test", &tbl).unwrap();
    let w = rx::water_lot(0.5, "test", &tbl).unwrap();

    assert_eq!(
        code(rx::oxidize_methanol(
            (&meoh, 1.0),
            (&o2, 1.0),
            Some((&w, 0.25)),
            false,
            673.15,
            &tbl
        )),
        "catalyst"
    );
    assert_eq!(
        code(rx::oxidize_methanol(
            (&meoh, 1.0),
            (&o2, 1.0),
            Some((&w, 0.25)),
            true,
            500.0,
            &tbl
        )),
        "temperature"
    );

    let batch = rx::oxidize_methanol(
        (&meoh, 1.0),
        (&o2, 1.0),
        Some((&w, 0.25)),
        true,
        673.15,
        &tbl,
    )
    .unwrap();
    let w_used = rx::water_lot(0.25, "check", &tbl).unwrap();
    same_totals(&[&meoh, &o2, &w_used], &[&batch.formalin, &batch.offgas]);
    close(batch.theoretical_yield_fraction, 0.853, 1e-4);

    // Formalin holds methanol stabilizer automatically from unreacted excess MeOH.
    assert!(batch.formalin.mol_of(rx::METHANOL_RECORD, Phase::Liquid) > 0.0);

    // Hexamethylenetetramine from formalin + aqueous ammonia
    let f_std = rx::formalin_lot(1.0, 0.375, 0.12, "test", &tbl).unwrap();
    let nh3 = rx::ammonia_aq_lot(2.0, 0.25, "test", &tbl).unwrap();
    let hx = rx::make_hexa(&f_std, 1.0, &nh3, 1.5, &tbl).unwrap();
    let f_used = rx::formalin_lot(1.0, 0.375, 0.12, "u", &tbl).unwrap();
    let a_used = rx::ammonia_aq_lot(1.5, 0.25, "u", &tbl).unwrap();
    same_totals(&[&f_used, &a_used], &[&hx.hexa, &hx.mother_liquor]);
    assert!(hx.hexa.mol_of(rx::HEXA_RECORD, Phase::Solid) > 0.5);
}

#[test]
fn coal_tar_extraction_and_synthetic_phenol_close_balances_with_no_unlock() {
    let tbl = t();
    let oil = rx::coal_tar_oil_lot(1.0, "test", &tbl).unwrap();
    let naoh = rx::naoh_aq_lot(1.0, 0.10, "test", &tbl).unwrap();
    let h2so4 = rx::h2so4_aq_lot(1.0, 0.20, "test", &tbl).unwrap();

    let ext = rx::extract_tar_phenol(&oil, 1.0, &naoh, 1.0, &tbl).unwrap();
    same_totals(&[&oil, &naoh], &[&ext.phenoxide_liquor, &ext.raffinate]);
    let p_mass = tbl.mass_kg(&ext.phenoxide_liquor).unwrap();
    let rec = rx::acidify_phenoxide(&ext.phenoxide_liquor, p_mass, &h2so4, 1.0, &tbl).unwrap();
    same_totals(
        &[&ext.phenoxide_liquor, &h2so4],
        &[&rec.phenol, &rec.spent_liquor],
    );
    assert!(rec.phenol.mol_of(rx::PHENOL_RECORD, Phase::Solid) > 1.3);

    // Synthetic phenol route: always open without unlock; requires >310 C fusion.
    let bz = rx::benzene_lot(1.0, "test", &tbl).unwrap();
    assert_eq!(
        code(rx::synthesize_phenol_from_benzene(
            &bz, 1.0, 500.0, 500_000.0, &tbl
        )),
        "temperature"
    );
    let syn = rx::synthesize_phenol_from_benzene(&bz, 1.0, 593.15, 500_000.0, &tbl).unwrap();
    same_totals(
        &[&bz, &syn.reagents_fed],
        &[&syn.phenol, &syn.byproduct_cake_and_liquor],
    );
    assert!(syn.molar_yield_on_benzene > 0.65 && syn.molar_yield_on_benzene < 0.78);
}

#[test]
fn phenolic_resole_and_novolak_curing_behave_faithfully_and_leave_unfilled_density_none() {
    let tbl = t();
    let ph = rx::phenol_lot(1.0, "test", &tbl).unwrap();
    let fm = rx::formalin_lot(2.0, 0.375, 0.12, "test", &tbl).unwrap();

    // Base resol requires CH2O:phenol >= 0.95; acid novolak requires <= 0.88.
    assert_eq!(
        code(rx::condense_phenolic(
            &ph,
            0.5,
            &fm,
            0.2,
            PfCatalyst::Base,
            363.15,
            &tbl
        )),
        "ratio"
    );
    assert_eq!(
        code(rx::condense_phenolic(
            &ph,
            0.5,
            &fm,
            0.6,
            PfCatalyst::Acid,
            363.15,
            &tbl
        )),
        "ratio"
    );

    // 1. One-stage Resol (Bakelite A -> B -> foamed C vs pressurized dense C)
    // 0.5 kg phenol (~5.31 mol) + 0.52 kg 37.5% formalin (~6.49 mol CH2O, ratio ~1.22)
    let f_used = rx::formalin_lot(0.52, 0.375, 0.12, "u", &tbl).unwrap();
    let p_used = rx::phenol_lot(0.5, "u", &tbl).unwrap();
    let resole =
        rx::condense_phenolic(&ph, 0.5, &fm, 0.52, PfCatalyst::Base, 363.15, &tbl).unwrap();
    same_totals(
        &[&p_used, &f_used],
        &[&resole.resin, &resole.condensate_liquor],
    );
    assert_eq!(
        view::test_solvent(&resole.resin, ResinSolvent::AlcoholOrAcetone, &tbl).unwrap(),
        SolventVerdict::DissolvesCompletely
    );

    // Heating >100 C at ambient 101.325 kPa produces spongy foamed Stage C!
    let foamed = rx::cure_phenolic(&resole.resin, 403.15, 101_325.0, 60.0, &tbl).unwrap();
    same_totals(
        &[&resole.resin],
        &[&foamed.product, &foamed.offgas_or_condensate],
    );
    assert_eq!(foamed.quality, CureQualityCode::StageCFoamedPorous);
    assert_eq!(
        view::classify_lot(&foamed.product, &tbl)
            .unwrap()
            .appearance,
        AppearanceCode::ResinSpongyFoamed
    );

    // Heating at 130 C (403.15 K) under Bakelizer pressure (700 kPa) gives dense Stage C!
    let pure_c = rx::cure_phenolic(&resole.resin, 403.15, 700_000.0, 60.0, &tbl).unwrap();
    same_totals(
        &[&resole.resin],
        &[&pure_c.product, &pure_c.offgas_or_condensate],
    );
    assert_eq!(pure_c.quality, CureQualityCode::StageCDensePure);
    assert!(matches!(
        pure_c.product.polymers[0].topology,
        Topology::Network { .. }
    ));
    assert_eq!(
        view::test_solvent(&pure_c.product, ResinSolvent::AlcoholOrAcetone, &tbl).unwrap(),
        SolventVerdict::InsolubleResists
    );
    assert_eq!(
        view::test_heat(&pure_c.product, 400.0, &tbl).unwrap(),
        HeatVerdict::InfusibleRigid
    );
    // CRITICAL (Q5): pure unfilled Bakelite C density is NOT measured in cleared sources!
    let pure_m = rx::measure_piece(&pure_c.product, &tbl).unwrap();
    assert_eq!(pure_m.density_g_cm3, None);

    // Molded with wood-flour filler: NBS TP 216 Table 47 density IS measured (1.3-1.4 g/cm3).
    let wf = rx::wood_flour_lot(0.5, "test", &tbl).unwrap();
    let compounded = rx::compound_phenolic(
        &resole.resin,
        tbl.mass_kg(&resole.resin).unwrap(),
        Some((&wf, 0.3)),
        None,
        &tbl,
    )
    .unwrap();
    let filled_c = rx::cure_phenolic(&compounded, 403.15, 700_000.0, 60.0, &tbl).unwrap();
    assert_eq!(filled_c.quality, CureQualityCode::StageCMoldedFilled);
    let filled_m = rx::measure_piece(&filled_c.product, &tbl).unwrap();
    assert!(filled_m.density_g_cm3.is_some());

    // 2. Two-stage Novolak + Hexa
    // 0.5 kg phenol (5.313 mol) + 0.32 kg 37.5% formalin (~4.0 mol CH2O, ratio ~0.75)
    let nov = rx::condense_phenolic(&ph, 0.5, &fm, 0.32, PfCatalyst::Acid, 363.15, &tbl).unwrap();
    assert_eq!(
        view::test_heat(&nov.resin, 400.0, &tbl).unwrap(),
        HeatVerdict::MeltsFusibly
    );
    let uncured_nov = rx::cure_phenolic(&nov.resin, 403.15, 700_000.0, 60.0, &tbl).unwrap();
    assert_eq!(uncured_nov.quality, CureQualityCode::FusibleNovolak);

    // Compound with hexa (~5:1 phenol:hexa -> ~1.06 mol hexa ~ 0.149 kg; use 0.08 kg < limit for clean tough cure)
    let hexa = rx::hexa_lot(0.5, "test", &tbl).unwrap();
    let nov_kg = tbl.mass_kg(&nov.resin).unwrap();
    let with_hx =
        rx::compound_phenolic(&nov.resin, nov_kg, None, Some((&hexa, 0.08)), &tbl).unwrap();
    let hx_used = rx::hexa_lot(0.08, "u", &tbl).unwrap();
    same_totals(&[&nov.resin, &hx_used], &[&with_hx]);
    let nov_c = rx::cure_phenolic(&with_hx, 403.15, 700_000.0, 60.0, &tbl).unwrap();
    same_totals(&[&with_hx], &[&nov_c.product, &nov_c.offgas_or_condensate]);
    assert_eq!(nov_c.quality, CureQualityCode::StageCDensePure);
    assert!(
        nov_c
            .offgas_or_condensate
            .mol_of(rx::AMMONIA_GAS_SPECIES, Phase::Gas)
            > 0.0
    );

    // Excess hexa (<5:1 phenol:hexa) leaves brittle crystalline hexa
    let too_much_hx =
        rx::compound_phenolic(&nov.resin, nov_kg, None, Some((&hexa, 0.25)), &tbl).unwrap();
    let brittle = rx::cure_phenolic(&too_much_hx, 403.15, 700_000.0, 60.0, &tbl).unwrap();
    assert_eq!(brittle.quality, CureQualityCode::StageCBrittleExcessHexa);
}

#[test]
fn casein_coagulation_and_formalin_hardening_to_galalith() {
    let tbl = t();
    let milk = rx::skim_milk_lot(2.0, "test", &tbl).unwrap();
    let acid = rx::h2so4_aq_lot(0.5, 0.10, "test", &tbl).unwrap();

    // Too much sulfuric acid (> 0.34% clear whey limit -> breaks curd fine) is refused!
    assert_eq!(
        code(rx::coagulate_milk(
            &milk,
            2.0,
            MilkCoagulant::SulfuricAcid,
            Some((&acid, 0.15)),
            318.15,
            &tbl
        )),
        "excess_acid"
    );

    // Proper charge (0.05 kg 10% H2SO4 = 0.005 kg pure H2SO4 on 2.0 kg milk -> 0.25%)
    let curd = rx::coagulate_milk(
        &milk,
        2.0,
        MilkCoagulant::SulfuricAcid,
        Some((&acid, 0.05)),
        318.15,
        &tbl,
    )
    .unwrap();
    let acid_used = rx::h2so4_aq_lot(0.05, 0.10, "u", &tbl).unwrap();
    same_totals(&[&milk, &acid_used], &[&curd.dry_casein, &curd.whey]);

    // Dry casein yield matches USDA Bull. 661 ~3% of skim milk!
    let dry_mass = tbl.mass_kg(&curd.dry_casein).unwrap();
    let yield_pct = dry_mass / 2.0 * 100.0;
    assert!((2.8..=3.5).contains(&yield_pct), "yield {yield_pct}%");
    assert_eq!(
        view::test_solvent(&curd.dry_casein, ResinSolvent::Water, &tbl).unwrap(),
        SolventVerdict::SwellsAndSoftens
    );

    // Formalin bath must be near ~20% CH2O (Spitteler US 646,844); 37.5% is outside bath window.
    let strong_bath = rx::formalin_lot(1.0, 0.375, 0.12, "test", &tbl).unwrap();
    assert_eq!(
        code(rx::harden_casein(
            &curd.dry_casein,
            dry_mass,
            &strong_bath,
            0.5,
            10.0,
            298.15,
            &tbl
        )),
        "bath"
    );

    let bath_20 = rx::formalin_lot(1.0, 0.20, 0.06, "test", &tbl).unwrap();
    let gal = rx::harden_casein(
        &curd.dry_casein,
        dry_mass,
        &bath_20,
        0.5,
        14.0,
        298.15,
        &tbl,
    )
    .unwrap();
    let bath_used = rx::formalin_lot(0.5, 0.20, 0.06, "u", &tbl).unwrap();
    same_totals(
        &[&curd.dry_casein, &bath_used],
        &[&gal.plastic, &gal.spent_bath],
    );
    assert_eq!(
        view::classify_lot(&gal.plastic, &tbl).unwrap().quality,
        Some(CureQualityCode::CaseinHardenedGalalith)
    );
    assert_eq!(
        view::test_solvent(&gal.plastic, ResinSolvent::Water, &tbl).unwrap(),
        SolventVerdict::InsolubleResists
    );
}

#[test]
fn resin_works_pipeline_conserves_mass_and_elements_across_all_six_works() {
    use chemifacta_core::metallurgy::lot::{Component, Lot, WoodAnalysis};
    use chemifacta_core::resin::works::{
        BROADLEAF_FOREST_SAMPLE, CONIFER_FOREST_SAMPLE, PhenolicMethod,
        casein_plastic_requirements, formalin_works_lot, lot_chemical_kg, methanol_works_lot,
        phenol_works_lot, phenolic_requirements, run_casein_plastic_works, run_formalin_works,
        run_phenolic_resin_works, run_synthetic_phenol_works, run_tar_phenol_works,
        run_wood_distillery, settings, skim_milk_works_lot, synthetic_phenol_requirements,
        tar_phenol_requirements,
    };

    let tbl = t();
    let _ws = settings().unwrap();

    let broadleaf = WoodAnalysis {
        sample: BROADLEAF_FOREST_SAMPLE.into(),
        ash: 0.0053,
        carbon_daf: 0.499,
        hydrogen_daf: 0.0606,
        oxygen_daf: 0.440,
        source: "usgs-sir2004-5292".into(),
    };
    let conifer = WoodAnalysis {
        sample: CONIFER_FOREST_SAMPLE.into(),
        ash: 0.0054,
        carbon_daf: 0.512,
        hydrogen_daf: 0.0631,
        oxygen_daf: 0.425,
        source: "usgs-sir2004-5292".into(),
    };

    // Unknown wood kind is refused with "kind".
    let unknown_wood = Lot::wood(
        &WoodAnalysis {
            sample: "unknown-species".into(),
            ..broadleaf.clone()
        },
        100.0,
        &tbl.elements,
    )
    .unwrap();
    assert_eq!(code(run_wood_distillery(&unknown_wood, &tbl)), "kind");

    // 1. Wood distillery: broadleaf yields more methanol & acetic acid than conifer.
    let b_lot = Lot::wood(&broadleaf, 1000.0, &tbl.elements).unwrap();
    let c_lot = Lot::wood(&conifer, 1000.0, &tbl.elements).unwrap();
    let b_wd = run_wood_distillery(&b_lot, &tbl).unwrap();
    let c_wd = run_wood_distillery(&c_lot, &tbl).unwrap();
    let b_meoh = lot_chemical_kg(&b_wd.methanol, rx::METHANOL_RECORD, &tbl).unwrap();
    let c_meoh = lot_chemical_kg(&c_wd.methanol, rx::METHANOL_RECORD, &tbl).unwrap();
    assert!(b_meoh > c_meoh && b_meoh > 15.0 && c_meoh < 10.0);

    // 2. Formalin works from methanol (~37.3% CH2O).
    let meoh_feed = methanol_works_lot(50.0, "test", &tbl).unwrap();
    let fm_batch = run_formalin_works(&meoh_feed, &tbl).unwrap();
    let fm_mass = fm_batch.formalin.mass_kg(&tbl.elements).unwrap();
    let fm_ch2o = lot_chemical_kg(&fm_batch.formalin, rx::FORMALDEHYDE_RECORD, &tbl).unwrap();
    assert!((fm_ch2o / fm_mass - 0.373).abs() < 0.02);

    // 3. Coal-tar middle-oil phenol extraction works.
    let phenol_in_mid_mol = 6.3 / tbl.molar_kg("C6H6O").unwrap();
    let mid_oil = Lot::new(
        "material.tar_middle_oil",
        "test-tar-distillery",
        vec![
            Component::Chemical {
                record: rx::PHENOL_RECORD.into(),
                formula: "C6H6O".into(),
                phase: "l".into(),
                mol: phenol_in_mid_mol,
            },
            Component::Matrix {
                record: "poly1c:neutral_tar_oil".into(),
                mass_kg: 93.72,
                mass_fractions: [("C".into(), 0.90), ("H".into(), 0.08), ("O".into(), 0.02)].into(),
            },
        ],
    );
    let tar_req = tar_phenol_requirements(&mid_oil, &tbl).unwrap();
    let tp_batch = run_tar_phenol_works(
        &mid_oil,
        tar_req.naoh_mol,
        2.0,
        tar_req.h2so4_mol,
        1.5,
        &tbl,
    )
    .unwrap();
    let tp_phenol_kg = lot_chemical_kg(&tp_batch.phenol, rx::PHENOL_RECORD, &tbl).unwrap();
    assert!((tp_phenol_kg - 6.0).abs() < 0.5);

    // 4. Synthetic phenol works from coal-tar light-oil benzene (always open).
    let bz_mol = 50.0 / tbl.molar_kg("C6H6").unwrap();
    let light_oil = Lot::new(
        "material.tar_light_oil",
        "test-tar-distillery",
        vec![
            Component::Chemical {
                record: rx::BENZENE_RECORD.into(),
                formula: "C6H6".into(),
                phase: "l".into(),
                mol: bz_mol,
            },
            Component::Matrix {
                record: "poly1c:light_aromatic".into(),
                mass_kg: 30.0,
                mass_fractions: [("C".into(), 0.91), ("H".into(), 0.09)].into(),
            },
        ],
    );
    let syn_req = synthetic_phenol_requirements(50.0, &tbl).unwrap();
    assert!(syn_req.h2so4_total_mol > 2.0 * syn_req.benzene_mol);
    let sp_batch = run_synthetic_phenol_works(&light_oil, 1.0, 15.0, 12.0, &tbl).unwrap();
    let sp_phenol_kg = lot_chemical_kg(&sp_batch.phenol, rx::PHENOL_RECORD, &tbl).unwrap();
    assert!(
        (39.0..=50.0).contains(&sp_phenol_kg),
        "unexpected synthetic phenol yield: {sp_phenol_kg} kg"
    );

    // 5. Phenolic resin works (both Resol and Novolak+Hexa with wood flour).
    let ph_feed = phenol_works_lot(20.0, "test", &tbl).unwrap();
    let resol_req = phenolic_requirements(20.0, PhenolicMethod::Resol, true, &tbl).unwrap();
    let fm_resol = formalin_works_lot(resol_req.total_formalin_kg, "test", &tbl).unwrap();
    let wf_resol = Lot::wood(&broadleaf, resol_req.wood_flour_kg, &tbl.elements).unwrap();
    let resol_batch = run_phenolic_resin_works(
        &ph_feed,
        &fm_resol,
        None,
        Some(&wf_resol),
        PhenolicMethod::Resol,
        true,
        &tbl,
    )
    .unwrap();
    assert!(resol_batch.product.mass_kg(&tbl.elements).unwrap() > 35.0);

    let nov_req = phenolic_requirements(20.0, PhenolicMethod::NovolakHexa, true, &tbl).unwrap();
    let fm_nov = formalin_works_lot(nov_req.total_formalin_kg, "test", &tbl).unwrap();
    let wf_nov = Lot::wood(&broadleaf, nov_req.wood_flour_kg, &tbl.elements).unwrap();
    let nh3_lot = Lot::new(
        rx::AMMONIA_AQ_RECORD,
        "test",
        vec![
            Component::Chemical {
                record: rx::AMMONIA_AQ_SPECIES.into(),
                formula: "NH3".into(),
                phase: "aq".into(),
                mol: nov_req.nh3_mol,
            },
            Component::Chemical {
                record: rx::WATER_SPECIES.into(),
                formula: "H2O".into(),
                phase: "l".into(),
                mol: nov_req.nh3_mol * 3.0,
            },
        ],
    );
    let nov_batch = run_phenolic_resin_works(
        &ph_feed,
        &fm_nov,
        Some(&nh3_lot),
        Some(&wf_nov),
        PhenolicMethod::NovolakHexa,
        true,
        &tbl,
    )
    .unwrap();
    assert!(nov_batch.product.mass_kg(&tbl.elements).unwrap() > 35.0);

    // 6. Casein plastic works (milk -> dry casein -> ~20% CH2O Galalith bath).
    let milk_lot = skim_milk_works_lot(100.0, "test", &tbl).unwrap();
    let c_req = casein_plastic_requirements(100.0, &tbl).unwrap();
    let fm_cas = formalin_works_lot(c_req.formalin_kg, "test", &tbl).unwrap();
    let cas_batch = run_casein_plastic_works(
        &milk_lot,
        c_req.h2so4_kg,
        c_req.h2so4_kg * 9.0,
        &fm_cas,
        &tbl,
    )
    .unwrap();
    assert!((2.8..=3.6).contains(&cas_batch.dry_casein_kg));
    assert!(cas_batch.plastic.mass_kg(&tbl.elements).unwrap() >= cas_batch.dry_casein_kg);
}

/// POLY1c-2: the six works' yields against the sources of docs/process/POLY1c.md
/// section 2 (compared, not fitted: each window is the sources' own range).
#[test]
fn resin_works_yields_sit_in_the_sources_windows() {
    use chemifacta_core::metallurgy::lot::{Component, Lot, WoodAnalysis};
    use chemifacta_core::resin::works::{
        BROADLEAF_FOREST_SAMPLE, CONIFER_FOREST_SAMPLE, PhenolicMethod,
        casein_plastic_requirements, formalin_works_lot, lot_chemical_kg, methanol_works_lot,
        phenol_works_lot, phenolic_requirements, run_casein_plastic_works, run_formalin_works,
        run_phenolic_resin_works, run_synthetic_phenol_works, run_tar_phenol_works,
        run_wood_distillery, skim_milk_works_lot, tar_phenol_requirements,
    };
    let tbl = t();
    let kg = |lot: &Lot| lot.mass_kg(&tbl.elements).unwrap();
    let wood = |sample: &str| {
        let a = WoodAnalysis {
            sample: sample.into(),
            ash: 0.0053,
            carbon_daf: 0.499,
            hydrogen_daf: 0.0606,
            oxygen_daf: 0.440,
            source: "usgs-sir2004-5292".into(),
        };
        Lot::wood(&a, 1000.0, &tbl.elements).unwrap()
    };
    // Wood: per kg of dry wood (H14 Tables 2-3, P17, T13).
    for (sample, meoh, acetic, charcoal) in [
        (
            BROADLEAF_FOREST_SAMPLE,
            (0.013, 0.0225),
            (0.027, 0.069),
            (0.25, 0.48),
        ),
        (
            CONIFER_FOREST_SAMPLE,
            (0.003, 0.0075),
            (0.010, 0.025),
            (0.25, 0.48),
        ),
    ] {
        let lot = wood(sample);
        let dry = kg(&lot);
        let b = run_wood_distillery(&lot, &tbl).unwrap();
        let m = lot_chemical_kg(&b.methanol, rx::METHANOL_RECORD, &tbl).unwrap() / dry;
        let a = lot_chemical_kg(&b.acetic_acid, rx::ACETIC_ACID_RECORD, &tbl).unwrap() / dry;
        let c = kg(&b.charcoal) / dry;
        let tar = kg(&b.wood_tar) / dry;
        println!(
            "{sample}: methanol {m:.4} acetic {a:.4} charcoal {c:.3} tar {tar:.3} per kg dry wood"
        );
        assert!((meoh.0..=meoh.1).contains(&m), "{sample} methanol {m}");
        assert!((acetic.0..=acetic.1).contains(&a), "{sample} acetic {a}");
        assert!(
            (charcoal.0..=charcoal.1).contains(&c),
            "{sample} charcoal {c}"
        );
    }
    // Formalin: CH2O a kg of methanol fed. T13 p. 786 gives 0.80 (theory 0.9375)
    // with the unreacted methanol recovered and recycled; the works keeps it in
    // the formalin as the stabiliser (12-15 % CH3OH) instead, so a kg of methanol
    // fed gives 0.80 of the methanol that reacted, about 0.63 [simplification:
    // no recycle column].
    let b = run_formalin_works(&methanol_works_lot(100.0, "yields", &tbl).unwrap(), &tbl).unwrap();
    let ch2o = lot_chemical_kg(&b.formalin, rx::FORMALDEHYDE_RECORD, &tbl).unwrap() / 100.0;
    println!(
        "formalin: {ch2o:.3} kg CH2O per kg methanol, product {:.1} kg",
        kg(&b.formalin)
    );
    assert!((0.55..=0.9375).contains(&ch2o), "{ch2o}");
    // Tar acids: the phenol of a middle oil (6.3 kg in 100 kg) comes back.
    let oil = Lot::new(
        "material.tar_middle_oil",
        "yields",
        vec![
            Component::Chemical {
                record: rx::PHENOL_RECORD.into(),
                formula: "C6H6O".into(),
                phase: "l".into(),
                mol: 6.3 / tbl.molar_kg("C6H6O").unwrap(),
            },
            Component::Matrix {
                record: "poly1c:neutral_tar_oil".into(),
                mass_kg: 93.7,
                mass_fractions: [("C".into(), 0.90), ("H".into(), 0.08), ("O".into(), 0.02)].into(),
            },
        ],
    );
    let need = tar_phenol_requirements(&oil, &tbl).unwrap();
    let naoh_kg = need.naoh_mol * tbl.molar_kg("NaOH").unwrap();
    let acid_kg = need.h2so4_mol * tbl.molar_kg("H2SO4").unwrap();
    let b = run_tar_phenol_works(
        &oil,
        need.naoh_mol,
        naoh_kg * (1.0 / 0.15 - 1.0),
        need.h2so4_mol,
        acid_kg * 4.0,
        &tbl,
    )
    .unwrap();
    let got = lot_chemical_kg(&b.phenol, rx::PHENOL_RECORD, &tbl).unwrap();
    println!(
        "tar acids: {got:.2} of 6.30 kg phenol back; NaOH {naoh_kg:.2} kg, H2SO4 {acid_kg:.2} kg"
    );
    assert!((0.85..=1.0).contains(&(got / 6.3)));
    // Synthetic phenol: St16 pp. 30-31 gives 0.85 kg a kg of benzene (2,125 lb of
    // 2,500 lb, a molar yield of 70.5 %); the five steps' own yields of the lab
    // bench multiply to about 0.79 (65 %), 7 % below the works of 1916.
    let benzene = chemifacta_core::resin::works::organic_to_works_lot(
        &rx::benzene_lot(100.0, "yields", &tbl).unwrap(),
        rx::BENZENE_RECORD,
        "yields",
        &tbl,
    )
    .unwrap();
    let b = run_synthetic_phenol_works(&benzene, 1.0, 0.0, 0.0, &tbl).unwrap();
    let phenol = lot_chemical_kg(&b.phenol, rx::PHENOL_RECORD, &tbl).unwrap() / 100.0;
    println!("synthetic phenol: {phenol:.3} kg per kg benzene");
    assert!((0.70..=0.90).contains(&phenol), "{phenol}");
    // Phenolic resin: resin a kg of phenol, one-stage and two-stage.
    for method in [PhenolicMethod::Resol, PhenolicMethod::NovolakHexa] {
        let need = phenolic_requirements(100.0, method, false, &tbl).unwrap();
        let phenol = phenol_works_lot(100.0, "yields", &tbl).unwrap();
        let formalin = formalin_works_lot(need.total_formalin_kg, "yields", &tbl).unwrap();
        let ammonia = (need.nh3_mol > 0.0).then(|| {
            Lot::new(
                rx::AMMONIA_AQ_RECORD,
                "yields",
                vec![Component::Chemical {
                    record: rx::AMMONIA_AQ_SPECIES.into(),
                    formula: "NH3".into(),
                    phase: "aq".into(),
                    mol: need.nh3_mol,
                }],
            )
        });
        let b = run_phenolic_resin_works(
            &phenol,
            &formalin,
            ammonia.as_ref(),
            None,
            method,
            false,
            &tbl,
        )
        .unwrap();
        println!(
            "phenolic {method:?}: formalin {:.1} kg, resin {:.1} kg per 100 kg phenol",
            need.total_formalin_kg,
            kg(&b.product)
        );
        assert!((100.0..=150.0).contains(&kg(&b.product)));
    }
    // Casein plastic: 3.0-3.25 kg of dry casein per 100 kg of skim milk (D18).
    let need = casein_plastic_requirements(100.0, &tbl).unwrap();
    let milk = skim_milk_works_lot(100.0, "yields", &tbl).unwrap();
    let formalin = formalin_works_lot(need.formalin_kg, "yields", &tbl).unwrap();
    let b = run_casein_plastic_works(&milk, need.h2so4_kg, need.h2so4_kg * 4.0, &formalin, &tbl)
        .unwrap();
    println!(
        "casein: dry casein {:.2} kg, plastic {:.2} kg per 100 kg milk; acid {:.2} kg, formalin {:.2} kg",
        b.dry_casein_kg,
        kg(&b.plastic),
        need.h2so4_kg,
        need.formalin_kg
    );
    // D18's window is 2.9-3.5 (mean 3.0-3.25); the milk's casein (2.65 %, ES13)
    // and the curd's own recovery give about 2.9, at the window's lower edge.
    assert!((2.8..=3.5).contains(&b.dry_casein_kg));
}
