use chemifacta_challenge::{AssayModel, ChallengeDefinition, ChallengeSession, RewardSchedule};
use chemifacta_core::{element::ElementTable, formula::Formula};
use chemifacta_economy::*;
use chemifacta_lab::{ChemicalAmount, Phase, Vessel, VesselSpec};
use chemifacta_process::{Dimensions, ProcessModel, Scale};
use serde_json::{Value, json};

fn economy() -> Economy {
    Economy::new(42).unwrap()
}

fn sample(parts: &[(&str, f64)]) -> Vessel {
    let elements = ElementTable::builtin().unwrap();
    let mut vessel = Vessel::empty(VesselSpec::beaker(1.0));
    vessel.inventory = parts
        .iter()
        .map(|(formula, kg)| ChemicalAmount {
            formula: (*formula).into(),
            phase: Phase::Solid,
            mol: kg
                / Formula::parse(formula, &elements)
                    .unwrap()
                    .molar_mass(&elements)
                    .unwrap()
                    .0,
        })
        .collect();
    vessel
}

fn snapshot(economy: &Economy) -> Value {
    serde_json::to_value(economy).unwrap()
}

fn order(economy: &Economy, id: &str) -> OrderView {
    economy
        .player_view()
        .orders
        .into_iter()
        .find(|o| o.id == id)
        .unwrap()
}

#[test]
fn starts_freely_on_day_one_with_exact_initial_requests() {
    let e = economy();
    let view = e.player_view();
    assert_eq!((view.day, view.funds, view.today_net), (1, 180000, 0));
    assert!(view.ledger.is_empty());
    assert_eq!(view.orders.len(), 2);
    let salt = order(&e, SALT_ORDER_ID);
    assert_eq!(salt.title, "苦みのない塩");
    assert_eq!(salt.client, "交易都市の塩商組合");
    assert_eq!(
        salt.request,
        "湖の鹹水を煮詰めた塩は、苦くて湿気を吸いやすい。苦みの少ない、さらさらした塩を作れないだろうか。作り方は問わない。乾いた結晶で納めてほしい。"
    );
    assert_eq!(
        (
            salt.minimum_mass_fraction,
            salt.minimum_mass_kg,
            salt.deadline_days,
            salt.reward
        ),
        (0.97, 0.05, 60, 30000)
    );
    let soda = order(&e, SODA_ORDER_ID);
    assert_eq!(soda.title, "ガラス用のソーダ灰");
    assert_eq!(soda.client, "交易都市のガラス工房組合");
    assert_eq!(
        soda.request,
        "ガラスを溶かすには、灰からとる炭酸ソーダが欠かせない。だが草木の灰では量も質も安定しない。まとまった量の、質のそろったソーダ灰がほしい。"
    );
    assert_eq!(
        (
            soda.minimum_mass_fraction,
            soda.minimum_mass_kg,
            soda.deadline_days,
            soda.reward
        ),
        (0.95, 200.0, 180, 74148)
    );
    for order in view.orders {
        assert_eq!(order.state, OrderState::Offered);
        assert_eq!(
            (order.accepted_day, order.deadline_day, order.remaining_days),
            (None, None, None)
        );
    }
}

#[test]
fn every_receipt_and_payment_has_category_date_balance_and_correct_totals() {
    let mut e = economy();
    e.credit(LedgerCategory::Sale, 350, "NaCl").unwrap();
    e.expense(LedgerCategory::Construction, 100, "設備")
        .unwrap();
    e.charge_operating("fuel", 10.0).unwrap();
    e.charge_reagent("NaCl", 2.0).unwrap();
    e.charge_survey().unwrap();
    let view = e.player_view();
    let config = EconomyConfig::bundled().unwrap();
    let fuel = (10.0
        * config
            .operating_prices
            .iter()
            .find(|p| p.item == "fuel")
            .unwrap()
            .silver_per_kg)
        .ceil() as u64;
    let reagent = (2.0
        * config
            .reagent_prices
            .iter()
            .find(|p| p.formula == "NaCl")
            .unwrap()
            .silver_per_mol)
        .ceil() as u64;
    let expenses = 100 + fuel + reagent + config.survey_fee;
    let net = 350 - expenses as i64;
    assert_eq!(
        view.month,
        LedgerTotals {
            income: 350,
            expenses,
            net
        }
    );
    assert_eq!(view.today_net, net);
    assert_eq!(view.funds, (config.starting_funds as i64 + net) as u64);
    assert_eq!(
        view.ledger.iter().map(|e| e.amount).collect::<Vec<_>>(),
        vec![
            350,
            -100,
            -(fuel as i64),
            -(reagent as i64),
            -(config.survey_fee as i64)
        ]
    );
    assert_eq!(view.ledger.last().unwrap().balance, view.funds);
    assert!(view.ledger.iter().all(|e| e.day == 1));
    let day = e.advance_day(2).unwrap();
    assert!(day.labor_paid);
    assert_eq!(
        (day.day, day.labor_cost, day.total_funds),
        (2, 200, (config.starting_funds as i64 + net - 200) as u64)
    );
    assert_eq!(e.player_view().today_net, -200);
    assert_eq!(e.player_view().month.net, net - 200);
    e.validate().unwrap();
}

