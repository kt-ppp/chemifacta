//! NUC1b.1: beta and gamma emission data (ENSDF via IAEA NDS, see
//! `data/nuclear/radiation.toml`) and photon coefficients of air-like matter (Hubbell 1969, NSRDS-NBS 29)
//! (`data/nuclear/air-photon.toml`). Intensities are per 100 decays of the
//! nuclide (absolute). Conversion and Auger electrons are not included.

use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};

use serde::Deserialize;

use super::{NuclearError, NuclideTable};

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BetaBranch {
    pub endpoint_kev: f64,
    pub mean_kev: f64,
    pub percent: f64,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GammaLine {
    pub energy_kev: f64,
    pub percent: f64,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NuclideRadiation {
    pub id: String,
    pub beta: Vec<BetaBranch>,
    pub gamma: Vec<GammaLine>,
    /// Beta intensity of the dropped weak branches, % per decay.
    pub omitted_beta_percent: f64,
    /// Mean energy per decay carried by the dropped beta branches / gamma lines, keV.
    pub omitted_beta_mean_kev: f64,
    pub omitted_gamma_mean_kev: f64,
}

impl NuclideRadiation {
    /// Mean beta energy per decay, keV (kept and omitted branches).
    pub fn mean_beta_kev(&self) -> f64 {
        self.beta
            .iter()
            .map(|b| b.mean_kev * b.percent / 100.0)
            .sum::<f64>()
            + self.omitted_beta_mean_kev
    }

    /// Mean gamma and X-ray energy per decay, keV (kept and omitted lines).
    pub fn mean_gamma_kev(&self) -> f64 {
        self.gamma
            .iter()
            .map(|g| g.energy_kev * g.percent / 100.0)
            .sum::<f64>()
            + self.omitted_gamma_mean_kev
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RadiationDoc {
    schema_version: u32,
    #[allow(dead_code)]
    dataset: String,
    source: String,
    accessed: String,
    citation: String,
    license: String,
    #[allow(dead_code)]
    evaluations: Vec<String>,
    radiation: Vec<NuclideRadiation>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct AirDoc {
    schema_version: u32,
    #[allow(dead_code)]
    source: String,
    #[allow(dead_code)]
    accessed: String,
    rows: Vec<[f64; 3]>,
}

#[derive(Debug)]
pub struct RadiationTable {
    pub source: String,
    pub accessed: String,
    pub citation: String,
    pub license: String,
    by_id: BTreeMap<String, NuclideRadiation>,
    /// (energy MeV, mu/rho, mu_en/rho) of air, cm²/g, ascending energy.
    air: Vec<[f64; 3]>,
}

fn invalid(m: impl Into<String>) -> NuclearError {
    NuclearError::InvalidData(m.into())
}

impl RadiationTable {
    pub fn builtin() -> Result<Arc<RadiationTable>, NuclearError> {
        static T: OnceLock<Result<Arc<RadiationTable>, NuclearError>> = OnceLock::new();
        T.get_or_init(|| {
            let table = NuclideTable::builtin()?;
            Self::from_toml(
                include_str!("../../../../data/nuclear/radiation.toml"),
                include_str!("../../../../data/nuclear/air-photon.toml"),
                &table,
            )
            .map(Arc::new)
        })
        .clone()
    }

    pub fn from_toml(
        radiation: &str,
        air: &str,
        table: &NuclideTable,
    ) -> Result<Self, NuclearError> {
        let doc: RadiationDoc =
            toml::from_str(radiation).map_err(|e| NuclearError::Toml(e.to_string()))?;
        let air: AirDoc = toml::from_str(air).map_err(|e| NuclearError::Toml(e.to_string()))?;
        if doc.schema_version != 1 || air.schema_version != 1 {
            return Err(invalid("unsupported radiation schema"));
        }
        let mut by_id = BTreeMap::new();
        for r in doc.radiation {
            let n = table.get(&r.id)?;
            if n.is_stable() {
                return Err(invalid(format!("{} is stable but has radiation", r.id)));
            }
            let ok = |v: f64| v.is_finite() && v >= 0.0;
            for b in &r.beta {
                if !(ok(b.mean_kev) && ok(b.percent) && b.percent <= 100.0)
                    || !(b.endpoint_kev.is_finite()
                        && b.endpoint_kev >= b.mean_kev
                        && b.mean_kev > 0.0)
                {
                    return Err(invalid(format!("{} has a bad beta branch", r.id)));
                }
            }
            for g in &r.gamma {
                if !(g.energy_kev.is_finite() && g.energy_kev > 0.0 && ok(g.percent)) {
                    return Err(invalid(format!("{} has a bad gamma line", r.id)));
                }
            }
            if !(ok(r.omitted_beta_percent)
                && ok(r.omitted_beta_mean_kev)
                && ok(r.omitted_gamma_mean_kev))
            {
                return Err(invalid(format!("{} has a bad omitted sum", r.id)));
            }
            // Energy balance: what is emitted cannot exceed the decay energy.
            let q = n.modes.iter().map(|m| m.q_kev).fold(0.0, f64::max);
            if r.mean_beta_kev() + r.mean_gamma_kev() > q * 1.001 {
                return Err(invalid(format!("{} emits more than its Q value", r.id)));
            }
            if by_id.insert(r.id.clone(), r).is_some() {
                return Err(invalid("duplicate radiation entry"));
            }
        }
        if air.rows.len() < 10
            || air.rows.windows(2).any(|w| w[1][0] <= w[0][0])
            || air
                .rows
                .iter()
                .any(|r| r.iter().any(|v| !(v.is_finite() && *v > 0.0)))
        {
            return Err(invalid("air photon table must ascend in energy"));
        }
        Ok(Self {
            source: doc.source,
            accessed: doc.accessed,
            citation: doc.citation,
            license: doc.license,
            by_id,
            air: air.rows,
        })
    }

    pub fn get(&self, id: &str) -> Option<&NuclideRadiation> {
        self.by_id.get(id)
    }

    pub fn iter(&self) -> impl Iterator<Item = &NuclideRadiation> {
        self.by_id.values()
    }

    /// (μ/ρ attenuation, μ_a/ρ energy absorption) of air-like matter by log-log interpolation, cm²/g.
    /// Outside 10 keV–10 MeV the model is refused.
    pub fn air_coefficients(&self, e_mev: f64) -> Result<(f64, f64), NuclearError> {
        let (lo, hi) = (self.air[0][0], self.air[self.air.len() - 1][0]);
        if !(e_mev.is_finite() && e_mev >= lo && e_mev <= hi) {
            return Err(NuclearError::InvalidAmount);
        }
        let i = self.air.partition_point(|r| r[0] < e_mev).max(1);
        let (a, b) = (self.air[i - 1], self.air[i]);
        let f = (e_mev / a[0]).ln() / (b[0] / a[0]).ln();
        let g = |k: usize| (a[k].ln() + f * (b[k].ln() - a[k].ln())).exp();
        Ok((g(1), g(2)))
    }
}
