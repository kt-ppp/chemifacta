//! PROC5 backend operation; controls and instrument UI belong to PROC5c.
use crate::{
    chemistry::{core_error, from_mixture},
    *,
};
use chemifacta_core::{
    brine_data::BrineDatabase,
    brine_purification::{self as core, PurificationSettings},
    energy::mixture_enthalpy,
    provenance::Conditions,
    units::AmountOfSubstance,
};
use std::collections::BTreeSet;
pub const MODEL_TAG: &str = "PROC5-25C-brucite-calcite-finite-separation";

impl Lab {
    /// Separate opt-in manifest: old notebooks keep their original data tag.
    pub fn new_brine_purification(bench: Bench, seed: u64) -> Result<Self, LabError> {
        let mut lab = Self::new_brine(bench, seed)?;
        lab.chemistry.brine = BrineDatabase::purification().map_err(core_error)?;
        lab.manifest.core_data_fingerprint = lab.chemistry.manifest().core_data_fingerprint;
        lab.manifest.models.push(MODEL_TAG.into());
        for id in lab.state.vessels.keys() {
            lab.equilibrium_settings.insert(
                id.clone(),
                EquilibriumSettings {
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
                    ..Default::default()
                },
            );
        }
        Ok(lab)
    }
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn purify_brine_batch(
        &self,
        b: &mut Bench,
        vessel: &str,
        lime_stock: &str,
        soda_stock: &str,
        water_stock: &str,
        sludge_vessel: &str,
        settings: &PurificationSettings,
        r: &mut StepResult,
    ) -> Result<(), LabError> {
        if !self.manifest.models.iter().any(|x| x == MODEL_TAG) {
            return Err(LabError::Invalid(
                "purification needs its opt-in laboratory manifest".into(),
            ));
        }
        if [vessel, lime_stock, soda_stock, water_stock, sludge_vessel]
            .into_iter()
            .collect::<BTreeSet<_>>()
            .len()
            != 5
        {
            return Err(LabError::Invalid("purification vessels must differ".into()));
        }
        let mut source = self.vessel(b, vessel)?.clone();
        let mut sludge = self.vessel(b, sludge_vessel)?.clone();
        for id in [vessel, lime_stock, soda_stock, water_stock, sludge_vessel] {
            if self.vessel(b, id)?.temperature_k != 298.15 {
                return Err(LabError::Invalid(
                    "PROC5 requires 298.15 K boundaries".into(),
                ));
            }
        }
        let before_h = self.chemistry.bench_enthalpy(b)?;
        let input = self.chemistry.mixture(&source.inventory)?;
        let charge = settings
            .charge_for(&input, &self.chemistry.elements)
            .map_err(core_error)?;
        for (id, f, p, n) in [
            (lime_stock, "Ca(OH)2", Phase::Solid, charge.lime_mol),
            (soda_stock, "Na2CO3", Phase::Solid, charge.soda_mol),
            (
                water_stock,
                "H2O",
                Phase::Liquid,
                charge.wash_water_kg / 0.018015,
            ),
        ] {
            let mut stock = self.vessel(b, id)?.clone();
            let mut m = self.chemistry.mixture(&stock.inventory)?;
            let sp = self.chemistry.species(f, p)?;
            let have = m.amount(&sp).0;
            if n > have {
                return Err(LabError::Invalid(format!(
                    "finite purification stock insufficient: {id}"
                )));
            }
            m.set_amount(sp, AmountOfSubstance(have - n))
                .map_err(core_error)?;
            stock.inventory = from_mixture(&m);
            b.vessels.insert(id.into(), stock);
        }
        let result = core::purify(
            &input,
            charge,
            settings,
            &self.chemistry.brine,
            &self.chemistry.pitzer,
            &self.chemistry.elements,
        )
        .map_err(core_error)?;
        let clear = core::component_inventory(&result.clarified, &self.chemistry.elements)
            .map_err(core_error)?;
        let mud = core::component_inventory(&result.sludge, &self.chemistry.elements)
            .map_err(core_error)?;
        let mut incoming = core::ionize(&input, &self.chemistry.elements).map_err(core_error)?;
        for (s, n) in result.charge.amounts() {
            incoming
                .set_amount(s.clone(), AmountOfSubstance(incoming.amount(s).0 + n.0))
                .map_err(core_error)?;
        }
        let h = |m| {
            mixture_enthalpy(&self.chemistry.thermo, m, Conditions::standard())
                .map(|x| x.0)
                .map_err(core_error)
        };
        let delta_h = h(&clear)? + h(&mud)? - h(&incoming)?;
        source.inventory = from_mixture(&clear);
        source.equilibrium_ph = None;
        sludge.inventory.extend(from_mixture(&mud));
        sludge.inventory = self.chemistry.normalize(&sludge.inventory)?;
        sludge.equilibrium_ph = None;
        b.vessels.insert(vessel.into(), source);
        b.vessels.insert(sludge_vessel.into(), sludge);
        b.elapsed_s += settings.settling_time_s;
        r.heat.bath_j += self.chemistry.bench_enthalpy(b)? - before_h + delta_h;
        if let Some(eq) = result.equilibrium {
            r.warnings.push(Warning::EquilibriumEvaluation(EquilibriumEvaluation {
                vessel:vessel.into(),settings:EquilibriumSettings {activity_model:LabActivityModel::Pitzer,
                    enabled_solids:["brucite","calcite","portlandite","gypsum","anhydrite","halite","sylvite"].map(str::to_owned).to_vec(),atmosphere:AtmosphereBoundary::NoExchange},
                selected_model:LabActivityModel::Pitzer,temperature_k:298.15,temperature_range_k:[298.15,298.15],
                input_ionic_strength_mol_per_kg:eq.ionic_strength_mol_per_kg,ionic_strength_limit_mol_per_kg:chemifacta_core::pitzer::MAX_IONIC_STRENGTH_MOL_KG,
                evaluated:true,output_ionic_strength_mol_per_kg:Some(eq.ionic_strength_mol_per_kg),water_activity:Some(eq.water_activity),
                warnings:result.warnings,co2_exchange_mol:0.0,reaction_enthalpy_change_j:Some(delta_h),
                unevaluated_heat_terms:vec!["Mg complexation/excess mixing enthalpy omitted by constituent-ion boundary representation".into()],
            }));
        }
        r.warnings.push(Warning::RetainedMotherLiquorApproximation);
        r.warnings.push(Warning::WashDisplacementApproximation);
        if result.precipitable_solid_kg > 1e-9 {
            r.observations.push(Observation {
                vessel: vessel.into(),
                kind: ObservationKind::WhitePrecipitateFormed,
            });
        }
        Ok(())
    }
}
