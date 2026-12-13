//! PH1b (docs/design/ph1-phases.md, docs/process/PH1.md): the great works.
//! Partial deliveries and their days and freight, the quality condition, the
//! material and money records, completion with the reward and the next phase,
//! the daily sending, saving and determinism. Real salt, lime and charcoal of
//! region 1; the amounts asked are made small by test data with the same keys.
use chemifacta_economy::{
    Economy, LedgerCategory,
    regional::{
        FactoryDesign, FactoryProduct, FactorySize, ShipmentSource,
        mine::MineOutput,
        works::{self, KilnForm, KilnFuel, WorksKind, delivery::CityGood},
    },
};
use chemifacta_industry::saltworks::SaltworksConditions;
use chemifacta_planet::*;
use chemifacta_world::Mineral;

use crate::support;

const KG: f64 = 1e9;
const SALT_STORE: &str = "p1_salt_store";
const WATERWORKS: &str = "p1_waterworks";

/// Region 1 with a solar saltworks on the city's node, a limestone mine and a
/// wood-fired lime kiln, and a logging camp with a charcoal kiln, run until
/// salt, quicklime and charcoal lie in the warehouse.
pub(crate) struct Home {
    pub(crate) world: World,
    pub(crate) mine: u64,
    pub(crate) saltworks: u64,
}

pub(crate) fn step(world: &mut World, mine: u64) {
    world
        .with_region(HOME_REGION, |_, industry, _| {
            if industry.mine_yard(mine).is_some() || industry.mine_seam_yard(mine).is_some() {
                industry.move_mine_yard_to_depot(mine)?;
            }
            Ok(())
        })
        .unwrap();
    world.advance_day().unwrap();
}

pub(crate) fn home() -> Home {
    let mut economy = Economy::new(12).unwrap();
    economy
        .credit(LedgerCategory::Sale, 500_000_000, "PH1b test capital")
        .unwrap();
    let mut world = World::new(PlanetConfig::bundled().unwrap(), support::SEED, economy).unwrap();
    support::survey(&mut world, HOME_REGION);
    let mut conditions = SaltworksConditions::improved(0.0);
    conditions.solar_fraction = 1.0;
    conditions.drying_fraction = 0.0;
    let node = support::city_node(&world, HOME_REGION);
    let saltworks = world
        .build_factory_design(
            HOME_REGION,
            node,
            FactoryDesign::Saltworks(conditions),
            FactorySize::Pilot,
            1.0,
            None,
        )
        .unwrap();
    let (deposit, at, forest) = {
        let region = world.region(HOME_REGION).unwrap().region();
        let deposit = region
            .truth()
            .deposits()
            .iter()
            .find(|d| d.mineral == Mineral::Limestone)
            .unwrap();
        let cell = region
            .forest_cells()
            .unwrap()
            .into_iter()
            .max_by_key(|c| (c.capacity_g, c.cell))
            .unwrap()
            .cell;
        (
            deposit.id,
            deposit.position,
            region.truth().terrain().position(cell).unwrap(),
        )
    };
    let mine = world.build_mine(HOME_REGION, deposit, 2_000_000).unwrap();
    world
        .with_region(HOME_REGION, |_, industry, _| {
            industry.set_mine_output(mine, MineOutput::Lots)?;
            Ok(())
        })
        .unwrap();
    world
        .build_works(
            HOME_REGION,
            WorksKind::LoggingCamp,
            forest,
            4_000_000,
            None,
            None,
        )
        .unwrap();
    world
        .build_works(
            HOME_REGION,
            WorksKind::CharcoalKiln,
            forest,
            1_000_000,
            Some(400),
            None,
        )
        .unwrap();
    world
        .build_kiln_works(
            HOME_REGION,
            WorksKind::LimeKiln,
            at,
            2_000_000,
            None,
            None,
            Some(KilnForm::Lime(KilnFuel::Wood)),
        )
        .unwrap();
    for _ in 0..8 {
        step(&mut world, mine);
    }
    let home = Home {
        world,
        mine,
        saltworks,
    };
    assert!(home.salt_ug() > 500_000_000_000, "{}", home.salt_ug());
    for item in [works::CHARCOAL, works::QUICKLIME] {
        assert!(home.item_kg(item) > 100.0, "{item} {}", home.item_kg(item));
    }
    home
}

