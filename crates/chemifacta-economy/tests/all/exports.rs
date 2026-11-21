use chemifacta_core::{element::ElementTable, formula::Formula};
use chemifacta_economy::{Economy, EconomyError, ExportSettings, LedgerCategory};
use chemifacta_lab::{ChemicalAmount, Phase, Vessel, VesselSpec};

fn soda(kg: f64) -> Vessel {
    let elements = ElementTable::builtin().unwrap();
    let mut lot = Vessel::empty(VesselSpec::beaker(1000.0));
    lot.inventory.push(ChemicalAmount {
        formula: "Na2CO3".into(),
        phase: Phase::Solid,
        mol: kg
            / Formula::parse("Na2CO3", &elements)
                .unwrap()
                .molar_mass(&elements)
                .unwrap()
                .0,
    });
    lot
}

/// BAL6 P9: a merchant of a port city (freight 1.2 silver/kg beyond the
/// port, BAL5 case B); the founding city's own merchant does not buy.
fn port_merchant() -> ExportSettings {
    let mut settings = ExportSettings::bundled().unwrap();
    settings.products[0].remote_freight_per_kg = 1.2;
    settings
}

fn buying(seed: u64) -> Economy {
    let mut e = Economy::new(seed).unwrap();
    e.set_export_settings(port_merchant()).unwrap();
    e
}

#[test]
fn price_is_remote_less_freight_and_margin_without_regional_price_pressure() {
    let mut e = Economy::new(42).unwrap();
    // BAL7b: the founding city's exporter uses remote price 70.74 - 10.026 - 1.0.
    let lot = soda(100.0);
    let v = e.export_view().remove(0);
    assert!((v.export_price_per_kg - (70.74 - 10.026 - 1.0)).abs() < 1e-12);
    // BAL6 P9: if freight out eats the remote price, the merchant does not buy
    // and nothing changes (`ExportNotBought`).
    let mut too_far = port_merchant();
    too_far.products[0].remote_freight_per_kg = 75.0;
    e.set_export_settings(too_far).unwrap();
    let v_neg = e.export_view().remove(0);
    assert!((v_neg.export_price_per_kg - (70.74 - 75.0 - 1.0)).abs() < 1e-12);
    let before = serde_json::to_vec(&e).unwrap();
    assert!(matches!(
        e.export_quote("Na2CO3", &lot),
        Err(EconomyError::ExportNotBought { .. })
    ));
    assert!(matches!(
        e.sell_to_export_with_transport_days("Na2CO3", &lot, 2),
        Err(EconomyError::ExportNotBought { .. })
    ));
    assert_eq!(serde_json::to_vec(&e).unwrap(), before);
    // A port city's merchant buys at 70.74 - 1.2 - 1 before any export today.
    e.set_export_settings(port_merchant()).unwrap();
    let v = e.export_view().remove(0);
    assert!((v.export_price_per_kg - (70.74 - 1.2 - 1.0)).abs() < 1e-12);
    assert_eq!(v.remote_supplied_today_kg, Some(0.0));
    // ECON1b: the lot is paid the mean remote price over its own quantity at
    // the shared remote market, a little below the first kilogram's.
    let q = e.export_quote("Na2CO3", &lot).unwrap();
    assert!(
        q.base_price_per_kg < v.export_price_per_kg
            && q.base_price_per_kg > v.export_price_per_kg - 1.0,
        "{q:?}"
    );
    assert_eq!(q.demand_price_coefficient, 1.0);
    assert_eq!(
        q.amount,
        (q.base_price_per_kg * q.mass_kg.value * q.quality_coefficient).floor() as u64
    );
    let local = e.market_view();
    e.sell_to_export_with_transport_days("Na2CO3", &lot, 2)
        .unwrap();
    // The city's own market is not the remote one.
    assert_eq!(e.market_view(), local);
    // The remote market took the lot: the next lot of the day is paid less,
    // and the next day starts from the reference price again.
    let quantity = q.mass_kg.value * q.quality_coefficient;
    let after = e.export_view().remove(0);
    assert_eq!(after.remote_supplied_today_kg, Some(quantity));
    assert!(after.remote_price_per_kg < 70.74);
    assert!(e.export_quote("Na2CO3", &lot).unwrap().base_price_per_kg < q.base_price_per_kg);
    e.advance_day(0).unwrap();
    assert!((e.export_view()[0].export_price_per_kg - (70.74 - 1.2 - 1.0)).abs() < 1e-12);
}

