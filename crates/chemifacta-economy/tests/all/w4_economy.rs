//! W4: 30-day summary rows for entries older than 90 days, verified replay
//! snapshots every 30 days, the schema 3 archive and the schema 2 migration.
use chemifacta_core::{element::ElementTable, formula::Formula};
use chemifacta_economy::{
    CityMarketSettings, DETAIL_DAYS, DemandMultiplier, Economy, ExportSettings, LedgerCategory,
    LedgerEntry, LedgerRegion, LedgerSummary,
};
use chemifacta_lab::{ChemicalAmount, Phase, Vessel, VesselSpec};
use serde_json::{Value, json};

fn lot(formula: &str, kg: f64) -> Vessel {
    let elements = ElementTable::builtin().unwrap();
    let mut lot = Vessel::empty(VesselSpec::beaker(1e6));
    lot.inventory.push(ChemicalAmount {
        formula: formula.into(),
        phase: Phase::Solid,
        mol: kg
            / Formula::parse(formula, &elements)
                .unwrap()
                .molar_mass(&elements)
                .unwrap()
                .0,
    });
    lot
}

/// The port town of tests/city_markets.rs.
fn port() -> CityMarketSettings {
    let mut exports = ExportSettings::bundled().unwrap();
    exports.products[0].remote_freight_per_kg = 1.0;
    exports.products[0].monthly_cap_kg = 60_000.0;
    CityMarketSettings {
        population: 42_000,
        demand_multipliers: vec![
            DemandMultiplier {
                component: "NaCl".into(),
                multiplier: 1.5,
            },
            DemandMultiplier {
                component: "Na2CO3".into(),
                multiplier: 2.0,
            },
        ],
        exports,
        maximum_active_orders: None,
        salt_price_per_kg: None,
        sulfuric_acid_price_per_kg: None,
    }
}

const REGIONS: [LedgerRegion; 5] = [
    LedgerRegion::HOME,
    LedgerRegion {
        region: 2,
        destination: None,
    },
    LedgerRegion {
        region: 3,
        destination: None,
    },
    LedgerRegion {
        region: 2,
        destination: Some(3),
    },
    LedgerRegion {
        region: 3,
        destination: Some(2),
    },
];

/// One day of business: regional feeds, freight both ways, disposal on some
/// days, receipts of both directions, market sales in transit, a loan's
/// daily payments and labor in the day update.
fn business_day(e: &mut Economy) {
    let day = e.day();
    if day == 1 {
        e.borrow("small").unwrap();
        e.open_city_market(2, port()).unwrap();
    }
    for (i, region) in REGIONS.into_iter().enumerate() {
        let i = i as u64;
        e.expense_in(
            LedgerCategory::FuelAndRawMaterial,
            1 + (day * 7 + i) % 13,
            "鹹水",
            region,
        )
        .unwrap();
        e.expense_in(LedgerCategory::Transport, 1 + (day + i) % 3, "輸送", region)
            .unwrap();
        if (day + i).is_multiple_of(4) {
            e.expense_in(LedgerCategory::Disposal, 2, "処分", region)
                .unwrap();
        }
    }
    if day.is_multiple_of(5) {
        e.credit_in(
            LedgerCategory::Sale,
            400 + day,
            "NaCl",
            LedgerRegion::region(2),
        )
        .unwrap();
    }
    if day.is_multiple_of(9) {
        e.sell_to_market_with_transport_days("NaCl", &lot("NaCl", 3.0), 2)
            .unwrap();
        e.sell_to_market_in(2, "Na2CO3", &lot("Na2CO3", 4.0), 3)
            .unwrap();
    }
    e.advance_day(2).unwrap();
}

fn save(e: &Economy) -> Vec<u8> {
    serde_json::to_vec(e).unwrap()
}

fn load(bytes: &[u8]) -> Economy {
    serde_json::from_slice(bytes).unwrap()
}

