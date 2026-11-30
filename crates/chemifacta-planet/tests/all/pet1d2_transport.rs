//! PET1d-2 planet-layer tests: crude and the petroleum products between
//! regions (docs/design/pet1d-refinery.md 「PET1d.1 と PET1d-2」 6), with
//! conservation, saves on the way and the location comparison checked against
//! the haulage a game really pays.
use crate::elec2d_works::{Chains, audits, item_kg, step, wet_site, works_of};
use crate::pet1d_refinery::{chamber_acid, record, refinery_input, refinery_world};
use chemifacta_economy::{
    Ware,
    regional::{
        ShipmentSource,
        works::{self, CrudeSource, Cut, RefineryInput},
    },
};
use chemifacta_logistics::Container;
use chemifacta_planet::*;
use chemifacta_world::{CrudeFamily, Mineral, Position};

fn route(
    world: &World,
    from: RegionNumber,
    to: RegionNumber,
    source: &ShipmentSource,
) -> RouteKind {
    [RouteKind::Road, RouteKind::Sea]
        .into_iter()
        .find(|&k| world.quote_shipment(from, to, k, source, 100.0).is_ok())
        .expect("a route")
}

fn item(name: &str) -> ShipmentSource {
    ShipmentSource::WorksItem { item: name.into() }
}

fn tank_grams(world: &World, n: RegionNumber, well: u64) -> u64 {
    world
        .region(n)
        .unwrap()
        .industry()
        .petroleum_works()
        .tanks()
        .get(&well)
        .map_or(0, |t| t.grams)
}

fn days_until_arrival(world: &mut World, chains: &Chains, days: u64) {
    for _ in 0..days {
        step(world, chains);
        audits(world);
    }
}

