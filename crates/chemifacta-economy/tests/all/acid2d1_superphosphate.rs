use chemifacta_core::fertilizer::MATERIAL_SUPERPHOSPHATE;
use chemifacta_economy::{
    Economy, EconomyConfig, FertilizerFeedstock, LedgerCategory, LedgerRegion, OrderDefinition,
    regional::{
        FactoryDesign, FactorySize, LeadChamberPilotConditions, MerchantPrices, RegionalError,
        RegionalIndustry,
        works::{
            BONE_ASH, PHOSPHATE_ROCK, SUPERPHOSPHATE, SuperphosphateInput, WorksKind, WorksReason,
            WorksRefusal, WorksSettings, WorksStatus,
        },
    },
};
use chemifacta_industry::{public::PublicScenario, scenario::fully_surveyed_knowledge};
use chemifacta_world::{Position, Region};

fn surveyed() -> Region {
    let mut region = Region::generate(0x4348454d).unwrap();
    for report in fully_surveyed_knowledge(&region).unwrap().reports() {
        region.apply_survey(report.clone()).unwrap();
    }
    region
}

fn city_pos(region: &Region) -> (chemifacta_logistics::NodeId, Position) {
    let topology = PublicScenario::build(region, region.knowledge()).unwrap();
    let city = region.truth().cities()[0].position;
    let node = topology
        .network
        .nodes()
        .values()
        .find(|n| n.position == city)
        .unwrap()
        .id;
    (node, city)
}

fn setup() -> (
    Region,
    RegionalIndustry,
    Economy,
    chemifacta_logistics::NodeId,
    Position,
) {
    let mut region = surveyed();
    let runtime = RegionalIndustry::new(&mut region).unwrap();
    let mut account = Economy::new(99).unwrap();
    account
        .credit(LedgerCategory::Sale, 200_000_000, "ACID2d-1 test capital")
        .unwrap();
    let (node, pos) = city_pos(&region);
    (region, runtime, account, node, pos)
}

fn build_acid_plant(
    region: &mut Region,
    runtime: &mut RegionalIndustry,
    account: &mut Economy,
    node: chemifacta_logistics::NodeId,
    factor: f64,
) -> u64 {
    runtime
        .build_design_in(
            region,
            node,
            FactoryDesign::LeadChamber(LeadChamberPilotConditions::default()),
            FactorySize::Pilot,
            factor,
            None,
            Some(MerchantPrices::with_import_freight(10.026).unwrap()),
            account,
            LedgerRegion::HOME,
        )
        .unwrap()
}

fn ug(kg: f64) -> u128 {
    (kg * 1e9).round() as u128
}

