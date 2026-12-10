//! ECON4c (docs/process/ECON4.md 9): the yearly limits of the later wares a
//! player can make, the prices of the four wares that were under their feeds,
//! and the tables a save from before keeps.
use chemifacta_core::{
    electro::aluminium::works as aluminium, element::ElementTable, fluoride::works as fluoride,
};
use chemifacta_economy::regional::{
    RegionalIndustry,
    works::{
        self, AdvMake, CelluloseWorksSettings, FermLimit, FermWorksSettings, WorksInputPrices,
        WorksKind, WorksReason,
    },
};

use super::{
    econ3_price_eras::load,
    elec4c_works::{Site, site},
};

/// Up to the next value of two figures.
fn two_figures_up(kg: f64) -> f64 {
    let step = 10f64.powf(kg.log10().floor() - 1.0);
    (kg / step).ceil() * step
}

/// Each limit is a year of the smallest aluminium works' use of the ware.
#[test]
fn the_limits_are_a_year_of_the_smallest_aluminium_works() {
    let e = ElementTable::builtin().unwrap();
    let settings = FermWorksSettings::bundled().unwrap();
    let smallest = settings
        .plant(WorksKind::AluminiumWorks)
        .unwrap()
        .size
        .min_grams_per_day as f64
        / 1000.0;
    let pot = aluminium::pot_day(&e).unwrap();
    let day = aluminium::run_potline_from(&pot, smallest, Default::default(), &e).unwrap();
    assert_eq!(
        day.merchants.len(),
        settings.ferm2_merchant_annual_cap_kg.len()
    );
    for (code, kg) in day.merchants {
        let cap = settings.ferm2_merchant_annual_cap_kg[code];
        let year = two_figures_up(kg * 365.0);
        assert!((cap - year).abs() < 1e-6, "{code}: {cap} against {year}");
    }
}

/// The site's region with the alumina limit of its table set to `kg`.
fn with_alumina_limit(s: &mut Site, kg: f64) {
    let text = serde_json::to_string(&s.industry).unwrap();
    let from = "\"alumina\":14000.0";
    assert_eq!(text.matches(from).count(), 1, "the table holds the limit");
    let text = text.replace(from, &format!("\"alumina\":{kg:.1}"));
    s.industry = serde_json::from_str::<RegionalIndustry>(&text).unwrap();
}

#[test]
fn the_merchants_stop_at_the_years_limit_and_the_works_own_goes_on() {
    let e = ElementTable::builtin().unwrap();
    let mut s = site(0x4348_454d);
    let id = s.build(WorksKind::AluminiumWorks, AdvMake::Aluminium);
    with_alumina_limit(&mut s, 30.0);
    let (mut bought, mut cut) = (0.0, false);
    for _ in 0..8 {
        s.day();
        let works = &s.industry.works()[&id];
        if works.reason.is_none()
            && let Some(day) = works.last.as_ref().and_then(|l| l.ferm.as_ref())
        {
            bought += day.used_kg.get("alumina").copied().unwrap_or(0.0);
            cut |= day.limit == Some(FermLimit::MerchantCap);
        }
        if works.reason == Some(WorksReason::MerchantCap) {
            break;
        }
    }
    assert!(cut, "a day was cut short by the limit");
    assert_eq!(
        s.industry.works()[&id].reason,
        Some(WorksReason::MerchantCap)
    );
    assert!((bought - 30.0).abs() < 0.01, "bought {bought}");
    assert!(s.industry.merchant_left_kg("alumina", 1).unwrap().unwrap() < 0.01);
    // The next year the merchants bring it again.
    assert_eq!(
        s.industry.merchant_left_kg("alumina", 366).unwrap(),
        Some(30.0)
    );
    // A ware without a limit has none.
    assert_eq!(s.industry.merchant_left_kg("aniline", 1).unwrap(), None);
    // The warehouse's own alumina runs the potline on.
    let before = s.industry.works_item_kg(works::ALUMINIUM).unwrap();
    s.give(
        works::ALUMINA,
        fluoride::merchant_alumina(500.0, &e).unwrap(),
    );
    s.day();
    assert_eq!(s.industry.works()[&id].reason, None);
    assert!(s.industry.works_item_kg(works::ALUMINIUM).unwrap() > before);
}

/// A region whose table has no limits (a save from before) is not limited and
/// writes nothing new.
#[test]
fn a_table_without_limits_limits_nothing_and_adds_nothing_to_the_save() {
    let mut s = site(0x4348_454d);
    let id = s.build(WorksKind::AluminiumWorks, AdvMake::Aluminium);
    let mut value = serde_json::to_string(&s.industry).unwrap();
    let table = WorksInputPrices::current().unwrap();
    let limits = format!(
        ",\"annual_cap_kg\":{}",
        serde_json::to_string(&table.annual_cap_kg).unwrap()
    );
    assert_eq!(value.matches(&limits).count(), 1);
    value = value
        .replace(&limits, "")
        .replace("\"version\":2", "\"version\":1");
    s.industry = serde_json::from_str(&value).unwrap();
    for _ in 0..3 {
        s.day();
    }
    assert!(s.industry.works()[&id].reason.is_none());
    assert_eq!(s.industry.merchant_left_kg("alumina", 1).unwrap(), None);
    let after = serde_json::to_string(&s.industry).unwrap();
    assert!(!after.contains("merchant_year") && !after.contains("annual_cap_kg"));
}

#[test]
fn tables_from_before_econ4c_keep_the_prices_of_then() {
    let ledger = load("price-eras.toml");
    let then = |id: &str| {
        ledger["prices"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["id"].as_str() == Some(id))
            .unwrap()["before_econ4"]
            .as_float()
            .unwrap()
    };
    let cellulose = CelluloseWorksSettings::bundled().unwrap();
    let now = WorksInputPrices::current().unwrap();
    // The table ECON4b copied: version 1, the merchants' values of then.
    let mut v1 = now.clone();
    v1.version = 1;
    v1.annual_cap_kg.clear();
    v1.ferm2.insert("chlorine".into(), 3.0);
    v1.ferm2.insert("bleaching_powder".into(), 10.0);
    let earlier = WorksInputPrices::earlier().unwrap();
    assert!(earlier.annual_cap_kg.is_empty());
    assert_eq!(
        earlier.ferm2_price("chlorine").unwrap(),
        then("ferm_chlorine")
    );
    for table in [&v1, &earlier] {
        assert_eq!(
            table.cellulose_price(cellulose, "znso4"),
            then("zinc_sulfate")
        );
        assert_eq!(
            table.cellulose_price(cellulose, "glucose"),
            then("cel_glucose")
        );
        assert_eq!(
            table.cellulose_price(cellulose, "bleaching_powder"),
            then("bleach")
        );
        // A code the table lacks is the price of then too.
        let mut lacking = table.clone();
        lacking.ferm2.remove("chlorine");
        assert_eq!(lacking.ferm2_price("chlorine").unwrap(), 3.0);
    }
    assert_eq!(now.cellulose_price(cellulose, "znso4"), 23.93);
    assert_eq!(now.cellulose_price(cellulose, "glucose"), 29.3);
    assert_eq!(now.cellulose_price(cellulose, "bleaching_powder"), 12.43);
    assert_eq!(now.ferm2_price("chlorine").unwrap(), 34.0);
    // A copy of ECON4b is written back as it was read.
    let text = serde_json::to_string(&v1).unwrap();
    assert!(text.contains("\"version\":1") && !text.contains("annual_cap_kg"));
    let read: WorksInputPrices = serde_json::from_str(&text).unwrap();
    assert_eq!(serde_json::to_string(&read).unwrap(), text);
}
