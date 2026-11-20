//! Replaceable scenario data. Hidden inventories never cross the display API.
use chemifacta_lab::*;

pub const SCENARIO_ID: &str = "free-bench-v1";
pub const SALT_LAKE_ID: &str = "salt-lake-v1";
pub const SANDBOX_LAB_ID: &str = "sandbox-lab-v1";

#[derive(Clone)]
pub struct ContainerDefinition {
    pub id: &'static str,
    pub label: &'static str,
    pub role: &'static str,
    pub vessel: Vessel,
}

#[derive(Clone)]
pub struct Scenario {
    pub id: &'static str,
    pub containers: Vec<ContainerDefinition>,
    pub instruments: Vec<(&'static str, &'static str, Instrument)>,
    pub heaters: std::collections::BTreeMap<String, Heater>,
}

impl Scenario {
    pub fn bench(&self) -> Bench {
        let mut bench = Bench::default();
        for definition in &self.containers {
            bench
                .vessels
                .insert(definition.id.into(), definition.vessel.clone());
        }
        for (id, _, instrument) in &self.instruments {
            bench.instruments.insert((*id).into(), instrument.clone());
        }
        bench.heaters = self.heaters.clone();
        bench
    }

    pub fn laboratory(&self, seed: u64) -> Result<Lab, LabError> {
        // Preserve the byte-for-byte legacy replay initial state. External
        // custody exists only in the new sandbox scenario.
        if self.id != SANDBOX_LAB_ID {
            return if self.id == SALT_LAKE_ID {
                salt_lake::laboratory(seed)
            } else {
                Lab::new(self.bench(), seed)
            };
        }
        let mut bench = self.bench();
        // External custody account: submitted material remains conserved but
        // cannot be selected or transferred back by the player.
        let mut spec = chemifacta_lab::VesselSpec::beaker(1e6);
        spec.maximum_temperature_k = 2000.0;
        spec.ambient_conductance_w_per_k = 0.0;
        bench
            .vessels
            .insert("__delivered__".into(), chemifacta_lab::Vessel::empty(spec));
        let mut lab = if self.id == SALT_LAKE_ID || self.id == SANDBOX_LAB_ID {
            Lab::new_brine(bench, seed)?
        } else {
            Lab::new(bench, seed)?
        };
        if self.id == SALT_LAKE_ID || self.id == SANDBOX_LAB_ID {
            let steps = salt_lake::laboratory(seed)?.record().steps;
            let extra_settings = steps
                .iter()
                .find_map(|s| match &s.operation {
                    Operation::ConfigureEquilibrium { vessel, settings }
                        if vessel == "unknown-a" =>
                    {
                        Some(settings.clone())
                    }
                    _ => None,
                })
                .ok_or_else(|| LabError::Invalid("sandbox sample configuration".into()))?;
            for step in steps {
                lab.execute(step.operation)?;
            }
            for c in self
                .containers
                .iter()
                .filter(|c| c.id.starts_with("unknown-") && c.id != "unknown-a")
            {
                lab.execute(Operation::ConfigureEquilibrium {
                    vessel: c.id.into(),
                    settings: extra_settings.clone(),
                })?;
            }
        }
        Ok(lab)
    }
}

