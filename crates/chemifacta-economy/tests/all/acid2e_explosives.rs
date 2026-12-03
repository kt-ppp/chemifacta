//! ACID2e integration tests: powder magazines, commercial explosive orders,
//! mine blasting speedup & stockout fallback, deterministic accidents & spread,
//! refinery fires & safeguards, repairs, advice filtering, and conservation.

use chemifacta_economy::{
    Economy, LedgerCategory, LedgerRegion,
    regional::{
        MineStatus, RegionalError, RegionalIndustry,
        works::{
            AccidentCause, BLACK_POWDER, DYNAMITE, ExplosiveChoice, ExplosiveKind,
            ExplosivesSettings, IncidentAdvice, IncidentKind, MagazineInput, MagazineSize,
            WorksReason, WorksRefusal, WorksStatus,
            explosives::{daily_uniform, distance_sq_m, pick_cause},
        },
    },
};
use chemifacta_industry::scenario::fully_surveyed_knowledge;
use chemifacta_world::{Mineral, Position, Region};

fn surveyed_region(seed: u64) -> Region {
    let mut region = Region::generate(seed).unwrap();
    for report in fully_surveyed_knowledge(&region).unwrap().reports() {
        region.apply_survey(report.clone()).unwrap();
    }
    region
}

fn rich_economy() -> Economy {
    let mut economy = Economy::new(93).unwrap();
    economy
        .credit(LedgerCategory::Sale, 500_000_000, "ACID2e test capital")
        .unwrap();
    economy
}

fn land_far_from_city(
    industry: &RegionalIndustry,
    region: &Region,
    min_m: u32,
    max_m: u32,
) -> Position {
    let city = region.truth().cities()[0].position;
    let grid = industry.environment().world_grid().unwrap();
    for dz in (-40_i32..=40).step_by(2) {
        for dx in (-40_i32..=40).step_by(2) {
            let x = (city.x_m as i64 + dx as i64 * 250).max(0) as u32;
            let z = (city.z_m as i64 + dz as i64 * 250).max(0) as u32;
            let p = Position { x_m: x, z_m: z };
            let dist_sq = distance_sq_m(p, city);
            if dist_sq >= u64::from(min_m).pow(2)
                && dist_sq <= u64::from(max_m).pow(2)
                && grid.land_cell_at(p).is_some()
            {
                return p;
            }
        }
    }
    panic!("no land cell found in band [{min_m}, {max_m}]");
}

fn land_reachable_from_mine(
    industry: &RegionalIndustry,
    region: &Region,
    mine_pos: Position,
) -> Position {
    let city = region.truth().cities()[0].position;
    let grid = industry.environment().world_grid().unwrap();
    let haul = industry.haul(region).unwrap();
    let mut road = haul;
    for dz in -40_i32..=40 {
        for dx in -40_i32..=40 {
            let x = (city.x_m as i64 + dx as i64 * 250).max(0) as u32;
            let z = (city.z_m as i64 + dz as i64 * 250).max(0) as u32;
            let p = Position { x_m: x, z_m: z };
            if distance_sq_m(p, city) >= 1500_u64.pow(2)
                && distance_sq_m(p, mine_pos) >= 250_u64.pow(2)
                && grid.land_cell_at(p).is_some()
                && road.per_kg(region, p, mine_pos).ok().flatten().is_some()
            {
                return p;
            }
        }
    }
    // Fallback: mine might only connect via city/depot node, use any road cell near mine or far from city.
    land_far_from_city(industry, region, 1500, 3500)
}

fn check_conservation(industry: &RegionalIndustry, region: &Region) {
    let m_audit = industry.conservation_audit(region).unwrap();
    assert!(m_audit.balanced, "regional mass audit failed: {m_audit:?}");
    let w_audit = industry.works_audit().unwrap();
    assert!(w_audit.balanced, "works audit failed: {w_audit:?}");
}

