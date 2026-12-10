//! MET5 tin core (docs/process/MET5.md): the calcination of a lode concentrate, the smelting
//! of cassiterite in a reverberatory furnace, the smelting of its rich slag with scrap iron,
//! liquation and poling, bronze, tinplate and a gravimetric tin assay.
//!
//! - **Thermochemistry**: USGS Bulletin 2131 only. Cassiterite is printed to 1500 K: above it
//!   a heat that needs unreduced cassiterite is not given.
//! - **Arsenopyrite** has no printed formation enthalpy. The calciner reports only the heat
//!   to warm its charge and air; the furnaces leave arsenic, arsenopyrite and the iron
//!   sulfide it becomes out of their heat [simplification].
//! - **Practice figures** (how much tin stays in the slag, the iron in the metal, the dross)
//!   are printed values of old works [data/metallurgy/tin.toml]; the chemistry says what the
//!   reductant can do and keeps every element.
//!
//! Every balance is exact in elements and mass; what leaves to the room is listed. No rates.
//! Deterministic.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{element::ElementTable, ledger::Ledger};

use super::{
    Error,
    lead::{LeadSpecies, LeadThermo},
    lot::{ASH_COMPONENT_OXIDES, Component, Lot, molar_mass},
    thermo::{Data, REFERENCE_K, Species, evaluate_data, load_data},
    zinc::reducing_fuel,
};

pub const SOURCE: &str = include_str!("../../../../data/metallurgy/tin.toml");

/// Lot materials of the tin works (ledger records in `data/ledger/met5.toml`).
pub const LODE_RECORD: &str = "material.tin_ore";
pub const STREAM_RECORD: &str = "material.stream_tin";
pub const ROASTED_RECORD: &str = "material.roasted_tin_ore";
pub const CRUDE_RECORD: &str = "material.crude_tin";
pub const REFINED_RECORD: &str = "material.refined_tin";
pub const SLAG_RECORD: &str = "material.tin_slag";
pub const DROSS_RECORD: &str = "material.tin_dross";
pub const BRONZE_RECORD: &str = "material.bronze";
pub const BLACK_PLATE_RECORD: &str = "material.black_plate";
pub const TINPLATE_RECORD: &str = "material.tinplate";
pub const PICKLE_RECORD: &str = "material.pickle_liquor";