#[test]
fn month_rollover_excludes_previous_month_without_losing_ledger() {
    let mut e = economy();
    e.credit(LedgerCategory::Sale, 30, "販売").unwrap();
    for _ in 1..30 {
        e.advance_day(0).unwrap();
    }
    assert_eq!(e.player_view().day, 30);
    assert_eq!(e.player_view().month.income, 30);
    e.advance_day(0).unwrap();
    assert_eq!(e.player_view().month, LedgerTotals::default());
    assert_eq!(e.player_view().ledger.len(), 1);
    e.expense(LedgerCategory::Survey, 10, "調査").unwrap();
    assert_eq!(e.player_view().month.net, -10);
}

#[test]
fn insufficient_funds_and_wrong_categories_reject_atomically() {
    let mut e = economy();
    let before = snapshot(&e);
    assert!(matches!(
        e.expense(LedgerCategory::Construction, 11800001, "設備"),
        Err(EconomyError::InsufficientFunds {
            required: 11800001,
            available: 180000
        })
    ));
    assert!(e.expense(LedgerCategory::Sale, 1, "不正").is_err());
    assert!(e.credit(LedgerCategory::Survey, 1, "不正").is_err());
    assert!(e.expense(LedgerCategory::Reagent, 0, "ゼロ").is_err());
    assert!(e.credit(LedgerCategory::Sale, MAX_MONEY, "過大").is_err());
    assert!(e.credit(LedgerCategory::Sale, 1, " ").is_err());
    assert_eq!(snapshot(&e), before);
    e.expense(LedgerCategory::Construction, 180000, "設備")
        .unwrap();
    assert_eq!(e.player_view().funds, 0);
    assert!(e.charge_survey().is_err());
    assert_eq!(e.player_view().funds, 0);
}

#[test]
fn failed_posts_roll_back_without_copying_the_archive() {
    // W1.1: ledger posts undo only what they touch. Every rejection after
    // earlier entries, gross totals and an in-transit sale must leave the whole
    // archive (state and replay log) unchanged and replayable.
    let mut e = economy();
    e.credit(LedgerCategory::Sale, 500, "販売").unwrap();
    e.expense_in(
        LedgerCategory::Transport,
        70,
        "輸送",
        LedgerRegion::route(2, 3),
    )
    .unwrap();
    e.sell_to_market_with_transport_days("NaCl", &sample(&[("NaCl", 10.0)]), 3)
        .unwrap();
    e.advance_day(1).unwrap();
    let before = snapshot(&e);
    let funds = e.funds();
    assert!(matches!(
        e.expense(LedgerCategory::Construction, funds + 1, "設備"),
        Err(EconomyError::InsufficientFunds { .. })
    ));
    assert!(e.expense(LedgerCategory::Sale, 1, "不正").is_err());
    assert!(e.expense(LedgerCategory::Repayment, 1, "返済").is_err());
    assert!(e.credit(LedgerCategory::Loan, 1, "借入").is_err());
    assert!(
        e.expense_in(LedgerCategory::Survey, 1, "調査", LedgerRegion::region(0))
            .is_err()
    );
    assert!(
        e.expense_in(
            LedgerCategory::Transport,
            1,
            "輸送",
            LedgerRegion::route(2, 2)
        )
        .is_err()
    );
    // Capacity reserved for the in-transit sale cannot be credited away.
    assert!(
        e.credit(LedgerCategory::Sale, MAX_MONEY - funds, "過大")
            .is_err()
    );
    assert!(e.expense(LedgerCategory::Reagent, 0, "ゼロ").is_err());
    assert!(e.credit(LedgerCategory::Sale, 1, " ").is_err());
    assert_eq!(snapshot(&e), before);
    e.validate().unwrap();
    let entry = e.expense(LedgerCategory::Reagent, 9, "試薬").unwrap();
    assert_eq!(entry.balance, funds - 9);
    let reloaded: Economy = serde_json::from_slice(&serde_json::to_vec(&e).unwrap()).unwrap();
    assert_eq!(reloaded, e);
}

#[test]
fn unpaid_labor_does_not_create_debt_or_freeze_dates_and_expiration() {
    let mut e = economy();
    e.accept_order(SALT_ORDER_ID).unwrap();
    e.expense(LedgerCategory::Construction, 180000, "設備")
        .unwrap();
    for _ in 0..61 {
        let day = e.advance_day(1).unwrap();
        assert!(!day.labor_paid);
        assert_eq!((day.labor_cost, day.total_funds), (100, 0));
    }
    assert_eq!(e.player_view().day, 62);
    assert_eq!(order(&e, SALT_ORDER_ID).state, OrderState::Expired);
    assert_eq!(e.player_view().ledger.len(), 1);
    e.credit(LedgerCategory::Sale, 108, "販売").unwrap();
    assert!(e.advance_day(1).unwrap().labor_paid);
    assert_eq!(e.player_view().funds, 8);
}

