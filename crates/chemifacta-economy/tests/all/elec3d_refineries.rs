//! ELEC3d: the fire refinery and the electrolytic refinery at the region level. The cement
//! copper, the charcoal and the coal are the warehouse's; the electrolytic refinery's direct
//! current is the steam power house's of its terrain cell. Every day keeps the works' element
//! account and the region's mass account balanced; the same days repeat exactly.
use chemifacta_core::{
    copper_fire::lots as fire_lots,
    electro::copper_refining::{AnodeGradeName, lots as cr_lots},
    element::ElementTable,
    metallurgy::{carbonization, lot::Lot},
    power::Engine,
};
use chemifacta_economy::{
    Economy, LedgerCategory, LedgerRegion,
    regional::{
        RegionalIndustry,
        works::{
            ANODE_COPPER, ANODE_SLIME, BLUESTONE, CEMENT_COPPER, CHARCOAL, KilnFuel,
            PowerHouseInput, REFINED_COPPER, WorksKind,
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

fn rich_economy() -> Economy {
    let mut economy = Economy::new(93).unwrap();
    economy
        .credit(LedgerCategory::Sale, 900_000_000, "ELEC3d test capital")
        .unwrap();
    economy
}

fn audits(runtime: &RegionalIndustry, region: &Region) {
    let m = runtime.conservation_audit(region).unwrap();
    assert!(m.balanced, "regional mass audit failed: {m:?}");
    let w = runtime.works_audit().unwrap();
    assert!(w.balanced, "works element audit failed: {w:?}");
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

struct Setup {
    region: Region,
    economy: Economy,
    runtime: RegionalIndustry,
    pos: chemifacta_world::Position,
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

fn setup() -> Setup {
    let mut region = surveyed_region();
    let economy = rich_economy();
    let runtime = RegionalIndustry::new(&mut region).unwrap();
    let pos = wet_site(&runtime, &region);
    Setup {
        region,
        economy,
        runtime,
        pos,
    }
}

fn feed_fire(s: &mut Setup, cement_kg: f64) {
    let e = ElementTable::builtin().unwrap();
    s.runtime
        .receive_works_item(
            CEMENT_COPPER,
            &fire_lots::cement_copper(cement_kg, &e).unwrap(),
        )
        .unwrap();
    s.runtime
        .receive_works_item(CHARCOAL, &fire_lots::charcoal(20.0, &e).unwrap())
        .unwrap();
}

#[test]
fn a_fire_refinery_day_makes_anode_copper_and_balances() {
    let mut s = setup();
    coal(&mut s.runtime, 5_000.0);
    feed_fire(&mut s, 200.0);
    let id = s
        .runtime
        .build_works_in(
            &s.region,
            WorksKind::FireRefinery,
            s.pos,
            200_000,
            None,
            None,
            None,
            &mut s.economy,
            LedgerRegion::HOME,
        )
        .unwrap();
    s.runtime
        .advance_day(&mut s.region, &mut s.economy)
        .unwrap();
    audits(&s.runtime, &s.region);
    let w = &s.runtime.works()[&id];
    assert_eq!(w.reason, None, "{:?}", w.reason);
    crate::met2b3_copper_smelter::dump_record("fire_refinery", w.last.as_ref().unwrap());
    let fire = w
        .last
        .clone()
        .unwrap()
        .fire_refinery
        .expect("a fire refinery day");
    assert!((fire.charge_kg - 200.0).abs() < 1e-6, "{fire:?}");
    // The copper of the charge goes to the anode and the slag (the copper in the slag is the
    // hearth's own equilibrium), nowhere else.
    assert!(
        (fire.copper_in_anode_kg + fire.copper_in_slag_kg - fire.copper_in_charge_kg).abs()
            < 1e-6 * fire.copper_in_charge_kg,
        "{fire:?}"
    );
    assert!(fire.copper_in_anode_kg / fire.anode_kg > 0.98, "{fire:?}");
    assert!(fire.coal_kg > 0.0 && fire.charcoal_kg > 0.0, "{fire:?}");
    assert!(s.runtime.works_item_kg(ANODE_COPPER).unwrap() > 100.0);
    eprintln!("ELEC3D fire {fire:?}");
}

/// A steam power house and an electrolytic refinery in the same terrain cell, the warehouse
/// holding anode copper, coal and chamber acid: `days` working days.
fn electrolytic_days(days: u32) -> (String, Setup, u64) {
    let mut s = setup();
    coal(&mut s.runtime, 200_000.0);
    let e = ElementTable::builtin().unwrap();
    s.runtime
        .receive_interregion("sulfuric_acid", &chamber_acid(2_000.0))
        .unwrap();
    s.runtime
        .build_power_house_in(
            &s.region,
            s.pos,
            PowerHouseInput {
                engine: Engine::Compound,
                rated_kw: 150,
                fuel: KilnFuel::Coal,
            },
            &mut s.economy,
            LedgerRegion::HOME,
        )
        .unwrap();
    let id = s
        .runtime
        .build_works_in(
            &s.region,
            WorksKind::ElectrolyticRefinery,
            s.pos,
            500_000,
            None,
            None,
            None,
            &mut s.economy,
            LedgerRegion::HOME,
        )
        .unwrap();
    let mut last = String::new();
    for _ in 0..days {
        s.runtime
            .receive_works_item(
                ANODE_COPPER,
                &cr_lots::crude_anode(AnodeGradeName::FireRefined, 600.0, &e).unwrap(),
            )
            .unwrap();
        s.runtime
            .advance_day(&mut s.region, &mut s.economy)
            .unwrap();
        audits(&s.runtime, &s.region);
        let w = &s.runtime.works()[&id];
        assert_eq!(w.reason, None, "{:?}", w.reason);
        last = format!("{:?}", w.last);
    }
    (last, s, id)
}

#[test]
fn an_electrolytic_day_makes_refined_copper_slime_and_bluestone() {
    let (_, s, id) = electrolytic_days(1);
    crate::met2b3_copper_smelter::dump_record(
        "electrolytic",
        s.runtime.works()[&id].last.as_ref().unwrap(),
    );
    let r = s.runtime.works()[&id]
        .last
        .clone()
        .unwrap()
        .electrolytic
        .expect("an electrolytic day");
    eprintln!("ELEC3D electrolytic {r:?}");
    assert_eq!(r.limit, None, "{r:?}");
    assert!((r.hours - 24.0).abs() < 1e-6);
    // The cell dissolves the works' rate: the current of 500 kg of copper a day.
    assert!(r.refined_kg > 400.0 && r.refined_kg < 520.0, "{r:?}");
    assert!(
        r.copper_efficiency > 0.9 && r.copper_efficiency <= 1.0,
        "{r:?}"
    );
    assert!(r.voltage_v > 0.2 && r.voltage_v < 0.6, "{r:?}");
    assert!((r.kwh - r.power_kw * 24.0).abs() < 1e-6 * r.kwh);
    assert!(s.runtime.works_item_kg(REFINED_COPPER).unwrap() > 400.0);
    assert!(s.runtime.works_item_kg(ANODE_SLIME).unwrap() > 0.0);
    assert!(s.runtime.works_item_kg(BLUESTONE).unwrap() >= 0.0);
}

#[test]
fn thirty_days_of_the_refineries_balance_and_repeat() {
    let a = electrolytic_days(30);
    let b = electrolytic_days(30);
    assert_eq!(a.0, b.0);
}

#[test]
fn anode_slime_is_paid_for_its_metals_up_to_the_daily_cap() {
    let mut economy = rich_economy();
    let room = economy.anode_slime_room_kg().unwrap();
    assert!(room > 0.0);
    // 100 kg of slime with 30 kg of silver and 0.5 kg of gold.
    let quote = economy.anode_slime_quote_in(100.0, 30.0, 0.5).unwrap();
    assert!(quote.amount > 0 && quote.demand_price_coefficient <= 1.0);
    let before = economy.funds();
    let report = economy.sell_anode_slime_in(100.0, 30.0, 0.5, 0).unwrap();
    assert_eq!(report.quote.amount, quote.amount);
    assert_eq!(economy.funds(), before + report.credited_funds);
    // The room shrinks by the kilograms sold, and a second lot pays less per kg of metal.
    let after = economy.anode_slime_room_kg().unwrap();
    assert!((room - after - 100.0).abs() < 1e-9);
    let second = economy.anode_slime_quote_in(100.0, 30.0, 0.5).unwrap();
    assert!(second.amount < quote.amount);
    // Over the cap is refused; metals above the lot's mass are refused.
    assert!(economy.anode_slime_quote_in(after + 1.0, 1.0, 0.0).is_err());
    assert!(economy.anode_slime_quote_in(10.0, 20.0, 0.0).is_err());
}

#[test]
fn a_refinery_without_anodes_buys_the_blister_it_lacks() {
    let mut s = setup();
    coal(&mut s.runtime, 200_000.0);
    s.runtime
        .receive_interregion("sulfuric_acid", &chamber_acid(2_000.0))
        .unwrap();
    s.runtime
        .build_power_house_in(
            &s.region,
            s.pos,
            PowerHouseInput {
                engine: Engine::Compound,
                rated_kw: 150,
                fuel: KilnFuel::Coal,
            },
            &mut s.economy,
            LedgerRegion::HOME,
        )
        .unwrap();
    let id = s
        .runtime
        .build_works_in(
            &s.region,
            WorksKind::ElectrolyticRefinery,
            s.pos,
            500_000,
            None,
            None,
            None,
            &mut s.economy,
            LedgerRegion::HOME,
        )
        .unwrap();
    // Not asked to buy: it stops for want of anodes.
    s.runtime
        .advance_day(&mut s.region, &mut s.economy)
        .unwrap();
    assert!(s.runtime.works()[&id].reason.is_some());
    assert_eq!(s.runtime.works_item_kg(REFINED_COPPER).unwrap(), 0.0);
    s.runtime
        .set_electrolytic_blister_purchase(id, true)
        .unwrap();
    let funds = s.economy.funds();
    s.runtime
        .advance_day(&mut s.region, &mut s.economy)
        .unwrap();
    audits(&s.runtime, &s.region);
    let w = &s.runtime.works()[&id];
    assert_eq!(w.reason, None, "{:?}", w.reason);
    let r = w.last.clone().unwrap().electrolytic.unwrap();
    assert!(r.blister_kg > 0.0 && r.blister_silver > 0, "{r:?}");
    assert!(s.economy.funds() < funds);
    assert!(s.runtime.works_item_kg(REFINED_COPPER).unwrap() > 400.0);
}
