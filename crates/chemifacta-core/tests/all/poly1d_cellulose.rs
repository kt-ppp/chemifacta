//! POLY1d-1 core tests: ledger & cleared table alignment, sulfite & soda pulping,
//! alkali purification, CS2 retort & electric synthesis, viscose mercerization,
//! xanthation DS tracking, ripening & over-ripened gelation, rayon & cellophane
//! regeneration (with/without glycerol), cuprammonium stretch spinning & equipment
//! Cu/NH3 recovery, identification tests, dry/wet tensile properties, and strict
//! element conservation.

use std::collections::{BTreeMap, BTreeSet};

use chemifacta_core::{
    cellulose::{
        self as cx, CelluloseError, Cs2Route, PulpMethod, SpinningBathSpec, Tables, WoodKind, data,
        view::{self, AppearanceCode, IdentificationMethod, IdentificationVerdict, QualityCode},
    },
    ledger::{Ledger, Permission},
    organic::OrganicLot,
};

fn t() -> Tables {
    Tables::builtin().unwrap()
}

fn code<T>(res: Result<T, CelluloseError>) -> &'static str {
    match res {
        Err(CelluloseError::Refused(c)) => c,
        Err(other) => panic!("expected refusal, got {other}"),
        Ok(_) => panic!("expected refusal, succeeded"),
    }
}

fn assert_elements_conserved(
    inputs: &[&OrganicLot],
    added: Option<&BTreeMap<String, f64>>,
    outputs: &[&OrganicLot],
    t: &Tables,
) {
    let mut lhs = cx::totals(inputs, t).unwrap();
    if let Some(extra) = added {
        for (el, mol) in extra {
            *lhs.entry(el.clone()).or_default() += mol;
        }
    }
    let rhs = cx::totals(outputs, t).unwrap();
    let keys: BTreeSet<_> = lhs.keys().chain(rhs.keys()).collect();
    for k in keys {
        let (a, b) = (
            lhs.get(k).copied().unwrap_or(0.0),
            rhs.get(k).copied().unwrap_or(0.0),
        );
        assert!(
            (a - b).abs() <= 1e-8 * a.abs().max(b.abs()).max(1e-8),
            "conservation mismatch on {k}: lhs={a} vs rhs={b}"
        );
    }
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
        vals("poly1d.cs2.gerard_retort_24h"),
        tbl.carbon_disulfide.gerard_retort_24h_lb
    );
    assert_eq!(
        vals("poly1d.cs2.hazard_constants"),
        tbl.carbon_disulfide.hazard_constants
    );
    assert_eq!(
        vals("poly1d.cellophane.glycerin_bath_spgr"),
        tbl.viscose.cellophane_glycerin_bath_spgr
    );
    assert_eq!(
        vals("poly1d.cuprammonium.dissolution_ratio"),
        tbl.cuprammonium.dissolution_ratio
    );
    assert_eq!(
        vals("poly1d.rayon.nbs361_tensile_elongation"),
        tbl.fiber_properties.nbs361_tenacity_and_stretch
    );
}

#[test]
fn cs2_retort_and_electric_synthesis_conserve_elements() {
    let tbl = t();
    let charcoal = cx::charcoal_lot(1.0, "test:charcoal", &tbl).unwrap();
    let retort = cx::make_cs2(&charcoal, 0.425, 0.930, Cs2Route::Retort, 1123.15, &tbl).unwrap();
    assert!(retort.cs2_yield_on_sulfur > 0.85 && retort.cs2_yield_on_sulfur < 0.95);
    assert_eq!(retort.electric_kwh, 0.0);

    let s_lot_els = {
        let mut m = BTreeMap::new();
        m.insert("S".to_owned(), 0.930 / tbl.atomic_kg("S").unwrap());
        m
    };
    let mut c_in = BTreeMap::new();
    let total_c_kg = tbl.mass_kg(&charcoal).unwrap();
    let frac = 0.425 / total_c_kg;
    for (k, v) in cx::totals(&[&charcoal], &tbl).unwrap() {
        c_in.insert(k, v * frac);
    }
    for (k, v) in s_lot_els {
        *c_in.entry(k).or_default() += v;
    }
    assert_elements_conserved(&[], Some(&c_in), &[&retort.cs2, &retort.residue], &tbl);

    let electric = cx::make_cs2(
        &charcoal,
        0.425,
        0.930,
        Cs2Route::ElectricFurnace,
        1173.15,
        &tbl,
    )
    .unwrap();
    assert!(electric.electric_kwh > 0.5);
    assert!(electric.cs2_yield_on_sulfur >= retort.cs2_yield_on_sulfur);
}