/// Heating a furnace, drawing the product and cooling, s [provisional].
pub const CALCINE_HEAT_AND_COOL_S: f64 = 2.0 * 3600.0;
pub const SMELT_HEAT_AND_COOL_S: f64 = 3.0 * 3600.0;
pub const REFINE_HEAT_AND_COOL_S: f64 = 1.0 * 3600.0;
pub const CAST_HEAT_AND_COOL_S: f64 = 2.0 * 3600.0;
/// Pickling, drying and greasing the plates before the pot, s [provisional].
pub const PICKLE_S: f64 = 3.0 * 3600.0;
/// Nitrogen of the air per oxygen, mol/mol (79/21).
const N2_PER_O2: f64 = 79.0 / 21.0;

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CalcineValues {
    pub min_k: f64,
    pub max_k: f64,
    pub air_ratio_max: f64,
    pub arsenic_to_fume: f64,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SmeltValues {
    pub min_k: f64,
    pub max_k: f64,
    pub tin_to_slag: f64,
    pub slag_tin_max: f64,
    pub crude_iron: f64,
    pub carbon_ratio_free: f64,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SlagValues {
    pub min_k: f64,
    pub max_k: f64,
    pub recovered: f64,
    pub rough_iron: f64,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RefineValues {
    pub min_k: f64,
    pub max_k: f64,
    pub refined_iron: f64,
    pub dross_tin_per_iron: f64,
    pub dross_oxidised: f64,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BronzeValues {
    pub min_k: f64,
    pub max_k: f64,
    pub tin_max: f64,
    pub tin_burn: f64,
    pub gunmetal: [f64; 2],
    pub bell_metal: [f64; 2],
    pub speculum: [f64; 2],
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TinplateValues {
    pub min_k: f64,
    pub max_k: f64,
    pub tin_kg_per_m2_face: f64,
    pub plate_m2_per_kg: f64,
    pub pickle_loss: f64,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TinOre {
    pub id: String,
    pub sno2: f64,
    pub fe2o3: f64,
    pub feass: f64,
}

/// The bundled values (`data/metallurgy/tin.toml`).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TinValues {
    pub schema_version: u32,
    pub calcine: CalcineValues,
    pub smelt: SmeltValues,
    pub slag: SlagValues,
    pub refine: RefineValues,
    pub bronze: BronzeValues,
    pub tinplate: TinplateValues,
    pub ore: Vec<TinOre>,
}

impl TinValues {
    pub fn bundled() -> Result<Self, Error> {
        let v: Self =
            toml::from_str(SOURCE).map_err(|e| Error::Data(format!("tin values: {e}")))?;
        v.validate()?;
        Ok(v)
    }

    pub fn validate(&self) -> Result<(), Error> {
        let frac = |x: f64| x.is_finite() && (0.0..1.0).contains(&x);
        let range = |lo: f64, hi: f64| lo.is_finite() && lo > 0.0 && hi > lo;
        let ok = self.schema_version == 1
            && range(self.calcine.min_k, self.calcine.max_k)
            && self.calcine.air_ratio_max >= 1.0
            && frac(self.calcine.arsenic_to_fume)
            && range(self.smelt.min_k, self.smelt.max_k)
            && frac(self.smelt.tin_to_slag)
            && frac(self.smelt.slag_tin_max)
            && frac(self.smelt.crude_iron)
            && self.smelt.carbon_ratio_free >= 1.0
            && range(self.slag.min_k, self.slag.max_k)
            && frac(self.slag.recovered)
            && frac(self.slag.rough_iron)
            && range(self.refine.min_k, self.refine.max_k)
            && frac(self.refine.refined_iron)
            && self.refine.dross_tin_per_iron > 0.0
            && self.refine.refined_iron * self.refine.dross_tin_per_iron < 1.0
            && frac(self.refine.dross_oxidised)
            && range(self.bronze.min_k, self.bronze.max_k)
            && frac(self.bronze.tin_max)
            && frac(self.bronze.tin_burn)
            && range(self.tinplate.min_k, self.tinplate.max_k)
            && self.tinplate.tin_kg_per_m2_face > 0.0
            && self.tinplate.plate_m2_per_kg > 0.0
            && frac(self.tinplate.pickle_loss)
            && self.ore.iter().all(|o| {
                frac(o.sno2) && frac(o.fe2o3) && frac(o.feass) && o.sno2 + o.fe2o3 + o.feass <= 1.0
            });
        if ok {
            Ok(())
        } else {
            Err(Error::Data("tin values out of range".into()))
        }
    }
}

// ---------------------------------------------------------------------------
// Thermochemistry
// ---------------------------------------------------------------------------

/// The rows of tin, cassiterite and copper beside the lead-system and MET1 thermochemistry.
#[derive(Debug, Clone)]
pub struct TinThermo {
    tin: Data,
    cassiterite: Data,
    copper: Data,
    pub(crate) lead: LeadThermo,
}

impl TinThermo {
    pub fn builtin() -> Result<Self, Error> {
        let ledger = Ledger::builtin().map_err(|e| Error::Data(e.to_string()))?;
        Self::from_ledger(&ledger)
    }

    pub fn from_ledger(ledger: &Ledger) -> Result<Self, Error> {
        Ok(Self {
            tin: load_data(ledger, &["tin_crystal", "tin_liquid"])?,
            cassiterite: load_data(ledger, &["cassiterite"])?,
            copper: load_data(ledger, &["copper_crystal", "copper_liquid"])?,
            lead: LeadThermo::from_ledger(ledger)?,
        })
    }

    pub fn tin_melting_k(&self) -> f64 {
        self.tin.first_junction().unwrap_or(f64::NAN)
    }

    pub fn copper_melting_k(&self) -> f64 {
        self.copper.first_junction().unwrap_or(f64::NAN)
    }

    pub fn tin_enthalpy(&self, kelvin: f64) -> Result<f64, Error> {
        Ok(evaluate_data(&self.tin, kelvin, false)?.enthalpy_j_per_mol)
    }

    pub fn cassiterite_enthalpy(&self, kelvin: f64) -> Result<f64, Error> {
        Ok(evaluate_data(&self.cassiterite, kelvin, false)?.enthalpy_j_per_mol)
    }

    pub fn copper_enthalpy(&self, kelvin: f64) -> Result<f64, Error> {
        Ok(evaluate_data(&self.copper, kelvin, false)?.enthalpy_j_per_mol)
    }

    /// The enthalpy of the solids and metals of `a` at `kelvin`, J. Arsenic, arsenopyrite
    /// and iron sulfide are not counted (see the module text).
    pub fn enthalpy_j(&self, a: &TinAmounts, kelvin: f64) -> Result<f64, Error> {
        let l = &self.lead;
        let mut e = 0.0;
        if a.sn > 0.0 {
            e += a.sn * self.tin_enthalpy(kelvin)?;
        }
        if a.sno2 > 0.0 {
            e += a.sno2 * self.cassiterite_enthalpy(kelvin)?;
        }
        if a.cu > 0.0 {
            e += a.cu * self.copper_enthalpy(kelvin)?;
        }
        if a.ag > 0.0 {
            e += a.ag * l.enthalpy_of(LeadSpecies::Silver, kelvin)?;
        }
        for (n, s) in [
            (a.fe, Species::Iron),
            (a.feo, Species::FerrousOxide),
            (a.fe2o3, Species::Hematite),
            (a.sio2, Species::Quartz),
            (a.c, Species::Carbon),
            (a.cao, Species::Lime),
        ] {
            if n > 0.0 {
                e += n * l.base_enthalpy_of(s, kelvin)?;
            }
        }
        Ok(e)
    }

    pub(crate) fn gas_j(&self, species: Species, mol: f64, kelvin: f64) -> Result<f64, Error> {
        if mol > 0.0 {
            Ok(mol * self.lead.base_enthalpy_of(species, kelvin)?)
        } else {
            Ok(0.0)
        }
    }
}

// ---------------------------------------------------------------------------
// Amounts
// ---------------------------------------------------------------------------

/// The chemicals of the tin works in a lot, mol.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct TinAmounts {
    pub sn: f64,
    pub sno2: f64,
    pub fe: f64,
    pub feo: f64,
    pub fe2o3: f64,
    pub fes: f64,
    pub feass: f64,
    pub arsenic: f64,
    pub sio2: f64,
    pub c: f64,
    pub cao: f64,
    pub cu: f64,
    pub ag: f64,
}

type Item = (
    &'static str,
    &'static str,
    fn(&TinAmounts) -> f64,
    fn(&mut TinAmounts) -> &mut f64,
);

const ITEMS: [Item; 13] = [
    ("substance.tin", "Sn", |a| a.sn, |a| &mut a.sn),
    ("substance.cassiterite", "SnO2", |a| a.sno2, |a| &mut a.sno2),
    ("substance.iron", "Fe", |a| a.fe, |a| &mut a.fe),
    ("substance.ferrous_oxide", "FeO", |a| a.feo, |a| &mut a.feo),
    ("species.legacy_072", "Fe2O3", |a| a.fe2o3, |a| &mut a.fe2o3),
    ("substance.troilite", "FeS", |a| a.fes, |a| &mut a.fes),
    (
        "substance.arsenopyrite",
        "FeAsS",
        |a| a.feass,
        |a| &mut a.feass,
    ),
    ("substance.arsenic", "As", |a| a.arsenic, |a| &mut a.arsenic),
    ("substance.quartz", "SiO2", |a| a.sio2, |a| &mut a.sio2),
    ("species.legacy_056", "C", |a| a.c, |a| &mut a.c),
    ("species.legacy_024", "CaO", |a| a.cao, |a| &mut a.cao),
    ("substance.copper", "Cu", |a| a.cu, |a| &mut a.cu),
    ("substance.silver", "Ag", |a| a.ag, |a| &mut a.ag),
];

fn phase_formula(species: Species) -> Option<&'static str> {
    match species {
        Species::Quartz => Some("SiO2"),
        Species::Hematite => Some("Fe2O3"),
        Species::Iron => Some("Fe"),
        Species::FerrousOxide => Some("FeO"),
        Species::Carbon => Some("C"),
        Species::Lime => Some("CaO"),
        _ => None,
    }
}

const REFUSED: &str = "a substance the tin works does not take";

impl TinAmounts {
    /// The chemicals of a lot, and the components that take no part (rock and ash of
    /// unreported composition), which pass through. A chemical outside the list is refused.
    pub fn of_lot(lot: &Lot) -> Result<(Self, Vec<Component>), Error> {
        let mut a = Self::default();
        let mut inert = Vec::new();
        for c in &lot.components {
            let (formula, mol) = match c {
                Component::Phase { species, mol } => {
                    (phase_formula(*species).ok_or(Error::Input(REFUSED))?, *mol)
                }
                Component::Chemical { formula, mol, .. } => (formula.as_str(), *mol),
                Component::Unresolved { .. } => {
                    inert.push(c.clone());
                    continue;
                }
                Component::Matrix { .. } => return Err(Error::Input(REFUSED)),
            };
            let Some(item) = ITEMS.iter().find(|(_, f, _, _)| *f == formula) else {
                // [simplification] The other oxides of a coal's ash (alumina, magnesia, the
                // alkalis, ...) take no part in the tin furnace and pass to the slag as they
                // are. A chemical that is not one of them is refused.
                if matches!(c, Component::Chemical { .. })
                    && ASH_COMPONENT_OXIDES.iter().any(|(f, _)| *f == formula)
                {
                    inert.push(c.clone());
                    continue;
                }
                return Err(Error::Input(REFUSED));
            };
            *(item.3)(&mut a) += mol;
        }
        Ok((a, inert))
    }

    pub fn lot(&self, material: &str, origin: &str) -> Lot {
        let components = ITEMS
            .iter()
            .filter(|(_, _, get, _)| get(self) > 0.0)
            .map(|(record, formula, get, _)| Component::Chemical {
                record: (*record).into(),
                formula: (*formula).into(),
                phase: "s".into(),
                mol: get(self),
            })
            .collect();
        Lot::new(material, origin, components)
    }

    pub fn plus(&self, other: &Self) -> Self {
        let mut out = *self;
        for (_, _, get, at) in ITEMS {
            *at(&mut out) += get(other);
        }
        out
    }

    pub fn scaled(&self, factor: f64) -> Self {
        let mut out = *self;
        for (_, _, _, at) in ITEMS {
            *at(&mut out) *= factor;
        }
        out
    }

    /// Tin atoms in whatever form.
    pub fn tin_mol(&self) -> f64 {
        self.sn + self.sno2
    }

    pub fn mass_kg(&self, elements: &ElementTable) -> Result<f64, Error> {
        let mut m = 0.0;
        for (_, formula, get, _) in ITEMS {
            let n = get(self);
            if n > 0.0 {
                m += n * molar_mass(formula, elements)?;
            }
        }
        Ok(m)
    }
}

fn add(map: &mut BTreeMap<String, f64>, element: &str, mol: f64) {
    if mol != 0.0 {
        *map.entry(element.to_owned()).or_insert(0.0) += mol;
    }
}

fn inert_kg(inert: &[Component], elements: &ElementTable) -> Result<f64, Error> {
    let mut kg = 0.0;
    for c in inert {
        kg += match c {
            Component::Unresolved { mass_kg, .. } => *mass_kg,
            other => Lot::new("", "", vec![other.clone()]).mass_kg(elements)?,
        };
    }
    Ok(kg)
}

fn within(kelvin: f64, lo: f64, hi: f64, what: &'static str) -> Result<(), Error> {
    if kelvin.is_finite() && (lo..=hi).contains(&kelvin) {
        Ok(())
    } else {
        Err(Error::Range(what))
    }
}

fn hold(heat_and_cool: f64, hold_s: f64) -> Result<f64, Error> {
    if !(hold_s.is_finite() && hold_s >= 0.0) {
        return Err(Error::Input("hold times must be nonnegative"));
    }
    Ok(heat_and_cool + hold_s)
}

/// An ore sample of the bench as a lot of `mass_kg`.
pub fn ore_lot(
    sample: &str,
    mass_kg: f64,
    values: &TinValues,
    elements: &ElementTable,
) -> Result<Lot, Error> {
    let ore = values
        .ore
        .iter()
        .find(|o| o.id == sample)
        .ok_or(Error::Input("unknown tin ore sample"))?;
    if !(mass_kg.is_finite() && mass_kg > 0.0) {
        return Err(Error::Input("lot mass must be positive"));
    }
    let n = |share: f64, formula: &str| -> Result<f64, Error> {
        Ok(share * mass_kg / molar_mass(formula, elements)?)
    };
    let a = TinAmounts {
        sno2: n(ore.sno2, "SnO2")?,
        fe2o3: n(ore.fe2o3, "Fe2O3")?,
        feass: n(ore.feass, "FeAsS")?,
        sio2: n(1.0 - ore.sno2 - ore.fe2o3 - ore.feass, "SiO2")?,
        ..TinAmounts::default()
    };
    let record = if ore.feass > 0.0 {
        LODE_RECORD
    } else {
        STREAM_RECORD
    };
    Ok(a.lot(record, "tin-bench-stock"))
}

// ---------------------------------------------------------------------------
// Calcination
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TinCalcineSettings {
    pub furnace_k: f64,
    /// Oxygen supplied per oxygen that burns every arsenopyrite grain (0 to 1.5).
    pub air_ratio: f64,
    pub hold_s: f64,
}

impl TinCalcineSettings {
    pub fn seconds(&self) -> Result<f64, Error> {
        hold(CALCINE_HEAT_AND_COOL_S, self.hold_s)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TinCalcineResult {
    pub settings: TinCalcineSettings,
    pub product: TinAmounts,
    pub inert: Vec<Component>,
    /// Arsenic trioxide leaving with the draught.
    pub as2o3_fume_mol: f64,
    pub so2_out_mol: f64,
    pub o2_in_mol: f64,
    pub o2_out_mol: f64,
    /// Share of the arsenic of the charge that left.
    pub arsenic_removed: f64,
    /// Heat to bring the charge and air from 298.15 K to the furnace temperature, J. The heat
    /// of the arsenopyrite roast is not known and not counted.
    pub warming_heat_j: Option<f64>,
    pub atmosphere_exchange_mol: BTreeMap<String, f64>,
    pub unmodelled: Vec<String>,
}

impl TinCalcineResult {
    pub fn product_lot(&self, origin: &str) -> Lot {
        let mut lot = self.product.lot(ROASTED_RECORD, origin);
        lot.components.extend(self.inert.iter().cloned());
        lot
    }
}

/// 2 FeAsS + 5 O2 = Fe2O3 + As2O3 + 2 SO2.
pub fn calcine(
    charge: &Lot,
    settings: &TinCalcineSettings,
    values: &TinValues,
    thermo: &TinThermo,
    elements: &ElementTable,
) -> Result<TinCalcineResult, Error> {
    charge.validate(elements)?;
    settings.seconds()?;
    let v = &values.calcine;
    within(
        settings.furnace_k,
        v.min_k,
        v.max_k,
        "the tin calciner is outside 873 to 1073 K",
    )?;
    if !(settings.air_ratio.is_finite() && (0.0..=v.air_ratio_max).contains(&settings.air_ratio)) {
        return Err(Error::Input("air ratio must be between 0 and 1.5"));
    }
    let (a, inert) = TinAmounts::of_lot(charge)?;
    if a.feass <= 0.0 {
        return Err(Error::Input("nothing for the calciner to drive off"));
    }
    let o2_in = 2.5 * a.feass * settings.air_ratio;
    let burnt = (v.arsenic_to_fume * a.feass).min(o2_in / 2.5);
    let o2_out = o2_in - 2.5 * burnt;
    let mut p = a;
    p.feass -= burnt;
    p.fe2o3 += 0.5 * burnt;
    let mut exchange = BTreeMap::new();
    // 5 O taken per 2 burnt arsenopyrite, 3 of them into the iron oxide.
    add(&mut exchange, "O", 1.5 * burnt);
    add(&mut exchange, "As", -burnt);
    add(&mut exchange, "S", -burnt);
    let n2 = o2_in * N2_PER_O2;
    let t = settings.furnace_k;
    let warming = || -> Result<f64, Error> {
        Ok(
            thermo.enthalpy_j(&a, t)? - thermo.enthalpy_j(&a, REFERENCE_K)?
                + thermo.gas_j(Species::Oxygen, o2_in, t)?
                + thermo.gas_j(Species::Nitrogen, n2, t)?
                - thermo.gas_j(Species::Oxygen, o2_in, REFERENCE_K)?
                - thermo.gas_j(Species::Nitrogen, n2, REFERENCE_K)?,
        )
    };
    Ok(TinCalcineResult {
        settings: *settings,
        product: p,
        inert,
        as2o3_fume_mol: 0.5 * burnt,
        so2_out_mol: burnt,
        o2_in_mol: o2_in,
        o2_out_mol: o2_out,
        arsenic_removed: burnt / a.feass,
        warming_heat_j: warming().ok(),
        atmosphere_exchange_mol: exchange,
        unmodelled: vec![
            "the heat of the arsenopyrite roast (no printed formation enthalpy)".into(),
            "arsenates left in the roasted ore".into(),
            "dust carried off by the draught".into(),
            "the rate of calcining and the furnace's fuel".into(),
        ],
    })
}

// ---------------------------------------------------------------------------
// Smelting
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TinSmeltSettings {
    pub furnace_k: f64,
    pub hold_s: f64,
}

impl TinSmeltSettings {
    pub fn seconds(&self) -> Result<f64, Error> {
        hold(SMELT_HEAT_AND_COOL_S, self.hold_s)
    }
}

/// A smelting of ore (with returned dross) or of rich slag.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TinSmeltResult {
    pub settings: TinSmeltSettings,
    pub metal: TinAmounts,
    pub slag: TinAmounts,
    /// Rock and ash, as they are, in the slag.
    pub slag_extra: Vec<Component>,
    pub co_out_mol: f64,
    /// Share of the charge's tin in the metal.
    pub recovery: f64,
    /// Tin mass fraction of the slag and of the metal.
    pub slag_tin_fraction: f64,
    pub metal_tin_fraction: f64,
    pub carbon_short: bool,
    /// Heat from the charge at 298.15 K to the products at the furnace temperature, J. The
    /// volatile matter, the ash and the arsenic species are not counted. None above the
    /// printed rows.
    pub heat_j: Option<f64>,
    pub atmosphere_exchange_mol: BTreeMap<String, f64>,
    pub unmodelled: Vec<String>,
}

impl TinSmeltResult {
    pub fn metal_lot(&self, origin: &str) -> Lot {
        self.metal.lot(CRUDE_RECORD, origin)
    }
    pub fn slag_lot(&self, origin: &str) -> Lot {
        let mut lot = self.slag.lot(SLAG_RECORD, origin);
        lot.components.extend(self.slag_extra.iter().cloned());
        lot
    }
}

fn smelt_unmodelled() -> Vec<String> {
    vec![
        "tin silicates (the tin of the slag is counted as oxide)".into(),
        "tin fume and dust".into(),
        "the Sn-Fe compounds of hardhead".into(),
        "fluxing and the fluidity of the slag".into(),
        "the rate of reduction and the furnace's own fuel".into(),
    ]
}

/// Everything a finished furnace step reports.
#[allow(clippy::too_many_arguments)]
fn finish(
    settings: &TinSmeltSettings,
    charge: &TinAmounts,
    metal: TinAmounts,
    slag: TinAmounts,
    slag_extra: Vec<Component>,
    co: f64,
    volatiles: &BTreeMap<String, f64>,
    carbon_short: bool,
    thermo: &TinThermo,
    elements: &ElementTable,
) -> Result<TinSmeltResult, Error> {
    let mut exchange = BTreeMap::new();
    add(&mut exchange, "C", -co);
    add(&mut exchange, "O", -co);
    for (el, n) in volatiles {
        add(&mut exchange, el, -n);
    }
    let t = settings.furnace_k;
    let heat = || -> Result<f64, Error> {
        Ok(thermo.enthalpy_j(&metal, t)?
            + thermo.enthalpy_j(&slag, t)?
            + thermo.gas_j(Species::CarbonMonoxide, co, t)?
            - thermo.enthalpy_j(charge, REFERENCE_K)?)
    };
    let m_sn = molar_mass("Sn", elements)?;
    let slag_kg = slag.mass_kg(elements)? + inert_kg(&slag_extra, elements)?;
    let metal_kg = metal.mass_kg(elements)?;
    let total_tin = charge.tin_mol();
    Ok(TinSmeltResult {
        settings: *settings,
        co_out_mol: co,
        recovery: if total_tin > 0.0 {
            metal.sn / total_tin
        } else {
            0.0
        },
        slag_tin_fraction: if slag_kg > 0.0 {
            slag.sno2 * m_sn / slag_kg
        } else {
            0.0
        },
        metal_tin_fraction: if metal_kg > 0.0 {
            metal.sn * m_sn / metal_kg
        } else {
            0.0
        },
        carbon_short,
        heat_j: heat().ok(),
        atmosphere_exchange_mol: exchange,
        unmodelled: smelt_unmodelled(),
        metal,
        slag,
        slag_extra,
    })
}

/// The reverberatory smelting of ore (calcined or not) or returned dross with a reducing
/// fuel: Fe2O3 + C = 2 FeO + CO, then SnO2 + 2 C = Sn + 2 CO; arsenopyrite left in the ore
/// gives its arsenic to the metal and iron sulfide to the slag.
pub fn smelt(
    charge: &Lot,
    fuel: &Lot,
    settings: &TinSmeltSettings,
    values: &TinValues,
    thermo: &TinThermo,
    elements: &ElementTable,
) -> Result<TinSmeltResult, Error> {
    charge.validate(elements)?;
    settings.seconds()?;
    let v = &values.smelt;
    within(
        settings.furnace_k,
        v.min_k,
        v.max_k,
        "the tin furnace is outside 1423 to 1673 K",
    )?;
    let (a, mut extra) = TinAmounts::of_lot(charge)?;
    if a.cu > 0.0 || a.ag > 0.0 {
        return Err(Error::Input(REFUSED));
    }
    if a.tin_mol() <= 0.0 {
        return Err(Error::Input("the charge holds no tin"));
    }
    let fuel = reducing_fuel(fuel, elements)?;
    // [simplification] The coal's ash, resolved or not (a dug seam reports its ash analysis),
    // takes no part in the tin furnace; it passes to the slag as the zinc works' does.
    extra.extend(fuel.solids.iter().cloned());
    let mut carbon = a.c + fuel.carbon_mol;
    let available = carbon;
    // The iron oxide gives up oxygen first.
    let to_feo = a.fe2o3.min(carbon);
    carbon -= to_feo;
    let m_sn = molar_mass("Sn", elements)?;
    let m_sno2 = molar_mass("SnO2", elements)?;
    let m_fe = molar_mass("Fe", elements)?;
    let fes = a.fes + a.feass;
    let feo_all = a.feo + 2.0 * to_feo;
    // What can hold tin in the slag.
    let gangue_kg = feo_all * molar_mass("FeO", elements)?
        + fes * molar_mass("FeS", elements)?
        + a.sio2 * molar_mass("SiO2", elements)?
        + a.cao * molar_mass("CaO", elements)?
        + inert_kg(&extra, elements)?;
    let cap = v.slag_tin_max * gangue_kg / (m_sn - v.slag_tin_max * m_sno2);
    let kept = (v.tin_to_slag * a.tin_mol()).min(cap).min(a.sno2);
    let wanted = a.sno2 - kept;
    let reduced = wanted.min(carbon / 2.0);
    carbon -= 2.0 * reduced;
    // The iron the practice metal holds.
    let metal_tin = a.sn + reduced;
    let practice_fe =
        (v.crude_iron / (1.0 - v.crude_iron) * metal_tin * m_sn / m_fe - a.fe).max(0.0);
    let fe_practice = practice_fe.min(feo_all).min(carbon);
    carbon -= fe_practice;
    // Too much coal: the surplus reduces more iron into the metal.
    let demand = a.fe2o3 + 2.0 * wanted;
    let surplus = (available - v.carbon_ratio_free * demand).max(0.0);
    let fe_extra = surplus.min(carbon).min(feo_all - fe_practice);
    carbon -= fe_extra;

    let metal = TinAmounts {
        sn: metal_tin,
        fe: a.fe + fe_practice + fe_extra,
        arsenic: a.arsenic + a.feass,
        ..TinAmounts::default()
    };
    let slag = TinAmounts {
        sno2: a.sno2 - reduced,
        feo: feo_all - fe_practice - fe_extra,
        fe2o3: a.fe2o3 - to_feo,
        fes,
        sio2: a.sio2,
        cao: a.cao,
        c: carbon,
        ..TinAmounts::default()
    };
    let co = to_feo + 2.0 * reduced + fe_practice + fe_extra;
    let mut fed = a;
    fed.c = available;
    finish(
        settings,
        &fed,
        metal,
        slag,
        extra,
        co,
        &fuel.volatiles_mol,
        reduced < wanted,
        thermo,
        elements,
    )
}

/// The rich slag smelted again with scrap iron, lime and coal:
/// SnO2 + 2 Fe = Sn + 2 FeO and SnO2 + 2 C = Sn + 2 CO, the rough tin taking some iron.
#[allow(clippy::too_many_arguments)]
pub fn smelt_slag(
    slag: &Lot,
    scrap: &Lot,
    lime: Option<&Lot>,
    fuel: &Lot,
    settings: &TinSmeltSettings,
    values: &TinValues,
    thermo: &TinThermo,
    elements: &ElementTable,
) -> Result<TinSmeltResult, Error> {
    slag.validate(elements)?;
    scrap.validate(elements)?;
    settings.seconds()?;
    let v = &values.slag;
    within(
        settings.furnace_k,
        v.min_k,
        v.max_k,
        "the slag furnace is outside 1423 to 1673 K",
    )?;
    let (s, mut extra) = TinAmounts::of_lot(slag)?;
    if s.sno2 <= 0.0 {
        return Err(Error::Input("the slag holds no tin"));
    }
    let (iron, iron_inert) = TinAmounts::of_lot(scrap)?;
    if !iron_inert.is_empty()
        || iron
            != (TinAmounts {
                fe: iron.fe,
                ..TinAmounts::default()
            })
    {
        return Err(Error::Input("the scrap must be iron"));
    }
    let mut a = s.plus(&iron);
    if let Some(lime) = lime {
        lime.validate(elements)?;
        let (l, inert) = TinAmounts::of_lot(lime)?;
        if l != (TinAmounts {
            cao: l.cao,
            ..TinAmounts::default()
        }) {
            return Err(Error::Input("the flux must be burnt lime"));
        }
        extra.extend(inert);
        a = a.plus(&l);
    }
    if a.cu > 0.0 || a.ag > 0.0 {
        return Err(Error::Input(REFUSED));
    }
    let fuel = reducing_fuel(fuel, elements)?;
    // [simplification] The coal's ash, resolved or not (a dug seam reports its ash analysis),
    // takes no part in the tin furnace; it passes to the slag as the zinc works' does.
    extra.extend(fuel.solids.iter().cloned());
    let m_sn = molar_mass("Sn", elements)?;
    let m_fe = molar_mass("Fe", elements)?;
    let mut carbon = a.c + fuel.carbon_mol;
    let available = carbon;
    let to_feo = a.fe2o3.min(carbon);
    carbon -= to_feo;
    let target = v.recovered * a.sno2;
    let iron_per_tin = v.rough_iron / (1.0 - v.rough_iron) * m_sn / m_fe;
    // The metal keeps its share of the scrap; the rest of the scrap reduces tin.
    let spare = (a.fe - iron_per_tin * (a.sn + target)).max(0.0);
    let by_iron = target.min(spare / 2.0);
    let by_carbon = (target - by_iron).min(carbon / 2.0);
    carbon -= 2.0 * by_carbon;
    let reduced = by_iron + by_carbon;
    let mut fe_metal = a.fe - 2.0 * by_iron;
    let feo = a.feo + 2.0 * to_feo + 2.0 * by_iron;
    // Short of scrap, carbon brings the iron of the rough metal out of the slag.
    let fe_from_slag = (iron_per_tin * (a.sn + reduced) - fe_metal)
        .max(0.0)
        .min(carbon)
        .min(feo);
    carbon -= fe_from_slag;
    fe_metal += fe_from_slag;

    let metal = TinAmounts {
        sn: a.sn + reduced,
        fe: fe_metal,
        arsenic: a.arsenic + a.feass,
        ..TinAmounts::default()
    };
    let left = TinAmounts {
        sno2: a.sno2 - reduced,
        feo: feo - fe_from_slag,
        fe2o3: a.fe2o3 - to_feo,
        fes: a.fes + a.feass,
        sio2: a.sio2,
        cao: a.cao,
        c: carbon,
        ..TinAmounts::default()
    };
    let co = to_feo + 2.0 * by_carbon + fe_from_slag;
    let mut fed = a;
    fed.c = available;
    finish(
        settings,
        &fed,
        metal,
        left,
        extra,
        co,
        &fuel.volatiles_mol,
        reduced < target,
        thermo,
        elements,
    )
}

// ---------------------------------------------------------------------------
// Liquation and poling
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TinRefineSettings {
    pub bath_k: f64,
    pub hold_s: f64,
}

impl TinRefineSettings {
    pub fn seconds(&self) -> Result<f64, Error> {
        hold(REFINE_HEAT_AND_COOL_S, self.hold_s)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TinRefineResult {
    pub settings: TinRefineSettings,
    pub refined: TinAmounts,
    pub dross: TinAmounts,
    pub inert: Vec<Component>,
    /// Share of the charge's tin in the refined metal.
    pub recovery: f64,
    /// Iron and arsenic mass fractions of the refined tin.
    pub iron_fraction: f64,
    pub arsenic_fraction: f64,
    pub heat_j: Option<f64>,
    pub atmosphere_exchange_mol: BTreeMap<String, f64>,
    pub unmodelled: Vec<String>,
}

impl TinRefineResult {
    pub fn refined_lot(&self, origin: &str) -> Lot {
        self.refined.lot(REFINED_RECORD, origin)
    }
    pub fn dross_lot(&self, origin: &str) -> Lot {
        let mut lot = self.dross.lot(DROSS_RECORD, origin);
        lot.components.extend(self.inert.iter().cloned());
        lot
    }
}

/// The tin runs off the liquation hearth and is boiled with green wood: the iron above what
/// refined tin keeps stays in the dross with tin, and arsenic goes with it in proportion
/// [simplification].
pub fn refine(
    charge: &Lot,
    settings: &TinRefineSettings,
    values: &TinValues,
    thermo: &TinThermo,
    elements: &ElementTable,
) -> Result<TinRefineResult, Error> {
    charge.validate(elements)?;
    settings.seconds()?;
    let v = &values.refine;
    within(
        settings.bath_k,
        v.min_k,
        v.max_k,
        "liquation is outside 510 to 700 K",
    )?;
    let (a, inert) = TinAmounts::of_lot(charge)?;
    let metal_only = TinAmounts {
        sn: a.sn,
        fe: a.fe,
        arsenic: a.arsenic,
        ..TinAmounts::default()
    };
    if a != metal_only || a.sn <= 0.0 {
        return Err(Error::Input("liquation takes crude tin"));
    }
    let m_sn = molar_mass("Sn", elements)?;
    let m_fe = molar_mass("Fe", elements)?;
    let k = v.refined_iron / (1.0 - v.refined_iron);
    let ratio = v.dross_tin_per_iron;
    // Iron removed (kg) so that what is left is `refined_iron` of the refined tin.
    let removed_kg = ((a.fe * m_fe - k * a.sn * m_sn) / (1.0 - k * ratio)).clamp(0.0, a.fe * m_fe);
    let fe_removed = removed_kg / m_fe;
    let sn_removed = (ratio * removed_kg / m_sn).min(a.sn);
    let as_removed = if a.fe > 0.0 {
        a.arsenic * fe_removed / a.fe
    } else {
        0.0
    };
    let oxidised = v.dross_oxidised * sn_removed;
    let refined = TinAmounts {
        sn: a.sn - sn_removed,
        fe: a.fe - fe_removed,
        arsenic: a.arsenic - as_removed,
        ..TinAmounts::default()
    };
    let dross = TinAmounts {
        sn: sn_removed - oxidised,
        sno2: oxidised,
        fe: fe_removed,
        arsenic: as_removed,
        ..TinAmounts::default()
    };
    let mut exchange = BTreeMap::new();
    add(&mut exchange, "O", 2.0 * oxidised);
    let t = settings.bath_k;
    let heat = || -> Result<f64, Error> {
        Ok(
            thermo.enthalpy_j(&refined, t)? + thermo.enthalpy_j(&dross, t)?
                - thermo.enthalpy_j(&a, REFERENCE_K)?
                - thermo.gas_j(Species::Oxygen, oxidised, REFERENCE_K)?,
        )
    };
    let kg = refined.mass_kg(elements)?;
    Ok(TinRefineResult {
        settings: *settings,
        recovery: refined.sn / a.sn,
        iron_fraction: if kg > 0.0 {
            refined.fe * m_fe / kg
        } else {
            0.0
        },
        arsenic_fraction: if kg > 0.0 {
            refined.arsenic * molar_mass("As", elements)? / kg
        } else {
            0.0
        },
        heat_j: heat().ok(),
        atmosphere_exchange_mol: exchange,
        unmodelled: vec![
            "the composition of the iron-tin compounds".into(),
            "copper, lead and other metals".into(),
            "the green wood of the boiling".into(),
        ],
        refined,
        dross,
        inert,
    })
}

// ---------------------------------------------------------------------------
// Bronze
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BronzeSettings {
    pub melt_k: f64,
    pub hold_s: f64,
}

impl BronzeSettings {
    pub fn seconds(&self) -> Result<f64, Error> {
        hold(CAST_HEAT_AND_COOL_S, self.hold_s)
    }
}

/// The name an alloy of copper and tin goes by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BronzeClass {
    Gunmetal,
    BellMetal,
    Speculum,
    Other,
}

impl BronzeClass {
    pub const fn key(self) -> &'static str {
        match self {
            Self::Gunmetal => "bronze.gunmetal",
            Self::BellMetal => "bronze.bell_metal",
            Self::Speculum => "bronze.speculum",
            Self::Other => "bronze.other",
        }
    }

    pub fn of(tin_fraction: f64, v: &BronzeValues) -> Self {
        let inside = |r: [f64; 2]| (r[0]..=r[1]).contains(&tin_fraction);
        if inside(v.gunmetal) {
            Self::Gunmetal
        } else if inside(v.bell_metal) {
            Self::BellMetal
        } else if inside(v.speculum) {
            Self::Speculum
        } else {
            Self::Other
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BronzeResult {
    pub settings: BronzeSettings,
    pub bronze: TinAmounts,
    /// The tin burnt on the pot.
    pub skimmings: TinAmounts,
    pub inert: Vec<Component>,
    pub tin_fraction: f64,
    pub class: BronzeClass,
    pub heat_j: Option<f64>,
    pub atmosphere_exchange_mol: BTreeMap<String, f64>,
    pub unmodelled: Vec<String>,
}

impl BronzeResult {
    pub fn bronze_lot(&self, origin: &str) -> Lot {
        self.bronze.lot(BRONZE_RECORD, origin)
    }
    pub fn skimmings_lot(&self, origin: &str) -> Lot {
        let mut lot = self.skimmings.lot(DROSS_RECORD, origin);
        lot.components.extend(self.inert.iter().cloned());
        lot
    }
}

/// Copper melted and tin stirred into it.
pub fn bronze(
    copper: &Lot,
    tin: &Lot,
    settings: &BronzeSettings,
    values: &TinValues,
    thermo: &TinThermo,
    elements: &ElementTable,
) -> Result<BronzeResult, Error> {
    copper.validate(elements)?;
    tin.validate(elements)?;
    settings.seconds()?;
    let v = &values.bronze;
    within(
        settings.melt_k,
        v.min_k,
        v.max_k,
        "bronze is melted between 1357.8 and 1500 K",
    )?;
    let (c, mut inert) = TinAmounts::of_lot(copper)?;
    let (t, tin_inert) = TinAmounts::of_lot(tin)?;
    inert.extend(tin_inert);
    let a = c.plus(&t);
    let metals = TinAmounts {
        sn: a.sn,
        cu: a.cu,
        ag: a.ag,
        fe: a.fe,
        arsenic: a.arsenic,
        ..TinAmounts::default()
    };
    if a != metals || c.cu <= 0.0 || t.sn <= 0.0 {
        return Err(Error::Input("bronze takes copper metal and tin metal"));
    }
    let burnt = v.tin_burn * a.sn;
    let mut alloy = a;
    alloy.sn -= burnt;
    let kg = alloy.mass_kg(elements)?;
    let tin_fraction = alloy.sn * molar_mass("Sn", elements)? / kg;
    if tin_fraction > v.tin_max {
        return Err(Error::Range("more tin than 35 % is outside the model"));
    }
    let skimmings = TinAmounts {
        sno2: burnt,
        ..TinAmounts::default()
    };
    let mut exchange = BTreeMap::new();
    add(&mut exchange, "O", 2.0 * burnt);
    let k = settings.melt_k;
    let heat = || -> Result<f64, Error> {
        Ok(
            thermo.enthalpy_j(&alloy, k)? + thermo.enthalpy_j(&skimmings, k)?
                - thermo.enthalpy_j(&a, REFERENCE_K)?
                - thermo.gas_j(Species::Oxygen, burnt, REFERENCE_K)?,
        )
    };
    Ok(BronzeResult {
        settings: *settings,
        tin_fraction,
        class: BronzeClass::of(tin_fraction, v),
        heat_j: heat().ok(),
        atmosphere_exchange_mol: exchange,
        unmodelled: vec![
            "the heat of mixing and the phases of the casting".into(),
            "strength, hardness and sound".into(),
            "copper oxide taken up by the melt".into(),
        ],
        bronze: alloy,
        skimmings,
        inert,
    })
}

// ---------------------------------------------------------------------------
// Tinplate
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TinplateSettings {
    pub bath_k: f64,
    /// Time of the dipping, s.
    pub hold_s: f64,
}

impl TinplateSettings {
    pub fn seconds(&self) -> Result<f64, Error> {
        hold(PICKLE_S, self.hold_s)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TinplateResult {
    pub settings: TinplateSettings,
    pub plate: TinAmounts,
    /// What stays in the tin pot.
    pub pot: TinAmounts,
    pub inert: Vec<Component>,
    /// Spent pickle: iron(II) sulfate, left-over acid and water, mol.
    pub feso4_mol: f64,
    pub acid_left_mol: f64,
    pub water_mol: f64,
    pub h2_out_mol: f64,
    /// Share of the plate surface that took the tin (short of acid or tin, less than 1).
    pub coverage: f64,
    /// Area of one face, m2.
    pub area_m2: f64,
    pub tin_fraction: f64,
    /// Heat to bring the plate and its tin to the bath temperature, J.
    pub warming_heat_j: Option<f64>,
    pub atmosphere_exchange_mol: BTreeMap<String, f64>,
    pub unmodelled: Vec<String>,
}

impl TinplateResult {
    pub fn tinplate_lot(&self, origin: &str) -> Lot {
        self.plate.lot(TINPLATE_RECORD, origin)
    }
    pub fn pot_lot(&self, origin: &str) -> Lot {
        let mut lot = self.pot.lot(REFINED_RECORD, origin);
        lot.components.extend(self.inert.iter().cloned());
        lot
    }
    pub fn liquor_lot(&self, origin: &str) -> Lot {
        let parts = [
            ("substance.ferrous_sulfate", "FeSO4", "aq", self.feso4_mol),
            ("species.legacy_047", "H2SO4", "l", self.acid_left_mol),
            ("species.legacy_001", "H2O", "l", self.water_mol),
        ];
        let components = parts
            .into_iter()
            .filter(|(_, _, _, n)| *n > 0.0)
            .map(|(record, formula, phase, mol)| Component::Chemical {
                record: record.into(),
                formula: formula.into(),
                phase: phase.into(),
                mol,
            })
            .collect();
        Lot::new(PICKLE_RECORD, origin, components)
    }
}

/// Sulfuric acid and water of a pickle lot, mol.
fn pickle_acid(lot: &Lot) -> Result<(f64, f64), Error> {
    let (mut acid, mut water) = (0.0, 0.0);
    for c in &lot.components {
        match c {
            Component::Chemical { formula, mol, .. } if formula == "H2SO4" => acid += mol,
            Component::Chemical { formula, mol, .. } if formula == "H2O" => water += mol,
            _ => return Err(Error::Input("the pickle is sulfuric acid and water")),
        }
    }
    Ok((acid, water))
}

/// Black plate pickled in sulfuric acid (Fe + H2SO4 = FeSO4 + H2), greased and dipped in
/// molten tin.
#[allow(clippy::too_many_arguments)]
pub fn tinplate(
    plate: &Lot,
    pickle: &Lot,
    tin: &Lot,
    settings: &TinplateSettings,
    values: &TinValues,
    thermo: &TinThermo,
    elements: &ElementTable,
) -> Result<TinplateResult, Error> {
    plate.validate(elements)?;
    pickle.validate(elements)?;
    tin.validate(elements)?;
    settings.seconds()?;
    let v = &values.tinplate;
    within(
        settings.bath_k,
        v.min_k,
        v.max_k,
        "the tin pot is outside 513 to 603 K",
    )?;
    let (p, plate_inert) = TinAmounts::of_lot(plate)?;
    if !plate_inert.is_empty()
        || p != (TinAmounts {
            fe: p.fe,
            ..TinAmounts::default()
        })
        || p.fe <= 0.0
    {
        return Err(Error::Input("the plate must be iron"));
    }
    let (t, inert) = TinAmounts::of_lot(tin)?;
    let metal_only = TinAmounts {
        sn: t.sn,
        fe: t.fe,
        arsenic: t.arsenic,
        ..TinAmounts::default()
    };
    if t != metal_only || t.sn <= 0.0 {
        return Err(Error::Input("the pot takes tin metal"));
    }
    let (acid, water) = pickle_acid(pickle)?;
    let m_fe = molar_mass("Fe", elements)?;
    let area = p.fe * m_fe * v.plate_m2_per_kg;
    let wanted = v.pickle_loss * p.fe;
    let dissolved = wanted.min(acid);
    let pickled = if wanted > 0.0 {
        dissolved / wanted
    } else {
        1.0
    };
    let need_sn = 2.0 * area * v.tin_kg_per_m2_face / molar_mass("Sn", elements)?;
    let coverage = pickled.min(t.sn / need_sn).min(1.0);
    let used = t.scaled(coverage * need_sn / t.sn);
    let mut product = used;
    product.fe += p.fe - dissolved;
    let pot = TinAmounts {
        sn: t.sn - used.sn,
        fe: t.fe - used.fe,
        arsenic: t.arsenic - used.arsenic,
        ..TinAmounts::default()
    };
    let mut exchange = BTreeMap::new();
    add(&mut exchange, "H", -2.0 * dissolved);
    let k = settings.bath_k;
    let warming = || -> Result<f64, Error> {
        let before = TinAmounts {
            fe: p.fe - dissolved,
            ..TinAmounts::default()
        }
        .plus(&used);
        Ok(thermo.enthalpy_j(&before, k)? - thermo.enthalpy_j(&before, REFERENCE_K)?)
    };
    let kg = product.mass_kg(elements)?;
    Ok(TinplateResult {
        settings: *settings,
        feso4_mol: dissolved,
        acid_left_mol: acid - dissolved,
        water_mol: water,
        h2_out_mol: dissolved,
        coverage,
        area_m2: area,
        tin_fraction: used.sn * molar_mass("Sn", elements)? / kg,
        warming_heat_j: warming().ok(),
        atmosphere_exchange_mol: exchange,
        unmodelled: vec![
            "the mill scale as oxide (the pickle takes metal)".into(),
            "the iron-tin layer and the thickness of the coat".into(),
            "tallow and the dross of the pot".into(),
        ],
        plate: product,
        pot,
        inert,
    })
}

// ---------------------------------------------------------------------------
// Assay
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TinAssay {
    /// Tin dioxide weighed after ignition.
    pub sno2_mol: f64,
    pub sno2_kg: f64,
    pub sample_kg: f64,
    pub sample_elements_mol: BTreeMap<String, f64>,
}

/// The sample is fused, dissolved, its tin brought down as the hydrous oxide, ignited and
/// weighed as SnO2 [simplification: complete].
pub fn assay_tin(sample: &Lot, elements: &ElementTable) -> Result<TinAssay, Error> {
    sample.validate(elements)?;
    let sample_elements_mol = sample.element_mol(elements)?;
    let sample_kg = sample.mass_kg(elements)?;
    if !(sample_kg.is_finite() && sample_kg > 0.0) {
        return Err(Error::Input("an empty sample cannot be assayed"));
    }
    let tin = sample_elements_mol.get("Sn").copied().unwrap_or(0.0);
    Ok(TinAssay {
        sno2_mol: tin,
        sno2_kg: tin * molar_mass("SnO2", elements)?,
        sample_kg,
        sample_elements_mol,
    })
}

/// The tin mass fraction of a sample from the SnO2 weighed (the player's calculation).
pub fn tin_fraction(sno2_kg: f64, sample_kg: f64, elements: &ElementTable) -> Result<f64, Error> {
    if !(sno2_kg.is_finite() && sno2_kg >= 0.0 && sample_kg.is_finite() && sample_kg > 0.0) {
        return Err(Error::Input("masses must be positive"));
    }
    Ok(sno2_kg / molar_mass("SnO2", elements)? * molar_mass("Sn", elements)? / sample_kg)
}
