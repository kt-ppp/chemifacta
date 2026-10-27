//! Replaceable scenario data. Hidden inventories never cross the display API.
use chemifacta_lab::*;

pub const SCENARIO_ID: &str = "free-bench-v1";

pub struct ContainerDefinition {
    pub id: &'static str,
    pub label: &'static str,
    pub role: &'static str,
    pub vessel: Vessel,
}

pub struct Scenario {
    pub containers: Vec<ContainerDefinition>,
    pub instruments: Vec<(&'static str, &'static str, Instrument)>,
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
        bench.heaters.insert(
            "heater-1".into(),
            Heater {
                maximum_power_w: 100.0,
                vessel: None,
                power_w: 0.0,
                evaporation_fraction: 0.0,
            },
        );
        bench
    }
}

/// Volumes, stock concentrations and apparatus errors are scenario assumptions.
/// Unknowns use opaque IDs; even replay JSON contains no hidden composition.
pub fn free_bench() -> Scenario {
    let stocks = [
        (
            "silver",
            "硝酸銀水溶液 / AgNO₃",
            Some(("Ag+", "NO3-")),
            0.01,
        ),
        ("salt", "食塩水 / NaCl", Some(("Na+", "Cl-")), 0.01),
        ("acid", "塩酸 / HCl", Some(("H+", "Cl-")), 0.01),
        (
            "base",
            "水酸化ナトリウム / NaOH",
            Some(("Na+", "OH-")),
            0.01,
        ),
        ("water", "純水 / H₂O", None, 0.0),
        ("unknown-a", "未知試料 A", Some(("Na+", "Cl-")), 0.006),
        ("unknown-b", "未知試料 B", Some(("H+", "Cl-")), 0.004),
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
        ("beaker-1", "ビーカー 1"),
        ("beaker-2", "ビーカー 2"),
        ("beaker-3", "ビーカー 3"),
        ("filter-paper", "ろ紙 / 捕集物"),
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
        ("balance", "秤", InstrumentKind::Balance, 0.00001, 0.000005),
        (
            "thermometer",
            "温度計",
            InstrumentKind::Thermometer,
            0.1,
            0.05,
        ),
        ("ph-meter", "pH 計", InstrumentKind::PhMeter, 0.01, 0.01),
        (
            "volume-meter",
            "体積計",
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
        containers,
        instruments,
    }
}
