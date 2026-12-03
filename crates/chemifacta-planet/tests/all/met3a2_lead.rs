//! MET3a-2: the lead works and the lead market through the planet: galena,
//! iron ore, limestone and coal mined in region 3, coke made, a lead blast
//! furnace and a reverberatory works fed from the warehouse, the bullion sold
//! on the city's lead market, every audit balanced; and the two lead location
//! comparisons (「鉛（反射炉）」「鉛（溶鉱炉）」).
use chemifacta_economy::{
    Economy, LedgerCategory, Ware,
    regional::{
        mine::MineOutput,
        works::{self, WorksKind},
    },
};
use chemifacta_industry::scenario::fully_surveyed_knowledge;
use chemifacta_planet::*;
use chemifacta_world::{DepositId, Mineral, Position};

const HILLS: RegionNumber = 3;

fn planet() -> World {
    let mut economy = Economy::new(12).unwrap();
    economy
        .credit(LedgerCategory::Sale, 900_000_000, "MET3a-2 test capital")
        .unwrap();
    let mut world = World::new(PlanetConfig::bundled().unwrap(), 0x4348_454d, economy).unwrap();
    world.send_expedition(HILLS).unwrap();
    while world.knowledge().region(HILLS).unwrap().report.is_none() {
        world.advance_day().unwrap();
    }
    world.establish(HILLS, BaseKind::FactorySite).unwrap();
    let fresh = world.config().generate_region(world.seed(), HILLS).unwrap();
    let knowledge = fully_surveyed_knowledge(&fresh).unwrap();
    world
        .with_region(HILLS, |r, industry, _| {
            for report in knowledge.reports() {
                industry.apply_survey(r, report.clone())?;
            }
            Ok(())
        })
        .unwrap();
    world
}

fn deposit(world: &World, mineral: Mineral) -> DepositId {
    world
        .region(HILLS)
        .unwrap()
        .region()
        .truth()
        .deposits()
        .iter()
        .find(|d| d.mineral == mineral)
        .unwrap()
        .id
}

fn city(world: &World) -> Position {
    world.region(HILLS).unwrap().region().truth().cities()[0].position
}

fn audits(world: &World) {
    assert!(world.conservation_audit().unwrap().balanced);
    for s in world.regions().values() {
        let audit = s.industry().works_audit().unwrap();
        assert!(audit.balanced, "works account {}", audit.max_relative_error);
    }
}

/// Mines of galena, iron ore, limestone and coal (lots in the depot) and
/// coke ovens, run until the coke and the lots are there.
fn supplied() -> World {
    let mut world = planet();
    let mut ids = Vec::new();
    for mineral in [
        Mineral::Galena,
        Mineral::Hematite,
        Mineral::Limestone,
        Mineral::Coal,
    ] {
        let id = world
            .build_mine(HILLS, deposit(&world, mineral), 12_000_000)
            .unwrap();
        ids.push((id, mineral));
    }
    world
        .with_region(HILLS, |_, industry, _| {
            for (id, mineral) in &ids {
                if matches!(mineral, Mineral::Limestone | Mineral::Coal) {
                    industry.set_mine_output(*id, MineOutput::Lots)?;
                }
            }
            Ok(())
        })
        .unwrap();
    for _ in 0..2 {
        world.advance_day().unwrap();
    }
    world
        .with_region(HILLS, |_, industry, _| {
            for (id, _) in &ids {
                if industry.mine_yard(*id).is_some() || industry.mine_seam_yard(*id).is_some() {
                    industry.move_mine_yard_to_depot(*id)?;
                }
            }
            Ok(())
        })
        .unwrap();
    let at = city(&world);
    world
        .build_works(HILLS, WorksKind::CokeOvens, at, 3_000_000, None, None)
        .unwrap();
    for _ in 0..3 {
        world.advance_day().unwrap();
    }
    world
}

#[test]
fn the_galena_deposit_is_the_last_of_the_hills_and_a_lots_only_ore() {
    let world = planet();
    let deposits = world.region(HILLS).unwrap().region().truth().deposits();
    let last = deposits.last().unwrap();
    assert_eq!(last.mineral, Mineral::Galena);
    assert_eq!(last.id.0, deposits.len() as u64);
    // The four older deposits keep their numbers and minerals.
    let first: Vec<_> = deposits[..deposits.len() - 1]
        .iter()
        .map(|d| (d.id.0, d.mineral))
        .collect();
    assert_eq!(
        first,
        [
            (1, Mineral::Limestone),
            (2, Mineral::Coal),
            (3, Mineral::Hematite),
            (4, Mineral::Pyrite)
        ]
    );
}

