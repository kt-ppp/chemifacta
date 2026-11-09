use serde::{Deserialize, Serialize};

use crate::{Grams, LogisticsError, ceil, require};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TransportMode {
    Road,
    Rail,
    Waterway,
    Pipeline,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CargoState {
    BulkSolid,
    BaggedSolid,
    Liquid,
    CorrosiveLiquid,
    Gas,
    PressurizedGas,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Container {
    Bulk,
    Sack,
    Barrel,
    LinedTank,
    GasVessel,
    PressureVessel,
    Pipe,
    LinedPipe,
    PressurePipe,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CargoDefinition {
    pub id: String,
    pub state: CargoState,
    pub corrosive: bool,
    /// Required operating conditions; phase stability is supplied by chemistry.
    pub temperature_mk: u32,
    pub pressure_pa: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModeDefinition {
    pub mode: TransportMode,
    pub speed_m_per_hour: u32,
    /// Shared both directions, before container load factors.
    pub capacity_grams_per_day: u64,
    pub construction_microcredits_per_m: u64,
    pub cost_microcredits_per_kg_km: u64,
    pub energy_joules_per_kg_km: u64,
    pub energy_source: String,
    pub max_grade_ppm: u32,
    /// Per unit grade: factor = 1 + grade * coefficient.
    pub grade_cost_coefficient: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransportRule {
    pub state: CargoState,
    pub modes: Vec<TransportMode>,
    pub container: Container,
    pub corrosion_protected: bool,
    pub min_temperature_mk: u32,
    pub max_temperature_mk: u32,
    pub max_pressure_pa: u32,
    pub load_factor_ppm: u32,
    /// Recoverable handling residue, not destroyed material; zero by default.
    pub loss_ppm_per_km: u32,
}

impl TransportRule {
    /// Nominal infrastructure load of `amount` in this container (cargo mass /
    /// load factor, rounded up), exactly as on an M11 route leg.
    pub fn nominal_load(&self, amount: Grams) -> Result<Grams, LogisticsError> {
        Ok(Grams(ceil(
            u128::from(amount.0) * 1_000_000,
            u128::from(self.load_factor_ppm),
        )?))
    }
    /// Recoverable handling residue over `length_mm`, exactly as on an M11 leg.
    pub fn handling_residue(&self, amount: Grams, length_mm: u64) -> Result<Grams, LogisticsError> {
        Ok(Grams(
            ceil(
                u128::from(amount.0) * u128::from(length_mm) * u128::from(self.loss_ppm_per_km),
                1_000_000_000_000,
            )?
            .min(amount.0),
        ))
    }
}

/// Why no container can carry a cargo on a mode (first failing rule check,
/// in the order of `Catalog::compatible_rules`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Incompatibility {
    /// No container rule exists for this cargo state on this mode.
    NoContainer,
    /// Only containers without corrosion protection exist (e.g. barrels).
    Corrosive,
    Temperature,
    Pressure,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Catalog {
    pub provenance: String,
    pub modes: Vec<ModeDefinition>,
    pub rules: Vec<TransportRule>,
    pub cargo: Vec<CargoDefinition>,
}

impl Catalog {
    pub fn bundled() -> Result<Self, LogisticsError> {
        Self::from_toml(include_str!("../../../data/logistics/transport.toml"))
    }
    pub fn from_toml(input: &str) -> Result<Self, LogisticsError> {
        let mut data: Self =
            toml::from_str(input).map_err(|e| LogisticsError::Invalid(e.to_string()))?;
        data.canonicalize()?;
        Ok(data)
    }
    pub(crate) fn canonicalize(&mut self) -> Result<(), LogisticsError> {
        use std::collections::BTreeSet;
        require(!self.provenance.is_empty(), "missing model provenance")?;
        require(
            !self.modes.is_empty() && !self.rules.is_empty() && !self.cargo.is_empty(),
            "empty catalog",
        )?;
        let mut modes = BTreeSet::new();
        for m in &self.modes {
            require(modes.insert(m.mode), "duplicate mode")?;
            require(
                m.speed_m_per_hour > 0
                    && m.speed_m_per_hour <= 1_000_000
                    && m.capacity_grams_per_day > 0
                    && m.capacity_grams_per_day <= 1_000_000_000_000_000
                    && m.max_grade_ppm <= 1_000_000
                    && m.grade_cost_coefficient <= 1000
                    && !m.energy_source.is_empty(),
                "mode range",
            )?;
            for rate in [
                m.construction_microcredits_per_m,
                m.cost_microcredits_per_kg_km,
                m.energy_joules_per_kg_km,
            ] {
                require(rate > 0 && rate <= 1_000_000_000, "mode rate range")?;
            }
        }
        let mut keys = BTreeSet::new();
        for r in &mut self.rules {
            require(
                !r.modes.is_empty()
                    && r.load_factor_ppm > 0
                    && r.load_factor_ppm <= 1_000_000
                    && r.loss_ppm_per_km <= 1_000_000
                    && r.min_temperature_mk > 0
                    && r.min_temperature_mk <= r.max_temperature_mk
                    && r.max_pressure_pa > 0,
                "transport rule range",
            )?;
            r.modes.sort();
            for &mode in &r.modes {
                require(
                    modes.contains(&mode) && keys.insert((r.state, mode, r.container)),
                    "duplicate rule or unknown mode",
                )?;
                require(
                    (mode == TransportMode::Pipeline)
                        == matches!(
                            r.container,
                            Container::Pipe | Container::LinedPipe | Container::PressurePipe
                        ),
                    "container/mode mismatch",
                )?;
            }
        }
        let mut ids = BTreeSet::new();
        for c in &self.cargo {
            require(
                !c.id.is_empty()
                    && c.id.len() <= 128
                    && ids.insert(c.id.clone())
                    && c.temperature_mk > 0
                    && c.pressure_pa > 0,
                "cargo identifiers/conditions",
            )?;
            require(
                c.state != CargoState::CorrosiveLiquid || c.corrosive,
                "corrosive liquid flag",
            )?;
        }
        self.modes.sort_by_key(|m| m.mode);
        self.rules.sort_by_key(|r| (r.state, r.container));
        self.cargo.sort_by(|a, b| a.id.cmp(&b.id));
        Ok(())
    }
    pub fn cargo(&self, id: &str) -> Result<&CargoDefinition, LogisticsError> {
        self.cargo
            .iter()
            .find(|c| c.id == id)
            .ok_or(LogisticsError::Missing("cargo"))
    }
    pub fn mode(&self, mode: TransportMode) -> Result<&ModeDefinition, LogisticsError> {
        self.modes
            .iter()
            .find(|m| m.mode == mode)
            .ok_or(LogisticsError::Missing("mode"))
    }
    /// `None` when at least one compatible container exists; otherwise the
    /// rule check that excluded every container for this state and mode.
    pub fn incompatibility(
        &self,
        cargo: &CargoDefinition,
        mode: TransportMode,
    ) -> Option<Incompatibility> {
        if self.compatible_rules(cargo, mode).next().is_some() {
            return None;
        }
        let candidates: Vec<_> = self
            .rules
            .iter()
            .filter(|r| r.state == cargo.state && r.modes.contains(&mode))
            .collect();
        if candidates.is_empty() {
            return Some(Incompatibility::NoContainer);
        }
        let protected: Vec<_> = candidates
            .into_iter()
            .filter(|r| !cargo.corrosive || r.corrosion_protected)
            .collect();
        if protected.is_empty() {
            return Some(Incompatibility::Corrosive);
        }
        if !protected
            .iter()
            .any(|r| (r.min_temperature_mk..=r.max_temperature_mk).contains(&cargo.temperature_mk))
        {
            return Some(Incompatibility::Temperature);
        }
        Some(Incompatibility::Pressure)
    }
    pub fn compatible_rules<'a>(
        &'a self,
        cargo: &'a CargoDefinition,
        mode: TransportMode,
    ) -> impl Iterator<Item = &'a TransportRule> + 'a {
        self.rules.iter().filter(move |r| {
            r.state == cargo.state
                && r.modes.contains(&mode)
                && (!cargo.corrosive || r.corrosion_protected)
                && (r.min_temperature_mk..=r.max_temperature_mk).contains(&cargo.temperature_mk)
                && cargo.pressure_pa <= r.max_pressure_pa
        })
    }
}
