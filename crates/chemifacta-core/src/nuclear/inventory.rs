//! A radioactive sample's nuclide amounts, kept beside (not inside) the
//! chemical-species ledger: chemistry works on elements, decay on nuclides.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::propagator::{COUNTERS, DecayPropagator};
use super::{AVOGADRO, NuclearError, NuclideTable};
use crate::units::FARADAY_CONSTANT_C_PER_MOL;

/// What decay has emitted or consumed since the sample was made. Alpha
/// particles are also added to the inventory as He-4; electrons and neutrinos
/// are only counted.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Emissions {
    /// Alpha decays, mol.
    pub alpha: f64,
    pub beta_minus: f64,
    /// Electron captures (shell electrons consumed), mol.
    pub electron_capture: f64,
    pub isomeric_transition: f64,
    /// Total decay energy released, mol·keV (neutrino share included).
    pub released_mol_kev: f64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NuclideInventory {
    /// Mol of each nuclide by id. Sorted, zero entries removed.
    amounts: BTreeMap<String, f64>,
    emissions: Emissions,
}

fn check_amount(mol: f64) -> Result<(), NuclearError> {
    if mol.is_finite() && mol >= 0.0 {
        Ok(())
    } else {
        Err(NuclearError::InvalidAmount)
    }
}

impl NuclideInventory {
    pub fn new() -> Self {
        Self::default()
    }

    /// 1 mol of an element in its natural isotopic composition, for elements
    /// whose composition the table holds completely (U and Th). Uranium keeps
    /// its natural composition: no process in the game changes it.
    pub fn natural(table: &NuclideTable, symbol: &str, mol: f64) -> Result<Self, NuclearError> {
        check_amount(mol)?;
        let prefix = format!("{symbol}-");
        let parts: Vec<_> = table
            .nuclides()
            .iter()
            .filter(|n| n.id.starts_with(&prefix) && !n.isomer)
            .filter_map(|n| n.abundance_percent.map(|p| (n.id.as_str(), p)))
            .collect();
        let total: f64 = parts.iter().map(|(_, p)| p).sum();
        if parts.is_empty() || (total - 100.0).abs() > 0.01 {
            return Err(NuclearError::NoNaturalComposition(symbol.to_string()));
        }
        let mut inv = Self::new();
        for (id, p) in parts {
            inv.add(table, id, mol * p / total)?;
        }
        Ok(inv)
    }

    pub fn add(&mut self, table: &NuclideTable, id: &str, mol: f64) -> Result<(), NuclearError> {
        check_amount(mol)?;
        let n = table.get(id)?;
        if mol > 0.0 {
            *self.amounts.entry(n.id.clone()).or_insert(0.0) += mol;
        }
        Ok(())
    }

    /// Takes `mol` of one nuclide out; fails without changing anything.
    pub fn take(&mut self, table: &NuclideTable, id: &str, mol: f64) -> Result<(), NuclearError> {
        check_amount(mol)?;
        let n = table.get(id)?;
        let have = self.amounts.get(&n.id).copied().unwrap_or(0.0);
        if mol > have {
            return Err(NuclearError::Insufficient(n.id.clone()));
        }
        let left = have - mol;
        if left > 0.0 {
            self.amounts.insert(n.id.clone(), left);
        } else {
            self.amounts.remove(&n.id);
        }
        Ok(())
    }

    pub fn amount(&self, id: &str) -> f64 {
        self.amounts.get(id).copied().unwrap_or(0.0)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, f64)> {
        self.amounts.iter().map(|(k, v)| (k.as_str(), *v))
    }

    pub fn emissions(&self) -> &Emissions {
        &self.emissions
    }

    /// Checks a loaded inventory against the table.
    pub fn validate(&self, table: &NuclideTable) -> Result<(), NuclearError> {
        for (id, &v) in &self.amounts {
            table.get(id)?;
            check_amount(v)?;
        }
        let e = &self.emissions;
        for v in [
            e.alpha,
            e.beta_minus,
            e.electron_capture,
            e.isomeric_transition,
            e.released_mol_kev,
        ] {
            check_amount(v)?;
        }
        Ok(())
    }