#[test]
fn construction_cost_calibrates_existing_m7_power_law_from_economic_data() {
    let mut e = economy();
    let model = ProcessModel::builtin().unwrap();
    for scale in [Scale::Lab, Scale::Pilot, Scale::Industry] {
        let dimensions = Dimensions::preset(scale);
        assert_eq!(
            e.construction_quote(&dimensions, &model).unwrap(),
            chemifacta_industry::capital::CapitalSettings::bundled()
                .unwrap()
                .cost(dimensions.equipment_cost(&model).unwrap())
                .unwrap()
                .ceil() as u64
        );
    }
    let dimensions = Dimensions::preset(Scale::Lab);
    let cost = e.construction_quote(&dimensions, &model).unwrap();
    let entry = e
        .charge_construction(&dimensions, &model, "実験装置")
        .unwrap();
    assert_eq!(entry.amount, -(cost as i64));
    assert_eq!(e.player_view().funds, 180000 - cost);
    let invalid = Dimensions {
        diameter_m: -1.0,
        ..dimensions
    };
    let before = snapshot(&e);
    assert!(e.charge_construction(&invalid, &model, "不正").is_err());
    assert_eq!(snapshot(&e), before);
}

#[test]
fn provisional_purchase_prices_validate_quantities_and_known_identities() {
    let mut e = economy();
    assert_eq!(e.charge_reagent("ClNa", 2.2).unwrap().amount, -3);
    assert_eq!(e.charge_reagent("BaCl2", 1.0).unwrap().amount, -50);
    assert_eq!(e.charge_reagent("AgNO3", 1.0).unwrap().amount, -200);
    assert_eq!(e.charge_operating("brine", 0.01).unwrap().amount, -1);
    assert_eq!(e.charge_operating("water", 1000.0).unwrap().amount, -1);
    let before = snapshot(&e);
    for quantity in [-1.0, 0.0, f64::NAN, f64::INFINITY, f64::MAX] {
        assert!(e.charge_reagent("NaCl", quantity).is_err());
        assert!(e.charge_operating("fuel", quantity).is_err());
    }
    assert!(matches!(
        e.charge_reagent("KCl", 1.0),
        Err(EconomyError::UnknownPrice(_))
    ));
    assert!(e.charge_operating("unknown", 1.0).is_err());
    assert_eq!(snapshot(&e), before);
}

#[test]
fn offers_do_not_expire_before_acceptance_and_deadline_is_inclusive() {
    let mut e = economy();
    for _ in 0..80 {
        e.advance_day(0).unwrap();
    }
    let salt = order(&e, SALT_ORDER_ID);
    assert_eq!((salt.state, salt.deadline_day), (OrderState::Offered, None));
    let accepted = e.accept_order(SALT_ORDER_ID).unwrap();
    assert_eq!(
        (
            accepted.accepted_day,
            accepted.deadline_day,
            accepted.remaining_days
        ),
        (Some(81), Some(141), Some(60))
    );
    for _ in 0..60 {
        e.advance_day(0).unwrap();
    }
    assert_eq!(order(&e, SALT_ORDER_ID).remaining_days, Some(0));
    assert!(
        e.submit_order(SALT_ORDER_ID, &sample(&[("NaCl", 0.06)]))
            .unwrap()
            .inspection
            .passed
    );
    assert_eq!(order(&e, SALT_ORDER_ID).state, OrderState::Delivered);
}

#[test]
fn expiration_after_deadline_is_terminal_and_has_no_penalty() {
    let mut e = economy();
    e.accept_order(SALT_ORDER_ID).unwrap();
    let mut expired = vec![];
    for _ in 0..61 {
        expired.extend(e.advance_day(0).unwrap().expired_orders);
    }
    assert_eq!(expired, vec![SALT_ORDER_ID]);
    assert_eq!(e.player_view().funds, 180000);
    assert!(e.player_view().ledger.is_empty());
    let before = snapshot(&e);
    assert!(
        e.submit_order(SALT_ORDER_ID, &sample(&[("NaCl", 0.06)]))
            .is_err()
    );
    assert!(e.accept_order(SALT_ORDER_ID).is_err());
    assert!(e.decline_order(SALT_ORDER_ID).is_err());
    assert_eq!(snapshot(&e), before);
}

#[test]
fn offered_accepted_and_declined_transitions_reject_invalid_actions() {
    let mut e = economy();
    assert!(
        e.submit_order(SALT_ORDER_ID, &sample(&[("NaCl", 0.06)]))
            .is_err()
    );
    assert!(matches!(
        e.accept_order("unknown"),
        Err(EconomyError::UnknownOrder(_))
    ));
    assert!(e.decline_order("unknown").is_err());
    assert_eq!(
        e.decline_order(SODA_ORDER_ID).unwrap().state,
        OrderState::Declined
    );
    assert!(e.accept_order(SODA_ORDER_ID).is_err());
    assert!(e.decline_order(SODA_ORDER_ID).is_err());
    e.accept_order(SALT_ORDER_ID).unwrap();
    assert!(e.accept_order(SALT_ORDER_ID).is_err());
    assert!(e.decline_order(SALT_ORDER_ID).is_err());
    assert_eq!(e.player_view().funds, 180000);
}

