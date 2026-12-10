//! Composition-preserving lots of ore, coal, wood, charcoal, coke and the
//! products made from them. A lot is a ledger material plus explicit
//! component amounts. Nothing is lumped into an anonymous "other": a
//! component is either a definite chemical, a material defined by its
//! elemental (ultimate) analysis, or a named material whose element content
//! the source did not report, whose mass is then conserved separately.
//! Proximate analyses (volatile matter, fixed carbon) are test results kept
//! with the lot, never components.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{element::ElementTable, formula::Formula};

use super::{Error, nonnegative, thermo::Species};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Component {
    /// A species of the metallurgy thermochemistry.
    Phase { species: Species, mol: f64 },
    /// Another definite chemical: ledger record, formula and phase code
    /// (`s`, `l`, `g`, `aq`).
    Chemical {
        record: String,
        formula: String,
        phase: String,
        mol: f64,
    },
    /// Material without a molecular formula, defined by elemental mass
    /// fractions that sum to 1 (e.g. coal organic matter, tar by difference).
    Matrix {
        record: String,
        mass_kg: f64,
        mass_fractions: BTreeMap<String, f64>,
    },
    /// A named material whose element composition is not reported. Its mass
    /// is conserved; it takes part in no modelled reaction.
    Unresolved { record: String, mass_kg: f64 },
}

/// Coal analysis of one sample, mass fractions on the as-used basis. The
/// ultimate analysis includes the hydrogen and oxygen of the moisture, as in
/// the US Bureau of Mines reports: C + H + O + N + S + ash = 1.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CoalAnalysis {
    pub sample: String,
    pub moisture: f64,
    pub volatile_matter: f64,
    pub fixed_carbon: f64,
    pub ash: f64,
    pub carbon: f64,
    pub hydrogen: f64,
    pub oxygen: f64,
    pub nitrogen: f64,
    pub sulfur: f64,
    /// Gross calorific value as reported (cal/g), kept as a measurement.
    pub calorific_value_cal_per_g: Option<f64>,
    pub source: String,
}

impl CoalAnalysis {
    pub fn validate(&self) -> Result<(), Error> {
        let parts = [
            self.moisture,
            self.volatile_matter,
            self.fixed_carbon,
            self.ash,
            self.carbon,
            self.hydrogen,
            self.oxygen,
            self.nitrogen,
            self.sulfur,
        ];
        if parts.iter().any(|x| !nonnegative(*x) || *x > 1.0) {
            return Err(Error::Input("analysis fractions must lie in [0, 1]"));
        }
        let proximate = self.moisture + self.volatile_matter + self.fixed_carbon + self.ash;
        let ultimate =
            self.carbon + self.hydrogen + self.oxygen + self.nitrogen + self.sulfur + self.ash;
        if (proximate - 1.0).abs() > 0.002 || (ultimate - 1.0).abs() > 0.002 {
            return Err(Error::Input(
                "proximate and ultimate analyses must each sum to 1",
            ));
        }
        Ok(())
    }

    /// Same sample within the reporting precision of the analyses.
    pub fn matches(&self, other: &Self, tolerance: f64) -> bool {
        [
            (self.moisture, other.moisture),
            (self.volatile_matter, other.volatile_matter),
            (self.fixed_carbon, other.fixed_carbon),
            (self.ash, other.ash),
            (self.carbon, other.carbon),
            (self.hydrogen, other.hydrogen),
            (self.oxygen, other.oxygen),
            (self.nitrogen, other.nitrogen),
            (self.sulfur, other.sulfur),
        ]
        .iter()
        .all(|(a, b)| (a - b).abs() <= tolerance)
    }
}

/// Wood analysis of a tabulated sample: dry, ash fraction and the dry
/// ash-free C, H, O mass fractions (no N or S reported).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WoodAnalysis {
    pub sample: String,
    pub ash: f64,
    pub carbon_daf: f64,
    pub hydrogen_daf: f64,
    pub oxygen_daf: f64,
    pub source: String,
}

impl WoodAnalysis {
    pub fn validate(&self) -> Result<(), Error> {
        let parts = [
            self.ash,
            self.carbon_daf,
            self.hydrogen_daf,
            self.oxygen_daf,
        ];
        if parts.iter().any(|x| !nonnegative(*x) || *x > 1.0) {
            return Err(Error::Input("wood analysis fractions must lie in [0, 1]"));
        }
        if (self.carbon_daf + self.hydrogen_daf + self.oxygen_daf - 1.0).abs() > 0.002 {
            return Err(Error::Input("wood C, H, O (daf) must sum to 1"));
        }
        Ok(())
    }

