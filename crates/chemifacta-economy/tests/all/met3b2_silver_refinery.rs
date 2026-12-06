//! MET3b-2: the silver refinery works at the region level, the mint's purchase of silver
//! bullion and the litharge market. The lead bullion, the coal, the acid, the slime and the
//! charcoal are the warehouse's; every day keeps the works' element account and the region's
//! mass account balanced; the same days repeat exactly.
use chemifacta_core::{
    copper_fire::lots as fire_lots,
    element::ElementTable,
    metallurgy::{
        carbonization,
        lead::Amounts,
        lot::{Component, Lot, species_molar_mass_formula},
    },
};
use chemifacta_economy::{
    Economy, LedgerCategory, LedgerRegion,
    regional::{
        RegionalIndustry,
        works::{
            ANODE_SLIME, BLUESTONE, CHARCOAL, CUPEL_HEARTH_LEAD, LEAD_BULLION, LEAD_SKIMMINGS,
            LITHARGE, POOR_LEAD, RICH_LEAD, SILVER_BULLION, SilverRefineryState, WorksKind,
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

fn kg_mol(formula: &str) -> f64 {
    species_molar_mass_formula(formula, &ElementTable::builtin().unwrap()).unwrap()
}

fn audits(runtime: &RegionalIndustry, region: &Region) {
    let m = runtime.conservation_audit(region).unwrap();
    assert!(m.balanced, "regional mass audit failed: {m:?}");
    let w = runtime.works_audit().unwrap();
    assert!(w.balanced, "works element audit failed: {w:?}");
}

fn bullion(kg: f64, ag_fraction: f64) -> Lot {
    Amounts {
        pb: kg * (1.0 - ag_fraction) / kg_mol("Pb"),
        ag: kg * ag_fraction / kg_mol("Ag"),
        ..Amounts::default()
    }
    .lot("material.lead_bullion", "test-bullion")
}

fn slime(kg: f64) -> Lot {
    let part = |f: f64, formula: &str| kg * f / kg_mol(formula);
    let c = |record: &str, formula: &str, f: f64| Component::Chemical {
        record: record.into(),
        formula: formula.into(),
        phase: "s".into(),
        mol: part(f, formula),
    };
    Lot::new(
        "material.anode_slime",
        "test-slime",
        vec![
            c("substance.copper", "Cu", 0.15),
            c("substance.cuprite", "Cu2O", 0.05),
            c("element.ag", "Ag", 0.60),
            c("element.au", "Au", 0.02),
            c("substance.anglesite", "PbSO4", 0.10),
            c("substance.antimony_trioxide", "Sb2O3", 0.05),
            c("substance.arsenic_trioxide", "As2O3", 0.03),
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

fn chamber_acid(kg: f64) -> Stock {
    let ug = |kg: f64| Micrograms((kg * 1e9).round() as u128);
    Stock::new([
        (
            Chemical::new("H2SO4", Phase::Liquid).unwrap(),
            ug(0.75 * kg),
        ),
        (Chemical::new("H2O", Phase::Liquid).unwrap(), ug(0.25 * kg)),
    ])
    .unwrap()
}

/// The site candidate with the most river water (ties by node id).
fn wet_site(runtime: &RegionalIndustry, region: &Region) -> chemifacta_world::Position {
    let env = runtime.environment();
    let grid = env.world_grid().unwrap();
    runtime
        .site_candidates(region)
        .unwrap()
        .into_iter()
        .filter_map(|(id, p)| {
            let wn = grid.water_node_at(p)?;
            let w = env.water_nodes().get(&wn)?.stock.water_mass().0;
            Some((w, std::cmp::Reverse(id.0), p))
        })
        .max_by_key(|x| (x.0, x.1))
        .unwrap()
        .2
}

struct Setup {
    region: Region,
    economy: Economy,
    runtime: RegionalIndustry,
    id: u64,
}

fn setup(rate_kg: u64) -> Setup {
    let mut region = surveyed_region();
    let mut economy = Economy::new(93).unwrap();
    economy
        .credit(LedgerCategory::Sale, 900_000_000, "MET3b-2 test capital")
        .unwrap();
    let mut runtime = RegionalIndustry::new(&mut region).unwrap();
    let pos = wet_site(&runtime, &region);
    coal(&mut runtime, 20_000.0);
    let id = runtime
        .build_works_in(
            &region,
            WorksKind::SilverRefinery,
            pos,
            rate_kg * 1000,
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
    audits(&s.runtime, &s.region);
}

fn element_kg(lot: &Lot, symbol: &str) -> f64 {
    let e = ElementTable::builtin().unwrap();
    lot.element_mol(&e)
        .unwrap()
        .get(symbol)
        .copied()
        .unwrap_or(0.0)
        * kg_mol(symbol)
}

#[test]
fn a_day_concentrates_the_lead_cupels_the_rich_lead_and_balances() {
    let mut s = setup(5_000);
    // A lead of 0.1 % silver (31 oz a ton): the chain takes it up to the printed limit in steps.
    s.runtime
        .receive_works_item(LEAD_BULLION, &bullion(5_000.0, 0.001))
        .unwrap();
    let silver_in = 5_000.0 * 0.001;
    day(&mut s);
    let w = &s.runtime.works()[&s.id];
    assert_eq!(w.reason, None, "{:?}", w.reason);
    let r = w
        .last
        .clone()
        .unwrap()
        .silver_refinery
        .expect("a silver day");
    eprintln!("MET3B2 {r:?}");
    assert!((r.raw_kg - 5_000.0).abs() < 1e-6);
    assert!(r.steps_run >= 2 && r.limit_step.is_some(), "{r:?}");
    // The poor lead holds little of the silver, the bullion nearly all of it.
    // Chain A has no counter-current ladder: the mother liquor the crystals carry takes a quarter
    // of the silver into the poor lead (docs/process/MET3b-2.md 3.3).
    assert!(r.silver_in_poor_kg < 0.3 * silver_in, "{r:?}");
    assert!(r.silver_in_bullion_kg > 0.7 * silver_in, "{r:?}");
    assert!(r.rich_silver_fraction <= 0.0225 + 1e-9, "{r:?}");
    // Every element of the day is in the warehouse, on land or in the air (the audits above).
    for item in [
        SILVER_BULLION,
        POOR_LEAD,
        LITHARGE,
        CUPEL_HEARTH_LEAD,
        LEAD_SKIMMINGS,
    ] {
        assert!(s.runtime.works_item_kg(item).unwrap() > 0.0, "{item}");
    }
    let held_silver: f64 = [
        SILVER_BULLION,
        POOR_LEAD,
        LITHARGE,
        CUPEL_HEARTH_LEAD,
        LEAD_SKIMMINGS,
    ]
    .iter()
    .map(|i| element_kg(s.runtime.works_store().get(*i).unwrap(), "Ag"))
    .sum();
    assert!(
        (held_silver - silver_in).abs() < 1e-6 * silver_in,
        "{held_silver}"
    );
    assert_eq!(s.runtime.works_item_kg(LEAD_BULLION).unwrap(), 0.0);
}

#[test]
fn without_steps_the_raw_lead_is_cupelled_as_it_is() {
    let mut s = setup(500);
    s.runtime
        .set_silver_refinery(
            s.id,
            SilverRefineryState {
                pattinson_steps: 0,
                ..SilverRefineryState::default()
            },
        )
        .unwrap();
    s.runtime
        .receive_works_item(LEAD_BULLION, &bullion(500.0, 0.009))
        .unwrap();
    day(&mut s);
    let r = s.runtime.works()[&s.id]
        .last
        .clone()
        .unwrap()
        .silver_refinery
        .unwrap();
    assert_eq!(r.steps_run, 0);
    assert_eq!(s.runtime.works_item_kg(POOR_LEAD).unwrap(), 0.0);
    assert!(
        r.silver_in_bullion_kg > 0.99 * 500.0 * 0.009 * 0.99,
        "{r:?}"
    );
}

#[test]
fn a_works_set_not_to_cupel_keeps_the_rich_lead_and_cupels_it_when_set_to() {
    let mut s = setup(2_000);
    s.runtime
        .set_silver_refinery(
            s.id,
            SilverRefineryState {
                cupel: false,
                ..SilverRefineryState::default()
            },
        )
        .unwrap();
    s.runtime
        .receive_works_item(LEAD_BULLION, &bullion(2_000.0, 0.009))
        .unwrap();
    day(&mut s);
    assert!(s.runtime.works_item_kg(RICH_LEAD).unwrap() > 0.0);
    assert_eq!(s.runtime.works_item_kg(SILVER_BULLION).unwrap(), 0.0);
    s.runtime
        .set_silver_refinery(s.id, SilverRefineryState::default())
        .unwrap();
    s.runtime
        .receive_works_item(LEAD_BULLION, &bullion(2_000.0, 0.009))
        .unwrap();
    day(&mut s);
    assert_eq!(s.runtime.works_item_kg(RICH_LEAD).unwrap(), 0.0);
    assert!(s.runtime.works_item_kg(SILVER_BULLION).unwrap() > 0.0);
}

#[test]
fn the_boiled_slime_is_cupelled_with_the_rich_lead_and_its_gold_stays_in_the_bullion() {
    let mut s = setup(2_000);
    s.runtime
        .receive_interregion("sulfuric_acid", &chamber_acid(2_000.0))
        .unwrap();
    s.runtime
        .set_silver_refinery(
            s.id,
            SilverRefineryState {
                slime_per_kg_rich_lead: 5.0,
                ..SilverRefineryState::default()
            },
        )
        .unwrap();
    s.runtime
        .receive_works_item(LEAD_BULLION, &bullion(2_000.0, 0.009))
        .unwrap();
    s.runtime
        .receive_works_item(ANODE_SLIME, &slime(50.0))
        .unwrap();
    day(&mut s);
    let w = &s.runtime.works()[&s.id];
    assert_eq!(w.reason, None, "{:?}", w.reason);
    let r = w.last.clone().unwrap().silver_refinery.unwrap();
    eprintln!("MET3B2 slime {r:?}");
    assert!(r.slime_kg > 0.0 && r.acid_kg > 0.0, "{r:?}");
    assert!(r.bluestone_kg > 0.0 && r.copper_dissolved_kg > 0.0, "{r:?}");
    assert!(
        (r.gold_in_bullion_kg - 50.0 * 0.02 * r.slime_kg / 50.0).abs() < 1e-9,
        "{r:?}"
    );
    assert!(r.dross_kg > 0.0 && r.fume_kg > 0.0, "{r:?}");
    assert!(s.runtime.works_item_kg(BLUESTONE).unwrap() > 0.0);
}

#[test]
fn litharge_is_reduced_to_lead_with_charcoal_and_goes_back_to_the_bullion() {
    let mut s = setup(500);
    let e = ElementTable::builtin().unwrap();
    s.runtime
        .receive_works_item(CHARCOAL, &fire_lots::charcoal(300.0, &e).unwrap())
        .unwrap();
    s.runtime
        .set_silver_refinery(
            s.id,
            SilverRefineryState {
                reduce_litharge: true,
                ..SilverRefineryState::default()
            },
        )
        .unwrap();
    s.runtime
        .receive_works_item(LEAD_BULLION, &bullion(500.0, 0.009))
        .unwrap();
    day(&mut s);
    let r = s.runtime.works()[&s.id]
        .last
        .clone()
        .unwrap()
        .silver_refinery
        .unwrap();
    eprintln!("MET3B2 reduce {r:?}");
    assert!(r.reduced_lead_kg > 0.0, "{r:?}");
    assert!(s.runtime.works_item_kg(LEAD_BULLION).unwrap() > 0.0);
}

#[test]
fn a_day_without_raw_lead_or_coal_says_why() {
    let mut s = setup(500);
    s.runtime
        .advance_day(&mut s.region, &mut s.economy)
        .unwrap();
    assert!(s.runtime.works()[&s.id].reason.is_some());
    // Lead that is not lead and silver only is not refined.
    let mut odd = bullion(100.0, 0.0);
    odd.components.push(Component::Chemical {
        record: "substance.galena".into(),
        formula: "PbS".into(),
        phase: "s".into(),
        mol: 1.0,
    });
    s.runtime.receive_works_item(LEAD_BULLION, &odd).unwrap();
    s.runtime
        .advance_day(&mut s.region, &mut s.economy)
        .unwrap();
    assert!(s.runtime.works()[&s.id].reason.is_some());
    audits(&s.runtime, &s.region);
}

fn thirty() -> String {
    let mut s = setup(1_000);
    s.runtime
        .receive_interregion("sulfuric_acid", &chamber_acid(5_000.0))
        .unwrap();
    s.runtime
        .set_silver_refinery(
            s.id,
            SilverRefineryState {
                slime_per_kg_rich_lead: 3.0,
                ..SilverRefineryState::default()
            },
        )
        .unwrap();
    for d in 0..30 {
        s.runtime
            .receive_works_item(LEAD_BULLION, &bullion(1_000.0, 0.009))
            .unwrap();
        if d % 5 == 0 {
            s.runtime
                .receive_works_item(ANODE_SLIME, &slime(20.0))
                .unwrap();
        }
        day(&mut s);
    }
    format!("{:?}", s.runtime.works()[&s.id].last)
}

#[test]
fn thirty_days_balance_and_repeat_exactly() {
    assert_eq!(thirty(), thirty());
}

#[test]
fn the_mint_pays_the_parity_up_to_its_daily_cap_and_litharge_has_a_market() {
    let mut economy = Economy::new(93).unwrap();
    let parity = chemifacta_economy::silver_parity_per_kg().unwrap();
    let room = economy.mint_room_kg(1).unwrap();
    assert!(room > 0.0);
    // A lot of a third of the day's room in silver, with a little gold.
    let silver = room / 3.0;
    let (kg, gold) = (silver / 0.9, 0.0005);
    let q = economy
        .silver_bullion_quote_in(1, kg, silver, gold)
        .unwrap();
    // The silver at parity, the gold at the mint parity (ELEC2a).
    let expected = silver * parity + gold * 109_255.0;
    assert!((q.amount as f64 - expected).abs() <= 1.0, "{q:?}");
    assert_eq!(q.demand_price_coefficient, 1.0);
    let before = economy.funds();
    let sale = economy
        .sell_silver_bullion_in(1, kg, silver, gold, 0)
        .unwrap();
    assert_eq!(economy.funds(), before + sale.credited_funds);
    // The cap is hard: silver above the day's room is refused, and the room shrinks.
    let after = economy.mint_room_kg(1).unwrap();
    assert!((room - after - silver).abs() < 1e-9);
    assert!(
        economy
            .silver_bullion_quote_in(1, after + 1.0, after + 0.5, 0.0)
            .is_err()
    );
    // Metals above the lot's mass are refused.
    assert!(economy.silver_bullion_quote_in(1, 1.0, 2.0, 0.0).is_err());
    economy
        .ensure_ware_market(chemifacta_economy::Ware::Litharge)
        .unwrap();
}