#[test]
fn failed_inspection_can_retry_without_consumption_and_pass_rewards_exactly_once() {
    let mut e = economy();
    e.accept_order(SALT_ORDER_ID).unwrap();
    let bad = sample(&[("NaCl", 0.001)]);
    let failed = e.submit_order(SALT_ORDER_ID, &bad).unwrap();
    assert!(!failed.inspection.passed);
    assert!(!failed.consume_submission);
    assert_eq!(failed.credited_funds, 0);
    assert_eq!(order(&e, SALT_ORDER_ID).state, OrderState::Accepted);
    let good = sample(&[("NaCl", 0.06)]);
    let original = good.clone();
    let passed = e.submit_order(SALT_ORDER_ID, &good).unwrap();
    assert!(passed.inspection.passed && passed.consume_submission);
    assert_eq!((passed.credited_funds, passed.total_funds), (30000, 210000));
    // The existing inspection does not credit money itself.
    assert_eq!(passed.inspection.reward.credited_funds, 0);
    assert_eq!(good, original); // Caller must consume exactly this lot.
    let before = snapshot(&e);
    assert!(e.submit_order(SALT_ORDER_ID, &good).is_err());
    assert_eq!(snapshot(&e), before);
    assert_eq!(e.player_view().ledger.len(), 1);
}

#[test]
fn nacl_inspection_matches_unchanged_m6_salt_convention() {
    let mut e = economy();
    let definition = OrderDefinition::bundled().unwrap().remove(0);
    let mut d = ChallengeDefinition::builtin_salt_lake().unwrap();
    d.conditions.minimum_mass_kg = definition.minimum_mass_kg;
    d.conditions.minimum_nacl_mass_fraction = definition.minimum_mass_fraction;
    d.rewards = RewardSchedule {
        accepted: 0,
        candidate: 0,
        verified: 0,
        reproducible: 0,
    };
    let mut existing = ChallengeSession::new(d, 42).unwrap();
    let material = sample(&[("NaCl", 0.06), ("MgCl2", 0.002), ("SiO2", 0.001)]);
    e.accept_order(SALT_ORDER_ID).unwrap();
    let result = e.submit_order(SALT_ORDER_ID, &material).unwrap();
    assert_eq!(result.inspection, existing.submit(&material).unwrap());
    assert!(!result.inspection.quality_findings.is_empty());
    assert!(!result.inspection.passed);
}

#[test]
fn soda_uses_existing_direct_solid_assay_and_large_delivery_rewards_once() {
    let mut e = economy();
    e.accept_order(SODA_ORDER_ID).unwrap();
    let wrong = e
        .submit_order(SODA_ORDER_ID, &sample(&[("NaCl", 201.0)]))
        .unwrap();
    assert!(!wrong.inspection.passed && !wrong.consume_submission);
    let passed = e
        .submit_order(SODA_ORDER_ID, &sample(&[("Na2CO3", 201.0)]))
        .unwrap();
    assert!(passed.inspection.passed);
    assert_eq!(passed.inspection.component, "Na2CO3");
    assert!(passed.inspection.nacl_mass_fraction.value >= 0.95);
    assert_eq!((passed.credited_funds, passed.total_funds), (74148, 254148));
    assert!(
        e.submit_order(SODA_ORDER_ID, &sample(&[("Na2CO3", 201.0)]))
            .is_err()
    );
    // The archive leaves out a definition regenerated from the order (W4.1);
    // the schema 2 form of the same order writes it.
    let backend = snapshot(&e);
    assert!(
        backend["state"]["orders"][1]["session"]
            .get("definition")
            .is_none()
    );
    let mut legacy = Economy::new_legacy_archive(42).unwrap();
    legacy.accept_order(SODA_ORDER_ID).unwrap();
    legacy
        .submit_order(SODA_ORDER_ID, &sample(&[("Na2CO3", 201.0)]))
        .unwrap();
    assert_eq!(
        snapshot(&legacy)["state"]["orders"][1]["session"]["definition"]["inspection"]["assay"]["mode"],
        "direct_solid"
    );
    let d = ChallengeDefinition::builtin_salt_lake().unwrap();
    assert!(matches!(d.inspection.assay, AssayModel::SaltConvention(_)));
}

#[test]
fn invalid_submissions_do_not_spend_rng_or_append_history() {
    let mut e = economy();
    e.accept_order(SALT_ORDER_ID).unwrap();
    let before = snapshot(&e);
    let mut wet = sample(&[("H2O", 0.1), ("NaCl", 0.06)]);
    for phase in [Phase::Solid, Phase::Liquid, Phase::Aqueous, Phase::Gas] {
        wet.inventory[0].phase = phase;
        assert!(e.submit_order(SALT_ORDER_ID, &wet).is_err());
    }
    for mol in [-1.0, f64::NAN, f64::INFINITY] {
        let mut bad = sample(&[("NaCl", 0.06)]);
        bad.inventory[0].mol = mol;
        assert!(e.submit_order(SALT_ORDER_ID, &bad).is_err());
    }
    assert!(e.submit_order(SALT_ORDER_ID, &sample(&[])).is_err());
    assert_eq!(snapshot(&e), before);
}