impl Home {
    fn salt_ug(&self) -> u64 {
        stock_ug(&self.world, HOME_REGION, "salt")
    }
    fn item_kg(&self, item: &str) -> f64 {
        self.world
            .region(HOME_REGION)
            .unwrap()
            .industry()
            .works_item_kg(item)
            .unwrap()
    }
    pub(crate) fn audits(&self) {
        audits(&self.world)
    }
}

fn stock_ug(world: &World, n: RegionNumber, item: &str) -> u64 {
    world
        .region(n)
        .unwrap()
        .industry()
        .city_stock(CityGood::from_code(item).unwrap(), None)
        .unwrap()
        .held_ug
}

fn audits(world: &World) {
    let planet = world.conservation_audit().unwrap();
    assert!(planet.balanced, "planet material balance");
    for s in world.regions().values() {
        let a = s.industry().works_audit().unwrap();
        assert!(a.balanced, "works account {}", a.max_relative_error);
    }
}

/// The bundled data with other amounts, under the same keys.
pub(crate) fn data(edit: impl FnOnce(&mut Vec<GreatWorkDefinition>)) -> GreatWorkData {
    let mut data = (*GreatWorkData::bundled().unwrap()).clone();
    edit(&mut data.works);
    data
}

pub(crate) fn good(item: &str, kg: u64, min_fraction: Option<f64>) -> GreatWorkGood {
    GreatWorkGood {
        item: item.into(),
        kg,
        min_fraction,
    }
}

pub(crate) fn set_goods(works: &mut [GreatWorkDefinition], key: &str, goods: Vec<GreatWorkGood>) {
    works.iter_mut().find(|w| w.key == key).unwrap().goods = goods;
}

/// Small versions of the phase-1 works, on the goods the test makes.
pub(crate) fn small() -> GreatWorkData {
    data(|works| {
        set_goods(
            works,
            SALT_STORE,
            vec![good("salt", 200, Some(0.90)), good("charcoal", 50, None)],
        );
        set_goods(works, WATERWORKS, vec![good("quicklime", 60, None)]);
    })
}

fn refusal(result: Result<GreatWorkShipment>) -> GreatWorkRefusal {
    match result {
        Err(PlanetError::GreatWork(r)) => r,
        other => panic!("expected a great work refusal, got {other:?}"),
    }
}

/// Every payment of the work's reward in the ledger.
fn rewards(world: &World, key: &str) -> Vec<i64> {
    let memo = format!("great_work.{key}");
    world
        .economy()
        .player_view()
        .ledger
        .iter()
        .filter(|e| e.category == LedgerCategory::OrderReward && e.description == memo)
        .map(|e| e.amount)
        .collect()
}

#[test]
fn the_bundled_great_works_name_goods_of_the_game() {
    let data = GreatWorkData::bundled().unwrap();
    let config = PlanetConfig::bundled().unwrap();
    for work in &data.works {
        assert!(config.slot(work.region).is_ok(), "{}", work.key);
        for good in &work.goods {
            assert!(
                CityGood::from_code(&good.item).is_some(),
                "{}: {}",
                work.key,
                good.item
            );
        }
    }
    for phase in &data.phases {
        for &n in &phase.survey_regions {
            assert!(config.slot(n).is_ok(), "phase {}", phase.number);
        }
    }
    let count = |p| data.works.iter().filter(|w| w.phase == p).count();
    assert_eq!([count(1), count(2), count(3), count(4)], [3, 3, 3, 3]);
    // The phase-1 amounts of PH1f.md.
    let store = data.work(SALT_STORE).unwrap();
    assert_eq!(
        store.goods,
        vec![
            good("salt", 30_000, Some(0.90)),
            good("preserved_food", 4_000, None)
        ]
    );
    assert_eq!(store.reward, 600_000);
}

