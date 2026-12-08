//! POLY1d-2 planet integration tests: pulp mills (sulfite & soda, unbleached &
//! dissolving), carbon disulfide works (retort & electric furnace, ACID2e safety &
//! accidents), viscose works (rayon & cellophane), cuprammonium works (equipment-only
//! Cu/NH3 recovery without research lock), warehouse-first reagents, rayon & cellophane
//! markets, location comparisons, out-of-range refusals, determinism, and conservation.

use chemifacta_core::{
    cellulose::{Cs2Route, PulpMethod, works::ViscoseProduct},
    power::Engine,
};
use chemifacta_economy::{
    Economy, LedgerCategory, Ware,
    regional::{
        FactoryDesign, FactorySize, LeadChamberPilotConditions, RegionalError,
        mine::MineOutput,
        works::{
            self, Cs2WorksInput, CuprammoniumState, DamageLevel, IncidentAdvice, IncidentKind,
            KilnFuel, PowerHouseInput, PulpMillState, ViscoseState, WorksKind, WorksReason,
            WorksRefusal,
        },
    },
};
use chemifacta_planet::*;
use chemifacta_process::soda::{SodaRoute, SodaSettings};
use chemifacta_world::{Mineral, Position};

use crate::elec2d_works::{audits, deposit, wet_site, works_of};
use crate::support::{city_node, open, planet_with, survey};

fn step(world: &mut World, mines: &[(RegionNumber, u64)]) {
    for &(r, id) in mines {
        world
            .with_region(r, |_, industry, _| {
                if industry.mine_yard(id).is_some() || industry.mine_seam_yard(id).is_some() {
                    industry.move_mine_yard_to_depot(id)?;
                }
                Ok(())
            })
            .unwrap();
    }
    world.advance_day().unwrap();
    audits(world);
}

fn refused(err: &PlanetError, why: WorksRefusal) -> bool {
    matches!(err, PlanetError::Regional(RegionalError::Works(r)) if *r == why)
}

fn setup_world(seed: u64) -> World {
    let mut eco = Economy::new(12).unwrap();
    eco.credit(LedgerCategory::Sale, 800_000_000, "POLY1d2 test capital")
        .unwrap();
    let mut world = planet_with(eco, seed);
    survey(&mut world, HOME_REGION);
    world
}

fn forest_land(world: &World, n: RegionNumber) -> (Position, chemifacta_world::Cell) {
    let region = world.region(n).unwrap().region();
    let terrain = region.truth().terrain();
    let city = region.truth().cities()[0].position;
    let mut haul = world.region(n).unwrap().industry().haul(region).unwrap();
    let mut best = None;
    for z in 0..terrain.side() {
        for x in 0..terrain.side() {
            let cell = chemifacta_world::Cell { x, z };
            let fc = region.forest_cell(cell).unwrap();
            if fc.woodland_m2 > 0
                && let Some(pos) = terrain.position(cell)
                && haul.per_kg(region, pos, city).ok().flatten().is_some()
            {
                let d2 = (i64::from(pos.x_m) - i64::from(city.x_m)).pow(2)
                    + (i64::from(pos.z_m) - i64::from(city.z_m)).pow(2);
                if best.is_none_or(|(bd, _, _)| d2 < bd) {
                    best = Some((d2, pos, cell));
                }
            }
        }
    }
    let (_, pos, cell) = best.expect("reachable woodland cell");
    (pos, cell)
}

