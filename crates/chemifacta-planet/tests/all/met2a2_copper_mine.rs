//! MET2a-2: the mine of atacamite (the copper oxide ore of the arid plateau)
//! keeps whole-ore lots at the yard, like the hematite mine (MET1d-2). The
//! composition is the deposit's, the copper is the ledger substance's, and the
//! account balances. Ordinary minerals are unchanged.
use chemifacta_core::element::ElementTable;
use chemifacta_economy::{Economy, LedgerCategory, regional::mine::MineOutput};
use chemifacta_industry::scenario::fully_surveyed_knowledge;
use chemifacta_planet::*;
use chemifacta_world::{DepositId, Mineral};

const ARID: u32 = 6;

fn planet() -> World {
    let mut economy = Economy::new(12).unwrap();
    economy
        .credit(LedgerCategory::Sale, 500_000_000, "MET2a-2 test capital")
        .unwrap();
    let mut world = World::new(PlanetConfig::bundled().unwrap(), 0x4348_454d, economy).unwrap();
    world.send_expedition(ARID).unwrap();
    while world.knowledge().region(ARID).unwrap().report.is_none() {
        world.advance_day().unwrap();
    }
    world.establish(ARID, BaseKind::FactorySite).unwrap();
    let fresh = world.config().generate_region(world.seed(), ARID).unwrap();
    let knowledge = fully_surveyed_knowledge(&fresh).unwrap();
    world
        .with_region(ARID, |r, industry, _| {
            for report in knowledge.reports() {
                industry.apply_survey(r, report.clone())?;
            }
            Ok(())
        })
        .unwrap();
    world
}

fn deposit(world: &World, mineral: Mineral) -> Option<DepositId> {
    world
        .region(ARID)
        .unwrap()
        .region()
        .truth()
        .deposits()
        .iter()
        .find(|d| d.mineral == mineral)
        .map(|d| d.id)
}

#[test]
fn atacamite_mines_keep_whole_ore_lots_at_the_yard() {
    let mut world = planet();
    let d = deposit(&world, Mineral::Atacamite).expect("the plateau has an atacamite deposit");
    let mine = world.build_mine(ARID, d, 2_000_000).unwrap();
    let refused = world.with_region(ARID, |_, industry, _| {
        Ok(industry.set_mine_output(mine, MineOutput::Separated)?)
    });
    assert!(refused.is_err());
    world.advance_day().unwrap();
    let industry = world.region(ARID).unwrap().industry();
    let yard = industry.mine_yard(mine).unwrap();
    assert_eq!(yard.lot.material, "material.atacamite_ore_lump");
    let e = ElementTable::builtin().unwrap();
    let cu = yard.lot.element_mol(&e).unwrap()["Cu"];
    assert!(cu > 0.0, "copper of the ore: {cu}");
    assert!(yard.lot.mass_kg(&e).unwrap() > 0.0);
    assert!(world.conservation_audit().unwrap().balanced);
}