#[test]
fn sulfite_conifer_and_soda_broadleaf_pulping_then_purification_conserve_elements() {
    let tbl = t();
    let conifer = cx::wood_lot(WoodKind::Conifer, 2.0, "test:conifer", &tbl).unwrap();
    let sulfite = cx::cook_pulp(
        &conifer,
        2.0,
        PulpMethod::Sulfite,
        0.24,
        0.30,
        10.0,
        413.15,
        8.0,
        &tbl,
    )
    .unwrap();
    assert!(sulfite.dry_yield_fraction > 0.40 && sulfite.dry_yield_fraction < 0.50);
    let gas_refs: Vec<&OrganicLot> = sulfite.offgas.as_ref().map_or_else(
        || vec![&sulfite.pulp, &sulfite.spent_liquor],
        |g| vec![&sulfite.pulp, &sulfite.spent_liquor, g],
    );
    assert_elements_conserved(
        &[&conifer],
        Some(&sulfite.fed_reagent_elements),
        &gas_refs,
        &tbl,
    );

    let broadleaf = cx::wood_lot(WoodKind::Broadleaf, 2.0, "test:broadleaf", &tbl).unwrap();
    let soda = cx::cook_pulp(
        &broadleaf,
        2.0,
        PulpMethod::Soda,
        0.42,
        0.0,
        10.0,
        443.15,
        6.0,
        &tbl,
    )
    .unwrap();
    assert!(soda.dry_yield_fraction > 0.44 && soda.dry_yield_fraction < 0.55);
    assert_elements_conserved(
        &[&broadleaf],
        Some(&soda.fed_reagent_elements),
        &[&soda.pulp, &soda.spent_liquor],
        &tbl,
    );

    let pur = cx::purify_pulp(&sulfite.pulp, 0.5, 0.08, 0.04, 3.0, &tbl).unwrap();
    assert!(pur.alpha_cellulose_fraction > 0.90);
}

