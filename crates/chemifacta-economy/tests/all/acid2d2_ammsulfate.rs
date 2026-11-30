//! ACID2d-2 tests:
//! 1. Coke oven gas scrubber retrofit & split tar / ammonia-liquor disposal;
//! 2. Ammonium sulfate works (Feldmann still + H2SO4 saturator, quicklime
//!    fixed-NH3 liberation vs unstripped river effluent, mother-liquor recycle,
//!    boiler heat balance < 12 GJ/t, crew bounds 2..6 over 0.1..50 t/day);
//! 3. Leblanc HCl packed absorption tower retrofit (volume-proportional silver,
//!    0..5x NaCl water range, PILOT vs IND scale invariance, works_store["hydrochloric_acid"],
//!    residual HCl(g) emission);
//! 4. Element (N, S, Cl), mass, and energy conservation + determinism + old-save loading.

use chemifacta_core::{
    element::ElementTable,
    fertilizer::{Amounts, MATERIAL_AMMONIUM_SULFATE, MATERIAL_HYDROCHLORIC_ACID},
    metallurgy::{carbonization, lot::Lot},
};
use chemifacta_economy::{
    Economy, LedgerCategory, LedgerRegion,
    regional::{
        works::{
            AMMONIUM_SULFATE, AmmoniumSulfateInput, BENCH_ITEMS, HYDROCHLORIC_ACID, KilnFuel,
            LIQUOR, QUICKLIME, TAR, WorksKind, WorksReason, WorksRefusal, WorksSettings,
        },
        *,
    },
};
use chemifacta_environment::{Chemical, Micrograms, Phase, Stock};
use chemifacta_industry::scenario::fully_surveyed_knowledge;
use chemifacta_logistics::NodeId;
use chemifacta_process::soda::{SodaRoute, SodaSettings};
use chemifacta_world::Region;

fn surveyed_region() -> Region {
    let mut region = Region::generate(0x4348454d).unwrap();
    for report in fully_surveyed_knowledge(&region).unwrap().reports() {
        region.apply_survey(report.clone()).unwrap();
    }
    region
}

fn city_node(region: &Region) -> (NodeId, chemifacta_world::Position) {
    let topology =
        chemifacta_industry::public::PublicScenario::build(region, region.knowledge()).unwrap();
    let city_pos = region.truth().cities()[0].position;
    let id = topology
        .network
        .nodes()
        .values()
        .find(|n| n.position == city_pos)
        .unwrap()
        .id;
    (id, city_pos)
}

fn rich_economy() -> Economy {
    let mut economy = Economy::new(93).unwrap();
    economy
        .credit(LedgerCategory::Sale, 200_000_000, "ACID2d-2 test capital")
        .unwrap();
    economy
}

fn check_conservation(runtime: &RegionalIndustry, region: &Region) {
    let m_audit = runtime.conservation_audit(region).unwrap();
    assert!(m_audit.balanced, "regional mass audit failed: {m_audit:?}");
    let w_audit = runtime.works_audit().unwrap();
    assert!(w_audit.balanced, "works element audit failed: {w_audit:?}");
}

#[test]
fn ammonium_sulfate_crew_bounds_and_invalid_inputs_rejected() {
    let settings = WorksSettings::bundled().unwrap();
    assert_eq!(
        settings
            .crew(WorksKind::AmmoniumSulfateWorks, 100_000)
            .unwrap(),
        2
    );
    assert_eq!(
        settings
            .crew(WorksKind::AmmoniumSulfateWorks, 5_000_000)
            .unwrap(),
        2
    );
    assert_eq!(
        settings
            .crew(WorksKind::AmmoniumSulfateWorks, 50_000_000)
            .unwrap(),
        6
    );

    assert!(BENCH_ITEMS.contains(&LIQUOR));
    assert!(BENCH_ITEMS.contains(&HYDROCHLORIC_ACID));
    assert!(BENCH_ITEMS.contains(&AMMONIUM_SULFATE));

    let mut region = surveyed_region();
    let economy = rich_economy();
    let runtime = RegionalIndustry::new(&mut region).unwrap();
    let (_, pos) = city_node(&region);

    assert!(matches!(
        runtime.quote_ammonium_sulfate_works(
            &region,
            &economy,
            pos,
            99_000,
            AmmoniumSulfateInput {
                fuel: KilnFuel::Coal,
                feed: Default::default(),
            },
        ),
        Err(RegionalError::Works(WorksRefusal::InvalidRate))
    ));
    assert!(matches!(
        runtime.quote_ammonium_sulfate_works(
            &region,
            &economy,
            pos,
            50_001_000,
            AmmoniumSulfateInput {
                fuel: KilnFuel::Coal,
                feed: Default::default(),
            },
        ),
        Err(RegionalError::Works(WorksRefusal::InvalidRate))
    ));
}

