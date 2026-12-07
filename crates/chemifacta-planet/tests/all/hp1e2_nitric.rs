//! HP1e-2 planet-layer tests: the nitric acid works (both methods), the
//! nitre order, the soda tower and cold water, the gauze, the lead chamber
//! on ammonia, the nitric acid market, the location comparison, and
//! conservation, determinism and saves.
use crate::cpu_time::CpuTimer;
use crate::elec2d_works::{Chains, audits, item_kg, step, supplies, wet_site, works_of};
use chemifacta_core::{nitric::plant::NitricMethod, power::Engine};
use chemifacta_economy::{
    LedgerCategory,
    regional::{
        FactoryDesign, FactoryReason, FactorySize, LeadChamberPilotConditions, RegionalError,
        ShipmentSource,
        works::{
            self, AmmoniaWorksInput, CausticFinish, ChlorAlkaliInput, CompressorDrive, KilnFuel,
            NitricLimit, NitricRecord, NitricWorksInput, PowerHouseInput, WorksReason,
            WorksRefusal,
        },
    },
};
use chemifacta_planet::*;
use chemifacta_process::soda::{SodaRoute, SodaSettings};
use chemifacta_world::Position;

fn refused(error: &PlanetError, why: WorksRefusal) -> bool {
    matches!(error, PlanetError::Regional(RegionalError::Works(r)) if *r == why)
}

fn input(method: NitricMethod, towers: u32, water_c: u32, soda_tower: bool) -> NitricWorksInput {
    NitricWorksInput {
        method,
        towers,
        water_c,
        soda_tower,
    }
}

fn retort() -> NitricWorksInput {
    input(NitricMethod::Retort, 4, 15, false)
}

fn oxidation() -> NitricWorksInput {
    input(NitricMethod::Oxidation, 6, 15, false)
}

fn record(world: &World, id: u64) -> NitricRecord {
    let w = works_of(world, 2, id);
    assert_eq!(w.reason, None, "{:?}", w.reason);
    w.last.unwrap().nitric.unwrap()
}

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

/// A lead chamber in the home region and `kg` of its acid sent to region 2.
fn chamber_acid_to_region_2(world: &mut World, chains: &Chains, kg: f64) -> u64 {
    let site = crate::support::city_node(world, HOME_REGION);
    let chamber = world
        .build_factory_design(
            HOME_REGION,
            site,
            FactoryDesign::LeadChamber(LeadChamberPilotConditions::default()),
            FactorySize::Pilot,
            0.5,
            None,
        )
        .unwrap();
    for _ in 0..10 {
        step(world, chains);
    }
    let src = ShipmentSource::Warehouse { factory: chamber };
    send(world, chains, HOME_REGION, 2, src, kg);
    chamber
}

/// An ammonia works on a salt electrolysis works at `site` in region 2.
fn ammonia_chain(world: &mut World, site: Position) -> u64 {
    world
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
    world
        .build_ammonia_works(
            2,
            site,
            20_000,
            AmmoniaWorksInput {
                pressure_atm: 200,
                bed_c: 500,
                drive: CompressorDrive::Electric,
                source: Default::default(),
                nitrogen_source: Default::default(),
            },
        )
        .unwrap()
}