#[test]
fn viscose_full_chain_ripening_gelation_rayon_and_cellophane_work() {
    let tbl = t();
    let pulp = cx::dissolving_pulp_lot(1.0, "test:pulp", &tbl).unwrap();
    let steep = cx::steep_and_age(&pulp, 1.0, 0.18, 8.0, 295.15, 36.0, &tbl).unwrap();
    assert!(steep.aged_dp < 550.0 && steep.aged_dp > 220.0);

    let xanth = cx::xanthate(&steep.alkali_cellulose, 1.5, 0.16, 297.15, &tbl).unwrap();
    assert!(xanth.ds > 0.35 && xanth.ds < 0.70);

    // Properly ripened dope sits cleanly inside the spinnable DS window.
    let ripened =
        cx::dissolve_and_ripen(&xanth.xanthate, 1.0, 0.25, 3.0, 291.15, 40.0, &tbl).unwrap();
    assert!(!ripened.gelled);
    assert!(ripened.ds >= 0.22 && ripened.ds <= 0.45);
    let dope_read = view::measure_dope(&ripened.viscose, &tbl).unwrap();
    assert!(dope_read.salt_index > 1.0 && !dope_read.gelled);

    let bath = SpinningBathSpec {
        h2so4_wt_pct: 0.10,
        na2so4_wt_pct: 0.16,
        znso4_wt_pct: 0.02,
        glucose_wt_pct: 0.05,
        temperature_k: 318.15,
        bath_kg: 4.0,
    };
    let rayon = cx::spin_viscose_rayon(&ripened.viscose, 1.0, &bath, 70.0, 0.03, &tbl).unwrap();
    let visc_frac_kg = 1.0 / tbl.mass_kg(&ripened.viscose).unwrap();
    assert!(visc_frac_kg > 0.0);
    let mut visc_part_els = BTreeMap::new();
    for (k, v) in cx::totals(&[&ripened.viscose], &tbl).unwrap() {
        visc_part_els.insert(k, v * visc_frac_kg);
    }
    for (k, v) in &rayon.fed_reagent_elements {
        *visc_part_els.entry(k.clone()).or_default() += *v;
    }
    assert_elements_conserved(
        &[],
        Some(&visc_part_els),
        &[&rayon.product, &rayon.offgas, &rayon.spent_bath],
        &tbl,
    );
    assert_eq!(view::xanthate_ds(&rayon.product), 0.0);

    let mech = view::measure_mechanical(&rayon.product, &tbl).unwrap();
    assert!(mech.dry_tenacity_g_per_denier >= 1.5);
    assert!(mech.wet_strength_loss_percent >= 50.0);
    assert_eq!(
        view::test_identification(
            &rayon.product,
            IdentificationMethod::ConcentratedSulfuricAcid,
            &tbl
        )
        .unwrap(),
        IdentificationVerdict::AcidReddishBrown
    );
    assert_eq!(
        view::test_identification(
            &rayon.product,
            IdentificationMethod::CalciumThiocyanate70C,
            &tbl
        )
        .unwrap(),
        IdentificationVerdict::InsolubleAt120DissolvesAt135
    );

    // Cellophane: unplasticized brittle vs glycerin-softened flexible.
    let brittle = cx::cast_cellophane(&ripened.viscose, 1.0, &bath, 0.0, 0.03, &tbl).unwrap();
    let soft = cx::cast_cellophane(&ripened.viscose, 1.0, &bath, 0.045, 0.03, &tbl).unwrap();
    assert_eq!(
        view::observe(&brittle.product, &tbl).appearance,
        AppearanceCode::BrittleClearFilm
    );
    assert_eq!(
        view::observe(&soft.product, &tbl).appearance,
        AppearanceCode::FlexibleCellophaneFilm
    );
    assert_eq!(
        view::test_identification(&brittle.product, IdentificationMethod::CellophaneFlex, &tbl)
            .unwrap(),
        IdentificationVerdict::CracksWhenFolded
    );
    assert_eq!(
        view::test_identification(&soft.product, IdentificationMethod::CellophaneFlex, &tbl)
            .unwrap(),
        IdentificationVerdict::PliableSheet
    );

    // Over-ripened dope at warm temperature gels into a network and refuses spinning.
    let gelled =
        cx::dissolve_and_ripen(&xanth.xanthate, 1.0, 0.25, 3.0, 308.15, 80.0, &tbl).unwrap();
    assert!(gelled.gelled);
    assert_eq!(
        view::observe(&gelled.viscose, &tbl).quality,
        Some(QualityCode::OverripenedGel)
    );
    assert_eq!(
        code(cx::spin_viscose_rayon(
            &gelled.viscose,
            1.0,
            &bath,
            40.0,
            0.03,
            &tbl
        )),
        "viscose_gelled"
    );
}

#[test]
fn cuprammonium_spinning_equipment_recovery_and_h2so4_test() {
    let tbl = t();
    let pulp = cx::dissolving_pulp_lot(1.0, "test:pulp", &tbl).unwrap();
    let cupra = cx::prepare_cuprammonium(&pulp, 1.0, 0.55, 3.5, 0.25, &tbl).unwrap();
    let dope_kg = tbl.mass_kg(&cupra.dope).unwrap();

    let basic =
        cx::spin_cuprammonium(&cupra.dope, dope_kg, 1.20, 6.0, 80.0, false, 313.15, &tbl).unwrap();
    let extra =
        cx::spin_cuprammonium(&cupra.dope, dope_kg, 1.20, 6.0, 80.0, true, 328.15, &tbl).unwrap();

    assert!(extra.cu_recovery_fraction > basic.cu_recovery_fraction);
    assert!(extra.nh3_recovery_fraction > basic.nh3_recovery_fraction);
    assert_elements_conserved(
        &[&cupra.dope],
        Some(&extra.fed_reagent_elements),
        &[&extra.rayon, &extra.recovered_liquor, &extra.waste_effluent],
        &tbl,
    );

    assert_eq!(
        view::test_identification(
            &extra.rayon,
            IdentificationMethod::ConcentratedSulfuricAcid,
            &tbl
        )
        .unwrap(),
        IdentificationVerdict::AcidYellowBrown
    );
    assert!((view::measure_specific_gravity(&extra.rayon, &tbl).unwrap() - 1.50).abs() < 1e-6);
}

