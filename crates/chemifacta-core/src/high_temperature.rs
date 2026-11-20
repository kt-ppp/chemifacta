//! Source-bounded temperature functions, independent of the M2 local models.
//!
//! Shomate coefficients retain NIST units (t = T/1000, H in kJ/mol).
//! `raw` reproduces the source function; `state` anchors H and S to the unchanged
//! M2 reference data. A standard-state H coordinate is not formation H at T:
//! elemental reference sensible heats cancel only in a balanced reaction.

use std::collections::BTreeMap;

use serde::Deserialize;
use thiserror::Error;

use crate::{
    element::ElementTable,
    provenance::{Classification, NumericDatum, Range, Validity},
    reaction::{Reaction, ReactionError},
    species::{Phase, Species},
    thermo::{
        GAS_CONSTANT_J_PER_MOL_K, REFERENCE_TEMPERATURE_K, STANDARD_PRESSURE_PA, ThermoDatabase,
        ThermoEntry, ThermoError,
    },
    units::{Pressure, Temperature},
};

#[derive(Debug, Error)]
pub enum HighTemperatureError {
    #[error("invalid high-temperature TOML: {0}")]
    Toml(#[from] toml::de::Error),
    #[error("invalid high-temperature data or input: {0}")]
    Invalid(String),
    #[error(transparent)]
    Thermo(#[from] ThermoError),
    #[error(transparent)]
    Reaction(#[from] ReactionError),
    #[error("no temperature profile for {species:?} at {temperature_k} K")]
    OutsideRange {
        species: Species,
        temperature_k: f64,
    },
    #[error("no high-temperature entry for {0:?}")]
    MissingSpecies(Species),
    #[error("nonfinite or unrepresentable result: {0}")]
    NumericRange(&'static str),
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShomateSegment {
    pub min_k: f64,
    pub max_k: f64,
    /// A, B, C, D, E, F, G, H, as published by NIST.
    pub coefficients: [f64; 8],
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RawThermalState {
    pub cp_j_per_mol_k: f64,
    pub h_increment_j_per_mol: f64,
    pub s_j_per_mol_k: f64,
}

impl ShomateSegment {
    pub fn evaluate(
        &self,
        temperature: Temperature,
    ) -> Result<RawThermalState, HighTemperatureError> {
        self.validate()?;
        let t = temperature.0;
        if !t.is_finite() || t < self.min_k || t > self.max_k {
            return Err(HighTemperatureError::Invalid(format!(
                "Shomate temperature {t} K outside [{}, {}]",
                self.min_k, self.max_k
            )));
        }
        let [a, b, c, d, e, f, g, h] = self.coefficients;
        let t = t / 1000.0;
        Ok(RawThermalState {
            cp_j_per_mol_k: finite(
                a + b * t + c * t * t + d * t * t * t + e / (t * t),
                "Shomate Cp",
            )?,
            h_increment_j_per_mol: finite(
                1000.0
                    * (a * t + b * t * t / 2.0 + c * t * t * t / 3.0 + d * t * t * t * t / 4.0
                        - e / t
                        + f
                        - h),
                "Shomate H",
            )?,
            s_j_per_mol_k: finite(
                a * t.ln() + b * t + c * t * t / 2.0 + d * t * t * t / 3.0 - e / (2.0 * t * t) + g,
                "Shomate S",
            )?,
        })
    }

    fn validate(&self) -> Result<(), HighTemperatureError> {
        if !self.min_k.is_finite()
            || !self.max_k.is_finite()
            || self.min_k <= 0.0
            || self.max_k <= self.min_k
            || self.coefficients.iter().any(|v| !v.is_finite())
        {
            return Err(HighTemperatureError::Invalid(
                "Shomate range/coefficients".into(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ThermalTablePoint {
    pub temperature_k: f64,
    pub cp_j_per_mol_k: f64,
    pub h_increment_j_per_mol: f64,
    pub s_j_per_mol_k: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TemperatureEntry {
    pub reference: ThermoEntry,
    pub source: String,
    pub notes: String,
    pub shomate: Vec<ShomateSegment>,
    pub table: Vec<ThermalTablePoint>,
    pub source_s_ref: Option<f64>,
    /// Explicitly authorized estimate; never an implicit fallback for missing data.
    pub constant_cp_range: Option<Range>,
}

impl TemperatureEntry {
    /// Native source values (or explicitly configured constant-Cp estimate);
    /// no compatibility offsets and no implicit extrapolation.
    /// At shared Shomate boundaries the lower interval is selected.
    pub fn raw(&self, temperature: Temperature) -> Result<RawThermalState, HighTemperatureError> {
        for segment in &self.shomate {
            if temperature.0 >= segment.min_k && temperature.0 <= segment.max_k {
                return segment.evaluate(temperature);
            }
        }
        for pair in self.table.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            if temperature.0 >= a.temperature_k && temperature.0 <= b.temperature_k {
                let w = (temperature.0 - a.temperature_k) / (b.temperature_k - a.temperature_k);
                let lerp = |x: f64, y: f64| finite(x + w * (y - x), "table interpolation");
                return Ok(RawThermalState {
                    cp_j_per_mol_k: lerp(a.cp_j_per_mol_k, b.cp_j_per_mol_k)?,
                    h_increment_j_per_mol: lerp(a.h_increment_j_per_mol, b.h_increment_j_per_mol)?,
                    s_j_per_mol_k: lerp(a.s_j_per_mol_k, b.s_j_per_mol_k)?,
                });
            }
        }
        if self
            .constant_cp_range
            .is_some_and(|r| r.contains(temperature.0))
        {
            let cp = self
                .reference
                .heat_capacity
                .as_ref()
                .ok_or_else(|| {
                    HighTemperatureError::Invalid("constant Cp estimate needs reference Cp".into())
                })?
                .value;
            let s = self
                .reference
                .entropy
                .as_ref()
                .ok_or_else(|| {
                    HighTemperatureError::Invalid(
                        "constant Cp estimate needs reference entropy".into(),
                    )
                })?
                .value;
            return Ok(RawThermalState {
                cp_j_per_mol_k: cp,
                h_increment_j_per_mol: finite(
                    cp * (temperature.0 - REFERENCE_TEMPERATURE_K),
                    "estimated H",
                )?,
                s_j_per_mol_k: finite(
                    s + cp * (temperature.0 / REFERENCE_TEMPERATURE_K).ln(),
                    "estimated S",
                )?,
            });
        }
        Err(HighTemperatureError::OutsideRange {
            species: self.reference.species.clone(),
            temperature_k: temperature.0,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ThermalState {
    pub temperature: Temperature,
    /// Hf(298.15) + sensible H(T)-H(298.15), J/mol.
    pub h_j_per_mol: f64,
    pub h_increment_j_per_mol: f64,
    pub s_j_per_mol_k: f64,
    pub cp_j_per_mol_k: Option<f64>,
    pub classification: Classification,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HighTemperatureReaction {
    pub temperature: Temperature,
    pub delta_h_j_per_mol: f64,
    pub delta_s_j_per_mol_k: f64,
    pub delta_g_j_per_mol: f64,
    /// Always computed in log space, even if K cannot be represented by f64.
    pub ln_k: f64,
    pub classification: Classification,
    pub warnings: Vec<String>,
}

impl HighTemperatureReaction {
    pub fn k(&self) -> Result<f64, HighTemperatureError> {
        positive(self.ln_k.exp(), "K overflow/underflow")
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct HighTemperatureDatabase {
    pub source: String,
    pub accessed: String,
    pub license_note: String,
    entries: BTreeMap<Species, TemperatureEntry>,
    ids: BTreeMap<String, Species>,
}

#[derive(Clone, Copy)]
pub struct FastEnthalpy<'a> {
    entry: &'a TemperatureEntry,
    h_ref: f64,
    origin_h: f64,
}

impl<'a> FastEnthalpy<'a> {
    pub fn at(&self, temperature: Temperature) -> Result<f64, HighTemperatureError> {
        positive(temperature.0, "temperature")?;
        if temperature.0 == REFERENCE_TEMPERATURE_K {
            return Ok(self.h_ref);
        }
        let h_increment = self.entry.raw(temperature)?.h_increment_j_per_mol - self.origin_h;
        finite(self.h_ref + h_increment, "anchored H")
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Document {
    schema_version: u32,
    source: String,
    accessed: String,
    license_note: String,
    species: Vec<Row>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Row {
    id: String,
    name: String,
    formula: String,
    phase: String,
    h_ref: f64,
    s_ref: f64,
    cp_ref: Option<f64>,
    source_s_ref: Option<f64>,
    constant_cp_range: Option<Range>,
    source: String,
    notes: String,
    /// Optional; absent means an evaluated source datum (M12a rows).
    #[serde(default)]
    classification: Option<Classification>,
    #[serde(default)]
    shomate: Vec<ShomateSegment>,
    #[serde(default)]
    table: Vec<ThermalTablePoint>,
}

impl HighTemperatureDatabase {
    pub fn builtin() -> Result<Self, HighTemperatureError> {
        static BUILTIN: std::sync::OnceLock<HighTemperatureDatabase> = std::sync::OnceLock::new();
        if let Some(db) = BUILTIN.get() {
            return Ok(db.clone());
        }
        let db = Self::from_toml(
            include_str!("../../../data/m12a-thermo.toml"),
            &ThermoDatabase::builtin()?,
        )?;
        let _ = BUILTIN.set(db.clone());
        Ok(db)
    }

    /// Add profiles and new species to a reference dataset without altering it.
    /// Overlapping identities must match reference H/S/Cp exactly as provided.
    pub fn from_toml(
        input: &str,
        reference: &ThermoDatabase,
    ) -> Result<Self, HighTemperatureError> {
        let doc: Document = toml::from_str(input)?;
        if doc.schema_version != 1
            || doc.species.is_empty()
            || [&doc.source, &doc.accessed, &doc.license_note]
                .iter()
                .any(|v| v.trim().is_empty())
        {
            return Err(HighTemperatureError::Invalid(
                "schema/provenance/entries".into(),
            ));
        }
        let mut entries = BTreeMap::new();
        let mut ids = BTreeMap::new();
        for entry in reference.iter() {
            ids.insert(entry.id.clone(), entry.species.clone());
            entries.insert(
                entry.species.clone(),
                TemperatureEntry {
                    reference: entry.clone(),
                    source: reference.source.clone(),
                    notes: "Reference-only M2 datum; no high-temperature extrapolation.".into(),
                    shomate: vec![],
                    table: vec![],
                    source_s_ref: None,
                    constant_cp_range: None,
                },
            );
        }
        let elements =
            ElementTable::builtin().map_err(|e| HighTemperatureError::Invalid(e.to_string()))?;
        let mut seen = BTreeMap::new();
        for row in doc.species {
            let (id, species, entry) = parse_row(row, &elements, &mut seen, &ids, |s| {
                reference.get(s).cloned()
            })?;
            ids.insert(id, species.clone());
            entries.insert(species, entry);
        }
        Ok(Self {
            source: doc.source,
            accessed: doc.accessed,
            license_note: doc.license_note,
            entries,
            ids,
        })
    }

    /// CH1a: builtin M12a data plus the sulfur/nitrogen supplement
    /// (`data/ch1a-thermo.toml`). The builtin database itself is unchanged.
    pub fn sulfuric_acid() -> Result<Self, HighTemperatureError> {
        Self::builtin()?.extended(include_str!("../../../data/ch1a-thermo.toml"))
    }

    /// Additive supplement: every row must be a NEW species and id. Existing
    /// entries, their references and profiles are never replaced or merged.
    /// Provenance strings are appended so derived results keep both sources.
    pub fn extended(&self, input: &str) -> Result<Self, HighTemperatureError> {
        let doc: Document = toml::from_str(input)?;
        if doc.schema_version != 1
            || doc.species.is_empty()
            || [&doc.source, &doc.accessed, &doc.license_note]
                .iter()
                .any(|v| v.trim().is_empty())
        {
            return Err(HighTemperatureError::Invalid(
                "supplement schema/provenance/entries".into(),
            ));
        }
        let elements =
            ElementTable::builtin().map_err(|e| HighTemperatureError::Invalid(e.to_string()))?;
        let mut out = self.clone();
        let mut seen = BTreeMap::new();
        for row in doc.species {
            let (id, species, entry) = parse_row(row, &elements, &mut seen, &out.ids, |_| None)?;
            if out.ids.contains_key(&id) || out.entries.contains_key(&species) {
                return Err(HighTemperatureError::Invalid(format!(
                    "supplement may only add new species: {id}"
                )));
            }
            out.ids.insert(id, species.clone());
            out.entries.insert(species, entry);
        }
        out.source = format!("{} | supplement: {}", out.source, doc.source);
        out.accessed = format!("{} | supplement: {}", out.accessed, doc.accessed);
        out.license_note = format!("{} | supplement: {}", out.license_note, doc.license_note);
        Ok(out)
    }

    pub fn get(&self, species: &Species) -> Option<&TemperatureEntry> {
        self.entries.get(species)
    }

    /// Explicit opt-in profiles for reference-only species. Exact existing
    /// H/S/Cp references are checked; a measured/profiled species cannot be
    /// overwritten. Used for PROC5's marked frozen-solid caloric estimate.
    pub fn with_reference_only_profiles(&self, input: &str) -> Result<Self, HighTemperatureError> {
        let doc: Document = toml::from_str(input)?;
        if doc.schema_version != 1
            || doc.species.is_empty()
            || [&doc.source, &doc.accessed, &doc.license_note]
                .iter()
                .any(|x| x.trim().is_empty())
        {
            return Err(HighTemperatureError::Invalid(
                "profile supplement provenance".into(),
            ));
        }
        let elements =
            ElementTable::builtin().map_err(|e| HighTemperatureError::Invalid(e.to_string()))?;
        let mut out = self.clone();
        let mut seen = BTreeMap::new();
        for row in doc.species {
            let (id, species, entry) = parse_row(row, &elements, &mut seen, &out.ids, |s| {
                self.get(s).map(|x| x.reference.clone())
            })?;
            let old = self.get(&species).ok_or_else(|| {
                HighTemperatureError::Invalid("profile requires existing species".into())
            })?;
            if !old.shomate.is_empty() || !old.table.is_empty() || old.constant_cp_range.is_some() {
                return Err(HighTemperatureError::Invalid(format!(
                    "cannot replace existing temperature profile: {id}"
                )));
            }
            out.entries.insert(species, entry);
        }
        out.source = format!("{} | reference profiles: {}", out.source, doc.source);
        Ok(out)
    }
    pub fn by_id(&self, id: &str) -> Option<&TemperatureEntry> {
        self.ids.get(id).and_then(|s| self.get(s))
    }
    pub fn iter(&self) -> impl Iterator<Item = &TemperatureEntry> {
        self.entries.values()
    }

    pub fn state(
        &self,
        species: &Species,
        temperature: Temperature,
    ) -> Result<ThermalState, HighTemperatureError> {
        positive(temperature.0, "temperature")?;
        let entry = self
            .get(species)
            .ok_or_else(|| HighTemperatureError::MissingSpecies(species.clone()))?;
        let h_ref = entry
            .reference
            .enthalpy
            .as_ref()
            .ok_or_else(|| HighTemperatureError::Invalid("missing reference H".into()))?
            .value;
        let s_ref = entry
            .reference
            .entropy
            .as_ref()
            .ok_or_else(|| HighTemperatureError::Invalid("missing reference S".into()))?
            .value;
        if temperature.0 == REFERENCE_TEMPERATURE_K {
            return Ok(ThermalState {
                temperature,
                h_j_per_mol: h_ref,
                h_increment_j_per_mol: 0.0,
                s_j_per_mol_k: s_ref,
                cp_j_per_mol_k: entry.reference.heat_capacity.as_ref().map(|d| d.value),
                classification: entry
                    .reference
                    .enthalpy
                    .as_ref()
                    .map_or(Classification::Evaluated, |d| d.classification),
                warnings: vec![entry.notes.clone()],
            });
        }
        let raw = entry.raw(temperature)?;
        let origin = entry.raw(Temperature(REFERENCE_TEMPERATURE_K)).ok();
        let h_increment =
            raw.h_increment_j_per_mol - origin.map_or(0.0, |v| v.h_increment_j_per_mol);
        let source_s = origin
            .map(|v| v.s_j_per_mol_k)
            .or(entry.source_s_ref)
            .ok_or_else(|| {
                HighTemperatureError::Invalid(
                    "profile needs native source_s_ref when 298.15 K is outside its range".into(),
                )
            })?;
        let mut warnings=vec![entry.notes.clone(),"H/S anchored to unchanged 298.15 K reference; source evaluations may differ. Pure phases and ideal-gas standard states; no phase stability or pressure correction.".into()];
        if entry
            .table
            .windows(2)
            .any(|p| temperature.0 >= p[0].temperature_k && temperature.0 <= p[1].temperature_k)
            && !entry
                .shomate
                .iter()
                .any(|s| temperature.0 >= s.min_k && temperature.0 <= s.max_k)
        {
            warnings.push("Linear interpolation of tabulated H/S/Cp; interpolated derivatives need not be thermodynamically exact.".into());
        }
        if entry.constant_cp_range.is_some() {
            warnings.push("Estimated: constant-Cp approximation, not measured high-temperature thermochemistry; restricted to explicit range.".into());
        }
        Ok(ThermalState {
            temperature,
            h_j_per_mol: finite(h_ref + h_increment, "anchored H")?,
            h_increment_j_per_mol: h_increment,
            s_j_per_mol_k: finite(s_ref + raw.s_j_per_mol_k - source_s, "anchored S")?,
            cp_j_per_mol_k: Some(raw.cp_j_per_mol_k),
            classification: if entry.constant_cp_range.is_some() {
                Classification::Estimated
            } else {
                Classification::Evaluated
            },
            warnings,
        })
    }

    pub fn fast_enthalpy(
        &self,
        species: &Species,
    ) -> Result<FastEnthalpy<'_>, HighTemperatureError> {
        let entry = self
            .get(species)
            .ok_or_else(|| HighTemperatureError::MissingSpecies(species.clone()))?;
        let h_ref = entry
            .reference
            .enthalpy
            .as_ref()
            .ok_or_else(|| HighTemperatureError::Invalid("missing reference H".into()))?
            .value;
        let origin_h = entry
            .raw(Temperature(REFERENCE_TEMPERATURE_K))
            .ok()
            .map_or(0.0, |v| v.h_increment_j_per_mol);
        Ok(FastEnthalpy {
            entry,
            h_ref,
            origin_h,
        })
    }

    /// Dimensionless K, ideal gas standard pressure 1 bar, pure phase a=1.
    /// Aqueous standard-state reaction values are available only at reference T;
    /// aqueous equilibrium still belongs to M2/M3a, not the gas/solid solver.
    pub fn reaction(
        &self,
        reaction: &Reaction,
        temperature: Temperature,
    ) -> Result<HighTemperatureReaction, HighTemperatureError> {
        reaction.validate_balance()?;
        positive(temperature.0, "temperature")?;
        let (mut h, mut s) = (0.0, 0.0);
        let mut warnings = vec![];
        let mut classification = Classification::Evaluated;
        for (species, coefficient) in reaction.net_stoichiometry()? {
            if coefficient.unsigned_abs() > (1_u128 << 53) {
                return Err(HighTemperatureError::NumericRange("coefficient"));
            }
            let state = self.state(&species, temperature)?;
            if state.classification == Classification::Estimated {
                classification = Classification::Estimated;
            }
            h = finite(h + coefficient as f64 * state.h_j_per_mol, "reaction H")?;
            s = finite(s + coefficient as f64 * state.s_j_per_mol_k, "reaction S")?;
            warnings.extend(state.warnings);
        }
        let g = finite(h - temperature.0 * s, "reaction G")?;
        let ln_k = finite(-g / (GAS_CONSTANT_J_PER_MOL_K * temperature.0), "ln K")?;
        warnings.sort();
        warnings.dedup();
        Ok(HighTemperatureReaction {
            temperature,
            delta_h_j_per_mol: h,
            delta_s_j_per_mol_k: s,
            delta_g_j_per_mol: g,
            ln_k,
            classification,
            warnings,
        })
    }

    /// Equilibrium partial pressure when exactly one gas has nonzero net
    /// stoichiometry and all other net participants are neutral pure solids.
    /// Requires coexistence of those solids; does not assert finite inventories.
    pub fn decomposition_pressure(
        &self,
        reaction: &Reaction,
        gas: &Species,
        temperature: Temperature,
    ) -> Result<Pressure, HighTemperatureError> {
        let net = reaction.net_stoichiometry()?;
        let n = *net
            .get(gas)
            .ok_or_else(|| HighTemperatureError::Invalid("gas absent from net reaction".into()))?;
        if gas.phase() != Phase::Gas
            || net
                .iter()
                .any(|(s, _)| s != gas && s.phase() != Phase::Solid)
            || net.keys().any(|s| s.formula().charge_number() != 0)
        {
            return Err(HighTemperatureError::Invalid(
                "decomposition pressure requires one neutral gas plus pure solids".into(),
            ));
        }
        let thermo = self.reaction(reaction, temperature)?;
        Ok(Pressure(positive(
            STANDARD_PRESSURE_PA * (thermo.ln_k / n as f64).exp(),
            "decomposition pressure",
        )?))
    }
}

/// Shared validation for one TOML row. `existing` returns a reference entry
/// that an overlapping row must reproduce exactly (H/S/Cp and id).
fn parse_row(
    row: Row,
    elements: &ElementTable,
    seen: &mut BTreeMap<Species, String>,
    ids: &BTreeMap<String, Species>,
    existing: impl Fn(&Species) -> Option<ThermoEntry>,
) -> Result<(String, Species, TemperatureEntry), HighTemperatureError> {
    if [&row.id, &row.name, &row.source, &row.notes]
        .iter()
        .any(|v| v.trim().is_empty())
        || [row.h_ref, row.s_ref].iter().any(|v| !v.is_finite())
        || row.cp_ref.is_some_and(|v| !v.is_finite())
        || row.source_s_ref.is_some_and(|v| !v.is_finite())
    {
        return Err(HighTemperatureError::Invalid(
            "entry metadata/numbers".into(),
        ));
    }
    let phase = row
        .phase
        .parse::<Phase>()
        .map_err(|e| HighTemperatureError::Invalid(e.to_string()))?;
    let species = Species::parse(&row.formula, phase, elements)
        .map_err(|e| HighTemperatureError::Invalid(e.to_string()))?;
    if seen.insert(species.clone(), row.id.clone()).is_some()
        || ids.get(&row.id).is_some_and(|v| v != &species)
    {
        return Err(HighTemperatureError::Invalid("duplicate identity".into()));
    }
    for (i, segment) in row.shomate.iter().enumerate() {
        segment.validate()?;
        if i > 0 && segment.min_k < row.shomate[i - 1].max_k {
            return Err(HighTemperatureError::Invalid(
                "overlapping/unsorted Shomate intervals".into(),
            ));
        }
    }
    if !row.table.is_empty() && row.table.len() < 2 {
        return Err(HighTemperatureError::Invalid(
            "at least two table points required".into(),
        ));
    }
    for (i, point) in row.table.iter().enumerate() {
        if [
            point.temperature_k,
            point.cp_j_per_mol_k,
            point.h_increment_j_per_mol,
            point.s_j_per_mol_k,
        ]
        .iter()
        .any(|v| !v.is_finite())
            || point.temperature_k <= 0.0
            || point.cp_j_per_mol_k <= 0.0
            || (i > 0 && point.temperature_k <= row.table[i - 1].temperature_k)
        {
            return Err(HighTemperatureError::Invalid("thermal table points".into()));
        }
    }
    if let (Some(first), Some(last)) = (row.table.first(), row.table.last())
        && row
            .shomate
            .iter()
            .any(|p| p.min_k < last.temperature_k && p.max_k > first.temperature_k)
    {
        return Err(HighTemperatureError::Invalid(
            "table and Shomate ranges overlap".into(),
        ));
    }
    if let Some(r) = row.constant_cp_range
        && (!r.min.is_finite()
            || !r.max.is_finite()
            || r.min <= 0.0
            || r.min >= r.max
            || !r.contains(REFERENCE_TEMPERATURE_K)
            || row.cp_ref.is_none_or(|cp| cp <= 0.0)
            || !row.shomate.is_empty()
            || !row.table.is_empty())
    {
        return Err(HighTemperatureError::Invalid(
            "constant Cp estimate range/reference/profile".into(),
        ));
    }
    let datum = |value| NumericDatum {
        value,
        source: row.source.clone(),
        classification: row.classification.unwrap_or(Classification::Evaluated),
        validity: Validity {
            temperature_k: Some(Range::point(REFERENCE_TEMPERATURE_K)),
            pressure_pa: Some(Range::point(STANDARD_PRESSURE_PA)),
            ionic_strength_mol_kg: (phase == Phase::Aqueous).then(|| Range::point(0.0)),
        },
        uncertainty: None,
        notes: Some(row.notes.clone()),
    };
    let entry = if let Some(old) = existing(&species) {
        if old.id != row.id
            || old.enthalpy.as_ref().map(|d| d.value) != Some(row.h_ref)
            || old.entropy.as_ref().map(|d| d.value) != Some(row.s_ref)
            || old.heat_capacity.as_ref().map(|d| d.value) != row.cp_ref
        {
            return Err(HighTemperatureError::Invalid(format!(
                "reference mismatch for {}",
                row.id
            )));
        }
        old
    } else {
        ThermoEntry {
            id: row.id.clone(),
            name: row.name,
            species: species.clone(),
            standard_state: "1 bar standard state; aqueous infinite dilution if applicable".into(),
            enthalpy: Some(datum(row.h_ref)),
            entropy: Some(datum(row.s_ref)),
            heat_capacity: row.cp_ref.map(datum),
            notes: Some(row.notes.clone()),
        }
    };
    Ok((
        row.id,
        species,
        TemperatureEntry {
            reference: entry,
            source: row.source,
            notes: row.notes,
            shomate: row.shomate,
            table: row.table,
            source_s_ref: row.source_s_ref,
            constant_cp_range: row.constant_cp_range,
        },
    ))
}

pub(crate) fn finite(value: f64, context: &'static str) -> Result<f64, HighTemperatureError> {
    if value.is_finite() {
        Ok(value)
    } else {
        Err(HighTemperatureError::NumericRange(context))
    }
}

pub(crate) fn positive(value: f64, context: &'static str) -> Result<f64, HighTemperatureError> {
    if value.is_finite() && value > 0.0 {
        Ok(value)
    } else {
        Err(HighTemperatureError::NumericRange(context))
    }
}