#[test]
fn market_quote_uses_measured_dry_mass_and_quality_and_is_read_only() {
    let e = economy();
    let before = snapshot(&e);
    let material = sample(&[("NaCl", 10.0)]);
    let quote = e.market_quote("NaCl", &material).unwrap();
    assert_eq!(quote, e.market_quote("NaCl", &material).unwrap());
    assert_eq!(quote.base_price_per_kg, 3.76);
    assert_eq!(
        quote.quality_coefficient,
        quote.purity.value.clamp(0.0, 1.0)
    );
    assert_eq!(
        quote.amount,
        (quote.mass_kg.value
            * quote.base_price_per_kg
            * quote.quality_coefficient
            * quote.demand_price_coefficient)
            .floor() as u64
    );
    let impure = e
        .market_quote("NaCl", &sample(&[("NaCl", 5.0), ("KCl", 5.0)]))
        .unwrap();
    assert!(impure.amount < quote.amount);
    assert!(e.market_quote("KCl", &material).is_err());
    assert!(e.market_quote("NaCl", &sample(&[("H2O", 1.0)])).is_err());
    assert_eq!(snapshot(&e), before);
}

#[test]
fn market_sale_consumes_at_dispatch_and_pays_once_after_transport() {
    let mut e = economy();
    let material = sample(&[("NaCl", 10.0)]);
    let original = material.clone();
    let sale = e
        .sell_to_market_with_transport_days("NaCl", &material, 3)
        .unwrap();
    assert!(sale.consume_submission);
    assert_eq!(
        (sale.credited_funds, sale.total_funds, sale.settlement_day),
        (0, 180000, 4)
    );
    assert_eq!(sale.quote.transport_days, 3);
    assert_eq!(material, original);
    for _ in 0..2 {
        assert_eq!(e.advance_day(0).unwrap().total_funds, 180000);
    }
    let bytes = serde_json::to_vec(&e).unwrap();
    let mut restored: Economy = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(
        restored.advance_day(0).unwrap().total_funds,
        180000 + sale.quote.amount
    );
    restored.advance_day(0).unwrap();
    assert_eq!(restored.player_view().ledger.len(), 1);
    assert_eq!(restored.player_view().ledger[0].day, 4);
    restored.validate().unwrap();
}

#[test]
fn immediate_market_sale_and_invalid_transport_or_zero_quote_are_atomic() {
    let mut e = economy();
    let sale = e
        .sell_to_market_with_transport_days("Na2CO3", &sample(&[("Na2CO3", 1.0)]), 0)
        .unwrap();
    assert_eq!(sale.credited_funds, sale.quote.amount);
    assert_eq!(sale.total_funds, 180000 + sale.quote.amount);
    assert_eq!(sale.settlement_day, 1);
    let before = snapshot(&e);
    assert!(
        e.sell_to_market_with_transport_days("NaCl", &sample(&[("NaCl", 10.0)]), u64::MAX)
            .is_err()
    );
    assert!(
        e.sell_to_market("NaCl", &sample(&[("NaCl", 0.000001)]))
            .is_err()
    );
    assert_eq!(snapshot(&e), before);
}

#[test]
fn transit_receipts_reserve_headroom_and_overflow_does_not_block_future_arrival() {
    let mut e = economy();
    let sale = e
        .sell_to_market("NaCl", &sample(&[("NaCl", 10.0)]))
        .unwrap();
    let before = snapshot(&e);
    assert!(
        e.credit(LedgerCategory::Sale, MAX_MONEY - 180000, "過大")
            .is_err()
    );
    assert_eq!(snapshot(&e), before);
    e.credit(
        LedgerCategory::Sale,
        MAX_MONEY - 180000 - sale.quote.amount,
        "上限直前",
    )
    .unwrap();
    assert_eq!(e.advance_day(0).unwrap().total_funds, MAX_MONEY);
    assert!(e.credit(LedgerCategory::Sale, 1, "過大").is_err());
    let before = snapshot(&e);
    assert!(e.advance_day(u64::MAX).is_err());
    assert_eq!(snapshot(&e), before);
}

#[test]
fn public_dtos_never_expose_hidden_inventory_components_or_rng() {
    let mut e = economy();
    e.accept_order(SALT_ORDER_ID).unwrap();
    let result = e
        .submit_order(SALT_ORDER_ID, &sample(&[("NaCl", 0.1), ("MgCl2", 0.01)]))
        .unwrap();
    let quote = e
        .market_quote("NaCl", &sample(&[("NaCl", 1.0), ("MgCl2", 0.01)]))
        .unwrap();
    let public = serde_json::to_string(&(e.player_view(), result, quote)).unwrap();
    for hidden in [
        "inventory",
        "submissions",
        "components",
        "analyte",
        "MgCl2",
        "rng_state",
        "seed",
        "commands",
        "generator",
        "calcium",
        "magnesium",
    ] {
        assert!(!public.contains(hidden), "leaked {hidden}");
    }
    assert!(serde_json::to_string(&e).unwrap().contains("MgCl2"));
}

#[test]
fn deterministic_history_save_restore_and_permuted_inventory_have_equal_public_results() {
    let mut a = economy();
    let mut b = economy();
    let material = sample(&[("NaCl", 0.1), ("MgCl2", 0.01)]);
    for e in [&mut a, &mut b] {
        e.charge_survey().unwrap();
        e.accept_order(SALT_ORDER_ID).unwrap();
        e.submit_order(SALT_ORDER_ID, &material).unwrap();
        e.advance_day(2).unwrap();
        e.sell_to_market("NaCl", &sample(&[("NaCl", 10.0)]))
            .unwrap();
    }
    assert_eq!(snapshot(&a), snapshot(&b));
    let bytes = serde_json::to_vec(&a).unwrap();
    let mut restored: Economy = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(serde_json::to_vec(&restored).unwrap(), bytes);
    assert_eq!(restored.advance_day(1).unwrap(), a.advance_day(1).unwrap());
    assert_eq!(restored.player_view(), a.player_view());
    let mut permuted = material;
    permuted.inventory.reverse();
    assert_eq!(
        a.market_quote("NaCl", &permuted).unwrap(),
        a.market_quote("NaCl", &vessel_reverse(&permuted)).unwrap()
    );
}