#[test]
fn superphosphate_crew_bounds_and_invalid_inputs_are_rejected() {
    let (region, runtime, mut account, _, city) = setup();
    let settings = WorksSettings::bundled().unwrap();

    // Crew rule: 4 up to 3.6 t/day, proportional to 12 at 36 t/day.
    assert_eq!(
        settings
            .crew(WorksKind::SuperphosphateWorks, 100_000)
            .unwrap(),
        4
    );
    assert_eq!(
        settings
            .crew(WorksKind::SuperphosphateWorks, 3_600_000)
            .unwrap(),
        4
    );
    assert_eq!(
        settings
            .crew(WorksKind::SuperphosphateWorks, 19_800_000)
            .unwrap(),
        8
    );
    assert_eq!(
        settings
            .crew(WorksKind::SuperphosphateWorks, 36_000_000)
            .unwrap(),
        12
    );

    let default_input = SuperphosphateInput {
        feed: FertilizerFeedstock::PhosphateRock,
        curing_days: 14,
    };

    // Out-of-range rates and curing days rejected.
    assert!(matches!(
        runtime.quote_superphosphate_works(&region, &account, city, 99_999, default_input),
        Err(RegionalError::Works(WorksRefusal::InvalidRate))
    ));
    assert!(matches!(
        runtime.quote_superphosphate_works(&region, &account, city, 36_000_001, default_input),
        Err(RegionalError::Works(WorksRefusal::InvalidRate))
    ));
    assert!(matches!(
        runtime.quote_superphosphate_works(
            &region,
            &account,
            city,
            3_600_000,
            SuperphosphateInput {
                feed: FertilizerFeedstock::PhosphateRock,
                curing_days: 0,
            },
        ),
        Err(RegionalError::Works(WorksRefusal::InvalidSuperphosphate))
    ));
    assert!(matches!(
        runtime.quote_superphosphate_works(
            &region,
            &account,
            city,
            3_600_000,
            SuperphosphateInput {
                feed: FertilizerFeedstock::PhosphateRock,
                curing_days: 366,
            },
        ),
        Err(RegionalError::Works(WorksRefusal::InvalidSuperphosphate))
    ));

    // Legacy `quote_works` rejects SuperphosphateWorks without its form.
    assert!(matches!(
        runtime.quote_works(
            &region,
            &account,
            WorksKind::SuperphosphateWorks,
            city,
            3_600_000,
            None,
            None,
            None,
        ),
        Err(RegionalError::Works(WorksRefusal::InvalidSuperphosphate))
    ));

    // Build PILOT (3.6 t/day -> 4 crew) and verify `set_works_rate` respects [0.1, 36] t/day.
    let mut rt = runtime;
    let id = rt
        .build_superphosphate_works_in(
            &region,
            city,
            3_600_000,
            default_input,
            &mut account,
            LedgerRegion::HOME,
        )
        .unwrap();
    assert_eq!(rt.works()[&id].crew_count, 4);
    assert!(matches!(
        rt.set_works_rate(id, 50_000),
        Err(RegionalError::Works(WorksRefusal::InvalidRate))
    ));
    assert!(matches!(
        rt.set_works_rate(id, 37_000_000),
        Err(RegionalError::Works(WorksRefusal::InvalidRate))
    ));
    rt.set_works_rate(id, 36_000_000).unwrap();
    assert_eq!(rt.works()[&id].rate_change.unwrap().crew_count, 12);
}

#[test]
fn stops_without_feed_or_lead_chamber_acid_never_buys_merchant_acid() {
    let (mut region, mut runtime, mut account, _, city) = setup();
    let id = runtime
        .build_superphosphate_works_in(
            &region,
            city,
            3_600_000,
            SuperphosphateInput {
                feed: FertilizerFeedstock::PhosphateRock,
                curing_days: 14,
            },
            &mut account,
            LedgerRegion::HOME,
        )
        .unwrap();

    // No phosphate rock -> stops with NoPhosphateRock.
    runtime.advance_day(&mut region, &mut account).unwrap();
    assert_eq!(
        runtime.works()[&id].status(runtime.day()),
        WorksStatus::Stopped(WorksReason::NoPhosphateRock)
    );

    // Give rock, still no sulfuric acid plant -> stops with NoSulfuricAcid (no merchant fallback).
    runtime
        .receive_fertilizer_feedstock(FertilizerFeedstock::PhosphateRock, ug(10_000.0), city)
        .unwrap();
    runtime.advance_day(&mut region, &mut account).unwrap();
    assert_eq!(
        runtime.works()[&id].status(runtime.day()),
        WorksStatus::Stopped(WorksReason::NoSulfuricAcid)
    );
    assert!(runtime.works_audit().unwrap().balanced);
    assert!(runtime.conservation_audit(&region).unwrap().balanced);
}

