//! R3 (docs/core/R3a.md): the ammonia still's pre-heater. Lime-free
//! cross-current equilibrium stages strip the free ammonia (ammonium
//! carbonate/bicarbonate) as NH3 and CO2 before the lime is added.
//!
//! Data: the existing M3a constants only (pinned USGS PHREEQC phreeqc.dat /
//! pitzer.dat analytical laws: Kw, carbonic Ka1/Ka2, NH4+ Ka, Henry NH3/CO2).
//! Simplifications: ideal activities (gamma = 1, a_w = 1), ideal gas at
//! 1 atm, no carbamate (NH2COO-) species, no CO2 hydration/dehydration
//! kinetics, the same stage efficiency for NH3 and CO2, the carrier vapour
//! treated as clean at every stage (no NH3/CO2 already in the vapour, no
//! condensation), solvent mass constant during the stages.
use super::{ContactorDesign, RecoveryConditions, RecoveryError, Temperature, chemistry, require};
use crate::{
    brine_data::BrineDatabase,
    element::ElementTable,
    mixture::Mixture,
    species::{Phase, Species},
    units::AmountOfSubstance,
};
use serde::{Deserialize, Serialize};

/// One pre-heater stage, after its transfer (liquid inventories, mol).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PreheaterStage {
    /// Total dissolved carbonate (CO2(aq) + HCO3- + CO3^2-) left in the liquor.
    pub carbonate_mol: f64,
    /// Total ammonia (NH4+ + NH3(aq)) left in the liquor.
    pub ammonia_mol: f64,
    pub stripped_nh3_mol: f64,
    pub stripped_co2_mol: f64,
}

/// The pre-heated liquor and what the stages drove off.
#[derive(Debug, Clone, PartialEq)]
pub struct Preheated {
    /// The liquor, re-speciated at the still temperature (no carbamate).
    pub liquor: Mixture,
    pub stripped_nh3_mol: f64,
    pub stripped_co2_mol: f64,
    pub stages: Vec<PreheaterStage>,
    /// Carrier vapour each stage contacts, mol H2O(g).
    pub carrier_mol: f64,
    pub stage_efficiency: f64,
}

impl RecoveryConditions {
    /// Per-tray efficiency of the pre-heater, including the contact-time
    /// approach: the stripper's own trays (R1 fixed value or the R2 tray
    /// correlation); a packed still's pre-heater is sieve trays.
    pub fn preheater_stage_efficiency(&self) -> Result<f64, RecoveryError> {
        let approach = -(-self.contact_time_s / super::CONTACT_TIME_SCALE_S).exp_m1();
        let tray = match self.contactor {
            None => self.stage_efficiency,
            Some(ContactorDesign::Packed { .. }) => {
                let sieve = RecoveryConditions {
                    contactor: Some(ContactorDesign::SieveTray),
                    stages: self.preheater_stages,
                    ..*self
                };
                sieve.contactor_performance()?.stage_efficiency
            }
            Some(_) => self.contactor_performance()?.stage_efficiency,
        };
        let eta = tray * approach;
        require(
            eta.is_finite() && (0.0..=1.0).contains(&eta),
            "pre-heater efficiency failed",
        )?;
        Ok(eta)
    }
}

/// Acid-base constants at one temperature (molal, ideal activities).
#[derive(Debug, Clone, Copy)]
pub(super) struct Constants {
    pub(super) kw: f64,
    pub(super) ka1: f64,
    pub(super) ka2: f64,
    pub(super) kn: f64,
    henry_nh3: f64,
    henry_co2: f64,
}
impl Constants {
    pub(super) fn at(data: &BrineDatabase, t: f64) -> Result<Self, RecoveryError> {
        let k = |id: &str| -> Result<f64, RecoveryError> {
            let v = 10f64.powf(data.log10_k(id, Temperature(t)).map_err(chemistry)?);
            require(v.is_finite() && v > 0.0, "nonfinite acid-base constant")?;
            Ok(v)
        };
        Ok(Self {
            kw: k("kw")?,
            ka1: k("ka_carbonic_1")?,
            ka2: k("ka_carbonic_2")?,
            kn: k("ka_ammonium")?,
            henry_nh3: data
                .henry_mol_kg_atm("nh3", Temperature(t))
                .map_err(chemistry)?,
            henry_co2: data
                .henry_mol_kg_atm("co2", Temperature(t))
                .map_err(chemistry)?,
        })
    }
}