fn vessel_reverse(vessel: &Vessel) -> Vessel {
    let mut reversed = vessel.clone();
    reversed.inventory.reverse();
    reversed
}

#[test]
fn save_validation_rejects_corrupted_balances_ledger_dates_states_rng_and_receipts() {
    // W4: every pointer addresses the schema 2 archive (ledger rows as
    // objects); the schema 3 archive has every one but the ledger rows,
    // whose columns tests/all/w4_economy.rs corrupts.
    for legacy in [true, false] {
        let mut e = if legacy {
            Economy::new_legacy_archive(42).unwrap()
        } else {
            economy()
        };
        e.accept_order(SALT_ORDER_ID).unwrap();
        e.submit_order(SALT_ORDER_ID, &sample(&[("NaCl", 0.06)]))
            .unwrap();
        e.sell_to_market("NaCl", &sample(&[("NaCl", 10.0)]))
            .unwrap();
        corruptions_are_rejected(snapshot(&e), legacy);
    }
}

fn corruptions_are_rejected(original: Value, legacy: bool) {
    for (pointer, value) in [
        ("/schema_version", json!(1)),
        ("/state/funds", json!(0)),
        ("/state/funds", json!(-1)),
        ("/state/day", json!(20)),
        ("/state/gross_income", json!(0)),
        ("/state/ledger/0/amount", json!(1201)),
        ("/state/ledger/0/day", json!(2)),
        ("/state/ledger/0/balance", json!(100)),
        ("/state/orders/0/state", json!("accepted")),
        ("/state/orders/0/deadline_day", json!(1000)),
        ("/state/orders/0/session/rng_state", json!(0)),
        (
            "/state/orders/0/session/submissions/0/report/passed",
            json!(false),
        ),
        ("/state/pending_sales/0/amount", json!(100000)),
        ("/state/pending_sales/0/arrival_day", json!(5)),
        ("/state/generator/seed", json!(0)),
        ("/commands/0/id", json!("unknown")),
        ("/commands/2/transport_days", json!(5)),
        ("/config/days_per_month", json!(0)),
    ] {
        let mut corrupt = original.clone();
        if !legacy && pointer.starts_with("/state/ledger/") {
            assert!(corrupt.pointer(pointer).is_none());
            continue;
        }
        *corrupt.pointer_mut(pointer).unwrap() = value;
        assert!(
            serde_json::from_value::<Economy>(corrupt).is_err(),
            "accepted corruption at {pointer}"
        );
    }
    let mut unknown = original;
    unknown["state"]["hidden_extra"] = json!(1);
    assert!(serde_json::from_value::<Economy>(unknown).is_err());
}

#[test]
fn config_rejects_invalid_prices_formulas_duplicates_schemas_and_conditions() {
    let base = EconomyConfig::bundled().unwrap();
    for index in 0..8 {
        let mut config = base.clone();
        match index {
            0 => config.market_prices[0].silver_per_kg = f64::NAN,
            1 => config.market_prices[0].silver_per_kg = -1.0,
            2 => config.market_prices.push(config.market_prices[0].clone()),
            3 => config.reagent_prices[0].formula = "Invalid".into(),
            4 => config.reagent_prices.push(ReagentPrice {
                formula: "ClNa".into(),
                silver_per_mol: 1.0,
            }),
            5 => config.schema_version = 1,
            6 => config.starting_funds = u64::MAX,
            _ => config
                .operating_prices
                .push(config.operating_prices[0].clone()),
        }
        assert!(Economy::with_config(1, config, OrderDefinition::bundled().unwrap()).is_err());
    }
    for index in 0..6 {
        let mut orders = OrderDefinition::bundled().unwrap();
        match index {
            0 => orders[0].minimum_mass_fraction = 1.01,
            1 => orders[0].minimum_mass_kg = 0.0,
            2 => orders[0].deadline_days = 0,
            3 => orders[0].reward = u64::MAX,
            4 => orders[0].component = "Na+".into(),
            _ => orders.push(orders[0].clone()),
        }
        assert!(Economy::with_config(1, base.clone(), orders).is_err());
    }
}

#[test]
fn generator_preserves_initial_requests_and_caps_the_board() {
    let mut e = economy();
    for _ in 0..200 {
        e.advance_day(0).unwrap();
    }
    assert_eq!(e.player_view().orders.len(), 6);
    assert_eq!(e.player_view().orders[0].title, "苦みのない塩");
    assert_eq!(e.player_view().orders[1].title, "ガラス用のソーダ灰");
    let state = snapshot(&e);
    assert_eq!(state["state"]["generator"]["seed"], 42);
    assert_eq!(state["state"]["generator"]["last_processed_day"], 201);
    e.validate().unwrap();
}

