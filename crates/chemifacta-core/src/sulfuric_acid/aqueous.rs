//! Dilute aqueous sulfur(IV)/(VI) speciation at 298.15 K with Henry
//! partition into a closed headspace and BaSO3/BaSO4 solubility.
//!
//! Constants: SO2(aq)/HSO3-/SO3^2- and SO2 Henry from the pinned LLNL
//! database (llnl.dat), HSO4- and Kw and BaSO4 from the existing M2 data,
//! BaSO3 from the IUPAC-NIST Solubility Data Series (TENTATIVE). Activities
//! are ideal (molality), so concentrated acid is outside the validated range;
//! a warning is returned. This answers qualitative laboratory questions such
//! as "does the barium precipitate dissolve in dilute HCl?".

use std::collections::BTreeMap;

use super::{ATMOSPHERE_PA, REFERENCE_K, SulfuricAcidModel, SulfuricError, invalid, set};
use crate::{
    mixture::Mixture,
    species::Species,
    units::{Pressure, Temperature},
};

#[derive(Debug, Clone, PartialEq)]
pub struct SpeciationResult {
    /// Aqueous species, H2O(l) and any BaSO3(s)/BaSO4(s), at 298.15 K.
    pub solution: Mixture,
    /// SO2(g) in the closed headspace (empty without one).
    pub headspace: Mixture,
    pub ph: f64,
    pub ionic_strength_mol_kg: f64,
    pub molalities: BTreeMap<String, f64>,
    pub barium_sulfate_mol: f64,
    pub barium_sulfite_mol: f64,
    pub headspace_so2_mol: f64,
    pub warnings: Vec<String>,
}

/// Barium chloride test followed by dilute hydrochloric acid.
#[derive(Debug, Clone, PartialEq)]
pub struct PrecipitateTest {
    pub precipitate_before_acid_mol: f64,
    pub barium_sulfate_before_mol: f64,
    pub barium_sulfite_before_mol: f64,
    pub precipitate_after_acid_mol: f64,
    pub barium_sulfate_after_mol: f64,
    pub barium_sulfite_after_mol: f64,
    /// Precipitate formed and then fell below the visibility threshold.
    pub dissolved_in_acid: bool,
    pub precipitate_formed: bool,
    pub after_acid: SpeciationResult,
}

/// Smallest solid amount reported as a visible precipitate [暫定 game setting].
pub const VISIBLE_PRECIPITATE_MOL: f64 = 1e-6;

struct Constants {
    k1: f64,
    k2: f64,
    henry: f64,
    ka_bisulfate: f64,
    kw: f64,
    ksp_sulfate: f64,
    ksp_sulfite: f64,
}

impl SulfuricAcidModel {
    fn aqueous_constants(&self) -> Result<Constants, SulfuricError> {
        let t = REFERENCE_K;
        let a = &self.data.aqueous;
        let l_hso3 = a.log10_k("sulfite_protonation", t)?;
        let l_so2 = a.log10_k("sulfur_dioxide_from_sulfite", t)?;
        let m2 = |id: &str| {
            self.equilibrium
                .log10_k(id, Temperature(t), Pressure(100_000.0))
                .map_err(super::chemistry)
        };
        let p = |x: f64| 10f64.powf(x);
        Ok(Constants {
            // SO2(aq) + H2O = H+ + HSO3-.
            k1: p(l_hso3 - l_so2),
            // HSO3- = H+ + SO3^2-.
            k2: p(-l_hso3),
            henry: p(a.log10_k("sulfur_dioxide_henry", t)?),
            ka_bisulfate: p(m2("ka_bisulfate")?),
            kw: p(m2("kw")?),
            ksp_sulfate: p(m2("ksp_baso4")?),
            ksp_sulfite: p(a.log10_k("ksp_barium_sulfite", t)?),
        })
    }