#[test]
fn pulp_cs2_viscose_rayon_and_cellophane_end_to_end_and_refusals() {
    let mut world = setup_world(0x504f_4c31);
    open(&mut world, 2, BaseKind::FactorySite);
    survey(&mut world, 2);

    // Build coal + limestone mines and lead-chamber H2SO4 + soda ash in Region 1.
    let mut chains = Vec::new();
    let (coal_id, _) = deposit(&world, HOME_REGION, Mineral::Coal);
    let coal_mine = world.build_mine(HOME_REGION, coal_id, 8_000_000).unwrap();
    let (lime_id, _) = deposit(&world, HOME_REGION, Mineral::Limestone);
    let lime_mine = world.build_mine(HOME_REGION, lime_id, 4_000_000).unwrap();
    world
        .with_region(HOME_REGION, |_, industry, _| {
            industry.set_mine_output(coal_mine, MineOutput::Lots)?;
            industry.set_mine_output(lime_mine, MineOutput::Lots)?;
            Ok(())
        })
        .unwrap();
    chains.push((HOME_REGION, coal_mine));
    chains.push((HOME_REGION, lime_mine));

    let node1 = city_node(&world, HOME_REGION);
    world
        .build_factory_design(
            HOME_REGION,
            node1,
            FactoryDesign::LeadChamber(LeadChamberPilotConditions {
                glover: true,
                ..Default::default()
            }),
            FactorySize::Pilot,
            0.5,
            None,
        )
        .unwrap();
    world
        .build_factory(
            HOME_REGION,
            node1,
            SodaRoute::Leblanc,
            SodaSettings::default(),
            FactorySize::Pilot,
            0.5,
        )
        .unwrap();

    let (wood1_pos, _) = forest_land(&world, HOME_REGION);
    world
        .build_works(
            HOME_REGION,
            works::WorksKind::LoggingCamp,
            wood1_pos,
            4_000_000,
            None,
            None,
        )
        .unwrap();
    let temps =
        works::kiln_temperatures(chemifacta_core::resin::works::CONIFER_FOREST_SAMPLE).unwrap();
    let site1 = wet_site(&world, HOME_REGION);
    world
        .build_works(
            HOME_REGION,
            works::WorksKind::CharcoalKiln,
            site1,
            2_000_000,
            Some(temps[0]),
            None,
        )
        .unwrap();
    let _ph = world
        .build_power_house(
            HOME_REGION,
            site1,
            PowerHouseInput {
                engine: Engine::Corliss,
                rated_kw: 100,
                fuel: KilnFuel::Coal,
            },
        )
        .unwrap();

    // Out-of-range refusals
    assert!(refused(
        &world
            .quote_pulp_mill(
                HOME_REGION,
                site1,
                1,
                PulpMillState {
                    method: PulpMethod::Sulfite,
                    dissolving: true,
                },
            )
            .unwrap_err(),
        WorksRefusal::InvalidCelluloseRate
    ));
    assert!(refused(
        &world
            .quote_cuprammonium_works(
                HOME_REGION,
                site1,
                500_000,
                CuprammoniumState {
                    extra_recovery_vats: false,
                    wash_temp_c: 5,
                },
            )
            .unwrap_err(),
        WorksRefusal::InvalidCelluloseConditions
    ));

    // Unbleached pulp mill first -> produces unbleached_pulp.
    let pulp1 = world
        .build_pulp_mill(
            HOME_REGION,
            site1,
            500_000,
            PulpMillState {
                method: PulpMethod::Sulfite,
                dissolving: false,
            },
        )
        .unwrap();
    let cs2_retort = world
        .build_cs2_works(
            HOME_REGION,
            site1,
            250_000,
            Cs2WorksInput {
                route: Cs2Route::Retort,
                water_seal_tank: true,
                ventilation_isolation: true,
                lightning_conductor: true,
            },
        )
        .unwrap();
    let cs2_elec = world
        .build_cs2_works(
            HOME_REGION,
            site1,
            250_000,
            Cs2WorksInput {
                route: Cs2Route::ElectricFurnace,
                water_seal_tank: true,
                ventilation_isolation: true,
                lightning_conductor: true,
            },
        )
        .unwrap();
    let viscose = world
        .build_viscose_works(
            HOME_REGION,
            site1,
            200_000,
            ViscoseState {
                product: ViscoseProduct::Rayon,
            },
        )
        .unwrap();
    assert!(world.economy().ware_market_started(Ware::RayonFiber));
    assert!(world.economy().ware_market_started(Ware::Cellophane));
    assert!(refused(
        &world.sell_ware(HOME_REGION, Ware::RayonFiber).unwrap_err(),
        WorksRefusal::NoRayonFiber
    ));
    assert!(refused(
        &world.sell_ware(HOME_REGION, Ware::Cellophane).unwrap_err(),
        WorksRefusal::NoCellophane
    ));

    // Stock Region 2 broadleaf + soda pulp mill
    let (wood2_pos, _) = forest_land(&world, 2);
    world
        .build_works(
            2,
            works::WorksKind::LoggingCamp,
            wood2_pos,
            4_000_000,
            None,
            None,
        )
        .unwrap();
    let site2 = wet_site(&world, 2);
    let _pulp2 = world
        .build_pulp_mill(
            2,
            site2,
            500_000,
            PulpMillState {
                method: PulpMethod::Soda,
                dissolving: true,
            },
        )
        .unwrap();

    // Run 4 days: mines stockpile coal/lime/sulfur, kiln makes charcoal, pulp1 makes unbleached_pulp,
    // both CS2 works make carbon_disulfide.
    for _ in 0..4 {
        step(&mut world, &chains);
    }
    let unbleached_kg = world
        .region(HOME_REGION)
        .unwrap()
        .industry()
        .works_item_kg(works::UNBLEACHED_PULP)
        .unwrap();
    assert!(
        unbleached_kg > 100.0,
        "expected unbleached_pulp, got {unbleached_kg}"
    );
    let cs2_kg = world
        .region(HOME_REGION)
        .unwrap()
        .industry()
        .works_item_kg(works::CARBON_DISULFIDE)
        .unwrap();
    if cs2_kg <= 50.0 {
        for (id, w) in world.region(HOME_REGION).unwrap().industry().works() {
            eprintln!(
                "W1 work {id} {:?}: reason={:?} last={:?}",
                w.kind, w.reason, w.last
            );
        }
    }
    assert!(cs2_kg > 50.0, "expected CS2 in warehouse, got {cs2_kg}");
    let cs2_elec_rec = works_of(&world, HOME_REGION, cs2_elec)
        .last
        .clone()
        .unwrap()
        .cellulose
        .unwrap();
    assert!(cs2_elec_rec.electric_kwh > 0.0, "electric CS2 consumed kWh");
    let cs2_ret_rec = works_of(&world, HOME_REGION, cs2_retort)
        .last
        .clone()
        .unwrap()
        .cellulose
        .unwrap();
    assert!(cs2_ret_rec.used_kg.get("sulfur").copied().unwrap_or(0.0) > 0.0);

    // Switch Region 1 pulp mill to dissolving pulp -> runs ViscoseWorks Rayon -> Cellophane!
    world
        .set_pulp_mill(
            HOME_REGION,
            pulp1,
            PulpMillState {
                method: PulpMethod::Sulfite,
                dissolving: true,
            },
        )
        .unwrap();
    for _ in 0..5 {
        step(&mut world, &chains);
    }
    let rayon_kg = world
        .region(HOME_REGION)
        .unwrap()
        .industry()
        .works_item_kg(works::RAYON_FIBER)
        .unwrap();
    assert!(
        rayon_kg > 100.0,
        "expected rayon_fiber produced, got {rayon_kg}"
    );
    let pulp_rec = works_of(&world, HOME_REGION, pulp1)
        .last
        .clone()
        .unwrap()
        .cellulose
        .unwrap();
    assert!(
        pulp_rec.own_kg.get("limestone").copied().unwrap_or(0.0) > 0.0,
        "sulfite pulp used warehouse limestone first: {:?}",
        pulp_rec.own_kg
    );
    let rayon_sale = world.sell_ware(HOME_REGION, Ware::RayonFiber).unwrap();
    assert!(rayon_sale.credited_funds > 0);

    // Switch ViscoseWorks to Cellophane and run 3 more days
    world
        .set_viscose_works(
            HOME_REGION,
            viscose,
            ViscoseState {
                product: ViscoseProduct::Cellophane,
            },
        )
        .unwrap();
    for _ in 0..3 {
        step(&mut world, &chains);
    }
    let cello_kg = world
        .region(HOME_REGION)
        .unwrap()
        .industry()
        .works_item_kg(works::CELLOPHANE)
        .unwrap();
    assert!(
        cello_kg > 50.0,
        "expected cellophane produced, got {cello_kg}"
    );
    let cello_sale = world.sell_ware(HOME_REGION, Ware::Cellophane).unwrap();
    assert!(cello_sale.credited_funds > 0);

    audits(&world);
}