#[test]
fn the_retort_works_distils_bought_nitre_with_chamber_acid() {
    let (mut world, chains) = supplies();
    let site = wet_site(&world, 2);
    // Estimates and refusals.
    let quote = world
        .quote_nitric_works(2, site, 200_000, retort())
        .unwrap();
    assert!(quote.construction_silver > 0 && quote.upkeep_per_day > 0);
    assert!((6..=20).contains(&quote.crew_count), "{quote:?}");
    for (grams, form, why) in [
        (19_999, retort(), WorksRefusal::InvalidNitricRate),
        (2_000_001, retort(), WorksRefusal::InvalidNitricRate),
        (
            200_000,
            input(NitricMethod::Retort, 9, 15, false),
            WorksRefusal::InvalidNitricConditions,
        ),
        (
            200_000,
            input(NitricMethod::Retort, 0, 15, false),
            WorksRefusal::InvalidNitricConditions,
        ),
        (
            200_000,
            input(NitricMethod::Oxidation, 4, 41, false),
            WorksRefusal::InvalidNitricConditions,
        ),
        (
            200_000,
            input(NitricMethod::Oxidation, 4, 0, false),
            WorksRefusal::InvalidNitricConditions,
        ),
    ] {
        let e = world.quote_nitric_works(2, site, grams, form).unwrap_err();
        assert!(refused(&e, why), "{why:?} {e:?}");
    }
    let plant = world
        .build_nitric_works(2, site, 200_000, retort())
        .unwrap();
    let w = works_of(&world, 2, plant);
    assert_eq!(w.nitric.as_ref().unwrap().gauze_days_left, 0);
    let e = world.replace_nitric_gauze(2, plant).unwrap_err();
    assert!(refused(&e, WorksRefusal::InvalidNitricConditions), "{e:?}");
    // The method cannot change; the towers can.
    let e = world.set_nitric_works(2, plant, oxidation()).unwrap_err();
    assert!(refused(&e, WorksRefusal::InvalidNitricConditions), "{e:?}");
    let e = world.set_works_rate(2, plant, 100_000).unwrap_err();
    assert!(refused(&e, WorksRefusal::InvalidRate), "{e:?}");
    step(&mut world, &chains);
    assert_eq!(
        works_of(&world, 2, plant).reason,
        Some(WorksReason::NoNitre)
    );
    // The standing order brings nitre into the warehouse at the city price.
    let e = world.set_nitre_order(2, 600_000.0).unwrap_err();
    assert!(refused(&e, WorksRefusal::InvalidNitreOrder), "{e:?}");
    world.set_nitre_order(2, 400.0).unwrap();
    let price = world.nitre_price(2).unwrap();
    assert_eq!(
        world.region(2).unwrap().industry().nitre_order().unwrap(),
        works::NitreOrder {
            grams_per_day: 400_000,
            silver_per_kg: price
        }
    );
    step(&mut world, &chains);
    let w = works_of(&world, 2, plant);
    assert_eq!(w.reason, Some(WorksReason::NoSulfuricAcid));
    assert!((item_kg(&world, 2, works::NITRE) - 400.0).abs() < 1e-6);
    let entry = world
        .economy()
        .player_view()
        .ledger
        .iter()
        .rev()
        .find(|e| e.description == "硝石")
        .cloned()
        .unwrap();
    assert_eq!(entry.category, LedgerCategory::FuelAndRawMaterial);
    assert_eq!(entry.amount.unsigned_abs(), (400.0 * price).ceil() as u64);

    chamber_acid_to_region_2(&mut world, &chains, 900.0);
    let r = record(&world, plant);
    assert_eq!(r.limit, None, "{r:?}");
    assert!((r.nitric_acid_kg - 200.0).abs() < 1e-6, "{r:?}");
    assert!((0.86..0.89).contains(&r.mass_fraction), "{r:?}");
    // HP1e's retort at the Gretna ratio: some 1.37 kg of nitre and 1.32 kg
    // of H2SO4 a kg of HNO3 (the acid taken is the dilute chamber acid).
    assert!((260.0..285.0).contains(&r.nitre_kg), "{r:?}");
    assert!((380.0..460.0).contains(&r.sulfuric_acid_kg), "{r:?}");
    assert!((320.0..345.0).contains(&r.nitre_cake_kg), "{r:?}");
    assert!(r.furnace_coal_kg > 0.0 && r.concentration_coal_kg > 0.0);
    assert_eq!(r.chiller_coal_kg, 0.0);
    assert!(r.liquid_ammonia_kg == 0.0 && r.soda_ash_kg == 0.0 && !r.soda_short);
    assert!(
        r.oxides_vented_kg > 0.0 && r.oxides_vented_kg < 1.0,
        "{r:?}"
    );
    assert!(item_kg(&world, 2, works::NITRIC_ACID) > 0.0);
    assert!(item_kg(&world, 2, works::NITRE_CAKE) > 0.0);
    // The acid leak goes to the land.
    assert!(
        world
            .region(2)
            .unwrap()
            .industry()
            .works_released()
            .keys()
            .any(|k| k == &format!("{plant}:acid-leak"))
    );
    audits(&world);

    // The soda tower without soda ash: the whole tail gas to the air, and
    // the works runs on.
    world
        .set_nitric_works(2, plant, input(NitricMethod::Retort, 4, 15, true))
        .unwrap();
    step(&mut world, &chains);
    let short = record(&world, plant);
    assert!(short.soda_short && short.soda_ash_kg == 0.0, "{short:?}");
    assert_eq!(item_kg(&world, 2, works::NITRITE_LIQUOR), 0.0);
    world.set_nitric_works(2, plant, retort()).unwrap();
    audits(&world);

    // Short of acid, the day shrinks.
    for _ in 0..4 {
        step(&mut world, &chains);
    }
    let w = works_of(&world, 2, plant);
    if let Some(r) = w.last.as_ref().and_then(|l| l.nitric.clone())
        && w.reason.is_none()
    {
        assert!(
            r.limit == Some(NitricLimit::SulfuricAcid) || r.limit.is_none(),
            "{r:?}"
        );
    }
    // Stopping the order stops the nitre.
    world.set_nitre_order(2, 0.0).unwrap();
    assert!(world.region(2).unwrap().industry().nitre_order().is_none());
    audits(&world);

    // The market: the nitric acid sells on its own two-sided curve, which
    // started with the works.
    let before = world
        .economy()
        .chemical_market_view(2)
        .unwrap()
        .nitric_acid
        .unwrap();
    world.pause_works(2, plant).unwrap();
    let quote = world.quote_nitric_sale(2).unwrap();
    let hno3 = world
        .region(2)
        .unwrap()
        .industry()
        .nitric_acid_hno3_kg()
        .unwrap();
    assert!((quote.mass_kg.value - hno3).abs() < 1e-6);
    assert_eq!(quote.base_price_per_kg, before.reference_price_per_kg);
    assert!(
        before.reference_price_per_kg > 60.0,
        "with the acid freight"
    );
    assert!(quote.demand_price_coefficient < 1.0);
    let sale = world.sell_nitric_acid(2).unwrap();
    assert_eq!(sale.quote.amount, quote.amount);
    let after = world
        .economy()
        .chemical_market_view(2)
        .unwrap()
        .nitric_acid
        .unwrap();
    assert!(after.marginal_price_per_kg < before.marginal_price_per_kg);
    assert!((after.sold_today_kg - hno3).abs() < 1e-6);
    assert!(world.sell_nitric_acid(2).is_err());
    audits(&world);
    step(&mut world, &chains);
    let rolled = world
        .economy()
        .chemical_market_view(2)
        .unwrap()
        .nitric_acid
        .unwrap();
    assert_eq!(rolled.sold_today_kg, 0.0);
    assert!(rolled.incumbent_utilization_previous_day < 0.5);

    // Save, reload and run both: the same.
    world.resume_works(2, plant).unwrap();
    world.set_nitre_order(2, 100.0).unwrap();
    let saved = world.save_json().unwrap();
    let mut twin = World::load_json(&saved).unwrap();
    assert_eq!(twin.save_json().unwrap(), saved);
    for _ in 0..10 {
        step(&mut world, &chains);
        step(&mut twin, &chains);
    }
    assert_eq!(world.save_json().unwrap(), twin.save_json().unwrap());
    world.remove_works(2, plant).unwrap();
    step(&mut world, &chains);
}

