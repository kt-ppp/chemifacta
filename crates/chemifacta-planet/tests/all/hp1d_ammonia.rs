//! HP1d planet-layer tests: the ammonia synthesis works on the hydrogen of a
//! salt electrolysis works of its terrain cell, its drives and limits, the
//! catalyst, the market, the soda works' makeup from the warehouse, the
//! ammonium sulfate works on liquid ammonia, and conservation, determinism
//! and saves.
use crate::cpu_time::CpuTimer;
use crate::elec2d_works::{Chains, audits, item_kg, step, supplies, wet_site, works_of};
use chemifacta_core::power::Engine;
use chemifacta_economy::{
    LedgerCategory, MerchantChemical,
    regional::{
        FactorySize, RegionalError, ShipmentSource,
        works::{
            self, AmmoniaFeed, AmmoniaLimit, AmmoniaWorksInput, AmmoniumSulfateInput,
            CausticFinish, ChlorAlkaliInput, CompressorDrive, KilnFuel, PowerHouseInput,
            WorksReason, WorksRefusal,
        },
    },
};
use chemifacta_planet::*;
use chemifacta_process::soda::{SodaRoute, SodaSettings};
use chemifacta_world::Position;

fn refused(error: &PlanetError, why: WorksRefusal) -> bool {
    matches!(error, PlanetError::Regional(RegionalError::Works(r)) if *r == why)
}

fn nh3(pressure_atm: u32, bed_c: u32, drive: CompressorDrive) -> AmmoniaWorksInput {
    AmmoniaWorksInput {
        pressure_atm,
        bed_c,
        drive,
        source: Default::default(),
        nitrogen_source: Default::default(),
    }
}

/// A compound engine and 150 magnetite cells with their chamber at `site`.
fn cell_house(world: &mut World, site: Position) -> (u64, u64) {
    let power = world
        .build_power_house(
            2,
            site,
            PowerHouseInput {
                engine: Engine::Compound,
                rated_kw: 150,
                fuel: KilnFuel::Coal,
            },
        )
        .unwrap();
    let cells = world
        .build_chlor_alkali_works(
            2,
            site,
            ChlorAlkaliInput {
                cells: 150,
                anode: chemifacta_core::electro::chlor_alkali::AnodeMaterial::Magnetite,
                draw_centimol_per_l: 100,
                finish: CausticFinish::Liquor,
            },
        )
        .unwrap();
    world.add_bleach_chamber(2, cells, 200).unwrap();
    (power, cells)
}

/// Send `kg` of `src` and wait for it to arrive.
fn send(
    world: &mut World,
    chains: &Chains,
    from: RegionNumber,
    to: RegionNumber,
    src: ShipmentSource,
    kg: f64,
) {
    let route = [RouteKind::Road, RouteKind::Sea]
        .into_iter()
        .find(|&k| world.quote_shipment(from, to, k, &src, kg).is_ok())
        .unwrap();
    let days = world
        .quote_shipment(from, to, route, &src, kg)
        .unwrap()
        .days;
    world.send(from, to, route, src, kg).unwrap();
    for _ in 0..=days {
        step(world, chains);
    }
}

fn ammonia_record(world: &World, id: u64) -> works::AmmoniaRecord {
    let w = works_of(world, 2, id);
    assert_eq!(w.reason, None, "{:?}", w.reason);
    w.last.unwrap().ammonia.unwrap()
}

/// Another dry-land candidate site of region 2, away from `site`'s cell.
fn other_cell(world: &World, site: Position) -> Position {
    let s = world.region(2).unwrap();
    let terrain = s.region().truth().terrain();
    let here = terrain.cell_at(site);
    s.industry()
        .site_candidates(s.region())
        .unwrap()
        .into_iter()
        .map(|(_, p)| p)
        .find(|p| {
            terrain.cell_at(*p) != here
                && s.industry()
                    .environment()
                    .world_grid()
                    .unwrap()
                    .land_cell_at(*p)
                    .is_some()
        })
        .unwrap()
}

