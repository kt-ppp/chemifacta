//! Enthalpies including the heat of formation, J, of the model's gases,
//! liquids, salts and solutions; and the gas equilibria
//! 2 NO + O2 <=> 2 NO2 and 2 NO2 <=> N2O4 (NASA, ideal gases at about 1 atm).
//!
//! - Gases and sodium nitrate, sodium sulfate and sulfuric acid: NASA Glenn
//!   fits. Liquid water: as in HP1b (constant heat capacity).
//! - Liquid HNO3: NASA's assigned enthalpy at 298.15 K and the NBS C500 heat
//!   capacity of the liquid, constant [simplification].
//! - Sodium hydrogen sulfate: NBS C500 heat of formation; heat capacity the
//!   mean of Na2SO4 and H2SO4 at 298.15 K [provisional]; no heat of fusion
//!   [simplification]. The NBS and NASA bases differ by a few kJ/mol.
//! - Acid solutions: the pure liquids plus the NBS heat of solution
//!   dHf(acid in n H2O) - dHf(liquid acid), linear in n between the printed
//!   points (the last point beyond them), with the pure liquids' heat
//!   capacities [simplification].
//! - The soda tower's dissolved salts: NBS C500 aqueous heats of formation,
//!   whatever the dilution, with the water's heat capacity only
//!   [simplification].

use std::sync::OnceLock;

use crate::{
    high_pressure::thermo::{Interval, evaluate_nasa, load_nasa_property, thermo},
    ledger::Ledger,
};

use super::{
    ATM_PA, GAS_CONSTANT, Mixture, NitreCake, NitricAcidSolution, NitricError, REFERENCE_K,
    Refusal, STANDARD_PA, SodaLiquor, SodaNitre, Species, SulfuricAcid, data_error, refused,
};

const CAL_J: f64 = 4.184;

#[derive(Debug)]
pub struct NitricThermo {
    sodium_nitrate: Vec<Interval>,
    sodium_sulfate: Vec<Interval>,
    sulfuric_acid: Vec<Interval>,
    nitric_liquid_formation: f64,
    nitric_liquid_cp: f64,
    /// (mol water per mol acid, heat of solution J/mol), from n = 0.
    sulfuric_solution: Vec<(f64, f64)>,
    nitric_solution: Vec<(f64, f64)>,
    /// J/mol at 298.15 K.
    pub sodium_hydrogen_sulfate_formation: f64,
    pub sodium_hydrogen_sulfate_cp: f64,
    sodium_carbonate_aqueous: f64,
    sodium_nitrite_aqueous: f64,
    sodium_nitrate_aqueous: f64,
}

fn scalar(ledger: &Ledger, id: &str) -> Result<f64, NitricError> {
    ledger
        .property(id)
        .and_then(|p| p.values.first().copied())
        .ok_or_else(|| NitricError::Data(format!("missing ledger property {id}")))
}

/// NBS heats of solution (J/mol) from pairs of (n, kcal/mol), and a value
/// for infinite dilution beyond the last pair.
fn solution_table(ledger: &Ledger, id: &str) -> Result<Vec<(f64, f64)>, NitricError> {
    let values = &ledger
        .property(id)
        .ok_or_else(|| NitricError::Data(format!("missing ledger property {id}")))?
        .values;
    if values.len() < 4 || !values.len().is_multiple_of(2) || values[0] != 0.0 {
        return Err(NitricError::Data(format!("{id}: pairs from n = 0")));
    }
    let liquid = values[1];
    Ok(values
        .as_chunks::<2>()
        .0
        .iter()
        .map(|p| (p[0], (p[1] - liquid) * 1000.0 * CAL_J))
        .collect())
}

fn solution_heat(table: &[(f64, f64)], n: f64) -> f64 {
    let last = table[table.len() - 1];
    if n >= last.0 {
        return last.1;
    }
    let i = table.windows(2).position(|w| n <= w[1].0).unwrap_or(0);
    let (a, b) = (table[i], table[i + 1]);
    a.1 + (b.1 - a.1) * (n - a.0) / (b.0 - a.0)
}