#[test]
fn superphosphate_den_curing_conservation_sale_and_demolish_balance() {
    let (mut region, mut runtime, mut account, node, city) = setup();
    // Build a PILOT acid plant (~3.059 t/d pure H2SO4 > 2.240 t/d needed for 3.6 t/d rock).
    build_acid_plant(&mut region, &mut runtime, &mut account, node, 1.0);
    // Run acid plant for 5 days so its warehouse builds acid inventory.
    for _ in 0..5 {
        runtime.advance_day(&mut region, &mut account).unwrap();
    }

    // Deliver rock for 10+ days and build a 3.6 t/day works curing over 3 days.
    runtime
        .receive_fertilizer_feedstock(FertilizerFeedstock::PhosphateRock, ug(50_000.0), city)
        .unwrap();
    let sp_id = runtime
        .build_superphosphate_works_in(
            &region,
            city,
            3_600_000,
            SuperphosphateInput {
                feed: FertilizerFeedstock::PhosphateRock,
                curing_days: 3,
            },
            &mut account,
            LedgerRegion::HOME,
        )
        .unwrap();

    // Day 1 & 2 of works: mixes slurry into den; nothing released yet.
    for _ in 0..2 {
        runtime.advance_day(&mut region, &mut account).unwrap();
        assert_eq!(
            runtime.works()[&sp_id].status(runtime.day()),
            WorksStatus::Running
        );
        assert_eq!(runtime.superphosphate_kg().unwrap(), 0.0);
        assert!(runtime.works_audit().unwrap().balanced);
        assert!(runtime.conservation_audit(&region).unwrap().balanced);
    }
    assert_eq!(
        runtime.works()[&sp_id]
            .superphosphate
            .as_ref()
            .unwrap()
            .den
            .len(),
        2
    );

    // Day 3 & 4: batches finish 3-day curing and release into `works_store[SUPERPHOSPHATE]`.
    for _ in 0..2 {
        runtime.advance_day(&mut region, &mut account).unwrap();
        assert!(runtime.works_audit().unwrap().balanced);
        assert!(runtime.conservation_audit(&region).unwrap().balanced);
    }
    let cured_kg = runtime.superphosphate_kg().unwrap();
    assert!(cured_kg > 3_000.0, "expected cured product, got {cured_kg}");

    // Quote & sell warehouse superphosphate on city market; raw P-rock efficacy vs SSP check.
    let sp_lot = runtime.take_superphosphate_for_sale().unwrap();
    assert_eq!(sp_lot.material, MATERIAL_SUPERPHOSPHATE);
    let sp_quote = account.fertilizer_quote_lot_in(1, &sp_lot).unwrap();
    assert!(sp_quote.silver > 0);
    let rock_same_mass = chemifacta_core::fertilizer::lots::phosphate_rock(
        sp_quote.total_mass_kg,
        chemifacta_core::fertilizer::lots::PhosphateRockComposition {
            fluorapatite: 0.72,
            whitlockite: 0.0,
            hydroxyapatite: 0.0,
            calcite: 0.08,
            quartz: 0.12,
            hematite: 0.03,
            alumina: 0.02,
            water: 0.03,
        },
        "test-rock",
        &chemifacta_core::element::ElementTable::builtin().unwrap(),
    )
    .unwrap();
    let rock_quote = account.fertilizer_quote_lot_in(1, &rock_same_mass).unwrap();
    assert!(rock_quote.raw_silver < sp_quote.raw_silver);
    let sale = account.sell_fertilizer_lot_in(1, &sp_lot, 0).unwrap();
    assert_eq!(sale.quote.amount, sp_quote.silver);

    // Verify daily H ceiling: selling an enormous SSP lot saturates at H and does not fail.
    let huge_lot = chemifacta_core::fertilizer::lots::phosphate_rock(
        10_000_000.0,
        chemifacta_core::fertilizer::lots::PhosphateRockComposition {
            fluorapatite: 0.72,
            whitlockite: 0.0,
            hydroxyapatite: 0.0,
            calcite: 0.08,
            quartz: 0.12,
            hematite: 0.03,
            alumina: 0.02,
            water: 0.03,
        },
        "saturate-rock",
        &chemifacta_core::element::ElementTable::builtin().unwrap(),
    )
    .unwrap();
    let view_before = account.fertilizer_view(1).unwrap().unwrap();
    let sat_sale = account.sell_fertilizer_lot_in(1, &huge_lot, 0).unwrap();
    let extra_sale = account
        .sell_fertilizer_lot_in(1, &rock_same_mass, 0)
        .unwrap();
    assert!(sat_sale.quote.amount > 0);
    assert_eq!(
        extra_sale.quote.amount, 0,
        "excess beyond daily H cap is worth 0"
    );
    let view_after = account.fertilizer_view(1).unwrap().unwrap();
    assert!(
        (view_after.nutrients[1].consumed_kg - view_before.nutrients[1].daily_cap_kg).abs() < 1e-6
    );

    // Switch feed to bone ash and verify both bone ash & save/load roundtrip + demolition.
    runtime
        .receive_fertilizer_feedstock(FertilizerFeedstock::BoneAsh, ug(20_000.0), city)
        .unwrap();
    runtime
        .set_superphosphate_works(
            sp_id,
            SuperphosphateInput {
                feed: FertilizerFeedstock::BoneAsh,
                curing_days: 5,
            },
        )
        .unwrap();
    runtime.advance_day(&mut region, &mut account).unwrap();
    assert_eq!(
        runtime.works()[&sp_id]
            .last
            .as_ref()
            .unwrap()
            .superphosphate
            .as_ref()
            .unwrap()
            .feed,
        FertilizerFeedstock::BoneAsh
    );
    assert!(runtime.works_item_kg(PHOSPHATE_ROCK).unwrap() > 0.0);
    assert!(runtime.works_item_kg(BONE_ASH).unwrap() > 0.0);
    assert!(runtime.works_audit().unwrap().balanced);
    assert!(runtime.conservation_audit(&region).unwrap().balanced);

    // Demolishing flushes uncured den batches to `works_store[SUPERPHOSPHATE]`.
    runtime.remove_works(sp_id).unwrap();
    assert!(runtime.superphosphate_kg().unwrap() > 0.0);
    assert!(runtime.works_audit().unwrap().balanced);
    assert!(runtime.conservation_audit(&region).unwrap().balanced);

    // Economy & RegionalIndustry roundtrip JSON determinism.
    let econ_bytes = serde_json::to_vec(&account).unwrap();
    let econ_back: Economy = serde_json::from_slice(&econ_bytes).unwrap();
    assert_eq!(serde_json::to_vec(&econ_back).unwrap(), econ_bytes);
    let rt_bytes = serde_json::to_vec(&runtime).unwrap();
    let rt_back: RegionalIndustry = serde_json::from_slice(&rt_bytes).unwrap();
    assert_eq!(serde_json::to_vec(&rt_back).unwrap(), rt_bytes);
}

