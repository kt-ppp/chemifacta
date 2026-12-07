//! MET2a-2: the wet copper works at the region level. The day's atacamite ore
//! arrives as a lot from another region (as the coke ovens' coal does), the
//! chamber acid is in the depot, the pig iron in the warehouse. The cement
//! copper goes to the warehouse, the spent liquor to the river, the hydrogen to
//! the air; the works' element account and the region's mass account balance.
use crate::cpu_time::CpuTimer;
use chemifacta_core::metallurgy::{
    blast_furnace::PIG_IRON_RECORD,
    lot::{Component, Lot},
    thermo::Species,
};
use chemifacta_economy::{
    Economy, LedgerCategory, LedgerRegion,
    regional::{
        RegionalIndustry,
        works::{CEMENT_COPPER, ORE_ATACAMITE, PIG_IRON, WorksKind},
    },
};
use chemifacta_environment::{Chemical, Micrograms, Phase, Stock};
use chemifacta_industry::scenario::fully_surveyed_knowledge;
use chemifacta_world::Region;

fn surveyed_region() -> Region {
    let mut region = Region::generate(0x4348454d).unwrap();
    for report in fully_surveyed_knowledge(&region).unwrap().reports() {
        region.apply_survey(report.clone()).unwrap();
    }
    region
}

fn ug(kg: f64) -> Micrograms {
    Micrograms((kg * 1e9).round() as u128)
}

/// Atacamite ore as the mine lot keeps it: the copper oxide and the quartz
/// gangue (kg of each).
fn atacamite_ore(atacamite_kg: f64, quartz_kg: f64) -> (Stock, Lot) {
    let at_mol = atacamite_kg / 0.21356;
    let q_mol = quartz_kg / 0.06008;
    let lot = Lot::new(
        ORE_ATACAMITE,
        "test-atacamite",
        vec![
            Component::Chemical {
                record: "substance.atacamite".into(),
                formula: "Cu2Cl(OH)3".into(),
                phase: "s".into(),
                mol: at_mol,
            },
            Component::Phase {
                species: Species::Quartz,
                mol: q_mol,
            },
        ],
    );
    let stock = Stock::new([
        (
            Chemical::new("Cu2Cl(OH)3", Phase::Solid).unwrap(),
            ug(atacamite_kg),
        ),
        (Chemical::new("SiO2", Phase::Solid).unwrap(), ug(quartz_kg)),
    ])
    .unwrap();
    (stock, lot)
}

fn pig_iron(fe_mol: f64) -> Lot {
    Lot::new(
        PIG_IRON_RECORD,
        "test-pig",
        vec![
            Component::Phase {
                species: Species::Iron,
                mol: fe_mol,
            },
            Component::Phase {
                species: Species::Carbon,
                mol: fe_mol * 0.04 / 0.96 * 55.845 / 12.011,
            },
        ],
    )
}

fn chamber_acid() -> Stock {
    Stock::new([
        (Chemical::new("H2SO4", Phase::Liquid).unwrap(), ug(3.0)),
        (Chemical::new("H2O", Phase::Liquid).unwrap(), ug(1.0)),
    ])
    .unwrap()
}

/// Runs the wet copper day once and returns the record and the cement copper
/// held, for the checks and the determinism check.
fn wet_day() -> (String, f64) {
    let (fingerprint, held, _, _) = wet_day_then_sell(0.0);
    (fingerprint, held)
}