#[test]
fn the_oxidation_works_burns_the_ammonia_works_liquid() {
    let (mut world, chains) = supplies();
    let site = wet_site(&world, 2);
    let quote = world
        .quote_nitric_works(2, site, 100_000, oxidation())
        .unwrap();
    assert!((4..=10).contains(&quote.crew_count), "{quote:?}");
    let plant = world
        .build_nitric_works(2, site, 100_000, oxidation())
        .unwrap();
    assert_eq!(
        works_of(&world, 2, plant).nitric.unwrap().gauze_days_left,
        180
    );
    // A new gauze is not replaced.
    let e = world.replace_nitric_gauze(2, plant).unwrap_err();
    assert!(refused(&e, WorksRefusal::GauzeNew), "{e:?}");
    step(&mut world, &chains);
    assert_eq!(
        works_of(&world, 2, plant).reason,
        Some(WorksReason::NoLiquidAmmonia)
    );
    // A spent gauze stops the works until it is replaced.
    let text = String::from_utf8(world.save_json().unwrap()).unwrap();
    let held = "\"gauze_days_left\":180";
    assert_eq!(text.matches(held).count(), 1);
    let mut world =
        World::load_json(text.replace(held, "\"gauze_days_left\":0").as_bytes()).unwrap();
    step(&mut world, &chains);
    assert_eq!(
        works_of(&world, 2, plant).reason,
        Some(WorksReason::GauzeSpent)
    );
    let price = world.nitric_gauze_silver(2, plant).unwrap();
    assert_eq!(price, 5_000);
    assert_eq!(world.replace_nitric_gauze(2, plant).unwrap(), price);
    assert_eq!(
        works_of(&world, 2, plant).nitric.unwrap().gauze_days_left,
        180
    );
    assert_eq!(works_of(&world, 2, plant).reason, None);
    step(&mut world, &chains);
    assert_eq!(
        works_of(&world, 2, plant).reason,
        Some(WorksReason::NoLiquidAmmonia)
    );

    // Soda ash from a soda works of the region (for the soda tower later),
    // before the cells start on their shipped salt.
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
    for _ in 0..16 {
        step(&mut world, &chains);
        if world
            .region(2)
            .unwrap()
            .industry()
            .shipment_micrograms(&ShipmentSource::Warehouse { factory: soda })
            .is_ok_and(|s| s.1 > 100_000_000_000)
        {
            break;
        }
    }
    ammonia_chain(&mut world, site);
    for _ in 0..2 {
        step(&mut world, &chains);
    }
    // The ammonia works makes under 20 kg a day: the nitric works takes all
    // of the same day's liquid.
    let r = record(&world, plant);
    assert_eq!(r.limit, Some(NitricLimit::Ammonia), "{r:?}");
    assert!(r.liquid_ammonia_kg > 1.0, "{r:?}");
    let per_kg = r.liquid_ammonia_kg / r.nitric_acid_kg;
    assert!((0.29..0.33).contains(&per_kg), "{r:?} {per_kg}");
    assert!((0.499..0.5001).contains(&r.mass_fraction), "{r:?}");
    assert!(r.furnace_coal_kg == 0.0 && r.chiller_coal_kg == 0.0 && r.nitre_kg == 0.0);
    assert!(r.oxides_vented_kg > 0.0);
    let left = works_of(&world, 2, plant).nitric.unwrap().gauze_days_left;
    assert!((177..180).contains(&left), "{left}");
    assert!(item_kg(&world, 2, works::LIQUID_AMMONIA) < 1e-6);
    audits(&world);

    // Cold water: stronger acid, coal for the refrigerating machine.
    world
        .set_nitric_works(2, plant, input(NitricMethod::Oxidation, 8, 5, false))
        .unwrap();
    step(&mut world, &chains);
    let cold = record(&world, plant);
    assert!((0.649..0.6501).contains(&cold.mass_fraction), "{cold:?}");
    assert!(cold.chiller_coal_kg > 0.0, "{cold:?}");
    audits(&world);

    // The soda tower takes the soda works' ash: most of the oxides stay.
    world
        .set_nitric_works(2, plant, input(NitricMethod::Oxidation, 2, 15, false))
        .unwrap();
    step(&mut world, &chains);
    let open = record(&world, plant);
    world
        .set_nitric_works(2, plant, input(NitricMethod::Oxidation, 2, 15, true))
        .unwrap();
    step(&mut world, &chains);
    let whole = record(&world, plant);
    assert!(!whole.soda_short && whole.soda_ash_kg > 0.0, "{whole:?}");
    assert!(whole.liquor_kg > 0.0 && item_kg(&world, 2, works::NITRITE_LIQUOR) > 0.0);
    assert!(
        whole.oxides_vented_kg / whole.nitric_acid_kg
            < 0.3 * open.oxides_vented_kg / open.nitric_acid_kg,
        "{whole:?} {open:?}"
    );
    audits(&world);
}

