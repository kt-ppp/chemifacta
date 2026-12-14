//! PH1f (docs/process/PH1f.md): the great works played from day 1 of a new
//! game, as the guidance card and the build forms lead a player. Analysis
//! only: no rule or value is changed. A new game is made as the sandbox makes
//! one (economy seed 123, region seed 8141, phase limits on) and run day by
//! day in the real World.
//!
//! ```text
//! cargo run -p chemifacta-planet --release --example ph1f_play -- p1 key=value...
//! cargo run -p chemifacta-planet --release --example ph1f_play -- p2 key=value...
//! ```
//!
//! `p1`: one great work of phase 1. Keys (default first):
//!   work=p1_salt_store|p1_waterworks|p1_infirmary
//!   loan=auto|none   borrow the smallest loan that is left when a building
//!                    or the next days cannot be paid, or never borrow
//!   salt=0.25        the saltworks' design factor (0.1, 0.25, 0.5, 1)
//!   food=2000 starch=1000 glue=2000   the works' kg a day (form defaults)
//!   mine=1 kiln=4 camp=1 charcoal=1   t a day (form defaults)
//!   sell=on|off      sell what the great work no longer needs, each week
//!   issue=10         days between the player's 「置き場から払い出す」
//!   amounts=salt:20000,...   other amounts (kg) than the data's
//!   pause=on|off     pause a facility once its good is complete
//!   days=900 save=<path>   write the world when the work is complete
//!   verbose=on       print each change of the card's next thing to do
//!
//! `adv load=<path> out=<path> days=12`: advance a save with no hand work.
//!
//! `card work=... days=1500 loan=auto|none verbose=on` (PH1g, docs/process/
//! PH1g.md): a player who only does what the guidance card says, with the
//! build forms' defaults (saltworks ×0.25, mine 1 t, lime kiln 4 t on wood
//! without coal, camp and charcoal kiln 1 t, preserving 2000 kg of tubers,
//! starch 1000 kg, glue 2000 kg of hide), an order as large as the works
//! that take it, and no hand issue of a mine's yard.
//!
//! `p2`: a phase-2 great work from a world saved by `p1`:
//!   load=<path> work=p2_capital_windows|p2_iron_bridge|p2_town_sanitation
//!   leftovers=pause|keep   stop phase 1's facilities (and orders=stop|keep
//!                    their daily crop and hide orders) at the start
//!   soda=0.1         the soda factory's design factor (in region 2)
//!   soda_at=2|1|none where 町の衛生's soda works stands
//!   glass=0.5 sand=1 camp=4 lime_mine=1   windows (t a day)
//!   ore=4 lime_mine=2 coal=4 coke=3 pig=1 the iron bridge (t a day)
//!   salt=0.25 wash=improved|washed|traditional kiln=4 soap=1.36 tallow=600
//!                    町の衛生
//!   standing=on      LOG1: standing shipments between regions instead of
//!                    weekly ones by hand (LOG1b: the iron bridge's goods by
//!                    「大事業に要る分だけ送る」, which stops by itself)
use std::collections::BTreeMap;

use chemifacta_economy::{
    Economy, EconomyError, LedgerCategory,
    regional::{
        FactoryDesign, FactoryProduct, FactorySize, FactoryStatus, RegionalError, ShipmentSource,
        mine::MineOutput,
        works::{
            self, FermState, FurnaceFuel, FurnaceInput, GlassInput, KilnForm, KilnFuel, PreMethod,
            SoapInput, WorksKind, delivery::CityGood,
        },
    },
};
use chemifacta_industry::{
    public::PublicScenario, saltworks::SaltworksConditions, scenario::fully_surveyed_knowledge,
};
use chemifacta_logistics::{FreightRequest, Grams, NodeId, RouteMetric};
use chemifacta_planet::*;
use chemifacta_process::soda::{SodaRoute, SodaSettings};
use chemifacta_world::{Mineral, Position};

#[path = "ph1f_play/phase34.rs"]
mod phase34;

type Args = BTreeMap<String, String>;

fn arg<'a>(args: &'a Args, key: &str, default: &'a str) -> &'a str {
    args.get(key).map_or(default, |s| s.as_str())
}
fn num(args: &Args, key: &str, default: f64) -> f64 {
    args.get(key).map_or(default, |s| s.parse().expect(key))
}
fn grams(args: &Args, key: &str, default: f64, unit: f64) -> u64 {
    (num(args, key, default) * unit).round() as u64
}

/// Silver a player keeps back before borrowing (about two weeks of a small
/// works' day).
const RESERVE: u64 = 10_000;

/// A new game as `EconomySession::start` and `configure_transport` make it.
fn new_game() -> World {
    let mut economy = Economy::new(123).unwrap();
    let config = PlanetConfig::bundled().unwrap();
    let mut region = chemifacta_world::Region::generate(8141).unwrap();
    let runtime = chemifacta_economy::regional::RegionalIndustry::new_with(
        &mut region,
        config.hard_water.as_ref(),
        config.town_water.as_ref(),
    )
    .unwrap();
    if !economy.market_view().is_empty() {
        let population = region.truth().cities()[0].population;
        economy.set_market_population(population).unwrap();
    }
    let mut world = World::from_single_region(config, region, runtime, economy).unwrap();
    world.ensure_chemical_markets().unwrap();
    world.adopt_new_methods().unwrap();
    world.start_society_limits().unwrap();
    world
}

struct Player {
    world: World,
    start: u64,
    loan_auto: bool,
    loans: Vec<(u64, &'static str)>,
    min_funds: (u64, u64),
    /// Days on which a facility stood for want of silver.
    unpaid_days: u64,
    built: Vec<String>,
    mines: Vec<(RegionNumber, u64)>,
    manual_issues: u64,
    issue_every: u64,
    sell: bool,
    verbose: bool,
    last_step: String,
    steps: Vec<(u64, String)>,
    sold: BTreeMap<String, u64>,
    /// FOR1: logging camps that moved on, and the days.
    camp_moves: Vec<(u64, u64)>,
}

impl Player {
    fn new(world: World, args: &Args) -> Self {
        let start = world.today();
        let funds = world.economy().funds();
        Self {
            world,
            start,
            loan_auto: arg(args, "loan", "auto") == "auto",
            loans: Vec::new(),
            min_funds: (funds, 0),
            camp_moves: Vec::new(),
            unpaid_days: 0,
            built: Vec::new(),
            mines: Vec::new(),
            manual_issues: 0,
            issue_every: num(args, "issue", 10.0) as u64,
            sell: arg(args, "sell", "on") == "on",
            verbose: arg(args, "verbose", "off") == "on",
            last_step: String::new(),
            steps: Vec::new(),
            sold: BTreeMap::new(),
        }
    }

    fn day(&self) -> u64 {
        self.world.today() - self.start
    }

    fn borrow(&mut self) -> bool {
        if !self.loan_auto {
            return false;
        }
        for kind in ["small", "medium", "long", "large"] {
            if self.world.economy_mut().borrow(kind).is_ok() {
                let day = self.day();
                self.loans.push((day, kind));
                return true;
            }
        }
        false
    }

    /// Money for a building of `cost`: borrow when short.
    fn afford(&mut self, what: &str, cost: u64) -> bool {
        while self.world.economy().funds() < cost + RESERVE {
            if !self.borrow() {
                break;
            }
        }
        let ok = self.world.economy().funds() >= cost;
        if ok {
            self.built
                .push(format!("{what} {cost} (day {})", self.day()));
        } else {
            self.built.push(format!(
                "{what} NOT BUILT: {cost} > {} (day {})",
                self.world.economy().funds(),
                self.day()
            ));
        }
        ok
    }

