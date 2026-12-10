//! ECON4d (docs/process/ECON4.md 10): the new method of the three basic chemicals
//! (a city's capacity M follows the player's sales), the day's prices of the later
//! wares that follow them, and a save without the new methods that stays as it was.
use std::collections::BTreeMap;

use chemifacta_core::{element::ElementTable, formula::Formula};
use chemifacta_economy::{
    BasicIndex, Economy, LedgerCategory, NewMethodSettings, Ware, linked_price,
};
use chemifacta_lab::{ChemicalAmount, Phase, Vessel, VesselSpec};

use super::econ3_price_eras::load;

const TAU: f64 = 180.0;

/// A solid lot of `kg` of one chemical.
fn lot(formula: &str, kg: f64) -> Vessel {
    let elements = ElementTable::builtin().unwrap();
    let mut vessel = Vessel::empty(VesselSpec::beaker(1.0));
    vessel.inventory = vec![ChemicalAmount {
        formula: formula.into(),
        phase: Phase::Solid,
        mol: kg
            / Formula::parse(formula, &elements)
                .unwrap()
                .molar_mass(&elements)
                .unwrap()
                .0,
    }];
    vessel
}

/// A new game's economy: the merchant markets and the new methods adopted, with
/// the funds to take a long run of sales.
fn economy(with_new_methods: bool) -> Economy {
    let mut e = Economy::new(7).unwrap();
    e.credit(LedgerCategory::Sale, 100_000_000, "ECON4d test capital")
        .unwrap();
    assert!(e.adopt_chemical_markets(&BTreeMap::new()).unwrap());
    // A new game has the new methods from its first day, before any ware market.
    if with_new_methods {
        assert!(e.adopt_new_methods().unwrap());
        assert!(!e.adopt_new_methods().unwrap());
    }
    assert!(e.ensure_ware_market(Ware::Caustic).unwrap());
    assert!(e.ensure_ware_market(Ware::BleachingPowder).unwrap());
    e
}

fn d0(e: &Economy, component: &str) -> f64 {
    match component {
        "H2SO4" => e.chemical_market_view(1).unwrap().chemicals[0].demand_kg_per_day,
        "Na2CO3" => {
            e.market_view()
                .into_iter()
                .find(|v| v.component == "Na2CO3")
                .unwrap()
                .demand_kg_per_day
        }
        _ => {
            e.ware_view(Ware::Caustic, 1)
                .unwrap()
                .unwrap()
                .demand_kg_per_day
        }
    }
}

/// Sell `kg` of the component today.
fn sell(e: &mut Economy, component: &str, kg: f64) {
    match component {
        "H2SO4" => {
            // 100 % acid is not a lot of a solid: sell as the econ2b tests do, a
            // lot of 96 % acid holding `kg` of H2SO4.
            let mol = kg / 0.098_072;
            let water = kg * 4.0 / 96.0 / 0.018_015;
            let amount = |formula: &str, mol: f64| ChemicalAmount {
                formula: formula.into(),
                phase: Phase::Liquid,
                mol,
            };
            let mut vessel = Vessel::empty(VesselSpec::beaker(1e6));
            vessel.inventory = vec![amount("H2SO4", mol), amount("H2O", water)];
            e.sell_to_market_with_transport_days("H2SO4", &vessel, 0)
                .unwrap();
        }
        "Na2CO3" => {
            e.sell_to_market_with_transport_days("Na2CO3", &lot("Na2CO3", kg), 0)
                .unwrap();
        }
        _ => {
            e.sell_ware_in(Ware::Caustic, 1, kg, &BTreeMap::new(), 0)
                .unwrap();
        }
    }
}

/// Sell `times` of the city's demand of the component today.
fn sell_times(e: &mut Economy, component: &str, times: f64) {
    let kg = times * d0(e, component);
    sell(e, component, kg);
}

fn capacity(e: &Economy, component: &str) -> f64 {
    e.new_method_capacity_kg(1, component)
}