#[test]
fn a_game_that_never_chose_one_keeps_no_state() {
    let mut world = support::planet(support::SEED);
    for _ in 0..3 {
        world.advance_day().unwrap();
    }
    assert!(world.great_works().is_none());
    assert_eq!(world.great_work_phase(), 1);
    let saved = String::from_utf8(world.save_json().unwrap()).unwrap();
    assert!(!saved.contains("great_work"));
    // The screens can list the works before any choice.
    let statuses = world.great_work_statuses().unwrap();
    assert_eq!(statuses.len(), 12);
    assert!(
        statuses
            .iter()
            .all(|s| !s.selected && s.unlocked == (s.phase == 1))
    );
    assert!(world.great_works().is_none());
}

#[test]
fn choosing_and_refusals() {
    let mut world = support::planet(support::SEED);
    let choose = |world: &mut World, key: &str| match world.select_great_work(key) {
        Ok(()) => None,
        Err(PlanetError::GreatWork(r)) => Some(r),
        Err(e) => panic!("{e}"),
    };
    assert_eq!(
        refusal(world.deliver_great_work(SALT_STORE, "salt", 1.0)),
        GreatWorkRefusal::NotSelected
    );
    assert_eq!(
        choose(&mut world, "no_such_work"),
        Some(GreatWorkRefusal::UnknownWork)
    );
    assert_eq!(
        choose(&mut world, "p2_iron_bridge"),
        Some(GreatWorkRefusal::Locked)
    );
    assert!(world.great_works().is_none());
    assert!(world.set_great_work_daily(true).is_err());
    assert_eq!(choose(&mut world, SALT_STORE), None);
    assert_eq!(world.great_works().unwrap().phase, 1);
    world.set_great_work_daily(true).unwrap();
    // Choosing another one stops the daily sending.
    assert_eq!(choose(&mut world, WATERWORKS), None);
    assert!(!world.great_works().unwrap().daily);
    assert_eq!(
        refusal(world.deliver_great_work(SALT_STORE, "salt", 1.0)),
        GreatWorkRefusal::NotSelected
    );
    assert_eq!(
        refusal(world.deliver_great_work(WATERWORKS, "salt", 1.0)),
        GreatWorkRefusal::UnknownGood
    );
    assert_eq!(
        refusal(world.deliver_great_work(WATERWORKS, "quicklime", 0.0)),
        GreatWorkRefusal::Amount
    );
    assert_eq!(
        refusal(world.deliver_great_work(WATERWORKS, "quicklime", 1.0)),
        GreatWorkRefusal::NothingHeld
    );
    // A city without a base takes nothing.
    world
        .set_great_work_data(data(|works| {
            works
                .iter_mut()
                .find(|w| w.key == WATERWORKS)
                .unwrap()
                .region = 2;
        }))
        .unwrap();
    assert_eq!(
        refusal(world.deliver_great_work(WATERWORKS, "quicklime", 1.0)),
        GreatWorkRefusal::CityNotOpen
    );
}