    fn move_yards(&mut self) {
        let mines = self.mines.clone();
        for (n, id) in mines {
            self.world
                .with_region(n, |_, industry, _| {
                    if industry.mine_yard(id).is_some() || industry.mine_seam_yard(id).is_some() {
                        industry.move_mine_yard_to_depot(id)?;
                    }
                    Ok(())
                })
                .unwrap();
        }
        self.manual_issues += 1;
    }

    /// One day: the player's periodic hand work, then the day.
    fn advance(&mut self) {
        if !self.mines.is_empty() && self.day().is_multiple_of(self.issue_every) {
            self.move_yards();
        }
        if self.world.economy().funds() < RESERVE {
            self.borrow();
        }
        let report = self.world.advance_day().unwrap();
        for region in report.regions.values() {
            for m in &region.camp_moves {
                self.camp_moves.push((report.day, m.distance_m));
            }
        }
        let funds = self.world.economy().funds();
        if funds < self.min_funds.0 {
            self.min_funds = (funds, self.day());
        }
        if self.world.regions().values().any(|r| {
            r.industry().works().values().any(|w| {
                w.reason
                    .is_some_and(|x| format!("{x:?}").contains("OperatingFunds"))
            }) || r
                .industry()
                .factories()
                .values()
                .any(|f| f.enabled && f.status == FactoryStatus::Stopped)
        }) {
            self.unpaid_days += 1;
        }
        if let Some(step) = self
            .world
            .great_work_guidance(&tried_all())
            .unwrap()
            .and_then(|g| g.step)
        {
            let now = format!(
                "{} {} {}",
                step.code.code(),
                step.item,
                step.facility.unwrap_or("-")
            );
            if now != self.last_step {
                if self.verbose {
                    println!("  day {:4}: card: {now}", self.day());
                }
                self.steps.push((self.day(), now.clone()));
                self.last_step = now;
            }
        }
    }

    /// Survey region `n`: the samples' fee, two days, then every deposit and
    /// water is known (as BAL5 does it).
    fn survey(&mut self, n: RegionNumber) {
        let fee = chemifacta_economy::EconomyConfig::bundled()
            .unwrap()
            .survey_fee;
        self.world
            .economy_mut()
            .expense_in(
                LedgerCategory::Survey,
                4 * fee,
                "調査",
                chemifacta_planet::ledger_region(n),
            )
            .unwrap();
        self.advance();
        self.advance();
        let mut fresh = self
            .world
            .config()
            .generate_region(self.world.seed(), n)
            .unwrap();
        for _ in 0..self.world.day() {
            fresh.advance_day().unwrap();
        }
        let knowledge = fully_surveyed_knowledge(&fresh).unwrap();
        self.world
            .with_region(n, |r, industry, _| {
                for report in knowledge.reports() {
                    industry.apply_survey(r, report.clone())?;
                }
                Ok(())
            })
            .unwrap();
    }

    fn city(&self, n: RegionNumber) -> Position {
        self.world.region(n).unwrap().region().truth().cities()[0].position
    }

    fn nodes(&self, n: RegionNumber) -> (NodeId, Option<NodeId>) {
        let state = self.world.region(n).unwrap();
        let topology = PublicScenario::build(state.region(), state.region().knowledge()).unwrap();
        let city = self.city(n);
        let node = topology
            .network
            .nodes()
            .values()
            .find(|v| v.position == city)
            .unwrap()
            .id;
        (node, topology.shore_sites.values().next().copied())
    }

    fn deposit(
        &self,
        n: RegionNumber,
        mineral: Mineral,
    ) -> (chemifacta_world::DepositId, Position) {
        let state = self.world.region(n).unwrap();
        let city = self.city(n);
        let d = state
            .region()
            .truth()
            .deposits()
            .iter()
            .filter(|d| d.mineral == mineral)
            .min_by_key(|d| distance2(d.position, city))
            .unwrap();
        (d.id, d.position)
    }

    /// The woodland nearest the city (where the card points).
    fn woodland(&self, n: RegionNumber, at_least_g: u64) -> Position {
        let region = self.world.region(n).unwrap().region();
        let terrain = region.truth().terrain();
        let half = terrain.spacing_m() / 2;
        let city = self.city(n);
        region
            .forest_cells()
            .unwrap()
            .into_iter()
            .filter(|f| f.woodland_m2 > 0 && f.stock_g >= at_least_g.clamp(1, 20_000_000))
            .filter_map(|f| terrain.position(f.cell))
            .map(|p| Position {
                x_m: p.x_m + half,
                z_m: p.z_m + half,
            })
            .min_by_key(|&p| (distance2(p, city), p.x_m, p.z_m))
            .unwrap()
    }

    // ------------------------------------------------------------ builds

    fn saltworks(&mut self, n: RegionNumber, factor: f64, conditions: SaltworksConditions) -> bool {
        let (city, shore) = self.nodes(n);
        let node = shore.unwrap_or(city);
        let design = FactoryDesign::Saltworks(conditions);
        let quote = self
            .world
            .quote_factory_design(n, node, design.clone(), FactorySize::Pilot, factor, None)
            .unwrap();
        if !self.afford(&format!("saltworks x{factor}"), quote.construction_silver) {
            return false;
        }
        self.world
            .build_factory_design(n, node, design, FactorySize::Pilot, factor, None)
            .unwrap();
        true
    }

    fn mine(&mut self, n: RegionNumber, mineral: Mineral, grams: u64) -> bool {
        let (deposit, _) = self.deposit(n, mineral);
        let quote = self.world.quote_mine(n, deposit, grams).unwrap();
        if !self.afford(&format!("{mineral:?} mine"), quote.construction_silver) {
            return false;
        }
        let id = self.world.build_mine(n, deposit, grams).unwrap();
        // 「掘ったまま」: the kilns, ovens and furnace take whole-ore lots only.
        self.world
            .with_region(n, |_, industry, _| {
                if mineral != Mineral::Hematite && mineral != Mineral::RiverSand {
                    industry.set_mine_output(id, MineOutput::Lots)?;
                }
                Ok(())
            })
            .unwrap();
        self.mines.push((n, id));
        true
    }

    #[allow(clippy::too_many_arguments)]
    fn works(
        &mut self,
        n: RegionNumber,
        kind: WorksKind,
        at: Position,
        grams: u64,
        temperature: Option<u32>,
        furnace: Option<FurnaceInput>,
        kiln: Option<KilnForm>,
    ) -> bool {
        let quote = self
            .world
            .quote_kiln_works(n, kind, at, grams, temperature, furnace, kiln)
            .unwrap();
        if !self.afford(kind.code(), quote.construction_silver) {
            return false;
        }
        self.world
            .build_kiln_works(n, kind, at, grams, temperature, furnace, kiln)
            .unwrap();
        true
    }

    fn ferm(&mut self, n: RegionNumber, kind: WorksKind, grams: u64, state: FermState) -> bool {
        let at = self.city(n);
        let quote = self
            .world
            .quote_ferm_works(n, kind, at, grams, state)
            .unwrap();
        if !self.afford(kind.code(), quote.construction_silver) {
            return false;
        }
        self.world
            .build_ferm_works(n, kind, at, grams, state)
            .unwrap();
        true
    }

    // ------------------------------------------------------------ phase 2