impl NitricThermo {
    fn load() -> Result<Self, NitricError> {
        let ledger = Ledger::builtin().map_err(data_error)?;
        let nasa = |s: &str| {
            load_nasa_property(&ledger, &format!("nitric.nasa.{s}.coefficients"))
                .map_err(NitricError::from)
        };
        let sodium_sulfate = nasa("sodium_sulfate")?;
        let sulfuric_acid = nasa("sulfuric_acid_liquid")?;
        let cp = (evaluate_nasa(&sodium_sulfate, REFERENCE_K)?.cp
            + evaluate_nasa(&sulfuric_acid, REFERENCE_K)?.cp)
            / 2.0;
        let kcal = |id: &str| Ok::<f64, NitricError>(scalar(&ledger, id)? * 1000.0 * CAL_J);
        Ok(Self {
            sodium_nitrate: nasa("sodium_nitrate")?,
            sodium_sulfate,
            sulfuric_acid,
            nitric_liquid_formation: scalar(
                &ledger,
                "nitric.nasa.nitric_acid_liquid.formation_enthalpy",
            )?,
            nitric_liquid_cp: scalar(&ledger, "nitric.nbs500.nitric_acid.liquid_heat_capacity")?
                * CAL_J,
            sulfuric_solution: solution_table(
                &ledger,
                "nitric.nbs500.sulfuric_acid.solution_formation_enthalpy",
            )?,
            nitric_solution: solution_table(
                &ledger,
                "nitric.nbs500.nitric_acid.solution_formation_enthalpy",
            )?,
            sodium_hydrogen_sulfate_formation: kcal(
                "nitric.nbs500.sodium_hydrogen_sulfate.formation_enthalpy",
            )?,
            sodium_hydrogen_sulfate_cp: cp,
            sodium_carbonate_aqueous: kcal(
                "nitric.nbs500.sodium_carbonate.aqueous_formation_enthalpy",
            )?,
            sodium_nitrite_aqueous: kcal(
                "nitric.nbs500.sodium_nitrite.aqueous_formation_enthalpy",
            )?,
            sodium_nitrate_aqueous: kcal(
                "nitric.nbs500.sodium_nitrate.aqueous_formation_enthalpy",
            )?,
        })
    }

    /// One mole of a gas at `t`, J/mol.
    pub fn gas_molar(&self, s: Species, t: f64) -> Result<f64, NitricError> {
        Ok(thermo()?.nasa_point(s.nasa(), t)?.h)
    }

    pub fn gas(&self, m: &Mixture, t: f64) -> Result<f64, NitricError> {
        let mut h = 0.0;
        for (s, n) in m.iter() {
            if n > 0.0 {
                h += n * self.gas_molar(s, t)?;
            }
        }
        Ok(h)
    }

    pub fn liquid_water_molar(&self, t: f64) -> Result<f64, NitricError> {
        Ok(thermo()?.liquid_water_enthalpy(t)?)
    }

    pub fn nitric_liquid_molar(&self, t: f64) -> f64 {
        self.nitric_liquid_formation + self.nitric_liquid_cp * (t - REFERENCE_K)
    }

    pub fn sulfuric_liquid_molar(&self, t: f64) -> Result<f64, NitricError> {
        Ok(evaluate_nasa(&self.sulfuric_acid, t)?.h)
    }

    pub fn sodium_nitrate_molar(&self, t: f64) -> Result<f64, NitricError> {
        Ok(evaluate_nasa(&self.sodium_nitrate, t)?.h)
    }

    pub fn sodium_sulfate_molar(&self, t: f64) -> Result<f64, NitricError> {
        Ok(evaluate_nasa(&self.sodium_sulfate, t)?.h)
    }

