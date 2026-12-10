//! MET5: the tin smelter, the bronze foundry, the tinplate works and the mercury works at the
//! region level: the day's element and mass accounts balance, the tin and the mercury are all
//! accounted for, the arsenic and the mercury vapour leave as releases, a day without its
//! feed does not start, a setting outside its range is refused and the same days repeat
//! exactly.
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
            BRONZE, MercuryWorksState, ORE_CASSITERITE, ORE_CINNABAR, QUICKSILVER, ReleaseTo, TIN,
            TIN_DROSS, TINPLATE, VERMILION, WorksKind, WorksReason, WorksRecord,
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

fn tin_ore(kg: f64) -> Lot {
    Lot::new(
        ORE_CASSITERITE,
        "test-tin-ore",
        vec![
            chemical("substance.cassiterite", "SnO2", kg * 0.02),
            chemical("substance.arsenopyrite", "FeAsS", kg * 0.002),
            quartz(kg * 0.978),
        ],
    )
}

fn cinnabar_ore(kg: f64) -> Lot {
    Lot::new(
        ORE_CINNABAR,
        "test-cinnabar",
        vec![
            chemical("substance.cinnabar", "HgS", kg * 0.05),
            chemical("species.legacy_071", "FeS2", kg * 0.02),
            quartz(kg * 0.93),
        ],
    )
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
        .credit(LedgerCategory::Sale, 900_000_000, "MET5 test capital")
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

#[test]
fn a_tin_smelter_draws_tin_and_sends_the_arsenic_up_the_stack() {
    let mut s = setup(WorksKind::TinSmelterWorks, 5_000_000);
    receive(&mut s.runtime, "test-tin-ore", &tin_ore(20_000.0));
    coal(&mut s.runtime, 5_000.0);
    let funds = s.economy.funds();
    let r = worked(&mut s).tin_smelter.unwrap();
    assert!((r.ore_kg - 5000.0).abs() < 1e-3, "{r:?}");
    // 100 kg of SnO2 in the ore: the washing keeps 70 %, the furnaces most of that.
    let ore_tin = 100.0 * kg_mol("Sn") / kg_mol("SnO2");
    assert!((r.tin_in_kg - ore_tin).abs() < 1e-6, "{r:?}");
    assert!(
        r.tin_kg > 0.55 * ore_tin && r.tin_kg < 0.70 * ore_tin,
        "{r:?}"
    );
    assert!(r.arsenic_fume_kg > 0.0 && r.so2_kg > 0.0 && r.merchant_silver > 0);
    assert!((r.heating_coal_kg / r.concentrate_kg - 0.8).abs() < 1e-9);
    assert!(held(&s, TIN) > 0.0 && held(&s, TIN_DROSS) > 0.0);
    assert!(s.economy.funds() < funds);
    assert!(released(&s, "tin-smelter-arsenic-fume", ReleaseTo::Air));
    assert!(released(&s, "tin-smelter-tailings", ReleaseTo::Land));
    // The next day charges the dross again.
    day(&mut s);
    let again = s.runtime.works()[&s.id]
        .last
        .clone()
        .unwrap()
        .tin_smelter
        .unwrap();
    assert!(again.dross_charged_kg > 0.0, "{again:?}");
}

#[test]
fn bronze_and_tinplate_take_the_tin_and_buy_the_rest() {
    let tin = |kg: f64| {
        Lot::new(
            "material.refined_tin",
            "test-tin",
            vec![chemical("substance.tin", "Sn", kg)],
        )
    };
    for kind in [WorksKind::BronzeFoundry, WorksKind::TinplateWorks] {
        let mut s = setup(kind, 1_000_000);
        coal(&mut s.runtime, 5_000.0);
        assert_eq!(reason(&mut s), WorksReason::NoTin);
        s.runtime.receive_works_item(TIN, &tin(1_000.0)).unwrap();
        let record = worked(&mut s);
        if kind == WorksKind::BronzeFoundry {
            let r = record.bronze_foundry.unwrap();
            assert!((r.tin_fraction - 0.10).abs() < 0.01, "{r:?}");
            assert!(r.copper_bought_kg > 0.0 && r.copper_silver > 0);
            assert!((held(&s, BRONZE) - r.bronze_kg).abs() < 1e-6);
        } else {
            let r = record.tinplate.unwrap();
            assert!(r.tin_kg / r.plate_kg > 0.14 && r.tin_kg / r.plate_kg < 0.17);
            assert!(r.merchant_silver > 0 && r.liquor_kg > 0.0);
            assert!((held(&s, TINPLATE) - r.tinplate_kg).abs() < 1e-6);
        }
    }
}

fn mercury(share: f64) -> Setup {
    let mut s = setup(WorksKind::MercuryWorks, 5_000_000);
    receive(&mut s.runtime, "test-cinnabar", &cinnabar_ore(20_000.0));
    coal(&mut s.runtime, 5_000.0);
    s.runtime
        .set_mercury_works(
            s.id,
            MercuryWorksState {
                vermilion_share: share,
                practice: 0,
            },
        )
        .unwrap();
    s
}

#[test]
fn a_mercury_works_accounts_for_all_its_mercury() {
    for share in [0.0, 0.5] {
        let mut s = mercury(share);
        let r = worked(&mut s).mercury.unwrap();
        assert!(r.recovery > 0.9 && r.recovery < 0.95, "{r:?}");
        assert!(r.mercury_to_air_kg > 0.0 && r.mercury_to_land_kg > 0.0);
        assert!(r.so2_kg > 0.0);
        assert_eq!(r.vermilion_kg > 0.0, share > 0.0);
        assert_eq!(r.sulfur_bought_kg > 0.0, share > 0.0);
        assert!((held(&s, QUICKSILVER) - r.quicksilver_kg).abs() < 1e-6);
        assert!((held(&s, VERMILION) - r.vermilion_kg).abs() < 1e-6);
        // ENV2: a works built now sends its vapour to the region's air, not into a lot.
        assert!(!released(&s, "mercury-works-vapour", ReleaseTo::Air));
    }
}

/// ENV2: the walls-and-joints loss (5 % of the vapour) leaves 0.4 as vapour into the air.
#[test]
fn part_of_the_walls_loss_leaves_as_vapour_into_the_air() {
    let mut s = mercury(0.0);
    let r = worked(&mut s).mercury.unwrap();
    let share = r.mercury_to_air_kg / r.mercury_in_kg;
    assert!(share > 0.019 && share < 0.021, "{share} {r:?}");
    let hg = Chemical::new("Hg", Phase::Gas).unwrap();
    let ug = s.runtime.environment().ledger().air_exports.mass(&hg).0;
    assert!(
        (ug as f64 / 1e9 - r.mercury_to_air_kg).abs() < 1e-6 * r.mercury_to_air_kg,
        "{ug} {r:?}"
    );
    // The rest of the walls' loss and the soot soaks into the land, as before.
    assert!(r.mercury_to_land_kg > r.mercury_to_air_kg);
}

/// A works built before ENV2 (its save has no `practice`) runs as it did: the condenser's
/// vapour in a lot, the whole walls' loss in the land.
#[test]
fn a_works_of_an_older_save_keeps_its_practice() {
    let mut s = mercury(0.0);
    let mut json = serde_json::to_value(&s.runtime).unwrap();
    let state = json["works"][s.id.to_string()]["mercury"]
        .as_object_mut()
        .unwrap();
    assert_eq!(state.remove("practice"), Some(serde_json::json!(1)));
    s.runtime = serde_json::from_value::<RegionalIndustry>(json).unwrap();
    s.runtime
        .set_mercury_works(
            s.id,
            MercuryWorksState {
                vermilion_share: 0.0,
                practice: 1,
            },
        )
        .unwrap();
    let r = worked(&mut s).mercury.unwrap();
    // The practice stays 0 whatever the setter was given; the air gets only the condenser's.
    assert!(r.mercury_to_air_kg < 1e-3 * r.mercury_in_kg, "{r:?}");
    assert!(released(&s, "mercury-works-vapour", ReleaseTo::Air));
}

#[test]
fn a_share_outside_the_range_is_refused_and_no_ore_stops_the_day() {
    let mut s = setup(WorksKind::MercuryWorks, 5_000_000);
    for share in [-0.1, 1.5, f64::NAN] {
        assert!(
            s.runtime
                .set_mercury_works(
                    s.id,
                    MercuryWorksState {
                        vermilion_share: share,
                        practice: 0,
                    }
                )
                .is_err()
        );
    }
    coal(&mut s.runtime, 1_000.0);
    assert_eq!(reason(&mut s), WorksReason::NoOre);
    let mut tin = setup(WorksKind::TinSmelterWorks, 5_000_000);
    receive(&mut tin.runtime, "test-tin-ore", &tin_ore(20_000.0));
    assert_eq!(reason(&mut tin), WorksReason::NoFuel);
}

#[test]
fn the_same_days_repeat_exactly() {
    let run = || {
        let mut s = mercury(0.5);
        for _ in 0..20 {
            day(&mut s);
        }
        serde_json::to_string(&s.runtime).unwrap()
    };
    assert_eq!(run(), run());
}
