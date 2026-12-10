//! MET6: the silver patio works at the region level: a heap is made of the day's ore, worked for
//! its days and then washed and distilled; the element and mass accounts balance on every day,
//! the silver comes to the bullion, the quicksilver goes round and what is lost leaves as
//! tailings to the land and vapour to the air, a day without its ore does not start, a setting
//! outside its range is refused and the same days repeat exactly.
use chemifacta_core::{
    element::ElementTable,
    metallurgy::{
        carbonization,
        lot::{Component, Lot, species_molar_mass_formula},
        thermo::Species,
    },
};
use chemifacta_economy::{
    Economy, LedgerCategory, LedgerRegion,
    regional::{
        RegionalIndustry,
        works::{
            ORE_SILVER, QUICKSILVER, ReleaseTo, SILVER_BULLION, SilverPatioInput, WorksKind,
            WorksReason, WorksRecord,
        },
    },
};
use chemifacta_environment::{Chemical, Micrograms, Phase, Stock};
use chemifacta_industry::scenario::fully_surveyed_knowledge;
use chemifacta_world::Region;

struct Setup {
    region: Region,
    economy: Economy,
    runtime: RegionalIndustry,
    id: u64,
}

fn kg_mol(formula: &str) -> f64 {
    species_molar_mass_formula(formula, &ElementTable::builtin().unwrap()).unwrap()
}

fn chemical(record: &str, formula: &str, kg: f64) -> Component {
    Component::Chemical {
        record: record.into(),
        formula: formula.into(),
        phase: "s".into(),
        mol: kg / kg_mol(formula),
    }
}

fn quartz(kg: f64) -> Component {
    Component::Phase {
        species: Species::Quartz,
        mol: kg / kg_mol("SiO2"),
    }
}

fn receive(runtime: &mut RegionalIndustry, name: &str, lot: &Lot) {
    let el = ElementTable::builtin().unwrap();
    let ug = (lot.mass_kg(&el).unwrap() * 1e9).round() as u128;
    let stock =
        Stock::new([(Chemical::new("SiO2", Phase::Solid).unwrap(), Micrograms(ug))]).unwrap();
    runtime
        .receive_interregion_lot(2, name, &stock, lot)
        .unwrap();
}

fn coal(runtime: &mut RegionalIndustry, kg: f64) {
    let pilot = carbonization::pilot().unwrap();
    let entry = pilot
        .entries
        .iter()
        .find(|e| e.sample == "usbm-b510-390")
        .unwrap();
    let el = ElementTable::builtin().unwrap();
    let lot = Lot::coal(&entry.analysis(), kg, &el).unwrap();
    let ug = (lot.mass_kg(&el).unwrap() * 1e9).round() as u128;
    let stock = Stock::new([(Chemical::new("C", Phase::Solid).unwrap(), Micrograms(ug))]).unwrap();
    runtime
        .receive_interregion_lot(2, "test-coal", &stock, &lot)
        .unwrap();
}

fn setup(kind: WorksKind, grams_per_day: u64) -> Setup {
    let mut region = Region::generate(0x4348454d).unwrap();
    for report in fully_surveyed_knowledge(&region).unwrap().reports() {
        region.apply_survey(report.clone()).unwrap();
    }
    let mut economy = Economy::new(93).unwrap();
    economy
        .credit(LedgerCategory::Sale, 900_000_000, "MET6 test capital")
        .unwrap();
    let mut runtime = RegionalIndustry::new(&mut region).unwrap();
    let pos = runtime.site_candidates(&region).unwrap()[0].1;
    let id = runtime
        .build_works_in(
            &region,
            kind,
            pos,
            grams_per_day,
            None,
            None,
            None,
            &mut economy,
            LedgerRegion::HOME,
        )
        .unwrap();
    Setup {
        region,
        economy,
        runtime,
        id,
    }
}

fn day(s: &mut Setup) {
    s.runtime
        .advance_day(&mut s.region, &mut s.economy)
        .unwrap();
    let m = s.runtime.conservation_audit(&s.region).unwrap();
    assert!(m.balanced, "regional mass audit failed: {m:?}");
    let w = s.runtime.works_audit().unwrap();
    assert!(w.balanced, "works element audit failed: {w:?}");
}

/// Days until the works has done a day's work (the crew takes some days to be ready).
fn worked(s: &mut Setup) -> WorksRecord {
    for _ in 0..60 {
        day(s);
        if let Some(r) = s.runtime.works()[&s.id].last.clone() {
            return r;
        }
    }
    panic!("never worked: {:?}", s.runtime.works()[&s.id].reason);
}

fn reason(s: &mut Setup) -> WorksReason {
    for _ in 0..60 {
        day(s);
        if let Some(r) = s.runtime.works()[&s.id].reason {
            return r;
        }
    }
    panic!("no reason");
}

fn released(s: &Setup, port: &str, to: ReleaseTo) -> bool {
    s.runtime
        .works_released()
        .values()
        .any(|x| x.port == port && x.release == to)
}

fn held(s: &Setup, item: &str) -> f64 {
    s.runtime.works_item_kg(item).unwrap()
}

