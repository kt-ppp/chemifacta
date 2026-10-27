//! Data-driven requests, backend submission inventory, and public client assays.
//! Only [`ChallengeSession::player_view`] and returned [`InspectionReport`] are
//! presentation data. Serializing a session creates a backend-only save archive.
#![forbid(unsafe_code)]

mod assay;
mod definition;
mod notebook;
mod quality;

use chemifacta_core::{element::ElementTable, formula::Formula};
use chemifacta_lab::{ChemicalAmount, Phase, Vessel};
use chemifacta_research::{ClaimId, KnowledgeStage, Notebook};
use serde::{Deserialize, Deserializer, Serialize, de::Error};
use thiserror::Error;

pub use assay::*;
pub use definition::*;
pub use notebook::*;
pub use quality::*;

#[derive(Debug, Error)]
pub enum ChallengeError {
    #[error("invalid challenge data: {0}")]
    Invalid(String),
    #[error("invalid challenge TOML: {0}")]
    Toml(#[from] toml::de::Error),
    #[error("invalid notebook evidence: {0}")]
    Research(#[from] chemifacta_research::ResearchError),
    #[error("submission must contain only dry solids or water-free residues")]
    NotDrySolid,
    #[error("submission contains no solid material")]
    EmptySubmission,
}

fn require(condition: bool, message: &str) -> Result<(), ChallengeError> {
    if condition {
        Ok(())
    } else {
        Err(ChallengeError::Invalid(message.into()))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InspectionValue {
    pub value: f64,
    pub resolution: f64,
    pub standard_uncertainty: f64,
    /// A conservative error bound, not a confidence interval.
    pub maximum_error: f64,
}

impl InspectionValue {
    pub fn validate(&self) -> Result<(), ChallengeError> {
        require(
            self.value.is_finite()
                && self.resolution.is_finite()
                && self.resolution > 0.0
                && self.standard_uncertainty.is_finite()
                && self.standard_uncertainty >= 0.0
                && self.maximum_error.is_finite()
                && self.maximum_error >= self.standard_uncertainty
                && (self.value - self.maximum_error).is_finite()
                && (self.value + self.maximum_error).is_finite(),
            "invalid public inspection measurement",
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FailureReason {
    MeasuredMassBelowMinimum,
    MeasuredNaclFractionBelowMinimum,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RewardGrant {
    pub credited_funds: u64,
    pub total_funds: u64,
    pub knowledge_stage: Option<KnowledgeStage>,
}

/// No inventory, true purity/mass, RNG state, or model diagnostics.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InspectionReport {
    pub attempt: u64,
    /// Public assay target from the request; not inferred sample composition.
    pub component: String,
    pub mass_kg: InspectionValue,
    /// M6-compatible name: purity inferred by the configured client assay.
    pub nacl_mass_fraction: InspectionValue,
    pub quality_findings: Vec<QualityFinding>,
    pub passed: bool,
    pub reasons: Vec<FailureReason>,
    pub reward: RewardGrant,
}

impl InspectionReport {
    pub fn validate(&self) -> Result<(), ChallengeError> {
        self.mass_kg.validate()?;
        self.nacl_mass_fraction.validate()?;
        for (index, finding) in self.quality_findings.iter().enumerate() {
            require(
                !self.quality_findings[..index].contains(finding),
                "duplicate quality finding",
            )?;
        }
        require(
            self.attempt > 0
                && !self.component.trim().is_empty()
                && self.passed == self.reasons.is_empty()
                && self.reward.credited_funds <= self.reward.total_funds
                && (self.passed || self.reward.credited_funds == 0),
            "invalid public inspection outcome",
        )?;
        for (index, reason) in self.reasons.iter().enumerate() {
            require(
                !self.reasons[..index].contains(reason),
                "duplicate failure reason",
            )?;
        }
        Ok(())
    }

    /// Player-facing explanations use only the reported values and public limits.
    pub fn failure_messages(&self, conditions: AcceptanceConditions) -> Vec<String> {
        self.reasons
            .iter()
            .map(|reason| match reason {
                FailureReason::MeasuredMassBelowMinimum => format!(
                    "提出量不足: 依頼主の測定値 {} kg（最大誤差 ±{} kg）、必要量 {} kg以上。",
                    self.mass_kg.value, self.mass_kg.maximum_error, conditions.minimum_mass_kg,
                ),
                FailureReason::MeasuredNaclFractionBelowMinimum => format!(
                    "{}純度不足: 依頼主の測定質量分率 {}（最大誤差 ±{}）、必要質量分率 {}以上。",
                    self.component,
                    self.nacl_mass_fraction.value,
                    self.nacl_mass_fraction.maximum_error,
                    conditions.minimum_nacl_mass_fraction,
                ),
            })
            .collect()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChallengeView {
    pub id: String,
    pub title: String,
    pub client: String,
    pub request: String,
    pub provisional_note: String,
    pub component: String,
    pub conditions: AcceptanceConditions,
    pub inspections: Vec<InspectionReport>,
    pub total_funds: u64,
    pub completed: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct NotebookSubmission {
    notebook: Notebook,
    claim: ClaimId,
}

/// Backend only: kept separately from the public inspection report.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Submission {
    inventory: Vec<ChemicalAmount>,
    notebook: Option<NotebookSubmission>,
    /// Backend-only readings used to calculate purity, never a public report.
    components: Vec<ClientComponentReading>,
    report: InspectionReport,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SessionData {
    schema_version: u32,
    definition: ChallengeDefinition,
    seed: u64,
    rng_state: u64,
    submissions: Vec<Submission>,
    total_funds: u64,
}

/// Backend save state. Never expose its serde representation to the UI.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(transparent)]
pub struct ChallengeSession {
    data: SessionData,
}

impl<'de> Deserialize<'de> for ChallengeSession {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let session = Self {
            data: SessionData::deserialize(deserializer)?,
        };
        session.validate().map_err(D::Error::custom)?;
        Ok(session)
    }
}

impl ChallengeSession {
    pub fn new(definition: ChallengeDefinition, seed: u64) -> Result<Self, ChallengeError> {
        definition.validate()?;
        Ok(Self {
            data: SessionData {
                schema_version: 1,
                definition,
                seed,
                rng_state: seed,
                submissions: Vec::new(),
                total_funds: 0,
            },
        })
    }

    /// Non-consuming client inspection: the caller retains the actual vessel.
    /// Repeated inspections cannot mint repeated rewards; rewards are cumulative
    /// entitlements. Non-dry submissions fail atomically, before RNG/history use.
    /// Aqueous species without free water are unassigned dry residue, not salts.
    pub fn submit(&mut self, material: &Vessel) -> Result<InspectionReport, ChallengeError> {
        self.submit_inventory(&material.inventory, None)
    }

    pub fn submit_with_notebook(
        &mut self,
        material: &Vessel,
        notebook: &Notebook,
        claim: ClaimId,
    ) -> Result<InspectionReport, ChallengeError> {
        self.submit_inventory(
            &material.inventory,
            Some(NotebookSubmission {
                notebook: notebook.clone(),
                claim,
            }),
        )
    }

    fn submit_inventory(
        &mut self,
        inventory: &[ChemicalAmount],
        notebook: Option<NotebookSubmission>,
    ) -> Result<InspectionReport, ChallengeError> {
        let (mass, fraction) = dry_mass_and_fraction(
            inventory,
            &self.data.definition.inspection.component_formula,
        )?;
        let stage = notebook
            .as_ref()
            .map(|e| assess_notebook(&e.notebook, e.claim).map(|a| a.assessment.stage))
            .transpose()?;
        let attempt = u64::try_from(self.data.submissions.len())
            .ok()
            .and_then(|n| n.checked_add(1))
            .ok_or_else(|| ChallengeError::Invalid("submission counter exhausted".into()))?;
        let mut rng = self.data.rng_state;
        // Mass first; assay components (if any) precede the final purity reading.
        let mass_kg = measure(mass, self.data.definition.inspection.mass_kg, &mut rng)?;
        let (nacl_mass_fraction, components) = match &self.data.definition.inspection.assay {
            AssayModel::DirectSolid => (
                measure(
                    fraction,
                    self.data.definition.inspection.nacl_mass_fraction,
                    &mut rng,
                )?,
                vec![],
            ),
            AssayModel::SaltConvention(settings) => assay::inspect_salt(
                inventory,
                mass,
                settings,
                self.data.definition.inspection.nacl_mass_fraction,
                &mut rng,
            )?,
        };
        let mut reasons = Vec::new();
        let conditions = self.data.definition.conditions;
        if mass_kg.value < conditions.minimum_mass_kg {
            reasons.push(FailureReason::MeasuredMassBelowMinimum);
        }
        if nacl_mass_fraction.value < conditions.minimum_nacl_mass_fraction {
            reasons.push(FailureReason::MeasuredNaclFractionBelowMinimum);
        }
        let passed = reasons.is_empty();
        let entitlement = if passed {
            let r = self.data.definition.rewards;
            match stage {
                Some(KnowledgeStage::Candidate) => r.candidate,
                Some(KnowledgeStage::Verified) => r.verified,
                Some(KnowledgeStage::Reproducible | KnowledgeStage::IndustrialEstablished) => {
                    r.reproducible
                }
                _ => r.accepted,
            }
        } else {
            0
        };
        let total_funds = self.data.total_funds.max(entitlement);
        let report = InspectionReport {
            attempt,
            component: self.data.definition.inspection.component_formula.clone(),
            mass_kg,
            nacl_mass_fraction,
            quality_findings: self
                .data
                .definition
                .inspection
                .quality
                .as_ref()
                .map(|settings| settings.inspect(inventory, mass))
                .transpose()?
                .unwrap_or_default(),
            passed,
            reasons,
            reward: RewardGrant {
                credited_funds: total_funds - self.data.total_funds,
                total_funds,
                knowledge_stage: stage,
            },
        };
        self.data.submissions.push(Submission {
            inventory: inventory.to_vec(),
            notebook,
            components,
            report: report.clone(),
        });
        self.data.rng_state = rng;
        self.data.total_funds = total_funds;
        Ok(report)
    }

    pub fn player_view(&self) -> ChallengeView {
        let d = &self.data.definition;
        ChallengeView {
            id: d.id.clone(),
            title: d.title.clone(),
            client: d.client.clone(),
            request: d.request.clone(),
            provisional_note: d.provisional_note.clone(),
            component: d.inspection.component_formula.clone(),
            conditions: d.conditions,
            inspections: self
                .data
                .submissions
                .iter()
                .map(|s| s.report.clone())
                .collect(),
            total_funds: self.data.total_funds,
            completed: self.data.submissions.iter().any(|s| s.report.passed),
        }
    }

    /// Recompute every inspection, evidence stage, reward, and final RNG state.
    /// Invalid saves are rejected; this is integrity validation, not anti-cheat.
    pub fn validate(&self) -> Result<(), ChallengeError> {
        require(self.data.schema_version == 1, "unsupported session schema")?;
        let mut replay = Self::new(self.data.definition.clone(), self.data.seed)?;
        for submission in &self.data.submissions {
            replay.submit_inventory(&submission.inventory, submission.notebook.clone())?;
            require(
                replay.data.submissions.last() == Some(submission),
                "stored inspection differs from replay",
            )?;
        }
        require(
            replay.data.rng_state == self.data.rng_state
                && replay.data.total_funds == self.data.total_funds,
            "stored reward or random state differs from replay",
        )
    }
}

fn dry_mass_and_fraction(
    inventory: &[ChemicalAmount],
    component_formula: &str,
) -> Result<(f64, f64), ChallengeError> {
    let elements = ElementTable::builtin().map_err(|e| ChallengeError::Invalid(e.to_string()))?;
    let target = Formula::parse(component_formula, &elements)
        .map_err(|e| ChallengeError::Invalid(e.to_string()))?;
    // Sort identities and amounts so input vector permutation cannot change sums.
    let mut amounts = inventory.iter().collect::<Vec<_>>();
    amounts.sort_by(|a, b| {
        a.formula
            .cmp(&b.formula)
            .then_with(|| a.mol.total_cmp(&b.mol))
    });
    let mut mass = 0.0;
    let mut component_mass = 0.0;
    for amount in amounts {
        require(
            amount.mol.is_finite() && amount.mol >= 0.0,
            "invalid submitted amount",
        )?;
        let formula = Formula::parse(&amount.formula, &elements)
            .map_err(|e| ChallengeError::Invalid(e.to_string()))?;
        if amount.mol == 0.0 {
            continue;
        }
        if matches!(amount.phase, Phase::Liquid | Phase::Gas) {
            return Err(ChallengeError::NotDrySolid);
        }
        require(
            amount.phase != Phase::Solid || formula.charge_number() == 0,
            "charged species cannot be dry solids",
        )?;
        // Free water cannot be disguised by a solid phase flag. Crystal water in
        // hydrates remains part of the formula and contributes impurity mass.
        let composition = formula.composition();
        if composition.len() == 2
            && composition.get("H") == Some(&2)
            && composition.get("O") == Some(&1)
        {
            return Err(ChallengeError::NotDrySolid);
        }
        let molar_mass = formula
            .molar_mass(&elements)
            .map_err(|e| ChallengeError::Invalid(e.to_string()))?
            .0;
        let species_mass = amount.mol * molar_mass;
        require(species_mass.is_finite(), "submitted mass overflow")?;
        mass += species_mass;
        if amount.phase == Phase::Solid && formula == target {
            component_mass += species_mass;
        }
        require(
            mass.is_finite() && component_mass.is_finite(),
            "submitted mass overflow",
        )?;
    }
    if mass <= 0.0 {
        return Err(ChallengeError::EmptySubmission);
    }
    Ok((mass, component_mass / mass))
}

fn uniform(rng: &mut u64) -> f64 {
    *rng = rng.wrapping_add(0x9e3779b97f4a7c15);
    let mut x = *rng;
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d049bb133111eb);
    x ^= x >> 31;
    (x >> 11) as f64 / 9007199254740992.0
}

fn measure(
    truth: f64,
    model: ErrorModel,
    rng: &mut u64,
) -> Result<InspectionValue, ChallengeError> {
    let random = (2.0 * uniform(rng) - 1.0) * model.random_half_width;
    let value =
        ((truth + model.systematic_bias + random) / model.resolution).round() * model.resolution;
    let bound = model.maximum_error();
    require(
        value.is_finite() && (value - bound).is_finite() && (value + bound).is_finite(),
        "inspection numeric overflow",
    )?;
    Ok(InspectionValue {
        value,
        resolution: model.resolution,
        standard_uncertainty: model.standard_uncertainty(),
        maximum_error: bound,
    })
}