#[test]
fn the_ammonia_works_takes_the_cells_hydrogen_with_conservation_and_markets() {
    let (mut world, chains) = supplies();
    let site = wet_site(&world, 2);
    // Estimates and refusals.
    let quote = world
        .quote_ammonia_works(2, site, 100_000, nh3(200, 500, CompressorDrive::Electric))
        .unwrap();
    assert!(quote.construction_silver > 800_000, "{quote:?}");
    assert!(quote.upkeep_per_day > 0 && quote.crew_count >= 6);
    for (grams, input, why) in [
        (
            19_999,
            nh3(200, 500, CompressorDrive::Electric),
            WorksRefusal::InvalidAmmoniaRate,
        ),
        (
            2_000_001,
            nh3(200, 500, CompressorDrive::Electric),
            WorksRefusal::InvalidAmmoniaRate,
        ),
        (
            100_000,
            nh3(99, 500, CompressorDrive::Electric),
            WorksRefusal::InvalidAmmoniaConditions,
        ),
        (
            100_000,
            nh3(200, 551, CompressorDrive::Steam),
            WorksRefusal::InvalidAmmoniaConditions,
        ),
    ] {
        let e = world
            .quote_ammonia_works(2, site, grams, input)
            .unwrap_err();
        assert!(refused(&e, why), "{why:?} {e:?}");
    }
    let plant = world
        .build_ammonia_works(2, site, 100_000, nh3(200, 500, CompressorDrive::Electric))
        .unwrap();
    // A new charge is not replaced.
    let e = world.replace_ammonia_catalyst(2, plant).unwrap_err();
    assert!(refused(&e, WorksRefusal::CatalystNew), "{e:?}");
    // No electrolysis works in the cell yet.
    step(&mut world, &chains);
    assert_eq!(
        works_of(&world, 2, plant).reason,
        Some(WorksReason::NoElectrolysis)
    );
    let (_, cells) = cell_house(&mut world, site);
    step(&mut world, &chains);
    let record = ammonia_record(&world, plant);
    let cell = works_of(&world, 2, cells)
        .last
        .unwrap()
        .chlor_alkali
        .unwrap();
    // 150 cells give less hydrogen than 100 kg of ammonia a day needs.
    assert_eq!(record.limit, Some(AmmoniaLimit::Hydrogen), "{record:?}");
    // All of the cells' hydrogen: half a mole per faraday.
    let faradays = f64::from(150u32)
        * chemifacta_core::electro::chlor_alkali::works::cell_current_a().unwrap()
        * cell.hours
        * 3600.0
        / chemifacta_core::electro::FARADAY_C_PER_MOL;
    let h2_kg = faradays * 0.5 * 0.002_016;
    assert!(
        (record.hydrogen_kg - h2_kg).abs() < 0.01 * h2_kg,
        "{record:?} {h2_kg}"
    );
    let per_kg = record.hydrogen_kg / record.ammonia_kg;
    assert!((0.24..0.27).contains(&per_kg), "{per_kg}");
    assert!((0.12..0.17).contains(&(record.burnt_hydrogen_kg / record.hydrogen_kg)));
    assert!(record.electric_kwh > 0.0 && record.steam_t == 0.0 && record.coal_kg == 0.0);
    assert!(record.water_t > 0.0 && record.ammonia_water_kg > 0.0);
    assert!((0.15..0.22).contains(&record.outlet_ammonia_fraction));
    let liquid = item_kg(&world, 2, works::LIQUID_AMMONIA);
    assert!(
        (liquid - record.ammonia_kg).abs() < 1e-3 * liquid,
        "{liquid}"
    );
    assert!(item_kg(&world, 2, works::LIQUOR) > 0.0);
    assert_eq!(
        works_of(&world, 2, plant)
            .ammonia
            .unwrap()
            .catalyst_days_left,
        364
    );

    // Steam drive: the engine's coal and steam instead of current.
    world
        .set_ammonia_works(2, plant, nh3(300, 480, CompressorDrive::Steam))
        .unwrap();
    step(&mut world, &chains);
    let record = ammonia_record(&world, plant);
    assert!(record.electric_kwh == 0.0 && record.steam_t > 0.0 && record.coal_kg > 0.0);

    // The soda works' makeup takes the warehouse ammonia first: a works in
    // the same region as the coal (HP1d.1: its sea water carries the kiln's
    // and the boilers' SO2).
    for _ in 0..3 {
        step(&mut world, &chains);
    }
    let soda_site = crate::support::city_node(&world, 2);
    let soda = world
        .build_factory(
            2,
            soda_site,
            SodaRoute::Solvay,
            SodaSettings::default(),
            FactorySize::Pilot,
            0.25,
        )
        .unwrap();
    let factory_of = |w: &World| w.region(2).unwrap().industry().factories()[&soda].clone();
    for _ in 0..8 {
        step(&mut world, &chains);
        if factory_of(&world).ammonia_makeup.is_some() {
            break;
        }
    }
    let m = factory_of(&world)
        .ammonia_makeup
        .expect("the soda works took the works' ammonia");
    assert!(m.warehouse_micrograms > 0, "{m:?}");
    // The screen's supply line of the makeup names the warehouse.
    let supplies = world
        .region(2)
        .unwrap()
        .industry()
        .factory_feed_supplies(soda)
        .unwrap();
    assert!(
        supplies.iter().any(|(_, material, supply)| *material
            == chemifacta_industry::Material::Ammonia
            && *supply == chemifacta_economy::regional::FeedSupply::Depot),
        "{supplies:?}"
    );
    let merchant_kg = factory_of(&world)
        .merchant_last
        .get(&MerchantChemical::Ammonia)
        .map_or(0, |r| r.micrograms);
    // What the merchant sold today is at most what the day's makeup lacked.
    assert!(m.merchant_micrograms <= merchant_kg, "{m:?} {merchant_kg}");

    // Save, reload and run both: the same.
    let saved = world.save_json().unwrap();
    let mut twin = World::load_json(&saved).unwrap();
    assert_eq!(twin.save_json().unwrap(), saved);
    for _ in 0..3 {
        step(&mut world, &chains);
        step(&mut twin, &chains);
    }
    assert_eq!(world.save_json().unwrap(), twin.save_json().unwrap());

    // The market: the ammonia sells on ECON2's two-sided curve.
    world.pause_works(2, plant).unwrap();
    let before = world.economy().chemical_market_view(2).unwrap().chemicals[1].clone();
    let quote = world.quote_ammonia_sale(2).unwrap();
    assert_eq!(quote.base_price_per_kg, 692.4);
    let nh3_kg = world
        .region(2)
        .unwrap()
        .industry()
        .liquid_ammonia_nh3_kg()
        .unwrap();
    assert!((quote.mass_kg.value - nh3_kg).abs() < 1e-6);
    assert!(quote.demand_price_coefficient < 1.0);
    let funds = world.economy().funds();
    let sale = world.sell_ammonia(2).unwrap();
    assert_eq!(sale.quote.amount, quote.amount);
    let after = world.economy().chemical_market_view(2).unwrap().chemicals[1].clone();
    assert!(after.marginal_price_per_kg < before.marginal_price_per_kg);
    assert!((after.sold_today_kg - before.sold_today_kg - nh3_kg).abs() < 1e-6);
    assert!(world.sell_ammonia(2).is_err());
    audits(&world);
    for _ in 0..3 {
        step(&mut world, &chains);
    }
    assert!(world.economy().funds() > funds.saturating_sub(100_000));
    assert!(
        world
            .economy()
            .player_view()
            .ledger
            .iter()
            .any(|e| e.category == LedgerCategory::Sale && e.description == "NH3")
    );

    // The catalyst, used: replaced for its price; the old one goes to the
    // land.
    world.resume_works(2, plant).unwrap();
    let price = world.ammonia_catalyst_silver(2, plant).unwrap();
    assert!(price > 0);
    assert_eq!(world.replace_ammonia_catalyst(2, plant).unwrap(), price);
    assert_eq!(
        works_of(&world, 2, plant)
            .ammonia
            .unwrap()
            .catalyst_days_left,
        365
    );
    audits(&world);
    step(&mut world, &chains);

    // Without the electrolysis works' day there is no hydrogen.
    world.pause_works(2, cells).unwrap();
    for _ in 0..8 {
        step(&mut world, &chains);
    }
    assert_eq!(
        works_of(&world, 2, plant).reason,
        Some(WorksReason::NoHydrogen)
    );
    // An ammonia works elsewhere has no electrolysis works.
    let far = other_cell(&world, site);
    let lone = world
        .build_ammonia_works(2, far, 20_000, nh3(200, 500, CompressorDrive::Electric))
        .unwrap();
    step(&mut world, &chains);
    assert_eq!(
        works_of(&world, 2, lone).reason,
        Some(WorksReason::NoElectrolysis)
    );
    // Demolishing keeps the accounts.
    world.remove_works(2, plant).unwrap();
    audits(&world);
    step(&mut world, &chains);
}

