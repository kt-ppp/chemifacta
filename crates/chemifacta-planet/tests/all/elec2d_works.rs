//! ELEC2d planet-layer integration tests: a steam power house feeding a salt
//! electrolysis works of the same terrain cell, its chamber and finishing,
//! the water wheel, the limits, the markets, the soap works' bought caustic,
//! and conservation, determinism and saves.
use chemifacta_core::power::Engine;
use chemifacta_economy::{
    Economy, Feedstock, LedgerCategory, Ware,
    regional::{
        FactoryDesign, FactorySize, RegionalError, ShipmentSource,
        mine::MineOutput,
        works::{
            self, CausticFinish, CellLimit, ChlorAlkaliInput, KilnForm, KilnFuel, PowerHouseInput,
            SoapInput, WorksKind, WorksReason, WorksRefusal,
        },
    },
};
use chemifacta_industry::{saltworks::SaltworksConditions, scenario::fully_surveyed_knowledge};
use chemifacta_planet::*;
use chemifacta_world::{DepositId, Mineral, Position};

const SEED: u64 = 0x4641_5431;

/// Whether a planet error is this works refusal.
fn refused(error: &PlanetError, why: WorksRefusal) -> bool {
    matches!(error, PlanetError::Regional(RegionalError::Works(r)) if *r == why)
}

fn setup_world() -> World {
    let mut eco = Economy::new(12).unwrap();
    eco.credit(LedgerCategory::Sale, 800_000_000, "ELEC2d test capital")
        .unwrap();
    let mut world = World::new(PlanetConfig::bundled().unwrap(), SEED, eco).unwrap();
    let home = world
        .config()
        .generate_region(world.seed(), HOME_REGION)
        .unwrap();
    survey(&mut world, HOME_REGION, &home);
    world.send_expedition(2).unwrap();
    while world.knowledge().region(2).unwrap().report.is_none() {
        world.advance_day().unwrap();
    }
    world.establish(2, BaseKind::FactorySite).unwrap();
    let fresh = world.config().generate_region(world.seed(), 2).unwrap();
    survey(&mut world, 2, &fresh);
    world
}

fn survey(world: &mut World, n: RegionNumber, region: &chemifacta_world::Region) {
    let knowledge = fully_surveyed_knowledge(region).unwrap();
    world
        .with_region(n, |r, industry, _| {
            for report in knowledge.reports() {
                industry.apply_survey(r, report.clone())?;
            }
            Ok(())
        })
        .unwrap();
}

pub(crate) fn deposit(world: &World, n: RegionNumber, mineral: Mineral) -> (DepositId, Position) {
    let d = world
        .region(n)
        .unwrap()
        .region()
        .truth()
        .deposits()
        .iter()
        .find(|d| d.mineral == mineral)
        .unwrap();
    (d.id, d.position)
}

pub(crate) fn city_node(world: &World, n: RegionNumber) -> chemifacta_logistics::NodeId {
    let s = world.region(n).unwrap();
    let city = s.region().truth().cities()[0].position;
    s.industry()
        .site_candidates(s.region())
        .unwrap()
        .into_iter()
        .find(|(_, p)| *p == city)
        .unwrap()
        .0
}

/// The site candidate with the most river water (ties by node id).
pub(crate) fn wet_site(world: &World, n: RegionNumber) -> Position {
    let s = world.region(n).unwrap();
    let env = s.industry().environment();
    let grid = env.world_grid().unwrap();
    s.industry()
        .site_candidates(s.region())
        .unwrap()
        .into_iter()
        .filter_map(|(id, p)| {
            let wn = grid.water_node_at(p)?;
            let w = env.water_nodes().get(&wn)?.stock.water_mass().0;
            Some((w, std::cmp::Reverse(id.0), p))
        })
        .max_by_key(|x| (x.0, x.1))
        .unwrap()
        .2
}

