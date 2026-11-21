//! MET1b-2: the raw coal of a region's coal deposits (MET1b-2a decision 2).
//!
//! Each coal deposit consists of one or more seams (provisional shares);
//! each seam is one measured USGS COALQUAL v3.0 row, chosen from a short
//! candidate list by the region's seed (data/world/coal-coalqual.toml). A
//! run-of-mine lot is the share-weighted mixture of the seams' analyses (a
//! seam-preserving mixture, never independently randomized fractions).
//! Nothing here is saved: it is a pure function of the generation rule, the
//! seed and the bundled data, so saves from before MET1b-2 keep their bytes
//! and read the same coal. The legacy C + SiO2 stock of the deposit remains
//! the bookkeeping of the existing plants' purchases (MET1a decision 1).
//!
//! MET1d decision 2: a seam may instead be the coal of a measured 900 C
//! pilot carbonization (`pilot_sample`, USBM B510): region 3's main seam is
//! B510 coal No. 390, so that its coal can be coked. A seam's analysis is
//! still derived (old saves read the new seam: the coordinator's decision);
//! lots already dug keep the analysis they were dug with.

use std::{collections::BTreeMap, sync::OnceLock};

use chemifacta_core::{
    element::ElementTable,
    formula::Formula,
    metallurgy::{
        ash, carbonization,
        lot::{AshAnalysis, CoalAnalysis, Lot},
    },
};
use serde::Deserialize;

use crate::{DepositId, Mineral, Region, RegionKind, WorldError, generation::mix};

pub const COALQUAL_SOURCE: &str = "usgs-coalqual-v3";

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct CoalData {
    schema_version: u32,
    source: String,
    basis: String,
    seams: Vec<SeamSet>,
    extraction_sha256: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct SeamSet {
    region_kind: RegionKind,
    mineral: String,
    seam: String,
    share_ppm: u32,
    selection: String,
    /// MET1d: the seam is this USBM B510 coal (no COALQUAL rows).
    #[serde(default)]
    pilot_sample: Option<String>,
    #[serde(default)]
    query: String,
    #[serde(default)]
    criterion: String,
    #[serde(default)]
    eligible_rows: u32,
    #[serde(default)]
    extraction: Vec<String>,
    #[serde(default)]
    rows: Vec<CoalQualRow>,
}

/// One COALQUAL v3.0 row: as received, percent; H and O exclude moisture.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CoalQualRow {
    pub sample_id: String,
    pub state: String,
    pub county: String,
    pub formation: String,
    pub bed: String,
    pub region: String,
    pub collector: String,
    pub analytical_lab: String,
    pub sample_type: String,
    pub submit_date: String,
    pub apparent_rank: String,
    pub moisture: f64,
    pub volatile_matter: f64,
    pub fixed_carbon: f64,
    pub ash: f64,
    pub hydrogen: f64,
    pub carbon: f64,
    pub nitrogen: f64,
    pub oxygen: f64,
    pub sulfur: f64,
    #[serde(default)]
    pub pyritic_sulfur: Option<f64>,
    #[serde(default)]
    pub sulfate_sulfur: Option<f64>,
    #[serde(default)]
    pub organic_sulfur: Option<f64>,
    #[serde(default)]
    pub free_swelling_index: Option<f64>,
    #[serde(default)]
    pub btu_per_lb: Option<f64>,
}

/// Where a seam's analysis comes from.
#[derive(Debug, Clone, PartialEq)]
pub enum SeamSource {
    /// One measured COALQUAL v3.0 row (MET1b-2).
    CoalQual(Box<CoalQualRow>),
    /// The coal of a USBM B510 900 C pilot test, by its sample id (MET1d).
    Pilot(String),
}

/// A seam of a coal deposit with its share of the deposit's coal.
#[derive(Debug, Clone, PartialEq)]
pub struct CoalSeam {
    /// Stable code ("main", "pyritic_bench").
    pub seam: String,
    pub share_ppm: u32,
    pub source: SeamSource,
}

impl CoalSeam {
    /// The COALQUAL row of the seam (None for a B510 pilot coal).
    pub fn row(&self) -> Option<&CoalQualRow> {
        match &self.source {
            SeamSource::CoalQual(row) => Some(row),
            SeamSource::Pilot(_) => None,
        }
    }

    /// Sample id of the seam's analysis.
    pub fn sample_id(&self) -> &str {
        match &self.source {
            SeamSource::CoalQual(row) => &row.sample_id,
            SeamSource::Pilot(sample) => sample,
        }
    }

    /// MET1d-2b: the oxide analysis of the seam's ash (the COALQUAL row's
    /// Oxides report, or the provisional stand-in of B510 coal No. 390); None
    /// when no analysis was decided.
    pub fn ash_analysis(&self) -> Result<Option<AshAnalysis>, WorldError> {
        ash::for_sample(self.sample_id()).map_err(|e| WorldError::Invalid(e.to_string()))
    }

