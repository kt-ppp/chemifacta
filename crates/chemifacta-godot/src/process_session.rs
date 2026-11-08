//! M9 layout adapter. This is an explicitly calculated process model, never an
//! analytical measurement of an unknown LAB sample or calibrated plant data.
use std::collections::{BTreeMap, BTreeSet};
use std::thread::JoinHandle;

use chemifacta_core::{species::Phase, units::Temperature};
use chemifacta_process::{
    Dimensions, Flowsheet, MassFlow, MolarFlow, Node, ProcessModel, Scale, SolveOptions,
    SteadyState, Stream, Unit,
    assay::salt_assay,
    salt::{SaltSettings, reference_brine},
    stream::mix,
    unit::{Balance, Heater},
};
use chemifacta_research::{NotebookRecord, RecordMetadata};
use godot::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const MAX_JSON_BYTES: usize = 1024 * 1024;
const INTERNAL: &str = "__m9:";

pub(crate) struct DailyProduction {
    pub product: chemifacta_lab::Vessel,
    pub fuel_kg: f64,
    pub brine_kg: f64,
    pub water_kg: f64,
}
/// A worker must finish before its owning session (and this cdylib) goes away.
/// Dropping a bare JoinHandle detaches it, allowing code to execute after the
/// GDExtension library has been unloaded even though it uses no Godot objects.
struct SolveWorker {
    handle: Option<JoinHandle<Result<Value, String>>>,
}

impl SolveWorker {
    fn new(handle: JoinHandle<Result<Value, String>>) -> Self {
        Self {
            handle: Some(handle),
        }
    }

    fn is_finished(&self) -> bool {
        self.handle.as_ref().is_none_or(JoinHandle::is_finished)
    }

    fn join(mut self) -> Result<Value, String> {
        self.handle
            .take()
            .ok_or(crate::translation::source(
                "RUST_PROCESS_ERROR_HANDLE_MISSING",
            ))?
            .join()
            .map_err(|_| {
                crate::translation::source("RUST_PROCESS_ERROR_WORKER_PANIC").to_string()
            })?
    }
}