pub fn load(id: &str) -> Result<Scenario, LabError> {
    match id {
        SCENARIO_ID => Ok(free_bench()),
        SALT_LAKE_ID => salt_lake_scenario(),
        SANDBOX_LAB_ID => {
            let mut scenario = salt_lake_scenario()?;
            scenario.id = SANDBOX_LAB_ID;
            let config = chemifacta_economy::EconomyConfig::bundled()
                .map_err(|_| LabError::Invalid("sandbox stock settings".into()))?;
            let sample = scenario
                .containers
                .iter()
                .find(|c| c.id == "unknown-a")
                .ok_or_else(|| LabError::Invalid("sandbox sample".into()))?
                .vessel
                .clone();
            for (id, label) in [
                (
                    "unknown-b",
                    crate::translation::source("RUST_LAB_SAMPLE_BRINE_B"),
                ),
                (
                    "unknown-c",
                    crate::translation::source("RUST_LAB_SAMPLE_BRINE_C"),
                ),
                (
                    "unknown-d",
                    crate::translation::source("RUST_LAB_SAMPLE_BRINE_D"),
                ),
                (
                    "unknown-e",
                    crate::translation::source("RUST_LAB_SAMPLE_BRINE_E"),
                ),
                (
                    "unknown-f",
                    crate::translation::source("RUST_LAB_SAMPLE_BRINE_F"),
                ),
                (
                    "unknown-g",
                    crate::translation::source("RUST_LAB_SAMPLE_BRINE_G"),
                ),
                (
                    "unknown-h",
                    crate::translation::source("RUST_LAB_SAMPLE_BRINE_H"),
                ),
                (
                    "unknown-i",
                    crate::translation::source("RUST_LAB_SAMPLE_BRINE_I"),
                ),
                (
                    "unknown-j",
                    crate::translation::source("RUST_LAB_SAMPLE_BRINE_J"),
                ),
            ]
            .into_iter()
            .take(config.lab_sample_count as usize - 1)
            {
                scenario.containers.push(ContainerDefinition {
                    id,
                    label,
                    role: "reagent",
                    vessel: sample.clone(),
                });
            }
            Ok(scenario)
        }
        _ => Err(LabError::Invalid("scenario".into())),
    }
}

fn salt_lake_scenario() -> Result<Scenario, LabError> {
    let bench = salt_lake::bench()?;
    let definitions = [
        (
            "unknown-a",
            crate::translation::source("RUST_LAB_SAMPLE_BRINE_A"),
            "reagent",
        ),
        (
            "barium-chloride",
            crate::translation::source("RUST_LAB_REAGENT_BARIUM_CHLORIDE"),
            "reagent",
        ),
        (
            "sodium-carbonate",
            crate::translation::source("RUST_LAB_REAGENT_SODIUM_CARBONATE"),
            "reagent",
        ),
        (
            "sodium-hydroxide",
            crate::translation::source("RUST_LAB_REAGENT_SODIUM_HYDROXIDE_SOLUTION"),
            "reagent",
        ),
        (
            "silver-nitrate",
            crate::translation::source("RUST_LAB_REAGENT_SILVER_NITRATE"),
            "reagent",
        ),
        (
            "saturated-brine",
            crate::translation::source("RUST_LAB_REAGENT_SATURATED_BRINE"),
            "reagent",
        ),
        (
            "water",
            crate::translation::source("RUST_LAB_REAGENT_WATER"),
            "reagent",
        ),
        (
            "beaker",
            crate::translation::source("RUST_LAB_VESSEL_BEAKER"),
            "bench",
        ),
        (
            "filtrate",
            crate::translation::source("RUST_LAB_VESSEL_FILTRATE"),
            "bench",
        ),
        (
            "waste",
            crate::translation::source("RUST_LAB_VESSEL_WASTE"),
            "bench",
        ),
        (
            "test-a",
            crate::translation::source("RUST_LAB_VESSEL_TEST_A"),
            "bench",
        ),
        (
            "test-b",
            crate::translation::source("RUST_LAB_VESSEL_TEST_B"),
            "bench",
        ),
        (
            "test-c",
            crate::translation::source("RUST_LAB_VESSEL_TEST_C"),
            "bench",
        ),
        (
            "paper",
            crate::translation::source("RUST_LAB_VESSEL_FILTER"),
            "paper",
        ),
        (
            "gypsum-paper",
            crate::translation::source("RUST_LAB_VESSEL_SPARE_FILTER"),
            "paper",
        ),
    ];
    Ok(Scenario {
        id: SALT_LAKE_ID,
        containers: definitions
            .into_iter()
            .map(|(id, label, role)| ContainerDefinition {
                id,
                label,
                role,
                vessel: bench.vessels[id].clone(),
            })
            .collect(),
        instruments: vec![(
            "balance",
            crate::translation::source("RUST_LAB_INSTRUMENT_BALANCE"),
            bench.instruments["balance"].clone(),
        )],
        heaters: bench.heaters,
    })
}

fn free_heaters() -> std::collections::BTreeMap<String, Heater> {
    std::collections::BTreeMap::from([(
        "heater-1".into(),
        Heater {
            maximum_power_w: 100.0,
            vessel: None,
            power_w: 0.0,
            evaporation_fraction: 0.0,
        },
    )])
}