#[test]
fn a_small_works_runs_full_and_an_ammonium_sulfate_works_takes_the_liquid() {
    let (mut world, chains) = supplies();
    let site = wet_site(&world, 2);
    let (power, _) = cell_house(&mut world, site);
    let plant = world
        .build_ammonia_works(2, site, 20_000, nh3(200, 500, CompressorDrive::Electric))
        .unwrap();
    for _ in 0..4 {
        step(&mut world, &chains);
    }
    let record = ammonia_record(&world, plant);
    assert_eq!(record.limit, None, "{record:?}");
    assert!((record.ammonia_kg - 20.0).abs() < 1e-6, "{record:?}");
    // The power house gave the cells' current and the compressor's.
    let cell_kwh = world
        .region(2)
        .unwrap()
        .industry()
        .works()
        .values()
        .find_map(|w| w.last.as_ref()?.chlor_alkali.as_ref())
        .unwrap()
        .dc_kwh;
    let power_record = works_of(&world, 2, power).last.unwrap().power.unwrap();
    assert!((power_record.kwh - cell_kwh - record.electric_kwh).abs() < 1e-6 * power_record.kwh);

    // The ammonium sulfate works on liquid ammonia, with shipped acid.
    let acid_site = crate::support::city_node(&world, HOME_REGION);
    let chamber = world
        .build_factory_design(
            HOME_REGION,
            acid_site,
            chemifacta_economy::regional::FactoryDesign::LeadChamber(
                chemifacta_economy::regional::LeadChamberPilotConditions::default(),
            ),
            FactorySize::Pilot,
            0.25,
            None,
        )
        .unwrap();
    for _ in 0..8 {
        step(&mut world, &chains);
    }
    let src = ShipmentSource::Warehouse { factory: chamber };
    send(&mut world, &chains, HOME_REGION, 2, src, 600.0);
    let liquid = AmmoniumSulfateInput {
        fuel: KilnFuel::Coal,
        feed: AmmoniaFeed::LiquidAmmonia,
    };
    // The size is the liquid ammonia's own amount: 2.5 kg a day at least
    // (the ammonia of 100 kg of liquor), sized and priced as that liquor.
    let e = world
        .quote_ammonium_sulfate_works(2, site, 2_499, liquid)
        .unwrap_err();
    assert!(refused(&e, WorksRefusal::InvalidRate), "{e:?}");
    let as_liquid = world
        .quote_ammonium_sulfate_works(2, site, 25_000, liquid)
        .unwrap();
    let as_liquor = world
        .quote_ammonium_sulfate_works(
            2,
            site,
            1_000_000,
            AmmoniumSulfateInput {
                feed: AmmoniaFeed::Liquor,
                ..liquid
            },
        )
        .unwrap();
    assert_eq!(
        (as_liquid.construction_silver, as_liquid.crew_count),
        (as_liquor.construction_silver, as_liquor.crew_count)
    );
    let sulfate = world
        .build_ammonium_sulfate_works(2, site, 25_000, liquid)
        .unwrap();
    let held = item_kg(&world, 2, works::LIQUID_AMMONIA);
    step(&mut world, &chains);
    let w = works_of(&world, 2, sulfate);
    assert_eq!(w.reason, None, "{:?}", w.reason);
    let r = w.last.unwrap().ammonium_sulfate.unwrap();
    // 25 kg of liquid ammonia a day, or what the warehouse holds.
    assert!(
        (r.liquor_kg - 25.0f64.min(held)).abs() < 1e-3,
        "{r:?} {held}"
    );
    assert!(r.fuel_kg == 0.0 && r.quicklime_kg == 0.0 && r.effluent_kg == 0.0);
    assert!(r.crystallized_kg > 0.0 || r.mother_liquor_kg > 0.0, "{r:?}");
    for _ in 0..3 {
        step(&mut world, &chains);
    }
    assert!(item_kg(&world, 2, works::AMMONIUM_SULFATE) > 0.0);
    // A new feed keeps the plant: its daily amount (and a pending one) is
    // read in the new feed's amount.
    world.set_works_rate(2, sulfate, 30_000).unwrap();
    world
        .set_ammonium_sulfate_works(
            2,
            sulfate,
            AmmoniumSulfateInput {
                feed: AmmoniaFeed::Liquor,
                ..liquid
            },
        )
        .unwrap();
    let w = works_of(&world, 2, sulfate);
    assert_eq!(w.grams_per_day, 1_000_000);
    assert_eq!(w.rate_change.unwrap().grams_per_day, 1_200_000);
    world
        .set_ammonium_sulfate_works(2, sulfate, liquid)
        .unwrap();
    let w = works_of(&world, 2, sulfate);
    assert_eq!(w.grams_per_day, 25_000);
    assert_eq!(w.rate_change.unwrap().grams_per_day, 30_000);
    step(&mut world, &chains);
    assert_eq!(works_of(&world, 2, sulfate).grams_per_day, 30_000);
    audits(&world);
}