#[test]
fn crude_and_oil_products_travel_between_regions() {
    let (mut world, mut chains, w) = refinery_world();
    while tank_grams(&world, 2, w) < 4_000_000 {
        step(&mut world, &chains);
    }
    // A tank's crude goes as the item of its region and family, in barrels,
    // hauled to the city first.
    let tank = ShipmentSource::CrudeTank { well: w };
    let kind = route(&world, 2, HOME_REGION, &tank);
    let quote = world
        .quote_shipment(2, HOME_REGION, kind, &tank, 3000.0004)
        .unwrap();
    let crude = works::crude_item(2, CrudeFamily::Paraffinic).unwrap();
    assert_eq!(quote.cargo, crude);
    assert_eq!(
        world.analysed_crude_families(2).unwrap(),
        [CrudeFamily::Paraffinic]
    );
    assert!(
        world
            .analysed_crude_families(HOME_REGION)
            .unwrap()
            .is_empty()
    );
    assert_eq!(quote.container, Container::Barrel);
    assert_eq!(quote.amount_grams, 3_000_000);
    assert!(quote.days >= 1 && quote.haul_silver > 0 && quote.cost_silver > quote.haul_silver);
    let before = tank_grams(&world, 2, w);
    let funds = world.economy().funds();
    world.send(2, HOME_REGION, kind, tank, 3000.0004).unwrap();
    assert_eq!(tank_grams(&world, 2, w), before - 3_000_000);
    assert_eq!(funds - world.economy().funds(), quote.cost_silver);
    audits(&world);
    assert!(
        world
            .region(2)
            .unwrap()
            .industry()
            .petroleum_balanced(world.region(2).unwrap().region())
    );
    // Saved on the way, it arrives the same, byte for byte.
    let bytes = world.save_json().unwrap();
    let mut loaded = World::load_json(&bytes).unwrap();
    assert_eq!(loaded.save_json().unwrap(), bytes);
    assert_eq!(item_kg(&world, HOME_REGION, crude), 0.0);
    days_until_arrival(&mut world, &chains, quote.days);
    for _ in 0..quote.days {
        step(&mut loaded, &chains);
    }
    assert_eq!(loaded.save_json().unwrap(), world.save_json().unwrap());
    assert!((item_kg(&world, HOME_REGION, crude) - 3000.0).abs() < 1e-6);

    // At home: the Glover chamber's acid, region 2's caustic soda and the
    // home coal; the brought crude is refined as its family.
    let caustic = item(works::CAUSTIC_SODA);
    let kind_back = route(&world, 2, HOME_REGION, &caustic);
    let kg = item_kg(&world, 2, works::CAUSTIC_SODA).min(40.0);
    let days = world
        .quote_shipment(2, HOME_REGION, kind_back, &caustic, kg)
        .unwrap()
        .days;
    world.send(2, HOME_REGION, kind_back, caustic, kg).unwrap();
    chamber_acid(&mut world, &chains, true, 100.0);
    let coal = world
        .region(HOME_REGION)
        .unwrap()
        .region()
        .truth()
        .deposits()
        .iter()
        .find(|d| d.mineral == Mineral::Coal)
        .unwrap()
        .id;
    let mine = world.build_mine(HOME_REGION, coal, 2_000_000).unwrap();
    world
        .with_region(HOME_REGION, |_, industry, _| {
            industry.set_mine_output(mine, chemifacta_economy::regional::mine::MineOutput::Lots)?;
            Ok(())
        })
        .unwrap();
    chains.add_mine(HOME_REGION, mine);
    days_until_arrival(&mut world, &chains, days + 3);
    let site = wet_site(&world, HOME_REGION);
    let input = RefineryInput {
        source: CrudeSource::Stored {
            origin: 2,
            family: CrudeFamily::Paraffinic,
        },
        ..refinery_input(CrudeSource::RetortOil)
    };
    let held = item_kg(&world, HOME_REGION, crude);
    let plant = world
        .build_refinery(HOME_REGION, site, 1_000_000, &input)
        .unwrap();
    step(&mut world, &chains);
    audits(&world);
    let r = record(&world, HOME_REGION, plant);
    println!("home refinery on brought crude: {r:?}");
    assert!(r.crude_kg == 1000.0 && r.lamp_passes && r.burning_point_k.is_some());
    assert!((item_kg(&world, HOME_REGION, crude) - (held - 1000.0)).abs() < 1e-6);

    // The products go back: lamp oil, naphtha and heavy oil in barrels, wax
    // in sacks; they arrive and sell.
    let mut sent = Vec::new();
    let mut longest = 0;
    for (name, container) in [
        (works::LAMP_OIL, Container::Barrel),
        (works::NAPHTHA, Container::Barrel),
        (works::HEAVY_OIL, Container::Barrel),
        (works::PARAFFIN_WAX, Container::Sack),
    ] {
        let source = item(name);
        let have = item_kg(&world, HOME_REGION, name);
        assert!(have > 1.0, "{name}");
        let amount = (have - 0.5).floor();
        let kind = route(&world, HOME_REGION, 2, &source);
        let quote = world
            .quote_shipment(HOME_REGION, 2, kind, &source, amount)
            .unwrap();
        assert_eq!(quote.container, container, "{name}");
        let there = item_kg(&world, 2, name);
        world.send(HOME_REGION, 2, kind, source, amount).unwrap();
        longest = longest.max(quote.days);
        sent.push((name, amount, there));
        audits(&world);
    }
    // Pause the home refinery so that nothing more is made on the way.
    world.pause_works(HOME_REGION, plant).unwrap();
    let on_the_way = world.save_json().unwrap();
    assert_eq!(
        World::load_json(&on_the_way).unwrap().save_json().unwrap(),
        on_the_way
    );
    days_until_arrival(&mut world, &chains, longest);
    for (name, amount, there) in sent {
        // Region 2's own refinery is not built here, so only the arrivals
        // add to its stock.
        assert!(
            (item_kg(&world, 2, name) - there - amount).abs() < 1e-6,
            "{name}: {} {there} {amount}",
            item_kg(&world, 2, name)
        );
    }
    for ware in [Ware::LampOil, Ware::ParaffinWax, Ware::Naphtha] {
        let sale = world.quote_ware(2, ware).unwrap();
        assert!(sale.amount > 0);
        world.sell_ware(2, ware).unwrap();
        audits(&world);
    }
}

/// The site of a comparison nearest `to` among those with an estimate.
fn nearest(c: &PetroleumComparison, to: Position) -> (Position, PetroleumEstimate) {
    let distance = |a: Position| {
        (f64::from(a.x_m) - f64::from(to.x_m)).hypot(f64::from(a.z_m) - f64::from(to.z_m))
    };
    c.sites
        .iter()
        .filter_map(|s| s.estimate.clone().map(|e| (s.position, e)))
        .min_by(|a, b| distance(a.0).total_cmp(&distance(b.0)))
        .unwrap()
}