#[test]
fn the_capacity_follows_the_players_sales_by_the_formula() {
    let mut e = economy(true);
    assert_eq!(NewMethodSettings::bundled().unwrap().tau_days, TAU);
    for component in ["H2SO4", "Na2CO3", "caustic_soda"] {
        assert_eq!(capacity(&e, component), 0.0);
    }
    let kg = 2.0 * d0(&e, "Na2CO3");
    sell(&mut e, "Na2CO3", kg);
    // The capacity does not move before the day closes.
    assert_eq!(capacity(&e, "Na2CO3"), 0.0);
    e.advance_day(0).unwrap();
    let sold = e
        .market_view()
        .into_iter()
        .find(|v| v.component == "Na2CO3")
        .unwrap()
        .supplied_previous_day_kg;
    let m1 = capacity(&e, "Na2CO3");
    assert!(
        (m1 - sold / TAU).abs() < 1e-12,
        "{m1} against {}",
        sold / TAU
    );
    // A day without sales: M(today) = M(yesterday) + (0 - M(yesterday)) / tau.
    e.advance_day(0).unwrap();
    let m2 = capacity(&e, "Na2CO3");
    assert!((m2 - (m1 + (0.0 - m1) / TAU)).abs() < 1e-12);
    // Another day of the same sale: M + (sold - M) / tau.
    sell(&mut e, "Na2CO3", kg);
    e.advance_day(0).unwrap();
    let m3 = capacity(&e, "Na2CO3");
    // The second lot is the same up to the rounding of the sale's measured kg.
    assert!((m3 - (m2 + (sold - m2) / TAU)).abs() < 1e-6);
    // The other chemicals were not sold.
    assert_eq!(capacity(&e, "H2SO4"), 0.0);
    assert_eq!(capacity(&e, "caustic_soda"), 0.0);
}

#[test]
fn without_sales_nothing_changes() {
    // Thirty days without a sale: the capacity and the index stay as they were
    // (time alone changes nothing), and what the save holds is the one without
    // the new methods plus their settings.
    let mut with = economy(true);
    let mut without = economy(false);
    for _ in 0..30 {
        with.advance_day(0).unwrap();
        without.advance_day(0).unwrap();
    }
    assert_eq!(with.basic_price_index(1), Some(BasicIndex::NONE));
    assert_eq!(without.basic_price_index(1), None);
    let mut a = serde_json::to_value(&with).unwrap();
    let b = serde_json::to_value(&without).unwrap();
    let held = a["state"]["market"]
        .as_object_mut()
        .unwrap()
        .remove("new_methods")
        .unwrap();
    // Nobody sold anything: no city holds a capacity.
    assert!(held.get("capacity_kg_per_day").is_none(), "{held}");
    // The state is the one without the new methods.
    // (and the bleaching powder market, adopted after them, carries its link).
    let link = a["state"]["market"]["bleaching_powder"]["settings"]
        .as_object_mut()
        .unwrap()
        .remove("price_link")
        .unwrap();
    assert_eq!(link, "bleaching_powder");
    assert!(a["state"] == b["state"], "the states differ");
    // Every price the player meets is the same.
    for component in ["H2SO4", "Na2CO3"] {
        let kg = d0(&with, component);
        let quote = |e: &Economy| {
            e.market_quote(
                component,
                &if component == "H2SO4" {
                    lot("H2SO4", kg)
                } else {
                    lot("Na2CO3", kg)
                },
            )
            .map(|q| q.amount)
            .unwrap_or(0)
        };
        assert_eq!(quote(&with), quote(&without), "{component}");
    }
}

#[test]
fn the_prices_fall_with_the_capacity_and_stop_at_the_cost() {
    let mut e = economy(true);
    let settings = NewMethodSettings::bundled().unwrap();
    let before = e.basic_price_index(1).unwrap();
    assert_eq!(before, BasicIndex::NONE);
    // Selling twice the demand of each every day, about a year (a few months'
    // worth of the capacity, M at 1 - (1 - 1/180)^240 = 74 % of the sales).
    let mut last = before;
    let mut seen = false;
    for day in 0..240 {
        for component in ["H2SO4", "Na2CO3", "caustic_soda"] {
            let kg = 2.0 * d0(&e, component);
            sell(&mut e, component, kg);
        }
        e.advance_day(0).unwrap();
        let index = e.basic_price_index(1).unwrap();
        // The three prices never rise while the sales go on.
        assert!(index.h2so4 <= last.h2so4 + 1e-12, "day {day}: {index:?}");
        assert!(index.na2co3 <= last.na2co3 + 1e-12, "day {day}: {index:?}");
        assert!(index.naoh <= last.naoh + 1e-12, "day {day}: {index:?}");
        seen |= index.h2so4 < 1.0 && index.na2co3 < 1.0 && index.naoh < 1.0;
        last = index;
    }
    assert!(seen, "the capacity lowered all three prices: {last:?}");
    // The acid never falls under the cost of the new method: 3.9 of 30.75.
    let acid = settings
        .wares
        .iter()
        .find(|w| w.component == "H2SO4")
        .unwrap();
    assert!(
        last.h2so4 >= acid.cost_low_silver_per_kg / 30.75 - 1e-9,
        "{last:?}"
    );
    let soda = settings
        .wares
        .iter()
        .find(|w| w.component == "Na2CO3")
        .unwrap();
    assert!(
        last.na2co3 >= soda.cost_low_silver_per_kg / 70.74 - 1e-9,
        "{last:?}"
    );
    // The sales stop: the capacity falls back, the prices come up (the formula
    // gives back what the sales gave).
    let low = last;
    for _ in 0..360 {
        e.advance_day(0).unwrap();
    }
    let after = e.basic_price_index(1).unwrap();
    assert!(after.h2so4 > low.h2so4 && after.na2co3 > low.na2co3 && after.naoh > low.naoh);
}