/// Volumes, stock concentrations and apparatus errors are scenario assumptions.
/// Unknowns use opaque IDs; even replay JSON contains no hidden composition.
pub fn free_bench() -> Scenario {
    let stocks = [
        (
            "silver",
            crate::translation::source("RUST_LAB_REAGENT_SILVER_NITRATE"),
            Some(("Ag+", "NO3-")),
            0.01,
        ),
        (
            "salt",
            crate::translation::source("RUST_LAB_REAGENT_SALT"),
            Some(("Na+", "Cl-")),
            0.01,
        ),
        (
            "acid",
            crate::translation::source("RUST_LAB_REAGENT_ACID"),
            Some(("H+", "Cl-")),
            0.01,
        ),
        (
            "base",
            crate::translation::source("RUST_LAB_REAGENT_SODIUM_HYDROXIDE"),
            Some(("Na+", "OH-")),
            0.01,
        ),
        (
            "water",
            crate::translation::source("RUST_LAB_REAGENT_WATER"),
            None,
            0.0,
        ),
        (
            "unknown-a",
            crate::translation::source("RUST_LAB_SAMPLE_UNKNOWN_A"),
            Some(("Na+", "Cl-")),
            0.006,
        ),
        (
            "unknown-b",
            crate::translation::source("RUST_LAB_SAMPLE_UNKNOWN_B"),
            Some(("H+", "Cl-")),
            0.004,
        ),
    ];
    let mut containers = Vec::new();
    for (id, label, ions, concentration_mol_l) in stocks {
        let mut vessel = Vessel::empty(VesselSpec::beaker(0.001));
        vessel.spec.kind = VesselKind::ReagentBottle;
        vessel.inventory.push(ChemicalAmount {
            formula: "H2O".into(),
            phase: Phase::Liquid,
            mol: 0.5 / 0.018015,
        });
        if let Some((cation, anion)) = ions {
            for formula in [cation, anion] {
                vessel.inventory.push(ChemicalAmount {
                    formula: formula.into(),
                    phase: Phase::Aqueous,
                    mol: concentration_mol_l * 0.5,
                });
            }
        }
        containers.push(ContainerDefinition {
            id,
            label,
            role: "reagent",
            vessel,
        });
    }
    for (id, label) in [
        (
            "beaker-1",
            crate::translation::source("RUST_LAB_VESSEL_BEAKER_ONE"),
        ),
        (
            "beaker-2",
            crate::translation::source("RUST_LAB_VESSEL_BEAKER_TWO"),
        ),
        (
            "beaker-3",
            crate::translation::source("RUST_LAB_VESSEL_BEAKER_THREE"),
        ),
        (
            "filter-paper",
            crate::translation::source("RUST_LAB_VESSEL_FILTER"),
        ),
    ] {
        let mut vessel = Vessel::empty(VesselSpec::beaker(0.00025));
        let role = if id == "filter-paper" {
            vessel.spec.kind = VesselKind::FilterPaper;
            vessel.spec.material = Material::Paper;
            "paper"
        } else {
            "bench"
        };
        containers.push(ContainerDefinition {
            id,
            label,
            role,
            vessel,
        });
    }
    let instruments = [
        (
            "balance",
            crate::translation::source("RUST_LAB_INSTRUMENT_BALANCE"),
            InstrumentKind::Balance,
            0.00001,
            0.000005,
        ),
        (
            "thermometer",
            crate::translation::source("RUST_LAB_INSTRUMENT_THERMOMETER"),
            InstrumentKind::Thermometer,
            0.1,
            0.05,
        ),
        (
            "ph-meter",
            crate::translation::source("RUST_LAB_INSTRUMENT_PH"),
            InstrumentKind::PhMeter,
            0.01,
            0.01,
        ),
        (
            "volume-meter",
            crate::translation::source("RUST_LAB_INSTRUMENT_VOLUME"),
            InstrumentKind::Volume,
            0.000001,
            0.0000005,
        ),
    ]
    .into_iter()
    .map(|(id, label, kind, resolution, random_half_width)| {
        (
            id,
            label,
            Instrument {
                kind,
                resolution,
                random_half_width,
                systematic_bias: 0.0,
                calibration: Calibration::Calibrated,
                uncalibrated_bias: 0.3,
            },
        )
    })
    .collect();
    Scenario {
        id: SCENARIO_ID,
        containers,
        instruments,
        heaters: free_heaters(),
    }
}