/// Independent reference: merge the schema 2 ledger's rows older than the
/// 90-day window into (month, category, region, direction, description)
/// rows, months ascending and first appearance first.
fn expected_ledger(all: &[LedgerEntry], day: u64) -> Vec<LedgerEntry> {
    let cutoff = day.saturating_sub(DETAIL_DAYS);
    let mut summaries: Vec<LedgerEntry> = Vec::new();
    for row in all.iter().filter(|r| r.day <= cutoff) {
        let month = (row.day - 1) / 30;
        let same = |s: &LedgerEntry| {
            (s.summary.unwrap().first_day - 1) / 30 == month
                && s.category == row.category
                && s.region == row.region
                && (s.amount >= 0) == (row.amount >= 0)
                && s.description == row.description
        };
        match summaries.iter_mut().find(|s| same(s)) {
            Some(s) => {
                s.amount += row.amount;
                s.day = row.day;
                s.balance = row.balance;
                let period = s.summary.as_mut().unwrap();
                period.last_day = row.day;
                period.count += 1;
            }
            None => summaries.push(LedgerEntry {
                summary: Some(LedgerSummary {
                    first_day: row.day,
                    last_day: row.day,
                    count: 1,
                }),
                ..row.clone()
            }),
        }
    }
    summaries.extend(all.iter().filter(|r| r.day > cutoff).cloned());
    summaries
}

#[test]
fn old_entries_merge_into_month_rows_without_changing_any_total() {
    let mut current = Economy::new(7).unwrap();
    let mut legacy = Economy::new_legacy_archive(7).unwrap();
    let mut summarized_mid_month = false;
    while current.day() < 140 {
        business_day(&mut current);
        business_day(&mut legacy);
        let (c, l) = (current.player_view(), legacy.player_view());
        // Funds, today's and this month's totals, orders and loans: equal.
        assert_eq!(
            (c.day, c.funds, c.today_net, c.month, &c.orders, &c.loans),
            (l.day, l.funds, l.today_net, l.month, &l.orders, &l.loans)
        );
        assert_eq!(
            current.market_view_in(2).unwrap(),
            legacy.market_view_in(2).unwrap()
        );
        assert_eq!(c.ledger, expected_ledger(&l.ledger, c.day), "day {}", c.day);
        let summaries = c.ledger.iter().filter(|r| r.summary.is_some()).count();
        match c.day {
            ..=90 => assert_eq!(summaries, 0, "day {}", c.day),
            91 => {
                // Day 1's entries: one row per category/region/direction.
                assert!(c.ledger[..summaries].iter().all(|r| {
                    r.summary
                        == Some(LedgerSummary {
                            first_day: 1,
                            last_day: 1,
                            count: r.summary.unwrap().count,
                        })
                }));
                assert_eq!(c.ledger[summaries].day, 2);
            }
            _ => {}
        }
        // Gross totals are not public: they equal the sums of all rows.
        let sums = |rows: &[LedgerEntry]| {
            rows.iter().fold((0i64, 0i64), |(i, x), r| {
                if r.amount > 0 {
                    (i + r.amount, x)
                } else {
                    (i, x + r.amount)
                }
            })
        };
        assert_eq!(sums(&c.ledger), sums(&l.ledger));
        if c.day == 105 {
            // Month 0 merged through day 15 only (cut mid-month).
            let periods: Vec<_> = c.ledger[..summaries]
                .iter()
                .map(|r| r.summary.unwrap())
                .collect();
            assert!(periods.iter().all(|p| p.last_day <= 15));
            assert_eq!(periods.iter().map(|p| p.last_day).max(), Some(15));
        }
        if c.day == 125 {
            // Month 0 complete; month 1 merged through day 35, after it.
            let periods: Vec<_> = c.ledger[..summaries]
                .iter()
                .map(|r| r.summary.unwrap())
                .collect();
            let split = periods.iter().position(|p| p.first_day > 30).unwrap();
            assert!(periods[..split].iter().all(|p| p.last_day <= 30));
            assert!(
                periods[split..]
                    .iter()
                    .all(|p| p.first_day >= 31 && p.last_day <= 35)
            );
            let daily = &c.ledger[split];
            assert_eq!(
                daily.summary,
                Some(LedgerSummary {
                    first_day: 31,
                    last_day: 35,
                    count: 5
                })
            );
            summarized_mid_month = true;
        }
    }
    assert!(summarized_mid_month);
    // Regions, routes and directions keep their own rows.
    let view = current.player_view();
    let month0: Vec<_> = view
        .ledger
        .iter()
        .filter(|r| r.summary.is_some_and(|s| s.first_day <= 30))
        .collect();
    for region in REGIONS {
        assert_eq!(
            month0
                .iter()
                .filter(|r| r.region == region && r.description == "鹹水")
                .count(),
            1
        );
    }
    assert!(month0.iter().any(|r| r.amount > 0) && month0.iter().any(|r| r.amount < 0));
}