#[test]
fn the_players_own_price_falls_with_the_capacity() {
    // Note 2 of ECON4.md 3: the player's own price of soda ash falls and stays
    // down while the sales go on, and comes back when they stop.
    let mut e = economy(true);
    let kg = d0(&e, "Na2CO3");
    let quote = |e: &Economy| e.market_quote("Na2CO3", &lot("Na2CO3", kg)).unwrap().amount;
    let start = quote(&e);
    for _ in 0..300 {
        sell(&mut e, "Na2CO3", kg);
        e.advance_day(0).unwrap();
    }
    let selling = quote(&e);
    assert!(selling < start * 8 / 10, "{start} -> {selling}");
    for _ in 0..720 {
        e.advance_day(0).unwrap();
    }
    let rested = quote(&e);
    assert!(
        rested > selling && rested as f64 > start as f64 * 0.95,
        "{rested}"
    );
}

#[test]
fn a_ware_with_a_link_follows_the_index_and_is_the_base_without_it() {
    for code in [
        "sulfuric_acid",
        "soda_ash",
        "sodium_hydroxide",
        "hydrochloric_acid",
        "chlorine",
        "bleaching_powder",
        "znso4",
        "alumina",
        "cryolite",
        "aluminium_fluoride",
        "rayon",
    ] {
        assert_eq!(linked_price(code, 12.34, None), 12.34, "{code}");
        assert_eq!(
            linked_price(code, 12.34, Some(BasicIndex::NONE)),
            12.34,
            "{code}"
        );
        let lower = linked_price(
            code,
            12.34,
            Some(BasicIndex {
                h2so4: 0.5,
                na2co3: 0.5,
                naoh: 0.5,
            }),
        );
        assert!(lower < 12.34 && lower > 0.0, "{code}: {lower}");
    }
    // A ware with no link is not moved.
    let index = BasicIndex {
        h2so4: 0.2,
        na2co3: 0.2,
        naoh: 0.2,
    };
    assert_eq!(linked_price("aniline", 49.23, Some(index)), 49.23);
}

fn float(v: &toml::Value, key: &str) -> f64 {
    v[key].as_float().unwrap_or_else(|| panic!("{key}"))
}

/// The kg of each basic chemical a ware's cost formula holds, all the way down
/// the chain of the ledger's formulas (a joint product takes its share).
fn held(ledger: &toml::Value, id: &str) -> [f64; 3] {
    let costs = ledger["costs"].as_array().unwrap();
    let c = costs
        .iter()
        .find(|c| c["id"].as_str() == Some(id))
        .unwrap_or_else(|| panic!("no formula {id}"));
    let share = if c["basis"].as_str() == Some("joint_product") {
        const KG_PER_LB: f64 = 0.453_592_37;
        const KG_PER_SHORT_TON: f64 = 907.184_74;
        let j = &c["joint"];
        let product = float(j, "product_dollars")
            / (float(j, "product_lb") * float(j, "product_content") * KG_PER_LB);
        let other = float(j, "other_dollars") / (float(j, "other_short_tons") * KG_PER_SHORT_TON);
        product / (product + float(j, "other_kg_per_kg") * other)
    } else {
        1.0
    };
    let mut out = [0.0; 3];
    for input in c["inputs"].as_array().into_iter().flatten() {
        let kg = float(input, "kg") * share;
        match input["row"].as_str().unwrap() {
            "h2so4_market" => out[0] += kg,
            "na2co3" => out[1] += kg,
            "caustic" => out[2] += kg,
            other if costs.iter().any(|c| c["id"].as_str() == Some(other)) => {
                let sub = held(ledger, other);
                for i in 0..3 {
                    out[i] += kg * sub[i];
                }
            }
            _ => {}
        }
    }
    out
}

