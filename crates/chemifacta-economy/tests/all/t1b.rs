//! T1b (docs/logistics/T1b.md, T1.md 7): a land route under the water of the
//! day. When the salt lake rises over a road (or a built wagonway), freight
//! cannot take it that day; the daily choice of routes avoids it, pipelines
//! still run under water, and the road opens again when the water falls.
//! A factory built late and one built early at the same site route over the
//! same network on the same day, so they pay the same fare.
//!
//! The region is region 1 of the standard planet seed (8141, the salt basin
//! of BAL4 4.1/4.3): its lake rises 1 mm within the first month and covers
//! the first shore point (and the road from it toward the city).
use chemifacta_economy::{Economy, LedgerCategory, LedgerRegion, regional::*};
use chemifacta_industry::{Material, public::PublicScenario, scenario::fully_surveyed_knowledge};
use chemifacta_logistics::{FreightRequest, LinkId, NodeId, TransportMode, WaterSurface};
use chemifacta_process::soda::{SodaRoute, SodaSettings};
use chemifacta_world::{Position, Region, WaterLiters};

const SEED: u64 = 8141;

fn surveyed() -> Region {
    let mut region = Region::generate(SEED).unwrap();
    for report in fully_surveyed_knowledge(&region).unwrap().reports() {
        region.apply_survey(report.clone()).unwrap();
    }
    region
}
fn capital() -> Economy {
    let mut account = Economy::new(99).unwrap();
    account
        .credit(LedgerCategory::Sale, 100_000_000, "T1b test capital")
        .unwrap();
    account
}
fn city(region: &Region) -> NodeId {
    let topology = PublicScenario::build(region, region.knowledge()).unwrap();
    let city = region.truth().cities()[0].position;
    topology
        .network
        .nodes()
        .values()
        .find(|n| n.position == city)
        .unwrap()
        .id
}
/// The shore point of the lake on the day the region is generated.
fn first_shore(region: &Region) -> NodeId {
    *PublicScenario::build(region, region.knowledge())
        .unwrap()
        .shores
        .values()
        .next()
        .unwrap()
}
struct Game {
    region: Region,
    runtime: RegionalIndustry,
    account: Economy,
}
impl Game {
    fn new() -> Self {
        let mut region = surveyed();
        let runtime = RegionalIndustry::new(&mut region).unwrap();
        Self {
            region,
            runtime,
            account: capital(),
        }
    }
    fn build_city_factory(&mut self) -> u64 {
        let site = city(&self.region);
        self.runtime
            .build_intake_in(
                &mut self.region,
                site,
                SodaRoute::Solvay,
                SodaSettings::default(),
                FactorySize::Pilot,
                1.0,
                None,
                &mut self.account,
                LedgerRegion::HOME,
            )
            .unwrap()
    }
    fn advance(&mut self) -> RegionalDayReport {
        let report = self
            .runtime
            .advance_day(&mut self.region, &mut self.account)
            .unwrap();
        assert!(
            self.runtime
                .conservation_audit(&self.region)
                .unwrap()
                .balanced
        );
        report
    }
    /// Today's water: the lake projection and the sea (the economy's rule).
    fn water(&self) -> WaterSurface {
        let terrain = self.region.truth().terrain();
        let lake = terrain
            .lake_geometry(self.region.lake_water_projection())
            .unwrap()
            .surface_elevation_mm;
        WaterSurface::new(std::iter::once(lake).chain(terrain.sea_level_mm()))
    }
    fn level(&self) -> u32 {
        self.water().levels_mm()[0]
    }
    /// The cost (µ silver) and links of `request` over the region's freight
    /// network of today (what the next dispatch and a new quote route over).
    fn route(&self, request: &FreightRequest) -> (u64, Vec<LinkId>) {
        let quote = self
            .runtime
            .freight_network(&self.region)
            .unwrap()
            .route(self.runtime.logistics().catalog(), request)
            .unwrap();
        (
            quote.cost_microcredits,
            quote.legs.iter().map(|l| l.link).collect(),
        )
    }
    /// Freight (silver) booked for the last advanced day (its ledger rows
    /// carry the economy's day after the booking).
    fn freight_today(&self) -> u64 {
        let day = self.account.day();
        self.account
            .player_view()
            .ledger
            .iter()
            .filter(|e| e.day == day && e.category == LedgerCategory::Transport)
            .map(|e| e.amount.unsigned_abs())
            .sum()
    }
    /// Lower the lake (pump brine out at its centre) until it is below
    /// `level` mm.
    fn lower_lake_below(&mut self, level: u32) {
        let centre = self
            .region
            .truth()
            .terrain()
            .position(self.region.truth().lakes()[0].minimum)
            .unwrap();
        while self.level() >= level {
            self.runtime
                .extract_surface_water(
                    &mut self.region,
                    Position {
                        x_m: centre.x_m,
                        z_m: centre.z_m,
                    },
                    WaterLiters(20_000_000),
                )
                .unwrap();
        }
    }
}
fn feed(runtime: &RegionalIndustry, factory: u64, material: Material) -> &Feed {
    runtime.factories()[&factory]
        .feeds
        .iter()
        .find(|f| f.material == material)
        .unwrap()
}
/// Advance until a land link of `route` is under today's water or gone
/// from today's map; returns the days advanced.
fn until_flooded(game: &mut Game, route: &[LinkId], also: &mut [&mut Game]) -> u64 {
    for days in 1..=60 {
        game.advance();
        for other in also.iter_mut() {
            other.advance();
        }
        let network = game.runtime.logistics().network();
        let wet = network.submerged_links(&game.water());
        if route.iter().any(|l| {
            network
                .links()
                .get(l)
                .is_none_or(|link| link.mode.is_land() && wet.contains(l))
        }) {
            return days;
        }
    }
    panic!("the lake did not reach the route in 60 days");
}

