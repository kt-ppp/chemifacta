//! Operational client-assay conventions, not a reassignment of material phases.
use std::collections::BTreeMap;

use chemifacta_core::{element::ElementTable, formula::Formula};
use chemifacta_lab::ChemicalAmount;
use serde::{Deserialize, Serialize};

use crate::{ChallengeError, ErrorModel, InspectionValue, measure, require};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case", deny_unknown_fields)]
pub enum AssayModel {
    /// Explicit alternative for testing an identified solid component only.
    DirectSolid,
    /// NaCl by difference using the client's declared impurity convention.
    SaltConvention(Box<SaltAssaySettings>),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SaltAssaySettings {
    pub convention_note: String,
    pub errors: ComponentErrors,
    pub conversions: SaltConversions,
    pub soluble_components: Vec<SolubleComponent>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ComponentErrors {
    pub calcium: ErrorModel,
    pub magnesium: ErrorModel,
    pub potassium: ErrorModel,
    pub sulfate: ErrorModel,
    pub insoluble_and_other: ErrorModel,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SaltConversions {
    pub calcium_salt: String,
    pub magnesium_sulfate: String,
    pub magnesium_remainder: String,
    pub potassium_salt: String,
    pub sulfate_remainder: String,
}

/// Explicit operationally soluble identities. Unsupported substances enter the
/// measured insoluble/other residue, rather than being silently called NaCl.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SolubleComponent {
    pub formula: String,
    pub sulfate_groups: u32,
    pub hydration_water: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClientAnalyte {
    Calcium,
    Magnesium,
    Potassium,
    Sulfate,
    InsolubleAndOther,
}

impl ClientAnalyte {
    pub fn label(self) -> &'static str {
        match self {
            Self::Calcium => "Ca",
            Self::Magnesium => "Mg",
            Self::Potassium => "K",
            Self::Sulfate => "SO4",
            Self::InsolubleAndOther => "不溶・その他残分",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClientComponentReading {
    pub analyte: ClientAnalyte,
    /// Elemental Ca/Mg/K, SO4 group, or insoluble/other kg per kg dry submission.
    pub mass_fraction: InspectionValue,
}

const ANALYTES: [ClientAnalyte; 5] = [
    ClientAnalyte::Calcium,
    ClientAnalyte::Magnesium,
    ClientAnalyte::Potassium,
    ClientAnalyte::Sulfate,
    ClientAnalyte::InsolubleAndOther,
];

fn parsed(formula: &str, elements: &ElementTable) -> Result<Formula, ChallengeError> {
    Formula::parse(formula, elements).map_err(|e| ChallengeError::Invalid(e.to_string()))
}

fn mass(formula: &str, elements: &ElementTable) -> Result<f64, ChallengeError> {
    Ok(parsed(formula, elements)?
        .molar_mass(elements)
        .map_err(|e| ChallengeError::Invalid(e.to_string()))?
        .0)
}

fn count(formula: &Formula, element: &str) -> u32 {
    formula.composition().get(element).copied().unwrap_or(0)
}

impl SaltAssaySettings {
    pub fn validate(&self, elements: &ElementTable) -> Result<(), ChallengeError> {
        require(
            !self.convention_note.trim().is_empty(),
            "missing client assay convention",
        )?;
        for e in self.errors.models() {
            e.validate()?;
        }
        require(
            !self.soluble_components.is_empty(),
            "empty soluble assay registry",
        )?;
        let mut identities = BTreeMap::new();
        for entry in &self.soluble_components {
            let f = parsed(&entry.formula, elements)?;
            require(
                count(&f, "S") == entry.sulfate_groups
                    && u64::from(count(&f, "O"))
                        == 4 * u64::from(entry.sulfate_groups) + u64::from(entry.hydration_water)
                    && u64::from(count(&f, "H")) == 2 * u64::from(entry.hydration_water)
                    && f.composition().keys().all(|e| {
                        matches!(
                            e.as_str(),
                            "Na" | "Cl" | "Ca" | "Mg" | "K" | "S" | "O" | "H"
                        )
                    }),
                "soluble assay entry must explicitly account for sulfate and crystal water",
            )?;
            require(
                identities.insert(f, ()).is_none(),
                "duplicate soluble assay identity",
            )?;
            mass(&entry.formula, elements)?;
        }
        let c = &self.conversions;
        for (formula, element, sulfate) in [
            (&c.calcium_salt, "Ca", None),
            (&c.magnesium_sulfate, "Mg", Some(1)),
            (&c.magnesium_remainder, "Mg", Some(0)),
            (&c.potassium_salt, "K", Some(0)),
            (&c.sulfate_remainder, "S", Some(1)),
        ] {
            let f = parsed(formula, elements)?;
            require(
                f.charge_number() == 0 && count(&f, element) == 1,
                "conversion must be neutral and use one mole of its basis analyte",
            )?;
            require(
                sulfate.is_none_or(|s| count(&f, "S") == s),
                "invalid sulfate conversion stoichiometry",
            )?;
            require(
                u64::from(count(&f, "O")) >= 4 * u64::from(count(&f, "S")),
                "conversion sulfur must be sulfate",
            )?;
            for other in ["Ca", "Mg", "K"] {
                require(
                    other == element || count(&f, other) == 0,
                    "conversion cannot introduce another measured metal",
                )?;
            }
            mass(formula, elements)?;
        }
        Ok(())
    }
}

impl ComponentErrors {
    fn models(&self) -> [ErrorModel; 5] {
        [
            self.calcium,
            self.magnesium,
            self.potassium,
            self.sulfate,
            self.insoluble_and_other,
        ]
    }
}

/// Convert measured fractions according to the client convention. Negative
/// component readings are retained in the report but set to zero for conversion.
fn converted_purity(
    values: [f64; 5],
    basis: [f64; 4],
    salts: [f64; 5],
    calcium_sulfates: f64,
) -> f64 {
    let [ca, mg, k, so4, other] = values.map(|v| v.max(0.0));
    let ca = ca / basis[0];
    let mg = mg / basis[1];
    let k = k / basis[2];
    let sulfate = (so4 / basis[3] - calcium_sulfates * ca).max(0.0);
    let magnesium_sulfate = mg.min(sulfate);
    let magnesium_remainder = (mg - magnesium_sulfate).max(0.0);
    let sulfate_remainder = (sulfate - magnesium_sulfate).max(0.0);
    let impurity = ca * salts[0]
        + magnesium_sulfate * salts[1]
        + magnesium_remainder * salts[2]
        + k * salts[3]
        + sulfate_remainder * salts[4]
        + other;
    (1.0 - impurity).clamp(0.0, 1.0)
}

/// Global conservative Lipschitz bound for the piecewise linear conversion,
/// including zero-clipping, min/max allocation, and final [0,1] clipping.
fn propagated_error(
    errors: [f64; 5],
    basis: [f64; 4],
    salts: [f64; 5],
    calcium_sulfates: f64,
) -> f64 {
    let [ca, mg, k, so4, other] = errors;
    let ca = ca / basis[0];
    let mg = mg / basis[1];
    let k = k / basis[2];
    let sulfate = so4 / basis[3] + calcium_sulfates * ca;
    let paired = mg + sulfate;
    ca * salts[0]
        + paired * salts[1]
        + (mg + paired) * salts[2]
        + k * salts[3]
        + (sulfate + paired) * salts[4]
        + other
}

pub(crate) fn inspect_salt(
    inventory: &[ChemicalAmount],
    total_mass: f64,
    settings: &SaltAssaySettings,
    final_error: ErrorModel,
    rng: &mut u64,
) -> Result<(InspectionValue, Vec<ClientComponentReading>), ChallengeError> {
    let elements = ElementTable::builtin().map_err(|e| ChallengeError::Invalid(e.to_string()))?;
    let basis = [
        mass("Ca", &elements)?,
        mass("Mg", &elements)?,
        mass("K", &elements)?,
        mass("SO4", &elements)?,
    ];
    let c = &settings.conversions;
    let salts = [
        mass(&c.calcium_salt, &elements)?,
        mass(&c.magnesium_sulfate, &elements)?,
        mass(&c.magnesium_remainder, &elements)?,
        mass(&c.potassium_salt, &elements)?,
        mass(&c.sulfate_remainder, &elements)?,
    ];
    let calcium_sulfates = f64::from(count(&parsed(&c.calcium_salt, &elements)?, "S"));
    let registry = settings
        .soluble_components
        .iter()
        .map(|s| Ok((parsed(&s.formula, &elements)?, s)))
        .collect::<Result<BTreeMap<_, _>, ChallengeError>>()?;
    let water_mass = mass("H2O", &elements)?;
    let mut totals = [0.0; 5];
    let mut amounts = inventory.iter().collect::<Vec<_>>();
    amounts.sort_by(|a, b| {
        a.formula
            .cmp(&b.formula)
            .then_with(|| a.mol.total_cmp(&b.mol))
    });
    for a in amounts {
        if a.mol == 0.0 {
            continue;
        }
        let f = parsed(&a.formula, &elements)?;
        if let Some(entry) = registry.get(&f) {
            for (index, symbol) in ["Ca", "Mg", "K"].into_iter().enumerate() {
                totals[index] += a.mol * f64::from(count(&f, symbol)) * basis[index];
            }
            totals[3] += a.mol * f64::from(entry.sulfate_groups) * basis[3];
            totals[4] += a.mol * f64::from(entry.hydration_water) * water_mass;
        } else {
            totals[4] += a.mol
                * f.molar_mass(&elements)
                    .map_err(|e| ChallengeError::Invalid(e.to_string()))?
                    .0;
        }
    }
    let mut measured = Vec::new();
    for ((analyte, truth), model) in ANALYTES
        .into_iter()
        .zip(totals)
        .zip(settings.errors.models())
    {
        require(truth.is_finite(), "component assay overflow")?;
        measured.push(ClientComponentReading {
            analyte,
            mass_fraction: measure(truth / total_mass, model, rng)?,
        });
    }
    let values = std::array::from_fn(|i| measured[i].mass_fraction.value);
    let errors = std::array::from_fn(|i| measured[i].mass_fraction.maximum_error);
    let sigmas = std::array::from_fn(|i| measured[i].mass_fraction.standard_uncertainty);
    let error = propagated_error(errors, basis, salts, calcium_sulfates);
    let sigma = propagated_error(sigmas, basis, salts, calcium_sulfates);
    let mut purity = measure(
        converted_purity(values, basis, salts, calcium_sulfates),
        final_error,
        rng,
    )?;
    purity.maximum_error += error;
    purity.standard_uncertainty = purity.standard_uncertainty.hypot(sigma);
    purity.validate()?;
    Ok((purity, measured))
}