    pub fn sodium_hydrogen_sulfate_molar(&self, t: f64) -> f64 {
        self.sodium_hydrogen_sulfate_formation + self.sodium_hydrogen_sulfate_cp * (t - REFERENCE_K)
    }

    /// Heat of solution of one mole of H2SO4 in `n` mol of water, J/mol.
    pub fn sulfuric_solution_heat(&self, n: f64) -> f64 {
        solution_heat(&self.sulfuric_solution, n.max(0.0))
    }

    /// Heat of solution of one mole of HNO3 in `n` mol of water, J/mol.
    pub fn nitric_solution_heat(&self, n: f64) -> f64 {
        solution_heat(&self.nitric_solution, n.max(0.0))
    }

    pub fn sulfuric_solution(&self, a: &SulfuricAcid, t: f64) -> Result<f64, NitricError> {
        let mut h = a.water * self.liquid_water_molar(t)?;
        if a.sulfuric_acid > 0.0 {
            h += a.sulfuric_acid
                * (self.sulfuric_liquid_molar(t)?
                    + self.sulfuric_solution_heat(a.water / a.sulfuric_acid));
        }
        Ok(h)
    }

    pub fn nitric_solution(&self, a: &NitricAcidSolution, t: f64) -> Result<f64, NitricError> {
        let mut h = a.water * self.liquid_water_molar(t)?;
        if a.nitric_acid > 0.0 {
            h += a.nitric_acid
                * (self.nitric_liquid_molar(t)
                    + self.nitric_solution_heat(a.water / a.nitric_acid));
        }
        Ok(h)
    }

    pub fn soda_nitre(&self, n: &SodaNitre, t: f64) -> Result<f64, NitricError> {
        Ok(n.sodium_nitrate * self.sodium_nitrate_molar(t)?
            + n.sodium_sulfate * self.sodium_sulfate_molar(t)?
            + n.water * self.liquid_water_molar(t)?)
    }

    pub fn nitre_cake(&self, c: &NitreCake, t: f64) -> Result<f64, NitricError> {
        let mut h = c.sodium_hydrogen_sulfate * self.sodium_hydrogen_sulfate_molar(t);
        if c.sodium_sulfate > 0.0 {
            h += c.sodium_sulfate * self.sodium_sulfate_molar(t)?;
        }
        if c.sulfuric_acid > 0.0 {
            h += c.sulfuric_acid * self.sulfuric_liquid_molar(t)?;
        }
        if c.sodium_nitrate > 0.0 {
            h += c.sodium_nitrate * self.sodium_nitrate_molar(t)?;
        }
        Ok(h)
    }

    pub fn soda_liquor(&self, l: &SodaLiquor, t: f64) -> Result<f64, NitricError> {
        Ok(l.sodium_carbonate * self.sodium_carbonate_aqueous
            + l.sodium_nitrite * self.sodium_nitrite_aqueous
            + l.sodium_nitrate * self.sodium_nitrate_aqueous
            + l.water * self.liquid_water_molar(t)?)
    }

    /// ln K (bar basis) of the reaction with the stoichiometry `nu`.
    fn ln_k(&self, nu: &[(Species, f64)], t: f64) -> Result<f64, NitricError> {
        let mut g = 0.0;
        for (s, a) in nu {
            let p = thermo()?.nasa_point(s.nasa(), t)?;
            g += a * (p.h - t * p.s);
        }
        Ok(-g / (GAS_CONSTANT * t))
    }

    /// NO + 1/2 O2 <=> NO2.
    pub fn ln_k_oxidation(&self, t: f64) -> Result<f64, NitricError> {
        self.ln_k(
            &[
                (Species::NitrogenDioxide, 1.0),
                (Species::NitricOxide, -1.0),
                (Species::Oxygen, -0.5),
            ],
            t,
        )
    }