#[test]
fn cuprammonium_equipment_recovery_needs_no_research_lock() {
    let mut world = setup_world(0x4355_5052);
    let (coal_id, _) = deposit(&world, HOME_REGION, Mineral::Coal);
    let coal_mine = world.build_mine(HOME_REGION, coal_id, 8_000_000).unwrap();
    world
        .with_region(HOME_REGION, |_, industry, _| {
            industry.set_mine_output(coal_mine, MineOutput::Lots)?;
            Ok(())
        })
        .unwrap();
    let chains = vec![(HOME_REGION, coal_mine)];
    let (wood1_pos, _) = forest_land(&world, HOME_REGION);
    world
        .build_works(
            HOME_REGION,
            works::WorksKind::LoggingCamp,
            wood1_pos,
            4_000_000,
            None,
            None,
        )
        .unwrap();
    let site1 = wet_site(&world, HOME_REGION);
    world
        .build_pulp_mill(
            HOME_REGION,
            site1,
            300_000,
            PulpMillState {
                method: PulpMethod::Sulfite,
                dissolving: true,
            },
        )
        .unwrap();
    let cupra = world
        .build_cuprammonium_works(
            HOME_REGION,
            site1,
            100_000,
            CuprammoniumState {
                extra_recovery_vats: false,
                wash_temp_c: 20,
            },
        )
        .unwrap();
    assert!(world.economy().ware_market_started(Ware::RayonFiber));

    for _ in 0..5 {
        step(&mut world, &chains);
    }
    let rec_plain = works_of(&world, HOME_REGION, cupra)
        .last
        .clone()
        .unwrap()
        .cellulose
        .unwrap();
    let cu_plain = rec_plain.cu_recovery_fraction.unwrap();
    let nh3_plain = rec_plain.nh3_recovery_fraction.unwrap();
    assert!((0.65..=0.76).contains(&cu_plain), "cu_plain={cu_plain}");

    // Install extra recovery vats & raise wash temperature to 45 C (equipment & operating settings only).
    let vats_cost = world
        .add_cuprammonium_recovery_vats(HOME_REGION, cupra)
        .unwrap();
    assert!(vats_cost > 0);
    world
        .set_cuprammonium_works(HOME_REGION, cupra, 45)
        .unwrap();
    for _ in 0..3 {
        step(&mut world, &chains);
    }
    let rec_vats = works_of(&world, HOME_REGION, cupra)
        .last
        .clone()
        .unwrap()
        .cellulose
        .unwrap();
    let cu_vats = rec_vats.cu_recovery_fraction.unwrap();
    let nh3_vats = rec_vats.nh3_recovery_fraction.unwrap();
    assert!(
        cu_vats >= cu_plain + 0.14,
        "cu_vats={cu_vats} vs {cu_plain}"
    );
    assert!(
        nh3_vats > nh3_plain + 0.05,
        "nh3_vats={nh3_vats} vs {nh3_plain}"
    );
    assert!(
        rec_vats.reagent_silver < rec_plain.reagent_silver,
        "recovered Cu/NH3 cuts reagent cost: {} < {}",
        rec_vats.reagent_silver,
        rec_plain.reagent_silver
    );
    audits(&world);
}

