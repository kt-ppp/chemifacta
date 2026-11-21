//! Carbonization (dry distillation) of a coal lot from a sourced distribution
//! table, solved element by element with nonnegative remainders.
//!
//! Only table entries are known results: a lot whose analysis is not one of
//! the tabulated samples, or a retort program outside the tabulated
//! conditions, gets no result (`Error::Range`), never a borrowed one. The
//! first table is US Bureau of Mines Technical Paper 140 (Taylor and Porter
//! 1916), Table 9 (vacuum distillation to 1,050 C). See
//! docs/process/MET1b-1.md for the allocation rules and their grounds.

use std::{collections::BTreeMap, sync::OnceLock};

use serde::{Deserialize, Serialize};

use crate::element::ElementTable;

use super::{
    Error,
    lot::{COAL_ASH_RECORD, CoalAnalysis, Component, Lot, WATER_RECORD},
    thermo::{REFERENCE_K, Species},
};

/// Gas volumes of the source are taken at 0 C and 760 mm Hg [assumption: the
/// table does not restate its reference state]; ideal molar volume m3/mol.
pub const GAS_MOLAR_VOLUME_M3: f64 = 0.022_414;
/// Same-sample tolerance on every analysis item (mass fraction).
pub const SAMPLE_TOLERANCE: f64 = 0.0005;
/// Applicability of a tabulated program [design judgement, MET1b-1]:
/// final temperature within 10 K, average heating rate within 25 %, hold no
/// longer than 5 min, charge 0.25..2 g (the source used 0.5-1 g).
pub const FINAL_TEMPERATURE_TOLERANCE_K: f64 = 10.0;
pub const HEATING_RATE_TOLERANCE: f64 = 0.25;
pub const MAXIMUM_HOLD_MINUTES: f64 = 5.0;
pub const CHARGE_RANGE_KG: [f64; 2] = [0.000_25, 0.002];

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Table {
    schema_version: u32,
    source: String,
    entries: Vec<Entry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    pub sample: String,
    pub description: String,
    pub experiment: u32,
    pub coal_g: f64,
    pub analysis_locator: String,
    pub results_locator: String,
    pub analysis_percent: AnalysisPercent,
    pub conditions: Conditions,
    pub results_percent: ResultsPercent,
    pub gas_cc_per_100_g: Gas,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AnalysisPercent {
    pub moisture: f64,
    pub volatile_matter: f64,
    pub fixed_carbon: f64,
    pub ash: f64,
    pub sulfur: f64,
    pub carbon: f64,
    pub hydrogen: f64,
    pub oxygen: f64,
    pub nitrogen: f64,
    pub calorific_value_cal_per_g: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Conditions {
    pub final_temperature_k: f64,
    pub heat_up_minutes: f64,
    pub hold_minutes: f64,
    pub pressure_pa_min: f64,
    pub pressure_pa_max: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ResultsPercent {
    pub total_volatile_without_moisture: f64,
    pub tar_and_loss: f64,
    pub water_of_decomposition: f64,
    pub total_gas: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Gas {
    pub total: f64,
    pub ammonia_and_hydrogen_sulfide: f64,
    pub carbon_dioxide: f64,
    pub carbon_monoxide: f64,
    pub unsaturated_hydrocarbons: f64,
    pub paraffins: f64,
    pub hydrogen: f64,
    pub paraffin_n: f64,
}

impl Entry {
    pub fn analysis(&self, source: &str) -> CoalAnalysis {
        let a = &self.analysis_percent;
        CoalAnalysis {
            sample: self.sample.clone(),
            moisture: a.moisture / 100.0,
            volatile_matter: a.volatile_matter / 100.0,
            fixed_carbon: a.fixed_carbon / 100.0,
            ash: a.ash / 100.0,
            carbon: a.carbon / 100.0,
            hydrogen: a.hydrogen / 100.0,
            oxygen: a.oxygen / 100.0,
            nitrogen: a.nitrogen / 100.0,
            sulfur: a.sulfur / 100.0,
            calorific_value_cal_per_g: Some(a.calorific_value_cal_per_g),
            source: format!("{source}: {}", self.analysis_locator),
        }
    }
}

/// The retort program a player sets.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RetortSettings {
    /// Average heating rate from room temperature to the final temperature.
    pub heating_rate_k_per_min: f64,
    pub final_temperature_k: f64,
    pub hold_minutes: f64,
    /// Absolute pressure over the charge.
    pub pressure_pa: f64,
}

impl RetortSettings {
    pub fn validate(&self) -> Result<(), Error> {
        if !(self.heating_rate_k_per_min.is_finite() && self.heating_rate_k_per_min > 0.0)
            || !(self.final_temperature_k.is_finite() && self.final_temperature_k > REFERENCE_K)
            || !super::nonnegative(self.hold_minutes)
            || !(self.pressure_pa.is_finite() && self.pressure_pa > 0.0)
        {
            return Err(Error::Input("retort program must be finite and positive"));
        }
        Ok(())
    }

    /// Time the program needs: heating plus hold, seconds.
    pub fn program_seconds(&self) -> f64 {
        ((self.final_temperature_k - REFERENCE_K) / self.heating_rate_k_per_min + self.hold_minutes)
            * 60.0
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Carbonization {
    pub entry: String,
    pub coke: Lot,
    pub tar_and_loss: Lot,
    pub liquor: Lot,
    pub gas: Lot,
    /// Water of decomposition removed to close the oxygen balance, kg (the
    /// source states its water figure is high).
    pub water_adjustment_kg: f64,
    /// Comparison with the printed by-difference and weighed items, kg for
    /// this lot: (source, model).
    pub tar_and_loss_kg: (f64, f64),
    pub gas_kg: (f64, f64),
    pub program_seconds: f64,
    /// Heat of carbonization is not evaluated: the source reports no product
    /// heating values; no value is invented.
    pub heat_evaluated: bool,
    pub assumptions: Vec<String>,
    /// MET1b-2 branches: the data used and every observation with its model
    /// value. Absent for the TP 140 table (its results keep their bytes).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fit: Option<super::carbonization::FitReport>,
}

pub fn table() -> Result<&'static [Entry], Error> {
    static TABLE: OnceLock<Result<(String, Vec<Entry>), String>> = OnceLock::new();
    TABLE
        .get_or_init(|| {
            let t: Table = toml::from_str(include_str!(
                "../../../../data/metallurgy/carbonization-tp140.toml"
            ))
            .map_err(|e| e.to_string())?;
            if t.schema_version != 1 {
                return Err("carbonization schema".into());
            }
            Ok((t.source, t.entries))
        })
        .as_ref()
        .map(|(_, e)| e.as_slice())
        .map_err(|e| Error::Data(e.clone()))
}

pub fn table_source() -> &'static str {
    "usbm-tp140"
}

/// Carbonize a lot in the retort: the MET1b-2 branches (500 C assay, 900 C
/// pilot test, wood) at atmospheric pressure and their scales, otherwise the
/// TP 140 vacuum table. Every branch answers only inside its own data.
pub fn carbonize(
    lot: &Lot,
    settings: &RetortSettings,
    elements: &ElementTable,
) -> Result<Carbonization, Error> {
    use super::carbonization::{self as c, Branch};
    settings.validate()?;
    lot.validate(elements)?;
    match c::branch_for(lot, settings, elements)? {
        Some(Branch::Assay500) => c::carbonize_assay(lot, settings, elements),
        Some(Branch::Pilot900) => c::carbonize_pilot(lot, settings, elements),
        Some(Branch::Wood) => c::carbonize_wood(lot, settings, elements),
        None => carbonize_tp140(lot, settings, elements),
    }
}

/// Carbonize a coal lot by the TP 140 table (MET1b-1). The lot must carry the
/// analysis of a tabulated sample, and the program must fall within that
/// entry's conditions.
pub fn carbonize_tp140(
    lot: &Lot,
    settings: &RetortSettings,
    elements: &ElementTable,
) -> Result<Carbonization, Error> {
    settings.validate()?;
    lot.validate(elements)?;
    let analysis = lot.coal_analysis.as_ref().ok_or(Error::Range(
        "no carbonization table entry for this material",
    ))?;
    let entry = table()?
        .iter()
        .find(|e| {
            e.analysis(table_source())
                .matches(analysis, SAMPLE_TOLERANCE)
        })
        .ok_or(Error::Range("no carbonization table entry for this coal"))?;
    let c = &entry.conditions;
    let source_rate = (c.final_temperature_k - REFERENCE_K) / c.heat_up_minutes;
    if (settings.final_temperature_k - c.final_temperature_k).abs() > FINAL_TEMPERATURE_TOLERANCE_K
        || (settings.heating_rate_k_per_min / source_rate - 1.0).abs() > HEATING_RATE_TOLERANCE
        || settings.hold_minutes > MAXIMUM_HOLD_MINUTES.max(c.hold_minutes)
        || settings.pressure_pa < c.pressure_pa_min * 0.5
        || settings.pressure_pa > c.pressure_pa_max
    {
        return Err(Error::Range(
            "no carbonization table entry for this program",
        ));
    }
    let mass_kg = lot.mass_kg(elements)?;
    if !(CHARGE_RANGE_KG[0]..=CHARGE_RANGE_KG[1]).contains(&mass_kg) {
        return Err(Error::Range("charge mass outside the tabulated test scale"));
    }
    // The lot must still be the coal as analysed (not partly dried etc.).
    let reference = Lot::coal(analysis, mass_kg, elements)?;
    let same = reference.element_mol(elements)?;
    let actual = lot.element_mol(elements)?;
    for (e, n) in &same {
        if (actual.get(e).copied().unwrap_or(0.0) - n).abs() > 1e-9 * n.max(1e-12) + 1e-15 {
            return Err(Error::Range(
                "lot composition differs from its reported analysis",
            ));
        }
    }
    let basis = mass_kg / 0.1; // per 100 g air-dried coal
    let atomic = |e: &str| super::lot::molar_mass(e, elements);
    let r = &entry.results_percent;
    let g = &entry.gas_cc_per_100_g;
    let a = &entry.analysis_percent;
    let mut assumptions = vec![
        "gas volumes at 0 C and 760 mm Hg (ideal)".to_owned(),
        "unsaturated hydrocarbons counted as ethylene".to_owned(),
        "NH3 and H2S split in the atom ratio of coal N to S".to_owned(),
        "residue (coke) is the coal ash plus carbon; its H, O, N, S are in tar and loss".to_owned(),
    ];
    let vol = |cc: f64| cc * 1e-6 / GAS_MOLAR_VOLUME_M3 * basis; // mol
    let n_coal = a.nitrogen * 1e-3 / atomic("N")?;
    let s_coal = a.sulfur * 1e-3 / atomic("S")?;
    let x_nh3 = n_coal / (n_coal + s_coal);
    let n = g.paraffin_n;
    if !(1.0..=2.0).contains(&n) {
        return Err(Error::Data("paraffin n outside 1..2".into()));
    }
    let lump = vol(g.ammonia_and_hydrogen_sulfide);
    let gas: Vec<(&str, &str, f64)> = vec![
        ("species.legacy_015", "CO2", vol(g.carbon_dioxide)),
        ("species.legacy_052", "CO", vol(g.carbon_monoxide)),
        ("substance.hydrogen", "H2", vol(g.hydrogen)),
        ("substance.methane", "CH4", vol(g.paraffins) * (2.0 - n)),
        ("substance.ethane", "C2H6", vol(g.paraffins) * (n - 1.0)),
        (
            "substance.ethylene",
            "C2H4",
            vol(g.unsaturated_hydrocarbons),
        ),
        ("species.legacy_032", "NH3", lump * x_nh3),
        ("substance.hydrogen_sulfide", "H2S", lump * (1.0 - x_nh3)),
    ];
    let gas_lot = Lot::new(
        "material.retort_gas",
        &entry.sample,
        gas.iter()
            .map(|(record, formula, mol)| Component::Chemical {
                record: (*record).into(),
                formula: (*formula).into(),
                phase: "g".into(),
                mol: *mol,
            })
            .collect(),
    );
    let water_kg_per_mol = super::lot::molar_mass("H2O", elements)?;
    let mut water_mol = (a.moisture + r.water_of_decomposition) * 1e-3 * basis / water_kg_per_mol;
    let residue_kg = (100.0 - a.moisture - r.total_volatile_without_moisture) * 1e-3 * basis;
    let ash_kg = a.ash * 1e-3 * basis;
    let coke_carbon_mol = (residue_kg - ash_kg) / atomic("C")?;
    if coke_carbon_mol < 0.0 {
        return Err(Error::Balance("residue lighter than the ash".into()));
    }
    let coke = Lot::new(
        "material.coke",
        &entry.sample,
        vec![
            Component::Phase {
                species: Species::Carbon,
                mol: coke_carbon_mol,
            },
            Component::Unresolved {
                record: COAL_ASH_RECORD.into(),
                mass_kg: ash_kg,
            },
        ],
    );
    let gas_elements = gas_lot.element_mol(elements)?;
    let mut remainder = actual.clone();
    for (e, v) in &gas_elements {
        *remainder.entry(e.clone()).or_insert(0.0) -= v;
    }
    *remainder.entry("C".into()).or_insert(0.0) -= coke_carbon_mol;
    let mut water_adjustment_kg = 0.0;
    let oxygen_after_gas = remainder.get("O").copied().unwrap_or(0.0);
    if water_mol > oxygen_after_gas {
        // The printed water of decomposition is high (P2O5 also took up
        // ammonia, phenols and nitrogen bases): lower it to the oxygen left.
        let moisture_mol = a.moisture * 1e-3 * basis / water_kg_per_mol;
        let reduced = oxygen_after_gas.max(0.0);
        if reduced < moisture_mol {
            return Err(Error::Balance(
                "oxygen of the gas exceeds the coal oxygen".into(),
            ));
        }
        water_adjustment_kg = (water_mol - reduced) * water_kg_per_mol;
        water_mol = reduced;
        assumptions.push("water of decomposition lowered to close the oxygen balance".into());
    }
    *remainder.entry("H".into()).or_insert(0.0) -= 2.0 * water_mol;
    *remainder.entry("O".into()).or_insert(0.0) -= water_mol;
    let scale = actual.values().sum::<f64>();
    let mut tar_fractions = BTreeMap::new();
    let mut tar_kg = 0.0;
    for (e, v) in &remainder {
        if *v < -1e-12 * scale {
            return Err(Error::Balance(format!(
                "{e} would be negative in tar and loss"
            )));
        }
        let kg = v.max(0.0) * atomic(e)?;
        tar_kg += kg;
        tar_fractions.insert(e.clone(), kg);
    }
    for v in tar_fractions.values_mut() {
        *v /= tar_kg;
    }
    let liquor = Lot::new(
        "material.retort_liquor",
        &entry.sample,
        vec![Component::Chemical {
            record: WATER_RECORD.into(),
            formula: "H2O".into(),
            phase: "l".into(),
            mol: water_mol,
        }],
    );
    let tar = Lot::new(
        "material.tar_and_loss",
        &entry.sample,
        vec![Component::Matrix {
            record: "material.tar_and_loss".into(),
            mass_kg: tar_kg,
            mass_fractions: tar_fractions,
        }],
    );
    let gas_kg = gas_lot.mass_kg(elements)?;
    let result = Carbonization {
        entry: entry.sample.clone(),
        coke,
        tar_and_loss: tar,
        liquor,
        gas: gas_lot,
        water_adjustment_kg,
        tar_and_loss_kg: (r.tar_and_loss * 1e-3 * basis, tar_kg),
        gas_kg: (r.total_gas * 1e-3 * basis, gas_kg),
        program_seconds: settings.program_seconds(),
        heat_evaluated: false,
        assumptions,
        fit: None,
    };
    check_balance(lot, &result, elements)?;
    Ok(result)
}

fn check_balance(lot: &Lot, r: &Carbonization, elements: &ElementTable) -> Result<(), Error> {
    check_balance_with_addition(lot, r, &[0.0; 5], elements)
}

/// Element, unresolved-material and mass balance of a carbonization, with
/// `addition` (mol, balance ELEMENTS order) entering besides the lot (air
/// drawn into a pilot retort).
pub(crate) fn check_balance_with_addition(
    lot: &Lot,
    r: &Carbonization,
    addition: &[f64; 5],
    elements: &ElementTable,
) -> Result<(), Error> {
    let mut input = lot.element_mol(elements)?;
    let mut added_kg = 0.0;
    for (e, n) in super::balance::ELEMENTS.iter().zip(addition) {
        if *n != 0.0 {
            *input.entry((*e).to_owned()).or_insert(0.0) += n;
            added_kg += n * super::lot::molar_mass(e, elements)?;
        }
    }
    let mut output: BTreeMap<String, f64> = BTreeMap::new();
    let mut unresolved: BTreeMap<String, f64> = BTreeMap::new();
    for product in [&r.coke, &r.tar_and_loss, &r.liquor, &r.gas] {
        for (e, v) in product.element_mol(elements)? {
            *output.entry(e).or_insert(0.0) += v;
        }
        for (k, v) in product.unresolved_kg() {
            *unresolved.entry(k).or_insert(0.0) += v;
        }
    }
    for (e, v) in &input {
        let out = output.get(e).copied().unwrap_or(0.0);
        if (out - v).abs() > 1e-9 * v.abs() + 1e-15 {
            return Err(Error::Balance(format!("element {e} not conserved")));
        }
    }
    if output.keys().any(|e| !input.contains_key(e)) {
        return Err(Error::Balance("element created".into()));
    }
    for (k, v) in lot.unresolved_kg() {
        if (unresolved.get(&k).copied().unwrap_or(0.0) - v).abs() > 1e-12 * v.max(1e-12) {
            return Err(Error::Balance(format!("unresolved {k} not conserved")));
        }
    }
    let mass_in = lot.mass_kg(elements)? + added_kg;
    let mass_out: f64 = [&r.coke, &r.tar_and_loss, &r.liquor, &r.gas]
        .iter()
        .map(|l| l.mass_kg(elements))
        .sum::<Result<f64, Error>>()?;
    if (mass_in - mass_out).abs() > 1e-9 * mass_in {
        return Err(Error::Balance("mass not conserved".into()));
    }
    Ok(())
}