/// The acid-base system of a liquor: totals that the stages change, and the
/// spectator ions' charge.
#[derive(Debug, Clone, Copy)]
struct System {
    ammonia: f64,
    carbonate: f64,
    /// Net charge (mol e) of every aqueous ion outside NH4+/HCO3-/CO3^2-/H+/OH-.
    strong: f64,
    water_kg: f64,
}

/// Speciation at hydrogen-ion molality `h`, in equilibrium with a carrier of
/// `carrier` mol (0: closed liquor). Returns (NH3 molality, CO2 molality,
/// gas-phase moles of NH3, gas-phase moles of CO2).
fn at_h(s: &System, k: &Constants, h: f64, carrier: f64) -> (f64, f64, f64, f64) {
    let alpha_n = 1.0 + h / k.kn;
    let alpha_c = 1.0 + k.ka1 / h + k.ka1 * k.ka2 / (h * h);
    let liquid_n = k.henry_nh3 * s.water_kg * alpha_n;
    let liquid_c = k.henry_co2 * s.water_kg * alpha_c;
    let gas = |p: f64| {
        (
            if s.ammonia > 0.0 {
                s.ammonia * p / (p + liquid_n)
            } else {
                0.0
            },
            if s.carbonate > 0.0 {
                s.carbonate * p / (p + liquid_c)
            } else {
                0.0
            },
        )
    };
    let (x_n, x_c) = if carrier > 0.0 {
        // Total gas P (1 atm): P - G = x_N(P) + x_C(P). The right side is
        // concave in P, so the difference is convex with one root above G.
        let (mut lo, mut hi) = (carrier, carrier + s.ammonia + s.carbonate);
        for _ in 0..200 {
            let mid = 0.5 * (lo + hi);
            if mid <= lo || mid >= hi {
                break;
            }
            let (a, c) = gas(mid);
            if mid - carrier - a - c > 0.0 {
                hi = mid;
            } else {
                lo = mid;
            }
        }
        gas(0.5 * (lo + hi))
    } else {
        (0.0, 0.0)
    };
    let m_nh3 = (s.ammonia - x_n).max(0.0) / (s.water_kg * alpha_n);
    let m_co2 = (s.carbonate - x_c).max(0.0) / (s.water_kg * alpha_c);
    (m_nh3, m_co2, x_n, x_c)
}

/// Charge residual (mol/kg); increases with `h` (more NH4+, less carbonate).
fn charge(s: &System, k: &Constants, h: f64, carrier: f64) -> f64 {
    let (a, c, _, _) = at_h(s, k, h, carrier);
    s.strong / s.water_kg + a * h / k.kn + h
        - k.ka1 * c / h
        - 2.0 * k.ka1 * k.ka2 * c / (h * h)
        - k.kw / h
}