#[test]
fn cs2_accidents_emit_so2_conserve_elements_repair_and_safeguard() {
    let mut world = setup_world(0x4353_3241);
    let (coal_id, _) = deposit(&world, HOME_REGION, Mineral::Coal);
    let coal_mine = world.build_mine(HOME_REGION, coal_id, 8_000_000).unwrap();
    world
        .with_region(HOME_REGION, |_, industry, _| {
            industry.set_mine_output(coal_mine, MineOutput::Lots)?;
            Ok(())
        })
        .unwrap();
    let chains = vec![(HOME_REGION, coal_mine)];
    let (wood1_pos, _) = forest_land(&world, HOME_REGION);
    world
        .build_works(
            HOME_REGION,
            works::WorksKind::LoggingCamp,
            wood1_pos,
            4_000_000,
            None,
            None,
        )
        .unwrap();
    let site1 = wet_site(&world, HOME_REGION);
    let temps =
        works::kiln_temperatures(chemifacta_core::resin::works::CONIFER_FOREST_SAMPLE).unwrap();
    world
        .build_works(
            HOME_REGION,
            works::WorksKind::CharcoalKiln,
            site1,
            4_000_000,
            Some(temps[0]),
            None,
        )
        .unwrap();
    let cs2_id = world
        .build_cs2_works(
            HOME_REGION,
            site1,
            2_000_000,
            Cs2WorksInput {
                route: Cs2Route::Retort,
                water_seal_tank: false,
                ventilation_isolation: false,
                lightning_conductor: false,
            },
        )
        .unwrap();

    let mut hit = None;
    for _ in 0..250 {
        step(&mut world, &chains);
        if let Some(rec) = world
            .region(HOME_REGION)
            .unwrap()
            .industry()
            .incidents()
            .iter()
            .find(|r| r.kind == IncidentKind::Cs2Works)
        {
            hit = Some(rec.clone());
            break;
        }
    }
    let rec = hit.expect("CS2 accident triggered on unprotected large stock");
    assert_eq!(rec.facility_id, cs2_id);
    assert!(rec.lost_kg > 0.0);
    assert!(
        rec.air_emitted_kg > 0.0,
        "CS2 + 3 O2 -> CO2 + 2 SO2 air emissions"
    );
    assert!(rec.land_emitted_kg > 0.0, "unburned CS2 spill to land");
    let w = works_of(&world, HOME_REGION, cs2_id);
    assert!(matches!(
        w.damaged,
        Some(DamageLevel::Minor | DamageLevel::Major)
    ));
    assert_eq!(w.reason, Some(WorksReason::Damaged));

    let adv_before = world
        .region(HOME_REGION)
        .unwrap()
        .industry()
        .outstanding_advice(&rec);
    assert!(adv_before.contains(&IncidentAdvice::InstallWaterSealTank));
    assert!(adv_before.contains(&IncidentAdvice::InstallVentilationIsolation));
    assert!(adv_before.contains(&IncidentAdvice::InstallLightningConductor));

    audits(&world);

    let repair_cost = world.repair_works(HOME_REGION, cs2_id).unwrap();
    assert!(repair_cost > 0);
    assert!(works_of(&world, HOME_REGION, cs2_id).damaged.is_none());
    world.add_cs2_water_seal(HOME_REGION, cs2_id).unwrap();
    world.add_cs2_ventilation(HOME_REGION, cs2_id).unwrap();
    world.add_cs2_lightning(HOME_REGION, cs2_id).unwrap();
    let adv_after = world
        .region(HOME_REGION)
        .unwrap()
        .industry()
        .outstanding_advice(&rec);
    assert!(
        !adv_after.contains(&IncidentAdvice::InstallWaterSealTank)
            && !adv_after.contains(&IncidentAdvice::InstallVentilationIsolation)
            && !adv_after.contains(&IncidentAdvice::InstallLightningConductor)
    );
}

