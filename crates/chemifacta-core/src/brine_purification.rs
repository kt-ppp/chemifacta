//! PROC5: explicit 25 C lime/soda charge, equilibrium, clarification,
//! filtration and finite displacement washing. No wall deposition or perks.
//! Concentration of raw water is outside this operation.
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::{
    brine::{self, BrineError, BrineInput, BrineOptions, BrineResult, GasBoundary},
    brine_data::BrineDatabase,
    element::ElementTable,
    mixture::{Mixture, MixtureError},
    pitzer::PitzerDatabase,
    species::{Phase, Species},
    units::{AmountOfSubstance, Temperature},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PurificationMethod {
    Bypass,
    LimeSoda,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PurificationSettings {
    pub method: PurificationMethod,
    pub lime_stoichiometric_ratio: f64,
    pub soda_stoichiometric_ratio: f64,
    pub settling_time_s: f64,
    pub liquid_depth_m: f64,
    pub settling_velocity_m_s: f64,
    pub filter_solid_capture: f64,
    pub sludge_liquid_fraction: f64,
    pub wash_water_kg_per_kg_dry_solid: f64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Defaults {
    schema_version: u32,
    classification: String,
    source: String,
    defaults: PurificationSettings,
}

impl PurificationSettings {
    pub fn bundled() -> Result<Self, PurificationError> {
        let d: Defaults = toml::from_str(include_str!(
            "../../../data/process/brine-purification.toml"
        ))
        .map_err(|e| PurificationError::Invalid(e.to_string()))?;
        if d.schema_version != 1
            || d.classification != "provisional_engineering_assumptions"
            || d.source.trim().is_empty()
        {
            return Err(PurificationError::Invalid("defaults provenance".into()));
        }
        d.defaults.validate()?;
        Ok(d.defaults)
    }

    pub fn validate(&self) -> Result<(), PurificationError> {
        let bounded = |x: f64, high: f64| x.is_finite() && (0.0..=high).contains(&x);
        if !bounded(self.lime_stoichiometric_ratio, 10.0)
            || !bounded(self.soda_stoichiometric_ratio, 10.0)
            || !bounded(self.settling_time_s, 604800.0)
            || !self.liquid_depth_m.is_finite()
            || !(0.01..=100.0).contains(&self.liquid_depth_m)
            || !bounded(self.settling_velocity_m_s, 1.0)
            || !bounded(self.filter_solid_capture, 1.0)
            || !bounded(self.sludge_liquid_fraction, 1.0)
            || !bounded(self.wash_water_kg_per_kg_dry_solid, 100.0)
        {
            return Err(PurificationError::Invalid("purification settings".into()));
        }
        Ok(())
    }

    /// An explicit dosing rule, not a measurement or a minimum-equilibrium
    /// demand. Added lime's calcium is included in the carbonate charge.
    pub fn charge_for(
        &self,
        raw: &Mixture,
        elements: &ElementTable,
    ) -> Result<PurificationCharge, PurificationError> {
        self.validate()?;
        if self.method == PurificationMethod::Bypass {
            return Ok(PurificationCharge::default());
        }
        let atoms = raw.element_amounts()?;
        let mg = atoms.get("Mg").map_or(0.0, |n| n.0);
        let ca = atoms.get("Ca").map_or(0.0, |n| n.0);
        let lime_mol = mg * self.lime_stoichiometric_ratio;
        let soda_mol = (ca + lime_mol) * self.soda_stoichiometric_ratio;
        // Meter wash water from expected dry solid, not from a desired purity.
        // The actual precipitated amount is solved below and may differ.
        let dry = mg * molar_mass("Mg(OH)2", elements)?
            + (ca + lime_mol) * molar_mass("CaCO3", elements)?;
        Ok(PurificationCharge {
            lime_mol,
            soda_mol,
            wash_water_kg: dry * self.wash_water_kg_per_kg_dry_solid,
        })
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct PurificationCharge {
    pub lime_mol: f64,
    pub soda_mol: f64,
    pub wash_water_kg: f64,
}

impl PurificationCharge {
    /// The caller must supply/consume this finite inventory. The core never
    /// erases a chemical from an external reservoir or creates a free reagent.
    pub fn inventory(&self, e: &ElementTable) -> Result<Mixture, PurificationError> {
        let mut m = Mixture::new();
        for (f, p, n) in [
            ("Ca(OH)2", Phase::Solid, self.lime_mol),
            ("Na2CO3", Phase::Solid, self.soda_mol),
            (
                "H2O",
                Phase::Liquid,
                self.wash_water_kg / molar_mass("H2O", e)?,
            ),
        ] {
            add(&mut m, species(f, p, e)?, n)?;
        }
        Ok(m)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PurificationResult {
    pub clarified: Mixture,
    pub sludge: Mixture,
    /// Explicit reagent/wash boundary supplied by the caller.
    pub charge: Mixture,
    /// Before physical separation; includes input solids that remain.
    pub equilibrium: Option<BrineResult>,
    pub precipitable_solid_kg: f64,
    pub carried_solid_kg: f64,
    pub capture_fraction: f64,
    pub warnings: Vec<String>,
}

#[derive(Debug, Error)]
pub enum PurificationError {
    #[error("invalid brine purification: {0}")]
    Invalid(String),
    #[error(transparent)]
    Brine(#[from] BrineError),
    #[error(transparent)]
    Mixture(#[from] MixtureError),
}

fn species(f: &str, p: Phase, e: &ElementTable) -> Result<Species, PurificationError> {
    Species::parse(f, p, e).map_err(|x| PurificationError::Invalid(x.to_string()))
}
fn molar_mass(f: &str, e: &ElementTable) -> Result<f64, PurificationError> {
    species(f, Phase::Solid, e)?
        .formula()
        .molar_mass(e)
        .map(|m| m.0)
        .map_err(|x| PurificationError::Invalid(x.to_string()))
}
fn add(m: &mut Mixture, s: Species, n: f64) -> Result<(), PurificationError> {
    m.set_amount(s.clone(), AmountOfSubstance(m.amount(&s).0 + n))?;
    Ok(())
}

/// Neutral-salt bookkeeping -> charge-balanced ions. This is a representation
/// conversion, not a chemical purification. Solvent and all other species stay.
pub fn ionize(input: &Mixture, e: &ElementTable) -> Result<Mixture, PurificationError> {
    let mut out = Mixture::new();
    for (s, n) in input.amounts() {
        let salts: &[(&str, &[(&str, f64)])] = &[
            // Strong-electrolyte bookkeeping for existing aqueous pollutants;
            // unionized HCl/ion pairs are outside this brine model.
            ("HCl", &[("H+", 1.0), ("Cl-", 1.0)]),
            ("NH4Cl", &[("NH4+", 1.0), ("Cl-", 1.0)]),
            ("NaOH", &[("Na+", 1.0), ("OH-", 1.0)]),
            ("KOH", &[("K+", 1.0), ("OH-", 1.0)]),
            ("NaCl", &[("Na+", 1.0), ("Cl-", 1.0)]),
            ("KCl", &[("K+", 1.0), ("Cl-", 1.0)]),
            ("MgCl2", &[("Mg^2+", 1.0), ("Cl-", 2.0)]),
            ("CaCl2", &[("Ca^2+", 1.0), ("Cl-", 2.0)]),
            ("Na2SO4", &[("Na+", 2.0), ("SO4^2-", 1.0)]),
            ("Na2CO3", &[("Na+", 2.0), ("CO3^2-", 1.0)]),
        ];
        let mut terms = &[][..];
        for (f, ions) in salts {
            if (s.phase() == Phase::Aqueous || (s.phase() == Phase::Solid && *f == "Na2CO3"))
                && s.formula() == species(f, s.phase(), e)?.formula()
            {
                terms = *ions;
                break;
            }
        }
        if terms.is_empty() {
            add(&mut out, s.clone(), n.0)?;
        } else {
            for (f, k) in terms {
                add(&mut out, species(f, Phase::Aqueous, e)?, n.0 * k)?;
            }
        }
    }
    Ok(out)
}

/// One physical batch; amounts may also be one second of a steady flow.
/// Residence is imposed in seconds independently of this inventory's scale.
/// Washing is a finite mixing/displacement stage with frozen solids; no
/// dissolution kinetics, nucleation delay, wall adhesion or excess heat model.
pub fn purify(
    raw: &Mixture,
    charge: PurificationCharge,
    settings: &PurificationSettings,
    db: &BrineDatabase,
    pitzer: &PitzerDatabase,
    e: &ElementTable,
) -> Result<PurificationResult, PurificationError> {
    purify_with_input_charge_tolerance(raw, charge, settings, db, pitzer, e, 0.0)
}
/// Finite-stock adapter: an explicitly propagated charge uncertainty from
/// integer constituent masses. It changes acceptance, never any input atom.
#[allow(clippy::too_many_arguments)]
pub fn purify_with_input_charge_tolerance(
    raw: &Mixture,
    charge: PurificationCharge,
    settings: &PurificationSettings,
    db: &BrineDatabase,
    pitzer: &PitzerDatabase,
    e: &ElementTable,
    input_charge_tolerance_c: f64,
) -> Result<PurificationResult, PurificationError> {
    settings.validate()?;
    if !input_charge_tolerance_c.is_finite() || input_charge_tolerance_c < 0.0 {
        return Err(PurificationError::Invalid(
            "boundary charge uncertainty".into(),
        ));
    }
    let charged = charge.inventory(e)?;
    if settings.method == PurificationMethod::Bypass {
        if !charged.amounts().is_empty() {
            return Err(PurificationError::Invalid("reagents on a bypass".into()));
        }
        let mut clarified = raw.clone();
        let q = clarified.total_charge()?.0;
        let bound = chained_charge_bound(&clarified)?;
        let tol = bound + input_charge_tolerance_c;
        if q.abs() > tol {
            return Err(BrineError::Invalid(format!(
                "electroneutral inventory required ({tol} C); residual={q:e} C"
            ))
            .into());
        }
        if q != 0.0 {
            let delta_h = -q / crate::units::FARADAY_CONSTANT_C_PER_MOL;
            let h_before = clarified.element_amounts()?.get("H").map_or(0.0, |n| n.0);
            if delta_h.abs() > 2e-9 + 2e-9 * h_before.abs() {
                return Err(BrineError::Conservation("H".into()).into());
            }
            if delta_h > 0.0 {
                add(&mut clarified, species("H+", Phase::Aqueous, e)?, delta_h)?;
            } else {
                let water = species("H2O", Phase::Liquid, e)?;
                let drop = -delta_h;
                let have = clarified.amount(&water).0;
                if have < drop {
                    return Err(
                        BrineError::Invalid("explicit solvent water required".into()).into(),
                    );
                }
                clarified.set_amount(water, AmountOfSubstance(have - drop))?;
                add(&mut clarified, species("OH-", Phase::Aqueous, e)?, drop)?;
            }
            if clarified.total_charge()?.0.abs() > bound {
                return Err(BrineError::Conservation("charge".into()).into());
            }
        }
        return Ok(PurificationResult {
            clarified,
            sludge: Mixture::new(),
            charge: charged,
            equilibrium: None,
            precipitable_solid_kg: 0.0,
            carried_solid_kg: solid_mass(raw, e)?,
            capture_fraction: 0.0,
            warnings: vec!["PROC5 Simplification: purification bypass; contaminants remain".into()],
        });
    }
    let mut feed = raw.clone();
    let mut reagents = charged.clone();
    let water = species("H2O", Phase::Liquid, e)?;
    reagents.set_amount(water.clone(), AmountOfSubstance(0.0))?;
    for (s, n) in reagents.amounts() {
        add(&mut feed, s.clone(), n.0)?;
    }
    let input = BrineInput {
        inventory: ionize(&feed, e)?,
        temperature: Temperature(298.15),
        gas: GasBoundary::None,
    };
    let equilibrium = brine::equilibrate(
        &input,
        db,
        pitzer,
        e,
        &BrineOptions {
            enabled_solids: [
                "brucite",
                "calcite",
                "portlandite",
                "gypsum",
                "anhydrite",
                "halite",
                "sylvite",
            ]
            .map(str::to_owned)
            .to_vec(),
            tolerance: 1e-13,
            reuse_activity_state: true,
            input_charge_tolerance_c: chained_charge_bound(&input.inventory)?
                + input_charge_tolerance_c,
            ..BrineOptions::default()
        },
    )?;
    let eta_settle = -(-settings.settling_velocity_m_s * settings.settling_time_s
        / settings.liquid_depth_m)
        .exp_m1();
    let capture = 1.0 - (1.0 - eta_settle) * (1.0 - settings.filter_solid_capture);
    let mut clarified = Mixture::new();
    let mut sludge = Mixture::new();
    let liquid_retained = if solid_mass(&equilibrium.inventory, e)? > 1e-15 {
        settings.sludge_liquid_fraction
    } else {
        0.0
    };
    for (s, n) in equilibrium.inventory.amounts() {
        let f = if s.phase() == Phase::Solid {
            capture
        } else {
            liquid_retained
        };
        add(&mut sludge, s.clone(), n.0 * f)?;
        add(&mut clarified, s.clone(), n.0 * (1.0 - f))?;
    }
    let retained_water = sludge.amount(&water).0;
    let wash = charged.amount(&water).0;
    if wash > 0.0 {
        add(&mut sludge, water.clone(), wash)?;
        let keep = retained_water / (retained_water + wash);
        let wet = std::mem::take(&mut sludge);
        for (s, n) in wet.amounts() {
            let f = if s.phase() == Phase::Solid { 1.0 } else { keep };
            add(&mut sludge, s.clone(), n.0 * f)?;
            add(&mut clarified, s.clone(), n.0 * (1.0 - f))?;
        }
    }
    let mut warnings = equilibrium.warnings.clone();
    warnings.push("PROC5 Simplification: 298.15 K equilibrium; brucite/calcite focus; no precipitation kinetics or wall adhesion; missing Pitzer interactions remain estimates".into());
    warnings.push("PROC5 Estimated: capture=1-exp(-v*t/h) plus independent filter capture; uniform retained liquor; finite wash with frozen solids; density and volume are not inferred".into());
    Ok(PurificationResult {
        precipitable_solid_kg: solid_mass(&equilibrium.inventory, e)?,
        carried_solid_kg: solid_mass(&clarified, e)?,
        clarified,
        sludge,
        charge: charged,
        equilibrium: Some(equilibrium),
        capture_fraction: capture,
        warnings,
    })
}

pub fn solid_mass(m: &Mixture, e: &ElementTable) -> Result<f64, PurificationError> {
    m.amounts()
        .iter()
        .filter(|(s, _)| s.phase() == Phase::Solid)
        .try_fold(0.0, |a, (s, n)| {
            Ok(a + n.0
                * s.formula()
                    .molar_mass(e)
                    .map_err(|x| PurificationError::Invalid(x.to_string()))?
                    .0)
        })
}

/// Constituent-ion boundary representation for the two Mg complexes whose
/// calorimetry is absent from the NBS table. The equilibrium diagnostics retain
/// their activities; this projection conserves every atom and charge. Thermal
/// callers must mark the omitted complexation enthalpy as a simplification.
pub fn component_inventory(m: &Mixture, e: &ElementTable) -> Result<Mixture, PurificationError> {
    let mut out = Mixture::new();
    let hydroxide = species("MgOH+", Phase::Aqueous, e)?;
    let carbonate = species("MgCO3", Phase::Aqueous, e)?;
    for (s, n) in m.amounts() {
        if s == &hydroxide || s == &carbonate {
            add(&mut out, species("Mg^2+", Phase::Aqueous, e)?, n.0)?;
            let other = if s == &hydroxide { "OH-" } else { "CO3^2-" };
            add(&mut out, species(other, Phase::Aqueous, e)?, n.0)?;
        } else {
            add(&mut out, s.clone(), n.0)?;
        }
    }
    Ok(out)
}

/// The same numerical charge acceptance as an upstream Pitzer result. This
/// permits chaining without adding a fictitious counterion or changing atoms.
/// Legacy standalone M3 inputs keep their original stricter 1e-8 C rule.
pub fn chained_charge_bound(m: &Mixture) -> Result<f64, PurificationError> {
    let atoms = m.element_amounts()?;
    let scale = ["Na", "K", "Mg", "Ca", "Cl", "S", "C", "N"]
        .into_iter()
        .map(|f| atoms.get(f).map_or(0.0, |n| n.0))
        .sum::<f64>()
        .max(1e-7);
    Ok(2e-7 + scale * 1e-13 * 200000.0)
}