/// Runs the day, then sells `sell_kg` of the warehouse's cement copper to the
/// refiner; returns the fingerprint, the copper held before the sale, the kg
/// left after it and the silver paid.
fn wet_day_then_sell(sell_kg: f64) -> (String, f64, f64, u64) {
    let mut region = surveyed_region();
    let mut economy = Economy::new(93).unwrap();
    economy
        .credit(LedgerCategory::Sale, 200_000_000, "MET2a-2 test capital")
        .unwrap();
    let pos = region.truth().cities()[0].position;
    let mut runtime = RegionalIndustry::new(&mut region).unwrap();
    let (ore_stock, ore_lot) = atacamite_ore(10.0, 30.0);
    runtime
        .receive_interregion_lot(2, "test-atacamite", &ore_stock, &ore_lot)
        .unwrap();
    runtime
        .receive_works_item(PIG_IRON, &pig_iron(400_000.0))
        .unwrap();
    runtime
        .receive_interregion("sulfuric_acid", &chamber_acid())
        .unwrap();
    let id = runtime
        .build_works_in(
            &region,
            WorksKind::WetCopperWorks,
            pos,
            10_000,
            None,
            None,
            None,
            &mut economy,
            LedgerRegion::HOME,
        )
        .unwrap();
    runtime.advance_day(&mut region, &mut economy).unwrap();
    let m = runtime.conservation_audit(&region).unwrap();
    assert!(m.balanced, "regional mass audit failed: {m:?}");
    let w = runtime.works_audit().unwrap();
    assert!(w.balanced, "works element audit failed: {w:?}");
    let record = runtime.works()[&id].last.clone().expect("a working day");
    crate::met2b3_copper_smelter::dump_record("wet_copper", &record);
    let fingerprint = format!("{record:?}");
    let wet = record.wet_copper.clone().expect("a wet copper day");
    assert!(wet.ore_kg > 0.0, "{wet:?}");
    assert!(wet.copper_in_ore_kg > 0.0, "{wet:?}");
    assert!(wet.copper_in_cement_kg > 0.0, "{wet:?}");
    assert!(
        wet.copper_in_cement_kg <= wet.copper_in_ore_kg * (1.0 + 1e-9),
        "{wet:?}"
    );
    // Copper of the day's ore goes to the cement copper, the river and the
    // tailings and nowhere else.
    let out = wet.copper_in_cement_kg + wet.copper_to_river_kg + wet.copper_to_tailings_kg;
    assert!(
        (out - wet.copper_in_ore_kg).abs() < 1e-6 * wet.copper_in_ore_kg,
        "copper account {out} vs {}",
        wet.copper_in_ore_kg
    );
    assert!(wet.tailings_kg > 0.0);
    // The day's reagents are the stoichiometry with the works' excess
    // (data/economy/works.toml: acid 20 %, iron 2.0 times from the sources, MET2b-1.2):
    // 0.75 mol H2SO4 and 1 mol Fe per mol Cu.
    let cu_mol = wet.copper_in_ore_kg / 0.063546;
    assert!(
        (wet.h2so4_kg - 1.2 * 0.75 * cu_mol * 0.098079).abs() < 1e-3 * wet.h2so4_kg,
        "acid {} for {} kg Cu",
        wet.h2so4_kg,
        wet.copper_in_ore_kg
    );
    assert!(
        (wet.iron_kg - 2.0 * cu_mol * 0.055845).abs() < 1e-3 * wet.iron_kg,
        "iron {} for {} kg Cu",
        wet.iron_kg,
        wet.copper_in_ore_kg
    );
    // The location comparison (planet `copper_site`) takes its recovery and the
    // cake's copper share from this reference day; they must stay what it holds.
    let recovery = wet.copper_in_cement_kg / wet.copper_in_ore_kg;
    let share = wet.copper_in_cement_kg / wet.cement_kg;
    assert!((recovery - 0.88100).abs() < 1e-4, "recovery {recovery}");
    assert!((share - 0.50941).abs() < 1e-4, "copper share {share}");
    let held = runtime.works_item_kg(CEMENT_COPPER).unwrap();
    assert!(held > 0.0, "cement copper held {held}");
    let funds_before = economy.funds();
    let mut paid = 0;
    let mut left = held;
    if sell_kg > 0.0 {
        let _ = runtime.take_cement_copper_for_sale(sell_kg).unwrap();
        let fraction = runtime.cement_copper_fraction().unwrap();
        let sale = economy.sell_cement_copper_in(sell_kg, fraction, 0).unwrap();
        paid = sale.quote.amount;
        left = runtime.works_item_kg(CEMENT_COPPER).unwrap();
        assert!((held - sell_kg - left).abs() < 1e-9 * held, "{held} {left}");
        assert_eq!(economy.funds(), funds_before + paid);
        let audit = runtime.works_audit().unwrap();
        assert!(audit.balanced, "works account {audit:?}");
        // ECON3b.1: a save written after a part of the cement copper was sold loads and
        // writes the same bytes (the places of the item follow the mass that is left).
        let bytes = runtime.save_json().unwrap();
        let loaded = RegionalIndustry::load_json(&bytes, &region).unwrap();
        assert_eq!(loaded.save_json().unwrap(), bytes);
    }
    (fingerprint, held, left, paid)
}

#[test]
fn the_warehouse_copper_sold_to_the_refiner_leaves_and_is_paid() {
    let (_, held, left, paid) = wet_day_then_sell(0.5);
    assert!(held > 0.5, "{held}");
    assert!(left > 0.0 && left < held);
    // The refiner pays for the copper the cake holds less the deduction of 1.3 units, at
    // 64.6 silver/kg of copper less the toll of 0.56 (ECON3b), at the middle of the first
    // 0.5 kg (q = 0.25).
    let share = 0.50941;
    let expected: f64 = (share - 0.013) * (48.45 / 0.75 - 0.56) * (1.0 - 0.5 * 0.25 / 1000.0) * 0.5;
    assert_eq!(paid, expected.floor() as u64, "{paid} vs {expected}");
}

#[test]
fn a_wet_copper_day_makes_cement_copper_and_balances() {
    let _ = wet_day();
}

#[test]
fn the_same_wet_copper_day_repeats_exactly() {
    let first = wet_day();
    let second = wet_day();
    assert_eq!(first.0, second.0);
    assert_eq!(first.1.to_bits(), second.1.to_bits());
}