#[test]
fn standing_bone_ash_order_and_phosphate_rock_port_rules() {
    let cfg = EconomyConfig::bundled().unwrap();
    let mut e = Economy::with_config(55, cfg, OrderDefinition::bundled().unwrap()).unwrap();
    // Phosphate rock cannot be bought in non-port region 1.
    assert!(
        e.set_fertilizer_feed_order(1, FertilizerFeedstock::PhosphateRock, 1000.0)
            .is_err()
    );
    // Urban bone ash order at region 1: when no chemical P2O5 is sold yet, demand pushes
    // incumbent utilization to 1.0 so bone meal takes all 4.0 kg/person/yr (no spare bone ash).
    e.set_fertilizer_feed_order(1, FertilizerFeedstock::BoneAsh, 5.0)
        .unwrap();
    let r0 = e.advance_day_reserving(0, 0).unwrap();
    assert!(r0.fertilizer_deliveries.is_empty());

    // Supply synthetic P2O5 past incumbent squeeze so P2O5 clearing price falls below 1.4*P0;
    // incumbent bone meal scales down and frees urban bone ash for purchase.
    let v = e.fertilizer_view(1).unwrap().unwrap();
    let d0 = v.nutrients[1].demand_kg_per_day;
    let relief_rock = chemifacta_core::fertilizer::lots::phosphate_rock(
        d0 * 40.0,
        chemifacta_core::fertilizer::lots::PhosphateRockComposition {
            fluorapatite: 0.72,
            whitlockite: 0.0,
            hydroxyapatite: 0.0,
            calcite: 0.08,
            quartz: 0.12,
            hematite: 0.03,
            alumina: 0.02,
            water: 0.03,
        },
        "ssp-relief",
        &chemifacta_core::element::ElementTable::builtin().unwrap(),
    )
    .unwrap();
    e.sell_fertilizer_lot_in(1, &relief_rock, 0).unwrap();
    let r1 = e.advance_day_reserving(0, 0).unwrap();
    assert!(!r1.fertilizer_deliveries.is_empty());
    assert_eq!(
        r1.fertilizer_deliveries[0].feedstock,
        FertilizerFeedstock::BoneAsh
    );
    assert!(r1.fertilizer_deliveries[0].micrograms > 0);
    let _ = SUPERPHATE_NAME;
}
const SUPERPHATE_NAME: &str = SUPERPHOSPHATE;