#[test]
fn snapshots_restart_the_log_every_30_days_and_saves_round_trip() {
    let mut e = Economy::new(11).unwrap();
    let mut log_lengths = vec![];
    while e.day() < 100 {
        business_day(&mut e);
        let bytes = save(&e);
        let json: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(json["schema_version"], 3);
        let commands = json["commands"].as_array().unwrap().len();
        log_lengths.push(commands);
        match e.day() {
            ..=30 => assert!(json.get("base").is_none(), "day {}", e.day()),
            31 | 61 | 91 => {
                assert_eq!(json["base"]["day"], e.day());
                assert_eq!(commands, 0, "the log restarts at day {}", e.day());
            }
            _ => assert_eq!(json["base"]["day"], (e.day() - 1) / 30 * 30 + 1),
        }
        // Save → load (replay from the snapshot) → save: the same bytes.
        if e.day() % 7 == 3 || matches!(e.day(), 30 | 31 | 32 | 60 | 61 | 90 | 91) {
            let restored = load(&bytes);
            assert_eq!(restored, e);
            assert_eq!(save(&restored), bytes, "day {}", e.day());
        }
    }
    // The log never holds more than 30 days of commands.
    assert!(log_lengths.iter().max().unwrap() < &(30 * 20));
    // Resuming a loaded archive continues exactly like the original.
    let mut resumed = load(&save(&e));
    for _ in 0..40 {
        business_day(&mut e);
        business_day(&mut resumed);
        assert_eq!(save(&resumed), save(&e));
    }
}

#[test]
fn schema_2_archives_load_as_the_archive_their_history_gives_today() {
    for days in [1, 30, 31, 45, 125, 200] {
        let mut current = Economy::new(5).unwrap();
        let mut legacy = Economy::new_legacy_archive(5).unwrap();
        while current.day() < days {
            business_day(&mut current);
            business_day(&mut legacy);
        }
        assert!(legacy.is_legacy_archive() && !current.is_legacy_archive());
        let a = save(&current);
        let old = save(&legacy);
        let old_json: Value = serde_json::from_slice(&old).unwrap();
        assert_eq!(old_json["schema_version"], 2);
        assert!(old_json["state"]["ledger"].is_array() && old_json.get("base").is_none());
        let migrated = load(&old);
        assert!(!migrated.is_legacy_archive());
        let b = save(&migrated);
        let c = save(&load(&a));
        assert!(a == b && b == c, "{days} days: a, b and c differ");
        assert_eq!(migrated, current);
        // Determinism: the same commands give the same bytes.
        let mut again = Economy::new(5).unwrap();
        while again.day() < days {
            business_day(&mut again);
        }
        assert_eq!(save(&again), a);
    }
}

fn pointer_cases(json: &Value) -> Vec<(String, Value)> {
    let mut cases: Vec<(String, Value)> = vec![
        ("/state/funds".into(), json!(1)),
        ("/state/gross_income".into(), json!(0)),
        ("/state/gross_expenses".into(), json!(1)),
        ("/state/day".into(), json!(400)),
        ("/state/ledger/opening".into(), json!(1)),
        ("/state/ledger/days/0".into(), json!(1)),
        ("/state/ledger/days/1".into(), json!(9999)),
        ("/state/ledger/summaries/0".into(), json!(9999)),
        ("/state/ledger/summaries/2".into(), json!(400)),
        ("/state/ledger/summaries/3".into(), json!(0)),
        ("/state/ledger/summaries/4".into(), json!(1)),
        ("/state/ledger/summaries/5".into(), json!(-1)),
        ("/ledger_keys/0/2".into(), json!(0)),
        ("/ledger_days/0/1".into(), json!(123)),
        ("/ledger_days/0/0".into(), json!(9999)),
        ("/base/day".into(), json!(62)),
        ("/base/funds".into(), json!(1)),
        ("/base/gross_income".into(), json!(1)),
        ("/base/ledger/shared".into(), json!(9999)),
        ("/base/ledger/opening".into(), json!(1)),
        ("/base/ledger/days/1".into(), json!(9999)),
        ("/base/orders/0".into(), json!(1)),
        ("/base/generator/last_processed_day".into(), json!(3)),
        ("/base/same".into(), json!([])),
        ("/state/orders/0/state".into(), json!("declined")),
        ("/state/generator/seed".into(), json!(0)),
    ];
    // The day update books labor itself; a ledger post's text is its own
    // (renaming a post's key rewrites the post and its rows alike, as
    // editing both did in schema 2).
    let labor = json["ledger_keys"]
        .as_array()
        .unwrap()
        .iter()
        .position(|k| k[1] == "人件費")
        .unwrap();
    cases.push((format!("/ledger_keys/{labor}/1"), json!("別の内容")));
    // A run of ledger posts: point it at other rows, shorten it.
    let commands = json["commands"].as_array().unwrap();
    let run = commands.iter().position(Value::is_array).unwrap();
    cases.push((format!("/commands/{run}/0"), json!(0)));
    cases.push((format!("/commands/{run}/1"), json!(1)));
    let other = commands.iter().position(Value::is_object).unwrap();
    cases.push((format!("/commands/{other}/equipment_count"), json!(7)));
    cases
}

