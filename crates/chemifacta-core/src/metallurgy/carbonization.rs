//! MET1b-2: carbonization beyond the TP 140 vacuum table (MET1b-2a decision
//! 1, case A). Three branches, each answering only inside its source data:
//!
//! * **500 C assay** (`Branch::Assay500`): USBM RI 7561 regression models
//!   (Appendix B) for the yields of char, tar plus light oil, liquor and gas
//!   plus H2S and the CO2, CO and CH4+C2H6 fractions of the gas, from the
//!   proximate and ultimate analyses. The products are allocated element by
//!   element: tar composition within the measured 500 C tars of USBM B569
//!   Table 5, gas species and water from the predictions (each with its
//!   standard error), the char takes the remainder. Inputs outside the
//!   construction ranges (RI 7561 Table 6) are refused.
//! * **900 C pilot** (`Branch::Pilot900`): the measured 13-inch BM-AGA tests
//!   of USBM B510 (Tables 1, 5, 7, 10) for the same coal sample only: coke
//!   yield and analysis, tar, light oil, ammonia, liquor and gas analysis as
//!   observations; tar within the measured 900 C tars of B569; the
//!   unrecovered loss is the remainder (with its element breakdown). Air
//!   leaking into the retort is an addition (the gas N2 is taken as air).
//! * **Wood** (`Branch::Wood`): USGS SIR 2004-5292 char yields and char C, H,
//!   O for the tabulated pine and poplar woods at 250-500 C, 1 hour; the
//!   volatile stream is the element remainder (not split into water, tar and
//!   gas: no measurement in the source).
//!
//! See docs/process/MET1b-2.md for sources, applicability and
//! simplifications.

use std::{collections::BTreeMap, sync::OnceLock};

use serde::{Deserialize, Serialize};

use crate::element::ElementTable;

use super::{
    Error,
    balance::{self, Column, ELEMENTS, Observation, Problem, Residual},
    lot::{CoalAnalysis, Component, Lot, WATER_RECORD, WoodAnalysis, molar_mass},
    retort::{Carbonization, RetortSettings},
    thermo::REFERENCE_K,
};

/// Which data answered a carbonization.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Branch {
    Assay500,
    Pilot900,
    Wood,
}

/// Fit of the element allocation: every observation with its model value.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FitReport {
    pub branch: Branch,
    pub source: String,
    pub residuals: Vec<Residual>,
    /// Largest |model - target| / sigma.
    pub max_normalized_residual: f64,
    /// Air drawn into the retort (pilot branch), mol.
    pub air_mol: f64,
    /// Unrecovered loss of the test (pilot branch), kg, and its element
    /// composition (mass fractions).
    pub loss_kg: f64,
}

pub const RI7561_SOURCE: &str = "usbm-ri7561";
pub const B510_SOURCE: &str = "usbm-b510";
pub const B569_SOURCE: &str = "usbm-b569";
pub const WOOD_SOURCE: &str = "usgs-sir2004-5292";

/// Tolerances [design judgement, MET1b-2].
pub const ASSAY_FINAL_TOLERANCE_K: f64 = 10.0;
/// Fischer-type assays reach 500 C in about 50 min (USBM B571 via
/// MET1b-2a 2.1): 9.5 K/min, accepted within a factor of 2.
pub const ASSAY_HEATING_RATE_K_PER_MIN: [f64; 2] = [4.75, 19.0];
/// The assay holds at 500 C until gas evolution ends (about 3 h in all).
pub const ASSAY_MAXIMUM_HOLD_MINUTES: f64 = 180.0;
/// Bench assay charge (Fischer 50 g; the second Bureau unit similar).
pub const ASSAY_CHARGE_KG: [f64; 2] = [0.02, 0.1];
pub const ATMOSPHERIC_PA: [f64; 2] = [90_000.0, 110_000.0];
/// Largest accepted |normalized residual| of the assay allocation.
pub const ASSAY_RESIDUAL_LIMIT: f64 = 3.0;
pub const PILOT_FINAL_TOLERANCE_K: f64 = 10.0;
/// B510 single coals carbonized in 6.6-9.7 h; accepted program 6-10 h.
pub const PILOT_PROGRAM_HOURS: [f64; 2] = [6.0, 10.0];
/// 13-inch BM-AGA charges were about 40-52 kg (MET1b-2a 2.1 estimate).
pub const PILOT_CHARGE_KG: [f64; 2] = [30.0, 90.0];
pub const PILOT_RESIDUAL_LIMIT: f64 = 4.0;
pub const WOOD_FINAL_TOLERANCE_K: f64 = 10.0;
/// Preheated furnace: accepted when the sample reaches the furnace
/// temperature quickly (average at least 10 K/min).
pub const WOOD_MINIMUM_HEATING_RATE: f64 = 10.0;
/// One-hour rows: hold 54-66 min.
pub const WOOD_HOLD_MINUTES: [f64; 2] = [54.0, 66.0];
pub const WOOD_CHARGE_KG: [f64; 2] = [0.005, 0.04];

/// Ammonia in ammonium sulfate, kg NH3 per kg (NH4)2SO4.
pub const AMMONIA_PER_SULFATE: f64 = 2.0 * 17.031 / 132.14;
/// One short ton, kg; one cubic foot, m3; one grain, kg; 60 F in K; 30 in
/// Hg (at 0 C) in Pa.
pub const SHORT_TON_KG: f64 = 907.184_74;
pub const CUBIC_FOOT_M3: f64 = 0.028_316_846_592;
pub const GRAIN_KG: f64 = 6.479_891e-5;
pub const GAS_REFERENCE_K: f64 = 288.705_555_6;
pub const GAS_REFERENCE_PA: f64 = 30.0 * 3_386.389;
pub const MOLAR_GAS_CONSTANT: f64 = 8.314_462_618;
/// Dry air for the in-leakage (O2 : N2 with argon counted as N2).
pub const AIR_OXYGEN_FRACTION: f64 = 0.2095;

