//! PROC5 composition-dependent design; no regional IDs or research flags.
use crate::{
    MolarFlow, ProcessError, ProcessModel, Stream,
    model::{chemistry, require},
};
use chemifacta_core::{
    brine_purification::{PurificationCharge, PurificationSettings, ionize},
    mixture::Mixture,
    species::Phase,
    units::AmountOfSubstance,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BrinePurificationDesign {
    /// Neutral-salt bookkeeping mass ratios, excluding NaCl and solvent.
    pub impurities_kg_per_kg_nacl: BTreeMap<String, f64>,
    /// Additional actual source constituents, keyed as formula@phase (s/aq).
    /// Preserves pollution and carried solids instead of forcing chloride salts.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub extra_components_kg_per_kg_nacl: BTreeMap<String, f64>,
    /// Derived from finite ug stock precision; never a fitted chemical value.
    #[serde(default)]
    pub charge_uncertainty_c_per_mol_nacl: f64,
    pub conditions: PurificationSettings,
    /// SALT1b-3: the raw salt is solid salt dissolved in fresh water at the
    /// works (ports `salt-dissolver:feed`, `dissolving-water-intake:feed`)
    /// instead of the lake's brine (`raw-brine-intake:feed`,
    /// `brine-water-intake:feed`). The same purification follows. False
    /// (not written) in every earlier save.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub dissolved_salt: bool,
}
impl BrinePurificationDesign {
    pub fn validate(&self) -> Result<(), ProcessError> {
        self.conditions.validate().map_err(chemistry)?;
        require(
            self.charge_uncertainty_c_per_mol_nacl.is_finite()
                && (0.0..=1.0).contains(&self.charge_uncertainty_c_per_mol_nacl),
            "raw boundary charge precision",
        )?;
        for (f, v) in &self.impurities_kg_per_kg_nacl {
            require(
                ["MgCl2", "CaCl2", "Na2SO4", "KCl"].contains(&f.as_str())
                    && v.is_finite()
                    && (0.0..=100.0).contains(v),
                "invalid raw brine composition",
            )?;
        }
        for (key, v) in &self.extra_components_kg_per_kg_nacl {
            let Some((f, p)) = key.rsplit_once('@') else {
                return Err(ProcessError::Invalid("raw constituent phase".into()));
            };
            require(
                !f.is_empty()
                    && ["s", "aq"].contains(&p)
                    && v.is_finite()
                    && (0.0..=100.0).contains(v),
                "raw constituent",
            )?;
        }
        Ok(())
    }
    pub fn raw_salt(&self, model: &ProcessModel, nacl_mol_s: f64) -> Result<Stream, ProcessError> {
        self.validate()?;
        let mut raw = model.empty_stream();
        raw.set_flow(
            model.species("NaCl", Phase::Aqueous)?,
            MolarFlow(nacl_mol_s),
        )?;
        for (f, r) in &self.impurities_kg_per_kg_nacl {
            raw.set_flow(
                model.species(f, Phase::Aqueous)?,
                MolarFlow(nacl_mol_s * model.molar_mass("NaCl")? * r / model.molar_mass(f)?),
            )?;
        }
        for (key, r) in &self.extra_components_kg_per_kg_nacl {
            let (f, p) = key.rsplit_once('@').expect("validated constituent");
            let sp = model.species(f, p.parse().map_err(chemistry)?)?;
            let n = nacl_mol_s * model.molar_mass("NaCl")? * r / model.molar_mass(f)?;
            raw.set_flow(sp.clone(), MolarFlow(raw.rates.amount(&sp).0 + n))?;
        }
        raw.rates = ionize(&raw.rates, &model.elements).map_err(chemistry)?;
        Ok(raw)
    }
    pub fn charge(
        &self,
        model: &ProcessModel,
        nacl_mol_s: f64,
    ) -> Result<PurificationCharge, ProcessError> {
        self.conditions
            .charge_for(&self.raw_salt(model, nacl_mol_s)?.rates, &model.elements)
            .map_err(chemistry)
    }
}
/// A physical component projection; no atoms are discarded.
pub(crate) fn boundary_components(
    m: &Mixture,
    model: &ProcessModel,
) -> Result<Mixture, ProcessError> {
    chemifacta_core::brine_purification::component_inventory(m, &model.elements).map_err(chemistry)
}
/// Sum inventories without claiming mixing heat has vanished.
pub(crate) fn sum(inputs: &[Stream]) -> Result<Mixture, ProcessError> {
    let mut m = Mixture::new();
    for input in inputs {
        for (s, n) in input.rates.amounts() {
            m.set_amount(s.clone(), AmountOfSubstance(m.amount(s).0 + n.0))
                .map_err(chemistry)?;
        }
    }
    Ok(m)
}