    /// 2 NO2 <=> N2O4.
    pub fn ln_k_dimer(&self, t: f64) -> Result<f64, NitricError> {
        self.ln_k(
            &[
                (Species::DinitrogenTetroxide, 1.0),
                (Species::NitrogenDioxide, -2.0),
            ],
            t,
        )
    }
}

pub fn nitric_thermo() -> Result<&'static NitricThermo, NitricError> {
    static T: OnceLock<Result<NitricThermo, NitricError>> = OnceLock::new();
    T.get_or_init(NitricThermo::load)
        .as_ref()
        .map_err(Clone::clone)
}

/// Bisection on an increasing function over (lo, hi).
fn bisect(mut lo: f64, mut hi: f64, f: impl Fn(f64) -> f64) -> f64 {
    for _ in 0..200 {
        let mid = 0.5 * (lo + hi);
        if mid <= lo || mid >= hi {
            break;
        }
        if f(mid) > 0.0 {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    0.5 * (lo + hi)
}

/// The N2O4 formed from `a` mol of NO2 (as monomer), beside `other` mol of
/// other gas at `pressure_bar`.
fn dimer(a: f64, other: f64, ln_k: f64, pressure_bar: f64) -> f64 {
    if a <= 0.0 {
        return 0.0;
    }
    bisect(0.0, 0.5 * a, |y| {
        let monomer = (a - 2.0 * y).max(0.0);
        let total = other + monomer + y;
        // ln(p_N2O4 / p_NO2^2) - ln K, increasing in y.
        (y / total * pressure_bar).ln() - 2.0 * (monomer / total * pressure_bar).ln() - ln_k
    })
}

/// The gas at equilibrium of both reactions at `t` and 1 atm. `inert` is
/// further gas (vapour over a liquid) that dilutes it.
pub fn equilibrate(m: &Mixture, t: f64, inert: f64) -> Result<Mixture, NitricError> {
    m.validate()?;
    if !(t.is_finite() && (200.0..=1200.0).contains(&t)) {
        return Err(refused(Refusal::TemperatureRange));
    }
    let nitrogen_oxides = m.nitrogen_oxide_n();
    if nitrogen_oxides <= 0.0 {
        return Ok(*m);
    }
    let th = nitric_thermo()?;
    let (k1, k2) = (th.ln_k_oxidation(t)?, th.ln_k_dimer(t)?);
    let pressure = ATM_PA / STANDARD_PA;
    // Oxygen as if every nitrogen oxide were NO.
    let free_oxygen = m.oxygen + 0.5 * (m.nitrogen_dioxide + 2.0 * m.dinitrogen_tetroxide);
    let mut rest = *m;
    rest.oxygen = 0.0;
    rest.nitric_oxide = 0.0;
    rest.nitrogen_dioxide = 0.0;
    rest.dinitrogen_tetroxide = 0.0;
    let others = rest.total() + inert;
    // State for x mol of N held as NO2 and N2O4.
    let state = |x: f64| {
        let nitric_oxide = (nitrogen_oxides - x).max(0.0);
        let oxygen = (free_oxygen - 0.5 * x).max(0.0);
        let y = dimer(x, others + nitric_oxide + oxygen, k2, pressure);
        (nitric_oxide, oxygen, (x - 2.0 * y).max(0.0), y)
    };
    let top = nitrogen_oxides.min(2.0 * free_oxygen);
    let x = if top <= 0.0 {
        0.0
    } else {
        bisect(0.0, top, |x| {
            let (no, o2, no2, y) = state(x);
            let total = others + no + o2 + no2 + y;
            let p = |n: f64| (n / total * pressure).max(1e-300).ln();
            p(no2) - p(no) - 0.5 * p(o2) - k1
        })
    };
    let (no, o2, no2, y) = state(x);
    let mut out = rest;
    out.nitric_oxide = no;
    out.oxygen = o2;
    out.nitrogen_dioxide = no2;
    out.dinitrogen_tetroxide = y;
    Ok(out)
}