// ---------------------------------------------------------------- data

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RiData {
    pub schema_version: u32,
    pub source: String,
    pub end_temperature_k: f64,
    pub basis: String,
    pub misprint: String,
    pub input_range_percent: BTreeMap<String, [f64; 2]>,
    pub output_range_percent: BTreeMap<String, [f64; 2]>,
    pub models: Vec<RiModel>,
    pub validation_rows: Vec<RiValidationRow>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RiModel {
    pub name: String,
    pub label: String,
    pub locator: String,
    pub standard_error: f64,
    pub r_squared: f64,
    pub usable: bool,
    #[serde(default)]
    pub note: Option<String>,
    pub intercept: f64,
    pub terms: Vec<RiTerm>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RiTerm {
    pub variable: String,
    pub coefficient: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RiValidationRow {
    pub locator: String,
    pub data_source: String,
    pub moisture_as_received: f64,
    pub volatile_matter_dry: f64,
    pub fixed_carbon_dry: f64,
    pub ash_dry: f64,
    pub hydrogen_maf: f64,
    pub carbon_maf: f64,
    pub oxygen_maf: f64,
    pub sulfur_maf: f64,
    pub char_maf: f64,
    pub tar_plus_light_oil_maf: f64,
    pub liquor_maf: f64,
    pub gas_plus_hydrogen_sulfide_maf: f64,
    pub carbon_dioxide: f64,
    pub hydrogen: f64,
    pub carbon_monoxide: f64,
    pub methane_plus_ethane: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TarData {
    pub schema_version: u32,
    pub source: String,
    pub tars: Vec<Tar>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tar {
    pub coal: String,
    pub rank: String,
    pub temperature_c: f64,
    pub carbon: f64,
    pub hydrogen: f64,
    pub oxygen: f64,
    pub nitrogen: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PilotData {
    pub schema_version: u32,
    pub source: String,
    pub retort: String,
    pub wall_temperature_k: f64,
    pub carbonizing_hours: [f64; 2],
    pub gas_reference: String,
    pub entries: Vec<PilotEntry>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PilotEntry {
    pub sample: String,
    pub description: String,
    pub usable: bool,
    #[serde(default)]
    pub exclusion: Option<String>,
    #[serde(default)]
    pub note: Option<String>,
    pub locators: String,
    pub coal_percent: PilotCoal,
    pub yield_percent: PilotYield,
    pub per_short_ton: PilotPerTon,
    pub coke_dry_percent: PilotCoke,
    pub gas: PilotGas,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PilotCoal {
    pub dry_mmf_fixed_carbon: f64,
    pub moisture: f64,
    pub volatile_matter: f64,
    pub fixed_carbon: f64,
    pub ash: f64,
    pub hydrogen: f64,
    pub carbon: f64,
    pub nitrogen: f64,
    pub oxygen: f64,
    pub sulfur: f64,
    pub air_drying_loss: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PilotYield {
    pub coke: f64,
    pub gas: f64,
    pub tar: f64,
    pub light_oil: f64,
    pub free_ammonia: f64,
    pub liquor: f64,
    pub total: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PilotPerTon {
    pub gas_cubic_feet: f64,
    pub tar_gallons: f64,
    pub light_oil_in_gas_gallons: f64,
    pub light_oil_tar_to_170c_gallons: f64,
    pub ammonium_sulfate_pounds: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PilotCoke {
    pub volatile_matter: f64,
    pub fixed_carbon: f64,
    pub ash: f64,
    pub hydrogen: f64,
    pub carbon: f64,
    pub nitrogen: f64,
    pub oxygen: f64,
    pub sulfur: f64,
    pub heating_value_btu_per_lb: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PilotGas {
    pub specific_gravity: f64,
    pub btu_per_cubic_foot_determined: f64,
    pub btu_per_cubic_foot_calculated: f64,
    pub btu_per_pound_of_coal: f64,
    pub hydrogen_sulfide_grains_per_100_cubic_feet: f64,
    pub dry_volume_percent: PilotGasComposition,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PilotGasComposition {
    pub carbon_dioxide: f64,
    pub illuminants: f64,
    pub oxygen: f64,
    pub hydrogen: f64,
    pub carbon_monoxide: f64,
    pub methane: f64,
    pub ethane: f64,
    pub nitrogen: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WoodData {
    pub schema_version: u32,
    pub source: String,
    pub hold_hours: f64,
    pub charge_g: [f64; 2],
    pub woods: Vec<WoodEntry>,
    pub chars: Vec<WoodChar>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WoodEntry {
    pub sample: String,
    pub description: String,
    pub ash_dry_percent: f64,
    pub carbon_daf_percent: f64,
    pub hydrogen_daf_percent: f64,
    pub oxygen_daf_percent: f64,
    pub locator: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WoodChar {
    pub wood: String,
    pub temperature_c: f64,
    pub yield_percent: f64,
    pub carbon_daf_percent: f64,
    pub hydrogen_daf_percent: f64,
    pub oxygen_daf_percent: f64,
}

fn load<T: for<'de> Deserialize<'de>>(text: &str) -> Result<T, String> {
    toml::from_str(text).map_err(|e| e.to_string())
}

pub fn ri7561() -> Result<&'static RiData, Error> {
    static D: OnceLock<Result<RiData, String>> = OnceLock::new();
    D.get_or_init(|| {
        let d: RiData = load(include_str!(
            "../../../../data/metallurgy/carbonization-ri7561.toml"
        ))?;
        if d.schema_version != 1 || d.source != RI7561_SOURCE {
            return Err("ri7561 schema".into());
        }
        Ok(d)
    })
    .as_ref()
    .map_err(|e| Error::Data(e.clone()))
}

pub fn tars() -> Result<&'static TarData, Error> {
    static D: OnceLock<Result<TarData, String>> = OnceLock::new();
    D.get_or_init(|| {
        let d: TarData = load(include_str!("../../../../data/metallurgy/tar-b569.toml"))?;
        if d.schema_version != 1 || d.source != B569_SOURCE {
            return Err("b569 schema".into());
        }
        Ok(d)
    })
    .as_ref()
    .map_err(|e| Error::Data(e.clone()))
}

pub fn pilot() -> Result<&'static PilotData, Error> {
    static D: OnceLock<Result<PilotData, String>> = OnceLock::new();
    D.get_or_init(|| {
        let d: PilotData = load(include_str!(
            "../../../../data/metallurgy/carbonization-b510.toml"
        ))?;
        if d.schema_version != 1 || d.source != B510_SOURCE {
            return Err("b510 schema".into());
        }
        Ok(d)
    })
    .as_ref()
    .map_err(|e| Error::Data(e.clone()))
}

pub fn wood_data() -> Result<&'static WoodData, Error> {
    static D: OnceLock<Result<WoodData, String>> = OnceLock::new();
    D.get_or_init(|| {
        let d: WoodData = load(include_str!(
            "../../../../data/metallurgy/wood-char-usgs.toml"
        ))?;
        if d.schema_version != 1 || d.source != WOOD_SOURCE {
            return Err("wood schema".into());
        }
        Ok(d)
    })
    .as_ref()
    .map_err(|e| Error::Data(e.clone()))
}

impl PilotEntry {
    pub fn analysis(&self) -> CoalAnalysis {
        let a = &self.coal_percent;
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
            calorific_value_cal_per_g: None,
            source: format!("{B510_SOURCE}: {}", self.locators),
        }
    }
}

// --------------------------------------------------------- RI 7561 model

/// RI 7561 input variables (percent): moisture as received, VM, FC, ash
/// dry, H, C, O, S moisture- and ash-free.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct AssayInputs {
    pub wat: f64,
    pub vd: f64,
    pub fx: f64,
    pub ad: f64,
    pub hy: f64,
    pub ca: f64,
    pub ox: f64,
    pub su: f64,
}

impl AssayInputs {
    /// From a USBM-style analysis (ultimate H and O include the moisture).
    pub fn from_analysis(a: &CoalAnalysis, elements: &ElementTable) -> Result<Self, Error> {
        a.validate()?;
        let water = molar_mass("H2O", elements)?;
        let h = molar_mass("H", elements)?;
        let o = molar_mass("O", elements)?;
        let dry = 1.0 - a.moisture;
        let maf = 1.0 - a.moisture - a.ash;
        if dry <= 0.0 || maf <= 0.0 {
            return Err(Error::Range("coal without organic matter"));
        }
        Ok(Self {
            wat: 100.0 * a.moisture,
            vd: 100.0 * a.volatile_matter / dry,
            fx: 100.0 * a.fixed_carbon / dry,
            ad: 100.0 * a.ash / dry,
            hy: 100.0 * (a.hydrogen - a.moisture * 2.0 * h / water) / maf,
            ca: 100.0 * a.carbon / maf,
            ox: 100.0 * (a.oxygen - a.moisture * o / water) / maf,
            su: 100.0 * a.sulfur / maf,
        })
    }

    fn named(&self) -> [(&'static str, f64); 8] {
        [
            ("moisture_as_received", self.wat),
            ("volatile_matter_dry", self.vd),
            ("fixed_carbon_dry", self.fx),
            ("ash_dry", self.ad),
            ("hydrogen_maf", self.hy),
            ("carbon_maf", self.ca),
            ("oxygen_maf", self.ox),
            ("sulfur_maf", self.su),
        ]
    }

    /// X(1)..X(69) of RI 7561 Appendix B (index 0 unused). X(25) as the
    /// equations use it (VD**3 * OTC**3), not as printed.
    pub fn variables(&self, atomic: &AtomicWeights) -> Result<[f64; 70], Error> {
        let Self {
            wat,
            vd,
            fx,
            ad,
            hy,
            ca,
            ox,
            ..
        } = *self;
        if !(fx > 0.0 && hy > 0.0 && ca > 0.0) {
            return Err(Error::Range("assay variables need FC, H and C"));
        }
        let htc = (hy / atomic.h) / (ca / atomic.c);
        let otc = (ox / atomic.o) / (ca / atomic.c);
        let oth = (ox / atomic.o) / (hy / atomic.h);
        let r = vd / fx;
        let c100 = ca / 100.0;
        let mut x = [0.0; 70];
        x[1] = r;
        x[2] = vd;
        x[3] = hy;
        x[4] = ox;
        x[5] = vd * oth;
        x[6] = vd.sqrt() * oth.powi(2);
        x[7] = ox * wat;
        x[8] = wat * otc.powi(2);
        x[9] = oth * otc;
        x[10] = vd * otc * oth;
        x[11] = vd * hy;
        x[12] = wat * fx * otc;
        x[13] = r * oth;
        x[14] = r * wat;
        x[15] = r.powi(2) * oth.powi(2);
        x[16] = r.powi(3) * oth.powi(3);
        x[17] = r * ad;
        x[18] = vd * ox;
        x[19] = fx.sqrt() * ox;
        x[20] = wat * otc * oth;
        x[21] = wat * otc * ox;
        x[22] = wat * oth * hy;
        x[23] = r * otc;
        x[24] = r.powi(2) * otc.powi(2);
        x[25] = vd.powi(3) * otc.powi(3);
        x[26] = r * wat * ox;
        x[27] = hy * wat * fx.sqrt();
        x[28] = vd * ad * ox;
        x[29] = fx * ad * hy;
        x[30] = htc * hy * ad;
        x[31] = wat * oth * ad;
        x[32] = wat * fx;
        x[33] = otc * oth * ca.sqrt();
        x[34] = r * otc * fx;
        x[35] = wat * htc * ca.sqrt();
        x[36] = vd * hy * ox;
        x[37] = wat * hy * ox;
        x[38] = r * hy * htc;
        x[39] = r * ox * oth;
        x[40] = r * ca.sqrt() * otc;
        x[41] = r.powi(2) * oth.powi(2) * ox.powi(2);
        x[42] = r.powi(3) * oth.powi(3) * ox.powi(3);
        x[43] = wat * hy * otc;
        x[44] = wat.powi(2) * hy.powi(2) * otc.powi(2);
        x[45] = wat.powi(3) * hy.powi(3) * otc.powi(3);
        x[46] = oth.powi(2) * otc.powi(2);
        x[47] = oth.powi(3) * otc.powi(3);
        x[48] = wat.powi(2) * ox.powi(2) * hy.powi(2);
        x[49] = wat.powi(2) * ox.powi(2) * r.powi(2);
        x[50] = wat.powi(2) * hy.powi(2) * vd.powi(2);
        x[51] = vd.powi(2) * hy.powi(2);
        x[52] = vd.powi(3) * hy.powi(3);
        x[53] = hy.sqrt();
        x[54] = wat * ox * htc;
        x[55] = wat.powi(2) * ox.powi(2) * htc.powi(2);
        x[56] = wat.powi(3) * ox.powi(3) * htc.powi(3);
        x[57] = ox * ad * fx.sqrt() * ca.sqrt();
        x[58] = wat * ox * hy * vd.sqrt();
        x[59] = wat * hy * r * ca.sqrt();
        x[60] = hy * ox * ca * r;
        x[61] = vd * fx * oth * otc;
        x[62] = oth * otc * wat * r;
        x[63] = r * wat * c100;
        x[64] = r.powi(2) * wat.powi(2) * c100.powi(2);
        x[65] = r.powi(3) * wat.powi(3) * c100.powi(3);
        x[66] = r * wat * vd;
        x[67] = r.powi(2) * wat.powi(2) * vd.powi(2);
        x[68] = r.powi(3) * wat.powi(3) * vd.powi(3);
        x[69] = ox.sqrt();
        Ok(x)
    }
}

/// Atomic weights used for the atomic ratios of RI 7561 (from the element
/// table, g/mol).
#[derive(Debug, Clone, Copy)]
pub struct AtomicWeights {
    pub h: f64,
    pub c: f64,
    pub o: f64,
}

impl AtomicWeights {
    pub fn from(elements: &ElementTable) -> Result<Self, Error> {
        Ok(Self {
            h: molar_mass("H", elements)? * 1000.0,
            c: molar_mass("C", elements)? * 1000.0,
            o: molar_mass("O", elements)? * 1000.0,
        })
    }
}

/// RI 7561 predictions (percent): yields maf, gas fractions on an H2S- and
/// air-free basis.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AssayPrediction {
    pub inputs: AssayInputs,
    /// model name -> (value, standard error)
    pub values: BTreeMap<String, (f64, f64)>,
}

impl AssayPrediction {
    pub fn get(&self, name: &str) -> Result<(f64, f64), Error> {
        self.values
            .get(name)
            .copied()
            .ok_or_else(|| Error::Data(format!("assay model {name}")))
    }
}

pub const CHAR: &str = "char_maf_percent";
pub const TAR: &str = "tar_plus_light_oil_maf_percent";
pub const LIQUOR: &str = "liquor_maf_percent";
pub const GAS: &str = "gas_plus_hydrogen_sulfide_maf_percent";
pub const CO2: &str = "carbon_dioxide_volume_percent";
pub const CO: &str = "carbon_monoxide_volume_percent";
pub const PARAFFINS: &str = "methane_plus_ethane_volume_percent";

/// Evaluate the usable RI 7561 models without any range check (for
/// validation against the construction data).
pub fn evaluate_assay_models(
    inputs: &AssayInputs,
    elements: &ElementTable,
) -> Result<AssayPrediction, Error> {
    let data = ri7561()?;
    let x = inputs.variables(&AtomicWeights::from(elements)?)?;
    let mut values = BTreeMap::new();
    for m in data.models.iter().filter(|m| m.usable) {
        let mut v = m.intercept;
        for t in &m.terms {
            let index: usize = t
                .variable
                .strip_prefix('X')
                .and_then(|i| i.parse().ok())
                .filter(|i| (1..70).contains(i))
                .ok_or_else(|| Error::Data(format!("variable {}", t.variable)))?;
            v += t.coefficient * x[index];
        }
        if !v.is_finite() {
            return Err(Error::Data(format!("model {}", m.name)));
        }
        values.insert(m.name.clone(), (v, m.standard_error));
    }
    Ok(AssayPrediction {
        inputs: *inputs,
        values,
    })
}

/// The RI 7561 models where they apply: inputs inside the construction
/// ranges of Table 6, predictions inside the observed ranges of Table 6
/// widened by one standard error [design judgement] and not negative.
pub fn predict_assay(
    inputs: &AssayInputs,
    elements: &ElementTable,
) -> Result<AssayPrediction, Error> {
    let data = ri7561()?;
    for (name, value) in inputs.named() {
        let [lo, hi] = data
            .input_range_percent
            .get(name)
            .copied()
            .ok_or_else(|| Error::Data(format!("range {name}")))?;
        if !(value.is_finite() && (lo..=hi).contains(&value)) {
            return Err(Error::Range(
                "coal analysis outside the RI 7561 construction samples",
            ));
        }
    }
    let prediction = evaluate_assay_models(inputs, elements)?;
    for (name, (v, se)) in &prediction.values {
        let [lo, hi] = data
            .output_range_percent
            .get(name)
            .copied()
            .ok_or_else(|| Error::Data(format!("range {name}")))?;
        if !(*v >= 0.0 && *v >= lo - se && *v <= hi + se) {
            return Err(Error::Range(
                "assay prediction outside the RI 7561 observed range",
            ));
        }
    }
    Ok(prediction)
}

// ------------------------------------------------------------ dispatch

fn atomic_kg(elements: &ElementTable) -> Result<[f64; 5], Error> {
    let mut out = [0.0; 5];
    for (e, s) in ELEMENTS.iter().enumerate() {
        out[e] = molar_mass(s, elements)?;
    }
    Ok(out)
}

fn species_column(label: &str, formula: &str, elements: &ElementTable) -> Result<Column, Error> {
    let f = crate::formula::Formula::parse(formula, elements)
        .map_err(|e| Error::Data(e.to_string()))?;
    let mut v = [0.0; 5];
    for (s, n) in f.composition() {
        let e = ELEMENTS
            .iter()
            .position(|x| x == s)
            .ok_or_else(|| Error::Data(format!("element {s} outside the balance")))?;
        v[e] = f64::from(*n);
    }
    Ok(Column {
        label: label.into(),
        elements: v,
        mass_kg: molar_mass(formula, elements)?,
    })
}

fn element_column(e: usize, atomic: &[f64; 5]) -> Column {
    let mut v = [0.0; 5];
    v[e] = 1.0;
    Column {
        label: format!("element {}", ELEMENTS[e]),
        elements: v,
        mass_kg: atomic[e],
    }
}

/// Measured tars at one temperature as unit-mass columns (C+H+O+N = 1).
fn tar_columns(temperature_c: f64, atomic: &[f64; 5]) -> Result<Vec<Column>, Error> {
    let mut out = Vec::new();
    for t in tars()?
        .tars
        .iter()
        .filter(|t| (t.temperature_c - temperature_c).abs() < 0.5)
    {
        let sum = t.carbon + t.hydrogen + t.oxygen + t.nitrogen;
        let fractions: BTreeMap<String, f64> = [
            ("C", t.carbon),
            ("H", t.hydrogen),
            ("N", t.nitrogen),
            ("O", t.oxygen),
        ]
        .into_iter()
        .map(|(e, v)| (e.to_owned(), v / sum))
        .collect();
        out.push(Column {
            label: format!("tar {} {} C", t.coal, t.temperature_c),
            elements: balance::per_kg(&fractions, atomic),
            mass_kg: 1.0,
        });
    }
    if out.is_empty() {
        return Err(Error::Data(format!("no measured tar at {temperature_c} C")));
    }
    Ok(out)
}

fn matrix(record: &str, element_mol: &[f64; 5], atomic: &[f64; 5]) -> Option<Component> {
    let kg: Vec<f64> = element_mol
        .iter()
        .zip(atomic)
        .map(|(n, m)| n.max(0.0) * m)
        .collect();
    let total: f64 = kg.iter().sum();
    if total <= 0.0 {
        return None;
    }
    Some(Component::Matrix {
        record: record.into(),
        mass_kg: total,
        mass_fractions: ELEMENTS
            .iter()
            .zip(&kg)
            .filter(|(_, v)| **v > 0.0)
            .map(|(e, v)| ((*e).to_owned(), v / total))
            .collect(),
    })
}

fn chemical(record: &str, formula: &str, phase: &str, mol: f64) -> Option<Component> {
    (mol > 0.0).then(|| Component::Chemical {
        record: record.into(),
        formula: formula.into(),
        phase: phase.into(),
        mol,
    })
}

/// The coal lot must still be the coal as analysed.
fn check_coal_lot(lot: &Lot, a: &CoalAnalysis, elements: &ElementTable) -> Result<f64, Error> {
    // The weighed mass of the lot is the nominal mass times the reported
    // ultimate sum (rounded analyses sum to 100 +/- 0.2 %).
    let reported = a.carbon + a.hydrogen + a.oxygen + a.nitrogen + a.sulfur + a.ash;
    let mass = lot.mass_kg(elements)? / reported;
    let reference = Lot::coal(a, mass, elements)?;
    if !same_organic_and_ash(&reference, lot, elements)? {
        return Err(Error::Range(
            "lot composition differs from its reported analysis",
        ));
    }
    Ok(mass)
}

/// The same organic matter, free water and ash mass (MET1d-2b: the ash may
/// be split into analysed oxides or not, and a merged lot may hold both).
fn same_organic_and_ash(
    reference: &Lot,
    lot: &Lot,
    elements: &ElementTable,
) -> Result<bool, Error> {
    let (o1, w1, a1) = coal_parts(reference, elements)?;
    let (o2, w2, a2) = coal_parts(lot, elements)?;
    let close = |x: f64, y: f64| (x - y).abs() <= 1e-9 * x.abs().max(y.abs()) + 1e-15;
    Ok(o1.iter().zip(&o2).all(|(x, y)| close(*x, *y))
        && close(w1, w2)
        && close(ash_kg(&a1, elements)?, ash_kg(&a2, elements)?))
}

/// Mass of ash components, kg.
fn ash_kg(ash: &[Component], elements: &ElementTable) -> Result<f64, Error> {
    Lot::new("material.coal_ash", "", ash.to_vec()).mass_kg(elements)
}

/// Organic elements of a coal lot (mol, ELEMENTS order), its free water
/// (mol) and its ash components (unresolved materials and, MET1d-2b, the
/// analysed ash oxides), which carbonization passes to the solid product.
type CoalParts = ([f64; 5], f64, Vec<Component>);

fn coal_parts(lot: &Lot, elements: &ElementTable) -> Result<CoalParts, Error> {
    let mut organic = [0.0; 5];
    let mut water = 0.0;
    for c in &lot.components {
        match c {
            Component::Chemical { record, mol, .. } if record == WATER_RECORD => water += mol,
            Component::Matrix {
                mass_kg,
                mass_fractions,
                ..
            } => {
                for (e, x) in mass_fractions {
                    let i = ELEMENTS
                        .iter()
                        .position(|s| s == e)
                        .ok_or_else(|| Error::Data(format!("element {e}")))?;
                    organic[i] += x * mass_kg / molar_mass(e, elements)?;
                }
            }
            Component::Unresolved { .. } => {}
            Component::Chemical { phase, .. } if phase == "s" => {}
            _ => return Err(Error::Range("not a coal lot")),
        }
    }
    let ash = lot
        .ash_components()
        .into_iter()
        .filter(|c| match c {
            Component::Unresolved { mass_kg, .. } => *mass_kg > 0.0,
            Component::Chemical { mol, .. } => *mol > 0.0,
            _ => false,
        })
        .collect();
    Ok((organic, water, ash))
}

fn limit_check(residuals: &[Residual], limit: f64, message: &'static str) -> Result<f64, Error> {
    let max = residuals
        .iter()
        .map(|r| r.normalized().abs())
        .fold(0.0_f64, f64::max);
    if max.is_nan() || max > limit {
        return Err(Error::Range(message));
    }
    Ok(max)
}

fn within(v: f64, [lo, hi]: [f64; 2]) -> bool {
    v.is_finite() && (lo..=hi).contains(&v)
}

/// Which branch a program and charge would use (None: no data).
pub fn branch_for(
    lot: &Lot,
    settings: &RetortSettings,
    elements: &ElementTable,
) -> Result<Option<Branch>, Error> {
    let mass = lot.mass_kg(elements)?;
    let atmospheric = within(settings.pressure_pa, ATMOSPHERIC_PA);
    if !atmospheric {
        return Ok(None);
    }
    if lot.wood_analysis.is_some() {
        return Ok(within(mass, WOOD_CHARGE_KG).then_some(Branch::Wood));
    }
    if lot.coal_analysis.is_none() {
        return Ok(None);
    }
    let t = settings.final_temperature_k;
    if (t - 773.15).abs() <= ASSAY_FINAL_TOLERANCE_K && within(mass, ASSAY_CHARGE_KG) {
        return Ok(Some(Branch::Assay500));
    }
    if (t - 1173.15).abs() <= PILOT_FINAL_TOLERANCE_K && within(mass, PILOT_CHARGE_KG) {
        return Ok(Some(Branch::Pilot900));
    }
    Ok(None)
}

// ------------------------------------------------------- 500 C assay

pub fn carbonize_assay(
    lot: &Lot,
    settings: &RetortSettings,
    elements: &ElementTable,
) -> Result<Carbonization, Error> {
    settings.validate()?;
    let a = lot
        .coal_analysis
        .as_ref()
        .ok_or(Error::Range("assay needs a coal with its analysis"))?;
    let data = ri7561()?;
    if (settings.final_temperature_k - data.end_temperature_k).abs() > ASSAY_FINAL_TOLERANCE_K
        || !within(
            settings.heating_rate_k_per_min,
            ASSAY_HEATING_RATE_K_PER_MIN,
        )
        || settings.hold_minutes > ASSAY_MAXIMUM_HOLD_MINUTES
        || !within(settings.pressure_pa, ATMOSPHERIC_PA)
    {
        return Err(Error::Range("no assay data for this program"));
    }
    let mass = check_coal_lot(lot, a, elements)?;
    if !within(mass, ASSAY_CHARGE_KG) {
        return Err(Error::Range("charge mass outside the assay scale"));
    }
    let prediction = predict_assay(&AssayInputs::from_analysis(a, elements)?, elements)?;
    let atomic = atomic_kg(elements)?;
    let (organic, water_mol, ash) = coal_parts(lot, elements)?;
    let maf_kg = mass * (1.0 - a.moisture - a.ash);
    let pct = |name: &str| -> Result<(f64, f64), Error> {
        let (v, se) = prediction.get(name)?;
        Ok((v / 100.0 * maf_kg, se / 100.0 * maf_kg))
    };
    let mut columns = tar_columns(500.0, &atomic)?;
    let tar_count = columns.len();
    let tar_s = columns.len();
    columns.push(element_column(4, &atomic));
    let water = columns.len();
    columns.push(species_column("water", "H2O", elements)?);
    let gas0 = columns.len();
    for (label, f) in [
        ("CO2", "CO2"),
        ("CO", "CO"),
        ("H2", "H2"),
        ("CH4", "CH4"),
        ("C2H6", "C2H6"),
        ("H2S", "H2S"),
    ] {
        columns.push(species_column(label, f, elements)?);
    }
    let [co2, co, h2, ch4, c2h6, h2s] = [0, 1, 2, 3, 4, 5].map(|i| gas0 + i);
    let n = columns.len();
    let mut observations = Vec::new();
    let (char_kg, char_se) = pct(CHAR)?;
    observations.push(Observation {
        label: "char (maf), RI 7561".into(),
        terms: Problem::remainder_mass_terms(&atomic, n),
        target: char_kg,
        sigma: char_se,
    });
    let (tar_kg, tar_se) = pct(TAR)?;
    let mut tar_terms: Vec<(usize, f64)> = (0..tar_count).map(|j| (j, 1.0)).collect();
    tar_terms.push((tar_s, atomic[4]));
    observations.push(Observation {
        label: "tar plus light oil, RI 7561".into(),
        terms: tar_terms,
        target: tar_kg,
        sigma: tar_se,
    });
    let (liq_kg, liq_se) = pct(LIQUOR)?;
    observations.push(Observation {
        label: "liquor (water of decomposition), RI 7561".into(),
        terms: vec![(water, columns[water].mass_kg)],
        target: liq_kg,
        sigma: liq_se,
    });
    let (gas_kg, gas_se) = pct(GAS)?;
    observations.push(Observation {
        label: "gas plus H2S, RI 7561".into(),
        terms: (gas0..n).map(|j| (j, columns[j].mass_kg)).collect(),
        target: gas_kg,
        sigma: gas_se,
    });
    // Gas fractions (H2S- and air-free): n_k - f N = 0, sigma = SE x N.
    let (f_co2, se_co2) = prediction.get(CO2)?;
    let (f_co, se_co) = prediction.get(CO)?;
    let (f_par, se_par) = prediction.get(PARAFFINS)?;
    let f_h2 = (100.0 - f_co2 - f_co - f_par).max(0.0);
    let mean_kg = (f_co2 * columns[co2].mass_kg
        + f_co * columns[co].mass_kg
        + f_par * columns[ch4].mass_kg
        + f_h2 * columns[h2].mass_kg)
        / (f_co2 + f_co + f_par + f_h2);
    let n_hat = gas_kg / mean_kg;
    let free = [co2, co, h2, ch4, c2h6];
    for (label, cols, f, se) in [
        ("CO2 fraction, RI 7561", vec![co2], f_co2, se_co2),
        ("CO fraction, RI 7561", vec![co], f_co, se_co),
        ("CH4+C2H6 fraction, RI 7561", vec![ch4, c2h6], f_par, se_par),
    ] {
        let mut terms: Vec<(usize, f64)> = free.iter().map(|j| (*j, -f / 100.0)).collect();
        for j in cols {
            terms.iter_mut().find(|t| t.0 == j).expect("gas column").1 += 1.0;
        }
        observations.push(Observation {
            label: label.into(),
            terms,
            target: 0.0,
            sigma: se / 100.0 * n_hat,
        });
    }
    // Unobserved: tar sulfur, H2S and ethane (pulled weakly to zero), the
    // split among the measured tars (tiny ridge for a unique answer).
    let per = 1.0 / mass;
    let mut priors: Vec<(usize, f64)> = (0..tar_count).map(|j| (j, 1e-3 * per)).collect();
    priors.extend([(tar_s, 0.1 * per), (h2s, 0.1 * per), (c2h6, 0.1 * per)]);
    let problem = Problem {
        columns,
        input: organic,
        observations,
        priors,
    };
    let s = problem.solve()?;
    let max = limit_check(
        &s.residuals,
        ASSAY_RESIDUAL_LIMIT,
        "assay prediction cannot be closed in the element balance",
    )?;
    let x = &s.amounts;
    let mut tar_mol = [0.0; 5];
    for (column, amount) in problem.columns.iter().zip(x).take(tar_count) {
        for (t, v) in tar_mol.iter_mut().zip(column.elements) {
            *t += v * amount;
        }
    }
    tar_mol[4] += x[tar_s];
    let mut char_components: Vec<Component> = matrix("material.char", &s.remainder, &atomic)
        .into_iter()
        .collect();
    char_components.extend(ash);
    let mut char_lot = Lot::new("material.char", &a.sample, char_components);
    char_lot.ash_analysis = lot.ash_analysis.clone();
    let tar_lot = Lot::new(
        "material.tar_and_light_oil",
        &a.sample,
        matrix("material.tar_and_light_oil", &tar_mol, &atomic)
            .into_iter()
            .collect(),
    );
    let liquor = Lot::new(
        "material.retort_liquor",
        &a.sample,
        chemical(WATER_RECORD, "H2O", "l", water_mol + x[water])
            .into_iter()
            .collect(),
    );
    let gas = Lot::new(
        "material.retort_gas",
        &a.sample,
        [
            ("species.legacy_015", "CO2", x[co2]),
            ("species.legacy_052", "CO", x[co]),
            ("substance.hydrogen", "H2", x[h2]),
            ("substance.methane", "CH4", x[ch4]),
            ("substance.ethane", "C2H6", x[c2h6]),
            ("substance.hydrogen_sulfide", "H2S", x[h2s]),
        ]
        .into_iter()
        .filter_map(|(r, f, n)| chemical(r, f, "g", n))
        .collect(),
    );
    let tar_model = tar_lot.mass_kg(elements)?;
    let gas_model = gas.mass_kg(elements)?;
    let result = Carbonization {
        entry: format!("{RI7561_SOURCE}:{}", a.sample),
        coke: char_lot,
        tar_and_loss: tar_lot,
        liquor,
        gas,
        water_adjustment_kg: 0.0,
        tar_and_loss_kg: (tar_kg, tar_model),
        gas_kg: (gas_kg, gas_model),
        program_seconds: settings.program_seconds(),
        heat_evaluated: false,
        assumptions: vec![
            "RI 7561 regressions (500 C bench assay), with their standard errors as uncertainty"
                .into(),
            "tar plus light oil composition within the measured 500 C tars of USBM B569 Table 5"
                .into(),
            "char is the element remainder and holds all ash; tar sulfur, H2S and ethane are not observed (kept at zero unless the fit needs them)"
                .into(),
            "hydrogen is not taken from RI 7561 (its equation is not reproduced); it follows from the balance"
                .into(),
            "no ammonia is allocated (not measured by the assay)".into(),
        ],
        fit: Some(FitReport {
            branch: Branch::Assay500,
            source: RI7561_SOURCE.into(),
            residuals: s.residuals,
            max_normalized_residual: max,
            air_mol: 0.0,
            loss_kg: 0.0,
        }),
    };
    super::retort::check_balance_with_addition(lot, &result, &[0.0; 5], elements)?;
    Ok(result)
}

// ------------------------------------------------------- 900 C pilot

pub fn carbonize_pilot(
    lot: &Lot,
    settings: &RetortSettings,
    elements: &ElementTable,
) -> Result<Carbonization, Error> {
    settings.validate()?;
    let a = lot
        .coal_analysis
        .as_ref()
        .ok_or(Error::Range("pilot test needs a coal with its analysis"))?;
    let data = pilot()?;
    let hours = settings.program_seconds() / 3600.0;
    if (settings.final_temperature_k - data.wall_temperature_k).abs() > PILOT_FINAL_TOLERANCE_K
        || !within(hours, PILOT_PROGRAM_HOURS)
        || !within(settings.pressure_pa, ATMOSPHERIC_PA)
    {
        return Err(Error::Range("no pilot test data for this program"));
    }
    let entry = data
        .entries
        .iter()
        .find(|e| e.analysis().matches(a, super::retort::SAMPLE_TOLERANCE))
        .ok_or(Error::Range("no pilot test entry for this coal"))?;
    if !entry.usable {
        return Err(Error::Range(
            "pilot test entry is inconsistent in the source (re-analysis needed)",
        ));
    }
    let mass = check_coal_lot(lot, a, elements)?;
    if !within(mass, PILOT_CHARGE_KG) {
        return Err(Error::Range("charge mass outside the pilot test scale"));
    }
    let atomic = atomic_kg(elements)?;
    let (organic, water_mol, ash) = coal_parts(lot, elements)?;
    let ash_kg = ash_kg(&ash, elements)?;
    let mut input = organic;
    let h2o = species_column("H2O", "H2O", elements)?;
    for (i, v) in input.iter_mut().enumerate() {
        *v += h2o.elements[i] * water_mol;
    }
    let y = &entry.yield_percent;
    let per = &entry.per_short_ton;
    let k = &entry.coke_dry_percent;
    let g = &entry.gas.dry_volume_percent;
    let w = |p: f64| p / 100.0 * mass;
    let rel = |v: f64, r: f64| (v.abs() * r).max(0.0005 * mass);

    let mut columns = tar_columns(900.0, &atomic)?;
    let tar_count = columns.len();
    let tar_s = columns.len();
    columns.push(element_column(4, &atomic));
    let light_oil = columns.len();
    columns.push(species_column("light oil (benzene)", "C6H6", elements)?);
    let gas0 = columns.len();
    let gas_species = [
        ("CO2", "CO2", g.carbon_dioxide),
        ("illuminants (ethylene)", "C2H4", g.illuminants),
        ("O2", "O2", g.oxygen),
        ("H2", "H2", g.hydrogen),
        ("CO", "CO", g.carbon_monoxide),
        ("CH4", "CH4", g.methane),
        ("C2H6", "C2H6", g.ethane),
        ("N2", "N2", g.nitrogen),
    ];
    for (label, f, _) in gas_species {
        columns.push(species_column(label, f, elements)?);
    }
    let h2s = columns.len();
    columns.push(species_column("H2S", "H2S", elements)?);
    let free_nh3 = columns.len();
    columns.push(species_column("free NH3", "NH3", elements)?);
    let liquor_water = columns.len();
    columns.push(species_column("liquor water", "H2O", elements)?);
    let fixed_nh3 = columns.len();
    columns.push(species_column("fixed NH3", "NH3", elements)?);
    let coke0 = columns.len();
    for e in 0..5 {
        columns.push(element_column(e, &atomic));
    }
    let air = columns.len();
    columns.push(Column {
        label: "air drawn in".into(),
        elements: [
            0.0,
            0.0,
            -2.0 * (1.0 - AIR_OXYGEN_FRACTION),
            -2.0 * AIR_OXYGEN_FRACTION,
            0.0,
        ],
        mass_kg: 0.0,
    });
    let mut obs = Vec::new();
    // Coke (dry, with all the ash) and its ultimate analysis.
    let coke_kg = w(y.coke);
    let coke_terms: Vec<(usize, f64)> = (0..5).map(|e| (coke0 + e, atomic[e])).collect();
    obs.push(Observation {
        label: "coke, B510 Table 5".into(),
        terms: coke_terms.clone(),
        target: coke_kg - ash_kg,
        sigma: rel(coke_kg, 0.01),
    });
    for (e, f) in [k.carbon, k.hydrogen, k.nitrogen, k.oxygen, k.sulfur]
        .into_iter()
        .enumerate()
    {
        let f = f / 100.0;
        let mut terms: Vec<(usize, f64)> = coke_terms.iter().map(|(j, m)| (*j, -f * m)).collect();
        terms[e].1 += atomic[e];
        obs.push(Observation {
            label: format!("coke {}, B510 Table 7", ELEMENTS[e]),
            terms,
            target: f * ash_kg,
            sigma: 0.001 * coke_kg,
        });
    }
    let mut tar_terms: Vec<(usize, f64)> = (0..tar_count).map(|j| (j, 1.0)).collect();
    tar_terms.push((tar_s, atomic[4]));
    obs.push(Observation {
        label: "tar, B510 Table 5".into(),
        terms: tar_terms,
        target: w(y.tar),
        sigma: rel(w(y.tar), 0.02),
    });
    obs.push(Observation {
        label: "light oil, B510 Table 5".into(),
        terms: vec![(light_oil, columns[light_oil].mass_kg)],
        target: w(y.light_oil),
        sigma: rel(w(y.light_oil), 0.02),
    });
    obs.push(Observation {
        label: "free ammonia, B510 Table 5".into(),
        terms: vec![(free_nh3, columns[free_nh3].mass_kg)],
        target: w(y.free_ammonia),
        sigma: rel(w(y.free_ammonia), 0.02),
    });
    obs.push(Observation {
        label: "liquor, B510 Table 5".into(),
        terms: vec![
            (liquor_water, columns[liquor_water].mass_kg),
            (fixed_nh3, columns[fixed_nh3].mass_kg),
        ],
        target: w(y.liquor),
        sigma: rel(w(y.liquor), 0.02),
    });
    let nh3_total = per.ammonium_sulfate_pounds / 2000.0 * AMMONIA_PER_SULFATE * mass;
    obs.push(Observation {
        label: "total ammonia as sulfate, B510 Table 5".into(),
        terms: vec![
            (free_nh3, columns[free_nh3].mass_kg),
            (fixed_nh3, columns[fixed_nh3].mass_kg),
        ],
        target: nh3_total,
        sigma: rel(nh3_total, 0.02),
    });
    // Gas: volume saturated at 60 F and 30 in Hg, composition dry.
    let saturated_m3 = per.gas_cubic_feet * CUBIC_FOOT_M3 / SHORT_TON_KG * mass;
    let vapour = water_saturation_pressure_pa(GAS_REFERENCE_K)? / GAS_REFERENCE_PA;
    let molar_m3 = MOLAR_GAS_CONSTANT * GAS_REFERENCE_K / GAS_REFERENCE_PA;
    let dry_mol = saturated_m3 * (1.0 - vapour) / molar_m3;
    let gas_cols: Vec<usize> = (0..gas_species.len()).map(|i| gas0 + i).collect();
    obs.push(Observation {
        label: "dry gas volume, B510 Table 5".into(),
        terms: gas_cols.iter().map(|j| (*j, 1.0)).collect(),
        target: dry_mol,
        sigma: rel(dry_mol, 0.02).max(1e-9),
    });
    for (i, (label, _, pct)) in gas_species.iter().enumerate() {
        let f = pct / 100.0;
        let mut terms: Vec<(usize, f64)> = gas_cols.iter().map(|j| (*j, -f)).collect();
        terms[i].1 += 1.0;
        obs.push(Observation {
            label: format!("gas {label} fraction, B510 Table 10"),
            terms,
            target: 0.0,
            sigma: 0.001 * dry_mol,
        });
    }
    let h2s_kg = entry.gas.hydrogen_sulfide_grains_per_100_cubic_feet * GRAIN_KG
        / (100.0 * CUBIC_FOOT_M3)
        * saturated_m3;
    obs.push(Observation {
        label: "H2S, B510 Table 10".into(),
        terms: vec![(h2s, columns[h2s].mass_kg)],
        target: h2s_kg,
        sigma: rel(h2s_kg, 0.05).max(1e-9),
    });
    let mut gas_mass_terms: Vec<(usize, f64)> =
        gas_cols.iter().map(|j| (*j, columns[*j].mass_kg)).collect();
    gas_mass_terms.push((h2s, columns[h2s].mass_kg));
    obs.push(Observation {
        label: "gas, B510 Table 5".into(),
        terms: gas_mass_terms,
        target: w(y.gas),
        sigma: rel(w(y.gas), 0.03),
    });
    // The gas N2 is air drawn into the retort: the air is no free source of
    // oxygen [assumption].
    let n2 = gas0 + 7;
    obs.push(Observation {
        label: "air = gas N2 / 0.7905".into(),
        terms: vec![(air, 1.0 - AIR_OXYGEN_FRACTION), (n2, -1.0)],
        target: 0.0,
        sigma: 0.001 * dry_mol,
    });
    // Unrecovered: 100 % minus the printed total [allowance 0.5 % of coal].
    let n = columns.len();
    obs.push(Observation {
        label: "unrecovered (100 - total), B510 Table 5".into(),
        terms: Problem::remainder_mass_terms(&atomic, n),
        target: w(100.0 - y.total),
        sigma: 0.005 * mass,
    });
    let per_kg = 1.0 / mass;
    let mut priors: Vec<(usize, f64)> = (0..tar_count).map(|j| (j, 1e-3 * per_kg)).collect();
    priors.push((tar_s, 0.1 * per_kg));
    let problem = Problem {
        columns,
        input,
        observations: obs,
        priors,
    };
    let s = problem.solve()?;
    let max = limit_check(
        &s.residuals,
        PILOT_RESIDUAL_LIMIT,
        "pilot test entry cannot be closed in the element balance",
    )?;
    let x = &s.amounts;
    let mut tar_mol = [0.0; 5];
    for (column, amount) in problem.columns.iter().zip(x).take(tar_count) {
        for (t, v) in tar_mol.iter_mut().zip(column.elements) {
            *t += v * amount;
        }
    }
    tar_mol[4] += x[tar_s];
    let coke_mol: [f64; 5] = std::array::from_fn(|e| x[coke0 + e]);
    let mut coke_components: Vec<Component> = matrix("material.coke", &coke_mol, &atomic)
        .into_iter()
        .collect();
    coke_components.extend(ash);
    let mut coke = Lot::new("material.coke", &entry.sample, coke_components);
    coke.ash_analysis = lot.ash_analysis.clone();
    let mut tar_components: Vec<Component> = Vec::new();
    tar_components.extend(matrix("material.coal_tar", &tar_mol, &atomic));
    tar_components.extend(chemical("substance.benzene", "C6H6", "l", x[light_oil]));
    tar_components.extend(matrix("material.carbonization_loss", &s.remainder, &atomic));
    let tar_lot = Lot::new("material.tar_and_loss", &entry.sample, tar_components);
    let liquor = Lot::new(
        "material.retort_liquor",
        &entry.sample,
        [
            chemical(WATER_RECORD, "H2O", "l", x[liquor_water]),
            chemical("species.legacy_018", "NH3", "aq", x[fixed_nh3]),
        ]
        .into_iter()
        .flatten()
        .collect(),
    );
    let records = [
        "species.legacy_015",
        "substance.ethylene",
        "species.legacy_053",
        "substance.hydrogen",
        "species.legacy_052",
        "substance.methane",
        "substance.ethane",
        "species.legacy_054",
    ];
    let mut gas_components: Vec<Component> = gas_species
        .iter()
        .zip(records)
        .enumerate()
        .filter_map(|(i, ((_, f, _), r))| chemical(r, f, "g", x[gas0 + i]))
        .collect();
    gas_components.extend(chemical("substance.hydrogen_sulfide", "H2S", "g", x[h2s]));
    gas_components.extend(chemical("species.legacy_032", "NH3", "g", x[free_nh3]));
    let gas = Lot::new("material.retort_gas", &entry.sample, gas_components);
    let loss_kg: f64 = s.remainder.iter().zip(&atomic).map(|(n, m)| n * m).sum();
    let tar_model = tar_lot.mass_kg(elements)?;
    let gas_model = gas.mass_kg(elements)?;
    let addition = air_elements(x[air]);
    let result = Carbonization {
        entry: entry.sample.clone(),
        coke,
        tar_and_loss: tar_lot,
        liquor,
        gas,
        water_adjustment_kg: 0.0,
        tar_and_loss_kg: (
            w(y.tar) + w(y.light_oil) + w(100.0 - y.total),
            tar_model,
        ),
        gas_kg: (w(y.gas + y.free_ammonia), gas_model),
        program_seconds: settings.program_seconds(),
        heat_evaluated: false,
        assumptions: vec![
            "measured 13-inch BM-AGA test of the same coal sample (USBM B510)".into(),
            "tar composition within the measured 900 C tars of USBM B569 Table 5".into(),
            "light oil counted as benzene; illuminants as ethylene; gas N2 as air drawn into the retort"
                .into(),
            "fixed ammonia kept in the liquor as dissolved NH3 (its anions are not reported)"
                .into(),
            "the unrecovered loss of the test is the element remainder, kept with the tar"
                .into(),
            "all coal ash stays in the coke (no mineral reactions)".into(),
        ],
        fit: Some(FitReport {
            branch: Branch::Pilot900,
            source: B510_SOURCE.into(),
            residuals: s.residuals,
            max_normalized_residual: max,
            air_mol: x[air],
            loss_kg,
        }),
    };
    super::retort::check_balance_with_addition(lot, &result, &addition, elements)?;
    Ok(result)
}

/// Element mol (ELEMENTS order) of `air_mol` of dry air drawn in.
pub fn air_elements(air_mol: f64) -> [f64; 5] {
    [
        0.0,
        0.0,
        2.0 * (1.0 - AIR_OXYGEN_FRACTION) * air_mol,
        2.0 * AIR_OXYGEN_FRACTION * air_mol,
        0.0,
    ]
}

/// IAPWS-IF97 saturation pressure of water (region 4, Eq. 30), Pa, for
/// 273.15-647.096 K.
pub fn water_saturation_pressure_pa(t: f64) -> Result<f64, Error> {
    if !(273.15..=647.096).contains(&t) {
        return Err(Error::Range("saturation pressure outside 273.15-647.096 K"));
    }
    const N: [f64; 10] = [
        0.116_705_214_527_67e4,
        -0.724_213_167_032_06e6,
        -0.170_738_469_400_92e2,
        0.120_208_247_024_70e5,
        -0.323_255_503_223_33e7,
        0.149_151_086_135_30e2,
        -0.482_326_573_615_91e4,
        0.405_113_405_420_57e6,
        -0.238_555_575_678_49,
        0.650_175_348_447_98e3,
    ];
    let th = t + N[8] / (t - N[9]);
    let a = th * th + N[0] * th + N[1];
    let b = N[2] * th * th + N[3] * th + N[4];
    let c = N[5] * th * th + N[6] * th + N[7];
    Ok((2.0 * c / (-b + (b * b - 4.0 * a * c).sqrt())).powi(4) * 1e6)
}

// ---------------------------------------------------------------- wood

impl WoodEntry {
    pub fn analysis(&self) -> WoodAnalysis {
        WoodAnalysis {
            sample: self.sample.clone(),
            ash: self.ash_dry_percent / 100.0,
            carbon_daf: self.carbon_daf_percent / 100.0,
            hydrogen_daf: self.hydrogen_daf_percent / 100.0,
            oxygen_daf: self.oxygen_daf_percent / 100.0,
            source: format!("{WOOD_SOURCE}: {}", self.locator),
        }
    }
}

pub fn carbonize_wood(
    lot: &Lot,
    settings: &RetortSettings,
    elements: &ElementTable,
) -> Result<Carbonization, Error> {
    settings.validate()?;
    let a = lot
        .wood_analysis
        .as_ref()
        .ok_or(Error::Range("no carbonization data for this wood"))?;
    let data = wood_data()?;
    let entry = data
        .woods
        .iter()
        .find(|w| w.analysis().same_as(a))
        .ok_or(Error::Range("no carbonization data for this wood"))?;
    let mass = lot.mass_kg(elements)?;
    let reference = Lot::wood(&entry.analysis(), mass, elements)?;
    // The same wood within rounding (MET1d-1.1: a lot split from a larger
    // lot is not bit-identical to the reference; the coal check's 1e-9).
    if !same_organic_and_ash(&reference, lot, elements)? {
        return Err(Error::Range(
            "lot composition differs from its reported analysis",
        ));
    }
    if !within(mass, WOOD_CHARGE_KG)
        || !within(settings.pressure_pa, ATMOSPHERIC_PA)
        || settings.heating_rate_k_per_min < WOOD_MINIMUM_HEATING_RATE
        || !within(settings.hold_minutes, WOOD_HOLD_MINUTES)
    {
        return Err(Error::Range("no wood carbonization data for this program"));
    }
    let row = data
        .chars
        .iter()
        .filter(|c| c.wood == entry.sample)
        .find(|c| {
            (c.temperature_c + 273.15 - settings.final_temperature_k).abs()
                <= WOOD_FINAL_TOLERANCE_K
        })
        .ok_or(Error::Range("no wood carbonization data for this program"))?;
    let atomic = atomic_kg(elements)?;
    let (organic, _, ash) = coal_parts(lot, elements)?;
    let ash_kg = ash_kg(&ash, elements)?;
    let char_daf_kg = row.yield_percent / 100.0 * mass - ash_kg;
    if char_daf_kg <= 0.0 {
        return Err(Error::Range("char yield below the ash of the wood"));
    }
    let sum = row.carbon_daf_percent + row.hydrogen_daf_percent + row.oxygen_daf_percent;
    let char_mol: [f64; 5] = [
        char_daf_kg * row.carbon_daf_percent / sum / atomic[0],
        char_daf_kg * row.hydrogen_daf_percent / sum / atomic[1],
        0.0,
        char_daf_kg * row.oxygen_daf_percent / sum / atomic[3],
        0.0,
    ];
    let mut volatile = [0.0; 5];
    for e in 0..5 {
        volatile[e] = organic[e] - char_mol[e];
        if volatile[e] < -1e-12 * organic[e].max(1.0) {
            return Err(Error::Balance(format!(
                "{} of the char exceeds the wood",
                ELEMENTS[e]
            )));
        }
    }
    let mut char_components: Vec<Component> = matrix("material.charcoal", &char_mol, &atomic)
        .into_iter()
        .collect();
    char_components.extend(ash);
    let mut charcoal = Lot::new("material.charcoal", &entry.sample, char_components);
    charcoal.ash_analysis = lot.ash_analysis.clone();
    let volatiles = Lot::new(
        "material.wood_volatiles",
        &entry.sample,
        matrix("material.wood_volatiles", &volatile, &atomic)
            .into_iter()
            .collect(),
    );
    let volatile_kg = volatiles.mass_kg(elements)?;
    let result = Carbonization {
        entry: format!("{}:{}C", entry.sample, row.temperature_c),
        coke: charcoal,
        tar_and_loss: volatiles,
        liquor: Lot::new("material.retort_liquor", &entry.sample, Vec::new()),
        gas: Lot::new("material.retort_gas", &entry.sample, Vec::new()),
        water_adjustment_kg: 0.0,
        tar_and_loss_kg: (mass * (1.0 - row.yield_percent / 100.0), volatile_kg),
        gas_kg: (0.0, 0.0),
        program_seconds: settings.program_seconds(),
        heat_evaluated: false,
        assumptions: vec![
            "USGS SIR 2004-5292 char yield and char C, H, O (dry ash-free), 1 hour in a preheated furnace under nitrogen"
                .into(),
            "yield taken on the dry wood (the moisture of the air-dried feed is not tabulated)"
                .into(),
            "all ash stays in the char; the volatile stream (water, tar and gas together) is the element remainder"
                .into(),
        ],
        fit: Some(FitReport {
            branch: Branch::Wood,
            source: WOOD_SOURCE.into(),
            residuals: Vec::new(),
            max_normalized_residual: 0.0,
            air_mol: 0.0,
            loss_kg: 0.0,
        }),
    };
    super::retort::check_balance_with_addition(lot, &result, &[0.0; 5], elements)?;
    Ok(result)
}

/// Average heating rate that reaches `final_k` from the reference
/// temperature in `minutes` (helper for callers building programs).
pub fn rate_for(final_k: f64, minutes: f64) -> f64 {
    (final_k - REFERENCE_K) / minutes
}