#[test]
fn population_controls_each_daily_demand_and_invalid_changes_are_atomic() {
    let mut e = economy();
    let original = e.market_view();
    assert_eq!(original[0].population, 25000);
    assert!((original[0].demand_kg_per_day - 25000.0 * 11.3 / 365.0).abs() < 1e-12);
    // BAL7b: 0.41 kg of soda ash a person a year (pre-industrial alkali demand).
    assert!((original[1].demand_kg_per_day - 25000.0 * 0.41 / 365.0).abs() < 1e-12);
    e.set_market_population(50000).unwrap();
    assert_eq!(
        e.market_view()[0].demand_kg_per_day,
        2.0 * original[0].demand_kg_per_day
    );
    let before = snapshot(&e);
    for n in [0, u64::MAX] {
        assert!(e.set_market_population(n).is_err());
    }
    assert_eq!(snapshot(&e), before);
    e.validate().unwrap();
}

#[test]
fn overselling_lowers_whole_lot_and_following_day_prices_then_recovers() {
    let mut e = economy();
    // BAL6 P7: the configured price is ordinary trade's average, so the
    // curve stands `price_scale` (x1.738) above it.
    let scale = chemifacta_economy::EconomyConfig::bundled()
        .unwrap()
        .market
        .unwrap()
        .price_scale();
    assert!((scale - 0.5 / (0.5f64 / 1.5).ln_1p()).abs() < 1e-12);
    let lot = sample(&[("NaCl", e.market_view()[0].demand_kg_per_day)]);
    let first = e.market_quote("NaCl", &lot).unwrap();
    assert!(first.demand_price_coefficient < 0.85 * scale);
    e.sell_to_market("NaCl", &lot).unwrap();
    let second = e.market_quote("NaCl", &lot).unwrap();
    assert!(second.amount < first.amount);
    // The daily demand sold on top of the daily demand (the pressure of a
    // day after the daily demand): the configured price, within the buyer's
    // assay of the lot.
    assert!(
        (second.demand_price_coefficient * second.mass_kg.value * second.quality_coefficient
            / e.market_view()[0].demand_kg_per_day
            - 1.0)
            .abs()
            < 0.01,
        "{second:?}"
    );
    assert!(e.market_view()[0].supplied_today_kg > 0.99 * 25000.0 * 11.3 / 365.0);
    e.advance_day(0).unwrap();
    assert_eq!(e.market_view()[0].supplied_today_kg, 0.0);
    assert!(e.market_quote("NaCl", &lot).unwrap().amount < first.amount);
    e.advance_day(0).unwrap();
    assert!(
        (e.market_quote("NaCl", &lot)
            .unwrap()
            .demand_price_coefficient
            - first.demand_price_coefficient)
            .abs()
            < 0.001
    );
    assert!(
        e.market_quote("NaCl", &sample(&[("NaCl", 1e7)]))
            .unwrap()
            .demand_price_coefficient
            < 0.01 * scale
    );
    e.validate().unwrap();
}

#[test]
fn filled_demand_suppresses_generation_without_forcing_an_order() {
    let mut e = economy();
    for _ in 1..14 {
        e.advance_day(0).unwrap();
    }
    for v in e.market_view() {
        e.sell_to_market(
            &v.component,
            &sample(&[(&v.component, 2.0 * v.demand_kg_per_day)]),
        )
        .unwrap();
    }
    e.advance_day(0).unwrap();
    assert_eq!(e.player_view().orders.len(), 2);
    assert!(
        e.market_view()
            .iter()
            .all(|v| v.unmet_previous_day_kg == 0.0)
    );
    for _ in 0..14 {
        e.advance_day(0).unwrap();
    }
    assert_eq!(e.player_view().orders.len(), 3);
}

#[test]
fn generated_requests_use_authored_templates_and_scale_with_population() {
    let mut small = economy();
    let mut large = economy();
    large.set_market_population(50000).unwrap();
    for _ in 1..15 {
        small.advance_day(0).unwrap();
        large.advance_day(0).unwrap();
    }
    let a = &small.player_view().orders[2];
    let b = &large.player_view().orders[2];
    assert_eq!(a.component, b.component);
    assert!(b.minimum_mass_kg > a.minimum_mass_kg);
    assert!(b.reward > a.reward);
    assert_eq!(a.deadline_days, b.deadline_days);
    assert!(a.request.contains(&format!("{:.0} kg", a.minimum_mass_kg)));
    assert!(a.request.contains(&format!("{}日以内", a.deadline_days)));
    assert!(!a.request.contains('{'));
    assert!(
        a.title == format!("{}の塩", a.client) || a.title == format!("{}向けのソーダ灰", a.client)
    );
    assert_eq!(a.state, OrderState::Offered);
    assert!(a.deadline_day.is_none());
    small.accept_order(&a.id).unwrap();
    assert_eq!(
        order(&small, &a.id).deadline_day,
        Some(15 + a.deadline_days)
    );
    let material = sample(&[(&a.component, a.minimum_mass_kg * 1.01)]);
    let result = small.submit_order(&a.id, &material).unwrap();
    assert!(result.inspection.passed);
    assert_eq!(result.credited_funds, a.reward);
    assert!(
        small
            .market_view()
            .iter()
            .find(|v| v.component == a.component)
            .unwrap()
            .supplied_today_kg
            > 0.0
    );
    assert!(small.submit_order(&a.id, &material).is_err());
    small.validate().unwrap();
}

