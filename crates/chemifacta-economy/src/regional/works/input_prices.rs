//! ECON3c.1: the prices the works read from the merchants that ECON3c moved to
//! the base era (docs/process/ECON3.md 14, 15): black powder and dynamite, the
//! rubber works' sulphur, the cellulose works' sulphur, glycerin and bluestone,
//! and the FERM2 merchants' chemicals. The table is copied into the region's
//! save when the first works is built there; a region that already had works
//! without a table (an older save) keeps the earlier prices, which are kept
//! here, so its days replay byte for byte.
//!
//! ECON4 (docs/process/ECON4.md) moved the later wares to their cost at the
//! base era's prices. A table carries its version: one copied before ECON4 (and
//! the earlier prices) keeps the values of before, also for a code it lacks.
//!
//! ECON4c (version 2) priced the four wares that were still under their feeds,
//! and gave the later wares a player can make a yearly limit a city
//! (`annual_cap_kg`; a table without it has no limit).
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::cellulose::{CUSO4_REAGENT, CelluloseWorksSettings, GLUCOSE_REAGENT, ZNSO4_REAGENT};
use super::explosives::{ExplosiveKind, ExplosivesSettings};
use super::ferm::FermWorksSettings;
use super::resin_own::{BLEACHING_POWDER_REAGENT, GLYCERIN_REAGENT, SULFUR_REAGENT};
use super::rubber::RubberWorksSettings;
use super::*;

/// The version of the table the data's prices make now (ECON4c).
const VERSION: u8 = 2;

/// What the merchants asked before ECON4 for the chemicals it moved.
const BEFORE_ECON4: [(&str, f64); 6] = [
    ("acetic_anhydride", 8.0),
    ("alumina", 8.82),
    ("aluminium_fluoride", 4.43),
    ("aniline", 6.0),
    ("cryolite", 2.95),
    ("hydrochloric_acid", 0.8),
];

/// What the merchants asked before ECON4c for the chemicals it moved: the
/// FERM2 and ADV1e merchants', and the cellulose works' reagents.
const BEFORE_ECON4C: [(&str, f64); 2] = [("bleaching_powder", 10.0), ("chlorine", 3.0)];
const CELLULOSE_BEFORE_ECON4C: [(&str, f64); 3] = [
    (BLEACHING_POWDER_REAGENT, 10.0),
    (ZNSO4_REAGENT, 10.2),
    (GLUCOSE_REAGENT, 12.0),
];

fn is_zero(version: &u8) -> bool {
    *version == 0
}

/// The merchants' prices a region's works use, silver a kg.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorksInputPrices {
    pub black_powder: f64,
    pub dynamite: f64,
    pub rubber_sulfur: f64,
    pub cellulose_sulfur: f64,
    pub cellulose_glycerin: f64,
    pub cellulose_cuso4: f64,
    /// FERM2 and ADV1e merchants by code (`ferm2_merchant` of the data).
    pub ferm2: BTreeMap<String, f64>,
    /// 0 for a table copied before ECON4 (absent from its save), 1 before
    /// ECON4c, 2 now.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub version: u8,
    /// ECON4c: the kg a city's merchants can bring in a year, by code. A code
    /// without one, and a table from before, has no limit.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub annual_cap_kg: BTreeMap<String, f64>,
    /// ECON4d: the day's prices of the three basic chemicals against the base
    /// era's, which the later wares follow (price-links.toml). Not saved: the
    /// region keeps it and `input_prices()` sets it. None: not linked.
    #[serde(skip)]
    pub index: Option<crate::BasicIndex>,
}

impl WorksInputPrices {
    /// The prices of the data files now (a new game).
    pub fn current() -> Result<Self> {
        let explosives = ExplosivesSettings::bundled()?;
        let cellulose = CelluloseWorksSettings::bundled()?;
        Ok(Self {
            black_powder: explosives.price_per_kg(ExplosiveKind::BlackPowder),
            dynamite: explosives.price_per_kg(ExplosiveKind::Dynamite),
            rubber_sulfur: RubberWorksSettings::bundled()?.inputs.sulfur_silver_per_kg,
            cellulose_sulfur: cellulose.price(SULFUR_REAGENT),
            cellulose_glycerin: cellulose.price(GLYCERIN_REAGENT),
            cellulose_cuso4: cellulose.price(CUSO4_REAGENT),
            ferm2: FermWorksSettings::bundled()?.ferm2_merchant.clone(),
            version: VERSION,
            annual_cap_kg: FermWorksSettings::bundled()?
                .ferm2_merchant_annual_cap_kg
                .clone(),
            index: None,
        })
    }

    /// The prices before ECON3c (1900 prices at the gold parity, the sulphur
    /// of 1861, the glycerin and bluestone of the cellulose works' sources):
    /// what a region with works but no table was running on.
    pub fn earlier() -> Result<Self> {
        let mut prices = Self::current()?;
        prices.version = 0;
        prices.annual_cap_kg.clear();
        for (code, price) in BEFORE_ECON4.into_iter().chain(BEFORE_ECON4C) {
            prices.ferm2.insert(code.to_owned(), price);
        }
        prices.black_powder = 14.4;
        prices.dynamite = 34.8;
        prices.rubber_sulfur = 6.3;
        prices.cellulose_sulfur = 6.3;
        prices.cellulose_glycerin = 34.4;
        prices.cellulose_cuso4 = 20.2;
        for (code, price) in [
            ("sodium_hydroxide", 2.5),
            ("bleaching_powder", 1.5),
            ("ethanol_90", 16.0),
            ("lime", 0.5),
            ("salt", 0.3),
        ] {
            prices.ferm2.insert(code.to_owned(), price);
        }
        Ok(prices)
    }