#[test]
fn corrupted_schema_3_archives_are_rejected() {
    let mut e = Economy::new(3).unwrap();
    while e.day() < 128 {
        business_day(&mut e);
    }
    // Some posts after today's day update, so the log has a run of posts.
    business_day(&mut e);
    e.expense_in(
        LedgerCategory::Transport,
        3,
        "輸送",
        LedgerRegion::route(2, 3),
    )
    .unwrap();
    let original: Value = serde_json::from_slice(&save(&e)).unwrap();
    assert!(original["base"]["ledger"]["shared"].as_u64().unwrap() > 0);
    for (pointer, value) in pointer_cases(&original) {
        let mut corrupt = original.clone();
        let slot = corrupt
            .pointer_mut(&pointer)
            .unwrap_or_else(|| panic!("missing {pointer}"));
        assert_ne!(*slot, value, "{pointer} already holds the corruption");
        *slot = value;
        assert!(
            serde_json::from_value::<Economy>(corrupt).is_err(),
            "accepted corruption at {pointer}"
        );
    }
    // Unknown fields, a missing snapshot, a post written as an object.
    for edit in 0..5 {
        let mut corrupt = original.clone();
        match edit {
            0 => corrupt["base"]["hidden_extra"] = json!(1),
            1 => corrupt["state"]["ledger"]["hidden_extra"] = json!(1),
            2 => {
                corrupt.as_object_mut().unwrap().remove("base");
            }
            3 => corrupt["commands"].as_array_mut().unwrap().push(json!({
                "action": "post", "category": "transport", "amount": 1,
                "description": "輸送", "income": false
            })),
            _ => corrupt["ledger_keys"][0] = json!(["transport", "輸送", 1, 1]),
        }
        assert!(
            serde_json::from_value::<Economy>(corrupt).is_err(),
            "edit {edit}"
        );
    }
    assert!(serde_json::from_value::<Economy>(original).is_ok());
}

#[test]
fn the_legacy_archive_writes_rows_and_post_objects() {
    let mut legacy = Economy::new_legacy_archive(9).unwrap();
    while legacy.day() < 40 {
        business_day(&mut legacy);
    }
    let json: Value = serde_json::from_slice(&save(&legacy)).unwrap();
    assert_eq!(json["schema_version"], 2);
    assert!(json.get("ledger_keys").is_none() && json.get("base").is_none());
    assert_eq!(json["state"]["ledger"][0]["description"], "小口");
    let posts = json["commands"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| c["action"] == "post")
        .count();
    assert!(posts > 39 * 10);
    // A schema 2 archive with schema 3 parts is refused.
    let mut mixed = json.clone();
    mixed["ledger_keys"] = json!([]);
    assert!(serde_json::from_value::<Economy>(mixed).is_err());
    let mut mixed = json;
    mixed["commands"]
        .as_array_mut()
        .unwrap()
        .push(json!([0, 1]));
    assert!(serde_json::from_value::<Economy>(mixed).is_err());
}

#[test]
fn a_month_longer_than_the_detail_window_is_refused() {
    let mut config = chemifacta_economy::EconomyConfig::bundled().unwrap();
    config.days_per_month = 91;
    assert!(
        Economy::with_config(
            1,
            config,
            chemifacta_economy::OrderDefinition::bundled().unwrap()
        )
        .is_err()
    );
}

