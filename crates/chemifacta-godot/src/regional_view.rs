//! Explicit presentation DTOs for regional industry. Physical save inventories
//! and hidden deposits are never reflected into screen dictionaries.
use std::collections::{BTreeMap, BTreeSet};

use chemifacta_core::{element::ElementTable, formula::Formula};
use chemifacta_economy::regional::{FactoryMethod, FactoryQuote, RegionalIndustry};
use chemifacta_environment::{Point, Stock};
use chemifacta_industry::Material;
use chemifacta_lab::{ChemicalAmount, Vessel, VesselSpec};
use chemifacta_world::Region;
use serde_json::{Value, json};

pub(crate) fn stock_rows(stock: &Stock) -> Vec<Value> {
    stock.entries().iter().map(|(c, m)| {
        let component = component_name(c.formula());
        json!({"component":component,"label":component_label(component),"kg_per_day":m.0 as f64/1e9})
    }).collect()
}
fn component_name(formula: &str) -> &str {
    match formula {
        "CNa2O3" => "Na2CO3",
        "ClNa" => "NaCl",
        "ClH" => "HCl",
        "Cl2Ca" => "CaCl2",
        _ => formula,
    }
}
fn component_label(formula: &str) -> &str {
    match formula {
        "Na2CO3" => crate::translation::source("RUST_REGIONAL_MATERIAL_SODA"),
        "NaCl" => crate::translation::source("RUST_REGIONAL_MATERIAL_SALT"),
        "H2O" => crate::translation::source("RUST_REGIONAL_MATERIAL_WATER"),
        "HCl" => crate::translation::source("RUST_REGIONAL_MATERIAL_HYDROGEN_CHLORIDE"),
        _ => formula,
    }
}
pub(crate) fn quote_view(quote: &FactoryQuote, day: u64, region: &Region) -> Value {
    let mut supplies = BTreeMap::new();
    for feed in &quote.feeds {
        let terrain = region.truth().terrain();
        let position = terrain
            .position(chemifacta_world::Cell {
                x: feed.source.node.0 % terrain.side(),
                z: feed.source.node.0 / terrain.side(),
            })
            .unwrap_or(quote.position);
        let material = material_label(feed.material);
        supplies.entry((material,position.x_m,position.z_m)).or_insert_with(||json!({
            "material":material,"x_m":position.x_m,"z_m":position.z_m,
            "label":crate::translation::format_source("RUST_REGIONAL_SOURCE_LOCATION", &[("{}", material.to_string()), ("{:.2}", format!("{:.2}", position.x_m as f64/1000.0)), ("{:.2}", format!("{:.2}", position.z_m as f64/1000.0))]),
            "transport_days":feed.route.duration_seconds.div_ceil(86400).max(1),
            "transport_cost":feed.route.cost_microcredits.div_ceil(1_000_000),
        }));
    }
    let sources: Vec<_> = supplies.into_values().collect();
    json!({"ok":true,"candidate_id":quote.candidate.0,"x_m":quote.position.x_m,"z_m":quote.position.z_m,
        "method":method_name(quote.method),"method_code":method_code(quote.method),"construction_cost":quote.construction_silver,"sources":sources,
        "size":quote.size,"equipment_count":quote.equipment_count,"capacity_factor":quote.capacity_factor,
        "start_day":day+1,"product_kg_per_day":quote.product_kg_per_day})
}
/// Display name of a regional feed or product (the upstream crate keeps only
/// the ledger's stored original, `chemifacta_economy::saved::material`).
pub(crate) fn material_label(material: Material) -> &'static str {
    use crate::translation::source;
    match material {
        Material::Salt => source("RUST_REGIONAL_MATERIAL_SALT"),
        Material::Brine => source("RUST_REGIONAL_MATERIAL_BRINE"),
        Material::Limestone => source("RUST_REGIONAL_MATERIAL_LIMESTONE"),
        Material::FuelCarbon | Material::ReducingCarbon => source("RUST_REGIONAL_MATERIAL_CARBON"),
        Material::Water => source("RUST_REGIONAL_MATERIAL_WATER"),
        Material::SulfuricAcid => source("RUST_REGIONAL_MATERIAL_ACID"),
        Material::Sulfur => source("RUST_REGIONAL_MATERIAL_SULFUR"),
        Material::Ammonia => source("RUST_REGIONAL_MATERIAL_AMMONIA"),
        Material::CarbonDioxide => source("RUST_REGIONAL_MATERIAL_CO2"),
        Material::Product => source("RUST_REGIONAL_MATERIAL_SODA"),
        Material::SolidWaste => source("RUST_REGIONAL_MATERIAL_RESIDUE"),
        Material::LiquidWaste => source("RUST_REGIONAL_MATERIAL_WASTE"),
        Material::RecoveredAcid => source("RUST_REGIONAL_MATERIAL_RECOVERED_ACID"),
    }
}
/// Display name of a factory method (`method`). Screens match `method_code`.
pub(crate) fn method_name(method: FactoryMethod) -> &'static str {
    match method {
        FactoryMethod::Sulfate => crate::translation::source("RUST_INDUSTRY_ROUTE_SULFATE"),
        FactoryMethod::Ammonia => crate::translation::source("RUST_INDUSTRY_ROUTE_AMMONIA"),
    }
}
/// Stable codes for the screen to look up its own wording.
fn method_code(method: chemifacta_economy::regional::FactoryMethod) -> &'static str {
    match method {
        chemifacta_economy::regional::FactoryMethod::Sulfate => "sulfate",
        chemifacta_economy::regional::FactoryMethod::Ammonia => "ammonia",
    }
}
fn status_code(status: chemifacta_economy::regional::FactoryStatus) -> &'static str {
    match status {
        chemifacta_economy::regional::FactoryStatus::Running => "running",
        chemifacta_economy::regional::FactoryStatus::Waiting => "waiting",
        chemifacta_economy::regional::FactoryStatus::Stopped => "stopped",
    }
}
pub(crate) fn industry_view(
    runtime: Option<&RegionalIndustry>,
    legacy: &Vessel,
) -> Result<Value, String> {
    let mut factories = Vec::new();
    if let Some(runtime) = runtime {
        for factory in runtime.factories().values() {
            let inputs: Vec<_>=factory.feeds.iter().map(|f|Ok(json!({"component":material_label(f.material),"kg_per_day":f.daily_stock.total().map_err(|e|e.to_string())?.0 as f64/1e9}))).collect::<Result<_,String>>()?;
            let emissions: Vec<_> = factory
                .outputs
                .iter()
                .filter(|(port, _)| {
                    port.as_str() != "product" && port.as_str() != "hydrochloric-acid"
                })
                .flat_map(|(_, s)| stock_rows(s))
                .collect();
            let missing: Vec<_> = factory
                .feeds
                .iter()
                .filter(|f| {
                    f.daily_stock
                        .entries()
                        .iter()
                        .any(|(c, m)| f.stock.mass(c).0 < m.0)
                })
                .map(|f| material_label(f.material))
                .collect();
            factories.push(json!({"id":factory.id,"x_m":factory.position.x_m,"z_m":factory.position.z_m,
                "method":method_name(factory.method),"method_code":method_code(factory.method),"status":status_code(factory.status),"product_kg_per_day":factory.product_kg_per_day,
                "operating_cost_per_day":factory.operating_silver_per_day,"inputs":inputs,"emissions":emissions,
                "size":factory.size,"capacity_factor":factory.capacity_factor,
                "ammonia_recovery_conditions":factory.ammonia_recovery_conditions,
                "waiting_days":factory.waiting_days,"missing_materials":missing,"start_day":factory.start_day}));
        }
    }
    let mut warehouse = Vec::new();
    let elements = ElementTable::builtin().map_err(|e| e.to_string())?;
    let legacy_mass = legacy.inventory.iter().try_fold(0.0, |sum, n| {
        Ok::<_, String>(
            sum + n.mol
                * Formula::parse(&n.formula, &elements)
                    .map_err(|e| e.to_string())?
                    .molar_mass(&elements)
                    .map_err(|e| e.to_string())?
                    .0,
        )
    })?;
    if legacy_mass > 0.0 {
        warehouse.push(
            json!({"component":"NaCl","label":crate::translation::source("RUST_REGIONAL_MATERIAL_SALT"),"mass_kg":legacy_mass,"purity":Value::Null}),
        );
    }
    if let Some(runtime) = runtime {
        let mut mass = 0.0;
        for stock in runtime.warehouse().values() {
            mass += stock.total().map_err(|e| e.to_string())?.0 as f64 / 1e9;
        }
        // W3: soda ash received from other regions is sold and delivered too.
        if let Some(stock) = runtime.depot().get("soda_ash") {
            mass += stock.total().map_err(|e| e.to_string())?.0 as f64 / 1e9;
        }
        if mass > 0.0 {
            warehouse.push(json!({"component":"Na2CO3","label":crate::translation::source("RUST_REGIONAL_MATERIAL_SODA"),"mass_kg":mass,"purity":Value::Null}));
        }
    }
    Ok(
        json!({"ok":true,"factories":factories,"warehouse":warehouse,"regional_enabled":runtime.is_some()}),
    )
}
pub(crate) fn warehouse_vessel(runtime: &RegionalIndustry) -> Result<Vessel, String> {
    let mut result = Vessel::empty(VesselSpec::beaker(1e6));
    // Factory warehouses, then soda ash received from other regions (W3).
    for stock in runtime
        .warehouse()
        .values()
        .chain(runtime.depot().get("soda_ash"))
    {
        let elements = ElementTable::builtin().map_err(|e| e.to_string())?;
        for (c, m) in stock.entries() {
            let formula = component_name(c.formula()).to_string();
            let mol = m.0 as f64
                / 1e9
                / Formula::parse(&formula, &elements)
                    .map_err(|e| e.to_string())?
                    .molar_mass(&elements)
                    .map_err(|e| e.to_string())?
                    .0;
            if let Some(old) = result.inventory.iter_mut().find(|n| n.formula == formula) {
                old.mol += mol;
            } else {
                result.inventory.push(ChemicalAmount {
                    formula,
                    phase: chemifacta_lab::Phase::Solid,
                    mol,
                });
            }
        }
    }
    Ok(result)
}
#[derive(Clone)]
pub(crate) struct RegionalMap {
    river_nodes: BTreeSet<u32>,
    extent_m: u32,
    pub(crate) market_node: chemifacta_logistics::NodeId,
}
impl RegionalMap {
    pub(crate) fn new(region: &Region) -> Self {
        let terrain = region.truth().terrain();
        let river_nodes = region
            .truth()
            .rivers()
            .iter()
            .flat_map(|r| &r.path)
            .map(|c| c.z * terrain.side() + c.x)
            .collect();
        Self {
            river_nodes,
            extent_m: terrain.extent_m(),
            market_node: region
                .truth()
                .cities()
                .first()
                .and_then(|c| terrain.cell_at(c.position))
                .map(|c| chemifacta_logistics::NodeId(c.z * terrain.side() + c.x))
                .unwrap_or(chemifacta_logistics::NodeId(0)),
        }
    }
}
pub(crate) fn environment_view(
    runtime: &RegionalIndustry,
    map: &RegionalMap,
    mode: &str,
) -> Result<Value, String> {
    let env = runtime.environment();
    let mut points = Vec::new();
    match mode {
        "water" => {
            let mut ids: BTreeSet<u32> = map
                .river_nodes
                .iter()
                .copied()
                .filter(|id| env.water_nodes().contains_key(id))
                .collect();
            if let Some(id) = env.lake_node() {
                ids.insert(id);
            }
            for factory in runtime.factories().values() {
                if let Some(id) = env
                    .world_grid()
                    .and_then(|g| g.water_node_at(factory.position))
                {
                    ids.insert(id);
                }
            }
            for id in ids {
                let node = &env.water_nodes()[&id];
                let i = env.water_indicators(id).map_err(|e| e.to_string())?;
                let is_lake = matches!(node.kind, chemifacta_environment::WaterKind::Lake { .. });
                points.push(json!({"id":id,"x_m":node.position.x_m,"z_m":node.position.z_m,"chloride_mg_l":i.chloride.value,"ph":i.ph.value,
                    "is_lake":is_lake,"reference_applies":!is_lake,
                    "ph_reason":if i.ph.value.is_none(){crate::translation::source("RUST_ENVIRONMENT_PH_UNAVAILABLE")}else{""},
                    "hcl_ug_m3":Value::Null,"outside_reference":if is_lake{None}else{i.chloride.outside_reference},"mass_kg":0.0}));
            }
        }
        "air" => {
            let extent = map.extent_m;
            let mut positions: BTreeSet<(i64, i64)> = (0..=extent)
                .step_by(2000)
                .flat_map(|x| {
                    (0..=extent)
                        .step_by(2000)
                        .map(move |z| (i64::from(x), i64::from(z)))
                })
                .collect();
            for f in runtime.factories().values() {
                positions.insert((i64::from(f.position.x_m) + 100, i64::from(f.position.z_m)));
            }
            for (id, (x, z)) in positions.into_iter().enumerate() {
                let i = env
                    .hcl_air_indicator(Point { x_m: x, z_m: z })
                    .map_err(|e| e.to_string())?;
                points.push(json!({"id":id,"x_m":x,"z_m":z,"chloride_mg_l":Value::Null,"ph":Value::Null,"ph_reason":"","hcl_ug_m3":i.value,"outside_reference":i.outside_reference,"mass_kg":0.0}));
            }
        }
        "land" => {
            let mut ids: BTreeSet<_> = env
                .land_cells()
                .values()
                .filter(|c| !c.stock.entries().is_empty())
                .map(|c| c.id)
                .collect();
            for f in runtime.factories().values() {
                if let Some(id) = env.world_grid().and_then(|g| g.land_cell_at(f.position)) {
                    ids.insert(id);
                }
            }
            for id in ids {
                let cell = &env.land_cells()[&id];
                points.push(json!({"id":id,"x_m":cell.position.x_m,"z_m":cell.position.z_m,"chloride_mg_l":Value::Null,"ph":Value::Null,"ph_reason":"","hcl_ug_m3":Value::Null,"outside_reference":Value::Null,"mass_kg":cell.stock.total().map_err(|e|e.to_string())?.0 as f64/1e9}));
            }
        }
        _ => return Err(crate::translation::source("RUST_COMMON_ERROR_INPUT").into()),
    }
    Ok(json!({"ok":true,"mode":mode,"day":env.day(),"points":points}))
}
