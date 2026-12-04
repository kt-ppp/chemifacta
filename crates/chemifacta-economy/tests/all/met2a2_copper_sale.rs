//! MET2a-2: the outside refiner's price for cement copper. The price is for the
//! copper in the lot (34 silver/kg at a copper share of 0.75, in proportion
//! below and above it); it falls linearly with the day's sales up to the daily
//! cap; a lot is paid the integral of the price, so splitting the sale keeps the
//! money; a sale over the cap is refused and the money is not changed.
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
    let quote = economy.cement_copper_quote_in(100.0, 0.75).unwrap();
    assert_eq!(quote.amount, 3315);
    let before = economy.funds();
    let sale = economy.sell_cement_copper_in(100.0, 0.75, 0).unwrap();
    assert_eq!(sale.quote.amount, 3315);
    assert_eq!(economy.funds(), before + 3315);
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

/// The refiner pays for the copper in the lot: a lot of half the reference share
/// is paid half, a lot of the reference share is paid the reference price, and a
/// share that is not a share (zero, over one, not a number) is refused.
#[test]
fn the_price_follows_the_copper_the_lot_holds() {
    let economy = economy();
    let at_reference = economy.cement_copper_quote_in(100.0, 0.75).unwrap();
    let half = economy.cement_copper_quote_in(100.0, 0.375).unwrap();
    let wet_cake = economy.cement_copper_quote_in(100.0, 0.4975).unwrap();
    assert_eq!(at_reference.amount, 3315);
    assert_eq!(half.amount, 1657); // 3315 / 2 = 1657.5, paid in whole silver
    // 45.3 silver per kg of copper in the lot: 0.4975 x 45.3 (1 - 0.5 x 50 / 1000) x 100.
    let expected: f64 = 0.4975 / 0.75 * 34.0 * (1.0 - 0.5 * 50.0 / 1000.0) * 100.0;
    assert_eq!(wet_cake.amount, expected.floor() as u64);
    for bad in [0.0, -0.1, 1.01, f64::NAN] {
        assert!(economy.cement_copper_quote_in(100.0, bad).is_err(), "{bad}");
    }
}

/// A sale recorded before the lot's copper share was part of the command (and of
/// the settings it carries) replays at the share the first price was set for
/// (0.75), to the same money.
#[test]
fn a_command_recorded_without_a_copper_share_replays_at_the_old_price() {
    fn strip(value: &mut serde_json::Value, removed: &mut usize) {
        match value {
            serde_json::Value::Object(map) => {
                for key in ["copper_fraction", "reference_copper_fraction"] {
                    if map.remove(key).is_some() {
                        *removed += 1;
                    }
                }
                map.values_mut().for_each(|v| strip(v, removed));
            }
            serde_json::Value::Array(items) => items.iter_mut().for_each(|v| strip(v, removed)),
            _ => {}
        }
    }
    let mut economy = economy();
    economy.sell_cement_copper_in(100.0, 0.75, 0).unwrap();
    let mut old = serde_json::to_value(&economy).unwrap();
    let mut removed = 0;
    strip(&mut old, &mut removed);
    assert_eq!(removed, 2, "the command and its settings carry the share");
    let replayed: Economy = serde_json::from_value(old).unwrap();
    assert_eq!(replayed.funds(), economy.funds());
    assert_eq!(replayed, economy);
}