#[test]
fn part_deliveries_travel_pay_freight_and_count_on_arrival() {
    let mut home = home();
    let world = &mut home.world;
    world.select_great_work(SALT_STORE).unwrap();
    world.set_great_work_data(small()).unwrap();
    let salt_before = stock_ug(world, HOME_REGION, "salt");
    let audit_before = world.conservation_audit().unwrap();
    let funds_before = world.economy().player_view().funds;
    let day = world.today();
    // A quote changes nothing.
    let quote = world
        .quote_great_work_delivery(SALT_STORE, "salt", 100.0)
        .unwrap();
    assert_eq!(stock_ug(world, HOME_REGION, "salt"), salt_before);
    assert_eq!(world.economy().player_view().funds, funds_before);
    let sent = world.deliver_great_work(SALT_STORE, "salt", 100.0).unwrap();
    assert_eq!(sent, quote);
    assert!(sent.micrograms <= 100_000_000_000 && sent.micrograms > 99_999_000_000);
    assert_eq!(sent.departure_day, day);
    assert!(sent.arrival_day > day);
    // The saltworks stands on the city's node: no freight, one day.
    assert_eq!((sent.freight_silver, sent.arrival_day - day), (0, 1));
    assert_eq!(
        stock_ug(world, HOME_REGION, "salt"),
        salt_before - sent.micrograms
    );
    let audit = world.conservation_audit().unwrap();
    assert!(audit.balanced);
    assert_eq!(
        audit.exported.0 - audit_before.exported.0,
        u128::from(sent.micrograms)
    );
    // Charcoal is hauled by cart from the kiln in the forest: freight is paid.
    let charcoal_before = home.item_kg(works::CHARCOAL);
    let world = &mut home.world;
    let funds_before = world.economy().player_view().funds;
    let charcoal = world
        .deliver_great_work(SALT_STORE, "charcoal", 20.0)
        .unwrap();
    assert!(charcoal.freight_silver > 0 && charcoal.arrival_day > day);
    assert_eq!(
        funds_before - world.economy().player_view().funds,
        charcoal.freight_silver
    );
    let held = charcoal_before - home.item_kg(works::CHARCOAL);
    assert!((held - 20.0).abs() < 1e-6, "{held}");
    home.audits();
    let state = home.world.great_works().unwrap();
    assert_eq!(state.delivered_ug(SALT_STORE, "salt"), 0);
    assert_eq!(state.in_transit_ug(SALT_STORE, "salt"), sent.micrograms);
    // Only what is still asked can set out.
    let rest = home
        .world
        .quote_great_work_delivery(SALT_STORE, "salt", 1e9)
        .unwrap();
    assert!(rest.micrograms + sent.micrograms <= 200_000_000_000);
    assert!(rest.micrograms + sent.micrograms > 199_999_000_000);
    // It counts on the day it arrives.
    let arrival = sent.arrival_day.max(charcoal.arrival_day);
    let mine = home.mine;
    let mut arrived = 0;
    while home.world.today() < arrival {
        step(&mut home.world, mine);
        home.audits();
        arrived += 1;
    }
    assert!(arrived >= 1);
    let state = home.world.great_works().unwrap();
    assert_eq!(state.delivered_ug(SALT_STORE, "salt"), sent.micrograms);
    assert_eq!(
        state.delivered_ug(SALT_STORE, "charcoal"),
        charcoal.micrograms
    );
    assert_eq!(state.record.len(), 2);
    assert!(state.shipments.is_empty());
    assert_eq!(state.completed_day(SALT_STORE), None);
}

#[test]
fn a_lot_below_the_grade_stays_in_the_warehouse() {
    let mut home = home();
    let world = &mut home.world;
    world.select_great_work(SALT_STORE).unwrap();
    world
        .set_great_work_data(data(|works| {
            set_goods(works, SALT_STORE, vec![good("salt", 200, Some(0.999))]);
        }))
        .unwrap();
    let before = world.save_json().unwrap();
    let stock = world
        .region(HOME_REGION)
        .unwrap()
        .industry()
        .city_stock(CityGood::Product(FactoryProduct::Salt), Some(0.999))
        .unwrap();
    // Traditional salt: about 95 % NaCl on the dry basis (PH1.md 2).
    let best = stock.best_fraction.unwrap();
    assert!((0.90..0.97).contains(&best), "{best}");
    assert_eq!(stock.passing_ug, 0);
    assert!(stock.held_ug > 0);
    assert_eq!(
        refusal(world.deliver_great_work(SALT_STORE, "salt", 10.0)),
        GreatWorkRefusal::LowQuality {
            best,
            required: 0.999
        }
    );
    assert_eq!(world.save_json().unwrap(), before);
    // The daily sending leaves it too, and the day goes on.
    world.set_great_work_daily(true).unwrap();
    let report = world.advance_day().unwrap();
    assert!(report.great_works.sent.is_empty());
}