/// Hydrogen-ion molality of the liquor (bisection in log10 h, -16..2).
fn solve_h(s: &System, k: &Constants, carrier: f64) -> Result<f64, RecoveryError> {
    let (mut lo, mut hi) = (-16.0_f64, 2.0_f64);
    require(
        charge(s, k, 10f64.powf(lo), carrier) <= 0.0
            && charge(s, k, 10f64.powf(hi), carrier) >= 0.0,
        "pre-heater liquor outside the speciation range",
    )?;
    for _ in 0..200 {
        let mid = 0.5 * (lo + hi);
        if mid <= lo || mid >= hi {
            break;
        }
        if charge(s, k, 10f64.powf(mid), carrier) > 0.0 {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    Ok(10f64.powf(0.5 * (lo + hi)))
}

pub(super) struct Species7 {
    water: Species,
    ammonium: Species,
    ammonia: Species,
    co2: Species,
    bicarbonate: Species,
    carbonate: Species,
    hydrogen: Species,
    hydroxide: Species,
}
impl Species7 {
    pub(super) fn new(elements: &ElementTable) -> Result<Self, RecoveryError> {
        let s = |f, p| Species::parse(f, p, elements).map_err(chemistry);
        Ok(Self {
            water: s("H2O", Phase::Liquid)?,
            ammonium: s("NH4+", Phase::Aqueous)?,
            ammonia: s("NH3", Phase::Aqueous)?,
            co2: s("CO2", Phase::Aqueous)?,
            bicarbonate: s("HCO3-", Phase::Aqueous)?,
            carbonate: s("CO3^2-", Phase::Aqueous)?,
            hydrogen: s("H+", Phase::Aqueous)?,
            hydroxide: s("OH-", Phase::Aqueous)?,
        })
    }
    fn acid_base(&self, s: &Species) -> bool {
        [
            &self.ammonium,
            &self.ammonia,
            &self.co2,
            &self.bicarbonate,
            &self.carbonate,
            &self.hydrogen,
            &self.hydroxide,
        ]
        .contains(&s)
    }
}

/// Lime-free stages on the liquid of `liquor` (solids, gases and other
/// species are carried through unchanged). `carrier_mol` of clean vapour
/// contacts every stage; `eta` scales each stage's equilibrium transfer.
pub(super) fn run(
    liquor: &Mixture,
    data: &BrineDatabase,
    elements: &ElementTable,
    temperature_k: f64,
    stages: u32,
    eta: f64,
    carrier_mol: f64,
) -> Result<Preheated, RecoveryError> {
    let sp = Species7::new(elements)?;
    let n = |s: &Species| liquor.amount(s).0;
    let water_mol = n(&sp.water);
    let water_kg = water_mol
        * sp.water
            .formula()
            .molar_mass(elements)
            .map_err(chemistry)?
            .0;
    require(
        water_kg.is_finite() && water_kg > 0.0,
        "pre-heater needs liquid water",
    )?;
    let mut strong = 0.0;
    for (species, amount) in liquor.amounts() {
        if species.phase() == Phase::Aqueous && !sp.acid_base(species) {
            strong += f64::from(species.formula().charge_number()) * amount.0;
        }
    }
    let mut system = System {
        ammonia: n(&sp.ammonium) + n(&sp.ammonia),
        carbonate: n(&sp.co2) + n(&sp.bicarbonate) + n(&sp.carbonate),
        strong,
        water_kg,
    };
    // Oxygen held by the acid-base species and the solvent (the stages only
    // remove CO2, i.e. 2 O per C); the solvent is recomputed from it.
    let oxygen = water_mol
        + 3.0 * (n(&sp.bicarbonate) + n(&sp.carbonate))
        + 2.0 * n(&sp.co2)
        + n(&sp.hydroxide);
    let k = Constants::at(data, temperature_k)?;
    let mut profile = Vec::with_capacity(stages as usize);
    let (mut total_n, mut total_c) = (0.0, 0.0);
    if carrier_mol > 0.0 && eta > 0.0 {
        for _ in 0..stages {
            let h = solve_h(&system, &k, carrier_mol)?;
            let (_, _, x_n, x_c) = at_h(&system, &k, h, carrier_mol);
            let x_n = (eta * x_n).min(system.ammonia).max(0.0);
            let x_c = (eta * x_c).min(system.carbonate).max(0.0);
            system.ammonia -= x_n;
            system.carbonate -= x_c;
            total_n += x_n;
            total_c += x_c;
            profile.push(PreheaterStage {
                carbonate_mol: system.carbonate,
                ammonia_mol: system.ammonia,
                stripped_nh3_mol: x_n,
                stripped_co2_mol: x_c,
            });
        }
    } else {
        for _ in 0..stages {
            profile.push(PreheaterStage {
                carbonate_mol: system.carbonate,
                ammonia_mol: system.ammonia,
                stripped_nh3_mol: 0.0,
                stripped_co2_mol: 0.0,
            });
        }
    }
    // Closed liquor at the still temperature, without carbamate. H+/OH-
    // are folded into the NH4+/NH3 split; H+ is kept only when the liquor
    // has lost more ammonia than its fixed ammonium (acidic NH4Cl).
    let h = solve_h(&system, &k, 0.0)?;
    let alpha_c = 1.0 + k.ka1 / h + k.ka1 * k.ka2 / (h * h);
    let c = system.carbonate;
    let mut co2 = c / alpha_c;
    let mut hco3 = c * (k.ka1 / h) / alpha_c;
    let mut co3 = c * (k.ka1 * k.ka2 / (h * h)) / alpha_c;
    // Exact carbon: the remainder goes to the largest species.
    let rest = c - co2 - hco3 - co3;
    if co2 >= hco3 && co2 >= co3 {
        co2 += rest;
    } else if hco3 >= co3 {
        hco3 += rest;
    } else {
        co3 += rest;
    }
    let (co2, hco3, co3) = (co2.max(0.0), hco3.max(0.0), co3.max(0.0));
    let needed = -system.strong + hco3 + 2.0 * co3;
    let (ammonium, ammonia, hydrogen, hydroxide) = if needed < 0.0 {
        (0.0, system.ammonia, 0.0, -needed)
    } else if needed <= system.ammonia {
        (needed, system.ammonia - needed, 0.0, 0.0)
    } else {
        (system.ammonia, 0.0, needed - system.ammonia, 0.0)
    };
    let water = oxygen - 2.0 * total_c - 3.0 * (hco3 + co3) - 2.0 * co2 - hydroxide;
    require(
        water.is_finite() && water > 0.0,
        "pre-heater solvent balance",
    )?;
    let mut out = liquor.clone();
    for (species, amount) in [
        (&sp.water, water),
        (&sp.ammonium, ammonium),
        (&sp.ammonia, ammonia),
        (&sp.co2, co2),
        (&sp.bicarbonate, hco3),
        (&sp.carbonate, co3),
        (&sp.hydrogen, hydrogen),
        (&sp.hydroxide, hydroxide),
    ] {
        out.set_amount(species.clone(), AmountOfSubstance(amount))
            .map_err(chemistry)?;
    }
    // Elements and charge: liquor = out + driven-off NH3 and CO2.
    let before = liquor.element_amounts().map_err(chemistry)?;
    let after = out.element_amounts().map_err(chemistry)?;
    for (element, n0) in &before {
        let removed = match element.as_str() {
            "N" => total_n,
            "C" => total_c,
            "H" => 3.0 * total_n,
            "O" => 2.0 * total_c,
            _ => 0.0,
        };
        let n1 = after.get(element).map_or(0.0, |x| x.0);
        require(
            (n0.0 - removed - n1).abs() <= 1e-9 * (1.0 + n0.0.abs()),
            "pre-heater element balance",
        )?;
    }
    require(
        out.total_charge().map_err(chemistry)?.0.abs()
            <= 1e-9 * (1.0 + system.ammonia + system.carbonate + strong.abs()),
        "pre-heater charge balance",
    )?;
    Ok(Preheated {
        liquor: out,
        stripped_nh3_mol: total_n,
        stripped_co2_mol: total_c,
        stages: profile,
        carrier_mol,
        stage_efficiency: eta,
    })
}

/// Free/fixed bookkeeping helper for tests and reports: total ammonia and
/// carbonate of a liquor (mol).
/// R3c.1 (docs/core/R3c.md 13 章): the **stoichiometric slaked lime** of a
/// liquor, mol Ca(OH)2: the lime that frees all its ammonia and precipitates
/// all its carbonate as calcite (PROC3's carbonate-first liming). In that
/// end state every C is in CaCO3, every N is NH3 and the solution's other
/// ions are balanced by Ca2+, so Ca = C_total + ½(Cl- − Na+ − …); with the
/// liquor's charge balance (NH4+ + Na+ + H+ = Cl- + HCO3- + 2 CO3^2- + OH-)
/// this is CO2(aq) + ½(NH4+ + HCO3- + H+ − OH-): CO2(aq) and HCO3- each
/// take one Ca(OH)2 (HCO3- frees one NH4+ with it), CO3^2- takes one and
/// frees two NH4+, every other NH4+ takes ½. A carbonate-free NH4Cl solution
/// gives ½ NH4+ (R1's definition, bit for bit).
pub fn lime_stoichiometric_mol(
    liquor: &Mixture,
    elements: &ElementTable,
) -> Result<f64, RecoveryError> {
    let sp = Species7::new(elements)?;
    let n = |s: &Species| liquor.amount(s).0;
    let mol = n(&sp.co2)
        + 0.5 * (n(&sp.ammonium) + n(&sp.bicarbonate) + n(&sp.hydrogen) - n(&sp.hydroxide));
    require(mol.is_finite(), "nonfinite stoichiometric lime")?;
    Ok(mol.max(0.0))
}

pub fn ammonia_and_carbonate(
    liquor: &Mixture,
    elements: &ElementTable,
) -> Result<(f64, f64), RecoveryError> {
    let sp = Species7::new(elements)?;
    let n = |s: &Species| liquor.amount(s).0;
    Ok((
        n(&sp.ammonium) + n(&sp.ammonia),
        n(&sp.co2) + n(&sp.bicarbonate) + n(&sp.carbonate),
    ))
}