#[test]
fn coke_scrubber_split_disposal_and_ammonium_sulfate_heat_conservation() {
    let mut region = surveyed_region();
    let mut economy = rich_economy();
    let mut runtime = RegionalIndustry::new(&mut region).unwrap();
    let (_, pos) = city_node(&region);

    let pilot = carbonization::pilot().unwrap();
    let coal_entry = pilot
        .entries
        .iter()
        .find(|e| e.sample == "usbm-b510-390")
        .unwrap();
    let el = ElementTable::builtin().unwrap();
    let coal_lot = Lot::coal(&coal_entry.analysis(), 400_000.0, &el).unwrap();
    let coal_ug = (coal_lot.mass_kg(&el).unwrap() * 1e9).round() as u128;
    let coal_stock = Stock::new([(
        Chemical::new("C", Phase::Solid).unwrap(),
        Micrograms(coal_ug),
    )])
    .unwrap();
    runtime
        .receive_interregion_lot(2, "test-coal", &coal_stock, &coal_lot)
        .unwrap();

    // Build coke ovens (20 t/day).
    let oven_id = runtime
        .build_works_in(
            &region,
            WorksKind::CokeOvens,
            pos,
            20_000_000,
            None,
            None,
            None,
            &mut economy,
            LedgerRegion::HOME,
        )
        .unwrap();

    // Day 1 WITHOUT scrubber: fixed NH3 in liquor only; free NH3 leaves in gas.
    runtime.advance_day(&mut region, &mut economy).unwrap();
    check_conservation(&runtime, &region);
    let amt_no_scrub = Amounts::of(runtime.works_store().get(LIQUOR).unwrap()).unwrap();
    let nh3_no_scrub_kg = amt_no_scrub.nh3_aq * 0.017031;
    assert!(
        nh3_no_scrub_kg > 5.0 && nh3_no_scrub_kg < 25.0,
        "unexpected fixed NH3 yield without scrubber: {nh3_no_scrub_kg} kg"
    );

    // Split disposal: dispose ONLY ammonia liquor, leaving tar in warehouse.
    let tar_before = runtime.works_item_kg(TAR).unwrap();
    assert!(tar_before > 500.0);
    runtime
        .dispose_works_liquor(&region, &mut economy, LedgerRegion::HOME)
        .unwrap();
    assert_eq!(runtime.works_item_kg(LIQUOR).unwrap(), 0.0);
    assert!((runtime.works_item_kg(TAR).unwrap() - tar_before).abs() < 1e-6);
    assert!(matches!(
        runtime.dispose_works_liquor(&region, &mut economy, LedgerRegion::HOME),
        Err(RegionalError::Works(WorksRefusal::NoLiquor))
    ));
    runtime
        .dispose_works_tar(&region, &mut economy, LedgerRegion::HOME)
        .unwrap();
    assert_eq!(runtime.works_item_kg(TAR).unwrap(), 0.0);

    // Retrofit gas scrubber to coke ovens!
    let scrub_cost = runtime
        .add_scrubber(oven_id, &mut economy, LedgerRegion::HOME)
        .unwrap();
    assert!(scrub_cost > 0);
    assert!(matches!(
        runtime.add_scrubber(oven_id, &mut economy, LedgerRegion::HOME),
        Err(RegionalError::Works(WorksRefusal::InvalidScrubber))
    ));

    for _ in 0..3 {
        runtime.advance_day(&mut region, &mut economy).unwrap();
        check_conservation(&runtime, &region);
    }
    let oven_rec = runtime.works()[&oven_id].last.as_ref().unwrap();
    let captured_nh3 = oven_rec.coke_scrubber_nh3_kg.unwrap();
    assert!(
        captured_nh3 > 25.0 && captured_nh3 < 45.0,
        "unexpected daily captured NH3: {captured_nh3}"
    );
    let amt_scrub = Amounts::of(runtime.works_store().get(LIQUOR).unwrap()).unwrap();
    let total_nh3_scrub_kg = amt_scrub.nh3_aq * 0.017031;
    assert!(
        (total_nh3_scrub_kg - 3.0 * (nh3_no_scrub_kg + captured_nh3)).abs() < 1.0,
        "expected ~3x (fixed+captured), got {total_nh3_scrub_kg} vs fixed={nh3_no_scrub_kg}, cap={captured_nh3}"
    );

    // Build ammonium sulfate works (0.5 t/day = 500_000 g/day): stops without H2SO4!
    let as_id = runtime
        .build_ammonium_sulfate_works_in(
            &region,
            pos,
            500_000,
            AmmoniumSulfateInput {
                fuel: KilnFuel::Coal,
                feed: Default::default(),
            },
            &mut economy,
            LedgerRegion::HOME,
        )
        .unwrap();
    runtime.advance_day(&mut region, &mut economy).unwrap();
    assert_eq!(
        runtime.works()[&as_id].reason,
        Some(WorksReason::NoSulfuricAcid)
    );

    // Add chamber H2SO4 to depot & test without quicklime first, then with quicklime.
    let acid_stock = Stock::new([
        (
            Chemical::new("H2SO4", Phase::Liquid).unwrap(),
            Micrograms(5_000_000_000_000),
        ),
        (
            Chemical::new("H2O", Phase::Liquid).unwrap(),
            Micrograms(3_025_000_000_000),
        ),
    ])
    .unwrap();
    runtime
        .receive_interregion("sulfuric_acid", &acid_stock)
        .unwrap();

    // Without quicklime: runs on free NH3 only; fixed NH3 goes to effluent.
    runtime.advance_day(&mut region, &mut economy).unwrap();
    check_conservation(&runtime, &region);
    let rec_no_lime = runtime.works()[&as_id]
        .last
        .as_ref()
        .unwrap()
        .ammonium_sulfate
        .as_ref()
        .unwrap()
        .clone();
    assert_eq!(rec_no_lime.quicklime_kg, 0.0);
    assert!(
        rec_no_lime.effluent_kg > 400.0 && rec_no_lime.effluent_kg < 500.0,
        "unexpected effluent mass for 500 kg/day feed: {}",
        rec_no_lime.effluent_kg
    );

    // Provide quicklime -> liberates fixed NH3 as well, recycles mother liquor across days.
    let lime_lot = Lot::new(
        "material.quicklime",
        "test-lime",
        vec![chemifacta_core::metallurgy::lot::Component::Chemical {
            record: "species.legacy_024".into(),
            formula: "CaO".into(),
            phase: "s".into(),
            mol: 5000.0,
        }],
    );
    runtime.receive_works_item(QUICKLIME, &lime_lot).unwrap();

    let mut total_as_kg = 0.0;
    let mut total_heat_gj = 0.0;
    for _ in 0..4 {
        runtime.advance_day(&mut region, &mut economy).unwrap();
        check_conservation(&runtime, &region);
        let rec = runtime.works()[&as_id]
            .last
            .as_ref()
            .unwrap()
            .ammonium_sulfate
            .as_ref()
            .unwrap()
            .clone();
        total_as_kg += rec.crystallized_kg;
        total_heat_gj += rec.still_heat_gj;
        assert!(rec.quicklime_kg > 0.0);
        assert!(rec.mother_liquor_kg > 0.0);
        assert!(rec.effluent_kg > 0.0);
    }
    assert!(total_as_kg > 100.0);
    let gj_per_t = total_heat_gj / (total_as_kg / 1000.0);
    assert!(
        gj_per_t < 12.0,
        "heat balance should be < 12 GJ/t, got {gj_per_t}"
    );

    let as_lot = runtime.ammonium_sulfate_lot().unwrap();
    assert_eq!(as_lot.material, MATERIAL_AMMONIUM_SULFATE);

    // Old-save roundtrip omitting newly added optional fields.
    let mut raw: serde_json::Value = serde_json::to_value(&runtime).unwrap();
    raw.as_object_mut().unwrap().remove("liquor_free_nh3_mol");
    let reloaded: RegionalIndustry = serde_json::from_value(raw).unwrap();
    reloaded.validate(&region).unwrap();

    // Demolishing AS works preserves strict N/S/mass conservation.
    runtime.remove_works(as_id).unwrap();
    runtime.advance_day(&mut region, &mut economy).unwrap();
    check_conservation(&runtime, &region);
}

