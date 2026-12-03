//! MET3a-2: the lead reverberatory works and the lead blast furnace works at
//! the region level. The galena ore, the iron ore flux and the limestone arrive
//! as lots (as the wet copper works' ore does), the coke as a works item. The
//! bullion goes to the warehouse with its silver in the lot, the slag and the
//! residue to land, the dust to the air, the SO2 to the stack; the works'
//! element account and the region's mass account balance.
use chemifacta_core::metallurgy::{
    lot::{Component, Lot, species_molar_mass_formula},
    thermo::Species,
};
use chemifacta_economy::{
    Economy, LedgerCategory, LedgerRegion,
    regional::{
        RegionalIndustry,
        works::{COKE, LEAD_BULLION, LIMESTONE_MATERIAL, ORE_GALENA, ORE_MATERIAL, WorksKind},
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

fn mol(formula: &str, kg: f64) -> f64 {
    let e = chemifacta_core::element::ElementTable::builtin().unwrap();
    kg / species_molar_mass_formula(formula, &e).unwrap()
}

fn solid(formula: &str) -> Chemical {
    Chemical::new(formula, Phase::Solid).unwrap()
}

fn chem(record: &str, formula: &str, kg: f64) -> Component {
    Component::Chemical {
        record: record.into(),
        formula: formula.into(),
        phase: "s".into(),
        mol: mol(formula, kg),
    }
}

fn phase(species: Species, formula: &str, kg: f64) -> Component {
    Component::Phase {
        species,
        mol: mol(formula, kg),
    }
}

/// Galena ore as the mine lot keeps it: galena, a trace of silver sulfide, quartz.
fn galena_ore(kg: f64) -> (Stock, Lot) {
    let (pbs, ag2s) = (0.25 * kg, 0.0003 * kg);
    let quartz = kg - pbs - ag2s;
    let lot = Lot::new(
        ORE_GALENA,
        "test-galena",
        vec![
            chem("substance.galena", "PbS", pbs),
            chem("substance.silver_sulfide", "Ag2S", ag2s),
            phase(Species::Quartz, "SiO2", quartz),
        ],
    );
    let stock = Stock::new([
        (solid("PbS"), ug(pbs)),
        (solid("Ag2S"), ug(ag2s)),
        (solid("SiO2"), ug(quartz)),
    ])
    .unwrap();
    (stock, lot)
}

/// An iron ore with its quartz gangue and kaolinite clay.
fn iron_ore(kg: f64) -> (Stock, Lot) {
    let (fe2o3, clay) = (0.30 * kg, 0.10 * kg);
    let quartz = kg - fe2o3 - clay;
    let kaolinite = chemifacta_world::Substance::Kaolinite.formula();
    let lot = Lot::new(
        ORE_MATERIAL,
        "test-iron-ore",
        vec![
            phase(Species::Hematite, "Fe2O3", fe2o3),
            phase(Species::Quartz, "SiO2", quartz),
            phase(Species::Kaolinite, kaolinite, clay),
        ],
    );
    let stock = Stock::new([
        (solid("Fe2O3"), ug(fe2o3)),
        (solid("SiO2"), ug(quartz)),
        (solid(kaolinite), ug(clay)),
    ])
    .unwrap();
    (stock, lot)
}

fn limestone(kg: f64) -> (Stock, Lot) {
    let (caco3, quartz) = (0.92 * kg, 0.08 * kg);
    let lot = Lot::new(
        LIMESTONE_MATERIAL,
        "test-limestone",
        vec![
            phase(Species::Calcite, "CaCO3", caco3),
            phase(Species::Quartz, "SiO2", quartz),
        ],
    );
    let stock = Stock::new([(solid("CaCO3"), ug(caco3)), (solid("SiO2"), ug(quartz))]).unwrap();
    (stock, lot)
}

/// Coke: carbon with a little silica ash (the works item).
fn coke(kg: f64) -> Lot {
    Lot::new(
        "material.coke",
        "test-coke",
        vec![
            phase(Species::Carbon, "C", 0.95 * kg),
            chem("substance.quartz", "SiO2", 0.05 * kg),
        ],
    )
}

struct Run {
    runtime: RegionalIndustry,
    region: Region,
    fingerprint: String,
}

fn day(kind: WorksKind, ore_kg: f64, with_flux: bool) -> Run {
    let mut region = surveyed_region();
    let mut economy = Economy::new(93).unwrap();
    economy
        .credit(LedgerCategory::Sale, 200_000_000, "MET3a-2 test capital")
        .unwrap();
    let pos = region.truth().cities()[0].position;
    let mut runtime = RegionalIndustry::new(&mut region).unwrap();
    let (stock, lot) = galena_ore(ore_kg);
    runtime
        .receive_interregion_lot(2, "test-galena", &stock, &lot)
        .unwrap();
    if with_flux {
        let (stock, lot) = iron_ore(ore_kg);
        runtime
            .receive_interregion_lot(2, "test-iron-ore", &stock, &lot)
            .unwrap();
        let (stock, lot) = limestone(ore_kg);
        runtime
            .receive_interregion_lot(2, "test-limestone", &stock, &lot)
            .unwrap();
        runtime
            .receive_works_item(COKE, &coke(10.0 * ore_kg))
            .unwrap();
    }
    let id = runtime
        .build_works_in(
            &region,
            kind,
            pos,
            (ore_kg * 1000.0) as u64,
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
    Run {
        runtime,
        region,
        fingerprint: format!("{record:?}"),
    }
}

#[test]
fn a_reverberatory_day_makes_bullion_with_its_silver_and_balances() {
    let run = day(WorksKind::LeadReverberatoryWorks, 10.0, false);
    let held = run.runtime.works_item_kg(LEAD_BULLION).unwrap();
    assert!(held > 0.0, "bullion held {held}");
    let works = run.runtime.works().values().next().unwrap();
    let rec = works
        .last
        .as_ref()
        .unwrap()
        .lead_reverberatory
        .clone()
        .unwrap();
    assert!(rec.lead_in_kg > 0.0 && rec.lead_in_bullion_kg > 0.0);
    assert!(rec.lead_in_bullion_kg <= rec.lead_in_kg * (1.0 + 1e-9));
    // The bullion keeps its silver in the lot: it is not paid for.
    assert!(rec.silver_in_bullion_kg > 0.0, "{rec:?}");
    assert!(rec.so2_kg > 0.0, "{rec:?}");
}

#[test]
fn a_blast_furnace_day_makes_bullion_slag_and_balances() {
    let run = day(WorksKind::LeadBlastFurnaceWorks, 10.0, true);
    assert!(run.runtime.works_item_kg(LEAD_BULLION).unwrap() > 0.0);
    let works = run.runtime.works().values().next().unwrap();
    let rec = works.last.as_ref().unwrap().lead_blast.clone().unwrap();
    // 0.40 kg of iron ore and 0.25 kg of limestone per kg of ore, coke 12 %.
    assert!((rec.iron_flux_kg - 4.0).abs() < 1e-6, "{rec:?}");
    assert!((rec.limestone_kg - 2.5).abs() < 1e-6, "{rec:?}");
    let charge = rec.ore_kg + rec.iron_flux_kg + rec.limestone_kg;
    assert!((rec.coke_kg / charge - 0.12).abs() < 1e-6, "{rec:?}");
    assert!(rec.slag_kg > 0.0 && rec.dust_kg > 0.0 && rec.so2_kg > 0.0);
    assert!((rec.lead_recovery - 0.91).abs() < 1e-9);
    assert!(rec.silver_in_bullion_kg > 0.0);
    // The slag is a result, reported against the printed ranges.
    let names: Vec<_> = rec.slag_checks.iter().map(|c| c.oxide.as_str()).collect();
    assert_eq!(names, ["SiO2", "FeO", "CaO"]);
    // The gangue of the ore and of the fluxes is in the slag: far more slag
    // than the oxides the model would add on its own.
    assert!(rec.slag_kg > 0.5 * rec.ore_kg);
}

#[test]
fn a_blast_furnace_stops_without_its_flux_or_coke() {
    for missing in ["iron", "limestone", "coke"] {
        let mut region = surveyed_region();
        let mut economy = Economy::new(93).unwrap();
        economy
            .credit(LedgerCategory::Sale, 200_000_000, "MET3a-2 test capital")
            .unwrap();
        let pos = region.truth().cities()[0].position;
        let mut runtime = RegionalIndustry::new(&mut region).unwrap();
        let (s, l) = galena_ore(10.0);
        runtime.receive_interregion_lot(2, "g", &s, &l).unwrap();
        if missing != "iron" {
            let (s, l) = iron_ore(10.0);
            runtime.receive_interregion_lot(2, "i", &s, &l).unwrap();
        }
        if missing != "limestone" {
            let (s, l) = limestone(10.0);
            runtime.receive_interregion_lot(2, "l", &s, &l).unwrap();
        }
        if missing != "coke" {
            runtime.receive_works_item(COKE, &coke(100.0)).unwrap();
        }
        let id = runtime
            .build_works_in(
                &region,
                WorksKind::LeadBlastFurnaceWorks,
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
        assert_eq!(
            runtime.works_item_kg(LEAD_BULLION).unwrap(),
            0.0,
            "{missing}"
        );
        assert!(runtime.works()[&id].last.is_none(), "{missing} still ran");
        assert!(runtime.works_audit().unwrap().balanced);
    }
}

#[test]
fn the_same_lead_days_repeat_exactly() {
    for (kind, flux) in [
        (WorksKind::LeadReverberatoryWorks, false),
        (WorksKind::LeadBlastFurnaceWorks, true),
    ] {
        let a = day(kind, 10.0, flux);
        let b = day(kind, 10.0, flux);
        assert_eq!(a.fingerprint, b.fingerprint);
        assert_eq!(
            a.runtime.works_item_kg(LEAD_BULLION).unwrap().to_bits(),
            b.runtime.works_item_kg(LEAD_BULLION).unwrap().to_bits()
        );
        let _ = (&a.region, &b.region);
    }
}

#[test]
fn thirty_days_of_each_lead_works_keep_both_audits_balanced() {
    for (kind, flux) in [
        (WorksKind::LeadReverberatoryWorks, false),
        (WorksKind::LeadBlastFurnaceWorks, true),
    ] {
        let mut region = surveyed_region();
        let mut economy = Economy::new(93).unwrap();
        economy
            .credit(LedgerCategory::Sale, 2_000_000_000, "MET3a-2 audit")
            .unwrap();
        let pos = region.truth().cities()[0].position;
        let mut runtime = RegionalIndustry::new(&mut region).unwrap();
        runtime
            .build_works_in(
                &region,
                kind,
                pos,
                10_000,
                None,
                None,
                None,
                &mut economy,
                LedgerRegion::HOME,
            )
            .unwrap();
        for d in 0..30 {
            let (s, l) = galena_ore(10.0);
            runtime
                .receive_interregion_lot(2, &format!("g{d}"), &s, &l)
                .unwrap();
            if flux {
                let (s, l) = iron_ore(10.0);
                runtime
                    .receive_interregion_lot(2, &format!("i{d}"), &s, &l)
                    .unwrap();
                let (s, l) = limestone(10.0);
                runtime
                    .receive_interregion_lot(2, &format!("l{d}"), &s, &l)
                    .unwrap();
                runtime.receive_works_item(COKE, &coke(30.0)).unwrap();
            }
            runtime.advance_day(&mut region, &mut economy).unwrap();
            if d % 10 == 9 {
                assert!(
                    runtime.conservation_audit(&region).unwrap().balanced,
                    "{kind:?} day {d}"
                );
                assert!(runtime.works_audit().unwrap().balanced, "{kind:?} day {d}");
            }
        }
        assert!(runtime.works_item_kg(LEAD_BULLION).unwrap() > 0.0);
    }
}
