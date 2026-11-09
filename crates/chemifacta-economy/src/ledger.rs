//! Ledger rows with 30-day summary rows for old entries (W4).
//!
//! The ledger keeps every entry of the last [`DETAIL_DAYS`] days (today
//! included) as booked. Older entries are merged, during the day update,
//! into one summary row per month, category, region, description and
//! direction. Funds, lifetime gross totals, today's and this month's totals
//! do not change: the sums are exact, and both totals read detail rows only
//! (`days_per_month <= DETAIL_DAYS`).
use std::collections::HashMap;

use crate::{
    EconomyError, LedgerCategory, LedgerEntry, LedgerRegion, LedgerSummary, LedgerTotals,
    chunked::Chunked, require,
};

/// Days whose entries stay as booked: day `D - 89` through today `D`.
pub const DETAIL_DAYS: u64 = 90;

/// What one summary row stands for, besides its month.
pub(crate) type SummaryKey = (LedgerCategory, LedgerRegion, bool, String);

pub(crate) fn summary_key(entry: &LedgerEntry) -> SummaryKey {
    (
        entry.category,
        entry.region,
        entry.amount >= 0,
        entry.description.clone(),
    )
}

/// Month index of a day (`(day - 1) / days_per_month`).
pub(crate) fn month(day: u64, days_per_month: u64) -> u64 {
    day.saturating_sub(1) / days_per_month
}

/// Summary rows (month ascending; first appearance within a month), then
/// detail rows in booking order. Both columns are copy-on-write chunks.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Ledger {
    summaries: Chunked<LedgerEntry>,
    details: Chunked<LedgerEntry>,
}

impl Ledger {
    pub(crate) fn from_parts(summaries: Vec<LedgerEntry>, details: Vec<LedgerEntry>) -> Self {
        Self {
            summaries: summaries.into_iter().collect(),
            details: details.into_iter().collect(),
        }
    }

    pub(crate) fn len(&self) -> usize {
        self.summaries.len() + self.details.len()
    }

    pub(crate) fn summaries(&self) -> &Chunked<LedgerEntry> {
        &self.summaries
    }

    pub(crate) fn details(&self) -> &Chunked<LedgerEntry> {
        &self.details
    }

    /// Row `index` of the whole ledger (summaries first).
    pub(crate) fn get(&self, index: usize) -> Option<&LedgerEntry> {
        if index < self.summaries.len() {
            self.summaries.get(index)
        } else {
            self.details.get(index - self.summaries.len())
        }
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = &LedgerEntry> + '_ {
        self.summaries.iter().chain(self.details.iter())
    }

    pub(crate) fn to_vec(&self) -> Vec<LedgerEntry> {
        self.iter().cloned().collect()
    }

    pub(crate) fn push(&mut self, entry: LedgerEntry) {
        self.details.push(entry);
    }

    pub(crate) fn details_len(&self) -> usize {
        self.details.len()
    }

    pub(crate) fn truncate_details(&mut self, len: usize) {
        self.details.truncate(len);
    }

    /// Totals of the detail rows booked on or after `start_day`. Details are
    /// in booking (day) order, so only the requested days are read.
    pub(crate) fn totals_since(&self, start_day: u64) -> LedgerTotals {
        let mut totals = LedgerTotals::default();
        for entry in self.details.iter().rev().take_while(|e| e.day >= start_day) {
            if entry.amount >= 0 {
                totals.income += entry.amount as u64;
            } else {
                totals.expenses += entry.amount.unsigned_abs();
            }
        }
        totals.net = totals.income as i64 - totals.expenses as i64;
        totals
    }

    /// Merge every detail row booked on or before `cutoff` into its month's
    /// summary row. The cost is proportional to the rows merged now (plus the
    /// summary rows of the month they belong to), never the whole ledger.
    /// Merging day by day and merging once give the same rows.
    pub(crate) fn summarize_through(
        &mut self,
        cutoff: u64,
        days_per_month: u64,
    ) -> Result<(), EconomyError> {
        let mut group: Option<(u64, HashMap<SummaryKey, usize>)> = None;
        while self.details.first().is_some_and(|e| e.day <= cutoff) {
            let entry = self.details.pop_front().expect("checked first row");
            let entry_month = month(entry.day, days_per_month);
            if group.as_ref().map(|g| g.0) != Some(entry_month) {
                group = Some((entry_month, self.month_index(entry_month, days_per_month)));
            }
            let (_, index) = group.as_mut().expect("month index");
            let key = summary_key(&entry);
            match index.get(&key) {
                Some(&i) => {
                    let row = self.summaries.get_mut(i).expect("indexed summary");
                    row.amount = row
                        .amount
                        .checked_add(entry.amount)
                        .ok_or(EconomyError::Overflow)?;
                    row.day = entry.day;
                    row.balance = entry.balance;
                    let summary = row.summary.as_mut().expect("summary row");
                    summary.last_day = entry.day;
                    summary.count = summary.count.checked_add(1).ok_or(EconomyError::Overflow)?;
                }
                None => {
                    index.insert(key, self.summaries.len());
                    let day = entry.day;
                    self.summaries.push(LedgerEntry {
                        summary: Some(LedgerSummary {
                            first_day: day,
                            last_day: day,
                            count: 1,
                        }),
                        ..entry
                    });
                }
            }
        }
        Ok(())
    }