#[test]
fn leblanc_hcl_absorber_captures_acid_scales_invariantly_and_conserves_cl() {
    let mut region = surveyed_region();
    let mut economy = rich_economy();
    let mut runtime = RegionalIndustry::new(&mut region).unwrap();
    let (city_id, _) = city_node(&region);

    let leblanc_settings = SodaSettings {
        fuel_model_revision: 3,
        ..SodaSettings::default()
    };
    let pilot_id = runtime
        .build_scaled_in(
            &mut region,
            city_id,
            SodaRoute::Leblanc,
            leblanc_settings.clone(),
            FactorySize::Pilot,
            0.1,
            &mut economy,
            LedgerRegion::HOME,
        )
        .unwrap();
    let ind_id = runtime
        .build_scaled_in(
            &mut region,
            city_id,
            SodaRoute::Leblanc,
            leblanc_settings,
            FactorySize::Pilot,
            1.0,
            &mut economy,
            LedgerRegion::HOME,
        )
        .unwrap();

    let (pilot_cost, pilot_def_w, pilot_max_w) = runtime.hcl_absorber_quote(pilot_id).unwrap();
    let (ind_cost, _ind_def_w, _ind_max_w) = runtime.hcl_absorber_quote(ind_id).unwrap();
    let ratio = ind_cost as f64 / pilot_cost as f64;
    assert!(
        (ratio - 10.0).abs() < 0.25,
        "cost ratio should be ~10x, got {ratio} ({ind_cost}/{pilot_cost})"
    );
    assert!((pilot_def_w / (pilot_max_w / 5.0) - 1.43).abs() < 1e-6);

    let actual_cost = runtime
        .add_hcl_absorber(pilot_id, &region, &mut economy, LedgerRegion::HOME)
        .unwrap();
    assert_eq!(actual_cost, pilot_cost);
    runtime
        .add_hcl_absorber(ind_id, &region, &mut economy, LedgerRegion::HOME)
        .unwrap();
    assert!(
        runtime
            .set_hcl_absorber_water(pilot_id, pilot_max_w + 1.0)
            .is_err()
    );
    assert!(runtime.set_hcl_absorber_water(pilot_id, -0.1).is_err());

    let snap_region = region.clone();
    let snap_runtime = runtime.clone();
    let snap_economy = economy.clone();
    for _ in 0..5 {
        runtime.advance_day(&mut region, &mut economy).unwrap();
        check_conservation(&runtime, &region);
    }

    let p_abs = runtime.factories()[&pilot_id]
        .hcl_absorber
        .as_ref()
        .unwrap();
    let i_abs = runtime.factories()[&ind_id].hcl_absorber.as_ref().unwrap();
    assert!(p_abs.last_recovery_fraction > 0.90);
    assert!((p_abs.last_hcl_mass_fraction - i_abs.last_hcl_mass_fraction).abs() < 0.005);
    assert!((p_abs.last_recovery_fraction - i_abs.last_recovery_fraction).abs() < 0.005);

    let hcl_lot = runtime.works_store().get(HYDROCHLORIC_ACID).unwrap();
    assert_eq!(hcl_lot.material, MATERIAL_HYDROCHLORIC_ACID);
    let hcl_amt = Amounts::of(hcl_lot).unwrap();
    assert!(hcl_amt.h_plus > 0.0 && (hcl_amt.h_plus - hcl_amt.cl_minus).abs() < 1e-3);

    // Determinism check: replay from snapshot yields byte-for-byte identical JSON.
    let mut r2 = snap_region;
    let mut i2 = snap_runtime;
    let mut e2 = snap_economy;
    for _ in 0..5 {
        i2.advance_day(&mut r2, &mut e2).unwrap();
    }
    assert_eq!(
        serde_json::to_string(&runtime).unwrap(),
        serde_json::to_string(&i2).unwrap()
    );

    // Water = 0 sends 100% of HCl to air (0 recovery).
    runtime.set_hcl_absorber_water(pilot_id, 0.0).unwrap();
    runtime.set_hcl_absorber_water(ind_id, 0.0).unwrap();
    runtime.advance_day(&mut region, &mut economy).unwrap();
    check_conservation(&runtime, &region);
    let p_zero = runtime.factories()[&pilot_id]
        .hcl_absorber
        .as_ref()
        .unwrap();
    assert_eq!(p_zero.last_recovery_fraction, 0.0);
    assert!(p_zero.last_emitted_hcl_kg_per_day > 1.0);
}
