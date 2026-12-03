//! ECON2b-1 (docs/design/econ2-merchant-prices.md): what the works buy from
//! their city's merchant chemical markets (sulfuric acid and ammonia). Salt,
//! nitre, limestone and the rest keep their prices.
use super::*;
use crate::{MerchantBook, MerchantChemical};

/// The merchant chemical a feed buys from its city, if any.
pub(super) fn feed_chemical(feed: &Feed) -> Option<MerchantChemical> {
    if feed.source.origin != Origin::Public {
        return None;
    }
    match feed.material {
        Material::SulfuricAcid => Some(MerchantChemical::SulfuricAcid),
        Material::Ammonia => Some(MerchantChemical::Ammonia),
        _ => None,
    }
}

/// The chemical's own mass in a lot, µg (the merchant's acid and ammonia
/// lots hold it pure).
pub(super) fn chemical_micrograms(stock: &Stock, chemical: MerchantChemical) -> Result<u64> {
    let total = stock
        .entries()
        .iter()
        .filter(|(c, _)| chemical.is_formula(c.formula()))
        .map(|(_, m)| m.0)
        .sum::<u128>();
    u64::try_from(total).map_err(error)
}

/// One lot of a merchant chemical a works buys, priced.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct ChemicalPurchase {
    pub chemical: MerchantChemical,
    pub micrograms: u64,
    /// Whole silver (rounded up, as every purchase).
    pub silver: u64,
    /// The market's price of the lot before that rounding, µsilver.
    pub quoted_microsilver: u64,
    /// The part the outside supply met.
    pub outside_micrograms: u64,
}

/// `lot` of `chemical` bought next in `book` (the book is unchanged).
pub(super) fn price_lot(
    book: &MerchantBook,
    chemical: MerchantChemical,
    lot: &Stock,
) -> Result<ChemicalPurchase> {
    let micrograms = chemical_micrograms(lot, chemical)?;
    ensure(micrograms > 0, "merchant lot without its chemical")?;
    let quote = book
        .take_quote(chemical, micrograms as f64 / 1e9)
        .map_err(RegionalError::Economy)?;
    Ok(ChemicalPurchase {
        chemical,
        micrograms,
        silver: charge_value(quote.silver)?,
        quoted_microsilver: (quote.silver * 1e6).round() as u64,
        outside_micrograms: ((quote.outside_kg * 1e9).round() as u64).min(micrograms),
    })
}

/// A works' latest day of buying one merchant chemical (for the screens:
/// the average price and the share the outside supply met).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MerchantRecord {
    pub day: u64,
    pub micrograms: u64,
    pub silver: u64,
    pub outside_micrograms: u64,
    /// The lots' prices before each was rounded up to whole silver, µsilver
    /// (0: a record from before it was kept).
    #[serde(default, skip_serializing_if = "is_zero_microsilver")]
    pub quoted_microsilver: u64,
}

fn is_zero_microsilver(v: &u64) -> bool {
    *v == 0
}

impl MerchantRecord {
    /// The average price that day, silver per kg of the pure substance,
    /// before the lots' silver was rounded up (ECON2b-2; a record without it
    /// gives the silver paid per kg).
    pub fn silver_per_kg(&self) -> f64 {
        let silver = match self.quoted_microsilver {
            0 => self.silver as f64,
            quoted => quoted as f64 / 1e6,
        };
        silver / (self.micrograms as f64 / 1e9)
    }

    pub fn outside_share(&self) -> f64 {
        self.outside_micrograms as f64 / self.micrograms as f64
    }

    pub(super) fn is_valid(&self) -> bool {
        // The rounded silver is never below the prices it rounded up (but
        // for the µsilver each of them was rounded to).
        self.micrograms > 0
            && self.outside_micrograms <= self.micrograms
            && self.quoted_microsilver
                <= self.silver.saturating_mul(1_000_000).saturating_add(1_000)
    }
}

impl Factory {
    /// Add a purchase to the day's record (a new day starts a new one).
    pub(super) fn record_purchase(&mut self, day: u64, purchase: ChemicalPurchase) -> Result<()> {
        let record = self
            .merchant_last
            .entry(purchase.chemical)
            .or_insert(MerchantRecord {
                day,
                micrograms: 0,
                silver: 0,
                outside_micrograms: 0,
                quoted_microsilver: 0,
            });
        if record.day != day {
            *record = MerchantRecord {
                day,
                micrograms: 0,
                silver: 0,
                outside_micrograms: 0,
                quoted_microsilver: 0,
            };
        }
        let add = |a: u64, b: u64| a.checked_add(b).ok_or_else(|| error("purchase overflow"));
        record.micrograms = add(record.micrograms, purchase.micrograms)?;
        record.silver = add(record.silver, purchase.silver)?;
        record.outside_micrograms = add(record.outside_micrograms, purchase.outside_micrograms)?;
        record.quoted_microsilver = add(record.quoted_microsilver, purchase.quoted_microsilver)?;
        Ok(())
    }

    /// The average price per kg of `chemical` on the works' latest day of
    /// buying it (None: it has bought none from the market yet).
    pub fn merchant_price_paid(&self, chemical: MerchantChemical) -> Option<f64> {
        self.merchant_last
            .get(&chemical)
            .map(MerchantRecord::silver_per_kg)
    }
}

/// A quote's merchant purchases: each merchant acid or ammonia port priced
/// in turn after the city's works have bought (the book `prices` carries),
/// the day's cost of each port. A merchant acid port keeps the mean price on
/// its feed for the screens. A works that would take own acid (`own_acid`)
/// buys none.
pub(super) fn quote_feeds(
    feeds: &mut [Feed],
    book: &MerchantBook,
    own_acid: bool,
) -> Result<BTreeMap<String, u64>> {
    let mut book = book.clone();
    let mut costs = BTreeMap::new();
    for feed in feeds {
        let Some(chemical) = feed_chemical(feed) else {
            continue;
        };
        let purchase = price_lot(&book, chemical, &feed.daily_stock)?;
        let kg = purchase.micrograms as f64 / 1e9;
        let lot = if own_acid && chemical == MerchantChemical::SulfuricAcid {
            book.quote(chemical, kg)
        } else {
            book.buy(chemical, kg)
        }
        .map_err(error)?;
        if chemical == MerchantChemical::SulfuricAcid {
            feed.silver_per_kg = Some(lot.silver_per_kg);
        }
        costs.insert(feed.port.clone(), purchase.silver);
    }
    Ok(costs)
}
