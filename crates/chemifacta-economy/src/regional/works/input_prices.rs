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
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::cellulose::{CUSO4_REAGENT, CelluloseWorksSettings};
use super::explosives::{ExplosiveKind, ExplosivesSettings};
use super::ferm::FermWorksSettings;
use super::resin_own::{GLYCERIN_REAGENT, SULFUR_REAGENT};
use super::rubber::RubberWorksSettings;
use super::*;

/// The version of the table the data's prices make now (ECON4).
const VERSION: u8 = 1;

/// What the merchants asked before ECON4 for the chemicals it moved.
const BEFORE_ECON4: [(&str, f64); 6] = [
    ("acetic_anhydride", 8.0),
    ("alumina", 8.82),
    ("aluminium_fluoride", 4.43),
    ("aniline", 6.0),
    ("cryolite", 2.95),
    ("hydrochloric_acid", 0.8),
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
    /// 0 for a table copied before ECON4 (absent from its save), 1 now.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub version: u8,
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
        })
    }

    /// The prices before ECON3c (1900 prices at the gold parity, the sulphur
    /// of 1861, the glycerin and bluestone of the cellulose works' sources):
    /// what a region with works but no table was running on.
    pub fn earlier() -> Result<Self> {
        let mut prices = Self::current()?;
        prices.version = 0;
        for (code, price) in BEFORE_ECON4 {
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
        // added: the value before ECON4 if the table is older than ECON4, else the data's.
        let before = || {
            BEFORE_ECON4
                .iter()
                .find(|(c, _)| self.version == 0 && *c == code)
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

    /// The cellulose works' reagent price: the three that moved come from the
    /// table, the others from the data.
    pub fn cellulose_price(&self, settings: &CelluloseWorksSettings, reagent: &str) -> f64 {
        match reagent {
            SULFUR_REAGENT => self.cellulose_sulfur,
            GLYCERIN_REAGENT => self.cellulose_glycerin,
            CUSO4_REAGENT => self.cellulose_cuso4,
            _ => settings.price(reagent),
        }
    }
}