#[test]
fn every_link_is_what_the_ledger_formulas_hold() {
    let ledger = load("price-eras.toml");
    let links = load("price-links.toml");
    let reference = &links["reference"];
    // The base-era prices of the three chemicals are the ledger's rows.
    for (key, row) in [
        ("h2so4", "h2so4_market"),
        ("na2co3", "na2co3"),
        ("naoh", "caustic"),
    ] {
        let found = ledger["prices"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["id"].as_str() == Some(row))
            .unwrap();
        assert_eq!(float(reference, key), float(found, "value"), "{key}");
    }
    // Each ware's coefficients are the kg its formula holds.
    for (code, formula) in [
        ("hydrochloric_acid", "ferm_hcl"),
        ("chlorine", "ferm_chlorine"),
        ("bleaching_powder", "bleach"),
        ("znso4", "zinc_sulfate"),
        ("alumina", "merchant_alumina"),
        ("cryolite", "merchant_cryolite"),
        ("aluminium_fluoride", "merchant_aluminium_fluoride"),
        ("rayon", "rayon"),
    ] {
        let row = links["links"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["code"].as_str() == Some(code))
            .unwrap_or_else(|| panic!("no link for {code}"));
        let at = |key: &str| row.get(key).and_then(toml::Value::as_float).unwrap_or(0.0);
        let held = held(&ledger, formula);
        for (i, key) in ["h2so4", "na2co3", "naoh"].into_iter().enumerate() {
            assert!(
                (at(key) - held[i]).abs() < 6e-5,
                "{code}.{key}: file {}, formula {}",
                at(key),
                held[i]
            );
        }
    }
    // A ware's price moves by exactly the kg it holds times the chemical's change.
    let index = BasicIndex {
        h2so4: 0.5,
        na2co3: 1.0,
        naoh: 1.0,
    };
    let moved = linked_price("cryolite", 113.07, Some(index));
    assert!((113.07 - moved - 1.69154 * 30.75 * 0.5).abs() < 1e-9);
}

#[test]
fn the_markets_that_follow_are_not_under_the_merchants_price() {
    // The bleaching powder's market price of the day is the merchant's, whatever
    // the capacity: a merchant never sells under the market of the same ware.
    let mut e = economy(true);
    let merchant = |e: &Economy| linked_price("bleaching_powder", 12.43, e.basic_price_index(1));
    let market = |e: &Economy| {
        e.ware_view(Ware::BleachingPowder, 1)
            .unwrap()
            .unwrap()
            .reference_price_per_kg
    };
    assert_eq!(market(&e), 12.43);
    assert_eq!(merchant(&e), 12.43);
    for day in 0..300 {
        sell_times(&mut e, "H2SO4", 2.0);
        e.advance_day(0).unwrap();
        assert!(
            merchant(&e) >= market(&e) - 1e-9,
            "day {day}: merchant {} market {}",
            merchant(&e),
            market(&e)
        );
    }
    assert!(market(&e) < 12.43, "the powder follows the acid down");
    // A save without the new methods is not linked.
    let mut old = economy(false);
    for _ in 0..30 {
        sell_times(&mut old, "H2SO4", 2.0);
        old.advance_day(0).unwrap();
    }
    assert_eq!(market(&old), 12.43);
    assert_eq!(old.basic_price_index(1), None);
}

#[test]
fn the_new_methods_survive_a_save() {
    let mut e = economy(true);
    for _ in 0..40 {
        sell_times(&mut e, "Na2CO3", 2.0);
        e.advance_day(0).unwrap();
    }
    let text = serde_json::to_string(&e).unwrap();
    let mut loaded: Economy = serde_json::from_str(&text).unwrap();
    loaded.validate().unwrap();
    assert_eq!(
        loaded.new_method_capacity_kg(1, "Na2CO3"),
        e.new_method_capacity_kg(1, "Na2CO3")
    );
    assert_eq!(loaded.basic_price_index(1), e.basic_price_index(1));
    // The two go on the same way.
    for _ in 0..5 {
        sell(&mut e, "Na2CO3", 50.0);
        sell(&mut loaded, "Na2CO3", 50.0);
        e.advance_day(0).unwrap();
        loaded.advance_day(0).unwrap();
    }
    assert_eq!(
        serde_json::to_string(&e).unwrap(),
        serde_json::to_string(&loaded).unwrap()
    );
}