    /// Summary rows of `target` month (always the trailing ones).
    fn month_index(&self, target: u64, days_per_month: u64) -> HashMap<SummaryKey, usize> {
        let mut index = HashMap::new();
        for i in (0..self.summaries.len()).rev() {
            let row = self.summaries.get(i).expect("summary index");
            let first = row.summary.map_or(row.day, |s| s.first_day);
            if month(first, days_per_month) != target {
                break;
            }
            index.insert(summary_key(row), i);
        }
        index
    }
}

/// The detail rows' first day under the 90-day rule (1 before day 91).
#[cfg(test)]
pub(crate) fn first_detail_day(day: u64) -> u64 {
    day.saturating_sub(DETAIL_DAYS - 1).max(1)
}

/// Rows booked on or before this day are merged on `day` (0: none yet).
pub(crate) fn summary_cutoff(day: u64) -> u64 {
    day.saturating_sub(DETAIL_DAYS)
}

/// Structural checks of a ledger held by a state on `day` (the replay check
/// covers the rest): summary rows, the 90-day window, the running balance,
/// funds and lifetime gross totals. Returns `(gross_income, gross_expenses)`.
pub(crate) fn check(
    ledger: &Ledger,
    day: u64,
    days_per_month: u64,
    starting_funds: u64,
    funds: u64,
) -> Result<(u64, u64), EconomyError> {
    let mut income: u64 = 0;
    let mut expenses: u64 = 0;
    let mut add = |entry: &LedgerEntry| -> Result<(), EconomyError> {
        require(
            entry.amount != 0
                && (entry.amount > 0) == entry.category.income()
                && entry.amount.unsigned_abs() <= crate::MAX_MONEY
                && entry.balance <= crate::MAX_MONEY
                && !entry.description.trim().is_empty(),
            "invalid ledger row",
        )?;
        entry.region.validate()?;
        if entry.amount > 0 {
            income = income
                .checked_add(entry.amount as u64)
                .ok_or(EconomyError::Overflow)?;
        } else {
            expenses = expenses
                .checked_add(entry.amount.unsigned_abs())
                .ok_or(EconomyError::Overflow)?;
        }
        Ok(())
    };
    let cutoff = summary_cutoff(day);
    let mut previous_month = None;
    let mut keys = std::collections::HashSet::new();
    for row in ledger.summaries.iter() {
        let s = row
            .summary
            .ok_or_else(|| EconomyError::Invalid("summary row without a period".into()))?;
        let row_month = month(s.first_day, days_per_month);
        require(
            s.count > 0
                && s.first_day >= 1
                && s.first_day <= s.last_day
                && row.day == s.last_day
                && s.last_day <= cutoff
                && month(s.last_day, days_per_month) == row_month
                && row.amount.unsigned_abs() >= s.count
                && previous_month.is_none_or(|m| m <= row_month),
            "invalid ledger summary row",
        )?;
        if previous_month != Some(row_month) {
            keys.clear();
            previous_month = Some(row_month);
        }
        require(
            keys.insert(summary_key(row)),
            "duplicate ledger summary row",
        )?;
        add(row)?;
    }
    let mut previous: Option<&LedgerEntry> = None;
    for row in ledger.details.iter() {
        require(
            row.summary.is_none()
                && row.day > cutoff
                && row.day <= day
                && previous.is_none_or(|p| {
                    p.day <= row.day
                        && p.balance.checked_add_signed(row.amount) == Some(row.balance)
                }),
            "invalid ledger detail row, date or running balance",
        )?;
        add(row)?;
        previous = Some(row);
    }
    require(
        previous.is_none_or(|p| p.balance == funds)
            && starting_funds
                .checked_add(income)
                .and_then(|n| n.checked_sub(expenses))
                == Some(funds),
        "ledger rows differ from funds",
    )?;
    Ok((income, expenses))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(
        day: u64,
        category: LedgerCategory,
        text: &str,
        amount: i64,
        region: u32,
    ) -> LedgerEntry {
        LedgerEntry {
            day,
            category,
            description: text.into(),
            amount,
            balance: 0,
            region: LedgerRegion::region(region),
            summary: None,
        }
    }

    fn sample() -> Vec<LedgerEntry> {
        let mut rows = Vec::new();
        let mut balance = 1_000_000_u64;
        for day in 1..=200 {
            for (i, (category, text, amount, region)) in [
                (LedgerCategory::FuelAndRawMaterial, "鹹水", -111, 1),
                (LedgerCategory::Transport, "輸送", -2, 1),
                (LedgerCategory::Transport, "輸送", -3, 2),
                (LedgerCategory::Sale, "NaCl", 500, 1),
                (LedgerCategory::Disposal, "処分", -1, 3),
            ]
            .into_iter()
            .enumerate()
            {
                // Some keys appear only on some days (first appearance order).
                if (day + i as u64).is_multiple_of(3) && i > 2 {
                    continue;
                }
                let mut entry = row(day, category, text, amount - (day % 5) as i64, region);
                if entry.amount == 0 {
                    entry.amount = -1;
                }
                balance = balance.checked_add_signed(entry.amount).unwrap();
                entry.balance = balance;
                rows.push(entry);
            }
        }
        rows
    }

    #[test]
    fn merging_day_by_day_equals_merging_once_and_keeps_every_sum() {
        let rows = sample();
        let mut daily = Ledger::default();
        let mut by_day = rows.iter().peekable();
        for day in 1..=200 {
            while by_day.peek().is_some_and(|r| r.day == day) {
                daily.push(by_day.next().unwrap().clone());
            }
            daily.summarize_through(summary_cutoff(day), 30).unwrap();
        }
        let mut once = Ledger::from_parts(vec![], rows.clone());
        once.summarize_through(summary_cutoff(200), 30).unwrap();
        assert_eq!(daily, once);
        // Detail rows: days 111..=200; summaries for days 1..=110.
        assert!(once.details().iter().all(|r| r.day >= 111));
        assert_eq!(once.details().first().unwrap().day, first_detail_day(200));
        let sum = |l: &Ledger| l.iter().map(|r| r.amount).sum::<i64>();
        assert_eq!(sum(&once), rows.iter().map(|r| r.amount).sum::<i64>());
        assert_eq!(once.totals_since(181), {
            let mut l = Ledger::from_parts(vec![], rows.clone());
            l.summarize_through(0, 30).unwrap();
            l.totals_since(181)
        });
        // Months 0..=3 (days 1..=110: month 3 is cut on day 110).
        let summaries: Vec<_> = once.summaries().iter().cloned().collect();
        let months: Vec<u64> = summaries
            .iter()
            .map(|r| month(r.summary.unwrap().first_day, 30))
            .collect();
        assert!(months.windows(2).all(|w| w[0] <= w[1]));
        assert_eq!(*months.last().unwrap(), 3);
        let last = summaries.last().unwrap().summary.unwrap();
        assert!(last.last_day <= 110 && last.first_day >= 91);
        for s in &summaries {
            let period = s.summary.unwrap();
            let merged: Vec<_> = rows
                .iter()
                .filter(|r| {
                    r.day >= period.first_day
                        && r.day <= period.last_day
                        && summary_key(r) == summary_key(s)
                })
                .collect();
            assert_eq!(merged.len() as u64, period.count);
            assert_eq!(merged.iter().map(|r| r.amount).sum::<i64>(), s.amount);
            assert_eq!(merged.last().unwrap().balance, s.balance);
            assert_eq!(s.day, period.last_day);
        }
        let funds = rows.last().unwrap().balance;
        let starting = 1_000_000;
        check(&once, 200, 30, starting, funds).unwrap();
        check(&daily, 200, 30, starting, funds).unwrap();
        // The day before, day-110 rows would still be details.
        assert!(check(&once, 199, 30, starting, funds).is_err());
    }

    #[test]
    fn regions_destinations_and_directions_stay_apart() {
        let mut ledger = Ledger::default();
        let mut balance = 1000_u64;
        for (amount, region) in [
            (-1, LedgerRegion::region(2)),
            (-1, LedgerRegion::route(2, 3)),
            (-1, LedgerRegion::route(3, 2)),
            (-1, LedgerRegion::region(2)),
        ] {
            balance = balance.checked_add_signed(amount).unwrap();
            ledger.push(LedgerEntry {
                day: 5,
                category: LedgerCategory::Transport,
                description: "輸送".into(),
                amount,
                balance,
                region,
                summary: None,
            });
        }
        ledger.summarize_through(5, 30).unwrap();
        let counts: Vec<_> = ledger
            .summaries()
            .iter()
            .map(|r| (r.region, r.summary.unwrap().count))
            .collect();
        assert_eq!(
            counts,
            vec![
                (LedgerRegion::region(2), 2),
                (LedgerRegion::route(2, 3), 1),
                (LedgerRegion::route(3, 2), 1)
            ]
        );
    }
}