    /// Same sample within the reporting precision.
    pub fn same_as(&self, other: &Self) -> bool {
        self.sample == other.sample
            && [
                (self.ash, other.ash),
                (self.carbon_daf, other.carbon_daf),
                (self.hydrogen_daf, other.hydrogen_daf),
                (self.oxygen_daf, other.oxygen_daf),
            ]
            .iter()
            .all(|(a, b)| (a - b).abs() <= 1e-9)
    }
}

/// Oxide analysis of an ash (MET1d-2b): mass % of the ash as the source
/// printed it. A lot with this analysis carries the listed oxides as
/// components (mass = ash mass x percent / 100) and the rest of its ash as
/// an unresolved remainder. SO3 may be listed but never becomes a component:
/// its sulfur is already in the coal's ultimate analysis.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AshAnalysis {
    /// The sample whose lots take this analysis.
    pub sample: String,
    /// The sample actually analysed (another sample when a stand-in).
    pub analysed: String,
    /// Ledger source.
    pub source: String,
    /// True when the analysis is another sample's [provisional stand-in].
    pub proxy: bool,
    /// Oxide formula -> mass % of the ash.
    pub percent: BTreeMap<String, f64>,
}

/// Oxides an ash analysis may turn into lot components, with their ledger
/// records. SO3 is not among them (see [`AshAnalysis`]).
pub const ASH_COMPONENT_OXIDES: [(&str, &str); 10] = [
    ("SiO2", "substance.quartz"),
    ("Al2O3", "substance.alumina"),
    ("Fe2O3", "species.legacy_072"),
    ("CaO", "species.legacy_024"),
    ("MgO", "substance.magnesia"),
    ("MnO", "substance.manganese_oxide"),
    ("Na2O", "substance.sodium_oxide"),
    ("K2O", "substance.potassium_oxide"),
    ("TiO2", "substance.titania"),
    ("P2O5", "substance.phosphorus_pentoxide"),
];

impl AshAnalysis {
    pub fn validate(&self) -> Result<(), Error> {
        let known = |f: &str| f == "SO3" || ASH_COMPONENT_OXIDES.iter().any(|(x, _)| *x == f);
        let sum: f64 = self.percent.values().sum();
        if self.percent.is_empty()
            || self
                .percent
                .iter()
                .any(|(f, x)| !known(f) || !(x.is_finite() && *x >= 0.0))
            || sum > 100.0 + 1e-9
        {
            return Err(Error::Input(
                "ash analysis: known oxides, nonnegative, at most 100 %",
            ));
        }
        Ok(())
    }

    /// Mass % of the ash that becomes components (the listed oxides but SO3).
    pub fn component_percent(&self) -> f64 {
        self.percent
            .iter()
            .filter(|(f, _)| f.as_str() != "SO3")
            .map(|(_, x)| x)
            .sum()
    }

