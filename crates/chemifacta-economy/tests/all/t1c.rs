//! T1c (docs/logistics/T1c.md): the factories' intakes of lake and sea water
//! itself (salt, brine, sea water) follow the water's edge. Every day the
//! lot leaves from the day's shore point of the water body (the public
//! map's salt terminal), or, for brine, from an end of a brine pipeline the
//! player built when that end lies at the water (under it or within one
//! terrain step of it). Nothing new is saved: the rule is applied every day,
//! so a save from before T1c follows it from the day after it is loaded.
//! Fresh-water intakes keep the T1b.1 rule (and their saved point).
//!
//! The region is region 1 of the standard planet seed (8141, BAL4 4.1 and
//! BAL5 6): its salt lake rises 1 mm around day 25 and covers the first
//! shore point (node 12961); the shore point moves to 12963. Before T1c the
//! sulfate (Leblanc) factory's salt kept leaving from 12961 and stopped
//! (`road_flooded`) for the rest of the year (BAL5.md 6.3).
use chemifacta_economy::{
    Economy, LedgerCategory, LedgerRegion,
    regional::{FactoryReason, *},
};
use chemifacta_industry::{Material, public::PublicScenario, scenario::fully_surveyed_knowledge};
use chemifacta_logistics::{LinkId, NodeId, TransportMode};
use chemifacta_process::soda::{SodaRoute, SodaSettings};
use chemifacta_world::{Position, Region, WaterLiters};
use std::collections::BTreeSet;

const SEED: u64 = 8141;
/// A lot dispatched on a day: cargo, start, end and links.
type Sent = (String, NodeId, NodeId, Vec<LinkId>);

fn surveyed() -> Region {
    let mut region = Region::generate(SEED).unwrap();
    for report in fully_surveyed_knowledge(&region).unwrap().reports() {
        region.apply_survey(report.clone()).unwrap();
    }
    region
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
        let mut account = Economy::new(99).unwrap();
        account
            .credit(LedgerCategory::Sale, 100_000_000, "T1c test capital")
            .unwrap();
        Self {
            region,
            runtime,
            account,
        }
    }
    fn topology(&self) -> PublicScenario {
        PublicScenario::build(&self.region, self.region.knowledge()).unwrap()
    }
    fn shore(&self) -> NodeId {
        *self.topology().shores.values().next().unwrap()
    }
    fn city(&self) -> NodeId {
        let city = self.region.truth().cities()[0].position;
        self.topology()
            .network
            .nodes()
            .values()
            .find(|n| n.position == city)
            .unwrap()
            .id
    }
    fn shore_site(&self) -> NodeId {
        *self.topology().shore_sites.values().next().unwrap()
    }
    fn build(&mut self, site: NodeId, route: SodaRoute) -> u64 {
        self.runtime
            .build_intake_in(
                &mut self.region,
                site,
                route,
                SodaSettings::default(),
                FactorySize::Pilot,
                1.0,
                None,
                &mut self.account,
                LedgerRegion::HOME,
            )
            .unwrap()
    }
    /// One day; returns the report and the lots dispatched that day (their
    /// cargo, start, end and links).
    fn advance(&mut self) -> (RegionalDayReport, Vec<Sent>) {
        let before: BTreeSet<u64> = self
            .runtime
            .logistics()
            .shipments()
            .keys()
            .copied()
            .collect();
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
        let mut sent = Vec::new();
        // Lots still on their way after the day (a one-day lot has left the
        // books already; the multi-day ones show where they started).
        for (id, s) in self.runtime.logistics().shipments() {
            if !before.contains(id) {
                let r = &s.quote.request;
                sent.push((
                    r.cargo.clone(),
                    r.from,
                    r.to,
                    s.quote.legs.iter().map(|l| l.link).collect(),
                ));
            }
        }
        (report, sent)
    }
    fn level(&self) -> u32 {
        self.region
            .truth()
            .terrain()
            .lake_geometry(self.region.lake_water_projection())
            .unwrap()
            .surface_elevation_mm
    }
    fn elevation(&self, node: NodeId) -> u32 {
        let terrain = self.region.truth().terrain();
        let position = self.runtime.logistics().network().nodes()[&node].position;
        terrain
            .elevation_mm(terrain.cell_at(position).unwrap())
            .unwrap()
    }
    /// Pump brine out at the lake's centre until it is below `level` mm.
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
/// A reason for a day without production that is not a shortage: a lot on
/// its way (a route that became a day longer) or one that arrived after
/// the day's production.
fn transient(reason: &FactoryReason) -> bool {
    matches!(
        reason,
        FactoryReason::InTransit { .. } | FactoryReason::ArrivedToday { .. }
    )
}