#[test]
fn smaller_shortage_reduces_quantity_quality_deadline_and_reward() {
    let mut full = economy();
    let mut partial = economy();
    for _ in 1..14 {
        full.advance_day(0).unwrap();
        partial.advance_day(0).unwrap();
    }
    for v in partial.market_view() {
        partial
            .sell_to_market(
                &v.component,
                &sample(&[(&v.component, v.demand_kg_per_day * 0.5)]),
            )
            .unwrap();
    }
    full.advance_day(0).unwrap();
    partial.advance_day(0).unwrap();
    let a = &full.player_view().orders[2];
    let b = &partial.player_view().orders[2];
    assert_eq!(a.component, b.component);
    assert!(a.minimum_mass_kg > b.minimum_mass_kg);
    assert!(a.minimum_mass_fraction > b.minimum_mass_fraction);
    assert!(a.deadline_days > b.deadline_days);
    assert!(a.reward > b.reward);
}

#[test]
fn malformed_demand_settings_are_rejected_before_starting() {
    for index in 0..9 {
        let mut config = EconomyConfig::bundled().unwrap();
        let m = config.market.as_mut().unwrap();
        match index {
            0 => m.default_population = 0,
            1 => m.days_per_year = 0,
            2 => m.elasticity = f64::NAN,
            3 => m.order_interval_days = 0,
            4 => m.maximum_active_orders = 0,
            5 => m.maximum_order_history = usize::MAX,
            6 => m.products[0].kg_per_person_year = -1.0,
            7 => m.products[1].component = "NaCl".into(),
            _ => m.products[0].kg_per_person_year = f64::INFINITY,
        }
        assert!(Economy::with_config(42, config, OrderDefinition::bundled().unwrap()).is_err());
    }
}

#[test]
fn generation_is_seeded_reproducible_and_history_is_bounded() {
    let mut a = economy();
    let mut b = economy();
    let mut other = Economy::new(43).unwrap();
    for _ in 1..29 {
        a.advance_day(0).unwrap();
        b.advance_day(0).unwrap();
        other.advance_day(0).unwrap();
    }
    assert_eq!(a, b);
    assert_ne!(
        snapshot(&a)["state"]["orders"],
        snapshot(&other)["state"]["orders"]
    );
    for _ in 0..500 {
        for o in a
            .player_view()
            .orders
            .into_iter()
            .skip(2)
            .filter(|o| o.state == OrderState::Offered)
        {
            a.decline_order(&o.id).unwrap();
        }
        a.advance_day(0).unwrap();
    }
    assert!(a.player_view().orders.len() <= 2 + 24 + 6);
    assert_eq!(a.player_view().orders[0].id, SALT_ORDER_ID);
    a.validate().unwrap();
}

#[test]
fn generated_orders_market_books_population_and_resume_are_replay_validated() {
    let mut e = economy();
    e.set_market_population(42000).unwrap();
    for _ in 1..15 {
        e.advance_day(0).unwrap();
    }
    e.sell_to_market("NaCl", &sample(&[("NaCl", 5.0)])).unwrap();
    let saved = snapshot(&e);
    let mut resumed: Economy = serde_json::from_slice(&serde_json::to_vec(&e).unwrap()).unwrap();
    for _ in 0..20 {
        assert_eq!(e.advance_day(0).unwrap(), resumed.advance_day(0).unwrap());
    }
    assert_eq!(e, resumed);
    for pointer in [
        "/state/market/population",
        "/state/market/supply/NaCl/today_kg",
        "/state/orders/2/definition/reward",
    ] {
        let mut corrupt = saved.clone();
        *corrupt.pointer_mut(pointer).unwrap() = json!(123);
        assert!(
            serde_json::from_value::<Economy>(corrupt).is_err(),
            "{pointer}"
        );
    }
}

#[test]
fn current_revision_custom_configs_without_market_keep_fixed_price_rules() {
    let mut config = EconomyConfig::bundled().unwrap();
    config.market = None;
    config.market_prices[0].silver_per_kg = 20.0;
    config.market_prices[1].silver_per_kg = 50.0;
    config.labor_per_equipment_day = 5;
    let mut legacy = Economy::with_config(42, config, OrderDefinition::bundled().unwrap()).unwrap();
    for _ in 0..40 {
        legacy.advance_day(0).unwrap();
    }
    legacy
        .sell_to_market("NaCl", &sample(&[("NaCl", 2.0)]))
        .unwrap();
    let saved = snapshot(&legacy);
    assert!(saved["config"].get("market").is_none());
    assert!(saved["state"].get("market").is_none());
    let restored: Economy = serde_json::from_value(saved).unwrap();
    assert_eq!(legacy, restored);
    assert_eq!(restored.player_view().orders.len(), 2);
    assert!(restored.market_view().is_empty());
    assert_eq!(
        restored
            .market_quote("NaCl", &sample(&[("NaCl", 2.0)]))
            .unwrap()
            .demand_price_coefficient,
        1.0
    );
}