/// Every order session of a schema 3 archive (the state's and the
/// snapshot's written orders).
fn sessions(json: &mut Value) -> Vec<&mut serde_json::Map<String, Value>> {
    let mut out = Vec::new();
    let Value::Object(root) = json else { panic!() };
    let mut state_orders = None;
    let mut base_orders = None;
    for (key, value) in root.iter_mut() {
        match key.as_str() {
            "state" => state_orders = value.get_mut("orders"),
            "base" => base_orders = value.get_mut("orders"),
            _ => {}
        }
    }
    for orders in [state_orders, base_orders].into_iter().flatten() {
        for order in orders.as_array_mut().unwrap() {
            if let Some(session) = order.get_mut("session") {
                out.push(session.as_object_mut().unwrap());
            }
        }
    }
    out
}

/// W4.1: a session's inspection definition is left out of the archive when
/// it is the one regenerated from the order; the archive written with every
/// definition (W4) loads to the same economy and re-saves in the short form.
#[test]
fn order_sessions_omit_regenerable_definitions_and_both_forms_load_alike() {
    for days in [10, 75] {
        let mut current = Economy::new(11).unwrap();
        let mut legacy = Economy::new_legacy_archive(11).unwrap();
        for e in [&mut current, &mut legacy] {
            let id = e.player_view().orders[0].id.clone();
            e.accept_order(&id).unwrap();
            // A short lot: the inspection is recorded and draws from the RNG.
            let _ = e.submit_order(&id, &lot("NaCl", 1.0));
        }
        while current.day() < days {
            business_day(&mut current);
            business_day(&mut legacy);
        }
        let short = save(&current);
        let mut json: Value = serde_json::from_slice(&short).unwrap();
        assert_eq!(json.get("base").is_some(), days > 30);
        let written = sessions(&mut json);
        assert!(
            written.len() >= 2,
            "{days} days: {} sessions",
            written.len()
        );
        assert!(written.iter().all(|s| !s.contains_key("definition")));
        assert!(
            written
                .iter()
                .any(|s| !s["submissions"].as_array().unwrap().is_empty()),
            "an inspected session"
        );
        // The same history's definitions, as every archive wrote them before.
        let old: Value = serde_json::from_slice(&save(&legacy)).unwrap();
        let definitions: std::collections::BTreeMap<String, Value> = old["state"]["orders"]
            .as_array()
            .unwrap()
            .iter()
            .map(|o| {
                (
                    o["definition"]["id"].as_str().unwrap().to_owned(),
                    o["session"]["definition"].clone(),
                )
            })
            .collect();
        let mut full = json.clone();
        let ids: Vec<String> = ["state", "base"]
            .iter()
            .filter_map(|k| json[k]["orders"].as_array())
            .flatten()
            .filter(|o| o.is_object())
            .map(|o| o["definition"]["id"].as_str().unwrap().to_owned())
            .collect();
        let mut full_sessions = sessions(&mut full);
        assert_eq!(full_sessions.len(), ids.len());
        for (session, id) in full_sessions.iter_mut().zip(&ids) {
            let definition = definitions[id].clone();
            assert!(definition.is_object(), "{id}");
            session.insert("definition".into(), definition);
        }
        let full = serde_json::to_vec(&full).unwrap();
        assert!(full.len() > short.len() + 2_000 * ids.len());
        let from_short = load(&short);
        let from_full = load(&full);
        assert_eq!(from_short, current);
        assert_eq!(from_full, current);
        assert_eq!(save(&from_full), short);
        assert_eq!(save(&from_short), short);
        // A changed order is not hidden by the regenerated definition: the
        // replay from the start gives the original. (Past a snapshot the
        // snapshot shares the settled order by index, and the snapshot's
        // own history is not in the archive: W4.md, 残課題.)
        if days <= 30 {
            let mut changed = json.clone();
            changed["state"]["orders"][0]["definition"]["minimum_mass_fraction"] = json!(0.5);
            assert!(serde_json::from_value::<Economy>(changed).is_err());
        }
    }
    // Schema 2 always holds the definitions.
    let mut legacy = Economy::new_legacy_archive(11).unwrap();
    business_day(&mut legacy);
    let mut old: Value = serde_json::from_slice(&save(&legacy)).unwrap();
    assert!(serde_json::from_value::<Economy>(old.clone()).is_ok());
    old["state"]["orders"][0]["session"]
        .as_object_mut()
        .unwrap()
        .remove("definition");
    assert!(serde_json::from_value::<Economy>(old).is_err());
}