#[test]
fn a_sulfate_factory_runs_every_day_of_the_year_after_the_lake_rises() {
    let mut game = Game::new();
    let first = game.shore();
    // At the lake shore's site (1 km inland, BAL5 6) and at the city.
    let shore_plant = game.build(game.shore_site(), SodaRoute::Leblanc);
    let city_plant = game.build(game.city(), SodaRoute::Leblanc);
    // SALT1b-2 (decision 2): their salt is the city merchant's, not pure NaCl
    // taken at the shore; its start does not follow the water.
    let merchant = game.city();
    for id in [shore_plant, city_plant] {
        let salt = feed(&game.runtime, id, Material::Salt);
        assert_eq!(salt.source.node, merchant);
        assert_eq!(salt.source.origin, chemifacta_industry::Origin::Public);
    }
    let mut produced = [0u64; 2];
    let mut idle = [0u64; 2];
    let mut moved = None;
    let mut salt_lots = 0;
    for day in 1..=360u64 {
        // The day orders on the map of the water it starts with.
        let shore = game.shore();
        if shore != first && moved.is_none() {
            moved = Some(day);
        }
        for id in [shore_plant, city_plant] {
            let port = &feed(&game.runtime, id, Material::Salt).port.clone();
            assert_eq!(
                game.runtime.feed_start(&game.region, id, port).unwrap(),
                merchant,
                "day {day}"
            );
        }
        let (report, sent) = game.advance();
        // Every salt lot still on its way left from the merchant.
        for (cargo, from, _, _) in &sent {
            if cargo == Material::Salt.cargo() {
                assert_eq!(*from, merchant, "day {day}");
                salt_lots += 1;
            }
        }
        for (i, id) in [shore_plant, city_plant].into_iter().enumerate() {
            if report.produced.contains(&id) {
                produced[i] += 1;
                continue;
            }
            let reasons = report.factories[&id].reasons();
            assert!(
                !reasons
                    .iter()
                    .any(|r| matches!(r, FactoryReason::RoadFlooded { .. })),
                "day {day} factory {id}: {reasons:?}"
            );
            // After the start-up, only a lot whose route became longer that
            // day keeps the factory waiting (one day).
            if day > 3 {
                assert!(reasons.iter().all(transient), "day {day}: {reasons:?}");
                idle[i] += 1;
            }
        }
    }
    // The lake rose and the shore point moved within the first month.
    let moved = moved.expect("the shore point moved");
    assert!(moved <= 30, "{moved}");
    assert!(game.elevation(first) < game.level());
    println!("shore moved on day {moved}; salt lots seen on their way: {salt_lots}");
    // Every day of the year but the start-up and the day(s) a route grew
    // longer (BAL5 6.3 before T1c: about 21 days of 360).
    for i in 0..2 {
        assert!(produced[i] + 3 + idle[i] >= 360, "{produced:?} {idle:?}");
        assert!(idle[i] <= 4, "{idle:?}");
        assert!(produced[i] >= 353, "{produced:?}");
    }
}