#[test]
fn finite_monthly_cap_is_reserved_at_dispatch_and_failure_is_atomic() {
    let mut e = buying(42);
    let lot = soda(100.0);
    let quantity = {
        let q = e.export_quote("Na2CO3", &lot).unwrap();
        q.mass_kg.value * q.quality_coefficient
    };
    let mut settings = port_merchant();
    settings.products[0].monthly_cap_kg = quantity * 2.0;
    e.set_export_settings(settings).unwrap();
    for _ in 0..2 {
        e.sell_to_export_with_transport_days("Na2CO3", &lot, 40)
            .unwrap();
    }
    assert_eq!(e.export_view()[0].remaining_kg, 0.0);
    assert_eq!(e.funds(), 180_000);
    let before = serde_json::to_vec(&e).unwrap();
    assert!(matches!(
        e.sell_to_export_with_transport_days("Na2CO3", &lot, 1),
        Err(EconomyError::ExportCapacity {
            remaining_kg: 0.0,
            ..
        })
    ));
    assert_eq!(serde_json::to_vec(&e).unwrap(), before);
}

#[test]
fn month_reset_does_not_erase_old_transit_and_export_ledger_pays_once() {
    let mut e = buying(42);
    let sale = e
        .sell_to_export_with_transport_days("Na2CO3", &soda(100.0), 32)
        .unwrap();
    for _ in 0..29 {
        e.advance_day(0).unwrap();
    }
    assert_eq!(e.day(), 30);
    assert!(e.export_view()[0].committed_this_month_kg > 0.0);
    e.advance_day(0).unwrap();
    let v = e.export_view().remove(0);
    assert_eq!(
        (v.month_start_day, v.committed_this_month_kg, v.remaining_kg),
        (31, 0.0, 20_000.0)
    );
    assert_eq!(e.funds(), 180_000);
    let bytes = serde_json::to_vec(&e).unwrap();
    let mut restored: Economy = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(serde_json::to_vec(&restored).unwrap(), bytes);
    for _ in 0..3 {
        e.advance_day(0).unwrap();
        restored.advance_day(0).unwrap();
    }
    assert_eq!(e, restored);
    assert_eq!(e.funds(), 180_000 + sale.quote.amount);
    let ledger = e.player_view().ledger;
    assert_eq!(ledger.len(), 1);
    assert_eq!(ledger[0].category, LedgerCategory::Export);
    assert_eq!(ledger[0].day, sale.settlement_day);
    assert_eq!(ledger[0].amount, sale.quote.amount as i64);
    e.validate().unwrap();
}

#[test]
fn configurable_assumptions_preserve_committed_cap_and_pending_price() {
    let mut e = buying(42);
    let sale = e
        .sell_to_export_with_transport_days("Na2CO3", &soda(100.0), 1)
        .unwrap();
    let used = e.export_view()[0].committed_this_month_kg;
    let mut settings = port_merchant();
    settings.products[0].remote_freight_per_kg = 3.0;
    e.set_export_settings(settings.clone()).unwrap();
    assert_eq!(e.export_view()[0].committed_this_month_kg, used);
    // ECON1b: the remote price after today's lot, less the new freight.
    let v = e.export_view().remove(0);
    assert!(v.remote_price_per_kg < 70.74);
    assert!((v.export_price_per_kg - (v.remote_price_per_kg - 3.0 - 1.0)).abs() < 1e-12);
    settings.products[0].monthly_cap_kg = used / 2.0;
    let before = serde_json::to_vec(&e).unwrap();
    assert!(e.set_export_settings(settings).is_err());
    assert_eq!(serde_json::to_vec(&e).unwrap(), before);
    e.advance_day(0).unwrap();
    assert_eq!(e.funds(), 180_000 + sale.quote.amount);
    e.validate().unwrap();
}

#[test]
fn invalid_price_and_overflow_do_not_mutate_or_capture_defaults() {
    let mut e = Economy::new(42).unwrap();
    let before = serde_json::to_vec(&e).unwrap();
    let mut settings = ExportSettings::bundled().unwrap();
    // The merchant's price must stay below the regional price (70.74).
    settings.products[0].remote_price_per_kg = 85.0;
    assert!(e.set_export_settings(settings.clone()).is_err());
    settings.products[0].remote_price_per_kg = 70.74;
    settings.products[0].remote_freight_per_kg = 0.0;
    assert!(e.set_export_settings(settings.clone()).is_err());
    settings.products[0].remote_price_per_kg = f64::NAN;
    assert!(e.set_export_settings(settings).is_err());
    assert!(
        e.sell_to_export_with_transport_days("Na2CO3", &soda(1.0), u64::MAX)
            .is_err()
    );
    assert!(
        e.sell_to_export_with_transport_days("Na2CO3", &soda(0.000001), 0)
            .is_err()
    );
    assert_eq!(serde_json::to_vec(&e).unwrap(), before);
    assert!(
        serde_json::from_slice::<serde_json::Value>(&before).unwrap()["state"]
            .get("exports")
            .is_none()
    );
}

#[test]
fn saved_usage_and_contract_assumptions_are_replay_validated() {
    let mut e = buying(42);
    e.sell_to_export_with_transport_days("Na2CO3", &soda(100.0), 1)
        .unwrap();
    let mut saved = serde_json::to_value(e).unwrap();
    saved["state"]["exports"]["committed"]["Na2CO3"] = serde_json::json!(0.0);
    assert!(serde_json::from_value::<Economy>(saved).is_err());
}