#[test]
fn completion_pays_opens_the_next_phase_and_the_rest_can_follow() {
    let mut home = home();
    home.world.select_great_work(SALT_STORE).unwrap();
    home.world.set_great_work_data(small()).unwrap();
    home.world
        .deliver_great_work(SALT_STORE, "salt", 1_000.0)
        .unwrap();
    home.world
        .deliver_great_work(SALT_STORE, "charcoal", 1_000.0)
        .unwrap();
    assert_eq!(
        refusal(home.world.deliver_great_work(SALT_STORE, "salt", 1.0)),
        GreatWorkRefusal::NothingRemaining
    );
    let mine = home.mine;
    let mut completed = Vec::new();
    for _ in 0..10 {
        if home.world.great_work_phase() == 2 {
            break;
        }
        step_report(&mut home.world, mine, &mut completed);
    }
    assert_eq!(completed, [(SALT_STORE.to_owned(), Some(2))]);
    let state = home.world.great_works().unwrap();
    assert_eq!(state.completed_day(SALT_STORE), Some(home.world.today()));
    assert_eq!(
        rewards(&home.world, SALT_STORE).iter().sum::<i64>(),
        600_000
    );
    assert!(state.delivered_ug(SALT_STORE, "salt") >= 199_999_000_000);
    home.audits();
    // A complete work takes nothing and cannot be chosen again.
    assert_eq!(
        refusal(home.world.deliver_great_work(SALT_STORE, "salt", 1.0)),
        GreatWorkRefusal::Completed
    );
    assert!(matches!(
        home.world.select_great_work(SALT_STORE),
        Err(PlanetError::GreatWork(GreatWorkRefusal::Completed))
    ));
    // Phase 2 opened; another phase-1 work still pays, without a new phase.
    home.world.select_great_work("p2_iron_bridge").unwrap();
    home.world.select_great_work(WATERWORKS).unwrap();
    home.world
        .deliver_great_work(WATERWORKS, "quicklime", 1_000.0)
        .unwrap();
    for _ in 0..10 {
        step_report(&mut home.world, mine, &mut completed);
    }
    assert_eq!(completed.last(), Some(&(WATERWORKS.to_owned(), None)));
    assert_eq!(home.world.great_work_phase(), 2);
    assert_eq!(
        rewards(&home.world, WATERWORKS).iter().sum::<i64>(),
        900_000
    );
    assert_eq!(
        rewards(&home.world, SALT_STORE).iter().sum::<i64>(),
        600_000
    );
    home.audits();
    // The completed state survives a save.
    let saved = home.world.save_json().unwrap();
    let loaded = World::load_json(&saved).unwrap();
    assert_eq!(loaded.great_works(), home.world.great_works());
    assert_eq!(loaded.save_json().unwrap(), saved);
}

/// Advance until nothing is on the way; the day's payments of `key`.
fn arrive(world: &mut World, mine: u64, key: &str) -> Vec<(u64, bool)> {
    let mut paid = Vec::new();
    while !world.great_works().unwrap().shipments.is_empty() {
        world
            .with_region(HOME_REGION, |_, industry, _| {
                if industry.mine_yard(mine).is_some() {
                    industry.move_mine_yard_to_depot(mine)?;
                }
                Ok(())
            })
            .unwrap();
        let report = world.advance_day().unwrap();
        paid.extend(
            report
                .great_works
                .payments
                .iter()
                .filter(|p| p.work == key)
                .map(|p| (p.silver, p.completion)),
        );
    }
    paid
}

fn status_paid(world: &World, key: &str) -> u64 {
    world
        .great_work_statuses()
        .unwrap()
        .iter()
        .find(|s| s.key == key)
        .unwrap()
        .paid
}

