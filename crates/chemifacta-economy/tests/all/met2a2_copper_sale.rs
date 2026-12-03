//! MET2a-2: the outside refiner's price for cement copper. The price falls
//! linearly with the day's sales up to the daily cap; a lot is paid the
//! integral of the price, so splitting the sale keeps the money; a sale over
//! the cap is refused and the money is not changed.
use chemifacta_economy::{Economy, LedgerCategory};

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
    // P0 = 34, slope 0.5, cap 1000: at the middle of 100 kg (q = 50) the
    // price is 34 (1 - 0.5 * 50 / 1000) = 33.15 per kg.
    let quote = economy.cement_copper_quote_in(100.0).unwrap();
    assert_eq!(quote.amount, 3315);
    let before = economy.funds();
    let sale = economy.sell_cement_copper_in(100.0, 0).unwrap();
    assert_eq!(sale.quote.amount, 3315);
    assert_eq!(economy.funds(), before + 3315);
}

#[test]
fn splitting_a_sale_keeps_the_money() {
    let mut whole = economy();
    let mut parts = economy();
    let a = whole.sell_cement_copper_in(200.0, 0).unwrap();
    let b = parts.sell_cement_copper_in(100.0, 0).unwrap();
    let c = parts.sell_cement_copper_in(100.0, 0).unwrap();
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
    economy.sell_cement_copper_in(1000.0, 0).unwrap();
    let room = economy.cement_copper_room_kg().unwrap();
    assert!(room.abs() < 1e-9, "{room}");
    let funds = economy.funds();
    assert!(economy.sell_cement_copper_in(1.0, 0).is_err());
    assert_eq!(economy.funds(), funds);
}
