//! CH1a data: NO-oxidation rate constant, aqueous S(IV) constants, the
//! H2SO4-H2O integral solution enthalpy and declared estimates.
//! Values are read from `data/ch1a-sulfuric.toml`; nothing is fitted here.

use serde::Deserialize;

use super::{SulfuricError, invalid};
use crate::provenance::Classification;

/// Exact 2019 SI Avogadro constant, mol^-1.
pub const AVOGADRO_PER_MOL: f64 = 6.022_140_76e23;

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NoOxidation {
    pub classification: Classification,
    pub reaction: String,
    pub definition: String,
    pub a_cm6_molecule2_s: f64,
    pub temperature_coefficient_k: f64,
    pub k298_cm6_molecule2_s: f64,
    pub min_k: f64,
    pub max_k: f64,
    pub delta_log_k_298: f64,
    pub delta_e_over_r_k: f64,
    pub source: String,
    pub license: String,
}

/// IUPAC third-order rate constant converted to SI molar units.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RateConstant {
    pub temperature_k: f64,
    /// k in m^6 mol^-2 s^-1, defined by -d[O2]/dt = k [NO]^2 [O2].
    pub k_m6_per_mol2_s: f64,
    pub k_cm6_per_molecule2_s: f64,
}

impl NoOxidation {
    /// k(T) = A exp(530/T). Outside the evaluated 270-600 K range this is an
    /// error, never an extrapolation.
    pub fn rate_constant(&self, temperature_k: f64) -> Result<RateConstant, SulfuricError> {
        if !temperature_k.is_finite() || temperature_k < self.min_k || temperature_k > self.max_k {
            return Err(SulfuricError::OutsideRange(format!(
                "NO oxidation rate constant is evaluated for {}-{} K, got {temperature_k} K",
                self.min_k, self.max_k
            )));
        }
        let k_cm = self.a_cm6_molecule2_s * (self.temperature_coefficient_k / temperature_k).exp();
        // cm^6 molecule^-2 s^-1 -> m^6 mol^-2 s^-1: x N_A^2 x 1e-12.
        let k_si = k_cm * AVOGADRO_PER_MOL * AVOGADRO_PER_MOL * 1e-12;
        if !k_si.is_finite() || k_si <= 0.0 {
            return Err(invalid("nonfinite NO oxidation rate constant"));
        }
        Ok(RateConstant {
            temperature_k,
            k_m6_per_mol2_s: k_si,
            k_cm6_per_molecule2_s: k_cm,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AqueousConstant {
    pub id: String,
    /// "evaluated" or "tentative" (the evaluator's own label).
    pub classification: String,
    pub reaction: String,
    pub log10_k_298: f64,
    #[serde(default)]
    pub analytic: Option<[f64; 5]>,
    #[serde(default)]
    pub min_k: Option<f64>,
    #[serde(default)]
    pub max_k: Option<f64>,
    pub source: String,
    #[serde(default)]
    pub notes: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AqueousData {
    pub database: String,
    pub database_sha256: String,
    pub software_min_k: f64,
    pub software_max_k: f64,
    pub constants: Vec<AqueousConstant>,
}

impl AqueousData {
    pub fn constant(&self, id: &str) -> Result<&AqueousConstant, SulfuricError> {
        self.constants
            .iter()
            .find(|c| c.id == id)
            .ok_or_else(|| invalid(&format!("missing aqueous constant {id}")))
    }

    /// PHREEQC convention: the analytic expression overrides log_k, also at
    /// 298.15 K. Constants without one are valid only in their stated range.
    pub fn log10_k(&self, id: &str, temperature_k: f64) -> Result<f64, SulfuricError> {
        let c = self.constant(id)?;
        let lo = c.min_k.unwrap_or(self.software_min_k);
        let hi = c.max_k.unwrap_or(self.software_max_k);
        if !temperature_k.is_finite() || temperature_k < lo - 1e-9 || temperature_k > hi + 1e-9 {
            return Err(SulfuricError::OutsideRange(format!(
                "{id} is available for {lo}-{hi} K, got {temperature_k} K"
            )));
        }
        let value = match c.analytic {
            Some([a1, a2, a3, a4, a5]) => {
                let t = temperature_k;
                a1 + a2 * t + a3 / t + a4 * t.log10() + a5 / (t * t)
            }
            None => c.log10_k_298,
        };
        if value.is_finite() {
            Ok(value)
        } else {
            Err(invalid("nonfinite log K"))
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DilutionPoint {
    pub record: u32,
    pub water_per_acid: f64,
    pub solution_enthalpy_j_per_mol: f64,
}

/// Integral enthalpy of solution of H2SO4(l) in n H2O(l), J per mol H2SO4, at
/// 298.15 K, from the NBS dilution series.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SolutionEnthalpy {
    pub classification: Classification,
    pub pure_acid_record: u32,
    pub pure_acid_dfh_j_per_mol: f64,
    pub infinite_dilution_record: u32,
    pub infinite_dilution_j_per_mol: f64,
    pub interpolation: String,
    pub temperature_note: String,
    pub source: String,
    pub points: Vec<DilutionPoint>,
}

impl SolutionEnthalpy {
    fn validate(&self) -> Result<(), SulfuricError> {
        if self.points.len() < 2 {
            return Err(invalid("dilution table needs points"));
        }
        let mut last = 0.0;
        for p in &self.points {
            if !(p.water_per_acid.is_finite()
                && p.water_per_acid > last
                && p.solution_enthalpy_j_per_mol.is_finite())
            {
                return Err(invalid("dilution table must be increasing in n"));
            }
            last = p.water_per_acid;
        }
        Ok(())
    }

    /// dH_soln(n) for n mol water per mol acid. Linear between published rows
    /// and from (0, 0) to the first row; beyond the last row the published
    /// infinite-dilution limit is approached linearly in 1/n.
    pub fn per_mol_acid(&self, water_per_acid: f64) -> Result<f64, SulfuricError> {
        if !water_per_acid.is_finite() || water_per_acid < 0.0 {
            return Err(invalid("water/acid ratio must be finite and nonnegative"));
        }
        let first = self.points[0];
        if water_per_acid <= first.water_per_acid {
            return Ok(first.solution_enthalpy_j_per_mol * water_per_acid / first.water_per_acid);
        }
        for pair in self.points.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            if water_per_acid <= b.water_per_acid {
                let w = (water_per_acid - a.water_per_acid) / (b.water_per_acid - a.water_per_acid);
                return Ok(a.solution_enthalpy_j_per_mol
                    + w * (b.solution_enthalpy_j_per_mol - a.solution_enthalpy_j_per_mol));
            }
        }
        let last = self.points[self.points.len() - 1];
        let w = 1.0 - last.water_per_acid / water_per_acid;
        Ok(last.solution_enthalpy_j_per_mol
            + w * (self.infinite_dilution_j_per_mol - last.solution_enthalpy_j_per_mol))
    }

    /// Extra enthalpy (J) of a liquid H2SO4 + H2O mixture relative to the
    /// separate pure liquids at 298.15 K. Zero when either is absent.
    pub fn mixture_j(&self, acid_mol: f64, water_mol: f64) -> Result<f64, SulfuricError> {
        if !(acid_mol.is_finite() && water_mol.is_finite() && acid_mol >= 0.0 && water_mol >= 0.0) {
            return Err(invalid("acid/water amounts must be finite and nonnegative"));
        }
        if acid_mol == 0.0 || water_mol == 0.0 {
            return Ok(0.0);
        }
        Ok(acid_mol * self.per_mol_acid(water_mol / acid_mol)?)
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Estimates {
    pub air_oxygen_mole_fraction: f64,
    pub air_oxygen_note: String,
    pub nitrous_vitriol_stability_mass_fraction: f64,
    pub nitrous_vitriol_stability_note: String,
    pub glover_max_acid_mass_fraction: f64,
    pub glover_max_acid_note: String,
    pub unburnt_pyrite_fraction: f64,
    pub unburnt_pyrite_note: String,
    pub absorber_ntu_per_metre_packing: f64,
    pub absorber_ntu_per_sieve_tray: f64,
    pub absorber_ntu_per_bubble_cap_tray: f64,
    pub absorber_max_vitriol_nitrogen_mass_fraction: f64,
    pub absorber_capacity_note: String,
    pub absorber_note: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChamberSpaceRecord {
    pub label: String,
    pub ft3_per_lb_sulfur_day: f64,
    #[serde(default)]
    pub nitre_per_100_sulfur: Option<f64>,
    pub towers: bool,
    pub page: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NitreHistory {
    pub without_recovery_per_100_sulfur_min: f64,
    pub without_recovery_page: String,
    pub recovery_saving: String,
    pub with_towers_per_100_sulfur: f64,
    pub with_towers_page: String,
    pub circulating_per_100_sulfur_min: f64,
    pub circulating_per_100_sulfur_high: f64,
    pub circulating_page: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AcidHistory {
    pub chamber_acid_tw: [f64; 2],
    pub chamber_acid_mass_fraction: [f64; 2],
    pub chamber_acid_page: String,
    pub glover_acid_tw: [f64; 2],
    pub glover_acid_mass_fraction: [f64; 2],
    pub glover_acid_page: String,
    pub glover_acid_exit_c: [f64; 2],
    pub glover_gas_exit_c: [f64; 2],
    pub glover_gas_inlet_c: [f64; 2],
    pub glover_page: String,
    pub first_chamber_c: [f64; 2],
    pub chamber_temperature_page: String,
    pub kiln_gas_so2_volume_percent: f64,
    pub kiln_gas_page: String,
}

/// Historical values for COMPARISON ONLY; never model inputs.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct History {
    pub classification: String,
    pub source: String,
    pub ft3_per_lb_in_m3_per_kg: f64,
    pub chamber_space: Vec<ChamberSpaceRecord>,
    pub nitre: NitreHistory,
    pub acid: AcidHistory,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SulfuricData {
    pub schema_version: u32,
    pub accessed: String,
    pub no_oxidation: NoOxidation,
    pub aqueous: AqueousData,
    pub solution_enthalpy: SolutionEnthalpy,
    pub estimates: Estimates,
    pub history: History,
}

impl SulfuricData {
    pub fn builtin() -> Result<Self, SulfuricError> {
        Self::from_toml(include_str!("../../../../data/ch1a-sulfuric.toml"))
    }

    pub fn from_toml(text: &str) -> Result<Self, SulfuricError> {
        let data: Self = toml::from_str(text).map_err(|e| invalid(&e.to_string()))?;
        if data.schema_version != 1 {
            return Err(invalid("ch1a-sulfuric schema_version must be 1"));
        }
        let n = &data.no_oxidation;
        if !(n.a_cm6_molecule2_s > 0.0 && n.min_k > 0.0 && n.max_k > n.min_k) {
            return Err(invalid("NO oxidation parameters"));
        }
        data.solution_enthalpy.validate()?;
        let e = &data.estimates;
        for x in [
            e.air_oxygen_mole_fraction,
            e.nitrous_vitriol_stability_mass_fraction,
            e.glover_max_acid_mass_fraction,
            e.absorber_max_vitriol_nitrogen_mass_fraction,
        ] {
            if !(x.is_finite() && x > 0.0 && x < 1.0) {
                return Err(invalid("estimate fractions must lie in (0, 1)"));
            }
        }
        if !(0.0..1.0).contains(&e.unburnt_pyrite_fraction)
            || [
                e.absorber_ntu_per_metre_packing,
                e.absorber_ntu_per_sieve_tray,
                e.absorber_ntu_per_bubble_cap_tray,
            ]
            .iter()
            .any(|x| !x.is_finite() || *x < 0.0)
        {
            return Err(invalid("estimate values"));
        }
        for id in [
            "sulfite_protonation",
            "sulfur_dioxide_from_sulfite",
            "sulfur_dioxide_henry",
            "ksp_barium_sulfite",
        ] {
            data.aqueous.constant(id)?;
        }
        Ok(data)
    }
}