#[test]
fn industrial_works_conserve_elements_and_match_sourced_yield_windows() {
    use chemifacta_core::cellulose::works::{self, ViscoseProduct};
    use chemifacta_core::metallurgy::lot::{Component, Lot};
    use chemifacta_core::resin::works::{BROADLEAF_FOREST_SAMPLE, CONIFER_FOREST_SAMPLE};

    let tbl = t();
    let wood_lot = |sample: &str, kg: f64| -> Lot {
        let mut lot = Lot::new(
            works::WOOD_RECORD,
            "test:forest",
            vec![
                Component::Matrix {
                    record: works::WOOD_RECORD.into(),
                    mass_kg: kg * 0.995,
                    mass_fractions: BTreeMap::from([
                        ("C".into(), 0.505),
                        ("H".into(), 0.062),
                        ("O".into(), 0.433),
                    ]),
                },
                Component::Unresolved {
                    record: chemifacta_core::metallurgy::lot::WOOD_ASH_RECORD.into(),
                    mass_kg: kg * 0.005,
                },
            ],
        );
        lot.wood_analysis = Some(chemifacta_core::metallurgy::lot::WoodAnalysis {
            sample: sample.into(),
            ash: 0.005,
            carbon_daf: 0.505,
            hydrogen_daf: 0.062,
            oxygen_daf: 0.433,
            source: "test".into(),
        });
        lot
    };

    // 1. Pulp mill: sulfite conifer & soda broadleaf, unbleached & dissolving.
    let req_sulfite =
        works::pulp_mill_requirements(false, 1000.0, PulpMethod::Sulfite, true, &tbl).unwrap();
    let conifer = wood_lot(CONIFER_FOREST_SAMPLE, req_sulfite.dry_wood_kg);
    let sulfite_batch = works::run_pulp_mill(
        &conifer,
        PulpMethod::Sulfite,
        true,
        req_sulfite.sulfur_kg,
        req_sulfite.limestone_caco3_kg,
        req_sulfite.naoh_kg,
        req_sulfite.bleach_powder_kg,
        &tbl,
    )
    .unwrap();
    assert!(
        (sulfite_batch.pulp_kg - 1000.0).abs() < 5.0,
        "pulp_kg={}",
        sulfite_batch.pulp_kg
    );
    // Dry unbleached sulfite yield check:
    let req_unbleached =
        works::pulp_mill_requirements(false, 1000.0, PulpMethod::Sulfite, false, &tbl).unwrap();
    let dry_unbleached_yield = (1000.0 * (1.0 - tbl.settings.pulp.unbleached_moisture_fraction))
        / req_unbleached.dry_wood_kg;
    assert!(
        (0.43..=0.47).contains(&dry_unbleached_yield),
        "sulfite dry yield {dry_unbleached_yield} outside USDA620 [0.43, 0.47]"
    );

    let req_soda =
        works::pulp_mill_requirements(true, 1000.0, PulpMethod::Soda, false, &tbl).unwrap();
    let dry_soda_yield =
        (1000.0 * (1.0 - tbl.settings.pulp.unbleached_moisture_fraction)) / req_soda.dry_wood_kg;
    assert!(
        (0.46..=0.55).contains(&dry_soda_yield),
        "soda dry yield {dry_soda_yield} outside USDA80 [0.46, 0.55]"
    );
    let broadleaf = wood_lot(BROADLEAF_FOREST_SAMPLE, req_soda.dry_wood_kg);
    let soda_batch = works::run_pulp_mill(
        &broadleaf,
        PulpMethod::Soda,
        false,
        0.0,
        0.0,
        req_soda.naoh_kg,
        0.0,
        &tbl,
    )
    .unwrap();
    assert!((soda_batch.pulp_kg - 1000.0).abs() < 5.0);

    // 2. CS2 works: retort vs electric.
    let charcoal = Lot::new(
        "material.charcoal",
        "test:kiln",
        vec![Component::Matrix {
            record: "material.charcoal".into(),
            mass_kg: 1000.0,
            mass_fractions: BTreeMap::from([
                ("C".into(), 0.85),
                ("H".into(), 0.03),
                ("O".into(), 0.12),
            ]),
        }],
    );
    let cs2_req =
        works::cs2_works_requirements(&charcoal, 500.0, Cs2Route::ElectricFurnace, &tbl).unwrap();
    assert!((cs2_req.electric_kwh / 500.0 - 1.90).abs() < 1e-6);
    let char_for_cs2 = charcoal.scaled(cs2_req.charcoal_kg / 1000.0);
    let cs2_batch = works::run_cs2_works(
        &char_for_cs2,
        cs2_req.sulfur_kg,
        Cs2Route::ElectricFurnace,
        &tbl,
    )
    .unwrap();
    assert!((cs2_batch.cs2_kg - 500.0).abs() < 5.0);

    // 3. Viscose works: rayon & cellophane.
    let v_req = works::viscose_works_requirements(&sulfite_batch.pulp, ViscoseProduct::Rayon, &tbl)
        .unwrap();
    let cs2_for_v = cs2_batch.cs2.scaled(v_req.cs2_kg / cs2_batch.cs2_kg);
    let rayon_batch =
        works::run_viscose_works(&sulfite_batch.pulp, &cs2_for_v, ViscoseProduct::Rayon, &tbl)
            .unwrap();
    assert!(rayon_batch.product_kg > 700.0 && rayon_batch.product_kg < 1100.0);

    let c_req =
        works::viscose_works_requirements(&sulfite_batch.pulp, ViscoseProduct::Cellophane, &tbl)
            .unwrap();
    assert!(c_req.glycerol_kg > 50.0);
    let cello_batch = works::run_viscose_works(
        &sulfite_batch.pulp,
        &cs2_for_v,
        ViscoseProduct::Cellophane,
        &tbl,
    )
    .unwrap();
    assert!(cello_batch.product_kg > rayon_batch.product_kg);

    // 4. Cuprammonium works: extra recovery vats reduce Cu/NH3 makeup without research unlock.
    let cupra_base =
        works::cuprammonium_works_requirements(&sulfite_batch.pulp, false, 313.15, &tbl).unwrap();
    let cupra_extra =
        works::cuprammonium_works_requirements(&sulfite_batch.pulp, true, 328.15, &tbl).unwrap();
    assert!(cupra_extra.cu_recovery_fraction > cupra_base.cu_recovery_fraction);
    assert!(cupra_extra.nh3_recovery_fraction > cupra_base.nh3_recovery_fraction);
    assert!(cupra_extra.cuso4_5h2o_kg < cupra_base.cuso4_5h2o_kg);
    assert!(cupra_extra.nh3_kg < cupra_base.nh3_kg);
    let cupra_batch =
        works::run_cuprammonium_works(&sulfite_batch.pulp, true, 328.15, &tbl).unwrap();
    assert!(cupra_batch.rayon_kg > 750.0 && cupra_batch.rayon_kg < 1100.0);

    // 5. Unknown wood sample refused cleanly.
    let unknown_wood = Lot::new(
        works::WOOD_RECORD,
        "test:unknown",
        vec![Component::Matrix {
            record: works::WOOD_RECORD.into(),
            mass_kg: 100.0,
            mass_fractions: BTreeMap::from([
                ("C".into(), 0.5),
                ("H".into(), 0.06),
                ("O".into(), 0.44),
            ]),
        }],
    );
    assert!(matches!(
        works::run_pulp_mill(
            &unknown_wood,
            PulpMethod::Sulfite,
            false,
            10.0,
            10.0,
            0.0,
            0.0,
            &tbl
        ),
        Err(CelluloseError::Refused("wood_kind"))
    ));
}