    pub fn explosive(&self, kind: ExplosiveKind) -> f64 {
        match kind {
            ExplosiveKind::BlackPowder => self.black_powder,
            ExplosiveKind::Dynamite => self.dynamite,
        }
    }

    /// A FERM2 or ADV1e merchant's chemical (the oil of vitriol is the resin
    /// works' price, as in `FermWorksSettings::ferm2_price`).
    pub fn ferm2_price(&self, code: &str) -> Result<f64> {
        Ok(crate::linked_price(
            code,
            self.ferm2_base_price(code)?,
            self.index,
        ))
    }

    /// `ferm2_price` before the day's basic chemicals (the base era's).
    fn ferm2_base_price(&self, code: &str) -> Result<f64> {
        if code == "soda_ash" {
            return Ok(ResinWorksSettings::bundled()?
                .merchant
                .soda_ash_silver_per_kg);
        }
        if code == "sulfuric_acid" {
            return Ok(ResinWorksSettings::bundled()?
                .merchant
                .sulfuric_acid_silver_per_kg);
        }
        // A region that captured its table before a merchant's code existed (ELEC4-3's alumina,
        // cryolite, aluminium fluoride and carbon anode) reads the price of the code when it was
        // added: the value before ECON4 (or ECON4c) if the table is older than it,
        // else the data's.
        let before = || {
            let econ4 = BEFORE_ECON4.iter().filter(|_| self.version == 0);
            let econ4c = BEFORE_ECON4C.iter().filter(|_| self.version < 2);
            econ4
                .chain(econ4c)
                .find(|(c, _)| *c == code)
                .map(|(_, price)| *price)
        };
        match self.ferm2.get(code).copied().or_else(before) {
            Some(price) => Ok(price),
            None => FermWorksSettings::bundled()?
                .ferm2_merchant
                .get(code)
                .copied()
                .ok_or_else(|| error(format!("no price for the merchant's {code}"))),
        }
    }

    /// What a kg of a solution holding `content` of the chemical costs against
    /// the chemical's price. ECON4's prices are of the chemical itself; before,
    /// the price was asked for the kg as delivered.
    pub fn content_share(&self, content: f64) -> f64 {
        if self.version == 0 { 1.0 } else { content }
    }

    /// The cellulose works' reagent price: the three ECON3c moved come from the
    /// table, the three ECON4c moved from the data or what they were before,
    /// the others from the data.
    pub fn cellulose_price(&self, settings: &CelluloseWorksSettings, reagent: &str) -> f64 {
        crate::linked_price(
            reagent,
            self.cellulose_base_price(settings, reagent),
            self.index,
        )
    }

    fn cellulose_base_price(&self, settings: &CelluloseWorksSettings, reagent: &str) -> f64 {
        if self.version < 2
            && let Some((_, price)) = CELLULOSE_BEFORE_ECON4C
                .iter()
                .find(|(code, _)| *code == reagent)
        {
            return *price;
        }
        match reagent {
            SULFUR_REAGENT => self.cellulose_sulfur,
            GLYCERIN_REAGENT => self.cellulose_glycerin,
            CUSO4_REAGENT => self.cellulose_cuso4,
            _ => settings.price(reagent),
        }
    }
}

/// ECON4c: the days of the merchants' year, counted from the first day (as the
/// outside supply of sulfuric acid).
pub const DAYS_PER_YEAR: u64 = 365;

/// ECON4c: what a city's merchants have brought in one year of the wares with a
/// yearly limit, µg by code.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MerchantYear {
    pub year: u64,
    pub bought_ug: BTreeMap<String, u64>,
}

fn year_of(day: u64) -> u64 {
    day.saturating_sub(1) / DAYS_PER_YEAR
}

fn micrograms(kg: f64) -> u64 {
    (kg * 1e9).round() as u64
}

impl RegionalIndustry {
    /// ECON4c: the kg of `code` the city's merchants can still bring in the
    /// year of `day`; None when they bring any amount.
    pub fn merchant_left_kg(&self, code: &str, day: u64) -> Result<Option<f64>> {
        let Some(cap) = self.input_prices()?.annual_cap_kg.get(code).copied() else {
            return Ok(None);
        };
        let bought = self
            .merchant_year
            .as_ref()
            .filter(|y| y.year == year_of(day))
            .and_then(|y| y.bought_ug.get(code))
            .copied()
            .unwrap_or(0);
        Ok(Some(micrograms(cap).saturating_sub(bought) as f64 / 1e9))
    }

    /// ECON4c: a day's merchants' wares come out of the year's.
    pub(super) fn record_merchant_year(
        &mut self,
        day: u64,
        merchants: &[(&'static str, f64)],
    ) -> Result<()> {
        let caps = self.input_prices()?.annual_cap_kg;
        let year = year_of(day);
        for (code, kg) in merchants {
            let Some(cap) = caps.get(*code) else {
                continue;
            };
            let state = self.merchant_year.get_or_insert_with(|| MerchantYear {
                year,
                bought_ug: BTreeMap::new(),
            });
            if state.year != year {
                state.year = year;
                state.bought_ug.clear();
            }
            let bought = state.bought_ug.entry((*code).to_owned()).or_default();
            *bought = bought.saturating_add(micrograms(*kg)).min(micrograms(*cap));
        }
        Ok(())
    }
}
