//! ELEC2b: electrical conductivity of strong sodium chloride and sodium
//! hydroxide solutions from International Critical Tables vol. VI (1929).
//!
//! The numbers live in the ledger (`data/ledger/elec2b.toml`, `ict6.*`):
//! equivalent conductivities at fixed concentrations (mol per litre of
//! solution at the temperature) and temperatures.
//!
//! - Temperature: the polynomial through a concentration's tabulated
//!   temperatures (NaCl 0, 18, 100 °C; NaOH 0, 18, 50, 100 °C)
//!   [estimate: at 0.5 mol/L the NaCl quadratic is within 2 % of the tabulated
//!   50 °C value].
//! - NaCl above 3 mol/L: the tables stop at 4 mol/L at 100 °C and give no 18 °C
//!   value there. A missing temperature of a concentration is its 0 °C value
//!   times the ratio of the highest concentration that has both [estimate].
//! - Concentration: linear between the tabulated concentrations at one
//!   temperature.
//! - Mixtures: Young's rule, the mean of the two pure solutions at the total
//!   concentration weighted by their shares [simplification].
//! - Transport numbers of each pure part from the limiting ion conductances
//!   at 18 °C (ICT p.230) [simplification: no temperature or concentration
//!   dependence]. With them the share of the current carried by hydroxide is
//!   Foerster and Jorre's `x n` (Allmand 1912 p.357).

use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

use super::Error;

/// Range of the total electrolyte concentration, mol per litre of solution.
/// Sodium hydroxide at every temperature starts at 1 mol/L, and sodium
/// chloride ends at 5.5 mol/L.
pub const MIN_MOL_PER_L: f64 = 1.0;
pub const MAX_MOL_PER_L: f64 = 5.5;
/// Temperature range of the tables, K.
pub const MIN_K: f64 = 273.15;
pub const MAX_K: f64 = 373.15;

const T0: f64 = 273.15;
const T18: f64 = 291.15;
const T100: f64 = 373.15;

/// One concentration of one electrolyte: `(temperature K, equivalent
/// conductivity S m2/mol)`, sorted by temperature.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub mol_per_l: f64,
    pub tabulated: Vec<(f64, f64)>,
    /// Temperatures filled in by the ratio rule above.
    pub estimated: Vec<(f64, f64)>,
}

impl Row {
    fn nodes(&self) -> Vec<(f64, f64)> {
        let mut all: Vec<(f64, f64)> = self
            .tabulated
            .iter()
            .chain(&self.estimated)
            .copied()
            .collect();
        all.sort_by(|a, b| a.0.total_cmp(&b.0));
        all
    }

    fn tabulated_at(&self, t: f64) -> Option<f64> {
        self.tabulated
            .iter()
            .find(|p| (p.0 - t).abs() < 1e-6)
            .map(|p| p.1)
    }

    /// Equivalent conductivity at `temperature_k` (Lagrange through the
    /// row's temperatures), S m2/mol.
    pub fn at(&self, temperature_k: f64) -> f64 {
        lagrange(&self.nodes(), temperature_k)
    }
}

fn lagrange(points: &[(f64, f64)], x: f64) -> f64 {
    points
        .iter()
        .enumerate()
        .map(|(i, &(xi, yi))| {
            points
                .iter()
                .enumerate()
                .filter(|(j, _)| *j != i)
                .fold(yi, |acc, (_, &(xj, _))| acc * (x - xj) / (xi - xj))
        })
        .sum()
}

#[derive(Debug, Clone, PartialEq)]
pub struct Tables {
    pub sodium_chloride: Vec<Row>,
    pub sodium_hydroxide: Vec<Row>,
    /// OH- share of the current in pure NaOH.
    pub hydroxide_transport_number: f64,
    /// Cl- share of the current in pure NaCl.
    pub chloride_transport_number: f64,
}

/// Conductivity of a NaCl-NaOH solution and who carries the current in it.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct MixedConductivity {
    pub kappa_s_per_m: f64,
    /// Share of the current carried by the NaOH part (Foerster-Jorre's x).
    pub hydroxide_part_share: f64,
    pub t_na: f64,
    pub t_cl: f64,
    pub t_oh: f64,
}