#[test]
fn refining_at_the_field_stays_cheaper_with_the_real_haulage() {
    let (world, chains, w) = refinery_world();
    let comparison = world.compare_lamp_oil_sites(2).unwrap();
    let well = world
        .region(2)
        .unwrap()
        .industry()
        .petroleum_works()
        .wells()[&w]
        .position;
    let city = world.region(2).unwrap().region().truth().cities()[0].position;
    let transport = |e: &PetroleumEstimate| -> f64 {
        e.costs
            .iter()
            .filter(|(k, _)| k.starts_with("transport:"))
            .map(|(_, v)| *v)
            .sum()
    };
    let places = [
        ("near the field", nearest(&comparison, well)),
        ("near the city", nearest(&comparison, city)),
    ];
    // The same day at each site, from the same state: the materials' haul
    // and the lamp oil's haul to the city market, per tonne of lamp oil.
    let mut paid = Vec::new();
    for (name, (position, estimate)) in &places {
        let mut here = world.clone();
        let input = RefineryInput {
            cuts: vec![Cut::Naphtha, Cut::Kerosene, Cut::Heavy],
            press_wax: false,
            ..refinery_input(CrudeSource::Tank(w))
        };
        let plant = here
            .build_refinery(2, *position, 2_000_000, &input)
            .unwrap();
        step(&mut here, &chains);
        let r = record(&here, 2, plant);
        assert_eq!(r.limit, None, "{name}: {r:?}");
        let haul = works_of(&here, 2, plant).last.unwrap().haul_silver;
        let sale = here.ware_sale_freight(2, Ware::LampOil).unwrap();
        let per_t = (haul + sale) as f64 / (r.lamp_oil_kg / 1000.0);
        println!(
            "{name} {position:?}: paid {haul} + {sale} silver = {per_t:.0}/t; estimated haul {:.0}/t",
            transport(estimate)
        );
        paid.push((per_t, transport(estimate)));
        audits(&here);
    }
    assert!(paid[0].1 < paid[1].1, "estimate {paid:?}");
    assert!(paid[0].0 < paid[1].0, "paid {paid:?}");

    // Between regions the same holds: the crude for a tonne of lamp oil
    // costs more to send than the tonne of lamp oil.
    let mut here = world.clone();
    let site = places[0].1.0;
    let plant = here
        .build_refinery(2, site, 2_000_000, &refinery_input(CrudeSource::Tank(w)))
        .unwrap();
    step(&mut here, &chains);
    let r = record(&here, 2, plant);
    let crude_per_lamp = r.crude_kg / r.lamp_oil_kg;
    let tank = ShipmentSource::CrudeTank { well: w };
    let lamp = item(works::LAMP_OIL);
    for _ in 0..30 {
        if tank_grams(&here, 2, w) as f64 >= 1000.0 * crude_per_lamp * 1000.0 {
            break;
        }
        step(&mut here, &chains);
    }
    let kind = route(&here, 2, HOME_REGION, &lamp);
    let crude = here
        .quote_shipment(2, HOME_REGION, kind, &tank, 1000.0 * crude_per_lamp)
        .unwrap();
    let oil = here
        .quote_shipment(2, HOME_REGION, kind, &lamp, 1000.0)
        .unwrap();
    println!(
        "to home: crude {:.0} kg {} silver ({} days); lamp oil 1000 kg {} silver ({} days)",
        1000.0 * crude_per_lamp,
        crude.cost_silver,
        crude.days,
        oil.cost_silver,
        oil.days
    );
    assert_eq!(crude.days, oil.days);
    assert!(crude.cost_silver as f64 > 1.5 * oil.cost_silver as f64);
}

/// PET1d-2.1: the home region, which has no oil, compares a refinery on
/// region 2's analysed crude, with the freight and the days between them;
/// the crude's haul it estimates is what sending that crude costs.
#[test]
fn the_comparison_takes_another_regions_crude_at_its_real_freight() {
    let (mut world, chains, w) = refinery_world();
    let comparison = world.compare_lamp_oil_sites(HOME_REGION).unwrap();
    assert!(comparison.other_regions && comparison.unestimated.is_none());
    let (position, best) = comparison
        .sites
        .iter()
        .find_map(|s| s.estimate.clone().map(|e| (s.position, e)))
        .unwrap();
    assert_eq!(best.source_region, 2);
    assert_eq!(best.family, Some(CrudeFamily::Paraffinic));
    // Region 2's own comparison takes only its own crude.
    let there = world.compare_lamp_oil_sites(2).unwrap();
    assert!(!there.other_regions);
    assert!(
        there
            .sites
            .iter()
            .filter_map(|s| s.estimate.as_ref())
            .all(|e| e.source_region == 2 && e.transit_days == 0)
    );
    while tank_grams(&world, 2, w) < 2_000_000 {
        step(&mut world, &chains);
    }
    let leg = best
        .legs
        .iter()
        .find(|l| l.material == "crude_oil")
        .unwrap();
    let tank = ShipmentSource::CrudeTank { well: w };
    let kind = route(&world, 2, HOME_REGION, &tank);
    let sent = world
        .quote_shipment(2, HOME_REGION, kind, &tank, 1000.0)
        .unwrap();
    assert_eq!(best.transit_days, sent.days);
    // The leg: the crude for a tonne of lamp oil, to its region's city,
    // between the regions and on to the site.
    let estimated_per_kg = leg.cost_per_t / leg.kg_per_t;
    let sent_per_kg = sent.cost_silver as f64 / 1000.0;
    println!(
        "home compare {position:?}: crude leg {estimated_per_kg:.2} silver/kg over {:.0} km, {} days; sending 1 t {sent_per_kg:.2} silver/kg",
        leg.km, best.transit_days
    );
    assert!(
        estimated_per_kg > sent_per_kg * 0.98 && estimated_per_kg < sent_per_kg * 1.1,
        "{estimated_per_kg} {sent_per_kg}"
    );
}
