//! PH1c (docs/process/PH1c.md): what the phases open in the society — the
//! regions a survey party may go to, the institute's researcher limit and the
//! size of special orders. Only in a game that turned the limits on at its
//! start; any other game is as before.
use chemifacta_economy::{Economy, LedgerCategory, SocietyScale};
use chemifacta_planet::*;

use crate::ph1b_great_work::{home, small, step_report};
use crate::support;

const SALT_STORE: &str = "p1_salt_store";

fn new_game() -> World {
    let mut economy = Economy::new(12).unwrap();
    economy
        .credit(LedgerCategory::Sale, 500_000_000, "PH1c test capital")
        .unwrap();
    World::new(PlanetConfig::bundled().unwrap(), support::SEED, economy).unwrap()
}

fn region_locked<T: std::fmt::Debug>(result: Result<T>) -> bool {
    matches!(
        result,
        Err(PlanetError::GreatWork(GreatWorkRefusal::RegionLocked))
    )
}

fn scale(phase: u8, order_multiplier: u32) -> SocietyScale {
    SocietyScale {
        phase,
        order_multiplier,
    }
}

#[test]
fn a_game_without_limits_is_not_limited() {
    let mut world = new_game();
    assert!(world.society_limits().is_none());
    assert!(world.economy().society_scale().is_none());
    let data = world.great_work_data().clone();
    assert_eq!(data.researcher_limit(world.economy()), None);
    for n in 2..=6 {
        world.quote_expedition(n).unwrap();
    }
    world.send_expedition(4).unwrap();
}

#[test]
fn phase_one_keeps_survey_parties_at_home() {
    let mut world = new_game();
    assert!(world.start_society_limits().unwrap());
    assert!(!world.start_society_limits().unwrap());
    assert_eq!(world.economy().society_scale(), Some(scale(1, 1)));
    let limits = world.society_limits().unwrap();
    assert_eq!(limits.survey_regions, [1]);
    assert_eq!(limits.researcher_limit, 4);
    let data = world.great_work_data().clone();
    assert_eq!(data.researcher_limit(world.economy()), Some(4));
    let funds = world.economy().player_view().funds;
    for n in 2..=6 {
        assert!(region_locked(world.quote_expedition(n)), "{n}");
        assert!(region_locked(world.send_expedition(n)), "{n}");
    }
    assert_eq!(world.economy().player_view().funds, funds);
    assert_eq!(
        GreatWorkRefusal::RegionLocked.key(),
        "great_work.refusal.region_locked"
    );
    // The founding region takes a base as before.
    world
        .establish(HOME_REGION, BaseKind::ResearchStation)
        .unwrap();
}

#[test]
fn a_region_surveyed_earlier_takes_no_base_before_its_phase() {
    let mut world = new_game();
    world.send_expedition(2).unwrap();
    while world.knowledge().region(2).unwrap().stage == KnowledgeStage::Rumor {
        world.advance_day().unwrap();
    }
    world.start_society_limits().unwrap();
    assert!(region_locked(
        world.quote_base(2, BaseKind::ResearchStation)
    ));
    assert!(region_locked(world.establish(2, BaseKind::ResearchStation)));
    assert!(!world.regions().contains_key(&2));
}

#[test]
fn completing_a_great_work_opens_the_next_phase_to_the_society() {
    let mut home = home();
    home.world.start_society_limits().unwrap();
    assert!(region_locked(home.world.quote_expedition(2)));
    home.world.select_great_work(SALT_STORE).unwrap();
    home.world.set_great_work_data(small()).unwrap();
    for item in ["salt", "charcoal"] {
        home.world
            .deliver_great_work(SALT_STORE, item, 1_000.0)
            .unwrap();
    }
    let mine = home.mine;
    let mut completed = Vec::new();
    for _ in 0..10 {
        if home.world.great_work_phase() == 2 {
            break;
        }
        assert_eq!(home.world.economy().society_scale(), Some(scale(1, 1)));
        step_report(&mut home.world, mine, &mut completed);
    }
    assert_eq!(completed, [(SALT_STORE.to_owned(), Some(2))]);
    assert_eq!(home.world.economy().society_scale(), Some(scale(2, 3)));
    assert_eq!(
        home.world
            .great_work_data()
            .researcher_limit(home.world.economy()),
        Some(8)
    );
    for n in [2, 3, 5] {
        home.world.quote_expedition(n).unwrap();
    }
    for n in [4, 6] {
        assert!(region_locked(home.world.quote_expedition(n)), "{n}");
    }
    home.world.send_expedition(2).unwrap();
    home.audits();
    // The limits and the phase survive a save, and replay the same.
    let saved = home.world.save_json().unwrap();
    let mut loaded = World::load_json(&saved).unwrap();
    assert_eq!(loaded.save_json().unwrap(), saved);
    assert_eq!(loaded.society_limits().unwrap().number, 2);
    assert!(region_locked(loaded.quote_expedition(4)));
    for _ in 0..3 {
        home.world.advance_day().unwrap();
        loaded.advance_day().unwrap();
    }
    assert_eq!(loaded.save_json().unwrap(), home.world.save_json().unwrap());
}

#[test]
fn revised_phase_data_reaches_a_running_game_with_limits() {
    let mut limited = new_game();
    limited.start_society_limits().unwrap();
    let mut plain = new_game();
    let mut data = (*GreatWorkData::bundled().unwrap()).clone();
    data.phases[0].order_multiplier = 2;
    limited.set_great_work_data(data.clone()).unwrap();
    plain.set_great_work_data(data).unwrap();
    limited.advance_day().unwrap();
    plain.advance_day().unwrap();
    assert_eq!(limited.economy().society_scale(), Some(scale(1, 2)));
    assert_eq!(plain.economy().society_scale(), None);
}