impl Tables {
    fn load() -> Result<Self, Error> {
        let ledger = crate::ledger::Ledger::builtin().map_err(|e| Error::Data(e.to_string()))?;
        let read = |id: &str| -> Result<Vec<(f64, f64)>, Error> {
            let p = ledger
                .property(id)
                .ok_or_else(|| Error::Data(format!("missing ledger property {id}")))?;
            if p.model == "scalar" {
                let t = p
                    .validity
                    .temperature_k
                    .ok_or_else(|| Error::Data(format!("{id}: no temperature")))?;
                Ok(vec![(t.min, p.values[0])])
            } else {
                Ok(p.values
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|r| (r[0], r[1]))
                    .collect())
            }
        };
        let rows = |salt: &str, list: &[(f64, &str)]| -> Result<Vec<Row>, Error> {
            list.iter()
                .map(|(c, code)| {
                    Ok(Row {
                        mol_per_l: *c,
                        tabulated: read(&format!("ict6.{salt}.conductivity.{code}"))?,
                        estimated: Vec::new(),
                    })
                })
                .collect()
        };
        let mut sodium_chloride = rows(
            "nacl",
            &[
                (1.0, "c1000"),
                (2.0, "c2000"),
                (3.0, "c3000"),
                (4.0, "c4000"),
                (5.0, "c5000"),
                (5.5, "c5500"),
            ],
        )?;
        for temperature in [T18, T100] {
            for i in 0..sodium_chloride.len() {
                if sodium_chloride[i].tabulated_at(temperature).is_some() {
                    continue;
                }
                // The highest lower concentration with both 0 °C and this
                // temperature tabulated.
                let (num, den) = sodium_chloride[..i]
                    .iter()
                    .rev()
                    .find_map(|r| Some((r.tabulated_at(temperature)?, r.tabulated_at(T0)?)))
                    .ok_or_else(|| Error::Data("no reference ratio for NaCl".into()))?;
                let cold = sodium_chloride[i]
                    .tabulated_at(T0)
                    .ok_or_else(|| Error::Data("NaCl row without 0 C".into()))?;
                sodium_chloride[i]
                    .estimated
                    .push((temperature, cold * num / den));
            }
        }
        let sodium_hydroxide = rows(
            "naoh",
            &[
                (1.0, "c1000"),
                (2.0, "c2000"),
                (3.0, "c3000"),
                (4.0, "c4000"),
                (5.0, "c5000"),
                (6.0, "c6000"),
            ],
        )?;
        let ion = |name: &str| -> Result<f64, Error> {
            Ok(read(&format!("ict6.ion.{name}.conductance_18c"))?[0].1)
        };
        let (na, oh, cl) = (ion("sodium")?, ion("hydroxide")?, ion("chloride")?);
        Ok(Self {
            sodium_chloride,
            sodium_hydroxide,
            hydroxide_transport_number: oh / (oh + na),
            chloride_transport_number: cl / (cl + na),
        })
    }

    fn kappa(rows: &[Row], mol_per_l: f64, temperature_k: f64) -> Result<f64, Error> {
        let i = rows
            .windows(2)
            .position(|w| mol_per_l <= w[1].mol_per_l)
            .ok_or(Error::Range(
                "electrolyte concentration outside the conductivity tables",
            ))?;
        let (a, b) = (&rows[i], &rows[i + 1]);
        let w = (mol_per_l - a.mol_per_l) / (b.mol_per_l - a.mol_per_l);
        let lambda = (1.0 - w) * a.at(temperature_k) + w * b.at(temperature_k);
        // mol/L -> mol/m3.
        Ok(lambda * mol_per_l * 1000.0)
    }

    fn check(mol_per_l: f64, temperature_k: f64) -> Result<(), Error> {
        if !(temperature_k.is_finite() && (MIN_K..=MAX_K).contains(&temperature_k)) {
            return Err(Error::Range("temperature outside the conductivity tables"));
        }
        if !(mol_per_l.is_finite() && (MIN_MOL_PER_L..=MAX_MOL_PER_L).contains(&mol_per_l)) {
            return Err(Error::Range(
                "electrolyte concentration outside the conductivity tables",
            ));
        }
        Ok(())
    }

    /// Specific conductivity of sodium chloride solution, S/m.
    pub fn sodium_chloride_kappa(&self, mol_per_l: f64, temperature_k: f64) -> Result<f64, Error> {
        Self::check(mol_per_l, temperature_k)?;
        Self::kappa(&self.sodium_chloride, mol_per_l, temperature_k)
    }

    /// Specific conductivity of sodium hydroxide solution, S/m.
    pub fn sodium_hydroxide_kappa(&self, mol_per_l: f64, temperature_k: f64) -> Result<f64, Error> {
        Self::check(mol_per_l, temperature_k)?;
        Self::kappa(&self.sodium_hydroxide, mol_per_l, temperature_k)
    }

    /// A solution of `total_mol_per_l` sodium salts of which the share
    /// `hydroxide_share` is NaOH and the rest NaCl (Young's rule).
    pub fn mixed(
        &self,
        total_mol_per_l: f64,
        hydroxide_share: f64,
        temperature_k: f64,
    ) -> Result<MixedConductivity, Error> {
        if !(hydroxide_share.is_finite() && (0.0..=1.0).contains(&hydroxide_share)) {
            return Err(Error::Input("hydroxide share must lie in [0, 1]"));
        }
        let oh = hydroxide_share * self.sodium_hydroxide_kappa(total_mol_per_l, temperature_k)?;
        let cl =
            (1.0 - hydroxide_share) * self.sodium_chloride_kappa(total_mol_per_l, temperature_k)?;
        let kappa = oh + cl;
        let x = oh / kappa;
        let t_oh = x * self.hydroxide_transport_number;
        let t_cl = (1.0 - x) * self.chloride_transport_number;
        Ok(MixedConductivity {
            kappa_s_per_m: kappa,
            hydroxide_part_share: x,
            t_na: 1.0 - t_oh - t_cl,
            t_cl,
            t_oh,
        })
    }
}

/// The ledger's ICT tables.
pub fn tables() -> Result<&'static Tables, Error> {
    static T: OnceLock<Result<Tables, Error>> = OnceLock::new();
    T.get_or_init(Tables::load).as_ref().map_err(Clone::clone)
}