#[test]
fn determinism_and_location_comparison_conifer_broadleaf_and_water() {
    let run_seq = || -> Vec<u8> {
        let mut w = setup_world(0x4445_5431);
        let chains: Vec<(RegionNumber, u64)> = Vec::new();
        let (wp, _) = forest_land(&w, HOME_REGION);
        w.build_works(
            HOME_REGION,
            WorksKind::LoggingCamp,
            wp,
            3_000_000,
            None,
            None,
        )
        .unwrap();
        let s1 = wet_site(&w, HOME_REGION);
        w.build_pulp_mill(
            HOME_REGION,
            s1,
            500_000,
            PulpMillState {
                method: PulpMethod::Sulfite,
                dissolving: true,
            },
        )
        .unwrap();
        w.build_cs2_works(
            HOME_REGION,
            s1,
            250_000,
            Cs2WorksInput {
                route: Cs2Route::Retort,
                water_seal_tank: true,
                ventilation_isolation: false,
                lightning_conductor: false,
            },
        )
        .unwrap();
        w.build_viscose_works(
            HOME_REGION,
            s1,
            200_000,
            ViscoseState {
                product: ViscoseProduct::Rayon,
            },
        )
        .unwrap();
        for _ in 0..10 {
            step(&mut w, &chains);
        }
        w.save_json().unwrap()
    };
    assert_eq!(
        run_seq(),
        run_seq(),
        "planet save bytes must be deterministic"
    );

    // Location comparison across Region 1 (conifer + native sulfur), Region 2 (broadleaf + coastal soda),
    // and Region 5 (broadleaf + water-rich humid runoff).
    let mut world = setup_world(0x4c4f_4331);
    for r in [2, 5] {
        open(&mut world, r, BaseKind::FactorySite);
        survey(&mut world, r);
    }
    // Establish coastal Leblanc soda works in Region 2 ("広葉樹とソーダの地域").
    let node2 = city_node(&world, 2);
    world
        .build_factory(
            2,
            node2,
            SodaRoute::Leblanc,
            SodaSettings::default(),
            FactorySize::Pilot,
            0.5,
        )
        .unwrap();

    let r1_sul = world
        .compare_cellulose_sites(1, CelluloseStudyRoute::ViscoseSulfite)
        .unwrap();
    let r1_sod = world
        .compare_cellulose_sites(1, CelluloseStudyRoute::ViscoseSoda)
        .unwrap();
    if r1_sul.sites.iter().all(|s| s.estimate.is_none()) {
        eprintln!(
            "r1_sul unestimated={:?}, first 5 shortages: {:?}",
            r1_sul.unestimated,
            r1_sul
                .sites
                .iter()
                .take(5)
                .map(|s| s.shortage)
                .collect::<Vec<_>>()
        );
    }
    let r1_sul_best = r1_sul
        .sites
        .iter()
        .find_map(|s| s.estimate.as_ref())
        .unwrap();
    let r1_sod_best = r1_sod
        .sites
        .iter()
        .find_map(|s| s.estimate.as_ref())
        .unwrap();
    // ECON4: the rayon's market price is the study's cheapest cost of region 1
    // without freight (data/economy/price-eras.toml [[costs]] `rayon`).
    let freight: f64 = r1_sul_best
        .costs
        .iter()
        .filter(|(k, _)| k.starts_with("transport:"))
        .map(|(_, v)| v)
        .sum();
    let made = (r1_sul_best.total_cost_per_t - freight) / 1000.0;
    let ledger: toml::Value =
        toml::from_str(include_str!("../../../../data/economy/price-eras.toml")).unwrap();
    let rayon = ledger["costs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["id"].as_str() == Some("rayon"))
        .unwrap();
    let estimate = rayon["estimate"].as_float().unwrap();
    assert!(
        (made - estimate).abs() < 0.01 * estimate,
        "rayon: {made:.2} against the ledger's {estimate}"
    );
    assert!(!r1_sul_best.wood_broadleaf, "Region 1 is conifer");
    assert!(
        r1_sul_best.total_cost_per_t < r1_sod_best.total_cost_per_t,
        "conifer+sulfur Region 1 favors sulfite ({:.1}) over soda ({:.1})",
        r1_sul_best.total_cost_per_t,
        r1_sod_best.total_cost_per_t
    );

    let r2_sul = world
        .compare_cellulose_sites(2, CelluloseStudyRoute::ViscoseSulfite)
        .unwrap();
    let r2_sod = world
        .compare_cellulose_sites(2, CelluloseStudyRoute::ViscoseSoda)
        .unwrap();
    let r2_sul_best = r2_sul
        .sites
        .iter()
        .find_map(|s| s.estimate.as_ref())
        .unwrap();
    let r2_sod_best = r2_sod
        .sites
        .iter()
        .find_map(|s| s.estimate.as_ref())
        .unwrap();
    assert!(r2_sod_best.wood_broadleaf, "Region 2 is broadleaf");
    assert!(
        r2_sod_best.costs.get("raw:wood").copied().unwrap_or(0.0)
            < r2_sul_best.costs.get("raw:wood").copied().unwrap_or(0.0),
        "broadleaf soda uses less wood than sulfite"
    );
    assert!(
        r2_sod_best.costs.get("raw:sulfur").copied().unwrap_or(0.0)
            < r2_sul_best.costs.get("raw:sulfur").copied().unwrap_or(0.0),
        "broadleaf soda uses less sulfur (CS2 only) than sulfite (cooking + CS2)"
    );

    let r5_cupra_plain = world
        .compare_cellulose_sites(
            5,
            CelluloseStudyRoute::Cuprammonium {
                extra_recovery_vats: false,
            },
        )
        .unwrap();
    let r5_cupra_vats = world
        .compare_cellulose_sites(
            5,
            CelluloseStudyRoute::Cuprammonium {
                extra_recovery_vats: true,
            },
        )
        .unwrap();
    let p_best = r5_cupra_plain
        .sites
        .iter()
        .find_map(|s| s.estimate.as_ref())
        .expect("water-rich Region 5 runs Cuprammonium");
    let v_best = r5_cupra_vats
        .sites
        .iter()
        .find_map(|s| s.estimate.as_ref())
        .expect("water-rich Region 5 runs Cuprammonium with recovery vats");
    assert!(
        v_best.total_cost_per_t < p_best.total_cost_per_t,
        "recovery vats lower cuprammonium cost/t ({:.1} < {:.1}) at high water ({:.1} t/d)",
        v_best.total_cost_per_t,
        p_best.total_cost_per_t,
        v_best.water_t_per_day
    );
    println!(
        "LOCATION_SUMMARY R1_SUL={:.1} R1_SOD={:.1} R2_SUL={:.1} R2_SOD={:.1} R5_CUPRA_PLAIN={:.1} R5_CUPRA_VATS={:.1} R5_WATER_T={:.1}",
        r1_sul_best.total_cost_per_t,
        r1_sod_best.total_cost_per_t,
        r2_sul_best.total_cost_per_t,
        r2_sod_best.total_cost_per_t,
        p_best.total_cost_per_t,
        v_best.total_cost_per_t,
        v_best.water_t_per_day,
    );
    eprintln!(
        "R1_SUL_COSTS={:?}\nR2_SOD_COSTS={:?}\nR5_CUPRA_VATS_COSTS={:?}",
        r1_sul_best.costs, r2_sod_best.costs, v_best.costs
    );
}
