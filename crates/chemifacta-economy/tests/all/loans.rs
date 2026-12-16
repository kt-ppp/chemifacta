use chemifacta_economy::{Economy, LedgerCategory, MAX_MONEY};
use serde_json::{Value, json};

fn economy() -> Economy {
    Economy::new(42).unwrap()
}

fn snapshot(economy: &Economy) -> Value {
    serde_json::to_value(economy).unwrap()
}

fn category_sum(economy: &Economy, category: LedgerCategory) -> u64 {
    economy
        .player_view()
        .ledger
        .iter()
        .filter(|entry| entry.category == category)
        .map(|entry| entry.amount.unsigned_abs())
        .sum()
}

fn spend_all(economy: &mut Economy) {
    let funds = economy.player_view().funds;
    economy
        .expense(LedgerCategory::Construction, funds, "設備")
        .unwrap();
}

#[test]
fn approved_four_contracts_have_stable_order_one_active_each_and_separate_liabilities() {
    let mut e = economy();
    let quotes = e.loan_quotes();
    assert_eq!(quotes.len(), 4);
    for (quote, (kind, _name, principal, rate, years)) in quotes.iter().zip([
        ("small", "小口", 1_000_000, 5, 2),
        ("medium", "中口", 3_000_000, 7, 2),
        ("large", "大口", 6_000_000, 9, 3),
        ("long", "長期借入", 3_000_000, 7, 10),
    ]) {
        assert_eq!(quote.kind, kind);
        assert_eq!(quote.principal, principal);
        assert_eq!(quote.annual_interest_percent, rate);
        assert_eq!(quote.repayment_years, years);
        assert_eq!(quote.term_days, years * 365);
        assert!(quote.can_borrow);
        assert_eq!(quote.total_repayment, principal + quote.total_interest);
        assert_eq!(
            quote.daily_payment,
            quote.daily_principal + quote.daily_interest
        );
    }
    let names = [
        ("small", "小口"),
        ("medium", "中口"),
        ("large", "大口"),
        ("long", "長期借入"),
    ];
    for kind in ["large", "small", "medium", "long"] {
        let loan = e.borrow(kind).unwrap();
        // The view carries no wording; the ledger keeps the stored original.
        let name = names.iter().find(|(k, _)| *k == kind).unwrap().1;
        assert_eq!(e.player_view().ledger.last().unwrap().description, name);
        assert_eq!(loan.remaining_balance, loan.principal);
        assert_eq!(loan.remaining_principal, loan.principal);
        assert_eq!(loan.borrowed_day, 1);
        assert_eq!(loan.remaining_days, loan.term_days);
        assert_eq!(loan.arrears, 0);
        let before = snapshot(&e);
        assert!(e.borrow(kind).is_err());
        assert_eq!(snapshot(&e), before);
    }
    assert_eq!(e.player_view().funds, 13_180_000);
    assert_eq!(category_sum(&e, LedgerCategory::Loan), 13_000_000);
    assert_eq!(
        e.loan_views()
            .iter()
            .map(|l| l.kind.as_str())
            .collect::<Vec<_>>(),
        ["small", "medium", "large", "long"]
    );
    assert!(e.loan_quotes().iter().all(|q| !q.can_borrow));
    assert_eq!(e.player_view().loans, e.loan_views());
    assert_eq!(e.player_view().arrears_total, 0);
    e.validate().unwrap();
}

#[test]
fn loan_ledger_categories_cannot_be_written_by_generic_credit_expense_or_replay() {
    let mut e = economy();
    e.borrow("small").unwrap();
    let before = snapshot(&e);
    for category in [
        LedgerCategory::Loan,
        LedgerCategory::Repayment,
        LedgerCategory::Interest,
    ] {
        assert!(e.credit(category, 1, "不正").is_err());
        assert!(e.expense(category, 1, "不正").is_err());
        assert_eq!(snapshot(&e), before);
    }
    assert!(e.borrow("unknown").is_err());
    assert!(e.repay_loan("unknown").is_err());
    assert!(e.repay_loan("medium").is_err());
    assert_eq!(snapshot(&e), before);
    for (category, income) in [("loan", true), ("repayment", false), ("interest", false)] {
        let mut corrupt = before.clone();
        corrupt["commands"].as_array_mut().unwrap().push(json!({
            "action": "post", "category": category, "amount": 1,
            "description": "不正", "income": income
        }));
        assert!(serde_json::from_value::<Economy>(corrupt).is_err());
    }
}