    /// Splits the sample by element (a precipitation, a filtration): the
    /// first part takes `fraction[element]` of every nuclide of that element,
    /// the second the rest. Chemistry cannot tell isotopes apart, so each
    /// nuclide of an element follows the same fraction (isotope effects are
    /// not modelled). Elements not listed stay wholly in the second part.
    /// The decay history (`emissions`) stays with the second part, so the
    /// conserved accounts of the two parts add up to those of the whole.
    pub fn split_by_elements(
        &self,
        table: &NuclideTable,
        fraction: &BTreeMap<String, f64>,
    ) -> Result<(Self, Self), NuclearError> {
        self.validate(table)?;
        for f in fraction.values() {
            if !(f.is_finite() && (0.0..=1.0).contains(f)) {
                return Err(NuclearError::InvalidAmount);
            }
        }
        let mut taken = Self::new();
        let mut rest = Self::new();
        rest.emissions = self.emissions;
        for (id, &v) in &self.amounts {
            let symbol = id.split('-').next().unwrap_or("");
            let f = fraction.get(symbol).copied().unwrap_or(0.0);
            let a = v * f;
            let b = v - a;
            if a > 0.0 {
                taken.amounts.insert(id.clone(), a);
            }
            if b > 0.0 {
                rest.amounts.insert(id.clone(), b);
            }
        }
        Ok((taken, rest))
    }

    /// The same sample times `factor` (a proportional part): nuclide amounts
    /// and the decay history are extensive.
    pub fn scaled(&self, factor: f64) -> Self {
        let e = &self.emissions;
        Self {
            amounts: self
                .amounts
                .iter()
                .map(|(k, v)| (k.clone(), v * factor))
                .filter(|(_, v)| *v > 0.0)
                .collect(),
            emissions: Emissions {
                alpha: e.alpha * factor,
                beta_minus: e.beta_minus * factor,
                electron_capture: e.electron_capture * factor,
                isomeric_transition: e.isomeric_transition * factor,
                released_mol_kev: e.released_mol_kev * factor,
            },
        }
    }

    /// The two samples together: amounts and decay histories add.
    pub fn merged(&self, other: &Self) -> Self {
        let mut out = self.clone();
        for (k, v) in &other.amounts {
            *out.amounts.entry(k.clone()).or_insert(0.0) += v;
        }
        out.emissions.alpha += other.emissions.alpha;
        out.emissions.beta_minus += other.emissions.beta_minus;
        out.emissions.electron_capture += other.emissions.electron_capture;
        out.emissions.isomeric_transition += other.emissions.isomeric_transition;
        out.emissions.released_mol_kev += other.emissions.released_mol_kev;
        out
    }

    /// Total mol of one element over all its nuclides.
    pub fn element_mol(&self, table: &NuclideTable, symbol: &str) -> f64 {
        let prefix = format!("{symbol}-");
        self.amounts
            .iter()
            .filter(|(k, _)| k.starts_with(&prefix) && table.get(k).is_ok())
            .map(|(_, v)| v)
            .sum()
    }

    /// Mass in g (atomic masses of the nuclides, not the standard atomic weight).
    pub fn mass_g(&self, table: &NuclideTable) -> f64 {
        self.amounts
            .iter()
            .filter_map(|(k, v)| table.get(k).ok().map(|n| n.molar_mass_g() * v))
            .sum()
    }

    /// Activity of one nuclide, Bq.
    pub fn activity_bq(&self, table: &NuclideTable, id: &str) -> Result<f64, NuclearError> {
        let n = table.get(id)?;
        Ok(n.decay_constant()
            .map_or(0.0, |l| l * self.amount(id) * AVOGADRO))
    }

    pub fn total_activity_bq(&self, table: &NuclideTable) -> f64 {
        self.amounts
            .iter()
            .filter_map(|(k, v)| {
                table
                    .get(k)
                    .ok()
                    .and_then(|n| n.decay_constant())
                    .map(|l| l * v * AVOGADRO)
            })
            .sum()
    }

