//! Approved game loans, using a 365-day year and a fixed annuity schedule.
//!
//! Schedules use integer nanounits of silver, including a carried remainder for
//! daily interest (contractual outstanding principal × annual percent / 36500).
//! The annuity is found by integer bisection, with a final-day adjustment. Whole
//! silver is allocated by differences of cumulative payments and interest;
//! principal is the difference. This avoids daily rounding losses and floats.
//! Missed contractual installments remain payable without fees or extra interest;
//! they do not change the schedule. Prepayment excludes all future interest.

use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

use crate::{Command, Economy, EconomyError, LedgerCategory, ResultData, SaveData, post, require};

const UNITS: u128 = 1_000_000_000;
const RATE_DENOMINATOR: u128 = 36_500;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LoanSettings {
    schema_version: u32,
    source: String,
    loans: Vec<LoanTerms>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LoanTerms {
    kind: String,
    principal: u64,
    annual_percent: u64,
    years: u64,
}

fn settings() -> &'static LoanSettings {
    static SETTINGS: OnceLock<LoanSettings> = OnceLock::new();
    SETTINGS.get_or_init(|| {
        let settings: LoanSettings =
            toml::from_str(include_str!("../../../data/economy/loans.toml"))
                .expect("bundled BAL2 loan data must parse");
        assert!(settings.schema_version == 1 && !settings.source.is_empty());
        assert_eq!(settings.loans.len(), 4);
        for (terms, kind) in settings.loans.iter().zip(LoanKind::ALL) {
            assert_eq!(terms.kind, kind.id());
            assert!(terms.principal > 0 && terms.principal <= crate::MAX_MONEY / 10);
            assert!((1..=100).contains(&terms.annual_percent) && (1..=10).contains(&terms.years));
        }
        settings
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum LoanKind {
    Small,
    Medium,
    Large,
    Long,
}

impl LoanKind {
    const ALL: [Self; 4] = [Self::Small, Self::Medium, Self::Large, Self::Long];

    fn parse(kind: &str) -> Result<Self, EconomyError> {
        match kind {
            "small" => Ok(Self::Small),
            "medium" => Ok(Self::Medium),
            "large" => Ok(Self::Large),
            "long" => Ok(Self::Long),
            _ => Err(EconomyError::Invalid(format!("unknown loan kind: {kind}"))),
        }
    }

    fn id(self) -> &'static str {
        match self {
            Self::Small => "small",
            Self::Medium => "medium",
            Self::Large => "large",
            Self::Long => "long",
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Small => "小口",
            Self::Medium => "中口",
            Self::Large => "大口",
            Self::Long => "長期借入",
        }
    }

    fn principal(self) -> u64 {
        settings().loans[self as usize].principal
    }

    fn annual_percent(self) -> u64 {
        settings().loans[self as usize].annual_percent
    }

    fn years(self) -> u64 {
        settings().loans[self as usize].years
    }

    fn term_days(self) -> u64 {
        self.years() * 365
    }

    fn schedule(self) -> &'static [Installment] {
        static SCHEDULES: OnceLock<[Vec<Installment>; 4]> = OnceLock::new();
        let schedules = SCHEDULES.get_or_init(|| Self::ALL.map(build_schedule));
        &schedules[self as usize]
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct Installment {
    // Cumulative whole-silver amounts, including this day.
    principal: u64,
    interest: u64,
}

impl Installment {
    fn total(self) -> u64 {
        self.principal + self.interest
    }

    fn since(self, earlier: Self) -> Self {
        Self {
            principal: self.principal - earlier.principal,
            interest: self.interest - earlier.interest,
        }
    }
}

fn interest(balance: u128, carry: &mut u128, kind: LoanKind) -> u128 {
    let numerator = balance * u128::from(kind.annual_percent()) + *carry;
    *carry = numerator % RATE_DENOMINATOR;
    numerator / RATE_DENOMINATOR
}

fn end_balance(kind: LoanKind, daily: u128) -> u128 {
    let mut balance = u128::from(kind.principal()) * UNITS;
    let mut carry = 0;
    for _ in 0..kind.term_days() {
        balance = (balance + interest(balance, &mut carry, kind)).saturating_sub(daily);
    }
    balance
}

fn build_schedule(kind: LoanKind) -> Vec<Installment> {
    let mut low = 0;
    let mut high = u128::from(kind.principal()) * UNITS;
    while high - low > 1 {
        let middle = low + (high - low) / 2;
        if end_balance(kind, middle) == 0 {
            high = middle;
        } else {
            low = middle;
        }
    }
    let mut balance = u128::from(kind.principal()) * UNITS;
    let mut carry = 0;
    let mut cumulative_payment = 0;
    let mut cumulative_interest = 0;
    let mut schedule = Vec::with_capacity(kind.term_days() as usize);
    for _ in 0..kind.term_days() {
        let due_interest = interest(balance, &mut carry, kind);
        let payment = high.min(balance + due_interest);
        balance = balance + due_interest - payment;
        cumulative_payment += payment;
        cumulative_interest += due_interest;
        let whole_interest = (cumulative_interest / UNITS) as u64;
        schedule.push(Installment {
            principal: (cumulative_payment / UNITS) as u64 - whole_interest,
            interest: whole_interest,
        });
    }
    debug_assert_eq!(balance, 0);
    debug_assert_eq!(schedule.last().unwrap().principal, kind.principal());
    schedule
}

/// Provisional game terms, in whole silver. Daily integer amounts can differ by
/// one silver because fractional installments are allocated cumulatively.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LoanQuote {
    pub kind: String,
    pub name: String,
    pub principal: u64,
    pub annual_interest_percent: u64,
    pub repayment_years: u64,
    pub term_days: u64,
    /// First installment; use LoanView for the exact next daily installment.
    pub daily_payment: u64,
    pub daily_principal: u64,
    pub daily_interest: u64,
    pub total_interest: u64,
    pub total_repayment: u64,
    pub can_borrow: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LoanView {
    pub kind: String,
    pub name: String,
    pub principal: u64,
    pub annual_interest_percent: u64,
    pub repayment_years: u64,
    pub term_days: u64,
    pub borrowed_day: u64,
    pub remaining_days: u64,
    /// All unpaid principal, including principal in overdue installments.
    pub remaining_principal: u64,
    /// Exact prepayment amount: remaining principal + accrued unpaid interest.
    pub remaining_balance: u64,
    /// Next contractual installment, excluding existing arrears.
    pub daily_payment: u64,
    pub daily_principal: u64,
    pub daily_interest: u64,
    pub arrears: u64,
    pub arrears_principal: u64,
    pub arrears_interest: u64,
    pub message: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LoanRepaymentReport {
    pub kind: String,
    pub paid: bool,
    /// Principal and interest requested by this attempt; posted only if paid.
    pub principal: u64,
    pub interest: u64,
    pub required: u64,
    pub available: u64,
    pub remaining_balance: u64,
    pub message: Option<String>,
}

/// Compact replay-validated state; immutable schedules are derived from kind.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Loan {
    kind: LoanKind,
    borrowed_day: u64,
    elapsed_days: u64,
    principal_paid: u64,
    interest_paid: u64,
}

impl Loan {
    fn cumulative(&self, days: u64) -> Installment {
        if days == 0 {
            Installment::default()
        } else {
            self.kind.schedule()[days.min(self.kind.term_days()) as usize - 1]
        }
    }

    fn arrears(&self) -> Installment {
        self.cumulative(self.elapsed_days).since(Installment {
            principal: self.principal_paid,
            interest: self.interest_paid,
        })
    }

    fn next(&self) -> Installment {
        self.cumulative(self.elapsed_days + 1)
            .since(self.cumulative(self.elapsed_days))
    }

    fn balance(&self) -> u64 {
        self.kind.principal() - self.principal_paid + self.arrears().interest
    }

    fn view(&self) -> LoanView {
        let next = self.next();
        let arrears = self.arrears();
        LoanView {
            kind: self.kind.id().into(),
            name: self.kind.name().into(),
            principal: self.kind.principal(),
            annual_interest_percent: self.kind.annual_percent(),
            repayment_years: self.kind.years(),
            term_days: self.kind.term_days(),
            borrowed_day: self.borrowed_day,
            remaining_days: self.kind.term_days() - self.elapsed_days,
            remaining_principal: self.kind.principal() - self.principal_paid,
            remaining_balance: self.balance(),
            daily_payment: next.total(),
            daily_principal: next.principal,
            daily_interest: next.interest,
            arrears: arrears.total(),
            arrears_principal: arrears.principal,
            arrears_interest: arrears.interest,
            message: (arrears.total() > 0)
                .then(|| format!("未払 {} 銀", crate::format_silver(arrears.total()))),
        }
    }
}

impl Economy {
    pub fn borrow(&mut self, kind: &str) -> Result<LoanView, EconomyError> {
        match self.commit(Command::Borrow { kind: kind.into() })? {
            ResultData::Loan(view) => Ok(view),
            _ => unreachable!(),
        }
    }

    /// Repay all outstanding principal and accrued interest. Insufficient funds
    /// return a public unpaid report without changing funds, state, or history.
    pub fn repay_loan(&mut self, kind: &str) -> Result<LoanRepaymentReport, EconomyError> {
        let kind_id = LoanKind::parse(kind)?;
        let loan = find(&self.data, kind_id)?;
        if loan.balance() > self.data.state.funds {
            return Ok(repayment_report(
                loan,
                loan.kind.principal() - loan.principal_paid,
                loan.arrears().interest,
                self.data.state.funds,
                false,
            ));
        }
        match self.commit(Command::RepayLoan { kind: kind.into() })? {
            ResultData::LoanRepayment(report) => Ok(report),
            _ => unreachable!(),
        }
    }

    /// Active loans in stable small / medium / large order.
    pub fn loan_views(&self) -> Vec<LoanView> {
        self.data.state.loans.iter().map(Loan::view).collect()
    }

    pub fn loan_quotes(&self) -> Vec<LoanQuote> {
        LoanKind::ALL
            .into_iter()
            .map(|kind| {
                let first = kind.schedule()[0];
                let last = *kind.schedule().last().unwrap();
                LoanQuote {
                    kind: kind.id().into(),
                    name: kind.name().into(),
                    principal: kind.principal(),
                    annual_interest_percent: kind.annual_percent(),
                    repayment_years: kind.years(),
                    term_days: kind.term_days(),
                    daily_payment: first.total(),
                    daily_principal: first.principal,
                    daily_interest: first.interest,
                    total_interest: last.interest,
                    total_repayment: last.total(),
                    can_borrow: self.arrears_total() == 0
                        && !self.data.state.loans.iter().any(|l| l.kind == kind),
                }
            })
            .collect()
    }

    pub fn arrears_total(&self) -> u64 {
        self.data
            .state
            .loans
            .iter()
            .map(|l| l.arrears().total())
            .sum()
    }

    /// Reserve this before production/labor: next installments + unpaid amounts.
    pub fn next_repayment_due(&self) -> u64 {
        self.data
            .state
            .loans
            .iter()
            .map(|l| l.next().total() + l.arrears().total())
            .sum()
    }
}

fn find(data: &SaveData, kind: LoanKind) -> Result<&Loan, EconomyError> {
    data.state
        .loans
        .iter()
        .find(|loan| loan.kind == kind)
        .ok_or_else(|| EconomyError::Invalid(format!("no active {} loan", kind.id())))
}

pub(super) fn borrow(data: &mut SaveData, kind: &str) -> Result<LoanView, EconomyError> {
    let kind = LoanKind::parse(kind)?;
    require(
        data.state.loans.iter().all(|l| l.arrears().total() == 0),
        "new borrowing is unavailable while any loan has arrears",
    )?;
    require(
        !data.state.loans.iter().any(|l| l.kind == kind),
        "at most one active loan of each kind is allowed",
    )?;
    post(
        &mut data.state,
        LedgerCategory::Loan,
        kind.principal(),
        kind.name(),
        true,
    )?;
    let loan = Loan {
        kind,
        borrowed_day: data.state.day,
        elapsed_days: 0,
        principal_paid: 0,
        interest_paid: 0,
    };
    let view = loan.view();
    data.state.loans.push(loan);
    data.state.loans.sort_by_key(|l| l.kind);
    Ok(view)
}

fn repayment_report(
    loan: &Loan,
    principal: u64,
    interest: u64,
    available: u64,
    paid: bool,
) -> LoanRepaymentReport {
    let required = principal + interest;
    LoanRepaymentReport {
        kind: loan.kind.id().into(),
        paid,
        principal,
        interest,
        required,
        available,
        remaining_balance: loan.balance() - if paid { required } else { 0 },
        message: (!paid).then(|| {
            format!(
                "返済に必要な資金が足りません（必要 {} 銀／現在 {} 銀）。",
                crate::format_silver(required),
                crate::format_silver(available)
            )
        }),
    }
}

fn pay(data: &mut SaveData, kind: LoanKind, amounts: Installment) -> Result<(), EconomyError> {
    for (category, amount) in [
        (LedgerCategory::Repayment, amounts.principal),
        (LedgerCategory::Interest, amounts.interest),
    ] {
        if amount > 0 {
            post(&mut data.state, category, amount, kind.name(), false)?;
        }
    }
    Ok(())
}

pub(super) fn repay(data: &mut SaveData, kind: &str) -> Result<LoanRepaymentReport, EconomyError> {
    let kind = LoanKind::parse(kind)?;
    let loan = find(data, kind)?;
    let amounts = Installment {
        principal: kind.principal() - loan.principal_paid,
        interest: loan.arrears().interest,
    };
    let available = data.state.funds;
    if amounts.total() > available {
        return Err(EconomyError::InsufficientFunds {
            required: amounts.total(),
            available,
        });
    }
    let report = repayment_report(loan, amounts.principal, amounts.interest, available, true);
    pay(data, kind, amounts)?;
    data.state.loans.retain(|l| l.kind != kind);
    Ok(report)
}

pub(super) fn advance(data: &mut SaveData) -> Result<Vec<LoanRepaymentReport>, EconomyError> {
    let mut reports = Vec::with_capacity(data.state.loans.len());
    // Fixed order is also the allocation priority when funds cannot cover all.
    for index in 0..data.state.loans.len() {
        let loan = &mut data.state.loans[index];
        loan.elapsed_days = (loan.elapsed_days + 1).min(loan.kind.term_days());
        let amounts = loan.arrears();
        let available = data.state.funds;
        let paid = amounts.total() <= available;
        let report = repayment_report(loan, amounts.principal, amounts.interest, available, paid);
        let kind = loan.kind;
        if paid {
            pay(data, kind, amounts)?;
            let loan = &mut data.state.loans[index];
            loan.principal_paid += amounts.principal;
            loan.interest_paid += amounts.interest;
        }
        reports.push(report);
    }
    data.state.loans.retain(|l| l.balance() > 0);
    Ok(reports)
}