/// ECON4d measurement (docs/process/ECON4.md 10.3), not a check: `cargo test -p
/// chemifacta-economy --test all econ4d::measure -- --ignored --nocapture`. Each
/// row sells a constant amount a day to region 1's city for a year and a half and
/// prints what a lot of one day's demand then fetches, the index of the later
/// wares, and what it fetches again after the sales stop for two years.
#[test]
#[ignore = "a measurement that prints a table"]
fn measure_cautions() {
    let quote = |e: &Economy, component: &str, kg: f64| -> f64 {
        let material = if component == "Na2CO3" {
            lot("Na2CO3", kg)
        } else {
            let mol = kg / 0.098_072;
            let mut v = Vessel::empty(VesselSpec::beaker(1e6));
            v.inventory = vec![
                ChemicalAmount {
                    formula: "H2SO4".into(),
                    phase: Phase::Liquid,
                    mol,
                },
                ChemicalAmount {
                    formula: "H2O".into(),
                    phase: Phase::Liquid,
                    mol: kg * 4.0 / 96.0 / 0.018_015,
                },
            ];
            v
        };
        e.market_quote(component, &material).unwrap().amount as f64 / 1000.0
    };
    for (component, label) in [("H2SO4", "acid"), ("Na2CO3", "soda")] {
        let probe = d0(&economy(true), component);
        println!(
            "{label}: D0 {probe:.1} kg/day, price of a D0 lot per kg: {:.2}",
            quote(&economy(true), component, probe) / probe * 1000.0
        );
        for times in [0.1, 0.25, 0.5, 1.0, 2.0, 4.0] {
            let mut e = economy(true);
            let kg = times * probe;
            let mut line = format!("{label} sells {times:>4}×D0 ({kg:>7.1} kg/day):");
            for day in 1..=540 {
                sell(&mut e, component, kg);
                e.advance_day(0).unwrap();
                if [30, 90, 180, 360, 540].contains(&day) {
                    let q = quote(&e, component, probe) / probe * 1000.0;
                    let i = e.basic_price_index(1).unwrap();
                    let idx = if component == "H2SO4" {
                        i.h2so4
                    } else {
                        i.na2co3
                    };
                    line += &format!(
                        "  d{day}: M {:>6.1} price {q:>6.2} idx {idx:.3}",
                        capacity(&e, component)
                    );
                }
            }
            for _ in 0..730 {
                e.advance_day(0).unwrap();
            }
            let rest = quote(&e, component, probe) / probe * 1000.0;
            line += &format!("  after 730 days idle: price {rest:.2}");
            println!("{line}");
        }
    }
}

/// ECON4d measurement (docs/process/ECON4.md 10.4): what a works pays for its acid
/// from the city's merchant (wet copper: 881 kg a tonne of copper) after the player
/// has sold acid for 540 days. `--ignored --nocapture`.
#[test]
#[ignore = "a measurement that prints a table"]
fn measure_acid_bought_by_a_works() {
    use chemifacta_economy::MerchantChemical;
    for times in [0.0, 1.0, 2.0, 4.0] {
        let mut e = economy(true);
        let kg = times * d0(&e, "H2SO4");
        for _ in 0..540 {
            if kg > 0.0 {
                sell(&mut e, "H2SO4", kg);
            }
            e.advance_day(0).unwrap();
        }
        let book = e.merchant_quote_book(1).unwrap();
        let line: Vec<String> = [14.0, 100.0, 881.0]
            .iter()
            .map(|q| {
                let lot = book.quote(MerchantChemical::SulfuricAcid, *q).unwrap();
                format!(
                    "{q:>5} kg: {:>8.0} silver ({:.2}/kg)",
                    lot.silver, lot.silver_per_kg
                )
            })
            .collect();
        println!(
            "acid sold {times}×D0 a day for 540 days -> buys: {}",
            line.join("; ")
        );
    }
}