/// PH2b: the reward is paid as the goods arrive; the payments add up to it,
/// survive a change of great work and a save, and replay the same.
#[test]
fn the_reward_is_paid_in_installments_as_the_goods_arrive() {
    let run = || {
        let mut home = home();
        let mine = home.mine;
        let world = &mut home.world;
        world.select_great_work(SALT_STORE).unwrap();
        world.set_great_work_data(small()).unwrap();
        let sent = world.deliver_great_work(SALT_STORE, "salt", 100.0).unwrap();
        // Nothing is paid, or saved, before a lot arrives.
        let saved = String::from_utf8(world.save_json().unwrap()).unwrap();
        assert!(!saved.contains("\"paid\""));
        assert!(rewards(world, SALT_STORE).is_empty());
        // Half of one of two goods: a quarter of the reward.
        let first = arrive(world, mine, SALT_STORE);
        let quarter = (600_000 * u128::from(sent.micrograms) / 200_000_000_000 / 2) as u64;
        assert!((149_990..=150_000).contains(&quarter), "{quarter}");
        assert_eq!(first, [(quarter, false)]);
        assert_eq!(rewards(world, SALT_STORE), [quarter as i64]);
        assert_eq!(status_paid(world, SALT_STORE), quarter);
        home.audits();
        // Another great work: what was paid stays, and only its own goods pay.
        let world = &mut home.world;
        world.select_great_work(WATERWORKS).unwrap();
        world
            .deliver_great_work(WATERWORKS, "quicklime", 30.0)
            .unwrap();
        arrive(world, mine, WATERWORKS);
        let half = status_paid(world, WATERWORKS);
        assert!((449_990..=450_000).contains(&half), "{half}");
        assert_eq!(status_paid(world, SALT_STORE), quarter);
        // A save keeps what was paid.
        let saved = world.save_json().unwrap();
        let mut loaded = World::load_json(&saved).unwrap();
        assert_eq!(loaded.save_json().unwrap(), saved);
        assert_eq!(status_paid(&loaded, SALT_STORE), quarter);
        loaded.set_great_work_data(small()).unwrap();
        // Back to the first work, to the end, in both.
        let mut payments = Vec::new();
        for w in [&mut *world, &mut loaded] {
            w.select_great_work(SALT_STORE).unwrap();
            w.deliver_great_work(SALT_STORE, "salt", 1_000.0).unwrap();
            w.deliver_great_work(SALT_STORE, "charcoal", 1_000.0)
                .unwrap();
            payments.push(arrive(w, mine, SALT_STORE));
        }
        assert_eq!(payments[0], payments[1]);
        assert_eq!(
            world.save_json().unwrap(),
            loaded.save_json().unwrap(),
            "the loaded game goes on the same"
        );
        // The completion pays exactly what was left.
        let (last, completion) = *payments[0].last().unwrap();
        assert!(completion && last > 0);
        assert!(
            world
                .great_works()
                .unwrap()
                .completed_day(SALT_STORE)
                .is_some()
        );
        assert_eq!(rewards(world, SALT_STORE).iter().sum::<i64>(), 600_000);
        assert_eq!(status_paid(world, SALT_STORE), 600_000);
        home.audits();
        home.world.save_json().unwrap()
    };
    assert_eq!(run(), run());
}

pub(crate) fn step_report(world: &mut World, mine: u64, completed: &mut Vec<(String, Option<u8>)>) {
    world
        .with_region(HOME_REGION, |_, industry, _| {
            if industry.mine_yard(mine).is_some() {
                industry.move_mine_yard_to_depot(mine)?;
            }
            Ok(())
        })
        .unwrap();
    let report = world.advance_day().unwrap();
    for key in report.great_works.completed {
        completed.push((key, report.great_works.phase));
    }
}

