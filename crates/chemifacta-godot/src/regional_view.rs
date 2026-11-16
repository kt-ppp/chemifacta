//! Explicit presentation DTOs for regional industry. Physical save inventories
//! and hidden deposits are never reflected into screen dictionaries.
use std::collections::{BTreeMap, BTreeSet};

use chemifacta_core::{element::ElementTable, formula::Formula};
use chemifacta_economy::regional::{
    FactoryMethod, FactoryQuote, FactoryReason, OperationSettings, RegionalIndustry,
    WaterSourceKind,
};
use chemifacta_environment::{Point, Stock};
use chemifacta_industry::Material;
use chemifacta_lab::{ChemicalAmount, Vessel, VesselSpec};
use chemifacta_world::Region;
use serde::{Deserialize, Serialize};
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
        // CH1c-2: the lead chamber's streams in their usual order.
        "H2O4S" => "H2SO4",
        "HNaO4S" => "NaHSO4",
        "NNaO3" => "NaNO3",
        "O2S" => "SO2",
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
    let mut view = json!({"ok":true,"candidate_id":quote.candidate.0,"x_m":quote.position.x_m,"z_m":quote.position.z_m,
        "method":method_name(quote.method),"method_code":method_code(quote.method),"construction_cost":quote.construction_silver,"sources":sources,
        "size":quote.size,"equipment_count":quote.equipment_count,"capacity_factor":quote.capacity_factor,
        "start_day":day+1,"product_kg_per_day":quote.product_kg_per_day});
    // CH1c-2: where a sulfate works would take its acid (codes only).
    if let Some(supply) = quote.acid_supply {
        view["acid_supply"] = crate::economy_session::acid::acid_supply_code(supply);
    }
    add_intakes(&mut view, quote);
    view
}
/// OPS1: the site's water intake choices (public: mapped water bodies and
/// their natural flow), the chosen one, the daily withdrawal and upkeep.
pub(crate) fn add_intakes(view: &mut Value, quote: &FactoryQuote) {
    let withdrawal = quote.water_liters_per_day;
    view["intakes"] = quote
        .intakes
        .iter()
        .map(|o| {
            json!({"node":o.node.0,"kind":intake_kind_code(o.kind),"x_m":o.position.x_m,"z_m":o.position.z_m,
                "flow_m3_per_day":o.flow_liters_per_day as f64 / 1000.0,
                "flow_ratio":o.flow_ratio(withdrawal),"distance_km":o.distance_km,
                "transport_cost":o.transport_silver_per_day,"transport_days":o.transport_days})
        })
        .collect::<Vec<_>>()
        .into();
    view["intake_index"] = json!(quote.intake);
    view["water_m3_per_day"] = json!(withdrawal as f64 / 1000.0);
    view["upkeep_per_day"] = json!(quote.upkeep_silver_per_day);
    view["intake_default_flow_ratio"] = json!(
        OperationSettings::bundled()
            .map(|o| o.intake_default_flow_ratio)
            .unwrap_or(10)
    );
}
fn intake_kind_code(kind: WaterSourceKind) -> &'static str {
    match kind {
        WaterSourceKind::River => "river",
        WaterSourceKind::Lake => "lake",
    }
}
/// OPS1: the saved codes of a factory's last day (why it did not produce).
/// The sentences are built by the screen from the catalog.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SavedFactoryDay {
    /// The regional day the codes describe.
    pub(crate) day: u64,
    pub(crate) reasons: Vec<FactoryReason>,
}
/// The codes of a planet day's factories worth saving (those with reasons).
pub(crate) fn saved_factory_days(
    day: u64,
    factories: &BTreeMap<u64, chemifacta_economy::regional::FactoryDay>,
) -> BTreeMap<u64, SavedFactoryDay> {
    factories
        .iter()
        .filter_map(|(&id, d)| {
            let reasons = d.reasons();
            (!reasons.is_empty()).then_some((id, SavedFactoryDay { day, reasons }))
        })
        .collect()
}
fn reason_view(reason: &FactoryReason) -> Value {
    let (kind, material, arrival) = match reason {
        FactoryReason::Water { material } => ("water", Some(*material), None),
        FactoryReason::Unavailable { material } => ("unavailable", Some(*material), None),
        FactoryReason::DepositInsufficient { material } => ("deposit", Some(*material), None),
        FactoryReason::FreightCapacity { material } => ("freight_capacity", Some(*material), None),
        FactoryReason::PurchaseFunds { material } => ("purchase_funds", Some(*material), None),
        FactoryReason::InTransit {
            material,
            arrival_day,
        } => ("in_transit", Some(*material), *arrival_day),
        FactoryReason::ArrivedToday { material } => ("arrived_today", Some(*material), None),
        FactoryReason::RoadFlooded { material } => ("road_flooded", Some(*material), None),
        FactoryReason::IntakeSalted { material } => ("intake_salted", Some(*material), None),
        FactoryReason::OperatingFunds => ("operating_funds", None, None),
        FactoryReason::Missing { material } => ("missing", Some(*material), None),
    };
    json!({"kind":kind,"material":material.map(material_label),"arrival_day":arrival})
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
        // CH1b (phase4-sulfuric-acid.md 文言: 物質).
        Material::Pyrite => source("RUST_REGIONAL_MATERIAL_PYRITE"),
        Material::Nitre => source("RUST_REGIONAL_MATERIAL_NITRE"),
    }
}
/// CH1c-2: a stable code of a regional feed (the screen looks up its words).
fn material_code(material: Material) -> &'static str {
    match material {
        Material::Salt => "salt",
        Material::Brine => "brine",
        Material::Limestone => "limestone",
        Material::FuelCarbon => "fuel_carbon",
        Material::ReducingCarbon => "reducing_carbon",
        Material::Water => "water",
        Material::SulfuricAcid => "sulfuric_acid",
        Material::Sulfur => "sulfur",
        Material::Ammonia => "ammonia",
        Material::CarbonDioxide => "carbon_dioxide",
        Material::Product => "product",
        Material::SolidWaste => "solid_waste",
        Material::LiquidWaste => "liquid_waste",
        Material::RecoveredAcid => "recovered_acid",
        Material::Pyrite => "pyrite",
        Material::Nitre => "nitre",
    }
}
/// Display name of a factory method (`method`). Screens match `method_code`.
pub(crate) fn method_name(method: FactoryMethod) -> &'static str {
    match method {
        FactoryMethod::Sulfate => crate::translation::source("RUST_INDUSTRY_ROUTE_SULFATE"),
        FactoryMethod::Ammonia => crate::translation::source("RUST_INDUSTRY_ROUTE_AMMONIA"),
        // CH1b (phase4-sulfuric-acid.md 文言: 製法「鉛室法」).
        FactoryMethod::LeadChamber => {
            crate::translation::source("RUST_INDUSTRY_ROUTE_LEAD_CHAMBER")
        }
    }
}
/// Stable codes for the screen to look up its own wording.
fn method_code(method: chemifacta_economy::regional::FactoryMethod) -> &'static str {
    match method {
        chemifacta_economy::regional::FactoryMethod::Sulfate => "sulfate",
        chemifacta_economy::regional::FactoryMethod::Ammonia => "ammonia",
        chemifacta_economy::regional::FactoryMethod::LeadChamber => "lead_chamber",
    }
}
/// OPS1 status code of a factory: its player state (paused, crew being
/// reassembled) before its last day's status (`stopped`: short of silver).
fn status_code(factory: &chemifacta_economy::regional::Factory) -> &'static str {
    use chemifacta_economy::regional::FactoryStatus;
    if factory.paused() {
        return "paused";
    }
    if factory.reassembly_until().is_some() {
        return "reassembling";
    }
    match factory.status {
        FactoryStatus::Running => "running",
        FactoryStatus::Waiting => "waiting",
        FactoryStatus::Stopped => "stopped",
    }
}
pub(crate) fn industry_view(
    runtime: Option<&RegionalIndustry>,
    legacy: &Vessel,
    days: Option<&BTreeMap<u64, SavedFactoryDay>>,
) -> Result<Value, String> {
    let mut factories = Vec::new();
    let operation = OperationSettings::bundled().map_err(|e| e.to_string())?;
    if let Some(runtime) = runtime {
        for factory in runtime.factories().values() {
            // CH1c-2: `material` is the code the screen names (「硝石」).
            let inputs: Vec<_>=factory.feeds.iter().map(|f|Ok(json!({"component":material_label(f.material),"material":material_code(f.material),"kg_per_day":f.daily_stock.total().map_err(|e|e.to_string())?.0 as f64/1e9}))).collect::<Result<_,String>>()?;
            let emissions: Vec<_> = factory
                .outputs
                .iter()
                // CH1c-2: the product (soda ash or the acid) is not an
                // emission; it goes to the warehouse.
                .filter(|(port, _)| {
                    port.as_str() != factory.product().port()
                        && port.as_str() != "product"
                        && port.as_str() != "hydrochloric-acid"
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
            let status = status_code(factory);
            // OPS1: the water intake the factory was built with (its water
            // ports' source point; saves from before OPS1 keep theirs).
            let intake = factory
                .feeds
                .iter()
                .find(|f| f.material == Material::Water)
                .and_then(|f| {
                    let node = runtime.logistics().network().nodes().get(&f.source.node)?;
                    Some(json!({"node":f.source.node.0,"x_m":node.position.x_m,"z_m":node.position.z_m,
                        "kind":if matches!(f.source.origin, chemifacta_industry::Origin::Lake(_)) {"lake"} else {"river"}}))
                });
            // The last day's reasons, while they still describe this factory.
            let reasons: Vec<_> = days
                .and_then(|d| d.get(&factory.id))
                .filter(|d| d.day == runtime.day() && matches!(status, "waiting" | "stopped"))
                .map(|d| d.reasons.iter().map(reason_view).collect())
                .unwrap_or_default();
            // CH1c-2: the product, and where an acid-taking works takes its
            // next acid lot (「硫酸：倉庫の硫酸を使います」 and so on).
            let acid_supply = runtime
                .factory_acid_supply(factory.id)
                .map_err(|e| e.to_string())?
                .map_or(Value::Null, crate::economy_session::acid::acid_supply_code);
            let purification_settings = factory.brine_purification.as_ref().map(|d| d.conditions);
            let purification_active = factory.method.soda_route().is_some_and(|route| {
                chemifacta_industry::capital::purification_active(route, &factory.soda_settings())
            });
            factories.push(json!({"id":factory.id,"x_m":factory.position.x_m,"z_m":factory.position.z_m,
                "component":factory.product().component(),"acid_supply":acid_supply,
                "method":method_name(factory.method),"method_code":method_code(factory.method),"status":status,"reasons":reasons,"intake":intake,
                "crew_ready_day":factory.reassembly_until(),"reassembly_days":operation.crew_reassembly_days,
                "upkeep_per_day":factory.upkeep_silver_per_day().map_err(|e| e.to_string())?,
                "product_kg_per_day":factory.product_kg_per_day,
                "operating_cost_per_day":factory.operating_silver_per_day,"inputs":inputs,"emissions":emissions,
                "size":factory.size,"capacity_factor":factory.capacity_factor,
                "ammonia_recovery_conditions":factory.ammonia_recovery_conditions,
                "purification_active":purification_active,"purification_settings":purification_settings,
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
        use chemifacta_economy::regional::FactoryProduct;
        for (product, label) in [
            (FactoryProduct::SodaAsh, "RUST_REGIONAL_MATERIAL_SODA"),
            // CH1b: the region's sulfuric acid (lead-chamber warehouses and
            // acid received from other regions).
            (FactoryProduct::SulfuricAcid, "RUST_REGIONAL_MATERIAL_ACID"),
        ] {
            let mut mass = 0.0;
            let mut component_mass = 0.0;
            let component = chemifacta_environment::Chemical::new(
                product.component(),
                match product {
                    FactoryProduct::SodaAsh => chemifacta_environment::Phase::Solid,
                    FactoryProduct::SulfuricAcid => chemifacta_environment::Phase::Liquid,
                },
            )
            .map_err(|e| e.to_string())?;
            // W3: the product received from other regions is sold and
            // delivered too.
            for stock in product_warehouses(runtime, product)
                .map(|(_, s)| s)
                .chain(runtime.depot().get(product.cargo()))
            {
                mass += stock.total().map_err(|e| e.to_string())?.0 as f64 / 1e9;
                component_mass += stock.mass(&component).0 as f64 / 1e9;
            }
            if mass > 0.0 {
                let label = match label {
                    "RUST_REGIONAL_MATERIAL_SODA" => {
                        crate::translation::source("RUST_REGIONAL_MATERIAL_SODA")
                    }
                    _ => crate::translation::source("RUST_REGIONAL_MATERIAL_ACID"),
                };
                let mut row = json!({"component":product.component(),"label":label,"mass_kg":mass,"purity":Value::Null});
                // CH1b: the acid's strength for 「硫酸（%s%%）」 (the works'
                // own record; the buyer reads it again when buying).
                if product == FactoryProduct::SulfuricAcid {
                    row["h2so4_mass_fraction"] = json!(component_mass / mass);
                }
                warehouse.push(row);
            }
        }
    }
    Ok(
        json!({"ok":true,"factories":factories,"warehouse":warehouse,"regional_enabled":runtime.is_some()}),
    )
}
/// The product of a market component (CH1b: sulfuric acid; else soda ash).
pub(crate) fn product_of(component: &str) -> chemifacta_economy::regional::FactoryProduct {
    use chemifacta_economy::regional::FactoryProduct;
    if component == FactoryProduct::SulfuricAcid.component() {
        FactoryProduct::SulfuricAcid
    } else {
        FactoryProduct::SodaAsh
    }
}
/// The warehouses of the factories making `product` (CH1b: a soda sale
/// never takes acid lots, nor an acid sale soda).
pub(crate) fn product_warehouses(
    runtime: &RegionalIndustry,
    product: chemifacta_economy::regional::FactoryProduct,
) -> impl Iterator<Item = (u64, &Stock)> {
    runtime
        .warehouse()
        .iter()
        .filter(move |(id, _)| {
            runtime
                .factories()
                .get(id)
                .is_some_and(|f| f.product() == product)
        })
        .map(|(id, s)| (*id, s))
}
pub(crate) fn warehouse_vessel(runtime: &RegionalIndustry) -> Result<Vessel, String> {
    product_vessel(
        runtime,
        chemifacta_economy::regional::FactoryProduct::SodaAsh,
    )
}
/// A region's whole stock of `product` (its factories' warehouses, then the
/// lots received from other regions) as one lot. Soda ash is a dry solid
/// lot; acid keeps its phases (a liquid for the buyer's acid assay).
pub(crate) fn product_vessel(
    runtime: &RegionalIndustry,
    product: chemifacta_economy::regional::FactoryProduct,
) -> Result<Vessel, String> {
    use chemifacta_economy::regional::FactoryProduct;
    let mut result = Vessel::empty(VesselSpec::beaker(1e6));
    // Factory warehouses, then the product received from other regions (W3).
    for stock in product_warehouses(runtime, product)
        .map(|(_, s)| s)
        .chain(runtime.depot().get(product.cargo()))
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
            let phase = match (product, c.phase()) {
                (FactoryProduct::SodaAsh, _) => chemifacta_lab::Phase::Solid,
                (_, chemifacta_environment::Phase::Solid) => chemifacta_lab::Phase::Solid,
                (_, chemifacta_environment::Phase::Liquid) => chemifacta_lab::Phase::Liquid,
                (_, chemifacta_environment::Phase::Gas) => chemifacta_lab::Phase::Gas,
                (_, chemifacta_environment::Phase::Aqueous) => chemifacta_lab::Phase::Aqueous,
            };
            if let Some(old) = result
                .inventory
                .iter_mut()
                .find(|n| n.formula == formula && n.phase == phase)
            {
                old.mol += mol;
            } else {
                result.inventory.push(ChemicalAmount {
                    formula,
                    phase,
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
        "air" | "air_so2" | "air_no2" => {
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
                let at = Point { x_m: x, z_m: z };
                if mode == "air" {
                    let i = env.hcl_air_indicator(at).map_err(|e| e.to_string())?;
                    points.push(json!({"id":id,"x_m":x,"z_m":z,"chloride_mg_l":Value::Null,"ph":Value::Null,"ph_reason":"","hcl_ug_m3":i.value,"outside_reference":i.outside_reference,"mass_kg":0.0}));
                    continue;
                }
                // CH1b: SO2 / NO2 at ground level against the WHO 2021
                // 24-hour guideline (values and codes only; CH1c-2 writes
                // the legend).
                let i = if mode == "air_so2" {
                    env.so2_air_indicator(at)
                } else {
                    env.no2_air_indicator(at)
                }
                .map_err(|e| e.to_string())?;
                points.push(json!({"id":id,"x_m":x,"z_m":z,"chloride_mg_l":Value::Null,"ph":Value::Null,"ph_reason":"","hcl_ug_m3":Value::Null,"ug_m3":i.value,"reference_ug_m3":i.upper_reference,"reference_source":i.source,"outside_reference":i.outside_reference,"mass_kg":0.0}));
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
