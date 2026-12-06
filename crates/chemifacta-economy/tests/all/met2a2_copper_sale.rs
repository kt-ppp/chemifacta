//! MET2a-2 and MET2b-1.2: the outside refiner's price for cement copper. The
//! refiner pays for the copper in the lot less the deduction of the trade (1.3
//! units of the lot's mass) at the refined copper's price (64.6 silver/kg of
//! copper, ECON3b) less the refining toll (0.56 silver/kg); the price falls linearly
//! with the day's sales up to the daily cap; a lot is paid the integral of the
//! price, so splitting the sale keeps the money; a sale over the cap is refused
//! and the money is not changed.

/// Silver per kg of a lot of copper share `share`, before the day's fall.
fn terms(share: f64) -> f64 {
    (share - 0.013) * (48.45 / 0.75 - 0.56)
}
use chemifacta_economy::{CopperSaleSettings, Economy, LedgerCategory};

fn economy() -> Economy {
    let mut economy = Economy::new(93).unwrap();
    economy
        .credit(LedgerCategory::Sale, 1_000_000, "MET2a-2 sale test")
        .unwrap();
    economy
}

#[test]
fn the_first_sale_is_the_reference_price_at_the_middle_of_the_lot() {
    let mut economy = economy();
    let room = economy.cement_copper_room_kg().unwrap();
    assert!((room - 1000.0).abs() < 1e-9, "{room}");
    // 0.737 of the lot is paid at 64.6 - 0.56 = 64.04 silver/kg; slope 0.5, cap
    // 1000: at the middle of 100 kg (q = 50) the price falls to 0.975 of that.
    let expected = (terms(0.75) * 0.975 * 100.0).floor() as u64;
    let quote = economy.cement_copper_quote_in(100.0, 0.75).unwrap();
    assert_eq!(quote.amount, expected);
    assert_eq!(expected, 4601);
    let before = economy.funds();
    let sale = economy.sell_cement_copper_in(100.0, 0.75, 0).unwrap();
    assert_eq!(sale.quote.amount, expected);
    assert_eq!(economy.funds(), before + expected);
}

#[test]
fn splitting_a_sale_keeps_the_money() {
    let mut whole = economy();
    let mut parts = economy();
    let a = whole.sell_cement_copper_in(200.0, 0.5, 0).unwrap();
    let b = parts.sell_cement_copper_in(100.0, 0.5, 0).unwrap();
    let c = parts.sell_cement_copper_in(100.0, 0.5, 0).unwrap();
    let split = b.quote.amount + c.quote.amount;
    assert!(
        a.quote.amount.abs_diff(split) <= 1,
        "whole {} split {split}",
        a.quote.amount
    );
}

#[test]
fn the_daily_cap_is_enforced_and_a_refused_sale_changes_nothing() {
    let mut economy = economy();
    economy.sell_cement_copper_in(1000.0, 0.75, 0).unwrap();
    let room = economy.cement_copper_room_kg().unwrap();
    assert!(room.abs() < 1e-9, "{room}");
    let funds = economy.funds();
    assert!(economy.sell_cement_copper_in(1.0, 0.75, 0).is_err());
    assert_eq!(economy.funds(), funds);
}

/// The refiner pays for the copper in the lot less the deduction: the money is
/// proportional to the share less 0.013, and a lot at or under the deduction (or a
/// share that is not a share: over one, not a number) is paid nothing or refused.
#[test]
fn the_price_follows_the_copper_the_lot_holds_less_the_deduction() {
    let economy = economy();
    let wet_cake = economy.cement_copper_quote_in(100.0, 0.4975).unwrap();
    let expected = (terms(0.4975) * (1.0 - 0.5 * 50.0 / 1000.0) * 100.0).floor() as u64;
    assert_eq!(wet_cake.amount, expected);
    // A poorer lot loses a larger share of its price to the deduction: a lot of
    // half the share is paid less than half.
    let half = economy.cement_copper_quote_in(100.0, 0.375).unwrap();
    let full = economy.cement_copper_quote_in(100.0, 0.75).unwrap();
    assert!(2 * half.amount < full.amount);
    // Not above the deduction: nothing is paid.
    assert_eq!(
        economy.cement_copper_quote_in(100.0, 0.013).unwrap().amount,
        0
    );
    assert_eq!(
        economy.cement_copper_quote_in(100.0, 0.01).unwrap().amount,
        0
    );
    for bad in [0.0, -0.1, 1.01, f64::NAN] {
        assert!(economy.cement_copper_quote_in(100.0, bad).is_err(), "{bad}");
    }
}

/// Settings recorded before the lot's copper share and the trade's terms were part of
/// the command carry none of them: they read as the share 0.75, no deduction and no toll
/// (the price of their time, 48.45 silver/kg at the reference share since ECON3b).
#[test]
fn settings_recorded_without_the_terms_read_as_the_old_price() {
    let mut value = serde_json::to_value(CopperSaleSettings::bundled().unwrap()).unwrap();
    let map = value.as_object_mut().unwrap();
    for key in [
        "reference_copper_fraction",
        "deduction_fraction",
        "refining_charge_per_kg",
    ] {
        assert!(map.remove(key).is_some(), "{key}");
    }
    let old: CopperSaleSettings = serde_json::from_value(value).unwrap();
    assert_eq!(old.reference_copper_fraction, 0.75);
    assert_eq!(old.deduction_fraction, 0.0);
    assert_eq!(old.refining_charge_per_kg, 0.0);
    assert_eq!(old.reference_price_per_kg, 48.45);
}

/// A command whose settings carry no terms (zero) is written without them, so a
/// save made before MET2b-1.2 keeps its bytes when it is saved again.
#[test]
fn a_zero_term_is_not_written() {
    let mut s = CopperSaleSettings::bundled().unwrap();
    s.deduction_fraction = 0.0;
    s.refining_charge_per_kg = 0.0;
    let text = serde_json::to_string(&s).unwrap();
    assert!(!text.contains("deduction_fraction") && !text.contains("refining_charge"));
    let back: CopperSaleSettings = serde_json::from_str(&text).unwrap();
    assert_eq!(back, s);
}