#[test]
fn daily_sending_saves_mid_way_and_replays_the_same() {
    let run = || {
        let mut home = home();
        home.world.select_great_work(SALT_STORE).unwrap();
        home.world
            .set_great_work_data(data(|works| {
                set_goods(
                    works,
                    SALT_STORE,
                    vec![
                        good("salt", 50_000, Some(0.90)),
                        good("charcoal", 9_000, None),
                    ],
                );
            }))
            .unwrap();
        home.world.set_great_work_daily(true).unwrap();
        let mine = home.mine;
        let mut sent = Vec::new();
        for _ in 0..4 {
            step(&mut home.world, mine);
            home.audits();
        }
        let state = home.world.great_works().unwrap();
        sent.extend(state.record.iter().cloned());
        sent.extend(state.shipments.iter().cloned());
        (home, sent)
    };
    let (mut first, sent) = run();
    // Everything in the warehouse went each day, today's production included.
    assert!(sent.len() >= 6, "{sent:?}");
    assert!(sent.iter().any(|s| s.item == "salt"));
    assert!(sent.iter().any(|s| s.item == "charcoal"));
    assert_eq!(stock_ug(&first.world, HOME_REGION, "salt"), 0);
    assert!(!first.world.great_works().unwrap().shipments.is_empty());
    let (second, _) = run();
    let saved = first.world.save_json().unwrap();
    assert_eq!(second.world.save_json().unwrap(), saved);
    // A save with lots on the way loads and goes on as the game did.
    let mut loaded = World::load_json(&saved).unwrap();
    assert_eq!(loaded.save_json().unwrap(), saved);
    let data = first.world.great_work_data().clone();
    loaded.set_great_work_data(data).unwrap();
    for _ in 0..3 {
        first.world.advance_day().unwrap();
        loaded.advance_day().unwrap();
    }
    assert_eq!(
        first.world.save_json().unwrap(),
        loaded.save_json().unwrap()
    );
}

/// Goods of another region are first shipped to the work's region, and leave
/// its depot from there.
#[test]
fn salt_shipped_to_another_city_is_delivered_from_its_depot() {
    let mut home = home();
    support::open(&mut home.world, 2, BaseKind::ResearchStation);
    let world = &mut home.world;
    world
        .set_great_work_data(data(|works| {
            let store = works.iter_mut().find(|w| w.key == SALT_STORE).unwrap();
            store.region = 2;
            store.goods = vec![good("salt", 300, Some(0.90))];
        }))
        .unwrap();
    world.select_great_work(SALT_STORE).unwrap();
    assert_eq!(
        refusal(world.deliver_great_work(SALT_STORE, "salt", 10.0)),
        GreatWorkRefusal::NothingHeld
    );
    let factory = home.saltworks;
    world
        .send(
            HOME_REGION,
            2,
            RouteKind::Road,
            ShipmentSource::Warehouse { factory },
            200.0,
        )
        .unwrap();
    while !world.network().shipments().is_empty() {
        world.advance_day().unwrap();
    }
    let depot = stock_ug(world, 2, "salt");
    assert!(depot > 199_000_000_000, "{depot}");
    let sent = world.deliver_great_work(SALT_STORE, "salt", 50.0).unwrap();
    assert_eq!(
        (sent.freight_silver, sent.arrival_day - world.today()),
        (0, 1)
    );
    assert_eq!(stock_ug(world, 2, "salt"), depot - sent.micrograms);
    audits(world);
    world.advance_day().unwrap();
    assert_eq!(
        world
            .great_works()
            .unwrap()
            .delivered_ug(SALT_STORE, "salt"),
        sent.micrograms
    );
    audits(world);
}

/// Part of the glass leaves with its share of each grade (called by the
/// glassworks test, which makes glass in region 5).
pub(crate) fn part_of_the_glass_is_delivered(world: &mut World) {
    let mut works_data = (*GreatWorkData::bundled().unwrap()).clone();
    let windows = works_data
        .works
        .iter_mut()
        .find(|w| w.key == "p2_capital_windows")
        .unwrap();
    windows.phase = 1;
    windows.region = 5;
    let mut trial = world.clone();
    trial.set_great_work_data(works_data).unwrap();
    trial.select_great_work("p2_capital_windows").unwrap();
    let held = stock_ug(&trial, 5, "glass") as f64 / KG;
    let sent = trial
        .deliver_great_work("p2_capital_windows", "glass", held / 4.0)
        .unwrap();
    // The glassworks stands at the city: no freight, one day.
    assert_eq!(
        (sent.freight_silver, sent.arrival_day - trial.today()),
        (0, 1)
    );
    let industry = trial.region(5).unwrap().industry();
    let left = industry.works_item_kg(works::GLASS).unwrap();
    assert!((left - 0.75 * held).abs() < 1e-6 * held, "{left} of {held}");
    let pool: f64 = industry.glass_grades().values().sum();
    assert!((pool - left).abs() < 1e-9 * left);
    // Not saved: the data here is the test's own.
    audits(&trial);
}