#[test]
fn a_lead_blast_furnace_makes_bullion_that_sells_on_the_lead_market() {
    let mut world = supplied();
    let coke = world
        .region(HILLS)
        .unwrap()
        .industry()
        .works_item_kg(works::COKE)
        .unwrap();
    assert!(coke > 0.0, "the ovens made coke");
    assert!(!world.economy().ware_market_started(Ware::Lead));
    let at = city(&world);
    world
        .build_works(
            HILLS,
            WorksKind::LeadBlastFurnaceWorks,
            at,
            2_000_000,
            None,
            None,
        )
        .unwrap();
    // The first lead works opens the lead market (captured once).
    assert!(world.economy().ware_market_started(Ware::Lead));
    for _ in 0..4 {
        world.advance_day().unwrap();
        audits(&world);
    }
    let held = world
        .region(HILLS)
        .unwrap()
        .industry()
        .works_item_kg(works::LEAD_BULLION)
        .unwrap();
    assert!(held > 0.0, "bullion made");
    let record = world
        .region(HILLS)
        .unwrap()
        .industry()
        .works()
        .values()
        .find(|w| w.kind == WorksKind::LeadBlastFurnaceWorks)
        .unwrap()
        .last
        .clone()
        .expect("a working day")
        .lead_blast
        .expect("a lead blast day");
    assert!(record.slag_checks.len() == 3 && record.silver_in_bullion_kg > 0.0);
    // Sell it: priced at the city, paid on arrival, the silver goes with it.
    let quote = world.quote_ware(HILLS, Ware::Lead).unwrap();
    assert!(quote.amount > 0 && quote.base_price_per_kg == 15.7);
    let sale = world.sell_ware(HILLS, Ware::Lead).unwrap();
    assert_eq!(sale.quote.mass_kg.value, held);
    assert!(sale.quote.amount > 0);
    // The works keep running: after the day only what was made since is held
    // (less than the sold lot plus a day's output).
    world.advance_day().unwrap();
    let after = world
        .region(HILLS)
        .unwrap()
        .industry()
        .works_item_kg(works::LEAD_BULLION)
        .unwrap();
    assert!(
        after < held,
        "the sold bullion left the warehouse: {after} < {held}"
    );
    audits(&world);
}

#[test]
fn thirty_days_of_both_lead_works_keep_every_audit_balanced_and_repeat() {
    let run = || {
        let mut world = supplied();
        let at = city(&world);
        for kind in [
            WorksKind::LeadReverberatoryWorks,
            WorksKind::LeadBlastFurnaceWorks,
        ] {
            world
                .build_works(HILLS, kind, at, 1_000_000, None, None)
                .unwrap();
        }
        for day in 0..30 {
            world.advance_day().unwrap();
            if day % 10 == 9 {
                audits(&world);
            }
        }
        world
    };
    let a = run();
    let b = run();
    assert_eq!(a.save_json().unwrap(), b.save_json().unwrap());
    let bytes = a.save_json().unwrap();
    let loaded = World::load_json(&bytes).unwrap();
    assert_eq!(loaded.save_json().unwrap(), bytes);
}

#[test]
fn the_reverberatory_comparison_prices_each_surveyed_galena_source() {
    let world = planet();
    let c = world
        .compare_lead_sites(HILLS, LeadWorks::Reverberatory)
        .unwrap();
    assert!(!c.unestimated && c.works == LeadWorks::Reverberatory);
    assert_eq!(c.note, NOTE_REVERBERATORY);
    let mut last = f64::NEG_INFINITY;
    let mut priced = 0;
    for site in &c.sites {
        let Some(e) = &site.estimate else {
            last = f64::INFINITY;
            continue;
        };
        priced += 1;
        let sum: f64 = e.costs.values().sum();
        assert!((sum - e.total_cost_per_t).abs() < 1e-6 * sum.max(1.0));
        assert!(e.total_cost_per_t >= last, "not cheapest first");
        last = e.total_cost_per_t;
        for key in [
            "raw:ore",
            "transport:ore",
            "wages",
            "upkeep",
            "capital",
            "power",
        ] {
            assert!(e.costs.contains_key(key), "missing {key}");
        }
        assert!(e.ore_kg_per_t > 1000.0 && e.bullion_t_per_day > 0.0);
        assert!(e.so2_kg_per_t > 0.0 && e.dust_kg_per_t > 0.0);
        assert!(e.coke_kg_per_t == 0.0);
    }
    assert!(priced > 0);
    assert_eq!(
        world
            .compare_lead_sites(HILLS, LeadWorks::Reverberatory)
            .unwrap(),
        c
    );
}

#[test]
fn the_blast_furnace_comparison_needs_a_carbonized_coal_and_prices_the_flux_and_coke() {
    let world = planet();
    let c = world
        .compare_lead_sites(HILLS, LeadWorks::BlastFurnace)
        .unwrap();
    assert!(c.unestimated, "no coal has been carbonized");
    assert_eq!(c.note, NOTE_BLAST_FURNACE);
    assert!(c.sites.iter().all(|s| s.estimate.is_none()));
    let world = supplied();
    let c = world
        .compare_lead_sites(HILLS, LeadWorks::BlastFurnace)
        .unwrap();
    assert!(!c.unestimated);
    let best = c.sites[0].estimate.clone().expect("estimated");
    let sum: f64 = best.costs.values().sum();
    assert!((sum - best.total_cost_per_t).abs() < 1e-6 * sum.max(1.0));
    for key in [
        "raw:ore",
        "raw:iron_ore",
        "raw:limestone",
        "raw:coke",
        "transport:coke",
        "wages",
    ] {
        assert!(best.costs.contains_key(key), "missing {key}");
    }
    // Per kg of ore: 0.40 iron ore, 0.25 limestone, coke 12 % of the charge.
    assert!((best.iron_ore_kg_per_t / best.ore_kg_per_t - 0.40).abs() < 1e-9);
    assert!((best.limestone_kg_per_t / best.ore_kg_per_t - 0.25).abs() < 1e-9);
    assert!((best.coke_kg_per_t / best.ore_kg_per_t - 0.12 * 1.65).abs() < 1e-9);
    // The reverberatory works needs no flux or coke; the blast furnace wins
    // lead from more of the ore (0.91) than the batch does not claim, so the
    // two comparisons differ.
    let rev = world
        .compare_lead_sites(HILLS, LeadWorks::Reverberatory)
        .unwrap();
    assert_ne!(
        rev.sites[0].estimate.as_ref().unwrap().total_cost_per_t,
        best.total_cost_per_t
    );
}