#[test]
fn each_full_annuity_term_balances_exactly_and_cumulative_rounding_preserves_interest() {
    for quote in economy().loan_quotes() {
        let mut e = economy();
        e.borrow(&quote.kind).unwrap();
        e.credit(
            LedgerCategory::Sale,
            quote.total_interest,
            "明示的な利息試験資金",
        )
        .unwrap();
        // Independent analytical annuity; production code uses only integers.
        let rate = quote.annual_interest_percent as f64 / 100.0 / 365.0;
        let annuity =
            quote.principal as f64 * rate / (1.0 - (1.0 + rate).powi(-(quote.term_days as i32)));
        let analytical_interest = annuity * quote.term_days as f64 - quote.principal as f64;
        assert_eq!(quote.total_interest, analytical_interest.floor() as u64);
        let mut paid_principal = 0;
        let mut paid_interest = 0;
        for elapsed in 1..=quote.term_days {
            let before = e.loan_views()[0].clone();
            assert_eq!(e.next_repayment_due(), before.daily_payment);
            let day = e.advance_day(0).unwrap();
            assert_eq!(day.day, 1 + elapsed);
            assert_eq!(day.loan_payments.len(), 1);
            let payment = &day.loan_payments[0];
            assert!(payment.paid);
            assert_eq!(payment.required, before.daily_payment);
            assert_eq!(payment.principal, before.daily_principal);
            assert_eq!(payment.interest, before.daily_interest);
            assert_eq!(payment.required, payment.principal + payment.interest);
            paid_principal += payment.principal;
            paid_interest += payment.interest;
            // Whole payments follow cumulative annuity instead of rounding
            // each day's interest or repeatedly charging ceil(annuity).
            assert!(
                ((paid_principal + paid_interest) as f64 - annuity * elapsed as f64).abs()
                    < 1.00001
            );
            assert_eq!(payment.remaining_balance, quote.principal - paid_principal);
            if elapsed < quote.term_days {
                let after = &e.loan_views()[0];
                assert_eq!(after.remaining_principal, quote.principal - paid_principal);
                assert_eq!(after.remaining_days, quote.term_days - elapsed);
                assert_eq!(after.arrears, 0);
            }
        }
        assert!(e.loan_views().is_empty());
        assert_eq!(e.next_repayment_due(), 0);
        assert_eq!(paid_principal, quote.principal);
        assert_eq!(paid_interest, quote.total_interest);
        assert_eq!(category_sum(&e, LedgerCategory::Repayment), quote.principal);
        assert_eq!(
            category_sum(&e, LedgerCategory::Interest),
            quote.total_interest
        );
        assert_eq!(e.player_view().funds, 180000);
        // W4: the day update may merge old entries into summary rows, so
        // check that it booked nothing instead of the row count.
        assert!(e.advance_day(0).unwrap().loan_payments.is_empty());
        let today = e.day();
        assert!(e.player_view().ledger.iter().all(|r| r.day < today));
        assert!(
            e.loan_quotes()
                .iter()
                .find(|q| q.kind == quote.kind)
                .unwrap()
                .can_borrow
        );
        e.validate().unwrap();
        e.borrow(&quote.kind).unwrap();
    }
}

