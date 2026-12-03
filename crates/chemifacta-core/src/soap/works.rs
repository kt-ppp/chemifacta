//! FAT1d: soap works 4-day batch chemistry and provisional kettle thermal
//! balance built directly on the FAT1b core (`causticize`, `saponify`,
//! `salt_out`, `take_out`).

use std::{collections::BTreeMap, sync::OnceLock};

use serde::{Deserialize, Serialize};

use super::{
    Amounts, Error, FAT_ASH_RECORD, Lot, MATERIAL_MIX, MATERIAL_SOAP, REAGENT_IMPURITY_RECORD,
    causticize::{CausticizeSettings, causticize},
    check_conserved,
    kettle::{SaltSettings, SaponifySettings, salt_out, saponify, take_out},
};
use crate::{
    element::ElementTable,
    kiln::Fuel,
    metallurgy::lot::{Component, species_molar_mass_formula},
};

const CELSIUS_K: f64 = 273.15;

/// Unresolved mud-and-scum material holding causticizing mud, hard-water soap
/// curds, leftover spent-lye soap, and fat ash/unsaponifiable residue.
pub const MATERIAL_MUD_SCUM: &str = "material.soap_mud_scum";

/// Bundled factory formulation and provisional thermal parameters.
pub const WORKS_SOURCE: &str = include_str!("../../../../data/fat/soap-works.toml");

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WorksSection {
    pub batch_days: u64,
    pub reference_fat_kg_per_batch: f64,
    pub causticizer_volume_m3: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FormulationSection {
    pub soda_ash_per_fat_kg: f64,
    pub quicklime_per_fat_kg: f64,
    pub causticize_water_per_fat_kg: f64,
    pub kettle_water_per_fat_kg: f64,
    pub salt_per_fat_kg: f64,
    pub evap_steam_per_fat_kg: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CausticizeSection {
    pub temperature_c: f64,
    pub stir_hours: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KettleSection {
    pub boil_temperature_c: f64,
    pub hold_hours: f64,
    pub salt_rest_hours: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ThermalSection {
    pub reference_surface_area_m2: f64,
    pub area_exponent: f64,
    pub surface_loss_w_per_m2_k: f64,
    pub heating_hours_per_batch: f64,
    pub flue_exit_c: f64,
    pub fat_cp_j_per_kg_k: f64,
    pub water_cp_j_per_kg_k: f64,
    pub solids_cp_j_per_kg_k: f64,
    pub water_latent_j_per_kg: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SoapWorksSettings {
    pub schema_version: u32,
    pub classification: String,
    pub works: WorksSection,
    pub formulation: FormulationSection,
    pub causticize: CausticizeSection,
    pub kettle: KettleSection,
    pub thermal: ThermalSection,
}

impl SoapWorksSettings {
    pub fn from_toml(toml_str: &str) -> Result<Self, Error> {
        let s: Self = toml::from_str(toml_str).map_err(|e| Error::Data(e.to_string()))?;
        let pos = |x: f64| x.is_finite() && x > 0.0;
        let nn = |x: f64| x.is_finite() && x >= 0.0;
        let ok = s.schema_version == 1
            && s.classification == "provisional"
            && s.works.batch_days == 4
            && pos(s.works.reference_fat_kg_per_batch)
            && pos(s.works.causticizer_volume_m3)
            && pos(s.formulation.soda_ash_per_fat_kg)
            && pos(s.formulation.quicklime_per_fat_kg)
            && pos(s.formulation.causticize_water_per_fat_kg)
            && nn(s.formulation.kettle_water_per_fat_kg)
            && pos(s.formulation.salt_per_fat_kg)
            && nn(s.formulation.evap_steam_per_fat_kg)
            && pos(s.causticize.temperature_c)
            && nn(s.causticize.stir_hours)
            && pos(s.kettle.boil_temperature_c)
            && nn(s.kettle.hold_hours)
            && nn(s.kettle.salt_rest_hours)
            && pos(s.thermal.reference_surface_area_m2)
            && pos(s.thermal.area_exponent)
            && s.thermal.area_exponent <= 1.0
            && nn(s.thermal.surface_loss_w_per_m2_k)
            && pos(s.thermal.heating_hours_per_batch)
            && s.thermal.flue_exit_c > s.kettle.boil_temperature_c
            && pos(s.thermal.fat_cp_j_per_kg_k)
            && pos(s.thermal.water_cp_j_per_kg_k)
            && pos(s.thermal.solids_cp_j_per_kg_k)
            && pos(s.thermal.water_latent_j_per_kg);
        if !ok {
            return Err(Error::Data("invalid soap works settings".into()));
        }
        Ok(s)
    }
}

pub fn works_settings() -> Result<&'static SoapWorksSettings, Error> {
    static S: OnceLock<Result<SoapWorksSettings, Error>> = OnceLock::new();
    S.get_or_init(|| SoapWorksSettings::from_toml(WORKS_SOURCE))
        .as_ref()
        .map_err(Clone::clone)
}

#[derive(Debug, Clone, Copy)]
pub struct SoapBatchInput<'a> {
    pub fat: &'a Lot,
    pub soda_ash: &'a Lot,
    pub quicklime: &'a Lot,
    pub salt: &'a Lot,
    pub water_causticize: &'a Lot,
    pub water_kettle: &'a Lot,
    /// ELEC2d (decision 7): bought caustic soda liquor (water, Na+, OH-, any
    /// salt left in it) that goes to the kettle in place of part of the
    /// causticizing. Its water counts as kettle water. With the whole of the
    /// lye bought, the soda ash and quicklime lots are empty.
    pub caustic: Option<&'a Lot>,
}

/// The hydroxide, mol, and water, kg, of the lye that causticizing the full
/// soda ash, quicklime and water charge draws off (ELEC2d: what bought caustic
/// soda replaces).
pub fn full_charge_lye(
    soda_ash: &Lot,
    quicklime: &Lot,
    water: &Lot,
    elements: &ElementTable,
) -> Result<(f64, f64), Error> {
    let settings = works_settings()?;
    let pot = mix_lots(&[soda_ash, quicklime, water]);
    let out = causticize(
        &pot,
        CausticizeSettings {
            temperature_k: CELSIUS_K + settings.causticize.temperature_c,
            stir_s: settings.causticize.stir_hours * 3600.0,
        },
        elements,
    )?;
    let amounts = Amounts::of(&out.lye, elements)?;
    Ok((
        amounts.ion(super::Ion::Hydroxide),
        amounts.water_kg(elements)?,
    ))
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SoapBatchHeat {
    pub sensible_j: f64,
    pub evap_j: f64,
    pub wall_j: f64,
    pub total_j: f64,
    pub exit_k: f64,
    pub reaction_heat_evaluated: bool,
}

impl SoapBatchHeat {
    pub fn fuel_kg(&self, fuel: &Fuel) -> Result<f64, Error> {
        let net = fuel
            .net_j_per_kg(self.exit_k)
            .map_err(|e| Error::Data(e.to_string()))?;
        if !(net.is_finite() && net > 0.0) {
            return Err(Error::Range("fuel flue gas consumes all combustion heat"));
        }
        Ok(self.total_j / net)
    }
}

#[derive(Debug, Clone)]
pub struct SoapBatchOutput {
    pub soap: Lot,
    pub mud_scum: Lot,
    pub effluent_aq: Amounts,
    pub off_gas_mol: BTreeMap<String, f64>,
    pub causticizers: u64,
    pub causticize_causticity: f64,
    pub active_fraction: f64,
    pub mean_soap_molar_mass_kg_per_mol: f64,
    pub free_alkali_oh_mol_per_kg: f64,
    pub hardness_loss_soap_kg: f64,
    pub grained: bool,
    pub heat: SoapBatchHeat,
}

struct PreparedBoil {
    fat_kg: f64,
    soda_kg: f64,
    lime_kg: f64,
    caust_water_kg: f64,
    kettle_water_kg: f64,
    caustic_kg: f64,
    caust_res: Option<super::causticize::CausticizeResult>,
    causticizers: u64,
    boil_amt: Amounts,
    off_gas_mol: BTreeMap<String, f64>,
    evap_steam_kg: f64,
}

fn prepare_boil(input: SoapBatchInput<'_>, elements: &ElementTable) -> Result<PreparedBoil, Error> {
    let settings = works_settings()?;
    let fat_kg = input
        .fat
        .mass_kg(elements)
        .map_err(|e| Error::Data(e.to_string()))?;
    if !(fat_kg.is_finite() && fat_kg > 0.0) {
        return Err(Error::Input("fat mass must be positive"));
    }
    let soda_kg = input
        .soda_ash
        .mass_kg(elements)
        .map_err(|e| Error::Data(e.to_string()))?;
    let lime_kg = input
        .quicklime
        .mass_kg(elements)
        .map_err(|e| Error::Data(e.to_string()))?;
    let caust_water_kg = input
        .water_causticize
        .mass_kg(elements)
        .map_err(|e| Error::Data(e.to_string()))?;
    let kettle_water_kg = input
        .water_kettle
        .mass_kg(elements)
        .map_err(|e| Error::Data(e.to_string()))?;

    // 1. Causticizing tank (3 m^3 vessels). Nothing to causticize when the
    // whole lye is bought.
    let caustic_kg = match input.caustic {
        Some(c) => c
            .mass_kg(elements)
            .map_err(|e| Error::Data(e.to_string()))?,
        None => 0.0,
    };
    let (caust_res, causticizers) = if caustic_kg > 0.0 && soda_kg <= 0.0 {
        if lime_kg > 0.0 || caust_water_kg > 0.0 {
            return Err(Error::Input("lime or causticizing water without soda ash"));
        }
        (None, 0)
    } else {
        let caust_pot = mix_lots(&[input.soda_ash, input.quicklime, input.water_causticize]);
        let caust_res = causticize(
            &caust_pot,
            CausticizeSettings {
                temperature_k: CELSIUS_K + settings.causticize.temperature_c,
                stir_s: settings.causticize.stir_hours * 3600.0,
            },
            elements,
        )?;
        let caust_liquor_kg = caust_pot
            .mass_kg(elements)
            .map_err(|e| Error::Data(e.to_string()))?;
        let causticizers = (caust_liquor_kg / 1000.0 / settings.works.causticizer_volume_m3)
            .ceil()
            .max(1.0) as u64;
        (Some(caust_res), causticizers)
    };

    // 2. Boil & saponify (with kettle wash water bringing hardness into contact with soap)
    let mut charge: Vec<&Lot> = vec![input.fat];
    if let Some(r) = &caust_res {
        charge.push(&r.lye);
    }
    if let Some(c) = input.caustic.filter(|_| caustic_kg > 0.0) {
        charge.push(c);
    }
    charge.push(input.water_kettle);
    let boil_charge = mix_lots(&charge);
    let sap = saponify(
        &boil_charge,
        SaponifySettings {
            temperature_k: CELSIUS_K + settings.kettle.boil_temperature_c,
            hold_s: settings.kettle.hold_hours * 3600.0,
        },
        elements,
    )?;

    // 3. Open-kettle boiling steam evaporation prior to salting out
    let mut off_gas_mol = sap.off_gas_mol.clone();
    let mut boil_amt = Amounts::of(&sap.product, elements)?;
    let h2o_mm =
        species_molar_mass_formula("H2O", elements).map_err(|e| Error::Data(e.to_string()))?;
    let target_evap_mol = (settings.formulation.evap_steam_per_fat_kg * fat_kg) / h2o_mm;
    let evap_mol = target_evap_mol.min(boil_amt.water * 0.45).max(0.0);
    boil_amt.water -= evap_mol;
    if evap_mol > 0.0 {
        *off_gas_mol.entry("H2O".into()).or_default() += evap_mol;
    }
    let evap_steam_kg = evap_mol * h2o_mm;

    Ok(PreparedBoil {
        fat_kg,
        soda_kg,
        lime_kg,
        caust_water_kg,
        kettle_water_kg,
        caustic_kg,
        caust_res,
        causticizers,
        boil_amt,
        off_gas_mol,
        evap_steam_kg,
    })
}

fn validate_and_salt(
    boil_amt: &Amounts,
    salt: &Lot,
    caustic_kg: f64,
    fat_origin: &str,
    elements: &ElementTable,
) -> Result<super::kettle::SaltResult, Error> {
    let settings = works_settings()?;
    let mut salt_amt = Amounts::of(salt, elements)?;
    let na_cl = salt_amt.solid(crate::soap::Solid::Salt);
    // ELEC2d: bought liquor may bring all the salt with it; then none is
    // weighed in.
    let dissolved_only = caustic_kg > 0.0 && salt.components.is_empty();
    if (na_cl <= 0.0 && !dissolved_only)
        || salt_amt.chains() > 0.0
        || salt_amt.glyceryl > 0.0
        || salt_amt.glycerol > 0.0
        || salt_amt.solid(crate::soap::Solid::SodaAsh) > 0.0
        || salt_amt.solid(crate::soap::Solid::Portlandite) > 0.0
        || salt_amt.solid(crate::soap::Solid::Calcite) > 0.0
        || salt_amt.solid(crate::soap::Solid::Quicklime) > 0.0
    {
        return Err(Error::Input("salt out with common salt"));
    }
    *salt_amt.solid_mut(crate::soap::Solid::Salt) = 0.0;
    let pure_salt_amt = Amounts {
        solids: {
            let mut x = [0.0; crate::soap::SOLIDS.len()];
            x[crate::soap::Solid::Salt as usize] = na_cl;
            x
        },
        ..Amounts::default()
    };
    let with_salt_brine = boil_amt.plus(&salt_amt).lot(MATERIAL_MIX, fat_origin);
    if dissolved_only {
        super::kettle::salt_out_dissolved(&with_salt_brine, elements)
    } else {
        let pure_salt = pure_salt_amt.lot(crate::soap::MATERIAL_SALT, &salt.origin);
        salt_out(
            &with_salt_brine,
            &pure_salt,
            SaltSettings {
                rest_s: settings.kettle.salt_rest_hours * 3600.0,
            },
            elements,
        )
    }
}

/// FAT1f: extra mass (kg) of `extra_salt_sample` needed on top of `input.salt`
/// for the kettle to grain (`0.0` if it already grains; `None` if even halite
/// saturation or the sample's water/sodium ratio cannot grain it).
pub fn extra_salt_to_grain(
    input: SoapBatchInput<'_>,
    extra_salt_sample: &Lot,
    elements: &ElementTable,
) -> Result<Option<f64>, Error> {
    let prep = prepare_boil(input, elements)?;
    let base_salted = validate_and_salt(
        &prep.boil_amt,
        input.salt,
        prep.caustic_kg,
        &input.fat.origin,
        elements,
    )?;
    if base_salted.graining.grained {
        return Ok(Some(0.0));
    }
    let sample_kg = extra_salt_sample
        .mass_kg(elements)
        .map_err(|e| Error::Data(e.to_string()))?;
    if !(sample_kg.is_finite() && sample_kg > 0.0) {
        return Err(Error::Input("extra salt sample mass must be positive"));
    }
    let sample_amt = Amounts::of(extra_salt_sample, elements)?;
    let nacl_per_kg = sample_amt.solid(crate::soap::Solid::Salt) / sample_kg;
    let water_per_kg = sample_amt.water_kg(elements)? / sample_kg;
    let ca_mg_per_kg =
        (sample_amt.ion(super::Ion::Calcium) + sample_amt.ion(super::Ion::Magnesium)) / sample_kg;
    if nacl_per_kg <= 0.0 {
        return Ok(None);
    }

    let base_amt = Amounts::of(&base_salted.boil.product, elements)?;
    let base_water_kg = base_amt.water_kg(elements)?;
    let base_g = base_salted.graining;
    if base_water_kg <= 0.0 || base_g.threshold_mol_per_kg <= 0.0 {
        return Ok(None);
    }
    let net_na_per_kg =
        nacl_per_kg + 2.0 * ca_mg_per_kg - base_g.threshold_mol_per_kg * water_per_kg;
    if net_na_per_kg <= 0.0 {
        return Ok(None);
    }
    let deficit_na_mol =
        (base_g.threshold_mol_per_kg - base_g.sodium_mol_per_kg).max(0.0) * base_water_kg;
    let mut extra_kg = (deficit_na_mol / net_na_per_kg) * (1.0 + 1e-6) + 1e-6;
    let base_salt_amt = Amounts::of(input.salt, elements)?;

    for _ in 0..8 {
        let trial_salt = base_salt_amt
            .plus(&sample_amt.scaled(extra_kg / sample_kg))
            .lot(crate::soap::MATERIAL_SALT, &extra_salt_sample.origin);
        let salted = validate_and_salt(
            &prep.boil_amt,
            &trial_salt,
            prep.caustic_kg,
            &input.fat.origin,
            elements,
        )?;
        if salted.graining.grained {
            return Ok(Some(extra_kg));
        }
        let amt = Amounts::of(&salted.boil.product, elements)?;
        if amt.solid(crate::soap::Solid::Salt) > 1e-12 {
            // Halite already saturated without reaching the threshold.
            return Ok(None);
        }
        let w_kg = amt.water_kg(elements)?;
        let g = salted.graining;
        let step_net = nacl_per_kg + 2.0 * ca_mg_per_kg - g.threshold_mol_per_kg * water_per_kg;
        if step_net <= 0.0 {
            return Ok(None);
        }
        let rem_mol = (g.threshold_mol_per_kg - g.sodium_mol_per_kg).max(0.0) * w_kg;
        extra_kg += (rem_mol / step_net) * (1.0 + 1e-6) + 1e-6;
    }
    Ok(None)
}

fn mix_lots(lots: &[&Lot]) -> Lot {
    let origin = lots
        .first()
        .map(|l| l.origin.as_str())
        .unwrap_or("soap-works");
    let mut parts = Vec::new();
    for l in lots {
        parts.extend(l.components.iter().cloned());
    }
    Lot::new(MATERIAL_MIX, origin, parts)
}

/// Run one 4-day soap factory batch on the given charges.
pub fn run_batch(
    input: SoapBatchInput<'_>,
    elements: &ElementTable,
) -> Result<SoapBatchOutput, Error> {
    let settings = works_settings()?;
    let salt_kg = input
        .salt
        .mass_kg(elements)
        .map_err(|e| Error::Data(e.to_string()))?;
    let prep = prepare_boil(input, elements)?;
    let salted = validate_and_salt(
        &prep.boil_amt,
        input.salt,
        prep.caustic_kg,
        &input.fat.origin,
        elements,
    )?;
    let taken = take_out(&salted.boil.product, elements)?;
    let grained = taken.graining.grained;
    let fat_kg = prep.fat_kg;
    let soda_kg = prep.soda_kg;
    let lime_kg = prep.lime_kg;
    let caust_water_kg = prep.caust_water_kg;
    let kettle_water_kg = prep.kettle_water_kg;
    let caustic_kg = prep.caustic_kg;
    let caust_res = prep.caust_res;
    let causticizers = prep.causticizers;
    let off_gas_mol = prep.off_gas_mol;
    let evap_steam_kg = prep.evap_steam_kg;

    // 5. Partition per FAT1d Decision 2:
    //    - curd sodium soap stays in `soap`;
    //    - hardness soap curds (calcium_soap, magnesium_soap), fat ash, spent-lye
    //      soap/solids/inerts, and causticizing mud combine into `mud_scum`;
    //    - aqueous river effluent keeps ONLY water, dissolved ions, and glycerol.
    let mut curd_amt = Amounts::of(&taken.soap, elements)?;
    let mut scum_amt = Amounts::default();

    let mut hardness_loss_soap_kg = 0.0_f64;
    for (chain, mol) in std::mem::take(&mut curd_amt.calcium_soap) {
        let mm = species_molar_mass_formula(&chain.soap_formula(), elements)
            .map_err(|e| Error::Data(e.to_string()))?;
        hardness_loss_soap_kg += mol * 2.0 * mm;
        *scum_amt.calcium_soap.entry(chain).or_default() += mol;
    }
    for (chain, mol) in std::mem::take(&mut curd_amt.magnesium_soap) {
        let mm = species_molar_mass_formula(&chain.soap_formula(), elements)
            .map_err(|e| Error::Data(e.to_string()))?;
        hardness_loss_soap_kg += mol * 2.0 * mm;
        *scum_amt.magnesium_soap.entry(chain).or_default() += mol;
    }
    for (slot, dst) in curd_amt.solids.iter_mut().zip(scum_amt.solids.iter_mut()) {
        *dst += *slot;
        *slot = 0.0;
    }
    let mut kept_inert = Vec::new();
    for c in curd_amt.inert.drain(..) {
        if matches!(
            &c,
            Component::Unresolved { record, .. }
                if record == FAT_ASH_RECORD || record == REAGENT_IMPURITY_RECORD
        ) {
            scum_amt.inert.push(c);
        } else {
            kept_inert.push(c);
        }
    }
    curd_amt.inert = kept_inert;

    let mut effluent_aq = Amounts::default();
    if let Some(spent) = &taken.spent_lye {
        let s_amt = Amounts::of(spent, elements)?;
        effluent_aq = s_amt.liquor();
        scum_amt = scum_amt.plus(&s_amt.without_liquor());
    }
    if let Some(mud) = caust_res.as_ref().and_then(|r| r.mud.as_ref()) {
        scum_amt = scum_amt.plus(&Amounts::of(mud, elements)?);
    }

    let soap_lot = curd_amt.lot(MATERIAL_SOAP, &input.fat.origin);
    let mud_scum_lot = scum_amt.lot(MATERIAL_MUD_SCUM, &input.fat.origin);
    let eff_lot = effluent_aq.lot(super::MATERIAL_SPENT_LYE, &input.fat.origin);
    let gone = super::element_mol_of(&off_gas_mol, elements)?;
    let mut inputs = vec![
        input.fat,
        input.soda_ash,
        input.quicklime,
        input.salt,
        input.water_causticize,
        input.water_kettle,
    ];
    inputs.extend(input.caustic);
    check_conserved(
        &inputs,
        &[&soap_lot, &mud_scum_lot, &eff_lot],
        &gone,
        "soap_works",
        elements,
    )?;

    let total_soap_mol: f64 = curd_amt.soap.values().sum();
    let pure_soap_kg = curd_amt.soap_kg(elements)?;
    let soap_lot_kg = soap_lot
        .mass_kg(elements)
        .map_err(|e| Error::Data(e.to_string()))?;
    let active_fraction = if soap_lot_kg > 0.0 {
        pure_soap_kg / soap_lot_kg
    } else {
        0.0
    };
    let mean_soap_molar_mass_kg_per_mol = if total_soap_mol > 0.0 {
        pure_soap_kg / total_soap_mol
    } else {
        species_molar_mass_formula(&super::Chain::new(18, 1)?.soap_formula(), elements)
            .map_err(|e| Error::Data(e.to_string()))?
    };
    let free_alkali_oh_mol_per_kg = if soap_lot_kg > 0.0 {
        curd_amt.phenolphthalein_base() / soap_lot_kg
    } else {
        0.0
    };

    // 6. Provisional kettle & causticizer heat balance
    let th = &settings.thermal;
    let ambient_c = 25.0_f64;
    let dt_caust = (settings.causticize.temperature_c - ambient_c).max(0.0);
    let dt_boil = (settings.kettle.boil_temperature_c - ambient_c).max(0.0);
    let dt_reheat =
        (settings.kettle.boil_temperature_c - settings.causticize.temperature_c).max(0.0);
    let lye_kg = match &caust_res {
        Some(r) => r
            .lye
            .mass_kg(elements)
            .map_err(|e| Error::Data(e.to_string()))?,
        None => 0.0,
    };
    let mut sensible_j = (caust_water_kg * th.water_cp_j_per_kg_k
        + (soda_kg + lime_kg) * th.solids_cp_j_per_kg_k)
        * dt_caust
        + lye_kg * th.water_cp_j_per_kg_k * dt_reheat
        + (fat_kg * th.fat_cp_j_per_kg_k
            + kettle_water_kg * th.water_cp_j_per_kg_k
            + salt_kg * th.solids_cp_j_per_kg_k)
            * dt_boil;
    if caustic_kg > 0.0 {
        sensible_j += caustic_kg * th.water_cp_j_per_kg_k * dt_boil;
    }
    let evap_j = evap_steam_kg * th.water_latent_j_per_kg;
    let area_m2 = th.reference_surface_area_m2
        * (fat_kg / settings.works.reference_fat_kg_per_batch).powf(th.area_exponent);
    let wall_j =
        area_m2 * th.surface_loss_w_per_m2_k * dt_boil * (th.heating_hours_per_batch * 3600.0);
    let total_j = sensible_j + evap_j + wall_j;

    Ok(SoapBatchOutput {
        soap: soap_lot,
        mud_scum: mud_scum_lot,
        effluent_aq,
        off_gas_mol,
        causticizers,
        causticize_causticity: caust_res.as_ref().map_or(0.0, |r| r.causticity),
        active_fraction,
        mean_soap_molar_mass_kg_per_mol,
        free_alkali_oh_mol_per_kg,
        hardness_loss_soap_kg,
        grained,
        heat: SoapBatchHeat {
            sensible_j,
            evap_j,
            wall_j,
            total_j,
            exit_k: CELSIUS_K + th.flue_exit_c,
            reaction_heat_evaluated: false,
        },
    })
}