/// The day's time with the wet works running every day (the stocks are put
/// back each day, so each day is a working day). Printed, not asserted: the
/// tests build in debug, so these are debug-build numbers.
#[test]
fn the_wet_copper_day_time_is_reported() {
    let mut region = surveyed_region();
    let mut economy = Economy::new(93).unwrap();
    economy
        .credit(LedgerCategory::Sale, 200_000_000, "MET2a-2 timing")
        .unwrap();
    let pos = region.truth().cities()[0].position;
    let mut runtime = RegionalIndustry::new(&mut region).unwrap();
    runtime
        .build_works_in(
            &region,
            WorksKind::WetCopperWorks,
            pos,
            10_000,
            None,
            None,
            None,
            &mut economy,
            LedgerRegion::HOME,
        )
        .unwrap();
    let days = 20;
    let mut spent = std::time::Duration::ZERO;
    for _ in 0..days {
        let (ore_stock, ore_lot) = atacamite_ore(10.0, 30.0);
        runtime
            .receive_interregion_lot(2, "test-atacamite", &ore_stock, &ore_lot)
            .unwrap();
        runtime
            .receive_works_item(PIG_IRON, &pig_iron(400_000.0))
            .unwrap();
        runtime
            .receive_interregion("sulfuric_acid", &chamber_acid())
            .unwrap();
        let start = CpuTimer::start();
        runtime.advance_day(&mut region, &mut economy).unwrap();
        spent += start.elapsed();
    }
    eprintln!(
        "WET_DAY_TIME debug build: {:.2} ms per day over {days} working days",
        spent.as_secs_f64() * 1000.0 / days as f64
    );
    assert!(runtime.works_audit().unwrap().balanced);
}

/// MET2b-1.2: the day at the surveyed deposit's grade (about 2.5 % Cu), with the
/// iron and water from the sources (iron 2.0 times the stoichiometric, water 2.0
/// kg per kg of ore). The copper recovered and the copper that goes to the river
/// are recorded in docs/process/MET2.md 16; the test pins their ranges, the
/// element account, and the iron that is picked out of the cake and returned.
#[test]
fn the_day_at_the_surveyed_grade_recovers_most_copper_and_returns_the_coarse_iron() {
    let mut region = surveyed_region();
    let mut economy = Economy::new(93).unwrap();
    economy
        .credit(LedgerCategory::Sale, 200_000_000, "MET2b-1.2 test capital")
        .unwrap();
    let pos = region.truth().cities()[0].position;
    let mut runtime = RegionalIndustry::new(&mut region).unwrap();
    // 40 kg of ore holding 2.5 % copper as atacamite: 1.678 kg of the mineral.
    let atacamite_kg = 40.0 * 0.025 / 0.5959;
    let (ore_stock, ore_lot) = atacamite_ore(atacamite_kg, 40.0 - atacamite_kg);
    runtime
        .receive_interregion_lot(2, "test-atacamite", &ore_stock, &ore_lot)
        .unwrap();
    runtime
        .receive_works_item(PIG_IRON, &pig_iron(400_000.0))
        .unwrap();
    runtime
        .receive_interregion("sulfuric_acid", &chamber_acid())
        .unwrap();
    let id = runtime
        .build_works_in(
            &region,
            WorksKind::WetCopperWorks,
            pos,
            40_000,
            None,
            None,
            None,
            &mut economy,
            LedgerRegion::HOME,
        )
        .unwrap();
    let iron_before = runtime.works_item_kg(PIG_IRON).unwrap();
    runtime.advance_day(&mut region, &mut economy).unwrap();
    assert!(runtime.works_audit().unwrap().balanced);
    let wet = runtime.works()[&id]
        .last
        .clone()
        .and_then(|r| r.wet_copper)
        .expect("a wet copper day");
    let recovery = wet.copper_in_cement_kg / wet.copper_in_ore_kg;
    let river = wet.copper_to_river_kg / wet.copper_in_ore_kg;
    let tailings = wet.copper_to_tailings_kg / wet.copper_in_ore_kg;
    let used_iron = wet.iron_kg - wet.iron_returned_kg;
    eprintln!(
        "MET2b-1.2 2.5 % ore: recovery {recovery:.3}, river {river:.3}, tailings {tailings:.3}, \
         cake copper share {:.3}, iron taken {:.3} kg, returned {:.3} kg, used {:.3} kg per {:.3} kg Cu",
        wet.copper_in_cement_kg / wet.cement_kg,
        wet.iron_kg,
        wet.iron_returned_kg,
        used_iron,
        wet.copper_in_ore_kg
    );
    assert!((recovery + river + tailings - 1.0).abs() < 1e-6);
    assert!(recovery > 0.5 && recovery < 1.0, "{recovery}");
    // Iron comes back to the warehouse and the net use is what the copper and the acid took.
    assert!(wet.iron_returned_kg > 0.0 && wet.iron_returned_kg < wet.iron_kg);
    let iron_after = runtime.works_item_kg(PIG_IRON).unwrap();
    assert!(
        iron_after > iron_before - wet.iron_kg,
        "{iron_after} {iron_before} {}",
        wet.iron_kg
    );
}