#[test]
fn prepayment_charges_remaining_principal_only_and_allows_borrowing_again() {
    for quote in economy().loan_quotes() {
        let mut e = economy();
        e.borrow(&quote.kind).unwrap();
        for _ in 0..31 {
            e.advance_day(0).unwrap();
        }
        let loan = e.loan_views()[0].clone();
        let interest_before = category_sum(&e, LedgerCategory::Interest);
        let funds_before = e.player_view().funds;
        let report = e.repay_loan(&quote.kind).unwrap();
        assert!(report.paid);
        assert_eq!(report.principal, loan.remaining_principal);
        assert_eq!(report.interest, 0);
        assert_eq!(report.required, loan.remaining_balance);
        assert_eq!(report.remaining_balance, 0);
        assert_eq!(e.player_view().funds, funds_before - loan.remaining_balance);
        assert_eq!(category_sum(&e, LedgerCategory::Repayment), quote.principal);
        assert_eq!(category_sum(&e, LedgerCategory::Interest), interest_before);
        assert!(interest_before < quote.total_interest);
        for _ in 0..3 {
            assert!(e.advance_day(0).unwrap().loan_payments.is_empty());
        }
        e.borrow(&quote.kind).unwrap();
        e.validate().unwrap();
    }
}

#[test]
fn same_day_prepayment_has_no_interest_and_can_reborrow_atomically() {
    let mut e = economy();
    for _ in 0..2 {
        e.borrow("small").unwrap();
        let report = e.repay_loan("small").unwrap();
        assert!(report.paid);
        assert_eq!((report.required, report.interest), (1_000_000, 0));
        assert_eq!(e.player_view().funds, 180000);
    }
    assert_eq!(category_sum(&e, LedgerCategory::Interest), 0);
    e.validate().unwrap();
}

#[test]
fn insufficient_cash_advances_time_carries_debt_and_returns_approved_public_messages() {
    let mut e = economy();
    e.borrow("small").unwrap();
    spend_all(&mut e);
    let before = snapshot(&e);
    let report = e.repay_loan("small").unwrap();
    assert!(!report.paid);
    assert_eq!(report.required, 1_000_000);
    assert_eq!(report.available, 0);
    assert_eq!(snapshot(&e), before);
    let entries = e.player_view().ledger.len();
    let mut arrears = 0;
    let mut accrued_interest = 0;
    for day in 2..=4 {
        let due = e.next_repayment_due();
        let next = e.loan_views()[0].clone();
        let report = e.advance_day(0).unwrap();
        arrears += next.daily_payment;
        accrued_interest += next.daily_interest;
        assert_eq!(report.day, day);
        assert_eq!(report.total_funds, 0);
        assert_eq!(report.loan_payments[0].required, due);
        assert!(!report.loan_payments[0].paid);
        assert_eq!(report.loan_payments[0].available, 0);
        assert_eq!(e.player_view().ledger.len(), entries);
        let view = e.player_view();
        assert_eq!(view.arrears_total, arrears);
        assert_eq!(view.loans[0].arrears, arrears);
        assert_eq!(view.loans[0].arrears_interest, accrued_interest);
        assert_eq!(view.loans[0].remaining_principal, 1_000_000);
        assert_eq!(
            view.loans[0].remaining_balance,
            1_000_000 + accrued_interest
        );
        let before = snapshot(&e);
        assert!(e.borrow("medium").is_err());
        assert!(e.loan_quotes().iter().all(|q| !q.can_borrow));
        assert!(!e.repay_loan("small").unwrap().paid);
        assert_eq!(snapshot(&e), before);
    }
    let needed = e.next_repayment_due();
    e.credit(LedgerCategory::Sale, needed, "販売").unwrap();
    let day = e.advance_day(0).unwrap();
    assert!(day.loan_payments[0].paid);
    assert_eq!(day.loan_payments[0].required, needed);
    assert_eq!(day.total_funds, 0);
    assert_eq!(e.arrears_total(), 0);
    assert_eq!(
        category_sum(&e, LedgerCategory::Repayment) + category_sum(&e, LedgerCategory::Interest),
        needed
    );
    assert!(e.loan_quotes()[1].can_borrow);
    e.validate().unwrap();
}

