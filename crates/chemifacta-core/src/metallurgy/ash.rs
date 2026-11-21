//! MET1d-2b: oxide analyses of coal and wood ash (data/metallurgy/
//! ash-oxides.toml, docs/process/MET1d-2b.md). The COALQUAL rows of the
//! regional coals are USGS measurements; the ash of USBM B510 coal No. 390
//! and of the pine wood are provisional stand-ins (Wu et al. 2022, Gutierrez
//! et al. 2022, CC BY 4.0). A lot takes the analysis of its sample through
//! [`super::lot::Lot::with_ash`]; samples not listed keep their whole ash
//! unresolved (poplar wood, the TP 140 and RI 7561 coals).

use std::{collections::BTreeMap, sync::OnceLock};

use serde::Deserialize;

use super::{Error, lot::AshAnalysis};

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct AshData {
    schema_version: u32,
    extraction_sha256: BTreeMap<String, String>,
    ash: Vec<AshRow>,
    comparison: Vec<ComparisonRow>,
}

/// One printed ash analysis.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AshRow {
    pub sample: String,
    pub material: String,
    pub source: String,
    pub locator: String,
    pub analysed: String,
    pub proxy: bool,
    pub basis: String,
    pub percent: BTreeMap<String, f64>,
    /// COALQUAL qualifiers ("o": oxide computed from the element value,
    /// "s": SO3 reported from the ash sulfur).
    pub qualifiers: BTreeMap<String, String>,
}

/// A printed analysis kept only for comparison (no lot takes it).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ComparisonRow {
    pub sample: String,
    pub source: String,
    pub locator: String,
    pub percent: BTreeMap<String, f64>,
}

impl AshRow {
    pub fn analysis(&self) -> AshAnalysis {
        AshAnalysis {
            sample: self.sample.clone(),
            analysed: self.analysed.clone(),
            source: self.source.clone(),
            proxy: self.proxy,
            percent: self.percent.clone(),
        }
    }
}

fn data() -> Result<&'static AshData, Error> {
    static DATA: OnceLock<Result<AshData, Error>> = OnceLock::new();
    DATA.get_or_init(|| {
        let d: AshData =
            toml::from_str(include_str!("../../../../data/metallurgy/ash-oxides.toml"))
                .map_err(|e| Error::Data(e.to_string()))?;
        let ledger = crate::ledger::Ledger::builtin().map_err(|e| Error::Data(e.to_string()))?;
        let cleared = |id: &str| {
            ledger
                .sources()
                .any(|s| s.id == id && s.permission == crate::ledger::Permission::Cleared)
        };
        let mut seen = std::collections::BTreeSet::new();
        for row in &d.ash {
            row.analysis().validate()?;
            if !matches!(row.material.as_str(), "coal" | "wood")
                || !seen.insert(row.sample.clone())
                || !cleared(&row.source)
                || row.locator.is_empty()
                || row.basis.is_empty()
                || row.qualifiers.keys().any(|k| !row.percent.contains_key(k))
            {
                return Err(Error::Data(format!("ash analysis {}", row.sample)));
            }
        }
        if d.schema_version != 1
            || d.extraction_sha256.values().any(|h| h.len() != 64)
            || d.comparison.iter().any(|c| !cleared(&c.source))
        {
            return Err(Error::Data("ash data".into()));
        }
        Ok(d)
    })
    .as_ref()
    .map_err(Clone::clone)
}

/// Every printed ash analysis that lots may take.
pub fn rows() -> Result<&'static [AshRow], Error> {
    Ok(&data()?.ash)
}

/// Analyses kept for comparison only.
pub fn comparisons() -> Result<&'static [ComparisonRow], Error> {
    Ok(&data()?.comparison)
}

/// The ash analysis of a sample (COALQUAL id, B510 sample or wood sample),
/// None when the source reports none and no stand-in was decided.
pub fn for_sample(sample: &str) -> Result<Option<AshAnalysis>, Error> {
    Ok(data()?
        .ash
        .iter()
        .find(|r| r.sample == sample)
        .map(AshRow::analysis))
}