#[test]
fn a_flooded_road_is_avoided_and_a_late_factory_pays_what_an_early_one_pays() {
    let mut early = Game::new();
    let a = early.build_city_factory();
    let level_at_build = early.level();
    let brine = feed(&early.runtime, a, Material::Brine).clone();
    let first: Vec<LinkId> = brine.route.legs.iter().map(|l| l.link).collect();
    let land: Vec<LinkId> = first
        .iter()
        .copied()
        .filter(|l| early.runtime.logistics().network().links()[l].mode != TransportMode::Pipeline)
        .collect();
    assert!(
        first
            .iter()
            .any(|l| early.runtime.logistics().network().links()[l].mode == TransportMode::Road)
    );
    // The same region with no factory until the lake has risen.
    let mut late = Game::new();
    let days = until_flooded(&mut early, &first, &mut [&mut late]);
    assert!(early.level() > level_at_build, "the lake rose");
    assert_eq!(early.level(), late.level());
    // Today's network avoids the flooded road: a longer, dearer brine route.
    let (cost, links) = early.route(&brine.route.request);
    assert!(
        cost > brine.route.cost_microcredits,
        "{cost} after {days} days"
    );
    assert!(links.iter().all(|l| !first.contains(l) || {
        early.runtime.logistics().network().links()[l].mode == TransportMode::Pipeline
    }));
    let b = late.build_city_factory();
    // A factory built today plans exactly the route the old one takes.
    for material in [
        Material::Brine,
        Material::Limestone,
        Material::FuelCarbon,
        Material::Water,
        Material::Ammonia,
    ] {
        let (old, new) = (
            feed(&early.runtime, a, material),
            feed(&late.runtime, b, material),
        );
        // PERF3 2-A: the old works keeps its daily recipe while the source
        // stays within the recipe tolerance (0.1 % of the NaCl basis), so its
        // lot may differ from today's new quote by that much; the trip is
        // the same.
        let (o, n) = (&old.route.request, &new.route.request);
        assert_eq!(
            (o.from, o.to, &o.cargo, o.metric),
            (n.from, n.to, &n.cargo, n.metric),
            "{material:?}"
        );
        let (a_g, b_g) = (o.amount.0 as f64, n.amount.0 as f64);
        assert!(
            (a_g - b_g).abs() <= 1e-3 * a_g.max(b_g),
            "{material:?}: {a_g} g / {b_g} g"
        );
        if old.route.request.from == old.route.request.to {
            continue;
        }
        // Both maps route the same lot over the same links at the same fare.
        let (early_cost, early_links) = early.route(o);
        let (late_cost, late_links) = late.route(o);
        assert_eq!(early_cost, late_cost, "{material:?}");
        assert_eq!(early_links, late_links, "{material:?}");
        assert_eq!(new.route.cost_microcredits, late.route(n).0, "{material:?}");
    }
    // The next day both order every port's lot, over the same links at the
    // same fare.
    let (old_day, new_day) = (early.advance(), late.advance());
    let procured = |report: &RegionalDayReport, id: u64| -> Vec<Material> {
        report.factories[&id]
            .feeds
            .iter()
            .filter(|f| f.replenishment == Replenishment::Procured)
            .map(|f| f.material)
            .collect()
    };
    assert_eq!(procured(&old_day, a), procured(&new_day, b));
    assert!(procured(&old_day, a).contains(&Material::Brine));
    // The old works reacts its physically held brine; a newly built one
    // orders today's source mixture. Routes agree; their exact kg can differ.
    assert_eq!(
        old_day.link_flows.keys().collect::<Vec<_>>(),
        new_day.link_flows.keys().collect::<Vec<_>>()
    );
    assert!(early.freight_today() > 0);
    assert!(late.freight_today() > 0);
    // When the water falls, the road opens again (the next day's map): the
    // brine takes the first route at the first fare.
    early.lower_lake_below(level_at_build + 1);
    assert_eq!(
        early.route(&brine.route.request),
        (brine.route.cost_microcredits, first.clone())
    );
    // The next brine order (the port may still hold lots from the long
    // trips: k-day rule) goes the first way. T1c: the lot leaves at the
    // day's shore point (the water's edge), so it takes the land part of
    // that route, not the public intake pipe from the lake's survey point.
    assert!(!land.is_empty() && land.len() < first.len());
    let reopened = (0..3).any(|_| {
        let report = early.advance();
        land.iter().all(|l| report.link_flows.contains_key(l))
    });
    assert!(reopened);
}