#[test]
fn magazine_siting_and_capacity_rules_enforced() {
    let mut region = surveyed_region(0x41434944);
    let mut industry = RegionalIndustry::new(&mut region).unwrap();
    let mut economy = rich_economy();
    let city = region.truth().cities()[0].position;

    let near_city = Position {
        x_m: city.x_m + 500,
        z_m: city.z_m,
    };
    let small_ok = MagazineInput {
        size: MagazineSize::Small,
        masonry: false,
        lightning_conductor: false,
        earth_mound: false,
        separate_storage: false,
    };
    let err = industry
        .quote_magazine(&region, &economy, near_city, small_ok)
        .unwrap_err();
    assert!(matches!(
        err,
        RegionalError::Works(WorksRefusal::MagazineTooCloseToCity)
    ));

    let far = land_far_from_city(&industry, &region, 2000, 6000);
    let err = industry
        .quote_magazine(
            &region,
            &economy,
            far,
            MagazineInput {
                size: MagazineSize::Standard,
                ..small_ok
            },
        )
        .unwrap_err();
    assert!(matches!(
        err,
        RegionalError::Works(WorksRefusal::MagazineNeedsMasonryOrLightning)
    ));

    let mag1 = industry
        .build_magazine_in(&region, far, small_ok, &mut economy, LedgerRegion::HOME)
        .unwrap();
    assert!(industry.works()[&mag1].magazine.is_some());

    let err = industry
        .quote_magazine(&region, &economy, far, small_ok)
        .unwrap_err();
    assert!(matches!(
        err,
        RegionalError::Works(WorksRefusal::MagazineTooCloseToMagazine)
    ));
}

#[test]
fn explosive_orders_and_mine_blasting_and_stockout_fallback() {
    let mut region = surveyed_region(0x41434944);
    let mut industry = RegionalIndustry::new(&mut region).unwrap();
    let mut economy = rich_economy();

    let deposit = region
        .truth()
        .deposits()
        .iter()
        .find(|d| d.mineral == Mineral::Limestone || d.mineral == Mineral::Hematite)
        .unwrap()
        .id;

    // Baseline mine without explosives.
    let mut base_region = region.clone();
    let mut base_ind = industry.clone();
    let mut base_econ = economy.clone();
    let mine_base_id = base_ind
        .build_mine_in(
            &base_region,
            deposit,
            50_000_000,
            &mut base_econ,
            LedgerRegion::HOME,
        )
        .unwrap();
    let report_base = base_ind
        .advance_day(&mut base_region, &mut base_econ)
        .unwrap();
    assert_eq!(base_ind.mines()[&mine_base_id].mined_grams, 50_000_000);
    assert!(report_base.incidents.is_empty());

    // Order black powder before building a magazine -> stopped_full.
    industry
        .set_explosive_order(ExplosiveKind::BlackPowder, 200_000, 14.4)
        .unwrap();
    industry.advance_day(&mut region, &mut economy).unwrap();
    assert!(industry.explosive_orders()[&ExplosiveKind::BlackPowder].stopped_full);
    assert_eq!(industry.works_item_kg(BLACK_POWDER).unwrap(), 0.0);

    // Build mine first so we can place magazine along a reachable road.
    let mine_id = industry
        .build_mine_in(
            &region,
            deposit,
            50_000_000,
            &mut economy,
            LedgerRegion::HOME,
        )
        .unwrap();
    let base_crew = industry.mines()[&mine_id].crew_count;
    let mag_pos = land_reachable_from_mine(&industry, &region, industry.mines()[&mine_id].position);
    industry
        .build_magazine_in(
            &region,
            mag_pos,
            MagazineInput {
                size: MagazineSize::Standard,
                masonry: true,
                lightning_conductor: true,
                earth_mound: true,
                separate_storage: true,
            },
            &mut economy,
            LedgerRegion::HOME,
        )
        .unwrap();

    // Next day: black powder is bought into magazine!
    industry.advance_day(&mut region, &mut economy).unwrap();
    assert!(!industry.explosive_orders()[&ExplosiveKind::BlackPowder].stopped_full);
    assert!((industry.works_item_kg(BLACK_POWDER).unwrap() - 200.0).abs() < 1e-6);
    check_conservation(&industry, &region);

    // Switch mine to BlackPowder: reduces crew for the same 50 t/day & consumes from magazine!
    // Stop standing order first so we measure exact consumption from magazine stock.
    industry
        .set_explosive_order(ExplosiveKind::BlackPowder, 0, 14.4)
        .unwrap();
    let bp_before = industry.works_item_kg(BLACK_POWDER).unwrap();
    industry
        .set_mine_explosive(mine_id, ExplosiveChoice::BlackPowder)
        .unwrap();
    assert!(industry.mines()[&mine_id].crew_count < base_crew);
    let mined_before = industry.mines()[&mine_id].mined_grams;
    industry.advance_day(&mut region, &mut economy).unwrap();
    let bp_after = industry.works_item_kg(BLACK_POWDER).unwrap();
    let m = &industry.mines()[&mine_id];
    assert_eq!(m.status(industry.day() + 1), MineStatus::Running);
    if !m.missing_explosive {
        // Road connected -> blasting consumed explosives and dug full 50 t with smaller crew!
        assert!(bp_after < bp_before, "expected magazine draw");
        assert_eq!(m.mined_grams - mined_before, 50_000_000);
    }
    check_conservation(&industry, &region);

    // Switch mine to Dynamite (0 kg in magazine!): falls back to baseline rate without stopping!
    industry
        .set_mine_explosive(mine_id, ExplosiveChoice::Dynamite)
        .unwrap();
    assert_eq!(industry.works_item_kg(DYNAMITE).unwrap(), 0.0);
    let before_dy = industry.mines()[&mine_id].mined_grams;
    industry.advance_day(&mut region, &mut economy).unwrap();
    let m = &industry.mines()[&mine_id];
    assert_eq!(m.status(industry.day() + 1), MineStatus::Running);
    assert!(m.missing_explosive);
    let dug_dy = m.mined_grams - before_dy;
    assert!(dug_dy > 0 && dug_dy < 50_000_000);
    check_conservation(&industry, &region);
}