    /// A survey party, a factory site and every deposit known.
    fn expand(&mut self, n: RegionNumber) {
        let quote = self.world.quote_expedition(n).unwrap();
        let cost = quote.cost_silver;
        if !self.afford(&format!("expedition to region {n}"), cost) {
            panic!("no money for the expedition");
        }
        self.world.send_expedition(n).unwrap();
        while self.world.knowledge().region(n).unwrap().report.is_none() {
            self.advance();
        }
        let cost = self.world.quote_base(n, BaseKind::FactorySite).unwrap();
        self.afford(&format!("factory site in region {n}"), cost);
        self.world.establish(n, BaseKind::FactorySite).unwrap();
        self.survey(n);
    }

    fn has_deposit(&self, n: RegionNumber, mineral: Mineral) -> bool {
        self.world
            .region(n)
            .unwrap()
            .region()
            .truth()
            .deposits()
            .iter()
            .any(|d| d.mineral == mineral)
    }

    fn adopt_mines(&mut self) {
        let found: Vec<(RegionNumber, u64)> = self
            .world
            .regions()
            .iter()
            .flat_map(|(&n, r)| r.industry().mines().keys().map(move |&id| (n, id)))
            .collect();
        for one in found {
            if !self.mines.contains(&one) {
                self.mines.push(one);
            }
        }
    }

    fn has_mine(&self, n: RegionNumber, mineral: Mineral) -> bool {
        let (deposit, _) = self.deposit(n, mineral);
        self.world
            .region(n)
            .unwrap()
            .industry()
            .mines()
            .values()
            .any(|m| m.deposit == deposit)
    }

    fn has_works(&self, n: RegionNumber, kind: WorksKind) -> Option<u64> {
        self.world
            .region(n)
            .unwrap()
            .industry()
            .works()
            .values()
            .find(|w| w.kind == kind)
            .map(|w| w.id)
    }

    fn resume(&mut self, n: RegionNumber, kind: WorksKind) -> bool {
        match self.has_works(n, kind) {
            Some(id) => {
                let _ = self.world.resume_works(n, id);
                true
            }
            None => false,
        }
    }

    fn soda_factory(&mut self, n: RegionNumber, factor: f64) -> u64 {
        let (city, _) = self.nodes(n);
        let quote = self
            .world
            .quote_factory_design(
                n,
                city,
                FactoryDesign::Soda {
                    route: SodaRoute::Solvay,
                    settings: Box::new(SodaSettings::default()),
                },
                FactorySize::Pilot,
                factor,
                None,
            )
            .unwrap();
        self.afford(
            &format!("soda factory x{factor}"),
            quote.construction_silver,
        );
        self.world
            .build_factory(
                n,
                city,
                SodaRoute::Solvay,
                SodaSettings::default(),
                FactorySize::Pilot,
                factor,
            )
            .unwrap()
    }

    /// Ship what `from` holds of `source` to `to`, by sea or by road; returns
    /// the kg sent.
    fn ship(
        &mut self,
        from: RegionNumber,
        to: RegionNumber,
        source: ShipmentSource,
        kg: f64,
    ) -> f64 {
        if kg < 1.0 {
            return 0.0;
        }
        let cheapest = [RouteKind::Sea, RouteKind::Road]
            .into_iter()
            .filter_map(|kind| {
                let q = self
                    .world
                    .quote_shipment(from, to, kind, &source, kg)
                    .ok()?;
                Some((q.cost_silver, kind))
            })
            .min_by_key(|&(cost, _)| cost);
        if let Some((_, kind)) = cheapest {
            match self.world.send(from, to, kind, source.clone(), kg) {
                Ok(_) => return kg,
                Err(e) => {
                    if self.verbose {
                        println!("  day {:4}: send {source:?} refused: {e}", self.day());
                    }
                }
            }
        }
        0.0
    }

    /// LOG1: once `from`'s warehouse holds `source`, makes the standing
    /// shipment of it to `to` (the cheaper of sea and road); returns whether
    /// it was made now.
    fn stand(
        &mut self,
        from: RegionNumber,
        to: RegionNumber,
        source: ShipmentSource,
        rule: StandingRule,
    ) -> bool {
        let held = self
            .world
            .region(from)
            .unwrap()
            .industry()
            .shipment_micrograms(&source)
            .map_or(0, |(_, ug)| ug);
        if held < 1_000_000_000 {
            return false;
        }
        let kind = [RouteKind::Sea, RouteKind::Road]
            .into_iter()
            .filter_map(|kind| {
                let q = self
                    .world
                    .quote_shipment(from, to, kind, &source, held as f64 / 1e9)
                    .ok()?;
                Some((q.cost_silver, kind))
            })
            .min_by_key(|&(cost, _)| cost)
            .map(|(_, kind)| kind);
        let Some(kind) = kind else {
            return false;
        };
        self.world
            .add_standing_shipment(from, to, kind, &source, rule.clone())
            .unwrap();
        println!(
            "  day {:4}: standing {source:?} {from} -> {to} by {kind:?}, {rule:?}",
            self.day()
        );
        true
    }

    fn item_kg(&self, n: RegionNumber, item: &str) -> f64 {
        self.world
            .region(n)
            .unwrap()
            .industry()
            .works_item_kg(item)
            .unwrap()
    }

    fn item_or_product_kg(&self, n: RegionNumber, good: &str) -> f64 {
        self.world
            .region(n)
            .unwrap()
            .industry()
            .city_stock(CityGood::from_code(good).unwrap(), None)
            .unwrap()
            .held_ug as f64
            / 1e9
    }

    /// kg still to be made or sent for the great work's good.
    fn need_kg(&self, work: &str, item: &str) -> f64 {
        let statuses = self.world.great_work_statuses().unwrap();
        let status = statuses.iter().find(|s| s.key == work).unwrap();
        status
            .goods
            .iter()
            .find(|g| g.item == item)
            .map_or(0.0, |g| {
                g.required_ug
                    .saturating_sub(g.delivered_ug)
                    .saturating_sub(g.in_transit_ug) as f64
                    / 1e9
            })
    }

    // ------------------------------------------------------------ sales

    /// Each week: sell what the great work no longer needs.
    fn sell_surplus(&mut self, work: &str, items: &[&str]) {
        if !self.sell || !self.day().is_multiple_of(7) {
            return;
        }
        let statuses = self.world.great_work_statuses().unwrap();
        let status = statuses.iter().find(|s| s.key == work).unwrap();
        for &item in items {
            let need = status.goods.iter().find(|g| g.item == item).map_or(0, |g| {
                g.required_ug
                    .saturating_sub(g.delivered_ug)
                    .saturating_sub(g.in_transit_ug)
            });
            if need > 1_000_000_000 {
                continue;
            }
            let before = self.world.economy().funds();
            if item == "salt" {
                self.sell_salt(HOME_REGION);
            } else if let Some(ware) = ware_of(item) {
                let _ = self.world.sell_ware(HOME_REGION, ware);
            }
            let gained = self.world.economy().funds().saturating_sub(before);
            *self.sold.entry(item.into()).or_default() += gained;
        }
    }