#[test]
fn pipelines_run_under_the_lake_and_a_flooded_wagonway_stays_but_is_closed() {
    let mut game = Game::new();
    let a = game.build_city_factory();
    let (shore, site) = (first_shore(&game.region), city(&game.region));
    // A brine pipeline from the first shore point, and a short wagonway on
    // the shore that the rising lake will cover.
    let pipe = game
        .runtime
        .build_line(
            &game.region,
            LineKind::Pipeline,
            Some("brine"),
            shore,
            site,
            &mut game.account,
            LedgerRegion::HOME,
        )
        .unwrap();
    let road_from_shore = game
        .runtime
        .logistics()
        .network()
        .links()
        .values()
        .find(|l| {
            l.mode == TransportMode::Road && (l.a == shore || l.b == shore) && l.trace.len() == 2
        })
        .unwrap()
        .clone();
    let other = if road_from_shore.a == shore {
        road_from_shore.b
    } else {
        road_from_shore.a
    };
    let wagonway = game
        .runtime
        .build_line(
            &game.region,
            LineKind::Wagonway,
            None,
            other,
            shore,
            &mut game.account,
            LedgerRegion::HOME,
        )
        .unwrap();
    let wagon_links = game.runtime.lines()[&wagonway].links.clone();
    let level_at_build = game.level();
    let days = until_flooded(&mut game, &wagon_links, &mut []);
    // The wagonway is not removed or repaired: it stays, closed today.
    assert!(game.runtime.lines().contains_key(&wagonway));
    let open = game.runtime.freight_network(&game.region).unwrap();
    assert!(
        wagon_links.iter().all(|l| !open.links().contains_key(l)),
        "{days}"
    );
    assert!(
        wagon_links
            .iter()
            .all(|l| game.runtime.logistics().network().links().contains_key(l))
    );
    // The pipeline (and the public intake pipe to its shore end) runs under
    // the lake: the brine still comes through it.
    let pipe_links = game.runtime.lines()[&pipe].links.clone();
    assert!(pipe_links.iter().all(|l| open.links().contains_key(l)));
    let request = feed(&game.runtime, a, Material::Brine)
        .route
        .request
        .clone();
    let (_, route) = game.route(&request);
    assert!(pipe_links.iter().all(|l| route.contains(l)));
    for _ in 0..3 {
        game.advance();
    }
    assert!(game.runtime.line_flows()[&pipe].cargo_grams > 0);
    assert!(game.runtime.factories()[&a].produced_days > 0);
    // When the water falls, the wagonway opens again.
    game.lower_lake_below(level_at_build + 1);
    let open = game.runtime.freight_network(&game.region).unwrap();
    assert!(wagon_links.iter().all(|l| open.links().contains_key(l)));
}

#[test]
fn flooded_days_are_deterministic_and_survive_a_save() {
    let mut game = Game::new();
    game.build_city_factory();
    let first: Vec<LinkId> = {
        let a = *game.runtime.factories().keys().next().unwrap();
        feed(&game.runtime, a, Material::Brine)
            .route
            .legs
            .iter()
            .map(|l| l.link)
            .collect()
    };
    until_flooded(&mut game, &first, &mut []);
    // The cache of today's map is not saved: a loaded game continues with
    // exactly the same days and bytes.
    let saved = game.runtime.save_json().unwrap();
    let mut loaded = Game {
        region: game.region.clone(),
        runtime: RegionalIndustry::load_json(&saved, &game.region).unwrap(),
        account: game.account.clone(),
    };
    assert_eq!(loaded.runtime.save_json().unwrap(), saved);
    let mut twin = Game {
        region: game.region.clone(),
        runtime: game.runtime.clone(),
        account: game.account.clone(),
    };
    for _ in 0..4 {
        let (a, b, c) = (game.advance(), loaded.advance(), twin.advance());
        assert_eq!(a.economy, b.economy);
        assert_eq!(a.economy, c.economy);
    }
    assert_eq!(
        game.runtime.save_json().unwrap(),
        loaded.runtime.save_json().unwrap()
    );
    assert_eq!(
        game.runtime.save_json().unwrap(),
        twin.runtime.save_json().unwrap()
    );
    assert_eq!(game.account, loaded.account);
}