#[test]
fn deterministic_magazine_accident_triggers_repairs_and_filters_advice() {
    let settings = ExplosivesSettings::bundled().unwrap();
    let prob = settings.accidents.magazine_base_daily_probability;
    let first_mag_id = chemifacta_economy::regional::works::WORKS_ID_BASE + 1;
    let target_seed = (1_u64..200_000)
        .find(|&s| daily_uniform(s, 1, 0x4143_4944_3265_0101, first_mag_id) < prob)
        .expect("should find an accident-triggering seed for first magazine day 1");

    // Verify pure RNG determinism & cause partitioning.
    assert_eq!(
        daily_uniform(target_seed, 1, 0x4143_4944_3265_0101, first_mag_id),
        daily_uniform(target_seed, 1, 0x4143_4944_3265_0101, first_mag_id)
    );
    assert_eq!(
        pick_cause(0.1, 1.0, 1.0, 1.0),
        AccidentCause::EquipmentFailure
    );
    assert_eq!(pick_cause(0.5, 1.0, 1.0, 1.0), AccidentCause::ExternalFire);
    assert_eq!(
        pick_cause(0.9, 1.0, 1.0, 1.0),
        AccidentCause::TransportAccident
    );

    let mut region = surveyed_region(target_seed);
    let mut industry = RegionalIndustry::new(&mut region).unwrap();
    let mut economy = rich_economy();
    let pos = land_far_from_city(&industry, &region, 1600, 4000);
    let mag_id = industry
        .build_magazine_in(
            &region,
            pos,
            MagazineInput {
                size: MagazineSize::Small,
                masonry: false,
                lightning_conductor: false,
                earth_mound: false,
                separate_storage: false,
            },
            &mut economy,
            LedgerRegion::HOME,
        )
        .unwrap();
    assert_eq!(mag_id, first_mag_id);
    industry
        .set_explosive_order(ExplosiveKind::BlackPowder, 500_000, 14.4)
        .unwrap();

    // Advance day 1: buys black powder AND rolls accident!
    let report = industry.advance_day(&mut region, &mut economy).unwrap();
    assert_eq!(report.incidents.len(), 1);
    let inc = &report.incidents[0];
    assert_eq!(inc.kind, IncidentKind::Magazine);
    assert_eq!(inc.facility_id, mag_id);
    assert!(inc.lost_kg > 0.0);
    assert!(inc.air_emitted_kg > 0.0);
    assert!(inc.land_emitted_kg > 0.0);
    assert_eq!(inc.river_emitted_kg, 0.0);
    // Magazine advice must NOT include BuildBund!
    assert!(!inc.advice.contains(&IncidentAdvice::BuildBund));
    assert!(
        inc.advice
            .contains(&IncidentAdvice::InstallLightningConductor)
    );
    assert!(inc.advice.contains(&IncidentAdvice::BuildEarthMound));
    assert!(inc.advice.contains(&IncidentAdvice::SeparateStorage));
    assert!(inc.advice.contains(&IncidentAdvice::UseMasonry));

    // TXT3: while nothing is installed, the log still offers every safeguard.
    let before = industry.outstanding_advice(inc);
    for a in [
        IncidentAdvice::InstallLightningConductor,
        IncidentAdvice::BuildEarthMound,
        IncidentAdvice::SeparateStorage,
        IncidentAdvice::UseMasonry,
    ] {
        assert!(before.contains(&a), "{a:?} offered before it is installed");
    }

    // Magazine is now stopped due to damage.
    let w = &industry.works()[&mag_id];
    assert_eq!(w.reason, Some(WorksReason::Damaged));
    assert_eq!(
        w.status(industry.day() + 1),
        WorksStatus::Stopped(WorksReason::Damaged)
    );
    check_conservation(&industry, &region);

    // Repair works and retrofit safeguards; conservation remains closed.
    let repair_paid = industry
        .repair_works(mag_id, &mut economy, LedgerRegion::HOME)
        .unwrap();
    assert!(repair_paid > 0);
    assert!(industry.works()[&mag_id].damaged.is_none());

    let l_cost = industry
        .add_magazine_lightning(mag_id, &mut economy, LedgerRegion::HOME)
        .unwrap();
    let m_cost = industry
        .add_magazine_mound(mag_id, &mut economy, LedgerRegion::HOME)
        .unwrap();
    assert_eq!(l_cost, settings.magazine.lightning_conductor_silver);
    assert_eq!(m_cost, settings.magazine.earth_mound_silver);
    // TXT3: only the safeguards not yet installed are still advised; the
    // record itself is unchanged.
    let after = industry.outstanding_advice(inc);
    assert!(!after.contains(&IncidentAdvice::InstallLightningConductor));
    assert!(!after.contains(&IncidentAdvice::BuildEarthMound));
    assert!(after.contains(&IncidentAdvice::SeparateStorage));
    assert!(after.contains(&IncidentAdvice::UseMasonry));
    assert!(
        inc.advice
            .contains(&IncidentAdvice::InstallLightningConductor)
    );

    industry.advance_day(&mut region, &mut economy).unwrap();
    assert_eq!(
        industry.works()[&mag_id].status(industry.day() + 1),
        WorksStatus::Running
    );
    check_conservation(&industry, &region);

    // Determinism check: re-running same seed gives bit-identical incident record.
    let mut region2 = surveyed_region(target_seed);
    let mut industry2 = RegionalIndustry::new(&mut region2).unwrap();
    let mut economy2 = rich_economy();
    industry2
        .build_magazine_in(
            &region2,
            pos,
            MagazineInput {
                size: MagazineSize::Small,
                masonry: false,
                lightning_conductor: false,
                earth_mound: false,
                separate_storage: false,
            },
            &mut economy2,
            LedgerRegion::HOME,
        )
        .unwrap();
    industry2
        .set_explosive_order(ExplosiveKind::BlackPowder, 500_000, 14.4)
        .unwrap();
    let report2 = industry2.advance_day(&mut region2, &mut economy2).unwrap();
    assert_eq!(report.incidents, report2.incidents);
}