pub(crate) fn audits(world: &World) {
    let planet = world.conservation_audit().unwrap();
    assert!(planet.balanced, "planet audit unbalanced");
    for s in world.regions().values() {
        let a = s.industry().works_audit().unwrap();
        assert!(
            a.balanced,
            "works audit unbalanced: {}",
            a.max_relative_error
        );
    }
}

pub(crate) fn item_kg(world: &World, n: RegionNumber, item: &str) -> f64 {
    world
        .region(n)
        .unwrap()
        .industry()
        .works_item_kg(item)
        .unwrap()
}

pub(crate) fn works_of(world: &World, n: RegionNumber, id: u64) -> works::Works {
    world.region(n).unwrap().industry().works()[&id].clone()
}

pub(crate) struct Chains {
    mines: Vec<(RegionNumber, u64)>,
}

impl Chains {
    /// Another mine whose yard `step` moves to the depot each day.
    pub(crate) fn add_mine(&mut self, region: RegionNumber, mine: u64) {
        self.mines.push((region, mine));
    }
}

pub(crate) fn step(world: &mut World, chains: &Chains) {
    for &(r, id) in &chains.mines {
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

/// Salt shipped from a home saltworks to region 2, coal and limestone mined
/// there and a lime kiln.
pub(crate) fn supplies() -> (World, Chains) {
    let mut world = setup_world();
    let salt_node = city_node(&world, HOME_REGION);
    let salt_factory = world
        .build_factory_design(
            HOME_REGION,
            salt_node,
            FactoryDesign::Saltworks(SaltworksConditions::improved(0.85)),
            FactorySize::Pilot,
            1.0,
            None,
        )
        .unwrap();
    let (coal_deposit, _) = deposit(&world, 2, Mineral::Coal);
    let (lime_deposit, lime_at) = deposit(&world, 2, Mineral::Limestone);
    let coal = world.build_mine(2, coal_deposit, 8_000_000).unwrap();
    let lime = world.build_mine(2, lime_deposit, 8_000_000).unwrap();
    world
        .with_region(2, |_, industry, _| {
            industry.set_mine_output(coal, MineOutput::Lots)?;
            industry.set_mine_output(lime, MineOutput::Lots)?;
            Ok(())
        })
        .unwrap();
    world
        .build_kiln_works(
            2,
            WorksKind::LimeKiln,
            lime_at,
            1_000_000,
            None,
            None,
            Some(KilnForm::Lime(KilnFuel::Coal)),
        )
        .unwrap();
    let chains = Chains {
        mines: vec![(2, coal), (2, lime)],
    };
    for _ in 0..30 {
        step(&mut world, &chains);
    }
    let salt_kg = world
        .region(HOME_REGION)
        .unwrap()
        .industry()
        .shipment_micrograms(&ShipmentSource::Warehouse {
            factory: salt_factory,
        })
        .unwrap()
        .1 as f64
        / 1e9
        * 0.999;
    let src = ShipmentSource::Warehouse {
        factory: salt_factory,
    };
    let route = [RouteKind::Road, RouteKind::Sea]
        .into_iter()
        .find(|&k| {
            world
                .quote_shipment(HOME_REGION, 2, k, &src, salt_kg)
                .is_ok()
        })
        .unwrap();
    let days = world
        .quote_shipment(HOME_REGION, 2, route, &src, salt_kg)
        .unwrap()
        .days;
    world.send(HOME_REGION, 2, route, src, salt_kg).unwrap();
    for _ in 0..=days {
        step(&mut world, &chains);
    }
    assert!(item_kg(&world, 2, works::QUICKLIME) > 1000.0);
    (world, chains)
}

fn input(cells: u32, draw: u32, finish: CausticFinish) -> ChlorAlkaliInput {
    ChlorAlkaliInput {
        cells,
        anode: chemifacta_core::electro::chlor_alkali::AnodeMaterial::Magnetite,
        draw_centimol_per_l: draw,
        finish,
    }
}

fn steam(rated_kw: u32) -> PowerHouseInput {
    PowerHouseInput {
        engine: Engine::SingleExhaust,
        rated_kw,
        fuel: KilnFuel::Coal,
    }
}

#[test]
fn steam_power_feeds_the_cells_with_conservation_determinism_and_markets() {
    let (mut world, chains) = supplies();
    let site = wet_site(&world, 2);

    // The estimates: 27 cells without a chamber, a 30 kW single engine.
    let ph_quote = world.quote_power_house(2, site, steam(30)).unwrap();
    assert_eq!(ph_quote.construction_silver, 30 * 18_000);
    assert_eq!(ph_quote.crew_count, 3);
    let cells_quote = world
        .quote_chlor_alkali_works(2, site, input(27, 200, CausticFinish::OpenPan))
        .unwrap();
    assert_eq!(cells_quote.construction_silver, 27 * (6000 + 1000));
    assert_eq!(cells_quote.crew_count, 4);

    // Out of range: each form's own refusal.
    for bad in [steam(5), steam(41)] {
        let e = world.quote_power_house(2, site, bad).unwrap_err();
        assert!(refused(&e, WorksRefusal::InvalidPower), "{e:?}");
    }
    for (bad, why) in [
        (
            input(0, 200, CausticFinish::Liquor),
            WorksRefusal::InvalidCells,
        ),
        (
            input(1001, 200, CausticFinish::Liquor),
            WorksRefusal::InvalidCells,
        ),
        (
            input(27, 99, CausticFinish::Liquor),
            WorksRefusal::InvalidDraw,
        ),
        (
            input(27, 201, CausticFinish::Liquor),
            WorksRefusal::InvalidDraw,
        ),
    ] {
        let e = world.quote_chlor_alkali_works(2, site, bad).unwrap_err();
        assert!(refused(&e, why), "{why:?} {e:?}");
    }

    let cells = world
        .build_chlor_alkali_works(2, site, input(27, 200, CausticFinish::OpenPan))
        .unwrap();
    // The market starts with the first works.
    assert!(world.economy().ware_market_started(Ware::BleachingPowder));
    assert!(world.economy().ware_market_started(Ware::Caustic));
    step(&mut world, &chains);
    assert_eq!(
        works_of(&world, 2, cells).reason,
        Some(WorksReason::NoChamber)
    );

    for floor in [0, 20_001] {
        let e = world.add_bleach_chamber(2, cells, floor).unwrap_err();
        assert!(refused(&e, WorksRefusal::InvalidChamber), "{e:?}");
    }
    let chamber = world.add_bleach_chamber(2, cells, 32).unwrap();
    assert_eq!(chamber, 32 * 1800);
    assert_eq!(works_of(&world, 2, cells).crew_count, 4 + 2);
    assert!(world.add_bleach_chamber(2, cells, 10).is_err());
    // No power house yet.
    step(&mut world, &chains);
    assert_eq!(
        works_of(&world, 2, cells).reason,
        Some(WorksReason::NoPower)
    );

    let ph = world.build_power_house(2, site, steam(30)).unwrap();
    step(&mut world, &chains);
    let w = works_of(&world, 2, cells);
    assert_eq!(w.reason, None, "{:?}", w.reason);
    let record = w.last.as_ref().unwrap().chlor_alkali.clone().unwrap();
    assert_eq!(record.limit, None, "{record:?}");
    assert!((record.hours - 24.0).abs() < 1e-9);
    // ELEC2b: about 67 % at 2 mol/L, 3.18 MWh of DC per t of NaOH.
    assert!((record.current_efficiency - 0.670).abs() < 0.005);
    let mwh_per_t = record.dc_kwh / record.naoh_kg;
    assert!((mwh_per_t - 3.18).abs() < 0.05, "{mwh_per_t}");
    assert!(record.naoh_kg > 80.0 && record.naoh_kg < 95.0, "{record:?}");
    assert!(record.bleach_kg > 180.0 && record.bleach_kg < 260.0);
    assert!((0.33..0.37).contains(&record.bleach_available_fraction));
    // ELEC2d.1: the engine's exhaust takes the shallow pans (down to about
    // 29 % NaOH), a fire the rest to 50 %.
    assert!(record.pan_coal_kg > 0.0, "{record:?}");
    let plan = works::cell_house_plan(
        chemifacta_core::electro::chlor_alkali::AnodeMaterial::Magnetite,
        2.0,
        CausticFinish::OpenPan,
    )
    .unwrap();
    let pan = plan.pan.as_ref().unwrap();
    let faradays = record.naoh_kg / (plan.template.per_faraday.product.oh_mol * 0.039_997);
    let exhaust_water_kg = pan.exhaust_water_mol * faradays * 0.018_015;
    assert!(
        (record.pan_exhaust_gj * 1e9 / 2.257e6 - exhaust_water_kg).abs() < 1e-3 * exhaust_water_kg,
        "{} {exhaust_water_kg}",
        record.pan_exhaust_gj * 1e9 / 2.257e6
    );
    let power = works_of(&world, 2, ph).last.unwrap().power.unwrap();
    assert!((power.kwh - record.dc_kwh).abs() < 1e-6 * record.dc_kwh);
    // Part load: the coal per kWh lies above the full-load figure
    // (25 kg steam at 5.5 kg per kg of coal, about 4.5 kg).
    let coal_per_kwh = power.fuel_kg / power.kwh;
    assert!(coal_per_kwh > 4.5 && coal_per_kwh < 12.0, "{coal_per_kwh}");
    assert!(power.exhaust_used_gj <= power.exhaust_gj);
    assert!(item_kg(&world, 2, works::CAUSTIC_SODA) > 150.0);
    assert!(item_kg(&world, 2, works::BLEACHING_POWDER) > 180.0);
    let naoh = world
        .region(2)
        .unwrap()
        .industry()
        .caustic_naoh_kg(works::CAUSTIC_SODA)
        .unwrap();
    let mass = item_kg(&world, 2, works::CAUSTIC_SODA);
    assert!((naoh / mass - 0.5).abs() < 1e-6, "{}", naoh / mass);

    // Save, reload and run both: the same.
    let saved = world.save_json().unwrap();
    let mut twin = World::load_json(&saved).unwrap();
    assert_eq!(twin.save_json().unwrap(), saved);
    for _ in 0..2 {
        step(&mut world, &chains);
        step(&mut twin, &chains);
    }
    assert_eq!(world.save_json().unwrap(), twin.save_json().unwrap());

    // The markets pay; bleaching powder by its available chlorine.
    let bleach = world.quote_ware(2, Ware::BleachingPowder).unwrap();
    let strength =
        world.region(2).unwrap().industry().bleach_grades().unwrap()["available_chlorine"];
    assert!((bleach.quality_coefficient - strength / 0.36).abs() < 1e-12);
    // ECON4c: the powder's cost at the base era's prices.
    assert_eq!(bleach.base_price_per_kg, 12.43);
    let caustic = world.quote_caustic(2, works::CAUSTIC_SODA).unwrap();
    let soda_price = world
        .economy()
        .market_view_in(2)
        .unwrap()
        .into_iter()
        .find(|v| v.component == "Na2CO3")
        .unwrap()
        .marginal_price_per_kg;
    assert!((caustic.base_price_per_kg - (1.472 * soda_price + 2.5496)).abs() < 1e-9);
    assert!((caustic.mass_kg.value - naoh * 3.0).abs() / (naoh * 3.0) < 0.02);
    let sale = world.sell_ware(2, Ware::BleachingPowder).unwrap();
    assert!(sale.quote.amount > 0);
    let sale = world.sell_caustic(2, works::CAUSTIC_SODA).unwrap();
    assert!(sale.quote.amount > 0);
    assert_eq!(item_kg(&world, 2, works::CAUSTIC_SODA), 0.0);
    assert!(world.sell_caustic(2, works::CAUSTIC_SODA).is_err());
    audits(&world);
    step(&mut world, &chains);

    // New anodes for the used ones.
    let paid = world.replace_anodes(2, cells).unwrap();
    assert_eq!(paid, 27 * 1000);
    assert!(world.replace_anodes(2, cells).is_err());
    audits(&world);
    step(&mut world, &chains);

    // The chamber limits the day: a small chamber stops the current early.
    let small = world
        .build_chlor_alkali_works(2, site, input(10, 100, CausticFinish::Liquor))
        .unwrap();
    world.add_bleach_chamber(2, small, 1).unwrap();
    step(&mut world, &chains);
    let w = works_of(&world, 2, small);
    let record = w.last.as_ref().unwrap().chlor_alkali.clone().unwrap();
    assert_eq!(record.limit, Some(CellLimit::Chamber), "{record:?}");
    assert!(record.hours < 24.0 && record.hours > 0.1);
    assert!(
        (record.bleach_kg - 1000.0 / 128.0).abs() < 0.1,
        "{record:?}"
    );
    // The works built first draws first: the second gets what is left.
    let power = works_of(&world, 2, ph).last.unwrap().power.unwrap();
    assert!(power.power_kw <= 30.0 + 1e-9);

    // Demolishing keeps the accounts.
    world.remove_works(2, small).unwrap();
    audits(&world);
    step(&mut world, &chains);
}

#[test]
fn power_limits_pause_and_soap_works_use_bought_caustic() {
    let (mut world, chains) = supplies();
    let site = wet_site(&world, 2);
    // 10 kW cannot drive 150 cells (about 65 kW): the hours fall.
    let ph = world.build_power_house(2, site, steam(10)).unwrap();
    let cells = world
        .build_chlor_alkali_works(2, site, input(150, 100, CausticFinish::Liquor))
        .unwrap();
    world.add_bleach_chamber(2, cells, 200).unwrap();
    step(&mut world, &chains);
    let record = works_of(&world, 2, cells)
        .last
        .unwrap()
        .chlor_alkali
        .unwrap();
    assert_eq!(record.limit, Some(CellLimit::Power), "{record:?}");
    assert!((record.dc_kwh - 10.0 * 24.0).abs() < 1e-6, "{record:?}");
    // A paused power house gives no current.
    world.pause_works(2, ph).unwrap();
    step(&mut world, &chains);
    assert_eq!(
        works_of(&world, 2, cells).reason,
        Some(WorksReason::NoPower)
    );
    world.resume_works(2, ph).unwrap();
    for _ in 0..9 {
        step(&mut world, &chains);
    }
    assert!(item_kg(&world, 2, works::CAUSTIC_LIQUOR) > 100.0);

    // The soap works takes the liquor instead of causticizing.
    world
        .set_soap_feed_order(2, Feedstock::CoconutOil, 600.0)
        .unwrap();
    world
        .set_soap_feed_order(2, Feedstock::Tallow, 600.0)
        .unwrap();
    for _ in 0..6 {
        step(&mut world, &chains);
    }
    world.pause_works(2, cells).unwrap();
    let liquor_before = item_kg(&world, 2, works::CAUSTIC_LIQUOR);
    let soap = world
        .build_soap_works(
            2,
            site,
            SoapInput {
                batch_fat_grams: 100_000,
                tallow_percent: 60,
                fuel: KilnFuel::Coal,
            },
        )
        .unwrap();
    step(&mut world, &chains);
    let w = works_of(&world, 2, soap);
    assert_eq!(w.reason, None, "{:?}", w.reason);
    let batch = w.soapworks.as_ref().unwrap().in_batch.clone().unwrap();
    // All the lye was bought: no soda ash causticized.
    assert!(batch.caustic_naoh_kg > 10.0, "{}", batch.caustic_naoh_kg);
    assert_eq!(batch.causticizers, 0);
    assert!(item_kg(&world, 2, works::CAUSTIC_LIQUOR) < liquor_before);
    for _ in 0..3 {
        step(&mut world, &chains);
    }
    assert!(item_kg(&world, 2, works::SOAP) > 100.0);
    let record = works_of(&world, 2, soap).last.unwrap().soap.unwrap();
    assert!(record.batch_complete);
    assert!(record.active_fraction > 0.3, "{record:?}");
    let saved = world.save_json().unwrap();
    assert_eq!(
        World::load_json(&saved).unwrap().save_json().unwrap(),
        saved
    );
}

/// The river cell of region `n` with the most water power, and its position.
fn best_wheel_site(world: &World, n: RegionNumber) -> Position {
    let s = world.region(n).unwrap();
    let terrain = s.region().truth().terrain();
    let grid = s.industry().environment().world_grid().unwrap();
    s.region()
        .truth()
        .rivers()
        .iter()
        .flat_map(|r| r.path.iter())
        .filter_map(|c| {
            let p = terrain.position(*c)?;
            let site = works::water_wheel_site(s.region(), p).ok()?;
            let node = grid.water_node_at(p)?;
            let flow = s.industry().reach_flow_m3_s(node);
            grid.land_cell_at(p)?;
            let kw = chemifacta_core::power::water_power_kw(0.5 * flow, site.head_m).ok()?;
            Some(((kw * 1000.0) as u64, std::cmp::Reverse((c.x, c.z)), p))
        })
        .max_by_key(|x| (x.0, x.1))
        .unwrap()
        .2
}

#[test]
fn water_wheel_stands_on_a_river_and_moves_no_water() {
    let (mut world, chains) = supplies();
    let wheel = PowerHouseInput {
        engine: Engine::WaterWheel,
        rated_kw: 30,
        fuel: KilnFuel::Coal,
    };
    // A site candidate off every river is refused.
    let off = {
        let s = world.region(2).unwrap();
        let terrain = s.region().truth().terrain();
        let on_river = |p: Position| {
            let c = terrain.cell_at(p).unwrap();
            s.region()
                .truth()
                .rivers()
                .iter()
                .any(|r| r.path.contains(&c))
        };
        s.industry()
            .site_candidates(s.region())
            .unwrap()
            .into_iter()
            .map(|(_, p)| p)
            .find(|p| !on_river(*p))
            .unwrap()
    };
    let e = world.quote_power_house(2, off, wheel).unwrap_err();
    assert!(refused(&e, WorksRefusal::NotRiver), "{e:?}");
    // A river cell without a fall to the cells below: refused as such. (On
    // these terrains every such cell is a lake's, so the build form would
    // first refuse it as not land.)
    {
        let region = world.region(2).unwrap().region();
        let terrain = region.truth().terrain();
        let flat = region
            .truth()
            .rivers()
            .iter()
            .flat_map(|r| r.path.iter())
            .filter_map(|c| terrain.position(*c))
            .find_map(|p| works::water_wheel_site(region, p).err());
        assert!(
            matches!(flat, Some(RegionalError::Works(WorksRefusal::NoHead))),
            "{flat:?}"
        );
    }

    let at = best_wheel_site(&world, 2);
    let quote = world.quote_power_house(2, at, wheel).unwrap();
    let (_, site) = quote.power.unwrap();
    let site = site.unwrap();
    assert!(site.head_m > 0.0);
    let expected =
        30 * (6000 + chemifacta_core::power::water_civil_silver_per_kw(site.slope).unwrap());
    assert_eq!(quote.construction_silver, expected);
    let ph = world.build_power_house(2, at, wheel).unwrap();
    let cells = world
        .build_chlor_alkali_works(2, at, input(27, 150, CausticFinish::Liquor))
        .unwrap();
    world.add_bleach_chamber(2, cells, 32).unwrap();
    // Without a load a wheel gives nothing (and never "-0").
    let mut idle = World::load_json(&world.save_json().unwrap()).unwrap();
    idle.pause_works(2, cells).unwrap();
    step(&mut idle, &chains);
    let power = works_of(&idle, 2, ph).last.unwrap().power.unwrap();
    assert!(power.kwh == 0.0 && power.power_kw.is_sign_positive() && power.kwh.is_sign_positive());
    // The river's account is the same whether the wheel runs or stands: run
    // a twin with the wheel paused and compare the works' own water.
    let mut standing = World::load_json(&world.save_json().unwrap()).unwrap();
    standing.pause_works(2, ph).unwrap();
    standing.pause_works(2, cells).unwrap();
    step(&mut world, &chains);
    step(&mut standing, &chains);
    let w = works_of(&world, 2, ph);
    let power = w.last.unwrap().power.unwrap();
    assert!(power.kwh > 0.0 && power.fuel_kg == 0.0 && power.water_t == 0.0);
    assert!(power.flow_m3_s > 0.0 && power.head_m == site.head_m);
    let needed = chemifacta_core::power::water_flow_m3_s(power.capacity_kw, power.head_m).unwrap();
    assert!((needed - power.flow_m3_s).abs() < 1e-9);
    let record = works_of(&world, 2, cells)
        .last
        .unwrap()
        .chlor_alkali
        .unwrap();
    assert!((record.dc_kwh - power.kwh).abs() < 1e-6 * power.kwh.max(1.0));
    assert!(record.pan_exhaust_gj == 0.0);
}

/// Seed 8141: steam is cheapest at the home coalfield beside its saltworks,
/// the water wheel on a river with a head in another region (design
/// decision 7: the best place changes with the power).
#[test]
fn location_study_moves_between_the_coalfield_and_the_river_with_a_head() {
    let mut eco = Economy::new(12).unwrap();
    eco.credit(LedgerCategory::Sale, 2_000_000_000, "ELEC2d rank capital")
        .unwrap();
    let mut world = World::new(PlanetConfig::bundled().unwrap(), 8141, eco).unwrap();
    let home = world
        .config()
        .generate_region(world.seed(), HOME_REGION)
        .unwrap();
    survey(&mut world, HOME_REGION, &home);
    for n in 2..=6 {
        world.send_expedition(n).unwrap();
        while world.knowledge().region(n).unwrap().report.is_none() {
            world.advance_day().unwrap();
        }
        world.establish(n, BaseKind::FactorySite).unwrap();
        let fresh = world.config().generate_region(world.seed(), n).unwrap();
        survey(&mut world, n, &fresh);
    }
    // Without a salt source nothing is estimated.
    let bare = world
        .compare_elec_sites(HOME_REGION, PowerMode::Steam)
        .unwrap();
    assert!(bare.unestimated && bare.sites.iter().all(|s| s.estimate.is_none()));
    let node = city_node(&world, HOME_REGION);
    world
        .build_factory_design(
            HOME_REGION,
            node,
            FactoryDesign::Saltworks(SaltworksConditions::improved(0.85)),
            FactorySize::Pilot,
            1.0,
            None,
        )
        .unwrap();
    let best = |world: &World, mode| {
        (1..=6)
            .filter_map(|n| {
                let c = world.compare_elec_sites(n, mode).unwrap();
                let s = c.sites.first()?;
                Some((s.estimate.clone()?, n))
            })
            .min_by(|a, b| a.0.total_cost_per_t.total_cmp(&b.0.total_cost_per_t))
            .unwrap()
    };
    let (steam, steam_region) = best(&world, PowerMode::Steam);
    let (water, water_region) = best(&world, PowerMode::Water);
    assert_ne!(steam_region, water_region);
    assert_eq!(steam_region, HOME_REGION);
    // Steam sits by the coal it burns by the tonne (7-16 t per t of NaOH in
    // the design's figures); the wheel's site has a real head.
    assert!(steam.coal_t_per_t > 6.0, "{}", steam.coal_t_per_t);
    assert!(
        steam
            .legs
            .iter()
            .any(|l| l.material == "coal" && l.source.region == steam_region)
    );
    assert!(water.head_m.is_some_and(|h| h > 5.0), "{:?}", water.head_m);
    // ELEC2d.1: the wheel is compared at 27, 150 and 300 cells; where its
    // reach gives the power, a larger bank is cheaper than 27 cells.
    assert!(
        water.design.cells.cells > 27,
        "{}",
        water.design.cells.cells
    );
    for e in [&steam, &water] {
        let sum: f64 = e.costs.values().sum();
        assert!((sum - e.total_cost_per_t).abs() < 1e-6 * sum);
        let (low, high) = (
            e.historical_low_per_t.unwrap(),
            e.historical_high_per_t.unwrap(),
        );
        assert!(e.total_cost_per_t < low && low < high);
        assert!(e.dc_mwh_per_t < 3.3);
    }
}

/// ELEC2d.1: the shallow pans stop at about 29 % NaOH; at 1-2 mol/L draw
/// they take most of the water, and a fire the last part to 50 %.
#[test]
fn the_exhaust_pans_stop_where_the_salt_saturates() {
    use chemifacta_core::electro::chlor_alkali::AnodeMaterial;
    for (draw, low, high) in [(1.0, 0.92, 0.97), (1.5, 0.89, 0.95), (2.0, 0.84, 0.90)] {
        let plan =
            works::cell_house_plan(AnodeMaterial::Carbon, draw, CausticFinish::OpenPan).unwrap();
        let liquor = &plan.template.per_faraday.product;
        let pan = plan.pan.as_ref().unwrap();
        let share = pan.exhaust_water_mol / pan.evaporated_water_mol;
        assert!((low..high).contains(&share), "{draw}: {share}");
        // The liquor the shallow pans leave: 29 % NaOH, 4.3 % salt.
        let water_kg = (liquor.water_mol - pan.exhaust_water_mol) * 0.018_015;
        let naoh_kg = liquor.oh_mol * 0.039_997;
        let rest = naoh_kg / 0.29 - naoh_kg - water_kg;
        let salt_and_chlorate = naoh_kg / 0.29 * 0.043 + liquor.chlorate_mol * 0.106_44;
        assert!(
            (rest - salt_and_chlorate).abs() < 1e-3 * naoh_kg,
            "{draw}: {rest}"
        );
    }
}

/// BUG2: the electrolysis location comparison weighs quicklime by its free
/// CaO (`reagent_estimate`), matching a day of the chlor-alkali works.
#[test]
fn location_study_weighs_quicklime_by_free_cao_matching_works_day() {
    let (mut world, chains) = supplies();
    let site = wet_site(&world, 2);
    // `supplies()` already ran R2's lime kiln so impure QUICKLIME is in store.
    let lime_lot = world
        .region(2)
        .unwrap()
        .industry()
        .works_store()
        .get(works::QUICKLIME)
        .unwrap();
    let free_share = works::free_lime_share(lime_lot).unwrap();
    assert!(
        free_share > 0.4 && free_share < 0.95,
        "free_share={free_share}"
    );

    let cmp = world.compare_elec_sites(2, PowerMode::Steam).unwrap();
    let site_est = cmp
        .sites
        .iter()
        .find(|s| s.position == site)
        .and_then(|s| s.estimate.as_ref())
        .expect("estimate at wet site");
    let est_lime_per_t = site_est
        .legs
        .iter()
        .find(|l| l.material == "quicklime")
        .unwrap()
        .kg_per_t;

    let design = site_est.design;
    world.build_power_house(2, site, design.power).unwrap();
    let cells = world
        .build_chlor_alkali_works(2, site, design.cells)
        .unwrap();
    world
        .add_bleach_chamber(2, cells, design.chamber_floor_m2)
        .unwrap();
    step(&mut world, &chains);

    let rec = works_of(&world, 2, cells)
        .last
        .unwrap()
        .chlor_alkali
        .unwrap();
    assert!((rec.hours - 24.0).abs() < 1e-6, "hours={}", rec.hours);
    let actual_lime_per_t = rec.quicklime_kg / rec.naoh_kg * 1000.0;
    assert!(
        (est_lime_per_t / actual_lime_per_t - 1.0).abs() < 1e-3,
        "estimate {est_lime_per_t} vs actual {actual_lime_per_t} (free_share={free_share})"
    );
}