    /// pKa1 and pKa2 of aqueous SO2 at 298.15 K (analytic llnl.dat form).
    pub fn sulfurous_pka(&self) -> Result<(f64, f64), SulfuricError> {
        let c = self.aqueous_constants()?;
        Ok((-c.k1.log10(), -c.k2.log10()))
    }

    /// Henry constant of SO2 at `temperature_k`, mol/(kg-water atm).
    pub fn so2_henry_mol_kg_atm(&self, temperature_k: f64) -> Result<f64, SulfuricError> {
        Ok(10f64.powf(
            self.data
                .aqueous
                .log10_k("sulfur_dioxide_henry", temperature_k)?,
        ))
    }

    /// Equilibrate a closed dilute solution at 298.15 K. `inventory` may hold
    /// H2O(l), H2SO4(l), the S(IV)/S(VI) aqueous species, SO2(g), H+, OH-,
    /// Na+, Cl-, Ba2+, BaSO3(s), BaSO4(s). `headspace_m3` >= 0 is a closed
    /// gas volume in contact with the liquid.
    pub fn speciate(
        &self,
        inventory: &Mixture,
        headspace_m3: f64,
    ) -> Result<SpeciationResult, SulfuricError> {
        let sp = &self.species;
        let allowed: [&Species; 15] = [
            &sp.water,
            &sp.acid,
            &sp.so2_aq,
            &sp.so2,
            &sp.hso3_ion,
            &sp.so3_ion,
            &sp.hso4_ion,
            &sp.so4_ion,
            &sp.h_ion,
            &sp.oh_ion,
            &sp.na_ion,
            &sp.cl_ion,
            &sp.ba_ion,
            &sp.barium_sulfite,
            &sp.barium_sulfate,
        ];
        for s in inventory.amounts().keys() {
            if !allowed.contains(&s) {
                return Err(invalid(&format!("speciation does not support {s:?}")));
            }
        }
        if !(headspace_m3.is_finite() && headspace_m3 >= 0.0) {
            return Err(invalid("headspace volume"));
        }
        if inventory.total_charge().map_err(super::chemistry)?.0.abs() > 1e-6 {
            return Err(invalid("speciation input must be charge neutral"));
        }
        let n = |s: &Species| inventory.amount(s).0;
        let water_kg = n(&sp.water) * self.water_molar_kg();
        if water_kg <= 0.0 {
            return Err(invalid("speciation needs liquid water"));
        }
        let s4 =
            n(&sp.so2_aq) + n(&sp.so2) + n(&sp.hso3_ion) + n(&sp.so3_ion) + n(&sp.barium_sulfite);
        let s6 = n(&sp.acid) + n(&sp.hso4_ion) + n(&sp.so4_ion) + n(&sp.barium_sulfate);
        let na = n(&sp.na_ion);
        let cl = n(&sp.cl_ion);
        let ba = n(&sp.ba_ion) + n(&sp.barium_sulfite) + n(&sp.barium_sulfate);
        let c = self.aqueous_constants()?;
        let w = water_kg;
        // Gas mol per (mol/kg SO2(aq)) in the closed headspace.
        let gas_factor =
            ATMOSPHERE_PA * headspace_m3 / (Self::gas_constant() * REFERENCE_K * c.henry);

        struct Sol {
            m_so4: f64,
            m_hso4: f64,
            m_so3: f64,
            m_hso3: f64,
            m_so2: f64,
            m_ba: f64,
            s_baso4: f64,
            s_baso3: f64,
            gas: f64,
            m_oh: f64,
        }
        let solve_at = |h: f64| -> Sol {
            let f6 = 1.0 / (1.0 + h / c.ka_bisulfate);
            let a = h / c.k2;
            let b = h * h / (c.k1 * c.k2);
            let g4 = w * (1.0 + a + b) + gas_factor * b;
            let solids = |m_ba: f64| {
                let s_baso4 = if m_ba > 0.0 {
                    (s6 - w * c.ksp_sulfate / (m_ba * f6)).max(0.0)
                } else {
                    0.0
                };
                let s_baso3 = if m_ba > 0.0 {
                    (s4 - g4 * c.ksp_sulfite / m_ba).max(0.0)
                } else {
                    0.0
                };
                (s_baso4, s_baso3)
            };
            let mut m_ba = 0.0;
            if ba > 0.0 {
                let mut hi = (ba / w).ln();
                let mut lo = hi - 80.0;
                for _ in 0..200 {
                    let mid = 0.5 * (lo + hi);
                    let m = mid.exp();
                    let (x, y) = solids(m);
                    if m * w + x + y - ba > 0.0 {
                        hi = mid;
                    } else {
                        lo = mid;
                    }
                }
                m_ba = (0.5 * (lo + hi)).exp();
            }
            let (s_baso4, s_baso3) = solids(m_ba);
            let m_so4 = if s_baso4 > 0.0 {
                c.ksp_sulfate / m_ba
            } else {
                f6 * s6 / w
            };
            let m_so3 = if s_baso3 > 0.0 {
                c.ksp_sulfite / m_ba
            } else {
                s4 / g4
            };
            Sol {
                m_so4,
                m_hso4: m_so4 * h / c.ka_bisulfate,
                m_so3,
                m_hso3: m_so3 * a,
                m_so2: m_so3 * b,
                m_ba,
                s_baso4,
                s_baso3,
                gas: gas_factor * m_so3 * b,
                m_oh: c.kw / h,
            }
        };
        let charge = |h: f64, s: &Sol| {
            w * (h + 2.0 * s.m_ba - s.m_oh - s.m_hso4 - 2.0 * s.m_so4 - s.m_hso3 - 2.0 * s.m_so3)
                + na
                - cl
        };
        let (mut lo, mut hi) = (
            -18.0 * std::f64::consts::LN_10,
            3.0 * std::f64::consts::LN_10,
        );
        for _ in 0..300 {
            let mid = 0.5 * (lo + hi);
            let h = mid.exp();
            if charge(h, &solve_at(h)) > 0.0 {
                hi = mid;
            } else {
                lo = mid;
            }
        }
        let h = (0.5 * (lo + hi)).exp();
        let s = solve_at(h);
        let mut solution = Mixture::new();
        set(&mut solution, &sp.h_ion, h * w)?;
        set(&mut solution, &sp.oh_ion, s.m_oh * w)?;
        set(&mut solution, &sp.na_ion, na)?;
        set(&mut solution, &sp.cl_ion, cl)?;
        set(&mut solution, &sp.ba_ion, s.m_ba * w)?;
        set(&mut solution, &sp.so4_ion, s.m_so4 * w)?;
        set(&mut solution, &sp.hso4_ion, s.m_hso4 * w)?;
        set(&mut solution, &sp.so3_ion, s.m_so3 * w)?;
        set(&mut solution, &sp.hso3_ion, s.m_hso3 * w)?;
        set(&mut solution, &sp.so2_aq, s.m_so2 * w)?;
        set(&mut solution, &sp.barium_sulfate, s.s_baso4)?;
        set(&mut solution, &sp.barium_sulfite, s.s_baso3)?;
        let mut headspace = Mixture::new();
        set(&mut headspace, &sp.so2, s.gas)?;
        // Water from the oxygen balance (speciation exchanges O with water).
        let o_in = inventory
            .element_amounts()
            .map_err(super::chemistry)?
            .get("O")
            .map_or(0.0, |v| v.0);
        let o_species = solution
            .element_amounts()
            .map_err(super::chemistry)?
            .get("O")
            .map_or(0.0, |v| v.0)
            + 2.0 * s.gas;
        set(&mut solution, &sp.water, o_in - o_species)?;
        self.check_conservation(&[inventory], &[&solution, &headspace], "speciation")?;
        let mut molalities = BTreeMap::new();
        let mut ionic = 0.0;
        for (sp_, m) in solution.amounts() {
            if sp_.phase() == crate::species::Phase::Aqueous {
                let molal = m.0 / w;
                ionic += 0.5 * molal * f64::from(sp_.formula().charge_number()).powi(2);
                molalities.insert(format!("{:?}", sp_.formula()), molal);
            }
        }
        let mut warnings = vec![
            "Ideal activities (molality) at 298.15 K; S(IV) constants from llnl.dat, HSO4-/Kw/BaSO4 from M2, BaSO3 Ksp TENTATIVE (IUPAC-NIST SDS 26); independent evaluations, not one consistent dataset".into(),
            "Solvent mass for molalities taken from the input water; NO/NO2 dissolution and sulfite oxidation are not modelled".into(),
        ];
        if ionic > 0.1 {
            warnings.push(format!(
                "Ionic strength {ionic:.3} mol/kg: ideal activities are outside their useful range; results are qualitative"
            ));
        }
        Ok(SpeciationResult {
            ph: -(h).log10(),
            ionic_strength_mol_kg: ionic,
            molalities,
            barium_sulfate_mol: s.s_baso4,
            barium_sulfite_mol: s.s_baso3,
            headspace_so2_mol: s.gas,
            solution,
            headspace,
            warnings,
        })
    }