    /// The ash of a mixture: `parts` are (ash mass weight, analysis); a part
    /// without an analysis adds only to the unknown remainder. None when no
    /// part has an analysis.
    pub fn mixed(parts: &[(f64, Option<&AshAnalysis>)]) -> Option<AshAnalysis> {
        let total: f64 = parts.iter().map(|(w, _)| w).sum();
        if !(total.is_finite() && total > 0.0) || parts.iter().all(|(_, a)| a.is_none()) {
            return None;
        }
        let mut percent: BTreeMap<String, f64> = BTreeMap::new();
        let (mut samples, mut analysed, mut sources) = (Vec::new(), Vec::new(), Vec::new());
        let mut proxy = false;
        for (w, a) in parts {
            let Some(a) = a else {
                samples.push("unanalysed".to_owned());
                continue;
            };
            for (f, x) in &a.percent {
                *percent.entry(f.clone()).or_default() += x * w / total;
            }
            samples.push(a.sample.clone());
            analysed.push(a.analysed.clone());
            if !sources.contains(&a.source) {
                sources.push(a.source.clone());
            }
            proxy |= a.proxy;
        }
        Some(AshAnalysis {
            sample: samples.join("+"),
            analysed: analysed.join("+"),
            source: sources.join("+"),
            proxy,
            percent,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Lot {
    /// Ledger material record (e.g. `material.hematite_ore`).
    pub material: String,
    pub components: Vec<Component>,
    /// Sample or provenance label (not a display text).
    pub origin: String,
    /// Reported analysis of the sample this lot was taken from, if any.
    pub coal_analysis: Option<CoalAnalysis>,
    /// Reported analysis of a wood sample (MET1b-2). Omitted when absent, so
    /// lots saved before MET1b-2 keep their bytes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wood_analysis: Option<WoodAnalysis>,
    /// Oxide analysis of the ash (MET1d-2b). Omitted when absent, so lots
    /// saved before MET1d-2b keep their bytes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ash_analysis: Option<AshAnalysis>,
    /// CER1b-1: the melting, forming and annealing history of a glass batch,
    /// melt or glass. Omitted when absent, so other lots keep their bytes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub glass: Option<crate::glass::model::GlassState>,
    /// CER1b-2: the burn, slaking, mortar recipe or specimen history of a
    /// lime lot. Omitted when absent, so other lots keep their bytes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lime: Option<crate::lime::LimeState>,
    /// GEO1d: the firing history and pore state of a fired porcelain piece.
    /// Omitted when absent, so other lots keep their bytes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub porcelain: Option<Box<crate::porcelain::FiredState>>,
    /// NUC1d: the nuclides of the lot's radioactive-series elements (U, Th,
    /// Pa, Ac, Ra, Rn, Po, Bi, Pb, Tl and the helium of the alpha decay).
    /// The components carry the same elements as chemicals; [`Lot::decay`]
    /// moves both together. Omitted when absent, so every other lot keeps its
    /// bytes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nuclides: Option<Box<crate::nuclear::NuclideInventory>>,
}

pub const WATER_RECORD: &str = "species.legacy_001";
pub const COAL_ORGANIC_RECORD: &str = "material.coal_organic_matter";
pub const COAL_ASH_RECORD: &str = "material.coal_ash";
pub const WOOD_ORGANIC_RECORD: &str = "material.wood_organic_matter";
pub const WOOD_ASH_RECORD: &str = "material.wood_ash";
/// MET1d-2b: the part of an analysed ash not reported as a listed oxide.
pub const COAL_ASH_REMAINDER_RECORD: &str = "material.coal_ash_remainder";
pub const WOOD_ASH_REMAINDER_RECORD: &str = "material.wood_ash_remainder";

impl Lot {
    pub fn new(material: &str, origin: &str, components: Vec<Component>) -> Self {
        Self {
            material: material.into(),
            components,
            origin: origin.into(),
            coal_analysis: None,
            wood_analysis: None,
            ash_analysis: None,
            glass: None,
            lime: None,
            porcelain: None,
            nuclides: None,
        }
    }

    /// A coal lot of `mass_kg` from its analysis: free moisture as liquid
    /// water, the organic matter as a matrix with the ultimate analysis
    /// (moisture hydrogen and oxygen removed) and the ash as an unresolved
    /// material when its oxide composition is not reported.
    pub fn coal(
        analysis: &CoalAnalysis,
        mass_kg: f64,
        elements: &ElementTable,
    ) -> Result<Self, Error> {
        analysis.validate()?;
        if !(mass_kg.is_finite() && mass_kg > 0.0) {
            return Err(Error::Input("lot mass must be positive"));
        }
        let water_kg_per_mol = molar_mass("H2O", elements)?;
        let h_kg_per_mol = atomic(elements, "H")?;
        let o_kg_per_mol = atomic(elements, "O")?;
        let water_mol = analysis.moisture * mass_kg / water_kg_per_mol;
        let organic: BTreeMap<String, f64> = [
            ("C", analysis.carbon * mass_kg),
            (
                "H",
                analysis.hydrogen * mass_kg - 2.0 * water_mol * h_kg_per_mol,
            ),
            ("O", analysis.oxygen * mass_kg - water_mol * o_kg_per_mol),
            ("N", analysis.nitrogen * mass_kg),
            ("S", analysis.sulfur * mass_kg),
        ]
        .into_iter()
        .map(|(e, kg)| (e.to_owned(), kg))
        .collect();
        if organic.values().any(|kg| *kg < -1e-12 * mass_kg) {
            return Err(Error::Input(
                "moisture hydrogen/oxygen exceeds the ultimate analysis",
            ));
        }
        let organic_kg: f64 = organic.values().map(|v| v.max(0.0)).sum();
        let mut components = vec![Component::Chemical {
            record: WATER_RECORD.into(),
            formula: "H2O".into(),
            phase: "l".into(),
            mol: water_mol,
        }];
        components.push(Component::Matrix {
            record: COAL_ORGANIC_RECORD.into(),
            mass_kg: organic_kg,
            mass_fractions: organic
                .into_iter()
                .map(|(e, kg)| (e, kg.max(0.0) / organic_kg))
                .collect(),
        });
        components.push(Component::Unresolved {
            record: COAL_ASH_RECORD.into(),
            mass_kg: analysis.ash * mass_kg,
        });
        Ok(Self {
            material: "material.coal".into(),
            components,
            origin: analysis.sample.clone(),
            coal_analysis: Some(analysis.clone()),
            wood_analysis: None,
            ash_analysis: None,
            glass: None,
            lime: None,
            porcelain: None,
            nuclides: None,
        })
    }

    /// A dry wood lot of `mass_kg` from its analysis: the organic matter as a
    /// matrix with the dry ash-free C, H, O and the ash as an unresolved
    /// material (MET1b-2, USGS SIR 2004-5292 woods).
    pub fn wood(
        analysis: &WoodAnalysis,
        mass_kg: f64,
        elements: &ElementTable,
    ) -> Result<Self, Error> {
        analysis.validate()?;
        if !(mass_kg.is_finite() && mass_kg > 0.0) {
            return Err(Error::Input("lot mass must be positive"));
        }
        let _ = elements;
        let sum = analysis.carbon_daf + analysis.hydrogen_daf + analysis.oxygen_daf;
        let organic_kg = mass_kg * (1.0 - analysis.ash);
        Ok(Self {
            material: "material.wood".into(),
            components: vec![
                Component::Matrix {
                    record: WOOD_ORGANIC_RECORD.into(),
                    mass_kg: organic_kg,
                    mass_fractions: [
                        ("C", analysis.carbon_daf / sum),
                        ("H", analysis.hydrogen_daf / sum),
                        ("O", analysis.oxygen_daf / sum),
                    ]
                    .into_iter()
                    .map(|(e, x)| (e.to_owned(), x))
                    .collect(),
                },
                Component::Unresolved {
                    record: WOOD_ASH_RECORD.into(),
                    mass_kg: mass_kg * analysis.ash,
                },
            ],
            origin: analysis.sample.clone(),
            coal_analysis: None,
            wood_analysis: Some(analysis.clone()),
            ash_analysis: None,
            glass: None,
            lime: None,
            porcelain: None,
            nuclides: None,
        })
    }

    /// The same lot with its unanalysed ash (coal or wood ash) split by an
    /// oxide analysis (MET1d-2b): the listed oxides become components and
    /// the rest stays an unresolved remainder of the same total mass.
    pub fn with_ash(mut self, ash: &AshAnalysis, elements: &ElementTable) -> Result<Self, Error> {
        ash.validate()?;
        let index = self
            .components
            .iter()
            .position(|c| {
                matches!(c, Component::Unresolved { record, .. }
                    if record == COAL_ASH_RECORD || record == WOOD_ASH_RECORD)
            })
            .ok_or(Error::Input("the lot has no unanalysed ash"))?;
        let Component::Unresolved { record, mass_kg } = self.components[index].clone() else {
            unreachable!()
        };
        let remainder_record = if record == COAL_ASH_RECORD {
            COAL_ASH_REMAINDER_RECORD
        } else {
            WOOD_ASH_REMAINDER_RECORD
        };
        let mut parts = Vec::new();
        let mut assigned = 0.0;
        for (formula, oxide_record) in ASH_COMPONENT_OXIDES {
            let Some(percent) = ash.percent.get(formula) else {
                continue;
            };
            let kg = mass_kg * percent / 100.0;
            if kg > 0.0 {
                assigned += kg;
                parts.push(Component::Chemical {
                    record: oxide_record.into(),
                    formula: formula.into(),
                    phase: "s".into(),
                    mol: kg / molar_mass(formula, elements)?,
                });
            }
        }
        let rest = mass_kg - assigned;
        if rest < -1e-12 * mass_kg.max(1.0) {
            return Err(Error::Input("ash oxides exceed the ash"));
        }
        if rest > 0.0 {
            parts.push(Component::Unresolved {
                record: remainder_record.into(),
                mass_kg: rest,
            });
        }
        self.components.splice(index..=index, parts);
        self.ash_analysis = Some(ash.clone());
        Ok(self)
    }

    /// Components that are ash: unresolved materials and solid chemicals
    /// other than free water (the oxides of an analysed ash). Carbonization
    /// passes them to the solid product unchanged (MET1d-2b).
    pub fn ash_components(&self) -> Vec<Component> {
        self.components
            .iter()
            .filter(|c| match c {
                Component::Unresolved { .. } => true,
                Component::Chemical { record, phase, .. } => record != WATER_RECORD && phase == "s",
                _ => false,
            })
            .cloned()
            .collect()
    }

    pub fn validate(&self, elements: &ElementTable) -> Result<(), Error> {
        for c in &self.components {
            match c {
                Component::Phase { mol, .. } | Component::Chemical { mol, .. } => {
                    if !nonnegative(*mol) {
                        return Err(Error::Input("component amount must be nonnegative"));
                    }
                }
                Component::Matrix {
                    mass_kg,
                    mass_fractions,
                    ..
                } => {
                    let sum: f64 = mass_fractions.values().sum();
                    if !nonnegative(*mass_kg)
                        || mass_fractions.values().any(|x| !nonnegative(*x))
                        || (*mass_kg > 0.0 && (sum - 1.0).abs() > 1e-9)
                    {
                        return Err(Error::Input(
                            "matrix fractions must be nonnegative and sum to 1",
                        ));
                    }
                    for e in mass_fractions.keys() {
                        atomic(elements, e)?;
                    }
                }
                Component::Unresolved { mass_kg, .. } => {
                    if !nonnegative(*mass_kg) {
                        return Err(Error::Input("component mass must be nonnegative"));
                    }
                }
            }
            if let Component::Chemical { formula, .. } = c {
                Formula::parse(formula, elements)
                    .map_err(|e| Error::Data(format!("lot formula {formula}: {e}")))?;
            }
        }
        Ok(())
    }

    pub fn element_mol(&self, elements: &ElementTable) -> Result<BTreeMap<String, f64>, Error> {
        let mut out = BTreeMap::new();
        for c in &self.components {
            match c {
                Component::Phase { species, mol } => {
                    for (e, a) in species.composition() {
                        *out.entry((*e).to_owned()).or_insert(0.0) += a * mol;
                    }
                }
                Component::Chemical { formula, mol, .. } => {
                    let f = Formula::parse(formula, elements)
                        .map_err(|e| Error::Data(e.to_string()))?;
                    for (e, a) in f.composition() {
                        *out.entry(e.clone()).or_insert(0.0) += f64::from(*a) * mol;
                    }
                }
                Component::Matrix {
                    mass_kg,
                    mass_fractions,
                    ..
                } => {
                    for (e, x) in mass_fractions {
                        *out.entry(e.clone()).or_insert(0.0) += x * mass_kg / atomic(elements, e)?;
                    }
                }
                Component::Unresolved { .. } => {}
            }
        }
        Ok(out)
    }

    pub fn charge(&self, elements: &ElementTable) -> Result<f64, Error> {
        let mut q = 0.0;
        for c in &self.components {
            if let Component::Chemical { formula, mol, .. } = c {
                let f =
                    Formula::parse(formula, elements).map_err(|e| Error::Data(e.to_string()))?;
                q += f64::from(f.charge_number()) * mol;
            }
        }
        Ok(q)
    }

    /// Unresolved materials by record, kg.
    pub fn unresolved_kg(&self) -> BTreeMap<String, f64> {
        let mut out = BTreeMap::new();
        for c in &self.components {
            if let Component::Unresolved { record, mass_kg } = c {
                *out.entry(record.clone()).or_insert(0.0) += mass_kg;
            }
        }
        out
    }

    pub fn mass_kg(&self, elements: &ElementTable) -> Result<f64, Error> {
        let mut kg = 0.0;
        for c in &self.components {
            kg += match c {
                Component::Phase { species, mol } => species_molar_mass(*species, elements)? * mol,
                Component::Chemical { formula, mol, .. } => molar_mass(formula, elements)? * mol,
                Component::Matrix { mass_kg, .. } | Component::Unresolved { mass_kg, .. } => {
                    *mass_kg
                }
            };
        }
        Ok(kg)
    }

    /// The same composition scaled by `factor` (a proportional sample).
    pub fn scaled(&self, factor: f64) -> Self {
        let mut out = self.clone();
        for c in &mut out.components {
            match c {
                Component::Phase { mol, .. } | Component::Chemical { mol, .. } => *mol *= factor,
                Component::Matrix { mass_kg, .. } | Component::Unresolved { mass_kg, .. } => {
                    *mass_kg *= factor
                }
            }
        }
        if let Some(n) = &self.nuclides {
            out.nuclides = Some(Box::new(n.scaled(factor)));
        }
        out
    }

    /// Ideal proportional split: returns (taken, remainder).
    pub fn split(&self, fraction: f64) -> Result<(Self, Self), Error> {
        if !(0.0..=1.0).contains(&fraction) {
            return Err(Error::Input("split fraction must lie in [0, 1]"));
        }
        let taken = self.scaled(fraction);
        let mut rest = self.scaled(1.0);
        if let Some(n) = &self.nuclides {
            rest.nuclides = Some(Box::new(n.scaled(1.0 - fraction)));
        }
        for (r, (c, t)) in rest
            .components
            .iter_mut()
            .zip(self.components.iter().zip(&taken.components))
        {
            match (r, c, t) {
                (
                    Component::Phase { mol, .. } | Component::Chemical { mol, .. },
                    Component::Phase { mol: m0, .. } | Component::Chemical { mol: m0, .. },
                    Component::Phase { mol: m1, .. } | Component::Chemical { mol: m1, .. },
                ) => *mol = (m0 - m1).max(0.0),
                (
                    Component::Matrix { mass_kg, .. } | Component::Unresolved { mass_kg, .. },
                    Component::Matrix { mass_kg: m0, .. }
                    | Component::Unresolved { mass_kg: m0, .. },
                    Component::Matrix { mass_kg: m1, .. }
                    | Component::Unresolved { mass_kg: m1, .. },
                ) => *mass_kg = (m0 - m1).max(0.0),
                _ => return Err(Error::Input("component kinds differ")),
            }
        }
        Ok((taken, rest))
    }

    /// The two lots together (same material): equal components are added,
    /// matrices of one record are combined by mass. Composition-preserving.
    pub fn merged(&self, other: &Self) -> Result<Self, Error> {
        if self.material != other.material {
            return Err(Error::Input("lots of different materials"));
        }
        let mut out = self.clone();
        for c in &other.components {
            let slot = out.components.iter_mut().find(|x| match (x, c) {
                (Component::Phase { species: a, .. }, Component::Phase { species: b, .. }) => {
                    a == b
                }
                (
                    Component::Chemical {
                        record: r1,
                        formula: f1,
                        phase: p1,
                        ..
                    },
                    Component::Chemical {
                        record: r2,
                        formula: f2,
                        phase: p2,
                        ..
                    },
                ) => r1 == r2 && f1 == f2 && p1 == p2,
                (Component::Matrix { record: a, .. }, Component::Matrix { record: b, .. })
                | (
                    Component::Unresolved { record: a, .. },
                    Component::Unresolved { record: b, .. },
                ) => a == b,
                _ => false,
            });
            match (slot, c) {
                (
                    Some(Component::Phase { mol, .. } | Component::Chemical { mol, .. }),
                    Component::Phase { mol: m, .. } | Component::Chemical { mol: m, .. },
                ) => *mol += m,
                (
                    Some(Component::Unresolved { mass_kg, .. }),
                    Component::Unresolved { mass_kg: m, .. },
                ) => *mass_kg += m,
                (
                    Some(Component::Matrix {
                        mass_kg,
                        mass_fractions,
                        ..
                    }),
                    Component::Matrix {
                        mass_kg: m,
                        mass_fractions: f,
                        ..
                    },
                ) => {
                    let total = *mass_kg + m;
                    if total > 0.0 {
                        let keys: std::collections::BTreeSet<String> =
                            mass_fractions.keys().chain(f.keys()).cloned().collect();
                        let mut next = BTreeMap::new();
                        for k in keys {
                            let a = mass_fractions.get(&k).copied().unwrap_or(0.0) * *mass_kg;
                            let b = f.get(&k).copied().unwrap_or(0.0) * m;
                            next.insert(k, (a + b) / total);
                        }
                        *mass_fractions = next;
                    }
                    *mass_kg = total;
                }
                (None, c) => out.components.push(c.clone()),
                _ => return Err(Error::Input("component kinds differ")),
            }
        }
        out.nuclides = match (&self.nuclides, &other.nuclides) {
            (Some(a), Some(b)) => Some(Box::new(a.merged(b))),
            (a, b) => a.clone().or_else(|| b.clone()),
        };
        if out.coal_analysis != other.coal_analysis {
            out.coal_analysis = None;
        }
        if out.wood_analysis != other.wood_analysis {
            out.wood_analysis = None;
        }
        if out.ash_analysis != other.ash_analysis {
            out.ash_analysis = None;
        }
        if out.glass != other.glass {
            out.glass = None;
        }
        if out.lime != other.lime {
            out.lime = None;
        }
        if out.porcelain != other.porcelain {
            out.porcelain = None;
        }
        Ok(out)
    }

    /// NUC1d: the lot as an ore of a decay series: its uranium (or thorium)
    /// gets the natural nuclides, and every product at secular equilibrium
    /// (a deposit has no age). The products of the other elements are added to
    /// the components as free elements, so the components carry exactly the
    /// elements the nuclides do.
    pub fn with_series_nuclides(
        mut self,
        table: &crate::nuclear::NuclideTable,
        series: crate::nuclear::ore::OreSeries,
        elements: &ElementTable,
    ) -> Result<Self, Error> {
        use crate::nuclear::ore::{OreSeries, equilibrium_inventory};
        let parent = match series {
            OreSeries::Uranium => "U",
            OreSeries::Thorium => "Th",
        };
        let have = self
            .element_mol(elements)?
            .get(parent)
            .copied()
            .unwrap_or(0.0);
        if have <= 0.0 {
            return Err(Error::Input(
                "an ore lot without its series' parent element",
            ));
        }
        let inv =
            equilibrium_inventory(table, series, have).map_err(|e| Error::Data(e.to_string()))?;
        for symbol in crate::nuclear::ore::SERIES_ELEMENTS {
            if symbol == parent {
                continue;
            }
            let mol = inv.element_mol(table, symbol);
            if mol > 0.0 {
                self.components.push(Component::Chemical {
                    record: format!("element.{}", symbol.to_lowercase()),
                    formula: symbol.to_string(),
                    phase: if matches!(symbol, "Rn" | "He") {
                        "g"
                    } else {
                        "s"
                    }
                    .to_string(),
                    mol,
                });
            }
        }
        self.nuclides = Some(Box::new(inv));
        Ok(self)
    }

    /// NUC1d: lets the lot's nuclides decay with a prepared propagator and moves
    /// the chemical components with them: the elements that lose atoms lose
    /// them from the chemicals that carry them (in proportion to the atoms),
    /// the elements that gain atoms (and the helium of the alpha decay) are
    /// added as free elements. Returns the change of each element, mol (the
    /// transmutation the caller must put in its element account: decay keeps
    /// the mass numbers, not the elements). A lot without nuclides does not
    /// change.
    pub fn decay(
        &mut self,
        table: &crate::nuclear::NuclideTable,
        propagator: &crate::nuclear::DecayPropagator,
        elements: &ElementTable,
    ) -> Result<BTreeMap<String, f64>, Error> {
        let Some(inv) = self.nuclides.as_ref() else {
            return Ok(BTreeMap::new());
        };
        let nuclear = |e: crate::nuclear::NuclearError| Error::Data(e.to_string());
        let symbols = crate::nuclear::ore::SERIES_ELEMENTS;
        let before: Vec<f64> = symbols.iter().map(|s| inv.element_mol(table, s)).collect();
        let mut next = inv.clone();
        next.decay_with(table, propagator).map_err(nuclear)?;
        // Plan the change on a copy so a failure leaves the lot as it was.
        let mut components = self.components.clone();
        let mut change = BTreeMap::new();
        for (symbol, was) in symbols.iter().zip(&before) {
            let delta = next.element_mol(table, symbol) - was;
            if delta == 0.0 {
                continue;
            }
            if delta < 0.0 {
                let mut carriers = Vec::new();
                let mut total = 0.0;
                for (i, c) in components.iter().enumerate() {
                    if let Component::Chemical { formula, mol, .. } = c {
                        let f = Formula::parse(formula, elements)
                            .map_err(|e| Error::Data(e.to_string()))?;
                        let count = f
                            .composition()
                            .iter()
                            .find(|(e, _)| e.as_str() == *symbol)
                            .map_or(0.0, |(_, a)| f64::from(*a));
                        if count > 0.0 && *mol > 0.0 {
                            carriers.push((i, f));
                            total += count * mol;
                        }
                    }
                }
                let lost = -delta;
                if lost > total * (1.0 + 1e-9) + 1e-30 {
                    return Err(Error::Input("decay of an element the components lack"));
                }
                let share = if total > 0.0 {
                    (lost / total).min(1.0)
                } else {
                    0.0
                };
                // The atoms of the other elements a chemical leaves behind stay
                // in the lot as free atoms (decay changes only the series).
                let mut left_behind: BTreeMap<String, f64> = BTreeMap::new();
                for (i, f) in carriers {
                    if let Component::Chemical { mol, .. } = &mut components[i] {
                        let gone = *mol * share;
                        for (e, a) in f.composition() {
                            if !crate::nuclear::ore::SERIES_ELEMENTS.contains(&e.as_str()) {
                                *left_behind.entry(e.clone()).or_insert(0.0) +=
                                    f64::from(*a) * gone;
                            }
                        }
                        *mol -= gone;
                    }
                }
                for (e, n) in left_behind {
                    let record = format!("element.{}", e.to_lowercase());
                    let slot = components.iter_mut().find(|c| {
                        matches!(c, Component::Chemical { record: r, formula, phase: p, .. }
                            if *r == record && *formula == e && p == "s")
                    });
                    match slot {
                        Some(Component::Chemical { mol, .. }) => *mol += n,
                        _ => components.push(Component::Chemical {
                            record,
                            formula: e,
                            phase: "s".to_string(),
                            mol: n,
                        }),
                    }
                }
                change.insert((*symbol).to_string(), -lost.min(total));
            } else {
                let record = format!("element.{}", symbol.to_lowercase());
                let phase = if matches!(*symbol, "Rn" | "He") {
                    "g"
                } else {
                    "s"
                };
                let slot = components.iter_mut().find(|c| {
                    matches!(c, Component::Chemical { record: r, formula, phase: p, .. }
                        if *r == record && formula == symbol && p == phase)
                });
                match slot {
                    Some(Component::Chemical { mol, .. }) => *mol += delta,
                    _ => components.push(Component::Chemical {
                        record,
                        formula: (*symbol).to_string(),
                        phase: phase.to_string(),
                        mol: delta,
                    }),
                }
                change.insert((*symbol).to_string(), delta);
            }
        }
        self.components = components;
        self.nuclides = Some(next);
        Ok(change)
    }

    /// ENV2: takes `fraction` (0 to 1) of the lot's Rn-222 out of it, in whole
    /// atoms, from the nuclides and from the radon of the components together.
    /// Returns the atoms taken (0 when the lot holds no radon). The caller puts
    /// the atoms where they go; the lot's other nuclides and the Rn-220 stay.
    pub fn take_radon(
        &mut self,
        table: &crate::nuclear::NuclideTable,
        fraction: f64,
    ) -> Result<u128, Error> {
        const AVOGADRO: f64 = 6.022_140_76e23;
        if !(fraction.is_finite() && (0.0..=1.0).contains(&fraction)) {
            return Err(Error::Input("radon share outside 0 to 1"));
        }
        let Some(inv) = self.nuclides.as_ref() else {
            return Ok(0);
        };
        let have = inv.amount("Rn-222");
        let carried: f64 = self
            .components
            .iter()
            .filter_map(|c| match c {
                Component::Chemical { formula, mol, .. } if formula == "Rn" => Some(*mol),
                _ => None,
            })
            .sum();
        // The nuclides are the account of the radon-222; the components hold the
        // element (all its isotopes) and may differ from them by a few atoms, so
        // the atoms come from the nuclides and the components lose what they have.
        let atoms = (have * fraction * AVOGADRO).floor();
        if atoms < 1.0 {
            return Ok(0);
        }
        let mol = (atoms / AVOGADRO).min(have);
        // The components lose in proportion where they hold less than the nuclides.
        let mut left = mol * (carried / have).min(1.0);
        let mut inventory = inv.clone();
        inventory
            .take(table, "Rn-222", mol)
            .map_err(|e| Error::Data(e.to_string()))?;
        for c in &mut self.components {
            if let Component::Chemical { formula, mol, .. } = c
                && formula == "Rn"
                && left > 0.0
            {
                let t = mol.min(left);
                *mol -= t;
                left -= t;
            }
        }
        self.components.retain(|c| {
            !matches!(c, Component::Chemical { formula, mol, .. } if formula == "Rn" && *mol <= 0.0)
        });
        self.nuclides = Some(inventory);
        Ok(atoms as u128)
    }

    /// Amount of one metallurgy species in the lot (mol).
    pub fn phase_mol(&self, species: Species) -> f64 {
        self.components
            .iter()
            .filter_map(|c| match c {
                Component::Phase { species: s, mol } if *s == species => Some(*mol),
                _ => None,
            })
            .sum()
    }
}

fn atomic(elements: &ElementTable, symbol: &str) -> Result<f64, Error> {
    molar_mass(symbol, elements)
}

/// kg/mol of a formula (for callers outside the metallurgy module).
pub fn species_molar_mass_formula(formula: &str, elements: &ElementTable) -> Result<f64, Error> {
    molar_mass(formula, elements)
}

pub(crate) fn molar_mass(formula: &str, elements: &ElementTable) -> Result<f64, Error> {
    let f = Formula::parse(formula, elements).map_err(|e| Error::Data(e.to_string()))?;
    match f.molar_mass(elements) {
        Ok(m) => Ok(m.0),
        Err(crate::formula::MolarMassError::UndefinedAtomicWeight(_)) => {
            // NUC1d: the elements of the natural decay series that have no
            // standard atomic weight are given the mass number of the
            // series' principal nuclide [simplification: the lot's mass is
            // a size, not an account; the nuclides carry the exact masses].
            let mut g = 0.0;
            for (symbol, count) in f.composition() {
                let weight = elements
                    .get(symbol)
                    .and_then(|e| e.atomic_weight)
                    .or_else(|| series_conventional_weight(symbol))
                    .ok_or_else(|| {
                        Error::Data(format!("standard atomic weight is undefined for {symbol}"))
                    })?;
                g += weight * f64::from(*count);
            }
            Ok(g * 0.001)
        }
        Err(e) => Err(Error::Data(e.to_string())),
    }
}

/// g/mol of the series elements without a standard atomic weight: the mass
/// number of the principal nuclide of the natural series.
fn series_conventional_weight(symbol: &str) -> Option<f64> {
    Some(match symbol {
        "Po" => 210.0,
        "At" => 218.0,
        "Rn" => 222.0,
        "Fr" => 223.0,
        "Ra" => 226.0,
        "Ac" => 227.0,
        "Pa" => 231.0,
        _ => return None,
    })
}

/// kg/mol of a metallurgy species (nonstoichiometric wustite included).
pub fn species_molar_mass(species: Species, elements: &ElementTable) -> Result<f64, Error> {
    let mut kg = 0.0;
    for (e, a) in species.composition() {
        kg += a * atomic(elements, e)?;
    }
    Ok(kg)
}