/// HP1d decision 6: the ammonia comparison counts the whole electrolysis,
/// breaks the cost down and moves between the coal field and a river with a
/// head (seed 8141, a saltworks at home, as ELEC2d's).
#[test]
fn the_ammonia_study_names_its_cheapest_site_and_why() {
    let mut eco = chemifacta_economy::Economy::new(12).unwrap();
    eco.credit(LedgerCategory::Sale, 2_000_000_000, "HP1d rank capital")
        .unwrap();
    let mut world = World::new(PlanetConfig::bundled().unwrap(), 8141, eco).unwrap();
    let survey_all = |world: &mut World, n: RegionNumber| {
        let fresh = world.config().generate_region(world.seed(), n).unwrap();
        let knowledge = chemifacta_industry::scenario::fully_surveyed_knowledge(&fresh).unwrap();
        world
            .with_region(n, |r, industry, _| {
                for report in knowledge.reports() {
                    industry.apply_survey(r, report.clone())?;
                }
                Ok(())
            })
            .unwrap();
    };
    survey_all(&mut world, HOME_REGION);
    for n in 2..=6 {
        world.send_expedition(n).unwrap();
        while world.knowledge().region(n).unwrap().report.is_none() {
            world.advance_day().unwrap();
        }
        world.establish(n, BaseKind::FactorySite).unwrap();
        survey_all(&mut world, n);
    }
    let bare = world
        .compare_ammonia_sites(HOME_REGION, PowerMode::Steam)
        .unwrap();
    assert!(bare.unestimated && bare.sites.iter().all(|s| s.estimate.is_none()));
    let node = crate::support::city_node(&world, HOME_REGION);
    world
        .build_factory_design(
            HOME_REGION,
            node,
            chemifacta_economy::regional::FactoryDesign::Saltworks(
                chemifacta_industry::saltworks::SaltworksConditions::improved(0.85),
            ),
            FactorySize::Pilot,
            1.0,
            None,
        )
        .unwrap();
    let before = world.save_json().unwrap();
    let mut best = Vec::new();
    for mode in [PowerMode::Steam, PowerMode::Water] {
        let started = CpuTimer::start();
        let mut cheapest: Option<(AmmoniaEstimate, RegionNumber)> = None;
        for n in 1..=6 {
            let c = world.compare_ammonia_sites(n, mode).unwrap();
            let costs: Vec<f64> = c
                .sites
                .iter()
                .filter_map(|s| s.estimate.as_ref().map(|e| e.total_cost_per_t))
                .collect();
            assert!(costs.windows(2).all(|w| w[0] <= w[1]), "cheapest first");
            if let Some(e) = c.sites.first().and_then(|s| s.estimate.clone()) {
                println!(
                    "{mode:?} region {n}: {:.0} silver/t, {:?} {} kW, {} cells, drive {}, {:.1} kg/day, DC {:.1} MWh/t, coal {:.1} t/t",
                    e.total_cost_per_t,
                    e.design.electrolysis.power.engine,
                    e.design.electrolysis.power.rated_kw,
                    e.design.electrolysis.cells.cells,
                    e.design.works.drive.code(),
                    e.ammonia_t_per_day * 1000.0,
                    e.dc_mwh_per_t,
                    e.coal_t_per_t,
                );
                if cheapest
                    .as_ref()
                    .is_none_or(|(b, _)| e.total_cost_per_t < b.total_cost_per_t)
                {
                    cheapest = Some((e, n));
                }
            }
        }
        println!("{mode:?}: six regions in {:?}", started.elapsed());
        best.push(cheapest.unwrap());
    }
    // Comparing changes nothing.
    assert_eq!(world.save_json().unwrap(), before);
    for (e, n) in &best {
        let sum: f64 = e.costs.values().sum();
        assert!((sum - e.total_cost_per_t).abs() < 1e-6 * sum);
        // The cells' current alone is some 25 MWh a tonne of ammonia.
        assert!(
            (15.0..60.0).contains(&e.dc_mwh_per_t),
            "{n}: {}",
            e.dc_mwh_per_t
        );
        assert!((5.0..12.0).contains(&e.naoh_t_per_t), "{}", e.naoh_t_per_t);
        // The breakdown says why: the electrolysis's salt and its haul,
        // and the ammonia's haul to the city; no caustic or bleach.
        assert!(e.costs.contains_key("raw:salt") && e.costs.contains_key("transport:salt"));
        assert!(
            e.legs
                .iter()
                .any(|l| l.material == "liquid_ammonia" && l.outgoing)
        );
        assert!(!e.legs.iter().any(|l| l.material.starts_with("caustic")));
        assert!(e.legs.iter().all(|l| l.km >= 0.0 && l.kg_per_t > 0.0));
    }
    let (steam, steam_region) = &best[0];
    let (water, water_region) = &best[1];
    assert_ne!(steam_region, water_region);
    assert!(steam.coal_t_per_t > 10.0);
    assert!(water.head_m.is_some_and(|h| h > 5.0), "{:?}", water.head_m);
}