    /// The seam's analysis in the USBM convention (H and O include the
    /// moisture). A pilot coal's analysis is the B510 entry's own, so a lot of
    /// it matches the 900 C pilot test exactly.
    pub fn analysis(&self, elements: &ElementTable) -> Result<CoalAnalysis, WorldError> {
        match &self.source {
            SeamSource::CoalQual(row) => row.analysis(elements),
            SeamSource::Pilot(sample) => pilot_analysis(sample),
        }
    }
}

fn pilot_analysis(sample: &str) -> Result<CoalAnalysis, WorldError> {
    let entry = carbonization::pilot()
        .map_err(|e| WorldError::Invalid(e.to_string()))?
        .entries
        .iter()
        .find(|e| e.sample == sample && e.usable)
        .ok_or_else(|| WorldError::Invalid(format!("pilot coal {sample}")))?;
    let a = entry.analysis();
    a.validate()
        .map_err(|e| WorldError::Invalid(e.to_string()))?;
    Ok(a)
}

fn data() -> Result<&'static CoalData, WorldError> {
    static D: OnceLock<Result<CoalData, String>> = OnceLock::new();
    D.get_or_init(|| {
        let d: CoalData = toml::from_str(include_str!("../../../data/world/coal-coalqual.toml"))
            .map_err(|e| e.to_string())?;
        if d.schema_version != 1 || d.source != COALQUAL_SOURCE || d.basis.is_empty() {
            return Err("coal data schema".into());
        }
        for kind in RegionKind::ALL {
            let sets: Vec<_> = d.seams.iter().filter(|s| s.region_kind == kind).collect();
            let shares: u64 = sets.iter().map(|s| u64::from(s.share_ppm)).sum();
            if !sets.is_empty() && shares != 1_000_000 {
                return Err(format!("coal seam shares of {}", kind.code()));
            }
            for s in sets {
                if let Some(sample) = &s.pilot_sample {
                    if s.mineral != "coal"
                        || !s.rows.is_empty()
                        || s.selection.is_empty()
                        || pilot_analysis(sample).is_err()
                    {
                        return Err(format!("coal seam set {} {}", kind.code(), s.seam));
                    }
                    continue;
                }
                if s.mineral != "coal"
                    || s.rows.is_empty()
                    || s.query.is_empty()
                    || s.selection.is_empty()
                    || s.criterion.is_empty()
                    || s.eligible_rows < s.rows.len() as u32
                    || s.extraction
                        .iter()
                        .any(|f| !d.extraction_sha256.contains_key(f))
                {
                    return Err(format!("coal seam set {} {}", kind.code(), s.seam));
                }
            }
        }
        Ok(d)
    })
    .as_ref()
    .map_err(|e| WorldError::Invalid(e.clone()))
}

impl CoalQualRow {
    /// The analysis in the USBM convention of the metallurgy lots (ultimate
    /// H and O include the moisture), mass fractions.
    pub fn analysis(&self, elements: &ElementTable) -> Result<CoalAnalysis, WorldError> {
        let mass = |f: &str| -> Result<f64, WorldError> {
            Formula::parse(f, elements)
                .map_err(|e| WorldError::Invalid(e.to_string()))?
                .molar_mass(elements)
                .map(|m| m.0)
                .map_err(|e| WorldError::Invalid(e.to_string()))
        };
        let water = mass("H2O")?;
        let m = self.moisture / 100.0;
        let a = CoalAnalysis {
            sample: format!("coalqual:{}", self.sample_id),
            moisture: m,
            volatile_matter: self.volatile_matter / 100.0,
            fixed_carbon: self.fixed_carbon / 100.0,
            ash: self.ash / 100.0,
            carbon: self.carbon / 100.0,
            hydrogen: self.hydrogen / 100.0 + m * 2.0 * mass("H")? / water,
            oxygen: self.oxygen / 100.0 + m * mass("O")? / water,
            nitrogen: self.nitrogen / 100.0,
            sulfur: self.sulfur / 100.0,
            calorific_value_cal_per_g: self.btu_per_lb.map(|b| b / 1.8),
            source: format!("{COALQUAL_SOURCE}: sample {}", self.sample_id),
        };
        a.validate()
            .map_err(|e| WorldError::Invalid(e.to_string()))?;
        Ok(a)
    }
}