fn silver_ore(kg: f64) -> Lot {
    Lot::new(
        ORE_SILVER,
        "test-silver-ore",
        vec![
            chemical("substance.silver_sulfide", "Ag2S", kg * 0.0023),
            chemical("substance.chlorargyrite", "AgCl", kg * 0.0004),
            chemical("species.legacy_071", "FeS2", kg * 0.02),
            quartz(kg * (1.0 - 0.0023 - 0.0004 - 0.02)),
        ],
    )
}

fn quicksilver(kg: f64) -> Lot {
    Lot::new(
        "material.quicksilver",
        "test-quicksilver",
        vec![Component::Chemical {
            record: "substance.mercury".into(),
            formula: "Hg".into(),
            phase: "l".into(),
            mol: kg / kg_mol("Hg"),
        }],
    )
}

fn patio(days: u64) -> Setup {
    let mut s = setup(WorksKind::SilverPatioWorks, 5_000_000);
    receive(&mut s.runtime, "test-silver-ore", &silver_ore(100_000.0));
    coal(&mut s.runtime, 5_000.0);
    s.runtime
        .receive_works_item(QUICKSILVER, &quicksilver(60.0))
        .unwrap();
    s.runtime
        .set_silver_patio(
            s.id,
            SilverPatioInput {
                days,
                salt_share: 0.04,
                vitriol_share: 0.002,
                mercury_per_silver: 7.0,
            },
        )
        .unwrap();
    s
}

fn audits(s: &Setup) {
    let m = s.runtime.conservation_audit(&s.region).unwrap();
    assert!(m.balanced, "regional mass audit failed: {m:?}");
    let w = s.runtime.works_audit().unwrap();
    assert!(w.balanced, "works element audit failed: {w:?}");
}

#[test]
fn a_heap_is_made_worked_and_washed_with_every_account_balanced() {
    let mut s = patio(28);
    let first = worked(&mut s).silver_patio.unwrap();
    assert!((first.ore_kg - 5000.0).abs() < 1e-3, "{first:?}");
    assert!(first.merchant_silver > 0 && first.tortas_working == 1 && first.tortas_done == 0);
    // The warehouse's 60 kg of quicksilver go first; the merchants' make up the rest.
    assert!(
        first.mercury_bought_kg > 0.0 && held(&s, QUICKSILVER) < 1e-9,
        "{first:?}"
    );
    audits(&s);
    let mut silver = 0.0;
    let (mut land, mut air, mut done) = (0.0, 0.0, 0);
    for _ in 0..40 {
        day(&mut s);
        audits(&s);
        if let Some(r) = s.runtime.works()[&s.id]
            .last
            .clone()
            .and_then(|r| r.silver_patio)
            && r.tortas_done > 0
        {
            done += r.tortas_done;
            silver += r.silver_kg;
            land += r.mercury_to_land_kg;
            air += r.mercury_to_air_kg;
            assert!(r.recovery > 0.7 && r.recovery < 0.8, "{r:?}");
        }
    }
    assert!(done >= 1);
    assert!((held(&s, SILVER_BULLION) - s.runtime.silver_bullion_held().unwrap().0).abs() < 1e-9);
    assert!(held(&s, SILVER_BULLION) >= silver - 1e-6);
    // The mercury lost per silver is inside what was printed: 0.87 to 4 times the silver.
    let lost = (land + air) / silver;
    assert!((0.1..4.0).contains(&lost), "{lost}");
    assert!(air > 0.0);
    assert!(released(&s, "silver-patio-tailings", ReleaseTo::Land));
}

#[test]
fn a_heap_is_not_washed_before_its_days() {
    let mut s = patio(28);
    worked(&mut s);
    for _ in 0..20 {
        day(&mut s);
        audits(&s);
    }
    assert_eq!(held(&s, SILVER_BULLION), 0.0);
}

#[test]
fn settings_outside_the_range_are_refused_and_no_ore_stops_the_day() {
    let mut s = setup(WorksKind::SilverPatioWorks, 5_000_000);
    let good = SilverPatioInput {
        days: 28,
        salt_share: 0.04,
        vitriol_share: 0.002,
        mercury_per_silver: 7.0,
    };
    for bad in [
        SilverPatioInput { days: 0, ..good },
        SilverPatioInput { days: 120, ..good },
        SilverPatioInput {
            salt_share: 0.5,
            ..good
        },
        SilverPatioInput {
            vitriol_share: 0.1,
            ..good
        },
        SilverPatioInput {
            mercury_per_silver: f64::NAN,
            ..good
        },
    ] {
        assert!(s.runtime.set_silver_patio(s.id, bad).is_err(), "{bad:?}");
    }
    s.runtime.set_silver_patio(s.id, good).unwrap();
    assert_eq!(reason(&mut s), WorksReason::NoOre);
}

#[test]
fn the_same_days_repeat_exactly() {
    let run = || {
        let mut s = patio(7);
        for _ in 0..30 {
            day(&mut s);
        }
        serde_json::to_string(&s.runtime).unwrap()
    };
    assert_eq!(run(), run());
}