#[test]
fn a_lead_chamber_takes_ammonia_instead_of_its_nitre_pot() {
    let (mut world, chains) = supplies();
    let site = wet_site(&world, 2);
    let chamber_site = crate::support::city_node(&world, HOME_REGION);
    let chamber = world
        .build_factory_design(
            HOME_REGION,
            chamber_site,
            FactoryDesign::LeadChamber(LeadChamberPilotConditions::default()),
            FactorySize::Pilot,
            0.25,
            None,
        )
        .unwrap();
    for _ in 0..8 {
        step(&mut world, &chains);
    }
    let factory =
        |w: &World| w.region(HOME_REGION).unwrap().industry().factories()[&chamber].clone();
    let before = factory(&world);
    assert!(
        before.produced_days > 0,
        "the chamber runs on its nitre pot"
    );
    assert!(
        world
            .set_lead_chamber_ammonia(HOME_REGION, 999, true)
            .is_err()
    );
    world
        .set_lead_chamber_ammonia(HOME_REGION, chamber, true)
        .unwrap();
    let on = factory(&world);
    assert!(on.ammonia_nox);
    let retired = on
        .feeds
        .iter()
        .filter(|f| f.daily_stock.entries().is_empty())
        .count();
    assert_eq!(retired, 2, "the nitre and the pot acid are retired");
    // Their supplies are not shown.
    let industry = world.region(HOME_REGION).unwrap().industry();
    assert_eq!(industry.factory_acid_supply(chamber).unwrap(), None);
    let supplied: Vec<_> = industry
        .factory_feed_supplies(chamber)
        .unwrap()
        .into_iter()
        .map(|s| s.1)
        .collect();
    use chemifacta_industry::Material;
    assert!(!supplied.contains(&Material::Nitre) && !supplied.contains(&Material::SulfuricAcid));
    assert!(supplied.contains(&Material::Sulfur) && supplied.contains(&Material::Water));
    assert_ne!(on.outputs, before.outputs);
    audits(&world);
    // Without ammonia in the warehouse it waits (its crew paid).
    let mut waited = false;
    for _ in 0..8 {
        let report = world.advance_day().unwrap();
        audits(&world);
        let reasons = report.regions[&HOME_REGION].factories[&chamber].reasons();
        assert_eq!(factory(&world).produced_days, on.produced_days);
        waited |= reasons.contains(&FactoryReason::NoWarehouseAmmonia);
    }
    assert!(waited);

    // The ammonia works' liquid, sent from region 2.
    ammonia_chain(&mut world, site);
    for _ in 0..6 {
        step(&mut world, &chains);
    }
    let kg = item_kg(&world, 2, works::LIQUID_AMMONIA);
    assert!(kg > 20.0, "{kg}");
    send(
        &mut world,
        &chains,
        2,
        HOME_REGION,
        ShipmentSource::WorksItem {
            item: works::LIQUID_AMMONIA.into(),
        },
        kg,
    );
    let held = item_kg(&world, HOME_REGION, works::LIQUID_AMMONIA);
    let arrived = factory(&world).produced_days;
    for _ in 0..3 {
        step(&mut world, &chains);
    }
    let running = factory(&world);
    assert!(running.produced_days > on.produced_days, "{running:?}");
    let used = held - item_kg(&world, HOME_REGION, works::LIQUID_AMMONIA);
    // HP1a 6.1 and HP1e: about 0.22 kg of NH3 for each kg of nitre.
    let nitre_kg: f64 = before
        .feeds
        .iter()
        .find(|f| f.port == "sulfur-feed:nitre")
        .map(|f| {
            f.daily_stock
                .entries()
                .values()
                .map(|m| m.0 as f64 / 1e9)
                .sum()
        })
        .unwrap();
    let days = (running.produced_days - arrived) as f64;
    let ratio = used / days / nitre_kg;
    assert!((0.21..0.23).contains(&ratio), "{ratio} {used} {nitre_kg}");
    audits(&world);

    // Save and reload: the same.
    let saved = world.save_json().unwrap();
    let mut twin = World::load_json(&saved).unwrap();
    assert_eq!(twin.save_json().unwrap(), saved);
    for _ in 0..3 {
        step(&mut world, &chains);
        step(&mut twin, &chains);
    }
    assert_eq!(world.save_json().unwrap(), twin.save_json().unwrap());

    // Back to the nitre pot: the ports and outputs as before.
    world
        .set_lead_chamber_ammonia(HOME_REGION, chamber, false)
        .unwrap();
    let back = factory(&world);
    assert!(!back.ammonia_nox);
    assert_eq!(back.outputs, before.outputs);
    for (a, b) in back.feeds.iter().zip(&before.feeds) {
        assert_eq!(a.daily_stock, b.daily_stock, "{}", a.port);
    }
    assert_eq!(
        back.operating_silver_per_day,
        before.operating_silver_per_day
    );
    audits(&world);
    let restored = factory(&world).produced_days;
    for _ in 0..8 {
        step(&mut world, &chains);
    }
    assert!(factory(&world).produced_days > restored);
}