    /// Sell the saltworks' warehouse at the city (at most a week's demand).
    fn sell_salt(&mut self, n: RegionNumber) {
        let factories: Vec<u64> = self
            .world
            .region(n)
            .unwrap()
            .industry()
            .factories()
            .values()
            .filter(|f| f.product() == FactoryProduct::Salt)
            .map(|f| f.id)
            .collect();
        let demand = self
            .world
            .economy()
            .market_view_in(n)
            .unwrap()
            .into_iter()
            .find(|v| v.component == "NaCl")
            .map_or(0.0, |v| v.demand_kg_per_day);
        let (city, _) = self.nodes(n);
        for factory in factories {
            let held = self
                .world
                .region(n)
                .unwrap()
                .industry()
                .warehouse()
                .get(&factory)
                .map_or(0.0, |s| s.total().unwrap().0 as f64 / 1e9);
            let kg = held.min(demand * 7.0);
            if kg < 1.0 {
                continue;
            }
            let _ = self.world.with_region(n, |_, industry, economy| {
                let site = industry.factories()[&factory].site;
                let lot = industry.take_warehouse_amount(factory, "NaCl", kg)?;
                let (freight, days) = if site == city {
                    (0, 1)
                } else {
                    let q = industry.logistics().network().route(
                        industry.logistics().catalog(),
                        &FreightRequest {
                            from: site,
                            to: city,
                            cargo: FactoryProduct::Salt.cargo().into(),
                            amount: Grams((kg * 1000.0).ceil() as u64),
                            metric: RouteMetric::Cost,
                        },
                    )?;
                    (
                        q.cost_microcredits.div_ceil(1_000_000),
                        q.duration_seconds.div_ceil(86400).max(1),
                    )
                };
                if freight > 0 {
                    economy
                        .expense_in(
                            LedgerCategory::Transport,
                            freight,
                            "輸送",
                            chemifacta_planet::ledger_region(n),
                        )
                        .map_err(|e| PlanetError::Regional(RegionalError::Economy(e)))?;
                }
                economy
                    .sell_to_market_in(n, "NaCl", &lot, days)
                    .map_err(|e: EconomyError| PlanetError::Regional(RegionalError::Economy(e)))?;
                Ok(())
            });
        }
    }

    // ------------------------------------------------------------ report

    /// kg of a good delivered, on the way and held in region `n`.
    fn made(&self, work: &str, item: &str, n: RegionNumber) -> f64 {
        let state = self.world.great_works().unwrap();
        let held = self
            .world
            .region(n)
            .unwrap()
            .industry()
            .city_stock(CityGood::from_code(item).unwrap(), None)
            .unwrap()
            .held_ug;
        (state.delivered_ug(work, item) + state.in_transit_ug(work, item) + held) as f64 / 1e9
    }

    fn ledger_totals(&self) -> BTreeMap<String, i64> {
        let mut out = BTreeMap::new();
        for e in &self.world.economy().player_view().ledger {
            *out.entry(format!("{:?}", e.category)).or_insert(0) += e.amount;
        }
        out
    }