#[test]
fn arrears_survive_term_without_extra_fees_and_prepayment_includes_unpaid_interest() {
    let mut e = economy();
    let quote = e.loan_quotes()[0].clone();
    e.borrow("small").unwrap();
    spend_all(&mut e);
    for _ in 0..quote.term_days {
        e.advance_day(0).unwrap();
    }
    assert_eq!(e.arrears_total(), quote.total_repayment);
    let loan = e.loan_views()[0].clone();
    assert_eq!(loan.remaining_balance, quote.total_repayment);
    assert_eq!(loan.remaining_days, 0);
    assert_eq!(loan.daily_payment, 0);
    assert_eq!(loan.arrears_principal, quote.principal);
    assert_eq!(loan.arrears_interest, quote.total_interest);
    for _ in 0..3 {
        assert!(!e.advance_day(0).unwrap().loan_payments[0].paid);
        assert_eq!(e.loan_views()[0], loan);
        assert_eq!(e.next_repayment_due(), quote.total_repayment);
    }
    let saved = serde_json::to_vec(&e).unwrap();
    let mut restored: Economy = serde_json::from_slice(&saved).unwrap();
    assert_eq!(restored, e);
    restored
        .credit(LedgerCategory::Sale, quote.total_repayment, "販売")
        .unwrap();
    let payment = restored.repay_loan("small").unwrap();
    assert!(payment.paid);
    assert_eq!(payment.interest, quote.total_interest);
    assert_eq!(
        category_sum(&restored, LedgerCategory::Repayment),
        quote.principal
    );
    assert_eq!(
        category_sum(&restored, LedgerCategory::Interest),
        quote.total_interest
    );
    assert_eq!(restored.arrears_total(), 0);
    assert!(restored.loan_views().is_empty());
    restored.validate().unwrap();
}

#[test]
fn exact_cash_covers_loan_before_labor_and_multiple_loan_priority_is_stable() {
    let mut e = economy();
    for kind in ["large", "medium", "small"] {
        e.borrow(kind).unwrap();
    }
    let reserve = e.next_repayment_due();
    assert_eq!(
        reserve,
        e.loan_views().iter().map(|l| l.daily_payment).sum::<u64>()
    );
    let small_due = e.loan_views()[0].daily_payment;
    e.expense(
        LedgerCategory::Construction,
        e.player_view().funds - small_due,
        "設備",
    )
    .unwrap();
    let day = e.advance_day(1).unwrap();
    assert!(day.loan_payments[0].paid);
    assert!(!day.loan_payments[1].paid);
    assert!(!day.loan_payments[2].paid);
    assert!(!day.labor_paid);
    assert_eq!(day.total_funds, 0);
    assert_eq!(e.arrears_total(), reserve - small_due);
    e.validate().unwrap();
}

#[test]
fn identical_cashflow_and_save_resume_replay_identical_loan_states_and_ledgers() {
    let mut a = economy();
    let mut b = economy();
    for e in [&mut a, &mut b] {
        e.borrow("medium").unwrap();
        e.borrow("small").unwrap();
        spend_all(e);
        for _ in 0..5 {
            e.advance_day(0).unwrap();
        }
        e.credit(LedgerCategory::Sale, 200000, "販売").unwrap();
        e.advance_day(0).unwrap();
    }
    assert_eq!(a, b);
    let saved = serde_json::to_vec(&a).unwrap();
    let mut restored: Economy = serde_json::from_slice(&saved).unwrap();
    assert_eq!(serde_json::to_vec(&restored).unwrap(), saved);
    for _ in 0..20 {
        assert_eq!(a.advance_day(0).unwrap(), restored.advance_day(0).unwrap());
    }
    a.borrow("large").unwrap();
    restored.borrow("large").unwrap();
    assert_eq!(
        a.repay_loan("small").unwrap(),
        restored.repay_loan("small").unwrap()
    );
    assert_eq!(a, restored);
    a.validate().unwrap();
}

