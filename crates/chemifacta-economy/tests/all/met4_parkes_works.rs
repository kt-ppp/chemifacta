//! MET4: the silver refinery's Parkes route at the region level: zinc bought from the merchants
//! and then its own, the crust distilled over coke, the retort bullion cupelled; the day's
//! element and mass accounts balance, the silver is all accounted for, a bullion outside the
//! table or a day without coke does not start, and the same days repeat exactly.
use chemifacta_core::{
    element::ElementTable,
    metallurgy::{
        carbonization,
        lead::Amounts,
        lot::{Component, Lot, species_molar_mass_formula},
        thermo::Species,
    },
};
use chemifacta_economy::{
    Economy, LedgerCategory, LedgerRegion,
    regional::{
        RegionalIndustry,
        works::{
            COKE, CUPEL_HEARTH_LEAD, LEAD_BULLION, LEAD_SKIMMINGS, LITHARGE, POOR_LEAD,
            ParkesState, RICH_LEAD, SILVER_BULLION, SilverRefineryRecord, SilverRefineryState,
            WorksKind, WorksReason, ZINC, ZINC_BLUE_POWDER,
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

fn bullion(kg: f64, silver: f64) -> Lot {
    Amounts {
        pb: kg * (1.0 - silver) / kg_mol("Pb"),
        ag: kg * silver / kg_mol("Ag"),
        ..Amounts::default()
    }
    .lot("material.lead_bullion", "test-bullion")
}

fn coke(kg: f64) -> Lot {
    Lot::new(
        "material.coke",
        "test-coke",
        vec![Component::Phase {
            species: Species::Carbon,
            mol: kg / kg_mol("C"),
        }],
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

fn parkes(zinc_per_lead: f64, cupel: bool) -> SilverRefineryState {
    SilverRefineryState {
        cupel,
        parkes: Some(ParkesState { zinc_per_lead }),
        ..SilverRefineryState::default()
    }
}

fn setup(state: SilverRefineryState) -> Setup {
    let mut region = Region::generate(0x4348454d).unwrap();
    for report in fully_surveyed_knowledge(&region).unwrap().reports() {
        region.apply_survey(report.clone()).unwrap();
    }
    let mut economy = Economy::new(93).unwrap();
    economy
        .credit(LedgerCategory::Sale, 900_000_000, "MET4 test capital")
        .unwrap();
    let mut runtime = RegionalIndustry::new(&mut region).unwrap();
    let pos = runtime.site_candidates(&region).unwrap()[0].1;
    coal(&mut runtime, 20_000.0);
    let id = runtime
        .build_works_in(
            &region,
            WorksKind::SilverRefinery,
            pos,
            5_000_000,
            None,
            None,
            None,
            &mut economy,
            LedgerRegion::HOME,
        )
        .unwrap();
    runtime.set_silver_refinery(id, state).unwrap();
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

fn record(s: &Setup) -> SilverRefineryRecord {
    let w = &s.runtime.works()[&s.id];
    assert_eq!(w.reason, None, "{:?}", w.reason);
    w.last.clone().unwrap().silver_refinery.unwrap()
}

fn held(s: &Setup, item: &str) -> f64 {
    s.runtime.works_item_kg(item).unwrap()
}

fn held_element(s: &Setup, symbol: &str) -> f64 {
    let e = ElementTable::builtin().unwrap();
    s.runtime
        .works_store()
        .values()
        .map(|lot| {
            lot.element_mol(&e)
                .unwrap()
                .get(symbol)
                .copied()
                .unwrap_or(0.0)
                * kg_mol(symbol)
        })
        .sum()
}

#[test]
fn a_parkes_day_desilvers_with_bought_zinc_and_the_next_one_uses_its_own() {
    let mut s = setup(parkes(0.015, true));
    s.runtime
        .receive_works_item(LEAD_BULLION, &bullion(5_000.0, 0.0012))
        .unwrap();
    s.runtime.receive_works_item(COKE, &coke(500.0)).unwrap();
    let silver_in = 5_000.0 * 0.0012;
    day(&mut s);
    let r = record(&s);
    let p = r.parkes.clone().expect("a Parkes day");
    assert_eq!((r.steps_run, p.zinc_own_kg), (0, 0.0));
    assert!((p.zinc_bought_kg - 0.015 * 5_000.0 * (1.0 - 0.0012)).abs() < 1e-6);
    assert_eq!(
        p.zinc_silver,
        (p.zinc_bought_kg * 12.95).ceil() as u64,
        "{p:?}"
    );
    let paid = -i64::try_from(p.zinc_silver).unwrap();
    assert!(
        s.economy
            .player_view()
            .ledger
            .iter()
            .any(|x| x.amount == paid && x.description == "亜鉛")
    );
    // Enough zinc for the table: all but the residue goes into the crust.
    assert!(p.zinc_needed < 0.015 && p.silver_to_crust > 0.99, "{p:?}");
    assert!(r.silver_in_poor_kg < 6.0e-6 * r.poor_kg, "{r:?}");
    assert!(r.silver_recovery > 0.95, "{r:?}");
    assert!((p.coke_kg / p.crust_kg - 0.55).abs() < 1e-9);
    assert!(held(&s, ZINC) > 0.0 && held(&s, ZINC_BLUE_POWDER) > 0.0);
    for item in [SILVER_BULLION, POOR_LEAD, LITHARGE, LEAD_SKIMMINGS] {
        assert!(held(&s, item) > 0.0, "{item}");
    }
    assert!((held_element(&s, "Ag") - silver_in).abs() < 1e-6 * silver_in);

    // The next day takes the recovered zinc before the merchants'.
    let back = held(&s, ZINC);
    s.runtime
        .receive_works_item(LEAD_BULLION, &bullion(5_000.0, 0.0012))
        .unwrap();
    day(&mut s);
    let q = record(&s).parkes.unwrap();
    assert!((q.zinc_own_kg - back).abs() < 1e-6 * back, "{q:?}");
    assert!(q.zinc_bought_kg < p.zinc_bought_kg);
}

#[test]
fn too_little_zinc_leaves_the_silver_in_the_lead() {
    let mut s = setup(parkes(0.01, true));
    s.runtime
        .receive_works_item(LEAD_BULLION, &bullion(5_000.0, 0.0012))
        .unwrap();
    s.runtime.receive_works_item(COKE, &coke(500.0)).unwrap();
    day(&mut s);
    let r = record(&s);
    let p = r.parkes.clone().unwrap();
    assert!((0.1..0.8).contains(&p.silver_to_crust), "{p:?}");
    assert!(r.silver_in_poor_kg > 0.2 * r.silver_in_kg, "{r:?}");
}

#[test]
fn a_bullion_outside_the_table_or_a_day_without_coke_does_not_start() {
    for (silver, with_coke, reason) in [
        (0.0005, true, WorksReason::ParkesSilverRange),
        (0.0012, false, WorksReason::NoCoke),
    ] {
        let mut s = setup(parkes(0.015, true));
        s.runtime
            .receive_works_item(LEAD_BULLION, &bullion(5_000.0, silver))
            .unwrap();
        if with_coke {
            s.runtime.receive_works_item(COKE, &coke(500.0)).unwrap();
        }
        day(&mut s);
        assert_eq!(s.runtime.works()[&s.id].reason, Some(reason));
        assert!((held(&s, LEAD_BULLION) - 5_000.0).abs() < 1e-6);
    }
    let mut s = setup(parkes(0.015, true));
    for bad in [0.0, 0.06, f64::NAN] {
        assert!(
            s.runtime
                .set_silver_refinery(s.id, parkes(bad, true))
                .is_err()
        );
    }
}

#[test]
fn a_kept_retort_bullion_is_cupelled_later_with_its_zinc() {
    let mut s = setup(parkes(0.015, false));
    s.runtime
        .receive_works_item(LEAD_BULLION, &bullion(5_000.0, 0.0012))
        .unwrap();
    s.runtime.receive_works_item(COKE, &coke(500.0)).unwrap();
    day(&mut s);
    assert!(held(&s, RICH_LEAD) > 0.0);
    assert_eq!(held(&s, SILVER_BULLION), 0.0);
    // Back to the Pattinson chain: the kept bullion goes to the cupel as it is.
    s.runtime
        .set_silver_refinery(s.id, SilverRefineryState::default())
        .unwrap();
    day(&mut s);
    assert_eq!(record(&s).parkes, None);
    assert_eq!(held(&s, RICH_LEAD), 0.0);
    assert!(held(&s, SILVER_BULLION) > 0.0 && held(&s, CUPEL_HEARTH_LEAD) > 0.0);
}

#[test]
fn ten_parkes_days_repeat_exactly_and_the_pattinson_settings_keep_their_form() {
    let run = || {
        let mut s = setup(parkes(0.018, true));
        s.runtime.receive_works_item(COKE, &coke(5_000.0)).unwrap();
        for _ in 0..10 {
            s.runtime
                .receive_works_item(LEAD_BULLION, &bullion(5_000.0, 0.002))
                .unwrap();
            day(&mut s);
        }
        format!("{:?}", s.runtime.works_store())
    };
    assert_eq!(run(), run());
    let plain = serde_json::to_string(&SilverRefineryState::default()).unwrap();
    assert!(!plain.contains("parkes"), "{plain}");
}
