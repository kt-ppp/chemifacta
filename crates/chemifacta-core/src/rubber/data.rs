//! The POLY1b data: numbers read from the page images of Weber (1902)
//! (data/rubber/rubber-tables.toml, used only while the ledger source is
//! cleared) and the provisional settings (data/rubber/rubber.toml).

use std::sync::OnceLock;

use serde::Deserialize;

use super::RubberError;
use crate::ledger::{Ledger, Permission};

pub const TABLES_SOURCE: &str = include_str!("../../../../data/rubber/rubber-tables.toml");
pub const SETTINGS_SOURCE: &str = include_str!("../../../../data/rubber/rubber.toml");

// ------------------------------------------------------------ sourced

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LatexAnalysis {
    pub source: String,
    pub locator: String,
    pub rubber: f64,
    pub albumen: f64,
    pub resins: f64,
    pub sugar: f64,
    pub mineral: f64,
    pub water: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Series {
    pub temperature_c: f64,
    /// `[minutes, combined sulphur percent]`.
    pub points: Vec<[f64; 2]>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ParaCurve {
    pub source: String,
    pub locator: String,
    pub sulphur_parts: f64,
    pub time_error_minutes: f64,
    pub extraction_days: f64,
    pub sample_grams: f64,
    /// `[temperature C, minutes, table percent, figure percent]`.
    pub conflicts: Vec<[f64; 4]>,
    pub series: Vec<Series>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EboniteNode {
    pub sulphur_parts: f64,
    pub hours: f64,
    pub temperature_c: f64,
    pub combined_percent: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ebonite {
    pub source: String,
    pub locator: String,
    pub disulphide_percent: f64,
    pub nodes: Vec<EboniteNode>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Comparison {
    pub soft_change_percent: [f64; 2],
    pub c100h160s_percent_printed: f64,
    pub tyre_coefficients: [f64; 4],
    pub ebonite_extract_organic_percent_max: f64,
    pub longest_cured_percent: f64,
    pub dry_rubber_protein_percent: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourcedData {
    schema_version: u32,
    pub sources: Vec<String>,
    pub retrieved: String,
    pub latex: LatexAnalysis,
    pub para_curve: ParaCurve,
    pub ebonite: Ebonite,
    pub comparison: Comparison,
}

impl SourcedData {
    fn check(self) -> Result<Self, RubberError> {
        let bad = |m: &str| Err(RubberError::Data(format!("rubber tables: {m}")));
        if self.schema_version != 1 {
            return bad("schema");
        }
        let ledger = Ledger::builtin().map_err(|e| RubberError::Data(e.to_string()))?;
        let used = [
            &self.latex.source,
            &self.para_curve.source,
            &self.ebonite.source,
        ];
        for id in self.sources.iter().chain(used) {
            if !self.sources.contains(id)
                || !ledger
                    .sources()
                    .any(|s| &s.id == id && s.permission == Permission::Cleared)
            {
                return bad("a source is not listed or not cleared");
            }
        }
        let l = &self.latex;
        let parts = [l.rubber, l.albumen, l.resins, l.sugar, l.mineral, l.water];
        if parts.iter().any(|p| !p.is_finite() || *p <= 0.0)
            || (parts.iter().sum::<f64>() - 100.0).abs() > 1e-9
        {
            return bad("the latex analysis must sum to 100");
        }
        let c = &self.para_curve;
        let rising = |v: &[f64]| v.windows(2).all(|w| w[1] > w[0]);
        if !rising(&c.series.iter().map(|s| s.temperature_c).collect::<Vec<_>>())
            || c.series.iter().any(|s| {
                !rising(&s.points.iter().map(|p| p[0]).collect::<Vec<_>>())
                    || s.points.iter().any(|p| !(p[1] > 0.0 && p[1] < 100.0))
            })
        {
            return bad("the vulcanisation table");
        }
        // Each refused point is a point of the table.
        for [t, m, table, _] in &c.conflicts {
            if !c.series.iter().any(|s| {
                s.temperature_c == *t && s.points.iter().any(|p| p[0] == *m && p[1] == *table)
            }) {
                return bad("a conflict is not in the table");
            }
        }
        if self.ebonite.nodes.is_empty()
            || self
                .ebonite
                .nodes
                .iter()
                .any(|n| !(n.combined_percent > 0.0 && n.combined_percent < 100.0))
        {
            return bad("ebonite nodes");
        }
        Ok(self)
    }
}

// --------------------------------------------------------- provisional

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Coagulation {
    pub acid_fraction_range: [f64; 2],
    pub latex_charge_range_kg: [f64; 2],
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mixing {
    pub rubber_charge_range_kg: [f64; 2],
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CureSettings {
    pub temperature_tolerance_k: f64,
    pub time_tolerance_minutes: f64,
    pub sulphur_parts_tolerance: f64,
    pub charge_range_kg: [f64; 2],
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AssaySettings {
    pub sample_range_kg: [f64; 2],
    pub resolution_percent: f64,
    pub random_half_width_percent: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stages {
    pub elastic_coefficient: f64,
    pub stiffer_coefficient: f64,
    pub hard_rubber_sulphur_percent: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BenchStock {
    pub latex_kg: f64,
    pub acetic_acid_kg: f64,
    pub sulphur_kg: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Times {
    pub weigh_s: f64,
    pub pour_s: f64,
    pub coagulate_s: f64,
    pub mix_s: f64,
    pub cure_setup_s: f64,
    pub carius_s: f64,
    pub swelling_s: f64,
    pub stretch_s: f64,
    pub observe_s: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    schema_version: u32,
    pub classification: String,
    pub coagulation: Coagulation,
    pub mixing: Mixing,
    pub cure: CureSettings,
    pub assay: AssaySettings,
    pub stages: Stages,
    pub bench: BenchStock,
    pub time: Times,
}

impl Settings {
    fn check(self) -> Result<Self, RubberError> {
        let range = |r: [f64; 2]| r[0] > 0.0 && r[1] >= r[0];
        if self.schema_version != 1
            || self.classification != "provisional"
            || !range(self.coagulation.acid_fraction_range)
            || !range(self.coagulation.latex_charge_range_kg)
            || !range(self.mixing.rubber_charge_range_kg)
            || !range(self.cure.charge_range_kg)
            || !range(self.assay.sample_range_kg)
            || self.stages.elastic_coefficient >= self.stages.stiffer_coefficient
        {
            return Err(RubberError::Data("rubber settings".into()));
        }
        Ok(self)
    }
}

fn parse<T: for<'de> Deserialize<'de>>(text: &str) -> Result<T, RubberError> {
    toml::from_str(text).map_err(|e| RubberError::Data(e.to_string()))
}

pub fn sourced() -> Result<&'static SourcedData, RubberError> {
    static D: OnceLock<Result<SourcedData, RubberError>> = OnceLock::new();
    D.get_or_init(|| parse::<SourcedData>(TABLES_SOURCE)?.check())
        .as_ref()
        .map_err(Clone::clone)
}

pub fn settings() -> Result<&'static Settings, RubberError> {
    static D: OnceLock<Result<Settings, RubberError>> = OnceLock::new();
    D.get_or_init(|| parse::<Settings>(SETTINGS_SOURCE)?.check())
        .as_ref()
        .map_err(Clone::clone)
}