#[test]
fn loan_overflow_and_corrupted_state_or_commands_are_rejected_atomically() {
    // W4: the ledger row pointers address the schema 2 archive; the schema 3
    // archive (ledger columns, corrupted in tests/all/w4_economy.rs) has the rest.
    for legacy in [true, false] {
        let mut e = if legacy {
            Economy::new_legacy_archive(42).unwrap()
        } else {
            economy()
        };
        e.borrow("small").unwrap();
        e.advance_day(0).unwrap();
        loan_corruptions_are_rejected(snapshot(&e), legacy);
    }

    let mut full = economy();
    full.credit(LedgerCategory::Sale, MAX_MONEY - 180000, "販売")
        .unwrap();
    let before = snapshot(&full);
    assert!(full.borrow("small").is_err());
    assert_eq!(snapshot(&full), before);
}

fn loan_corruptions_are_rejected(saved: Value, legacy: bool) {
    for (pointer, value) in [
        ("/state/loans/0/kind", json!("unknown")),
        ("/state/loans/0/borrowed_day", json!(2)),
        ("/state/loans/0/elapsed_days", json!(0)),
        ("/state/loans/0/elapsed_days", json!(u64::MAX)),
        ("/state/loans/0/principal_paid", json!(u64::MAX)),
        ("/state/loans/0/interest_paid", json!(0)),
        ("/commands/0/kind", json!("large")),
        ("/state/ledger/0/amount", json!(1_000_001)),
        ("/state/ledger/1/category", json!("interest")),
    ] {
        let mut corrupt = saved.clone();
        if !legacy && pointer.starts_with("/state/ledger/") {
            assert!(corrupt.pointer(pointer).is_none());
            continue;
        }
        *corrupt.pointer_mut(pointer).unwrap() = value;
        assert!(
            serde_json::from_value::<Economy>(corrupt).is_err(),
            "accepted {pointer}"
        );
    }
    let mut missing = saved.clone();
    missing["state"].as_object_mut().unwrap().remove("loans");
    assert!(serde_json::from_value::<Economy>(missing).is_err());
    let mut duplicate = saved.clone();
    let loan = duplicate["state"]["loans"][0].clone();
    duplicate["state"]["loans"]
        .as_array_mut()
        .unwrap()
        .push(loan);
    assert!(serde_json::from_value::<Economy>(duplicate).is_err());
    let mut unknown = saved;
    unknown["state"]["loans"][0]["hidden_extra"] = json!(1);
    assert!(serde_json::from_value::<Economy>(unknown).is_err());
}

#[test]
fn current_revision_archives_can_omit_an_empty_loan_state() {
    for legacy_market in [false, true] {
        let mut config = chemifacta_economy::EconomyConfig::bundled().unwrap();
        if legacy_market {
            config.market = None;
        }
        let mut e = Economy::with_config(
            42,
            config,
            chemifacta_economy::OrderDefinition::bundled().unwrap(),
        )
        .unwrap();
        e.expense(LedgerCategory::Construction, 1234, "既存設備")
            .unwrap();
        e.credit(LedgerCategory::Sale, 321, "既存販売").unwrap();
        e.advance_day(0).unwrap();
        let saved = snapshot(&e);
        assert!(saved["state"].get("loans").is_none());
        let mut restored: Economy = serde_json::from_value(saved.clone()).unwrap();
        assert_eq!(snapshot(&restored), saved);
        assert_eq!(restored.player_view().funds, 179087);
        assert!(restored.loan_views().is_empty());
        assert_eq!(restored.next_repayment_due(), 0);
        restored.borrow("medium").unwrap();
        assert_eq!(restored.player_view().funds, 3_179_087);
        restored.validate().unwrap();
    }
}

/// PERF4: the top bar's numbers are the full view's, through borrowing, spending
/// and the days that follow (arrears included).
#[test]
fn bar_view_matches_the_full_view() {
    let mut e = economy();
    let same = |e: &Economy| {
        let full = e.player_view();
        let bar = e.bar_view();
        assert_eq!(
            (bar.day, bar.funds, bar.today_net, bar.arrears_total),
            (full.day, full.funds, full.today_net, full.arrears_total)
        );
    };
    same(&e);
    e.borrow("small").unwrap();
    same(&e);
    spend_all(&mut e);
    same(&e);
    for _ in 0..200 {
        e.advance_day(0).unwrap();
        same(&e);
    }
}