/// HP1e-2 decision 4: the comparison of both methods, per tonne of HNO3.
#[test]
fn the_nitric_study_compares_both_methods() {
    let (world, _) = supplies();
    let before = world.save_json().unwrap();
    for method in NitricMethod::ALL {
        let started = CpuTimer::start();
        let mut cheapest: Option<(f64, NitricEstimate, RegionNumber)> = None;
        for n in [HOME_REGION, 2] {
            let c = world.compare_nitric_sites(n, method).unwrap();
            assert!(!c.unestimated);
            let costs: Vec<f64> = c
                .sites
                .iter()
                .filter_map(|s| s.estimate.as_ref().map(|e| e.total_cost_per_t))
                .collect();
            assert!(!costs.is_empty());
            assert!(costs.windows(2).all(|w| w[0] <= w[1]), "cheapest first");
            let e = c.sites[0].estimate.clone().unwrap();
            println!(
                "{method:?} region {n}: {:.0} silver/t, coal {:.2} t/t, {:?}",
                e.total_cost_per_t, e.coal_t_per_t, e.costs
            );
            if cheapest.as_ref().is_none_or(|b| e.total_cost_per_t < b.0) {
                cheapest = Some((e.total_cost_per_t, e, n));
            }
        }
        println!("{method:?}: two regions in {:?}", started.elapsed());
        let (_, e, _) = cheapest.unwrap();
        let sum: f64 = e.costs.values().sum();
        assert!((sum - e.total_cost_per_t).abs() < 1e-6 * sum);
        assert!(
            e.legs
                .iter()
                .any(|l| l.material == "nitric_acid" && l.outgoing)
        );
        match method {
            NitricMethod::Retort => {
                for key in ["raw:nitre", "raw:sulfuric_acid", "fuel:coal"] {
                    assert!(e.costs.contains_key(key), "{key}");
                }
                assert!((0.2..2.0).contains(&e.coal_t_per_t), "{}", e.coal_t_per_t);
            }
            NitricMethod::Oxidation => {
                assert!(e.costs.contains_key("raw:ammonia"));
                assert_eq!(e.coal_t_per_t, 0.0);
            }
        }
    }
    // Comparing changes nothing.
    assert_eq!(world.save_json().unwrap(), before);
    let mut eco = chemifacta_economy::Economy::new(12).unwrap();
    eco.credit(LedgerCategory::Sale, 800_000_000, "HP1e-2 capital")
        .unwrap();
    let bare = World::new(PlanetConfig::bundled().unwrap(), 0x4641_5431, eco).unwrap();
    let c = bare
        .compare_nitric_sites(HOME_REGION, NitricMethod::Retort)
        .unwrap();
    assert!(c.unestimated && c.sites.iter().all(|s| s.estimate.is_none()));
}