    fn report(&self, work: &str, done: Option<u64>) {
        match done {
            Some(d) => println!("DONE {work}: day {d} (x4 {:.1} min)", d as f64 * 6.0 / 60.0),
            None => println!("NOT DONE {work} by day {}", self.day()),
        }
        println!(
            "funds now {} / least {} on day {} / loans {:?} / days a works stood unpaid {}",
            self.world.economy().funds(),
            self.min_funds.0,
            self.min_funds.1,
            self.loans,
            self.unpaid_days
        );
        println!(
            "camp moves (day, m) {}: {:?}",
            self.camp_moves.len(),
            self.camp_moves
        );
        println!("built: {}", self.built.join("; "));
        println!("yard issues by hand: {}", self.manual_issues);
        println!("ledger: {:?}", self.ledger_totals());
        println!("sales of surplus: {:?}", self.sold);
        if let Some(state) = self.world.great_works() {
            for status in self.world.great_work_statuses().unwrap() {
                if status.key != work {
                    continue;
                }
                for g in status.goods {
                    println!(
                        "  {}: delivered {:.0} of {:.0} kg, in transit {:.0}, held {:.0} (passing {:.0}, best {:?})",
                        g.item,
                        state.delivered_ug(work, &g.item) as f64 / 1e9,
                        g.required_ug as f64 / 1e9,
                        g.in_transit_ug as f64 / 1e9,
                        g.stock.held_ug as f64 / 1e9,
                        g.stock.passing_ug as f64 / 1e9,
                        g.stock.best_fraction
                    );
                }
            }
        }
        for r in self.world.regions().values() {
            for w in r.industry().works().values() {
                let last = w.last.as_ref().map(|l| {
                    l.outputs_kg
                        .iter()
                        .map(|(k, v)| format!("{k} {v:.0}"))
                        .collect::<Vec<_>>()
                        .join(",")
                });
                println!(
                    "  works {} {:?}: {:?} last [{}]",
                    w.kind.code(),
                    w.grams_per_day,
                    w.reason,
                    last.unwrap_or_default()
                );
            }
            for f in r.industry().factories().values() {
                println!(
                    "  factory {:?}: {:?} last {:.0} kg",
                    f.product(),
                    f.status,
                    f.last_output_kg().unwrap_or(0.0)
                );
            }
        }
    }
}

fn distance2(a: Position, b: Position) -> i64 {
    let dx = i64::from(a.x_m) - i64::from(b.x_m);
    let dz = i64::from(a.z_m) - i64::from(b.z_m);
    dx * dx + dz * dz
}

fn ware_of(item: &str) -> Option<chemifacta_economy::Ware> {
    use chemifacta_economy::Ware;
    match item {
        "preserved_food" => Some(Ware::PreservedFood),
        "dried_starch" => Some(Ware::Starch),
        "animal_glue" => Some(Ware::AnimalGlue),
        "quicklime" => Some(Ware::Lime),
        "glass" => Some(Ware::Glass),
        _ => None,
    }
}

// ------------------------------------------------------------ phase 1

/// Kilograms of each good made (delivered + held) on selected days, so that
/// other amounts can be read from one run.
fn curve(player: &Player, work: &str, items: &[String], rows: &mut Vec<String>) {
    let d = player.day();
    if d.is_multiple_of(50) {
        let line = items
            .iter()
            .map(|i| format!("{i} {:.0}", player.made(work, i, HOME_REGION)))
            .collect::<Vec<_>>()
            .join(", ");
        rows.push(format!(
            "  day {d:4}: {line}; funds {}",
            player.world.economy().funds()
        ));
    }
}

fn phase1(args: &Args) {
    let work = arg(args, "work", "p1_salt_store").to_owned();
    // `stop=N`: end (and save) after N days, complete or not.
    let days = num(args, "stop", num(args, "days", 900.0)) as u64;
    let mut p = Player::new(new_game(), args);
    p.world.select_great_work(&work).unwrap();
    p.world.set_great_work_daily(true).unwrap();
    set_amounts(&mut p.world, &work, args);
    let pause = arg(args, "pause", "off") == "on";
    let salt = num(args, "salt", 0.25);
    let food = grams(args, "food", 2000.0, 1000.0);
    let starch = grams(args, "starch", 1000.0, 1000.0);
    let glue = grams(args, "glue", 2000.0, 1000.0);
    match work.as_str() {
        "p1_salt_store" => {
            // The brine must be sampled before a saltworks can be built.
            p.survey(HOME_REGION);
            // The conditions are the location screen's default (traditional).
            p.saltworks(HOME_REGION, salt, SaltworksConditions::traditional());
            if p.ferm(HOME_REGION, WorksKind::PreservingWorks, food, preserving()) {
                // Found by 「保存食の工場が止まっています」: order the tubers.
                p.world
                    .set_crop_order(
                        HOME_REGION,
                        chemifacta_economy::CROP_TUBER,
                        food as f64 / 1000.0,
                    )
                    .unwrap();
            }
        }
        "p1_waterworks" => {
            p.survey(HOME_REGION);
            let (_, at) = p.deposit(HOME_REGION, Mineral::Limestone);
            p.mine(
                HOME_REGION,
                Mineral::Limestone,
                grams(args, "mine", 1.0, 1e6),
            );
            p.works(
                HOME_REGION,
                WorksKind::LimeKiln,
                at,
                grams(args, "kiln", 4.0, 1e6),
                None,
                None,
                Some(KilnForm::Lime(KilnFuel::Wood)),
            );
            let forest = p.woodland(HOME_REGION, grams(args, "camp", 1.0, 1e6) * 30);
            p.works(
                HOME_REGION,
                WorksKind::LoggingCamp,
                forest,
                grams(args, "camp", 1.0, 1e6),
                None,
                None,
                None,
            );
            p.works(
                HOME_REGION,
                WorksKind::CharcoalKiln,
                forest,
                grams(args, "charcoal", 1.0, 1e6),
                Some(400),
                None,
                None,
            );
        }
        "p1_infirmary" => {
            // The starch dryer and the glue kettles burn warehouse coal only.
            p.survey(HOME_REGION);
            p.mine(HOME_REGION, Mineral::Coal, grams(args, "coal", 1.0, 1e6));
            if p.ferm(
                HOME_REGION,
                WorksKind::StarchSugarWorks,
                starch,
                FermState::pre(PreMethod::StarchExtraction),
            ) {
                p.world
                    .set_crop_order(
                        HOME_REGION,
                        chemifacta_economy::CROP_TUBER,
                        (starch + food) as f64 / 1000.0,
                    )
                    .unwrap();
            }
            if p.ferm(HOME_REGION, WorksKind::GlueWorks, glue, glue_state()) {
                p.world
                    .set_animal_order(
                        HOME_REGION,
                        chemifacta_economy::SUPPLY_HIDE,
                        glue as f64 / 1000.0,
                    )
                    .unwrap();
            }
            p.ferm(HOME_REGION, WorksKind::PreservingWorks, food, preserving());
        }
        other => panic!("unknown work {other}"),
    }
    let items: Vec<String> = p
        .world
        .great_work_data()
        .work(&work)
        .unwrap()
        .goods
        .iter()
        .map(|g| g.item.clone())
        .collect();
    let surplus: Vec<&str> = items.iter().map(String::as_str).collect();
    let mut rows = Vec::new();
    let mut done = None;
    while p.day() < days {
        p.sell_surplus(&work, &surplus);
        if pause {
            pause_done(&mut p, &work);
        }
        p.advance();
        relocate_camps(&mut p);
        curve(&p, &work, &items, &mut rows);
        if p.world
            .great_works()
            .unwrap()
            .completed_day(&work)
            .is_some()
        {
            done = Some(p.day());
            break;
        }
    }
    println!("== {work} {args:?}");
    for row in &rows {
        println!("{row}");
    }
    p.report(&work, done);
    println!("card changes: {:?}", p.steps);
    for r in p.world.regions().values() {
        let a = r.industry().works_audit().unwrap();
        assert!(a.balanced);
    }
    assert!(p.world.conservation_audit().unwrap().balanced);
    if let Some(path) = args.get("save")
        && (done.is_some() || args.contains_key("stop"))
    {
        std::fs::write(path, p.world.save_json().unwrap()).unwrap();
        println!("saved {path}");
    }
}

/// 「この区画の木は伐り尽くしました」: move the camp (and nothing else) to
/// the next nearest woodland, paying its construction again.
fn relocate_camps(p: &mut Player) {
    let mut spent = Vec::new();
    for (&n, state) in p.world.regions() {
        for w in state.industry().works().values() {
            if w.kind == WorksKind::LoggingCamp
                && format!("{:?}", w.reason).contains("Exhausted")
                && w.enabled
            {
                spent.push((n, w.id, w.grams_per_day));
            }
        }
    }
    for (n, id, rate) in spent {
        p.world.pause_works(n, id).unwrap();
        let at = p.woodland(n, rate * 30);
        p.works(n, WorksKind::LoggingCamp, at, rate, None, None, None);
    }
}

fn preserving() -> FermState {
    use chemifacta_core::provisions::works::{PreserveFood, PreserveMethod, PreserveSetting};
    FermState::preserving(PreserveSetting {
        food: PreserveFood::Tuber,
        method: PreserveMethod::Salt,
    })
}

fn glue_state() -> FermState {
    use chemifacta_core::provisions::works::{GlueRaw, GlueSetting, GlueTarget};
    FermState::glue(GlueSetting {
        raw: GlueRaw::Hide,
        target: GlueTarget::Glue,
    })
}

/// The data with the amounts of `amounts=item:kg,...` for `work`.
fn set_amounts(world: &mut World, work: &str, args: &Args) {
    let Some(list) = args.get("amounts") else {
        return;
    };
    let mut data = world.great_work_data().clone();
    let target = data.works.iter_mut().find(|w| w.key == work).unwrap();
    for one in list.split(',') {
        let (item, kg) = one.split_once(':').expect("item:kg");
        target
            .goods
            .iter_mut()
            .find(|g| g.item == item)
            .expect("good of the work")
            .kg = kg.parse().expect("kg");
    }
    world.set_great_work_data(data).unwrap();
}

/// A player who sees a good's bar complete stops the facility that only makes
/// it.
fn pause_done(p: &mut Player, work: &str) {
    let statuses = p.world.great_work_statuses().unwrap();
    let status = statuses.iter().find(|s| s.key == work).unwrap();
    let done = |item: &str| {
        status.goods.iter().any(|g| {
            g.item == item && g.delivered_ug + g.in_transit_ug + 1_000_000_000 >= g.required_ug
        })
    };
    let mut works = Vec::new();
    let mut factories = Vec::new();
    for (&n, state) in p.world.regions() {
        for w in state.industry().works().values() {
            let item = match w.kind {
                WorksKind::PreservingWorks => "preserved_food",
                WorksKind::GlueWorks => "animal_glue",
                WorksKind::StarchSugarWorks => "dried_starch",
                WorksKind::LimeKiln => "quicklime",
                WorksKind::CharcoalKiln => "charcoal",
                _ => continue,
            };
            if w.enabled && done(item) {
                works.push((n, w.id));
            }
        }
        for f in state.industry().factories().values() {
            if f.product() == FactoryProduct::Salt && f.enabled && done("salt") {
                factories.push((n, f.id));
            }
        }
    }
    for (n, id) in works {
        p.world.pause_works(n, id).unwrap();
    }
    for (n, id) in factories {
        p.world.pause_factory(n, id).unwrap();
    }
}

// ------------------------------------------------------------ the card only

/// kg a day of the works (not paused) that take the order `code`.
fn order_kg(p: &Player, code: &str) -> f64 {
    p.world
        .regions()
        .values()
        .flat_map(|r| r.industry().works().values())
        .filter(|w| w.enabled && w.order_codes().contains(&code))
        .map(|w| w.grams_per_day as f64 / 1000.0)
        .sum()
}

/// Builds `facility` as the card's [地図で示す] and the form's defaults would.
fn build_as_card(p: &mut Player, n: RegionNumber, facility: &str, at: Option<Position>) {
    let at = at.unwrap_or_else(|| p.city(n));
    let count = p.built.iter().filter(|b| b.starts_with(facility)).count();
    if count >= 60 {
        return;
    }
    let (cost, mineral) = match facility {
        "limestone_mine" => (None, Some(Mineral::Limestone)),
        "coal_mine" => (None, Some(Mineral::Coal)),
        _ => (
            p.world
                .great_work_data()
                .construction_silver
                .get(facility)
                .copied(),
            None,
        ),
    };
    let ferm = match facility {
        "preserving_works" => Some((WorksKind::PreservingWorks, 2_000_000, preserving())),
        "starch_sugar_works" => Some((
            WorksKind::StarchSugarWorks,
            1_000_000,
            FermState::pre(PreMethod::StarchExtraction),
        )),
        "glue_works" => Some((WorksKind::GlueWorks, 2_000_000, glue_state())),
        _ => None,
    };
    // Money first: the ledger's loan, as the card says.
    let wanted = cost.unwrap_or(200_000);
    while p.world.economy().funds() < wanted + RESERVE {
        if !p.borrow() {
            break;
        }
    }
    let day = p.day();
    let done: Result<u64> = if let Some((kind, grams, state)) = ferm {
        p.world.build_ferm_works(n, kind, at, grams, state)
    } else if let Some(mineral) = mineral {
        let (deposit, _) = p.deposit(n, mineral);
        match p.world.quote_mine(n, deposit, 1_000_000) {
            Ok(q) => {
                while p.world.economy().funds() < q.construction_silver + RESERVE {
                    if !p.borrow() {
                        break;
                    }
                }
                p.world.build_mine(n, deposit, 1_000_000)
            }
            Err(e) => Err(e),
        }
    } else {
        match facility {
            "saltworks" => {
                let (city, shore) = p.nodes(n);
                let node = shore.unwrap_or(city);
                let design = FactoryDesign::Saltworks(SaltworksConditions::traditional());
                if let Ok(q) = p.world.quote_factory_design(
                    n,
                    node,
                    design.clone(),
                    FactorySize::Pilot,
                    0.25,
                    None,
                ) {
                    while p.world.economy().funds() < q.construction_silver + RESERVE {
                        if !p.borrow() {
                            break;
                        }
                    }
                }
                p.world
                    .build_factory_design(n, node, design, FactorySize::Pilot, 0.25, None)
            }
            "lime_kiln" => {
                let industry = p.world.region(n).unwrap().industry();
                let coal = industry
                    .mines()
                    .values()
                    .any(|m| m.mineral == Mineral::Coal)
                    || industry
                        .warehouse_lots()
                        .iter()
                        .any(|(_, y)| y.lot.material == "material.coal");
                let fuel = if coal { KilnFuel::Coal } else { KilnFuel::Wood };
                p.world.build_kiln_works(
                    n,
                    WorksKind::LimeKiln,
                    at,
                    4_000_000,
                    None,
                    None,
                    Some(KilnForm::Lime(fuel)),
                )
            }
            "logging_camp" => {
                p.world
                    .build_works(n, WorksKind::LoggingCamp, at, 1_000_000, None, None)
            }
            "charcoal_kiln" => {
                p.world
                    .build_works(n, WorksKind::CharcoalKiln, at, 1_000_000, Some(400), None)
            }
            other => panic!("unknown facility {other}"),
        }
    };
    match done {
        Ok(_) => p.built.push(format!("{facility} (day {day})")),
        Err(e) => {
            if p.verbose {
                println!("  day {day:4}: {facility} not built: {e}");
            }
        }
    }
}

/// PH3c: the plays judge the factories, so every step of the routes counts as
/// already tried on the bench.
fn tried_all() -> chemifacta_core::routes::StepProgress {
    let keys: std::collections::BTreeSet<String> = chemifacta_core::routes::RouteBook::bundled()
        .steps
        .iter()
        .map(|s| s.key.clone())
        .collect();
    chemifacta_core::routes::StepProgress {
        experimented: keys.clone(),
        piloted: keys,
    }
}

/// Does what the card says today.
fn follow_card(p: &mut Player) {
    let card = p.world.great_work_guidance(&tried_all()).unwrap().unwrap();
    if let Some(item) = &card.surplus {
        let before = p.world.economy().funds();
        if item == "salt" {
            p.sell_salt(HOME_REGION);
        } else if let Some(ware) = ware_of(item) {
            let _ = p.world.sell_ware(HOME_REGION, ware);
        }
        let gained = p.world.economy().funds().saturating_sub(before);
        *p.sold.entry(item.clone()).or_default() += gained;
    }
    let Some(step) = card.step else { return };
    let n = step.region;
    match step.code {
        // PH3c: the first route of the good the card asks about.
        GuidanceCode::ChooseRoute => {
            let route = chemifacta_core::routes::RouteBook::bundled()
                .routes_of(&step.item)
                .find(|r| r.available)
                .unwrap();
            p.world
                .select_great_work_route(&card.work, &step.item, &route.key)
                .unwrap();
        }
        GuidanceCode::FindResource => p.survey(n),
        GuidanceCode::Build | GuidanceCode::AddFacility => {
            let facility = step.facility.unwrap();
            // The location screen samples the brine before a saltworks.
            if facility == "saltworks" && p.built.iter().all(|b| !b.starts_with("saltworks")) {
                p.survey(n);
            }
            build_as_card(p, n, facility, step.position);
        }
        GuidanceCode::Funds => {
            p.borrow();
        }
        GuidanceCode::Coal => {
            let (_, at) = p.deposit(n, Mineral::Coal);
            build_as_card(p, n, "coal_mine", Some(at));
        }
        GuidanceCode::Short => {
            let Some((supplier, build)) = step.supplier else {
                return;
            };
            if !build && supplier.ends_with("_mine") {
                // 「増やしましょう」 of a mine: a tonne a day more.
                let mineral = if supplier == "coal_mine" {
                    Mineral::Coal
                } else {
                    Mineral::Limestone
                };
                let mine = p
                    .world
                    .region(n)
                    .unwrap()
                    .industry()
                    .mines()
                    .values()
                    .find(|m| m.mineral == mineral)
                    .map(|m| (m.id, m.ore_grams_per_day, m.rate_change.is_some()));
                if let Some((id, grams, false)) = mine {
                    let _ = p.world.set_mine_rate(n, id, grams + 1_000_000);
                    let day = p.day();
                    p.built.push(format!("{supplier} +1 t (day {day})"));
                }
            } else {
                build_as_card(p, n, supplier, step.position);
            }
        }
        GuidanceCode::Order => {
            let code = step.need.unwrap();
            let kg = order_kg(p, code);
            if matches!(code, "hide" | "bone" | "meat") {
                p.world.set_animal_order(n, code, kg).unwrap();
            } else {
                p.world.set_crop_order(n, code, kg).unwrap();
            }
            let day = p.day();
            p.built.push(format!("order {code} {kg:.0} kg (day {day})"));
        }
        GuidanceCode::Stopped => {
            let paused: Vec<u64> = p
                .world
                .region(n)
                .unwrap()
                .industry()
                .works()
                .values()
                .filter(|w| !w.enabled && Some(w.kind.code()) == step.facility)
                .map(|w| w.id)
                .collect();
            for id in paused {
                p.world.resume_works(n, id).unwrap();
            }
        }
        _ => {}
    }
}

fn card_only(args: &Args) {
    let work = arg(args, "work", "p1_salt_store").to_owned();
    let days = num(args, "days", 1500.0) as u64;
    let mut p = Player::new(new_game(), args);
    p.world.select_great_work(&work).unwrap();
    p.world.set_great_work_daily(true).unwrap();
    let items: Vec<String> = p
        .world
        .great_work_data()
        .work(&work)
        .unwrap()
        .goods
        .iter()
        .map(|g| g.item.clone())
        .collect();
    let mut rows = Vec::new();
    let mut done = None;
    while p.day() < days {
        follow_card(&mut p);
        p.advance();
        curve(&p, &work, &items, &mut rows);
        if p.world
            .great_works()
            .unwrap()
            .completed_day(&work)
            .is_some()
        {
            done = Some(p.day());
            break;
        }
    }
    println!("== card {work} {args:?}");
    for row in &rows {
        println!("{row}");
    }
    p.report(&work, done);
    println!(
        "card changes ({}): {:?}",
        p.steps.len(),
        p.steps.iter().take(40).collect::<Vec<_>>()
    );
    for r in p.world.regions().values() {
        assert!(r.industry().works_audit().unwrap().balanced);
    }
    assert!(p.world.conservation_audit().unwrap().balanced);
}

// ------------------------------------------------------------ phase 2

fn phase2(args: &Args) {
    let work = arg(args, "work", "p2_capital_windows").to_owned();
    let days = num(args, "days", 2400.0) as u64;
    let bytes = std::fs::read(arg(args, "load", "")).expect("load=<path>");
    let world = World::load_json(&bytes).unwrap();
    let mut p = Player::new(world, args);
    p.adopt_mines();
    p.world.select_great_work(&work).unwrap();
    p.world.set_great_work_daily(true).unwrap();
    set_amounts(&mut p.world, &work, args);
    let pause = arg(args, "pause", "off") == "on";
    if arg(args, "leftovers", "pause") == "pause" {
        pause_phase1(&mut p, args);
    }
    let region = p.world.great_work_data().work(&work).unwrap().region;
    let items: Vec<String> = p
        .world
        .great_work_data()
        .work(&work)
        .unwrap()
        .goods
        .iter()
        .map(|g| g.item.clone())
        .collect();
    println!(
        "== {work} {args:?}; funds at start {}",
        p.world.economy().funds()
    );
    // Set up the chain.
    let mut soda = 0;
    match work.as_str() {
        "p2_capital_windows" => {
            p.expand(5);
            println!(
                "  region 5 deposits: limestone {}, coal {}, sand {}",
                p.has_deposit(5, Mineral::Limestone),
                p.has_deposit(5, Mineral::Coal),
                p.has_deposit(5, Mineral::RiverSand)
            );
            // Region 5 has no limestone (no soda works there either), and
            // region 1 has no route to it: the soda ash and the limestone come
            // from region 2 (land or sea).
            p.expand(2);
            p.mine(2, Mineral::Limestone, grams(args, "lime_mine", 1.0, 1e6));
            soda = p.soda_factory(2, num(args, "soda", 0.1));
            p.mine(5, Mineral::RiverSand, grams(args, "sand", 1.0, 1e6));
            let forest = p.woodland(5, grams(args, "camp", 4.0, 1e6) * 30);
            p.works(
                5,
                WorksKind::LoggingCamp,
                forest,
                grams(args, "camp", 4.0, 1e6),
                None,
                None,
                None,
            );
            let at = p.city(5);
            p.works(
                5,
                WorksKind::Glassworks,
                at,
                grams(args, "glass", 0.5, 1e6),
                None,
                None,
                Some(KilnForm::Glass(glass_batch())),
            );
        }
        "p2_iron_bridge" => {
            p.expand(3);
            println!(
                "  region 3 deposits: hematite {}, coal {}, limestone {}",
                p.has_deposit(3, Mineral::Hematite),
                p.has_deposit(3, Mineral::Coal),
                p.has_deposit(3, Mineral::Limestone)
            );
            p.mine(3, Mineral::Hematite, grams(args, "ore", 4.0, 1e6));
            p.mine(3, Mineral::Limestone, grams(args, "lime_mine", 2.0, 1e6));
            p.mine(3, Mineral::Coal, grams(args, "coal", 4.0, 1e6));
            let at = p.city(3);
            p.works(
                3,
                WorksKind::CokeOvens,
                at,
                grams(args, "coke", 3.0, 1e6),
                None,
                None,
                None,
            );
            p.works(
                3,
                WorksKind::BlastFurnace,
                at,
                grams(args, "pig", 1.0, 1e6),
                None,
                Some(FurnaceInput {
                    fuel: FurnaceFuel::Coke,
                    limestone_kg_per_t: 1000,
                    stove: false,
                    blast_c: None,
                }),
                None,
            );
        }
        "p2_town_sanitation" => {
            let conditions = match arg(args, "wash", "improved") {
                "traditional" => SaltworksConditions::traditional(),
                "washed" => SaltworksConditions {
                    wash_water_per_solid_mass: num(args, "wash_water", 0.3),
                    ..SaltworksConditions::traditional()
                },
                _ => SaltworksConditions::improved(num(args, "solar", 0.0)),
            };
            p.saltworks(HOME_REGION, num(args, "salt", 0.25), conditions);
            if !p.has_mine(HOME_REGION, Mineral::Limestone) {
                p.mine(HOME_REGION, Mineral::Limestone, 1_000_000);
            }
            if !p.has_mine(HOME_REGION, Mineral::Coal) {
                p.mine(HOME_REGION, Mineral::Coal, 1_000_000);
            }
            if !p.resume(HOME_REGION, WorksKind::LimeKiln) {
                let (_, at) = p.deposit(HOME_REGION, Mineral::Limestone);
                p.works(
                    HOME_REGION,
                    WorksKind::LimeKiln,
                    at,
                    grams(args, "kiln", 4.0, 1e6),
                    None,
                    None,
                    Some(KilnForm::Lime(KilnFuel::Coal)),
                );
            }
            // A Solvay works at home hardens the city's river (measured:
            // 53 to 4720 mg/l), so it goes to region 2 and the soda ash
            // comes by road.
            match arg(args, "soda_at", "2") {
                "none" => {}
                "1" => {
                    p.soda_factory(HOME_REGION, num(args, "soda", 0.1));
                }
                _ => {
                    p.expand(2);
                    soda = p.soda_factory(2, num(args, "soda", 0.1));
                }
            }
            p.world
                .set_soap_feed_order(
                    HOME_REGION,
                    chemifacta_economy::Feedstock::Tallow,
                    num(args, "tallow", 600.0),
                )
                .unwrap();
            let soap = SoapInput {
                batch_fat_grams: grams(args, "soap", 1.36, 1e6),
                tallow_percent: 100,
                fuel: KilnFuel::Coal,
            };
            let at = p.city(HOME_REGION);
            let quote = p.world.quote_soap_works(HOME_REGION, at, soap).unwrap();
            p.afford("soap_works", quote.construction_silver);
            p.world.build_soap_works(HOME_REGION, at, soap).unwrap();
        }
        other => panic!("unknown work {other}"),
    }
    let sell: Vec<String> = [
        "salt",
        "preserved_food",
        "dried_starch",
        "animal_glue",
        "glass",
    ]
    .iter()
    .map(|s| s.to_string())
    .filter(|s| !items.contains(s))
    .collect();
    let sell: Vec<&str> = sell.iter().map(String::as_str).collect();
    let mut done = None;
    let mut shipped: BTreeMap<String, f64> = BTreeMap::new();
    let mut sends = 0;
    // LOG1: `standing=on` makes standing shipments instead of sending by hand.
    let standing = arg(args, "standing", "off") == "on";
    let mut wanted: Vec<(RegionNumber, ShipmentSource, StandingRule)> = Vec::new();
    // LOG1b: 「大事業に要る分だけ送る」, the card's rule, with no amount kept.
    let for_work = StandingRule::GreatWork { work: work.clone() };
    if standing {
        match work.as_str() {
            "p2_iron_bridge" => {
                for item in [works::PIG_IRON, works::COKE] {
                    let source = ShipmentSource::WorksItem { item: item.into() };
                    wanted.push((3, source, for_work.clone()));
                }
            }
            "p2_town_sanitation" if soda != 0 => {
                let all = StandingRule::Above { grams: 0 };
                wanted.push((2, ShipmentSource::Warehouse { factory: soda }, all));
            }
            // The windows' soda ash also feeds the glass batch.
            "p2_capital_windows" => {
                let all = StandingRule::Above { grams: 0 };
                wanted.push((2, ShipmentSource::Warehouse { factory: soda }, all));
            }
            _ => {}
        }
    }
    // The limestone of the windows' batch: its lot appears with the mine.
    let mut limestone_wanted =
        standing && work == "p2_capital_windows" && !p.has_deposit(5, Mineral::Limestone);
    while p.day() < days {
        wanted.retain(|(from, source, rule)| !p.stand(*from, region, source.clone(), rule.clone()));
        if limestone_wanted {
            let key = p
                .world
                .region(2)
                .unwrap()
                .industry()
                .warehouse_lots()
                .iter()
                .find(|(_, y)| y.lot.material == works::LIMESTONE_MATERIAL)
                .map(|(k, _)| k.code());
            if let Some(key) = key {
                // 3 t every 28 days, as by hand.
                let rule = StandingRule::Daily { grams: 108_000 };
                limestone_wanted = !p.stand(2, 5, ShipmentSource::DepotLot { key }, rule);
            }
        }
        p.sell_surplus(&work, &sell);
        if pause {
            pause_done(&mut p, &work);
        }
        // Weekly shipments by hand.
        if !standing && p.day().is_multiple_of(7) {
            if work == "p2_capital_windows" {
                // Soda ash for the windows and the batch.
                let held = p
                    .world
                    .region(2)
                    .unwrap()
                    .industry()
                    .warehouse()
                    .get(&soda)
                    .map_or(0.0, |s| s.total().unwrap().0 as f64 / 1e9);
                // The windows' remaining need plus a month of the batch.
                let want = (p.need_kg(&work, "soda_ash") + 3000.0
                    - p.item_or_product_kg(5, "soda_ash"))
                .min(held);
                if want > 200.0 {
                    let kg = p.ship(2, 5, ShipmentSource::Warehouse { factory: soda }, want);
                    if kg > 0.0 {
                        *shipped.entry("soda_ash".into()).or_default() += kg;
                        sends += 1;
                    }
                }
                // Limestone for the batch: a month's worth at a time.
                if !p.has_deposit(5, Mineral::Limestone) && p.day().is_multiple_of(28) {
                    let key = p
                        .world
                        .region(2)
                        .unwrap()
                        .industry()
                        .warehouse_lots()
                        .iter()
                        .find(|(_, y)| y.lot.material == works::LIMESTONE_MATERIAL)
                        .map(|(k, _)| k.code());
                    if let Some(key) = key {
                        let kg = p.ship(2, 5, ShipmentSource::DepotLot { key }, 3000.0);
                        if kg > 0.0 {
                            *shipped.entry("limestone".into()).or_default() += kg;
                            sends += 1;
                        }
                    }
                }
            }
            if work == "p2_town_sanitation" && soda != 0 {
                let held = p
                    .world
                    .region(2)
                    .unwrap()
                    .industry()
                    .warehouse()
                    .get(&soda)
                    .map_or(0.0, |s| s.total().unwrap().0 as f64 / 1e9);
                if held > 200.0 {
                    let kg = p.ship(2, region, ShipmentSource::Warehouse { factory: soda }, held);
                    if kg > 0.0 {
                        *shipped.entry("soda_ash".into()).or_default() += kg;
                        sends += 1;
                    }
                }
            }
            if work == "p2_iron_bridge" {
                for item in [works::PIG_IRON, works::COKE] {
                    let good = if item == works::COKE {
                        "coke"
                    } else {
                        "pig_iron"
                    };
                    let kg = p.item_kg(3, item).min(p.need_kg(&work, good));
                    let kg = p.ship(
                        3,
                        region,
                        ShipmentSource::WorksItem { item: item.into() },
                        kg,
                    );
                    if kg > 0.0 {
                        *shipped.entry(good.into()).or_default() += kg;
                        sends += 1;
                    }
                }
            }
        }
        p.advance();
        relocate_camps(&mut p);
        let d = p.day();
        if p.verbose && work == "p2_town_sanitation" && d.is_multiple_of(20) && d <= 100 {
            println!(
                "  day {d:4}: tallow {:.0} kg, hardness {:.0} mg/l",
                p.item_kg(HOME_REGION, works::TALLOW),
                p.world.city_water_hardness_mg_l(HOME_REGION).unwrap()
            );
        }
        if d.is_multiple_of(100) {
            let line = items
                .iter()
                .map(|i| format!("{i} {:.0}", p.made(&work, i, region)))
                .collect::<Vec<_>>()
                .join(", ");
            println!("  day {d:4}: {line}; funds {}", p.world.economy().funds());
        }
        if p.world
            .great_works()
            .unwrap()
            .completed_day(&work)
            .is_some()
        {
            done = Some(p.day());
            break;
        }
    }
    p.report(&work, done);
    println!("shipments by hand: {sends} {shipped:?}");
    println!(
        "standing shipments: {}, stopped: {}",
        p.world.standing_shipments().len(),
        p.world
            .standing_shipments()
            .values()
            .filter(|s| s.paused)
            .count()
    );
    println!(
        "card changes (first 30): {:?}",
        &p.steps[..p.steps.len().min(30)]
    );
    assert!(p.world.conservation_audit().unwrap().balanced);
    // PH2a: phase 3 goes on from here.
    if let Some(path) = args.get("save")
        && done.is_some()
    {
        std::fs::write(path, p.world.save_json().unwrap()).unwrap();
        println!("saved {path}");
    }
}

/// The player stops the facilities of the finished phase-1 work.
fn pause_phase1(p: &mut Player, args: &Args) {
    let mut works = Vec::new();
    let mut factories = Vec::new();
    for (&n, state) in p.world.regions() {
        for w in state.industry().works().values() {
            if w.enabled {
                works.push((n, w.id));
            }
        }
        for f in state.industry().factories().values() {
            if f.enabled {
                factories.push((n, f.id));
            }
        }
    }
    for (n, id) in works {
        p.world.pause_works(n, id).unwrap();
    }
    for (n, id) in factories {
        p.world.pause_factory(n, id).unwrap();
    }
    // The daily crop and hide orders of the warehouse screen go on buying
    // until they are set to nothing too.
    if arg(args, "orders", "stop") == "stop" {
        for n in p.world.regions().keys().copied().collect::<Vec<_>>() {
            let _ = p
                .world
                .set_crop_order(n, chemifacta_economy::CROP_TUBER, 0.0);
            let _ = p
                .world
                .set_animal_order(n, chemifacta_economy::SUPPLY_HIDE, 0.0);
        }
    }
}

fn glass_batch() -> GlassInput {
    GlassInput {
        sand_kg_per_t: 620,
        soda_ash_kg_per_t: 190,
        limestone_kg_per_t: 190,
        cullet_kg_per_t: 0,
        fuel: KilnFuel::Wood,
    }
}

/// Load a save, run `days` days with no hand, write it (the old-save check).
fn advance_save(args: &Args) {
    let bytes = std::fs::read(&args["load"]).unwrap();
    let mut world = World::load_json(&bytes).unwrap();
    for _ in 0..num(args, "days", 12.0) as u64 {
        world.advance_day().unwrap();
    }
    std::fs::write(&args["out"], world.save_json().unwrap()).unwrap();
}

fn main() {
    let mut argv = std::env::args().skip(1);
    let mode = argv.next().expect("mode: p1 or p2");
    let args: Args = argv
        .map(|a| {
            let (k, v) = a.split_once('=').expect("key=value");
            (k.to_owned(), v.to_owned())
        })
        .collect();
    match mode.as_str() {
        "p1" => phase1(&args),
        "p2" => phase2(&args),
        "p34" => phase34::run(&args),
        "adv" => advance_save(&args),
        "card" => card_only(&args),
        other => panic!("unknown mode {other}"),
    }
}