    /// Add `bacl2_mol` BaCl2 (as ions), then `hcl_mol` HCl, equilibrating
    /// after each addition (no headspace). The input is an analysed solution.
    pub fn barium_chloride_test(
        &self,
        solution: &Mixture,
        bacl2_mol: f64,
        hcl_mol: f64,
    ) -> Result<PrecipitateTest, SulfuricError> {
        if !(bacl2_mol.is_finite() && bacl2_mol >= 0.0 && hcl_mol.is_finite() && hcl_mol >= 0.0) {
            return Err(invalid("reagent amounts"));
        }
        let sp = &self.species;
        let mut m = solution.clone();
        super::add(&mut m, &sp.ba_ion, bacl2_mol)?;
        super::add(&mut m, &sp.cl_ion, 2.0 * bacl2_mol)?;
        let first = self.speciate(&m, 0.0)?;
        let mut acidified = first.solution.clone();
        super::add(&mut acidified, &sp.h_ion, hcl_mol)?;
        super::add(&mut acidified, &sp.cl_ion, hcl_mol)?;
        let after = self.speciate(&acidified, 0.0)?;
        let before = first.barium_sulfate_mol + first.barium_sulfite_mol;
        let left = after.barium_sulfate_mol + after.barium_sulfite_mol;
        let formed = before >= VISIBLE_PRECIPITATE_MOL;
        Ok(PrecipitateTest {
            precipitate_before_acid_mol: before,
            barium_sulfate_before_mol: first.barium_sulfate_mol,
            barium_sulfite_before_mol: first.barium_sulfite_mol,
            precipitate_after_acid_mol: left,
            barium_sulfate_after_mol: after.barium_sulfate_mol,
            barium_sulfite_after_mol: after.barium_sulfite_mol,
            dissolved_in_acid: formed && left < VISIBLE_PRECIPITATE_MOL,
            precipitate_formed: formed,
            after_acid: after,
        })
    }

    /// pH after adding `naoh_mol` NaOH (as ions) to an analysed solution.
    pub fn titration_ph(&self, solution: &Mixture, naoh_mol: f64) -> Result<f64, SulfuricError> {
        if !(naoh_mol.is_finite() && naoh_mol >= 0.0) {
            return Err(invalid("titrant amount"));
        }
        let sp = &self.species;
        let mut m = solution.clone();
        super::add(&mut m, &sp.na_ion, naoh_mol)?;
        super::add(&mut m, &sp.oh_ion, naoh_mol)?;
        Ok(self.speciate(&m, 0.0)?.ph)
    }
}