#[test]
fn brine_comes_from_the_shore_or_a_pipe_end_at_the_water() {
    let mut game = Game::new();
    let first = game.shore();
    let site = game.city();
    let solvay = game.build(site, SodaRoute::Solvay);
    // The source terminal is the lake's survey point (a public intake pipe
    // to the shore); the daily lot now leaves at the water's edge.
    let ports: Vec<String> = game.runtime.factories()[&solvay]
        .feeds
        .iter()
        .filter(|f| f.material == Material::Brine)
        .map(|f| f.port.clone())
        .collect();
    assert_eq!(ports.len(), 2);
    let survey = feed(&game.runtime, solvay, Material::Brine).source.node;
    assert_ne!(survey, first);
    let starts = |game: &Game| -> Vec<NodeId> {
        ports
            .iter()
            .map(|p| game.runtime.feed_start(&game.region, solvay, p).unwrap())
            .collect()
    };
    assert_eq!(starts(&game), [first, first]);
    game.advance();
    // A brine pipeline from the first shore point to the city.
    let pipe = game
        .runtime
        .build_line(
            &game.region,
            LineKind::Pipeline,
            Some("brine"),
            first,
            site,
            &mut game.account,
            LedgerRegion::HOME,
        )
        .unwrap();
    let pipe_links: BTreeSet<LinkId> = game.runtime.lines()[&pipe].links.iter().copied().collect();
    // The route a lot of `port` leaving at `from` takes tomorrow.
    let route = |game: &Game, from: NodeId| -> Vec<LinkId> {
        let mut request = feed(&game.runtime, solvay, Material::Brine)
            .route
            .request
            .clone();
        request.from = from;
        game.runtime
            .freight_network(&game.region)
            .unwrap()
            .route(game.runtime.logistics().catalog(), &request)
            .unwrap()
            .legs
            .iter()
            .map(|l| l.link)
            .collect()
    };
    // Until the lake covers the pipe's end, and after: the brine comes
    // through the pipe from its end (under the water it is still an intake).
    let mut covered = 0;
    for day in 1..=60 {
        assert_eq!(starts(&game), [first, first], "day {day}");
        let links = route(&game, first);
        assert!(pipe_links.iter().all(|l| links.contains(l)), "day {day}");
        if game.elevation(first) < game.level() {
            covered += 1;
            assert_ne!(game.shore(), first);
        }
        game.advance();
    }
    assert!(covered > 0, "the lake did not cover the first shore point");
    assert!(game.runtime.factories()[&solvay].produced_days > 50);
    assert!(game.runtime.line_flows()[&pipe].cargo_grams > 0);
    // When the water falls more than one step (250 m) away from the pipe's
    // end, the brine is taken at the day's shore point and carried to the
    // end over the network (the end stays on the map by a cart road from
    // the shore point), then through the pipe.
    let terrain = game.region.truth().terrain();
    let cell = terrain
        .cell_at(game.runtime.logistics().network().nodes()[&first].position)
        .unwrap();
    let lowest_neighbour = [(1i64, 0i64), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .filter_map(|(dx, dz)| {
            terrain.elevation_mm(chemifacta_world::Cell {
                x: (i64::from(cell.x) + dx) as u32,
                z: (i64::from(cell.z) + dz) as u32,
            })
        })
        .min()
        .unwrap()
        .min(game.elevation(first));
    game.lower_lake_below(lowest_neighbour);
    let shore = game.shore();
    assert_ne!(shore, first);
    assert!(lowest_neighbour > game.level());
    assert_eq!(starts(&game), [shore, shore]);
    // A cart road joins the pipe's end to the day's shore point.
    let open = game.runtime.freight_network(&game.region).unwrap();
    let road = open
        .links()
        .values()
        .find(|l| {
            l.mode == TransportMode::Road
                && ((l.a, l.b) == (first, shore) || (l.a, l.b) == (shore, first))
        })
        .expect("a cart road from the shore point to the pipe's end")
        .id;
    // The brine reaches the pipe's end over the open network, then goes
    // through the pipe. Here the public intake pipes (from the lake's
    // survey point to each day's shore point, kept under the water since
    // T1b) join the shore point to the end and are cheaper than the cart
    // road; without them the cart road is the way.
    let links = route(&game, shore);
    assert!(pipe_links.iter().all(|l| links.contains(l)));
    let network = game.runtime.logistics().network();
    let first_pipe = links.iter().position(|l| pipe_links.contains(l)).unwrap();
    let joined = &network.links()[&links[first_pipe]];
    assert!(joined.a == first || joined.b == first);
    let public_pipes: BTreeSet<LinkId> = network
        .links()
        .values()
        .filter(|l| l.mode == TransportMode::Pipeline && !pipe_links.contains(&l.id))
        .map(|l| l.id)
        .collect();
    let mut request = feed(&game.runtime, solvay, Material::Brine)
        .route
        .request
        .clone();
    request.from = shore;
    let by_road = open
        .route_avoiding(
            game.runtime.logistics().catalog(),
            &request,
            &Default::default(),
            &public_pipes,
        )
        .unwrap();
    assert_eq!(by_road.legs[0].link, road);
    assert!(
        pipe_links
            .iter()
            .all(|l| by_road.legs.iter().any(|g| g.link == *l))
    );
    let before = game.runtime.factories()[&solvay].produced_days;
    for _ in 0..3 {
        game.advance();
    }
    assert!(game.runtime.factories()[&solvay].produced_days > before);
}

#[test]
fn a_save_from_before_t1c_follows_the_water_from_the_next_day() {
    // The rule is not saved: a runtime saved before the lake rises and
    // loaded again runs exactly like one that was never saved.
    let mut kept = Game::new();
    let id = kept.build(kept.shore_site(), SodaRoute::Leblanc);
    for _ in 0..10 {
        kept.advance();
    }
    let bytes = kept.runtime.save_json().unwrap();
    let mut loaded = Game {
        runtime: RegionalIndustry::load_json(&bytes, &kept.region).unwrap(),
        region: kept.region.clone(),
        account: kept.account.clone(),
    };
    for _ in 0..30 {
        kept.advance();
        let (report, _) = loaded.advance();
        assert!(
            !report.factories[&id]
                .reasons()
                .iter()
                .any(|r| matches!(r, FactoryReason::RoadFlooded { .. }))
        );
    }
    assert_ne!(
        loaded.shore(),
        feed(&loaded.runtime, id, Material::Salt).source.node
    );
    assert_eq!(
        kept.runtime.save_json().unwrap(),
        loaded.runtime.save_json().unwrap()
    );
    assert_eq!(kept.account, loaded.account);
    assert!(loaded.runtime.factories()[&id].produced_days >= 34);
}
