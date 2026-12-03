//! MET2a-2: a save made without any copper work or sale carries none of the
//! new items (they are optional and omitted when unset), so an old save and
//! a save of the same world without copper are written with the same fields.
//! This is a structural check; a byte comparison with the base commit's code
//! was not run (it needs a second build).
use chemifacta_economy::{Economy, LedgerCategory};
use chemifacta_planet::*;

fn world() -> World {
    let mut economy = Economy::new(12).unwrap();
    economy
        .credit(LedgerCategory::Sale, 500_000_000, "MET2a-2 save shape")
        .unwrap();
    let mut world = World::new(PlanetConfig::bundled().unwrap(), 0x4348_454d, economy).unwrap();
    world.send_expedition(6).unwrap();
    while world.knowledge().region(6).unwrap().report.is_none() {
        world.advance_day().unwrap();
    }
    world.establish(6, BaseKind::FactorySite).unwrap();
    for _ in 0..3 {
        world.advance_day().unwrap();
    }
    world
}

#[test]
fn a_save_without_copper_work_has_no_copper_fields() {
    let saved = world().save_json().unwrap();
    let text = String::from_utf8(saved).unwrap();
    for key in ["cement_copper", "wet_copper", "tailings", "WetCopper"] {
        assert!(!text.contains(key), "{key} is written without copper work");
    }
    // Round trip, and the copy saves the same bytes.
    let loaded = World::load_json(text.as_bytes()).unwrap();
    assert_eq!(loaded.save_json().unwrap(), text.as_bytes());
}