    /// Σ A·n over the inventory (He-4 from alpha decay included). Decay keeps it fixed.
    pub fn mass_number_sum(&self, table: &NuclideTable) -> f64 {
        self.sum_with(table, |n| f64::from(n.a))
    }

    /// Nuclei other than He-4. Decay keeps this fixed: every decay turns one
    /// nucleus into one nucleus (plus a He-4 for alpha decay).
    pub fn nuclei_excluding_helium(&self, table: &NuclideTable) -> f64 {
        self.sum_with(table, |n| if n.id == "He-4" { 0.0 } else { 1.0 })
    }

    /// Nuclear charge account: Σ Z·n − β⁻ emitted + electrons captured. Decay keeps it fixed.
    pub fn charge_account(&self, table: &NuclideTable) -> f64 {
        self.sum_with(table, |n| f64::from(n.z)) - self.emissions.beta_minus
            + self.emissions.electron_capture
    }

    /// Σ n·(atomic mass excess) + energy released, mol·keV. Decay keeps it fixed
    /// (energy conservation: what the nuclides lose in mass is what is released).
    pub fn mass_energy_account_mol_kev(&self, table: &NuclideTable) -> f64 {
        self.sum_with(table, |n| n.mass_excess_kev) + self.emissions.released_mol_kev
    }

    fn sum_with(&self, table: &NuclideTable, f: impl Fn(&super::Nuclide) -> f64) -> f64 {
        self.amounts
            .iter()
            .filter_map(|(k, v)| table.get(k).ok().map(|n| f(n) * v))
            .sum()
    }

    /// Total decay energy released so far, J.
    pub fn released_energy_j(&self) -> f64 {
        self.emissions.released_mol_kev * 1e3 * FARADAY_CONSTANT_C_PER_MOL
    }

    /// Decays the sample for `duration_s` seconds (convenience; builds a propagator).
    pub fn decay(&mut self, table: &NuclideTable, duration_s: f64) -> Result<(), NuclearError> {
        let p = DecayPropagator::new(table, duration_s)?;
        self.decay_with(table, &p)
    }

    /// Applies a prepared propagator. Fails without changing anything if the
    /// inventory holds a nuclide the table does not know.
    pub fn decay_with(
        &mut self,
        table: &NuclideTable,
        p: &DecayPropagator,
    ) -> Result<(), NuclearError> {
        self.validate(table)?;
        let mut amounts = self.amounts.clone();
        let mut counters = [0.0_f64; COUNTERS];
        for comp in &p.components {
            let n = comp.members.len();
            let dim = comp.dim();
            let x: Vec<f64> = comp
                .members
                .iter()
                .map(|&g| amounts.get(&table.nuclides()[g].id).copied().unwrap_or(0.0))
                .collect();
            if x.iter().all(|&v| v == 0.0) {
                continue;
            }
            for (i, &g) in comp.members.iter().enumerate() {
                let mut y = 0.0;
                for (j, xj) in x.iter().enumerate() {
                    y += comp.matrix[i * dim + j] * xj;
                }
                let id = &table.nuclides()[g].id;
                if y > 0.0 {
                    amounts.insert(id.clone(), y);
                } else {
                    amounts.remove(id);
                }
            }
            for (c, slot) in counters.iter_mut().enumerate() {
                let mut y = 0.0;
                for (j, xj) in x.iter().enumerate() {
                    y += comp.matrix[(n + c) * dim + j] * xj;
                }
                *slot += y;
            }
        }
        if counters[0] > 0.0 {
            *amounts.entry("He-4".to_string()).or_insert(0.0) += counters[0];
        }
        self.amounts = amounts;
        self.emissions.alpha += counters[0];
        self.emissions.beta_minus += counters[1];
        self.emissions.electron_capture += counters[2];
        self.emissions.isomeric_transition += counters[3];
        self.emissions.released_mol_kev += counters[4];
        Ok(())
    }
}
