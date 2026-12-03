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
        works::{
            COKE, LEAD_BULLION, LIMESTONE_MATERIAL, ORE_GALENA, ORE_MATERIAL, WorksKind,
            WorksReason,
        },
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

/// An iron ore with its quartz gangue and kaolinite clay: a rich one (80 %
/// hematite), which the slag calculation can use.
fn iron_ore(kg: f64) -> (Stock, Lot) {
    iron_ore_of(kg, 0.80, 0.05)
}

/// A poor, siliceous iron ore (30 % hematite): its silica is more than its
/// iron oxide, so the slag cannot reach the printed ranges with it.
fn poor_iron_ore(kg: f64) -> (Stock, Lot) {
    iron_ore_of(kg, 0.30, 0.10)
}

fn iron_ore_of(kg: f64, fe_share: f64, clay_share: f64) -> (Stock, Lot) {
    let (fe2o3, clay) = (fe_share * kg, clay_share * kg);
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

/// A coal as the warehouse's mine lots keep it (a pilot coal's analysis).
fn coal(kg: f64) -> (Stock, Lot) {
    let el = chemifacta_core::element::ElementTable::builtin().unwrap();
    let pilot = chemifacta_core::metallurgy::carbonization::pilot().unwrap();
    let entry = pilot
        .entries
        .iter()
        .find(|e| e.sample == "usbm-b510-390")
        .unwrap();
    let lot = Lot::coal(&entry.analysis(), kg, &el).unwrap();
    let ug = (lot.mass_kg(&el).unwrap() * 1e9).round() as u128;
    let stock = Stock::new([(solid("C"), Micrograms(ug))]).unwrap();
    (stock, lot)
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
    if kind == WorksKind::LeadReverberatoryWorks {
        let (stock, lot) = coal(2.0 * ore_kg);
        runtime
            .receive_interregion_lot(2, "test-coal", &stock, &lot)
            .unwrap();
    }
    if with_flux {
        let (stock, lot) = iron_ore(4.0 * ore_kg);
        runtime
            .receive_interregion_lot(2, "test-iron-ore", &stock, &lot)
            .unwrap();
        let (stock, lot) = limestone(3.0 * ore_kg);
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
    // MET3a-2.3: the furnace burnt the source's 46 % of the ore as coal
    // (Hofman 1918 p. 92); its carbon went to the stack as CO2 and its ash to
    // the land. (The works audit in `day` closes the elements with them.)
    assert!((rec.coal_kg / rec.ore_kg - 0.46).abs() < 1e-6, "{rec:?}");
    assert!(rec.fuel_co2_kg > 0.5 * rec.coal_kg, "{rec:?}");
    assert!(
        rec.fuel_ash_kg > 0.0 && rec.fuel_ash_kg < rec.coal_kg,
        "{rec:?}"
    );
}

#[test]
fn a_reverberatory_day_without_coal_smelts_nothing_and_says_why() {
    let mut region = surveyed_region();
    let mut economy = Economy::new(93).unwrap();
    economy
        .credit(LedgerCategory::Sale, 200_000_000, "MET3a-2.3 test capital")
        .unwrap();
    let pos = region.truth().cities()[0].position;
    let mut runtime = RegionalIndustry::new(&mut region).unwrap();
    let (stock, lot) = galena_ore(10.0);
    runtime
        .receive_interregion_lot(2, "test-galena", &stock, &lot)
        .unwrap();
    let id = runtime
        .build_works_in(
            &region,
            WorksKind::LeadReverberatoryWorks,
            pos,
            10_000,
            None,
            None,
            None,
            &mut economy,
            LedgerRegion::HOME,
        )
        .unwrap();
    // Not enough coal for the day (46 % of 10 kg of ore is 4.6 kg) is the
    // same as none: nothing leaves the warehouse.
    let (stock, lot) = coal(2.0);
    runtime
        .receive_interregion_lot(2, "test-coal", &stock, &lot)
        .unwrap();
    for _ in 0..2 {
        runtime.advance_day(&mut region, &mut economy).unwrap();
        let works = &runtime.works()[&id];
        assert_eq!(
            works.reason,
            Some(WorksReason::NoFuel),
            "{:?}",
            works.reason
        );
        assert!(works.last.is_none(), "no bullion was made");
        assert_eq!(runtime.works_item_kg(LEAD_BULLION).unwrap(), 0.0);
        assert!(runtime.conservation_audit(&region).unwrap().balanced);
        assert!(runtime.works_audit().unwrap().balanced);
    }
    // With the coal the day smelts.
    let (stock, lot) = coal(10.0);
    runtime
        .receive_interregion_lot(2, "test-coal-more", &stock, &lot)
        .unwrap();
    runtime.advance_day(&mut region, &mut economy).unwrap();
    assert!(runtime.works()[&id].last.is_some());
    assert!(runtime.works_item_kg(LEAD_BULLION).unwrap() > 0.0);
    assert!(runtime.works_audit().unwrap().balanced);
}

#[test]
fn a_blast_furnace_day_makes_bullion_slag_and_balances() {
    let run = day(WorksKind::LeadBlastFurnaceWorks, 10.0, true);
    assert!(run.runtime.works_item_kg(LEAD_BULLION).unwrap() > 0.0);
    let works = run.runtime.works().values().next().unwrap();
    let rec = works.last.as_ref().unwrap().lead_blast.clone().unwrap();
    // The ratios were calculated (MET3a-2.1) from the analysed compositions;
    // coke 12 % of the charge.
    assert!(rec.ratios_calculated, "{rec:?}");
    assert!(rec.iron_flux_kg > 0.0 && rec.limestone_kg >= 0.0, "{rec:?}");
    assert!((rec.iron_flux_kg / rec.ore_kg - rec.iron_flux_kg_per_kg_ore).abs() < 1e-9);
    let charge = rec.ore_kg + rec.iron_flux_kg + rec.limestone_kg;
    assert!((rec.coke_kg / charge - 0.12).abs() < 1e-6, "{rec:?}");
    assert!(rec.slag_kg > 0.0 && rec.dust_kg > 0.0 && rec.so2_kg > 0.0);
    assert!((rec.lead_recovery - 0.91).abs() < 1e-9);
    assert!(rec.silver_in_bullion_kg > 0.0);
    // The calculated ratios give a slag inside every printed range.
    assert!(rec.slag_checks.iter().all(|c| c.within), "{rec:?}");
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
            if kind == WorksKind::LeadReverberatoryWorks {
                let (s, l) = coal(10.0);
                runtime
                    .receive_interregion_lot(2, &format!("c{d}"), &s, &l)
                    .unwrap();
            }
            if flux {
                let (s, l) = iron_ore(40.0);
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

/// A blast furnace works with the given warehouse and ratios, one day.
fn blast_with(
    iron: Option<(Stock, Lot)>,
    ratios: Option<chemifacta_economy::regional::works::FluxRatios>,
) -> (RegionalIndustry, Region, u64) {
    let mut region = surveyed_region();
    let mut economy = Economy::new(93).unwrap();
    economy
        .credit(LedgerCategory::Sale, 200_000_000, "MET3a-2.1 test capital")
        .unwrap();
    let pos = region.truth().cities()[0].position;
    let mut runtime = RegionalIndustry::new(&mut region).unwrap();
    let (s, l) = galena_ore(10.0);
    runtime.receive_interregion_lot(2, "g", &s, &l).unwrap();
    if let Some((s, l)) = iron {
        runtime.receive_interregion_lot(2, "i", &s, &l).unwrap();
    }
    let (s, l) = limestone(20.0);
    runtime.receive_interregion_lot(2, "l", &s, &l).unwrap();
    runtime.receive_works_item(COKE, &coke(100.0)).unwrap();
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
    if let Some(r) = ratios {
        runtime
            .set_lead_blast_flux(
                id,
                chemifacta_economy::regional::works::IronFlux::IronOre,
                r,
            )
            .unwrap();
    }
    runtime.advance_day(&mut region, &mut economy).unwrap();
    (runtime, region, id)
}

/// Every warehouse lot's mass, kg, by key (galena ore, iron ore, limestone,
/// coke): what a refused day must leave untouched.
fn warehouse_kg(runtime: &RegionalIndustry) -> (f64, f64) {
    let lots: f64 = runtime
        .warehouse_lots()
        .iter()
        .map(|(_, y)| {
            y.stock
                .entries()
                .values()
                .map(|m| m.0 as f64 / 1e9)
                .sum::<f64>()
        })
        .sum();
    (lots, runtime.works_item_kg(COKE).unwrap())
}

#[test]
fn a_charge_whose_slag_is_outside_the_ranges_is_not_smelted_and_stays_in_the_warehouse() {
    use chemifacta_economy::regional::works::{FluxRatios, WorksReason};
    // The old fixed ratios (0.40 and 0.25) on the poor iron ore: the slag is
    // far from the printed one.
    let ratios = FluxRatios::Fixed {
        iron_flux_kg_per_kg_ore: 0.40,
        limestone_kg_per_kg_ore: 0.25,
    };
    let (runtime, _region, id) = blast_with(Some(poor_iron_ore(10.0)), Some(ratios));
    let works = &runtime.works()[&id];
    assert_eq!(works.reason, Some(WorksReason::SlagOutOfRange));
    assert!(works.last.is_none(), "it smelted out of range");
    assert_eq!(runtime.works_item_kg(LEAD_BULLION).unwrap(), 0.0);
    // The slag it would have made is the works' record.
    let note = &works.lead_blast.as_ref().unwrap().last_slag;
    assert_eq!(note.len(), 3);
    assert!(note.iter().any(|c| !c.within));
    // Nothing left the warehouse: the galena (10 kg), the iron ore (10 kg),
    // the limestone (20 kg) and the 100 kg of coke are all there.
    let (lots, coke_kg) = warehouse_kg(&runtime);
    assert!((lots - 40.0).abs() < 1e-6, "{lots}");
    assert!((coke_kg - 100.0).abs() < 1e-9, "{coke_kg}");
    // No element was made or lost on the day that did not smelt.
    assert!(runtime.works_audit().unwrap().balanced);
}

#[test]
fn the_calculation_says_it_cannot_when_the_iron_flux_holds_too_much_silica() {
    use chemifacta_economy::regional::works::WorksReason;
    // The default (calculated) ratios on the poor iron ore: no ratio reaches
    // the ranges, so nothing is smelted and the reason is not a charge's.
    let (runtime, _region, id) = blast_with(Some(poor_iron_ore(10.0)), None);
    let works = &runtime.works()[&id];
    assert_eq!(works.reason, Some(WorksReason::FluxOutOfReach));
    assert!(works.last.is_none());
    assert_eq!(runtime.works_item_kg(LEAD_BULLION).unwrap(), 0.0);
    let (lots, coke_kg) = warehouse_kg(&runtime);
    assert!((lots - 40.0).abs() < 1e-6 && (coke_kg - 100.0).abs() < 1e-9);
    // The nearest calculable slag is kept to explain why.
    let note = &works.lead_blast.as_ref().unwrap().last_slag;
    assert!(note.iter().any(|c| !c.within));
    assert!(runtime.works_audit().unwrap().balanced);
}

#[test]
fn ratios_the_player_sets_smelt_when_the_slag_is_within_the_ranges() {
    use chemifacta_economy::regional::works::FluxRatios;
    // Take the calculated day's ratios and set them as fixed ones: the same
    // charge smelts again, and the slag is within the ranges.
    let (calc, _r, id) = blast_with(Some(iron_ore(40.0)), None);
    let rec = calc.works()[&id]
        .last
        .as_ref()
        .unwrap()
        .lead_blast
        .clone()
        .unwrap();
    assert!(rec.ratios_calculated);
    let fixed = FluxRatios::Fixed {
        iron_flux_kg_per_kg_ore: rec.iron_flux_kg_per_kg_ore,
        limestone_kg_per_kg_ore: rec.limestone_kg_per_kg_ore,
    };
    let (runtime, _region, id) = blast_with(Some(iron_ore(40.0)), Some(fixed));
    let again = runtime.works()[&id]
        .last
        .as_ref()
        .unwrap()
        .lead_blast
        .clone()
        .unwrap();
    assert!(!again.ratios_calculated);
    assert!(again.slag_checks.iter().all(|c| c.within), "{again:?}");
    assert!((again.slag_kg - rec.slag_kg).abs() < 1e-6 * rec.slag_kg);
}

#[test]
fn the_flux_settings_are_bounded_and_belong_to_a_lead_blast_furnace() {
    use chemifacta_economy::regional::works::{FluxRatios, IronFlux};
    let (mut runtime, _region, id) = blast_with(Some(iron_ore(40.0)), None);
    for bad in [-0.1, f64::NAN, 3.5] {
        assert!(
            runtime
                .set_lead_blast_flux(
                    id,
                    IronFlux::IronOre,
                    FluxRatios::Fixed {
                        iron_flux_kg_per_kg_ore: bad,
                        limestone_kg_per_kg_ore: 0.2,
                    },
                )
                .is_err()
        );
    }
    assert!(
        runtime
            .set_lead_blast_flux(9999, IronFlux::Cinder, FluxRatios::Calculated)
            .is_err()
    );
    runtime
        .set_lead_blast_flux(id, IronFlux::Cinder, FluxRatios::Calculated)
        .unwrap();
}