impl Drop for SolveWorker {
    fn drop(&mut self) {
        if let Some(handle) = self.handle.take() {
            // Called by ProcessSession's field Drop, including engine shutdown.
            // The worker owns only Rust data and never waits for the main
            // thread. Discard both results and panics; never unwind into Godot.
            let _ = handle.join();
        }
    }
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Layout {
    schema_version: u32,
    units: Vec<PlacedUnit>,
    pipes: Vec<Pipe>,
    // M8 includes the view mode in exported layout JSON. It has no physics.
    overlay: Option<String>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct PlacedUnit {
    id: String,
    #[serde(rename = "type")]
    kind: String,
    x: f64,
    z: f64,
    rotation: f64,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Pipe {
    id: String,
    from_unit: String,
    from_port: String,
    to_unit: String,
    to_port: String,
}

#[derive(Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
struct Conditions {
    scale: Option<String>,
    units: BTreeMap<String, UnitSettings>,
    fresh_water_kg_h: Option<f64>,
}

#[derive(Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
struct UnitSettings {
    purge_fraction: Option<f64>,
    wash_water_kg_h: Option<f64>,
    area_m2: Option<f64>,
    fuel_id: Option<String>,
    fuel_kg_h: Option<f64>,
    water_removal_fraction: Option<f64>,
    retained_liquid_fraction: Option<f64>,
}

struct Assembly {
    graph: Flowsheet,
    // Physical streams not drawn as M8 pipes, including unused visible ports.
    roles: BTreeMap<String, (&'static str, String)>,
    placed: BTreeSet<String>,
}

#[derive(GodotClass)]
#[class(base=RefCounted)]
pub(crate) struct ProcessSession {
    model: Result<ProcessModel, String>,
    last: Option<Value>,
    worker: Option<SolveWorker>,
    base: Base<RefCounted>,
}

#[godot_api]
impl IRefCounted for ProcessSession {
    fn init(base: Base<RefCounted>) -> Self {
        Self {
            model: ProcessModel::builtin().map_err(|e| e.to_string()),
            last: None,
            worker: None,
            base,
        }
    }
}

#[godot_api]
impl ProcessSession {
    pub(crate) fn daily_product(&self) -> Result<DailyProduction, String> {
        let value = self.last.as_ref().ok_or(crate::translation::source(
            "RUST_PROCESS_ERROR_LAYOUT_CHANGED",
        ))?;
        let inventory =
            serde_json::from_value(value["__daily_product"].clone()).map_err(|e| e.to_string())?;
        let mut vessel = chemifacta_lab::Vessel::empty(chemifacta_lab::VesselSpec::beaker(1e6));
        vessel.inventory = inventory;
        let boundary_mass = |role: &str| {
            value["boundary_streams"]
                .as_object()
                .into_iter()
                .flat_map(|o| o.values())
                .filter(|s| s["role"] == role && s["direction"] == "in")
                .filter_map(|s| s["flow_kg_s"].as_f64())
                .sum::<f64>()
                * 86400.0
        };
        Ok(DailyProduction {
            product: vessel,
            fuel_kg: value["snapshot"]["metrics"]["fuel_kg_h"]
                .as_f64()
                .ok_or("fuel")?
                * 24.0,
            brine_kg: boundary_mass("fresh"),
            water_kg: boundary_mass("wash_water"),
        })
    }

    /// Synchronous test/small-graph entry. Invoke gdext APIs on the main thread;
    /// interactive UIs should use start_solve/poll_solve instead.
    #[func]
    fn solve_layout(&mut self, layout_json: GString, conditions_json: GString) -> VarDictionary {
        if self.worker.is_some() {
            return failure(crate::translation::source("RUST_PROCESS_ERROR_BUSY").into());
        }
        self.last = None;
        let result = (|| {
            let model = self.model.as_ref().map_err(Clone::clone)?;
            solve_json(
                model,
                &layout_json.to_string(),
                &conditions_json.to_string(),
            )
        })();
        match result {
            Ok(value) => {
                self.last = Some(value.clone());
                dictionary(value)
            }
            Err(reason) => failure(reason),
        }
    }

    /// Own the JSON strings on the Godot thread. The worker touches no Godot
    /// object, Variant, engine API, or engine-owned memory.
    #[func]
    fn start_solve(&mut self, layout_json: GString, conditions_json: GString) -> VarDictionary {
        if self.worker.is_some() {
            return failure(crate::translation::source("RUST_PROCESS_ERROR_BUSY").into());
        }
        self.last = None;
        match spawn_solve(layout_json.to_string(), conditions_json.to_string()) {
            Ok(worker) => {
                self.worker = Some(worker);
                dictionary(json!({"ok": true}))
            }
            Err(reason) => failure(reason),
        }
    }

    /// Poll without blocking. Conversion and result publication stay entirely
    /// on the caller's main thread, including the panic/error path.
    #[func]
    fn poll_solve(&mut self) -> VarDictionary {
        match poll_worker(&mut self.worker) {
            Ok(None) => dictionary(json!({"ok": true, "pending": true})),
            Ok(Some(value)) => {
                self.last = Some(value.clone());
                dictionary(value)
            }
            Err(reason) => {
                self.last = None;
                failure(reason)
            }
        }
    }

    /// Convenience for integrations that store public M4 records themselves.
    /// NotebookSession can also call the Rust notebook_record helper below.
    #[func]
    fn notebook_record_json(&self, metadata_json: GString) -> VarDictionary {
        let result = (|| {
            let metadata = parse_json(&metadata_json.to_string())?;
            let record = self.notebook_record(metadata)?;
            let record = crate::notebook_session::checked_value(&record).map_err(|_| {
                crate::translation::source("RUST_PROCESS_ERROR_INTEGER_RANGE").to_string()
            })?;
            Ok(json!({"ok": true, "record": record}))
        })();
        match result {
            Ok(value) => dictionary(value),
            Err(reason) => failure(reason),
        }
    }
}

fn spawn_solve(layout: String, conditions: String) -> Result<SolveWorker, String> {
    require(
        layout.len() <= MAX_JSON_BYTES && conditions.len() <= MAX_JSON_BYTES,
        crate::translation::source("RUST_PROCESS_ERROR_JSON_LIMIT"),
    )?;
    std::thread::Builder::new()
        .name("chemifacta-process".into())
        .spawn(move || {
            let model = ProcessModel::builtin().map_err(|e| e.to_string())?;
            solve_json(&model, &layout, &conditions)
        })
        .map(SolveWorker::new)
        .map_err(|e| {
            crate::translation::format_source(
                "RUST_PROCESS_ERROR_THREAD_START",
                &[("{e}", format!("{e}"))],
            )
        })
}

fn poll_worker(worker: &mut Option<SolveWorker>) -> Result<Option<Value>, String> {
    let handle = worker.as_ref().ok_or(crate::translation::source(
        "RUST_PROCESS_ERROR_WORKER_MISSING",
    ))?;
    if !handle.is_finished() {
        return Ok(None);
    }
    let handle = worker.take().ok_or(crate::translation::source(
        "RUST_PROCESS_ERROR_HANDLE_MISSING",
    ))?;
    handle.join().map(Some)
}

impl ProcessSession {
    pub(crate) fn notebook_record(
        &self,
        metadata: RecordMetadata,
    ) -> Result<NotebookRecord, String> {
        public_record(
            self.last
                .as_ref()
                .ok_or(crate::translation::source("RUST_PROCESS_ERROR_NOT_SOLVED"))?,
            metadata,
        )
    }
}

fn public_record(result: &Value, mut metadata: RecordMetadata) -> Result<NotebookRecord, String> {
    if !metadata.notes.is_empty() {
        metadata.notes.push('\n');
    }
    // Notes, not Measurement/Calibration::Calibrated: M4 has no mass-flow,
    // area, economics or specific-energy measurement units. This cannot
    // promote an industrial claim through invented quantitative evidence.
    metadata
        .notes
        .push_str(crate::translation::saved::PROCESS_NOTE_ESTIMATED);
    metadata.notes.push_str(
        &json!({
            "conditions": result["conditions"],
            "layout": result["layout"],
            "metrics": result["snapshot"]["metrics"],
            "balances": result["balances"]["overall"],
            "warnings": result["warnings"],
            "iterations": result["iterations"],
        })
        .to_string(),
    );
    NotebookRecord::from_player_steps(metadata, vec![]).map_err(|e| e.to_string())
}

fn parse_json<T: for<'de> Deserialize<'de>>(text: &str) -> Result<T, String> {
    if text.len() > MAX_JSON_BYTES {
        return Err(crate::translation::source("RUST_PROCESS_ERROR_JSON_LIMIT").into());
    }
    serde_json::from_str(text).map_err(|e| {
        crate::translation::diagnostic("Process JSON", &e);
        crate::translation::source("RUST_PROCESS_ERROR_JSON_FORMAT").into()
    })
}

fn solve_json(model: &ProcessModel, layout: &str, conditions: &str) -> Result<Value, String> {
    let layout: Layout = parse_json(layout)?;
    let conditions: Conditions = parse_json(conditions)?;
    let assembly = assemble(model, &layout, &conditions)?;
    let state = assembly
        .graph
        .solve(model, SolveOptions::default())
        .map_err(|e| e.to_string())?;
    snapshot(model, &layout, &conditions, &assembly, &state)
}

fn valid_id(id: &str) -> bool {
    !id.trim().is_empty() && id.len() <= 128 && !id.starts_with(INTERNAL)
}

fn require(condition: bool, reason: impl Into<String>) -> Result<(), String> {
    if condition {
        Ok(())
    } else {
        Err(reason.into())
    }
}

fn internal(id: &str, name: &str) -> String {
    // Length prefix avoids ambiguity even when a placed ID contains colons.
    format!("{INTERNAL}{}:{id}:{name}", id.len())
}

fn output_ports(kind: &str) -> Option<&'static [&'static str]> {
    match kind {
        "intake" | "clarifier" | "evaporator" | "crystallizer" | "washer" | "dryer" | "purge" => {
            Some(&["out"])
        }
        "centrifuge" => Some(&["out", "mother_liquor"]),
        _ => None,
    }
}

fn assemble(model: &ProcessModel, layout: &Layout, c: &Conditions) -> Result<Assembly, String> {
    require(
        layout.schema_version == 1,
        crate::translation::source("RUST_PROCESS_ERROR_SCHEMA"),
    )?;
    require(
        !layout.units.is_empty() && layout.units.len() <= 256 && layout.pipes.len() <= 1024,
        crate::translation::source("RUST_PROCESS_ERROR_EQUIPMENT_COUNT"),
    )?;
    require(
        layout
            .overlay
            .as_deref()
            .is_none_or(|v| ["normal", "flow", "temperature", "energy"].contains(&v)),
        crate::translation::source("RUST_PROCESS_ERROR_DISPLAY_MODE"),
    )?;
    let defaults = SaltSettings::default();
    let scale = match c.scale.as_deref().unwrap_or("PILOT") {
        "LAB" => Scale::Lab,
        "PILOT" => Scale::Pilot,
        "INDUSTRY" => Scale::Industry,
        _ => return Err(crate::translation::source("RUST_PROCESS_ERROR_SCALE").into()),
    };
    let volume_scale = match scale {
        Scale::Lab => 0.001,
        Scale::Pilot => 1.0,
        Scale::Industry => 1000.0,
    };
    let fresh = c
        .fresh_water_kg_h
        .unwrap_or(defaults.fresh_water_kg_s * 3600.0 * volume_scale);
    require(
        fresh.is_finite() && fresh > 0.0,
        crate::translation::source("RUST_PROCESS_ERROR_FRESH_WATER"),
    )?;
    let mut ids = BTreeSet::new();
    let mut by_id = BTreeMap::new();
    for unit in &layout.units {
        require(
            valid_id(&unit.id) && ids.insert(unit.id.clone()),
            crate::translation::source("RUST_PROCESS_ERROR_EQUIPMENT_ID"),
        )?;
        require(
            output_ports(&unit.kind).is_some(),
            crate::translation::format_source(
                "RUST_PROCESS_ERROR_EQUIPMENT_TYPE",
                &[("{}", unit.kind.to_string())],
            ),
        )?;
        require(
            unit.x.is_finite()
                && unit.z.is_finite()
                && [0.0, 90.0, 180.0, 270.0].contains(&unit.rotation),
            crate::translation::source("RUST_PROCESS_ERROR_EQUIPMENT_POSITION"),
        )?;
        by_id.insert(unit.id.clone(), unit);
    }
    for (id, settings) in &c.units {
        require(
            by_id.contains_key(id),
            crate::translation::format_source(
                "RUST_PROCESS_ERROR_SETTINGS_ID",
                &[("{id}", id.to_string())],
            ),
        )?;
        for f in [
            settings.purge_fraction,
            settings.water_removal_fraction,
            settings.retained_liquid_fraction,
        ]
        .into_iter()
        .flatten()
        {
            require(
                f.is_finite() && (0.0..=1.0).contains(&f),
                crate::translation::format_source(
                    "RUST_PROCESS_ERROR_FRACTION",
                    &[("{id}", id.to_string())],
                ),
            )?;
        }
        for f in [settings.fuel_kg_h, settings.wash_water_kg_h]
            .into_iter()
            .flatten()
        {
            require(
                f.is_finite() && f >= 0.0,
                crate::translation::format_source(
                    "RUST_PROCESS_ERROR_FLOW",
                    &[("{id}", id.to_string())],
                ),
            )?;
        }
        if let Some(area) = settings.area_m2 {
            require(
                area.is_finite() && area > 0.0,
                crate::translation::format_source(
                    "RUST_PROCESS_ERROR_AREA",
                    &[("{id}", id.to_string())],
                ),
            )?;
        }
        if let Some(fuel) = &settings.fuel_id {
            model.fuel(fuel).map_err(|e| e.to_string())?;
        }
    }
    let mut incoming = BTreeMap::new();
    let mut outgoing = BTreeMap::new();
    for pipe in &layout.pipes {
        require(
            valid_id(&pipe.id) && ids.insert(pipe.id.clone()),
            crate::translation::source("RUST_PROCESS_ERROR_PIPE_ID"),
        )?;
        let from = by_id.get(&pipe.from_unit).ok_or_else(|| {
            crate::translation::format_source(
                "RUST_PROCESS_ERROR_PIPE_SOURCE",
                &[("{}", pipe.id.to_string())],
            )
        })?;
        let to = by_id.get(&pipe.to_unit).ok_or_else(|| {
            crate::translation::format_source(
                "RUST_PROCESS_ERROR_PIPE_TARGET",
                &[("{}", pipe.id.to_string())],
            )
        })?;
        require(
            pipe.from_port != "heat" && pipe.to_port != "heat",
            crate::translation::format_source(
                "RUST_PROCESS_ERROR_HEAT_PIPE",
                &[("{}", pipe.id.to_string())],
            ),
        )?;
        require(
            output_ports(&from.kind).is_some_and(|ports| ports.contains(&pipe.from_port.as_str())),
            crate::translation::format_source(
                "RUST_PROCESS_ERROR_OUTPUT_PORT",
                &[("{}", pipe.id.to_string())],
            ),
        )?;
        require(
            to.kind != "intake"
                && (pipe.to_port == "in" || (to.kind == "evaporator" && pipe.to_port == "recycle")),
            crate::translation::format_source(
                "RUST_PROCESS_ERROR_INPUT_PORT",
                &[("{}", pipe.id.to_string())],
            ),
        )?;
        require(
            incoming
                .insert(
                    (pipe.to_unit.clone(), pipe.to_port.clone()),
                    pipe.id.clone(),
                )
                .is_none(),
            crate::translation::source("RUST_PROCESS_ERROR_MULTIPLE_INPUTS"),
        )?;
        require(
            outgoing
                .insert(
                    (pipe.from_unit.clone(), pipe.from_port.clone()),
                    pipe.id.clone(),
                )
                .is_none(),
            crate::translation::source("RUST_PROCESS_ERROR_FANOUT"),
        )?;
    }
    // Every supplied operation must have a physical path from an external feed.
    let mut reachable: BTreeSet<_> = layout
        .units
        .iter()
        .filter(|u| u.kind == "intake")
        .map(|u| u.id.clone())
        .collect();
    require(
        !reachable.is_empty(),
        crate::translation::source("RUST_PROCESS_ERROR_INTAKE_MISSING"),
    )?;
    loop {
        let before = reachable.len();
        for p in &layout.pipes {
            if reachable.contains(&p.from_unit) {
                reachable.insert(p.to_unit.clone());
            }
        }
        if reachable.len() == before {
            break;
        }
    }
    require(
        reachable.len() == layout.units.len(),
        crate::translation::source("RUST_PROCESS_ERROR_DISCONNECTED"),
    )?;

    // Stable topological preference; recycle edges are tears. Other cycles are
    // still delegated to the generic M7 solver, using declaration order ties.
    let mut remaining: Vec<_> = layout.units.iter().collect();
    let mut ordered = Vec::new();
    let mut emitted = BTreeSet::new();
    while !remaining.is_empty() {
        let i = remaining
            .iter()
            .position(|u| {
                layout
                    .pipes
                    .iter()
                    .filter(|p| p.to_unit == u.id && p.to_port != "recycle")
                    .all(|p| emitted.contains(&p.from_unit))
            })
            .unwrap_or(0);
        let unit = remaining.remove(i);
        emitted.insert(unit.id.clone());
        ordered.push(unit);
    }
    let mut nodes = Vec::new();
    let mut roles = BTreeMap::new();
    let blank = UnitSettings::default();
    for u in ordered {
        let settings = c.units.get(&u.id).unwrap_or(&blank);
        let mut dimensions = Dimensions::preset(scale);
        if let Some(area) = settings.area_m2 {
            dimensions.diameter_m = (4.0 * area / std::f64::consts::PI).sqrt();
            // Area edits change diameter at the scale preset's fixed height.
        }
        dimensions.validate().map_err(|e| e.to_string())?;
        let output = |port: &str| {
            outgoing
                .get(&(u.id.clone(), port.into()))
                .cloned()
                .unwrap_or_else(|| internal(&u.id, port))
        };
        let mut inputs = if u.kind == "intake" {
            vec![]
        } else {
            vec![
                incoming
                    .get(&(u.id.clone(), "in".into()))
                    .cloned()
                    .ok_or_else(|| {
                        crate::translation::format_source(
                            "RUST_PROCESS_ERROR_FEED_PIPE",
                            &[("{}", u.id.to_string())],
                        )
                    })?,
            ]
        };
        let mut outputs = vec![output("out")];
        let heater = |default: &Heater| Heater {
            fuel_id: settings
                .fuel_id
                .clone()
                .unwrap_or_else(|| default.fuel_id.clone()),
            fuel_kg_s: settings
                .fuel_kg_h
                .map(|v| v / 3600.0)
                .unwrap_or(default.fuel_kg_s * volume_scale),
            ..default.clone()
        };
        let operation = match u.kind.as_str() {
            "intake" => {
                roles.insert(outputs[0].clone(), ("fresh", u.id.clone()));
                Unit::Intake(
                    reference_brine(model, MassFlow(fresh / 3600.0)).map_err(|e| e.to_string())?,
                )
            }
            "clarifier" => {
                outputs.push(internal(&u.id, "sludge"));
                roles.insert(outputs[1].clone(), ("sludge", u.id.clone()));
                Unit::Clarify {
                    settling_velocity_m_s: model.parameters.settling_velocity_m_s,
                    sludge_liquid_fraction: 0.001,
                }
            }
            "evaporator" => {
                if let Some(recycle) = incoming.get(&(u.id.clone(), "recycle".into())) {
                    let mixed = internal(&u.id, "mixed");
                    nodes.push(Node {
                        id: internal(&u.id, "mixer"),
                        unit: Unit::Mix,
                        dimensions,
                        inputs: vec![inputs[0].clone(), recycle.clone()],
                        outputs: vec![mixed.clone()],
                    });
                    inputs = vec![mixed];
                }
                outputs.push(internal(&u.id, "vapor"));
                roles.insert(outputs[1].clone(), ("vapor", u.id.clone()));
                Unit::Evaporate {
                    heater: heater(&defaults.evaporator_heater),
                    temperature: Temperature(298.15),
                    water_removal_fraction: settings
                        .water_removal_fraction
                        .unwrap_or(defaults.evaporated_water_fraction),
                }
            }
            "crystallizer" => Unit::Crystallize {
                temperature: Temperature(298.15),
            },
            "centrifuge" => {
                outputs.push(output("mother_liquor"));
                Unit::Separate {
                    retained_liquid_fraction: settings
                        .retained_liquid_fraction
                        .unwrap_or(defaults.retained_liquid_fraction),
                }
            }
            "washer" => {
                let mut water = model.empty_stream();
                let rate = settings
                    .wash_water_kg_h
                    .map(|v| v / 3600.0)
                    .unwrap_or(defaults.wash_water_kg_s);
                water
                    .set_flow(
                        model
                            .species("H2O", Phase::Liquid)
                            .map_err(|e| e.to_string())?,
                        MolarFlow(rate / model.molar_mass("H2O").map_err(|e| e.to_string())?),
                    )
                    .map_err(|e| e.to_string())?;
                let supply = internal(&u.id, "wash_water");
                nodes.push(Node {
                    id: internal(&u.id, "wash_supply"),
                    unit: Unit::Intake(water),
                    dimensions,
                    inputs: vec![],
                    outputs: vec![supply.clone()],
                });
                roles.insert(supply.clone(), ("wash_water", u.id.clone()));
                inputs.push(supply);
                outputs.push(internal(&u.id, "wash_effluent"));
                roles.insert(outputs[1].clone(), ("wash_effluent", u.id.clone()));
                Unit::Wash {
                    contact_efficiency: defaults.wash_contact_efficiency,
                }
            }
            "dryer" => {
                roles.insert(outputs[0].clone(), ("product", u.id.clone()));
                outputs.push(internal(&u.id, "vapor"));
                roles.insert(outputs[1].clone(), ("vapor", u.id.clone()));
                Unit::Dry {
                    heater: heater(&defaults.dryer_heater),
                }
            }
            "purge" => {
                // M8 out is recycle, while M7 Split outputs [bittern,recycle].
                outputs.insert(0, internal(&u.id, "bittern"));
                roles.insert(outputs[0].clone(), ("bittern", u.id.clone()));
                Unit::Split {
                    purge_fraction: settings.purge_fraction.unwrap_or(defaults.purge_fraction),
                }
            }
            _ => {
                return Err(
                    crate::translation::source("RUST_PROCESS_ERROR_UNKNOWN_EQUIPMENT").into(),
                );
            }
        };
        for port in output_ports(&u.kind).ok_or(crate::translation::source(
            "RUST_PROCESS_ERROR_INVALID_EQUIPMENT",
        ))? {
            let id = output(port);
            roles.entry(id).or_insert((
                if u.kind == "centrifuge" && *port == "out" {
                    "early_solids"
                } else {
                    "material_outlet"
                },
                u.id.clone(),
            ));
        }
        nodes.push(Node {
            id: u.id.clone(),
            unit: operation,
            dimensions,
            inputs,
            outputs,
        });
    }
    Ok(Assembly {
        graph: Flowsheet { nodes },
        roles,
        placed: by_id.into_keys().collect(),
    })
}

fn balance_value(balance: &Balance) -> Value {
    json!({
        "closes": balance.closes(1e-8, 1e-8),
        "element_residual_mol_s": balance.element_residual_mol_s,
        "charge_residual_c_s": balance.charge_residual_c_s,
        "mass_residual_kg_s": balance.mass_residual_kg_s,
        "energy_residual_w": balance.energy_residual_w,
    })
}

fn stream_value(model: &ProcessModel, stream: &Stream) -> Result<Value, String> {
    let mut largest = 0.0;
    let mut label = "empty".to_string();
    for (species, amount) in stream.rates.amounts() {
        let mass = amount.0
            * species
                .formula()
                .molar_mass(&model.elements)
                .map_err(|e| e.to_string())?
                .0;
        if mass > largest {
            largest = mass;
            let composition = species.formula().composition();
            let formula = if composition.len() == 2
                && composition.get("Na") == Some(&1)
                && composition.get("Cl") == Some(&1)
            {
                "NaCl".to_string()
            } else {
                composition
                    .iter()
                    .map(|(element, n)| {
                        if *n == 1 {
                            element.clone()
                        } else {
                            format!("{element}{n}")
                        }
                    })
                    .collect::<String>()
            };
            let charge = species.formula().charge_number();
            label = format!(
                "{formula}{} ({})",
                if charge == 0 {
                    String::new()
                } else {
                    format!("^{charge:+}")
                },
                species.phase()
            );
        }
    }
    Ok(json!({
        "flow_kg_s": stream.mass_flow(model).map_err(|e| e.to_string())?.0,
        "temperature_k": stream.temperature.0,
        "main_component": label,
        // Stream heat overlay shows magnitude; signed physical energy remains
        // in balance residuals and explicit boundary stream enthalpy below.
        "heat_kw": stream.enthalpy_flow(model).map_err(|e| e.to_string())?.0.abs() / 1000.0,
    }))
}

fn snapshot(
    model: &ProcessModel,
    layout: &Layout,
    conditions: &Conditions,
    a: &Assembly,
    s: &SteadyState,
) -> Result<Value, String> {
    let mut streams = BTreeMap::new();
    for pipe in &layout.pipes {
        streams.insert(
            pipe.id.clone(),
            stream_value(
                model,
                s.streams
                    .get(&pipe.id)
                    .ok_or(crate::translation::source("RUST_PROCESS_ERROR_PIPE_RESULT"))?,
            )?,
        );
    }
    let consumed: BTreeSet<_> = a.graph.nodes.iter().flat_map(|n| n.inputs.iter()).collect();
    let mut boundaries = BTreeMap::new();
    let mut units = BTreeMap::new();
    let mut balances = BTreeMap::new();
    let mut warnings = BTreeSet::from([
        "M9: calculated steady-state estimates, not calibrated measurements; no research or reaction unlock.".to_string(),
        "M7 approximations: common Cp/density, constant latent heat, no solution/crystallization heat; equipment cost and economics are provisional game assumptions, margin excludes depreciation.".to_string(),
        "Sludge, early solids, vapor, wash supply/effluent and bittern are explicit boundary streams; purge.out is recycle. Fuel/oxygen/flue and rejected heat are included in conservation.".to_string(),
    ]);
    let mut product = Vec::new();
    let mut fresh = Vec::new();
    let (mut bittern, mut wastewater, mut fuel, mut lhv, mut co2, mut fuel_cost, mut equipment) =
        (0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    for node in &a.graph.nodes {
        let r = s.units.get(&node.id).ok_or(crate::translation::source(
            "RUST_PROCESS_ERROR_EQUIPMENT_RESULT",
        ))?;
        warnings.extend(r.warnings.iter().cloned());
        let inputs: Vec<_> = node
            .inputs
            .iter()
            .map(|id| {
                s.streams.get(id).cloned().ok_or_else(|| {
                    crate::translation::source("RUST_PROCESS_ERROR_INPUT_STREAM").to_string()
                })
            })
            .collect::<Result<_, _>>()?;
        let balance = r.balance(model, &inputs).map_err(|e| e.to_string())?;
        if a.placed.contains(&node.id) {
            balances.insert(node.id.clone(), balance_value(&balance));
            let through = if let Some(feed) = &r.source_feed {
                feed.mass_flow(model).map_err(|e| e.to_string())?.0
            } else {
                inputs.iter().try_fold(0.0, |v, stream| {
                    Ok::<_, String>(v + stream.mass_flow(model).map_err(|e| e.to_string())?.0)
                })?
            };
            let temperature = r.outputs.first().map_or(298.15, |v| v.temperature.0);
            let heat = r.combustion.as_ref().map_or(r.external_heat.0.abs(), |b| {
                (b.lower_heating_power.0 - r.rejected_heat.0).max(0.0)
            });
            units.insert(node.id.clone(), json!({"temperature_k": temperature, "state": if through > 0.0 {crate::translation::source("RUST_PROCESS_STATE_STEADY")} else {crate::translation::source("RUST_PROCESS_STATE_ZERO_FLOW")}, "throughput_kg_s": through, "heat_kw": heat / 1000.0}));
            // Auxiliary supply/mixing nodes are mathematical plumbing, not
            // additional placed vessels, so they incur no equipment charge.
            equipment += node
                .dimensions
                .equipment_cost(model)
                .map_err(|e| e.to_string())?;
        }
        if let Unit::Evaporate { heater, .. } | Unit::Dry { heater } = &node.unit {
            fuel += heater.fuel_kg_s;
        }
        if let Some(burn) = &r.combustion {
            lhv += burn.lower_heating_power.0;
            co2 += burn.co2.0;
            fuel_cost += burn.fuel_cost_per_s;
            for (name, direction, stream) in [
                ("fuel_and_oxygen", "in", &burn.reactants),
                ("flue", "out", &burn.flue),
            ] {
                let mut value = stream_value(model, stream)?;
                value["role"] = json!(name);
                value["direction"] = json!(direction);
                value["unit_id"] = json!(node.id);
                value["enthalpy_w"] =
                    json!(stream.enthalpy_flow(model).map_err(|e| e.to_string())?.0);
                boundaries.insert(internal(&node.id, name), value);
            }
        }
        for (id, stream) in node.outputs.iter().zip(&r.outputs) {
            let is_source = matches!(node.unit, Unit::Intake(_));
            if !is_source && consumed.contains(id) {
                continue;
            }
            let (role, owner) = a
                .roles
                .get(id)
                .ok_or(crate::translation::source("RUST_PROCESS_ERROR_STREAM_ROLE"))?;
            let mut value = stream_value(model, stream)?;
            value["role"] = json!(role);
            value["unit_id"] = json!(owner);
            value["direction"] = json!(if is_source { "in" } else { "out" });
            value["enthalpy_w"] = json!(stream.enthalpy_flow(model).map_err(|e| e.to_string())?.0);
            boundaries.insert(id.clone(), value.clone());
            if is_source && !consumed.contains(id) {
                // An unconnected source is both an import and an unused
                // export; preserve both directions in the boundary ledger.
                value["direction"] = json!("out");
                value["role"] = json!("unprocessed_feed");
                boundaries.insert(internal(&node.id, "unused_feed"), value);
                wastewater += stream.mass_flow(model).map_err(|e| e.to_string())?.0;
            }
            if *role == "fresh" {
                fresh.push(stream.clone());
            }
            if !is_source {
                match *role {
                    "product" => product.push(stream.clone()),
                    "bittern" => bittern += stream.mass_flow(model).map_err(|e| e.to_string())?.0,
                    "vapor" => {}
                    _ => wastewater += stream.mass_flow(model).map_err(|e| e.to_string())?.0,
                }
            }
        }
    }
    let product_stream = mix(model, &product).map_err(|e| e.to_string())?;
    let daily_product = product_stream.rates.amounts().iter().map(|(species, amount)| {
        let mut formula = species.formula().composition().iter().map(|(e,n)| if *n == 1 { e.clone() } else { format!("{e}{n}") }).collect::<String>();
        let charge = species.formula().charge_number();
        if charge != 0 { formula.push_str(&format!("^{}{}", charge.unsigned_abs(), if charge > 0 { '+' } else { '-' })); }
        json!({"formula": formula, "mol": amount.0 * 86400.0, "phase": match species.phase() { Phase::Solid => "Solid", Phase::Aqueous => "Aqueous", Phase::Liquid => "Liquid", Phase::Gas => "Gas" }})
    }).collect::<Vec<_>>();
    let product_mass = product_stream
        .mass_flow(model)
        .map_err(|e| e.to_string())?
        .0;
    let fresh_stream = mix(model, &fresh).map_err(|e| e.to_string())?;
    let sodium = fresh_stream
        .rates
        .element_amounts()
        .map_err(|e| e.to_string())?
        .get("Na")
        .map_or(0.0, |n| n.0);
    let feed_equivalent = sodium * model.molar_mass("NaCl").map_err(|e| e.to_string())?;
    let assay = salt_assay(&product_stream.rates, &model.elements);
    if let Err(reason) = &assay {
        // The reason is an English diagnostic: log it, show the catalog text.
        crate::translation::diagnostic("Process assay", reason);
        warnings.insert(crate::translation::source("RUST_PROCESS_WARNING_UNCONFIRMED").into());
    }
    let purity = assay.as_ref().ok().map(|a| a.purity);
    let recovery = assay
        .as_ref()
        .ok()
        .and_then(|a| (feed_equivalent > 0.0).then_some(a.nacl_equivalent_kg / feed_equivalent));
    let revenue = assay
        .as_ref()
        .ok()
        .map(|a| a.nacl_equivalent_kg * model.parameters.product_price_per_kg * 3600.0);
    let margin = revenue.map(|v| v - (fuel_cost + model.parameters.operating_cost_per_s) * 3600.0);
    let specific_energy = assay
        .as_ref()
        .ok()
        .and_then(|_| (product_mass > 0.0).then(|| lhv / product_mass / 1e6));
    require(
        [
            product_mass * 3600.0,
            bittern * 3600.0,
            fuel * 3600.0,
            lhv,
            wastewater * 3600.0,
            co2 * 3600.0,
            equipment,
            fuel_cost * 3600.0,
        ]
        .into_iter()
        .all(f64::is_finite)
            && [purity, recovery, revenue, margin, specific_energy]
                .into_iter()
                .flatten()
                .all(f64::is_finite),
        crate::translation::source("RUST_PROCESS_ERROR_NUMBER_RANGE"),
    )?;
    Ok(json!({
        "ok": true,
        "__daily_product": daily_product,
        "snapshot": {"source": "simulation", "streams": streams, "units": units, "metrics": {
            "product_kg_h": product_mass * 3600.0, "fuel_kw": lhv / 1000.0, "purge_kg_h": bittern * 3600.0,
            "purity": purity, "recovery": recovery, "fuel_kg_h": fuel * 3600.0,
            "specific_energy_mj_kg": specific_energy,
            "wastewater_kg_h": wastewater * 3600.0, "co2_kg_h": co2 * 3600.0,
            "equipment_cost": equipment, "fuel_cost_h": fuel_cost * 3600.0, "revenue_h": revenue, "margin_h": margin,
        }},
        "balances": {"overall": balance_value(&s.balance), "units": balances},
        "boundary_streams": boundaries,
        "warnings": warnings.into_iter().collect::<Vec<_>>(), "iterations": s.iterations, "residual": s.residual,
        "conditions": conditions,
        "layout": layout,
    }))
}

fn failure(reason: String) -> VarDictionary {
    dictionary(
        json!({"ok": false, "reason": reason, "error": {"kind": "process", "message": reason}}),
    )
}

fn dictionary(value: Value) -> VarDictionary {
    let mut result = VarDictionary::new();
    if let Value::Object(object) = value {
        for (key, value) in object {
            if key.starts_with("__") {
                continue;
            }
            result.set(key.as_str(), &variant(value));
        }
    }
    result
}

fn variant(value: Value) -> Variant {
    match value {
        Value::Null => Variant::nil(),
        Value::Bool(v) => v.to_variant(),
        Value::String(v) => v.to_variant(),
        Value::Number(v) => v.as_i64().map_or_else(
            || v.as_f64().map_or_else(Variant::nil, |v| v.to_variant()),
            |v| v.to_variant(),
        ),
        Value::Array(values) => {
            let mut array = VarArray::new();
            for value in values {
                array.push(&variant(value));
            }
            array.to_variant()
        }
        Value::Object(_) => dictionary(value).to_variant(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chemifacta_research::{GameDateTime, RecordId};

    fn finish_worker(worker: &mut Option<SolveWorker>) -> Result<Value, String> {
        let start = std::time::Instant::now();
        loop {
            match poll_worker(worker)? {
                Some(value) => return Ok(value),
                None => {
                    assert!(start.elapsed().as_secs() < 10, "worker did not complete");
                    std::thread::yield_now();
                }
            }
        }
    }

    #[test]
    fn asynchronous_pending_completion_and_panic_are_recovered_without_godot() {
        let (send, receive) = std::sync::mpsc::channel();
        let mut worker = Some(SolveWorker::new(std::thread::spawn(move || {
            receive.recv().unwrap()
        })));
        assert_eq!(poll_worker(&mut worker).unwrap(), None);
        send.send(Ok(json!({"ok": true, "marker": "owned Rust result"})))
            .unwrap();
        assert_eq!(
            finish_worker(&mut worker).unwrap()["marker"],
            "owned Rust result"
        );
        assert!(worker.is_none());
        assert!(poll_worker(&mut worker).is_err());
        worker = Some(SolveWorker::new(std::thread::spawn(|| {
            panic!("simulated worker panic")
        })));
        assert!(
            finish_worker(&mut worker)
                .unwrap_err()
                .contains(crate::translation::source(
                    "RUST_PROCESS_ERROR_WORKER_PANIC"
                ))
        );
        assert!(worker.is_none());
    }

    #[test]
    fn dropping_worker_waits_for_completion_and_discards_unpublished_results() {
        let (release, wait_for_release) = std::sync::mpsc::channel();
        let (completed, completion) = std::sync::mpsc::channel();
        let worker = SolveWorker::new(std::thread::spawn(move || {
            wait_for_release.recv().unwrap();
            completed.send(()).unwrap();
            Ok(json!({"ok": true, "unpublished": true}))
        }));
        let (dropping, drop_started) = std::sync::mpsc::channel();
        let (dropped, drop_finished) = std::sync::mpsc::channel();
        let owner = std::thread::spawn(move || {
            dropping.send(()).unwrap();
            drop(worker);
            // A detached worker can still be blocked at this point. Joining
            // guarantees its final message was sent before Drop returned.
            completion.try_recv().unwrap();
            dropped.send(()).unwrap();
        });
        drop_started.recv().unwrap();
        let before_release = drop_finished.recv_timeout(std::time::Duration::from_millis(50));
        release.send(()).unwrap();
        owner.join().unwrap();
        assert_eq!(
            before_release,
            Err(std::sync::mpsc::RecvTimeoutError::Timeout)
        );
        drop_finished.recv().unwrap();
    }

    #[test]
    fn dropping_finished_or_panicked_worker_does_not_unwind() {
        for handle in [
            std::thread::spawn(|| Ok(json!({"ok": true}))),
            std::thread::spawn(|| panic!("unpublished worker panic during shutdown")),
        ] {
            while !handle.is_finished() {
                std::thread::yield_now();
            }
            drop(SolveWorker::new(handle));
        }
    }

    #[test]
    fn asynchronous_real_solve_and_invalid_json_propagate_owned_dtos() {
        let layout = json!({"schema_version":1,"units":[{"id":"source-only","type":"intake","x":0,"z":0,"rotation":0}],"pipes":[]});
        let mut worker = Some(spawn_solve(layout.to_string(), "{}".into()).unwrap());
        let result = finish_worker(&mut worker).unwrap();
        assert_eq!(result["ok"], true);
        assert_eq!(result["balances"]["overall"]["closes"], true);
        let boundaries = result["boundary_streams"].as_object().unwrap();
        assert!(boundaries.values().any(|v| v["direction"] == "in"));
        assert!(boundaries.values().any(|v| v["direction"] == "out"));
        worker = Some(spawn_solve("not JSON".into(), "{}".into()).unwrap());
        assert_eq!(
            finish_worker(&mut worker).unwrap_err(),
            crate::translation::source("RUST_PROCESS_ERROR_JSON_FORMAT")
        );
        assert!(spawn_solve(" ".repeat(MAX_JSON_BYTES + 1), "{}".into()).is_err());
    }

    fn fixture() -> (Value, Value) {
        let kinds = [
            "intake",
            "clarifier",
            "evaporator",
            "crystallizer",
            "centrifuge",
            "evaporator",
            "crystallizer",
            "centrifuge",
            "washer",
            "dryer",
            "purge",
        ];
        let units: Vec<_> = kinds.iter().enumerate().map(|(i, kind)| json!({"id": format!("placed-{i}"), "type": kind, "x": i as f64 * 20.0, "z": 0, "rotation": 0})).collect();
        let edges = [
            (0, "out", 1, "in"),
            (1, "out", 2, "in"),
            (2, "out", 3, "in"),
            (3, "out", 4, "in"),
            (4, "mother_liquor", 5, "in"),
            (5, "out", 6, "in"),
            (6, "out", 7, "in"),
            (7, "out", 8, "in"),
            (8, "out", 9, "in"),
            (7, "mother_liquor", 10, "in"),
            (10, "out", 5, "recycle"),
        ];
        let pipes: Vec<_> = edges.iter().enumerate().map(|(i,(from,from_port,to,to_port))| json!({"id": format!("line-{i}"), "from_unit": format!("placed-{from}"), "from_port": from_port, "to_unit": format!("placed-{to}"), "to_port": to_port})).collect();
        (
            json!({"schema_version":1,"units":units,"pipes":pipes}),
            json!({"units":{"placed-2":{"water_removal_fraction":0.9},"placed-4":{"retained_liquid_fraction":0.001}}}),
        )
    }

    #[test]
    fn arbitrary_placed_ids_and_reversed_declarations_solve_with_conservation() {
        let model = ProcessModel::builtin().unwrap();
        let (mut layout, conditions) = fixture();
        layout["units"].as_array_mut().unwrap().reverse();
        let result = solve_json(&model, &layout.to_string(), &conditions.to_string()).unwrap();
        assert_eq!(result["snapshot"]["source"], "simulation");
        assert_eq!(result["snapshot"]["streams"].as_object().unwrap().len(), 11);
        assert_eq!(result["snapshot"]["units"].as_object().unwrap().len(), 11);
        assert_eq!(result["balances"]["units"].as_object().unwrap().len(), 11);
        assert_eq!(result["balances"]["overall"]["closes"], true);
        assert!(
            result["balances"]["units"]
                .as_object()
                .unwrap()
                .values()
                .all(|b| b["closes"] == true)
        );
        let m = &result["snapshot"]["metrics"];
        assert!((m["purity"].as_f64().unwrap() - 0.914242).abs() < 1e-5);
        assert!((m["recovery"].as_f64().unwrap() - 0.503958).abs() < 1e-5);
        assert!((m["fuel_kg_h"].as_f64().unwrap() - 2.232).abs() < 1e-12);
        assert!((m["fuel_kw"].as_f64().unwrap() - 9.672).abs() < 1e-12);
        assert!(
            (m["specific_energy_mj_kg"].as_f64().unwrap()
                - m["fuel_kw"].as_f64().unwrap() * 3.6 / m["product_kg_h"].as_f64().unwrap())
            .abs()
                < 1e-9
        );
        assert!(m["margin_h"].as_f64().unwrap() < m["revenue_h"].as_f64().unwrap());
        let roles: BTreeSet<_> = result["boundary_streams"]
            .as_object()
            .unwrap()
            .values()
            .map(|v| v["role"].as_str().unwrap())
            .collect();
        for role in [
            "fresh",
            "wash_water",
            "sludge",
            "early_solids",
            "vapor",
            "wash_effluent",
            "bittern",
            "product",
            "fuel_and_oxygen",
            "flue",
        ] {
            assert!(roles.contains(role), "missing boundary {role}");
        }
        assert!(
            result["snapshot"]["streams"]["line-10"]["flow_kg_s"]
                .as_f64()
                .unwrap()
                > 0.0
        );
    }

    #[test]
    fn fanout_heat_pipes_missing_inputs_and_unknown_conditions_are_errors() {
        let model = ProcessModel::builtin().unwrap();
        let (layout, conditions) = fixture();
        let mut invalid = layout.clone();
        invalid["pipes"][10]["from_unit"] = json!("placed-7");
        invalid["pipes"][10]["from_port"] = json!("mother_liquor");
        assert!(
            solve_json(&model, &invalid.to_string(), &conditions.to_string())
                .unwrap_err()
                .contains(crate::translation::source("RUST_PROCESS_ERROR_FANOUT"))
        );
        invalid = layout.clone();
        invalid["pipes"][0]["from_port"] = json!("heat");
        assert!(
            solve_json(&model, &invalid.to_string(), "{}")
                .unwrap_err()
                .contains(crate::translation::segments("RUST_PROCESS_ERROR_HEAT_PIPE")[0])
        );
        invalid = layout.clone();
        invalid["pipes"].as_array_mut().unwrap().remove(0);
        assert!(solve_json(&model, &invalid.to_string(), "{}").is_err());
        assert!(
            solve_json(
                &model,
                &layout.to_string(),
                r#"{"units":{"missing":{"fuel_kg_h":1}}}"#
            )
            .is_err()
        );
        assert!(
            solve_json(
                &model,
                &layout.to_string(),
                r#"{"units":{"placed-2":{"water_removal_fraction":1.01}}}"#
            )
            .is_err()
        );
        assert!(solve_json(&model, &layout.to_string(), r#"{"scale":"UNKNOWN"}"#).is_err());
    }

    #[test]
    fn scale_defaults_and_explicit_overrides_use_si_units() {
        let model = ProcessModel::builtin().unwrap();
        let (layout, _) = fixture();
        let layout: Layout = serde_json::from_value(layout).unwrap();
        for (scale, volume, diameter) in [
            ("LAB", 0.001, 0.1),
            ("PILOT", 1.0, 1.0),
            ("INDUSTRY", 1000.0, 10.0),
        ] {
            let c: Conditions = serde_json::from_value(json!({"scale":scale})).unwrap();
            let a = assemble(&model, &layout, &c).unwrap();
            let intake = a.graph.nodes.iter().find(|n| n.id == "placed-0").unwrap();
            let Unit::Intake(feed) = &intake.unit else {
                panic!("expected feed")
            };
            assert!((feed.water_kg_s(&model).unwrap() - 0.001 * volume).abs() < 1e-12);
            let evaporator = a.graph.nodes.iter().find(|n| n.id == "placed-2").unwrap();
            let Unit::Evaporate { heater, .. } = &evaporator.unit else {
                panic!("expected evaporator")
            };
            assert!((heater.fuel_kg_s - 0.0003 * volume).abs() < 1e-12);
            assert_eq!(evaporator.dimensions.diameter_m, diameter);
        }
        let c: Conditions = serde_json::from_value(json!({"scale":"INDUSTRY","fresh_water_kg_h":3.6,"units":{"placed-2":{"fuel_kg_h":1.08,"area_m2":std::f64::consts::PI,"water_removal_fraction":0.8},"placed-8":{"wash_water_kg_h":0.36}}})).unwrap();
        let a = assemble(&model, &layout, &c).unwrap();
        let e = a.graph.nodes.iter().find(|n| n.id == "placed-2").unwrap();
        assert_eq!(e.dimensions.diameter_m, 2.0);
        assert_eq!(e.dimensions.height_m, 10.0);
        let Unit::Evaporate {
            heater,
            water_removal_fraction,
            ..
        } = &e.unit
        else {
            panic!("expected evaporator")
        };
        assert!((heater.fuel_kg_s - 0.0003).abs() < 1e-12);
        assert_eq!(*water_removal_fraction, 0.8);
        let wash = a
            .graph
            .nodes
            .iter()
            .find(|n| n.id == internal("placed-8", "wash_supply"))
            .unwrap();
        let Unit::Intake(feed) = &wash.unit else {
            panic!("expected wash")
        };
        assert!((feed.water_kg_s(&model).unwrap() - 0.0001).abs() < 1e-12);
    }

    #[test]
    fn wet_product_returns_unavailable_quality_without_false_measurement() {
        let model = ProcessModel::builtin().unwrap();
        let layout = json!({"schema_version":1,"units":[{"id":"feed","type":"intake","x":0,"z":0,"rotation":0},{"id":"wet","type":"dryer","x":20,"z":0,"rotation":0}],"pipes":[{"id":"actual-pipe","from_unit":"feed","from_port":"out","to_unit":"wet","to_port":"in"}]});
        let result = solve_json(
            &model,
            &layout.to_string(),
            r#"{"units":{"wet":{"fuel_kg_h":0}}}"#,
        )
        .unwrap();
        let m = &result["snapshot"]["metrics"];
        assert!(m["product_kg_h"].as_f64().unwrap() > 0.0);
        for field in [
            "purity",
            "recovery",
            "revenue_h",
            "margin_h",
            "specific_energy_mj_kg",
        ] {
            assert!(m[field].is_null());
        }
        assert_eq!(result["balances"]["overall"]["closes"], true);
        let metadata = RecordMetadata {
            id: RecordId(1),
            date: GameDateTime {
                day: 1,
                second_of_day: 0,
            },
            purpose: "pilot".into(),
            method: "M9 calculated process".into(),
            aliquot: "pilot-1".into(),
            conditions: BTreeMap::new(),
            notes: String::new(),
        };
        let record = public_record(&result, metadata).unwrap();
        assert!(record.steps.is_empty());
        assert!(
            record
                .metadata
                .notes
                .contains(crate::translation::saved::PROCESS_NOTE_ESTIMATED)
        );
        assert!(record.metadata.notes.contains("actual-pipe"));
        record.validate().unwrap();
    }
}