impl Region {
    /// The seams of a coal deposit (empty for other deposits and for region
    /// kinds without coal data). Deterministic in kind, seed and deposit.
    pub fn coal_seams(&self, deposit: DepositId) -> Result<Vec<CoalSeam>, WorldError> {
        let d = self
            .truth
            .deposits
            .iter()
            .find(|d| d.id == deposit)
            .ok_or(WorldError::Missing("deposit"))?;
        if d.mineral != Mineral::Coal {
            return Ok(Vec::new());
        }
        let kind = self.truth.kind;
        let mut out = Vec::new();
        for (i, s) in data()?
            .seams
            .iter()
            .filter(|s| s.region_kind == kind)
            .enumerate()
        {
            // The index counts every seam set of the kind, so a pilot seam
            // leaves the picks of the other seams as they were.
            let source = match &s.pilot_sample {
                Some(sample) => SeamSource::Pilot(sample.clone()),
                None => {
                    let pick =
                        mix(self.truth.seed ^ 0x434f_414c_5345_414d ^ (deposit.0 << 8) ^ i as u64)
                            % s.rows.len() as u64;
                    SeamSource::CoalQual(Box::new(s.rows[pick as usize].clone()))
                }
            };
            out.push(CoalSeam {
                seam: s.seam.clone(),
                share_ppm: s.share_ppm,
                source,
            });
        }
        Ok(out)
    }

    /// Run-of-mine analysis of a coal deposit: the share-weighted mixture of
    /// its seams (same basis for every item). None for other deposits.
    pub fn coal_analysis(
        &self,
        deposit: DepositId,
        elements: &ElementTable,
    ) -> Result<Option<CoalAnalysis>, WorldError> {
        let seams = self.coal_seams(deposit)?;
        if seams.is_empty() {
            return Ok(None);
        }
        if seams.len() == 1 {
            return seams[0].analysis(elements).map(Some);
        }
        let mut mixed = CoalAnalysis {
            sample: format!(
                "coalqual:{}",
                seams
                    .iter()
                    .map(|s| s.sample_id())
                    .collect::<Vec<_>>()
                    .join("+")
            ),
            moisture: 0.0,
            volatile_matter: 0.0,
            fixed_carbon: 0.0,
            ash: 0.0,
            carbon: 0.0,
            hydrogen: 0.0,
            oxygen: 0.0,
            nitrogen: 0.0,
            sulfur: 0.0,
            calorific_value_cal_per_g: Some(0.0),
            source: format!(
                "{COALQUAL_SOURCE}: seam mixture {}",
                seams
                    .iter()
                    .map(|s| format!("{} {} ppm", s.sample_id(), s.share_ppm))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        };
        for s in &seams {
            let a = s.analysis(elements)?;
            let w = f64::from(s.share_ppm) / 1e6;
            mixed.moisture += w * a.moisture;
            mixed.volatile_matter += w * a.volatile_matter;
            mixed.fixed_carbon += w * a.fixed_carbon;
            mixed.ash += w * a.ash;
            mixed.carbon += w * a.carbon;
            mixed.hydrogen += w * a.hydrogen;
            mixed.oxygen += w * a.oxygen;
            mixed.nitrogen += w * a.nitrogen;
            mixed.sulfur += w * a.sulfur;
            mixed.calorific_value_cal_per_g =
                match (mixed.calorific_value_cal_per_g, a.calorific_value_cal_per_g) {
                    (Some(x), Some(y)) => Some(x + w * y),
                    _ => None,
                };
        }
        mixed
            .validate()
            .map_err(|e| WorldError::Invalid(e.to_string()))?;
        Ok(Some(mixed))
    }

    /// MET1d-2b: the ash analysis of a coal deposit's run-of-mine coal: one
    /// seam's own, or the seams' analyses weighted by each seam's ash mass
    /// (share x ash fraction); a seam without one adds to the unknown
    /// remainder. Derived like the coal analysis (nothing saved).
    pub fn coal_ash(
        &self,
        deposit: DepositId,
        elements: &ElementTable,
    ) -> Result<Option<AshAnalysis>, WorldError> {
        let seams = self.coal_seams(deposit)?;
        if seams.len() == 1 {
            return seams[0].ash_analysis();
        }
        let mut parts = Vec::new();
        for s in &seams {
            let w = f64::from(s.share_ppm) / 1e6 * s.analysis(elements)?.ash;
            parts.push((w, s.ash_analysis()?));
        }
        let refs: Vec<(f64, Option<&AshAnalysis>)> =
            parts.iter().map(|(w, a)| (*w, a.as_ref())).collect();
        Ok(AshAnalysis::mixed(&refs))
    }
}

/// MET1d-2b: a coal lot of nominal `mass_kg` with its ash split by `ash`
/// (the whole ash unresolved when None).
pub fn coal_lot(
    analysis: &CoalAnalysis,
    ash: Option<&AshAnalysis>,
    mass_kg: f64,
    elements: &ElementTable,
) -> Result<Lot, WorldError> {
    let invalid = |e: chemifacta_core::metallurgy::Error| WorldError::Invalid(e.to_string());
    let lot = Lot::coal(analysis, mass_kg, elements).map_err(invalid)?;
    match ash {
        Some(a) => lot.with_ash(a, elements).map_err(invalid),
        None => Ok(lot),
    }
}
