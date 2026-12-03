//! MET2a-2: the wet copper works at the region level. The day's atacamite ore
//! arrives as a lot from another region (as the coke ovens' coal does), the
//! chamber acid is in the depot, the pig iron in the warehouse. The cement
//! copper goes to the warehouse, the spent liquor to the river, the hydrogen to
//! the air; the works' element account and the region's mass account balance.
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
    let held = runtime.works_item_kg(CEMENT_COPPER).unwrap();
    assert!(held > 0.0, "cement copper held {held}");
    let funds_before = economy.funds();
    let mut paid = 0;
    let mut left = held;
    if sell_kg > 0.0 {
        let _ = runtime.take_cement_copper_for_sale(sell_kg).unwrap();
        let sale = economy.sell_cement_copper_in(sell_kg, 0).unwrap();
        paid = sale.quote.amount;
        left = runtime.works_item_kg(CEMENT_COPPER).unwrap();
        assert!((held - sell_kg - left).abs() < 1e-9 * held, "{held} {left}");
        assert_eq!(economy.funds(), funds_before + paid);
        let audit = runtime.works_audit().unwrap();
        assert!(audit.balanced, "works account {audit:?}");
    }
    (fingerprint, held, left, paid)
}

#[test]
fn the_warehouse_copper_sold_to_the_refiner_leaves_and_is_paid() {
    let (_, held, left, paid) = wet_day_then_sell(0.5);
    assert!(held > 0.5, "{held}");
    assert!(left > 0.0 && left < held);
    // 34 silver/kg at the middle of the first 0.5 kg: 34 (1 - 0.5*0.25/1000) * 0.5.
    assert!(paid > 0 && paid <= 17, "{paid}");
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
        let start = std::time::Instant::now();
        runtime.advance_day(&mut region, &mut economy).unwrap();
        spent += start.elapsed();
    }
    eprintln!(
        "WET_DAY_TIME debug build: {:.2} ms per day over {days} working days",
        spent.as_secs_f64() * 1000.0 / days as f64
    );
    assert!(runtime.works_audit().unwrap().balanced);
}
