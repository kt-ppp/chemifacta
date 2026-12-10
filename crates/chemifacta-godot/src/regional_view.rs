//! Explicit presentation DTOs for regional industry. Physical save inventories
//! and hidden deposits are never reflected into screen dictionaries.
use std::collections::{BTreeMap, BTreeSet};

use chemifacta_core::{element::ElementTable, formula::Formula};
use chemifacta_economy::regional::{
    Factory, FactoryMethod, FactoryQuote, FactoryReason, KnownFactoryQuote, OperationSettings,
    RegionalIndustry, WaterSourceKind,
};
use chemifacta_environment::{Chemical, Phase, Point, Stock};
use chemifacta_industry::Material;
use chemifacta_lab::{ChemicalAmount, Vessel, VesselSpec};
use chemifacta_world::Region;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[cfg(test)]
pub(crate) fn stock_rows(stock: &Stock) -> Vec<Value> {
    let mut entries: Vec<_> = stock
        .entries()
        .iter()
        .map(|(c, m)| (c.clone(), m.0))
        .collect();
    entries.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    entries.iter().map(|(c, ug)| chemical_row(c, *ug)).collect()
}
/// ECON2b-2: for each merchant chemical the works has bought, the mean price
/// it paid on its latest day of buying it and the outside supply's share.
fn merchant_purchases_view(factory: &Factory) -> Vec<Value> {
    factory
        .merchant_last
        .iter()
        // HP1e-2: a chamber on ammonia no longer buys its pot's acid.
        .filter(|(chemical, _)| {
            !(factory.ammonia_nox
                && **chemical == chemifacta_economy::MerchantChemical::SulfuricAcid)
        })
        .map(|(chemical, record)| {
            json!({"chemical":chemical,"silver_per_kg":record.silver_per_kg(),
                "outside_share":record.outside_share()})
        })
        .collect()
}
fn hcl_absorber_view(
    factory: &Factory,
    runtime: Option<&RegionalIndustry>,
    operated: bool,
) -> Value {
    if factory.method != FactoryMethod::Sulfate {
        return Value::Null;
    }
    let hcl_chem = Chemical::new("HCl", Phase::Gas).ok();
    let raw_hcl_kg = hcl_chem
        .as_ref()
        .and_then(|c| {
            factory
                .outputs
                .get("hcl-emission")
                .and_then(|s| s.entries().get(c))
        })
        .map_or(0.0, |m| m.0 as f64 / 1e9);
    let quote = runtime.and_then(|rt| rt.hcl_absorber_quote(factory.id).ok());
    let nacl_kg = runtime
        .and_then(|rt| rt.leblanc_salt_kg_per_day(factory.id).ok())
        .unwrap_or(0.0);
    match &factory.hcl_absorber {
        Some(abs) => json!({
            "attached": true,
            "cost_silver": quote.map(|q| q.0),
            "default_water_t_per_day": quote.map(|q| q.1 / 1000.0),
            "max_water_t_per_day": quote.map(|q| q.2 / 1000.0),
            "water_per_kg_nacl": abs.water_per_kg_nacl,
            "water_t_per_day": (abs.water_per_kg_nacl * nacl_kg) / 1000.0,
            "recovered_t_per_day": abs.last_recovered_kg_per_day / 1000.0,
            "hcl_percent": abs.last_hcl_mass_fraction * 100.0,
            "emitted_hcl_kg_per_day": if operated { abs.last_emitted_hcl_kg_per_day } else { raw_hcl_kg },
            "recovery_percent": abs.last_recovery_fraction * 100.0,
        }),
        None => json!({
            "attached": false,
            "cost_silver": quote.map(|q| q.0),
            "default_water_t_per_day": quote.map(|q| q.1 / 1000.0),
            "max_water_t_per_day": quote.map(|q| q.2 / 1000.0),
            "emitted_hcl_kg_per_day": raw_hcl_kg,
        }),
    }
}

fn chemical_row(c: &Chemical, ug: u128) -> Value {
    let (base, charge) = formula_parts(c.formula());
    let component = conventional_formula(base, charge);
    json!({
        "component": component,
        "charge": charge,
        "phase": phase_code(c.phase()),
        "label": component_label(component),
        "kg_per_day": ug as f64 / 1e9,
    })
}
fn formula_parts(formula: &str) -> (&str, i32) {
    let Some((base, rest)) = formula.split_once('^') else {
        return (formula, 0);
    };
    let sign = if rest.ends_with('-') {
        -1
    } else if rest.ends_with('+') {
        1
    } else {
        return (formula, 0);
    };
    let digits = &rest[..rest.len() - 1];
    let mag: i32 = if digits.is_empty() {
        1
    } else {
        digits.parse().unwrap_or(1)
    };
    (base, sign * mag)
}
fn phase_code(phase: Phase) -> &'static str {
    match phase {
        Phase::Solid => "solid",
        Phase::Liquid => "liquid",
        Phase::Gas => "gas",
        Phase::Aqueous => "aqueous",
    }
}
fn conventional_formula(base: &str, charge: i32) -> &str {
    match (base, charge) {
        ("CNa2O3", 0) => "Na2CO3",
        ("CHNaO3", 0) => "NaHCO3",
        ("CCaO3", 0) => "CaCO3",
        ("CMgO3", 0) => "MgCO3",
        ("ClNa", 0) => "NaCl",
        ("Cl2Ca", 0) => "CaCl2",
        ("Cl2Mg", 0) => "MgCl2",
        ("ClH4N", 0) => "NH4Cl",
        ("ClK", 0) => "KCl",
        ("ClH", 0) => "HCl",
        ("H3N", 0) => "NH3",
        ("CaH2O2", 0) => "Ca(OH)2",
        ("H2MgO2", 0) => "Mg(OH)2",
        ("CaO4S", 0) => "CaSO4",
        ("Na2O4S", 0) => "Na2SO4",
        ("MgO4S", 0) => "MgSO4",
        ("H2O4S", 0) => "H2SO4",
        ("HNaO4S", 0) => "NaHSO4",
        ("NNaO3", 0) => "NaNO3",
        ("O2S", 0) => "SO2",
        ("HNO5S", 0) => "NOHSO4",
        ("HNaO", 0) => "NaOH",
        ("HKO", 0) => "KOH",
        ("CaH4O6S", 0) => "CaSO4·2H2O",
        ("H20Na2O14S", 0) => "Na2SO4·10H2O",
        ("H14MgO11S", 0) => "MgSO4·7H2O",
        ("Cl3H12KMgO6", 0) => "KMgCl3·6H2O",
        ("CH20Na2O13", 0) => "Na2CO3·10H2O",
        ("H4N", 1) => "NH4",
        ("O4S", -2) => "SO4",
        ("CHO3", -1) => "HCO3",
        ("HO", -1) => "OH",
        ("HO4S", -1) => "HSO4",
        ("HMgO", 1) => "MgOH",
        _ => base,
    }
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
fn quote_sources(
    feeds: &[chemifacta_economy::regional::Feed],
    fallback: chemifacta_world::Position,
    region: &Region,
) -> Vec<Value> {
    let mut supplies = BTreeMap::new();
    let terrain = region.truth().terrain();
    for feed in feeds {
        let position = terrain
            .position(chemifacta_world::Cell {
                x: feed.source.node.0 % terrain.side(),
                z: feed.source.node.0 / terrain.side(),
            })
            .unwrap_or(fallback);
        let material = material_label(feed.material);
        supplies.entry((material,position.x_m,position.z_m)).or_insert_with(||json!({
            "material":material,"x_m":position.x_m,"z_m":position.z_m,
            "label":crate::translation::format_source("RUST_REGIONAL_SOURCE_LOCATION", &[("{}", material.to_string()), ("{:.2}", format!("{:.2}", position.x_m as f64/1000.0)), ("{:.2}", format!("{:.2}", position.z_m as f64/1000.0))]),
            "transport_days":feed.route.duration_seconds.div_ceil(86400).max(1),
            "transport_cost":feed.route.cost_microcredits.div_ceil(1_000_000),
        }));
    }
    supplies.into_values().collect()
}
pub(crate) fn quote_view(quote: &FactoryQuote, day: u64, region: &Region) -> Value {
    let sources = quote_sources(&quote.feeds, quote.position, region);
    let mut view = json!({"ok":true,"candidate_id":quote.candidate.0,"x_m":quote.position.x_m,"z_m":quote.position.z_m,
        "method":method_name(quote.method),"method_code":method_code(quote.method),"construction_cost":quote.construction_silver,"sources":sources,
        "size":quote.size,"equipment_count":quote.equipment_count,"capacity_factor":quote.capacity_factor,
        "start_day":day+1,"product_kg_per_day":quote.product_kg_per_day});
    // CH1c-2: where a sulfate works would take its acid (codes only).
    if let Some(supply) = quote.acid_supply {
        view["acid_supply"] = crate::economy_session::acid::acid_supply_code_with(
            supply,
            crate::economy_session::acid::acid_merchant_price(&quote.feeds),
        );
    }
    add_intakes(&mut view, quote);
    view
}
pub(crate) fn known_quote_view(quote: &KnownFactoryQuote, day: u64, region: &Region) -> Value {
    match quote {
        KnownFactoryQuote::Estimated {
            quote,
            brine_analysis_day,
        } => {
            let mut view = quote_view(quote, day, region);
            view["brine_estimated"] = json!(true);
            view["brine_analysis_day"] = json!(brine_analysis_day);
            view["dissolved_salt"] = json!(
                quote
                    .settings
                    .brine_purification
                    .as_ref()
                    .is_some_and(|p| p.dissolved_salt)
            );
            if let Some(ref sw) = quote.saltworks
                && let Ok((wet_kg_per_day, dry_nacl_fraction)) =
                    chemifacta_economy::regional::saltworks_quote_metrics(sw, quote.size)
            {
                view["saltworks"] = json!({
                    "pond_area_m2": sw.installation.pond_area_m2,
                    "wet_product_kg_per_day": wet_kg_per_day,
                    "dry_nacl_fraction": dry_nacl_fraction,
                });
            }
            view
        }
        KnownFactoryQuote::UnanalysedBrine(u) => {
            let sources = quote_sources(&u.feeds, u.position, region);
            let mut view = json!({
                "ok": true,
                "candidate_id": u.candidate.0,
                "x_m": u.position.x_m,
                "z_m": u.position.z_m,
                "method": method_name(u.method),
                "method_code": method_code(u.method),
                "brine_estimated": false,
                "brine_analysis_day": Value::Null,
                "construction_cost": Value::Null,
                "sources": sources,
                "size": u.size,
                "equipment_count": Value::Null,
                "capacity_factor": u.capacity_factor,
                "start_day": day + 1,
                "product_kg_per_day": Value::Null,
                "intakes": [],
                "intake_index": Value::Null,
                "water_m3_per_day": Value::Null,
                "upkeep_per_day": Value::Null,
                "intake_default_flow_ratio": OperationSettings::bundled().map(|o| o.intake_default_flow_ratio).unwrap_or(2),
            });
            if let Some(supply) = u.acid_supply {
                view["acid_supply"] = crate::economy_session::acid::acid_supply_code_with(
                    supply,
                    crate::economy_session::acid::acid_merchant_price(&u.feeds),
                );
            }
            view
        }
    }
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
            .unwrap_or(2)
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
        FactoryReason::OutsideCap { material } => ("outside_cap", Some(*material), None),
        FactoryReason::OperatingFunds => ("operating_funds", None, None),
        FactoryReason::NoWarehouseAmmonia => ("no_warehouse_ammonia", None, None),
        FactoryReason::Damaged => ("damaged", None, None),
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
        // SALT1b-2 (salt1-salt-works.md: 「採塩（製塩所）」).
        FactoryMethod::Saltworks => crate::translation::source("RUST_INDUSTRY_ROUTE_SALTWORKS"),
    }
}
/// Stable codes for the screen to look up its own wording.
pub(crate) fn method_code(method: chemifacta_economy::regional::FactoryMethod) -> &'static str {
    match method {
        chemifacta_economy::regional::FactoryMethod::Sulfate => "sulfate",
        chemifacta_economy::regional::FactoryMethod::Ammonia => "ammonia",
        chemifacta_economy::regional::FactoryMethod::LeadChamber => "lead_chamber",
        chemifacta_economy::regional::FactoryMethod::Saltworks => "saltworks",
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
fn input_rows(feeds: &[chemifacta_economy::regional::Feed]) -> Result<Vec<Value>, String> {
    let mut by_label: BTreeMap<&'static str, (&'static str, u128)> = BTreeMap::new();
    for feed in feeds {
        let label = material_label(feed.material);
        let code = material_code(feed.material);
        let ug = feed.daily_stock.total().map_err(|e| e.to_string())?.0;
        by_label
            .entry(label)
            .and_modify(|(_, total)| *total = total.saturating_add(ug))
            .or_insert((code, ug));
    }
    let mut rows: Vec<_> = by_label.into_iter().collect();
    rows.sort_by(|a, b| b.1.1.cmp(&a.1.1).then_with(|| a.0.cmp(b.0)));
    Ok(rows
        .into_iter()
        .map(|(label, (code, ug))| {
            json!({"component": label, "material": code, "kg_per_day": ug as f64 / 1e9})
        })
        .collect())
}
fn emission_rows(factory: &chemifacta_economy::regional::Factory) -> Vec<Value> {
    if factory.method == FactoryMethod::Saltworks {
        return Vec::new();
    }
    let mut by_chemical: BTreeMap<Chemical, u128> = BTreeMap::new();
    for (port, stock) in &factory.outputs {
        // CH1c-2: the product (soda ash or the acid) is not an emission; it goes to the warehouse.
        if port.as_str() == factory.product().port()
            || port.as_str() == "product"
            || port.as_str() == "hydrochloric-acid"
        {
            continue;
        }
        for (c, m) in stock.entries() {
            by_chemical
                .entry(c.clone())
                .and_modify(|total| *total = total.saturating_add(m.0))
                .or_insert(m.0);
        }
    }
    let mut rows: Vec<_> = by_chemical.into_iter().collect();
    rows.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    rows.iter().map(|(c, ug)| chemical_row(c, *ug)).collect()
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
            // HP1e-2: without the nitre pot's ports on ammonia.
            let feeds: Vec<_> = factory
                .feeds
                .iter()
                .filter(|f| !factory.retired_pot_feed(f))
                .cloned()
                .collect();
            let inputs = input_rows(&feeds)?;
            let emissions = emission_rows(factory);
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
                .map_or(Value::Null, |supply| {
                    crate::economy_session::acid::acid_supply_code_with(
                        supply,
                        crate::economy_session::acid::factory_acid_price(factory),
                    )
                });
            let purification_settings = factory.brine_purification.as_ref().map(|d| d.conditions);
            let purification_active = factory.method.soda_route().is_some_and(|route| {
                chemifacta_industry::capital::purification_active(route, &factory.soda_settings())
            });
            let operated = factory.produced_days > 0;
            let saltworks_stock_kg = |port: &str| -> Result<f64, String> {
                Ok(factory
                    .outputs
                    .get(port)
                    .map(|s| s.total())
                    .transpose()
                    .map_err(|e| e.to_string())?
                    .map_or(0.0, |m| m.0 as f64 / 1e9))
            };
            let pond_area_m2 = factory
                .saltworks
                .as_ref()
                .map(|d| json!(d.installation.pond_area_m2))
                .unwrap_or(Value::Null);
            let (salt_kg_per_day, bittern_kg_per_day, gypsum_kg_per_day) =
                if factory.method == FactoryMethod::Saltworks && operated {
                    (
                        json!(saltworks_stock_kg(
                            chemifacta_industry::saltworks::PRODUCT_PORT
                        )?),
                        json!(saltworks_stock_kg(
                            chemifacta_industry::saltworks::BITTERN_PORT
                        )?),
                        json!(saltworks_stock_kg(
                            chemifacta_industry::saltworks::GYPSUM_PORT
                        )?),
                    )
                } else {
                    (Value::Null, Value::Null, Value::Null)
                };
            factories.push(json!({"id":factory.id,"x_m":factory.position.x_m,"z_m":factory.position.z_m,
                "component":factory.product().component(),"acid_supply":acid_supply,
                "method":method_name(factory.method),"method_code":method_code(factory.method),"status":status,"reasons":reasons,"intake":intake,
                "crew_ready_day":factory.reassembly_until(),"reassembly_days":operation.crew_reassembly_days,
                "upkeep_per_day":factory.upkeep_silver_per_day().map_err(|e| e.to_string())?,
                "product_kg_per_day":factory.product_kg_per_day,
                "pond_area_m2":pond_area_m2,"salt_kg_per_day":salt_kg_per_day,"bittern_kg_per_day":bittern_kg_per_day,"gypsum_kg_per_day":gypsum_kg_per_day,
                "operating_cost_per_day":factory.operating_silver_per_day,"inputs":inputs,"emissions":emissions,
                // ECON2b-2: what the works last paid the merchant market.
                "merchant_purchases":merchant_purchases_view(factory),
                // HP1d: where the makeup ammonia came from on its last day.
                "ammonia_makeup":factory.ammonia_makeup.map(|m| json!({
                    "warehouse_kg": m.warehouse_micrograms as f64 / 1e9,
                    "merchant_kg": m.merchant_micrograms as f64 / 1e9,
                })),
                "size":factory.size,"capacity_factor":factory.capacity_factor,
                "ammonia_recovery_conditions":factory.ammonia_recovery_conditions,
                "purification_active":purification_active,"purification_settings":purification_settings,
                "waiting_days":factory.waiting_days,"missing_materials":missing,"start_day":factory.start_day,
                // MET1c: 「焼鉱を倉庫に残す」 of a pyrite-fired lead chamber.
                "keep_cinder":factory.keep_cinder,
                // HP1e-2 「窒素の酸化物」 of a lead chamber.
                "lead_chamber":factory.lead_chamber.is_some(),
                "ammonia_nox":factory.ammonia_nox,
                "chamber_ammonia_kg_per_day":factory.chamber_ammonia_kg_per_day().map_err(|e| e.to_string())?,
                "pyrite_fired":factory.lead_chamber.as_ref().is_some_and(|d| d.conditions.source == chemifacta_core::sulfuric_acid::SulfurSource::Pyrite),
                // ACID2d-2: optional Leblanc HCl packed absorption tower.
                "hcl_absorber": hcl_absorber_view(factory, Some(runtime), operated),
                // ACID2e: accident damage & repair cost.
                "damaged": factory.damaged.map(|d| d.code()),
                "repair_silver": runtime.factory_repair_cost(factory.id).ok().flatten()}));
            // PET1c-2: the acid in this works' own warehouse, which the
            // petroleum bench can draw on.
            if factory.product() == chemifacta_economy::regional::FactoryProduct::SulfuricAcid
                && let Some(stock) = runtime.warehouse().get(&factory.id)
                && let Some(row) = factories.last_mut()
            {
                let kg = stock.total().map_err(|e| e.to_string())?.0 as f64 / 1e9;
                if kg > 0.0 {
                    row["acid_stock_kg"] = json!(kg);
                }
            }
        }
    }
    let mut warehouse = Vec::new();
    let _ = legacy;
    if let Some(runtime) = runtime {
        use chemifacta_economy::regional::FactoryProduct;
        for (product, label) in [
            (FactoryProduct::SodaAsh, "RUST_REGIONAL_MATERIAL_SODA"),
            // CH1b: the region's sulfuric acid (lead-chamber warehouses and
            // acid received from other regions).
            (FactoryProduct::SulfuricAcid, "RUST_REGIONAL_MATERIAL_ACID"),
            // SALT1c: the region's edible salt (saltworks warehouses and
            // salt received from other regions; legacy lab-bench NaCl stays on facility).
            (FactoryProduct::Salt, "RUST_REGIONAL_MATERIAL_SALT"),
        ] {
            let mut mass = 0.0;
            let mut component_mass = 0.0;
            let component = chemifacta_environment::Chemical::new(
                product.component(),
                match product {
                    FactoryProduct::SodaAsh | FactoryProduct::Salt => {
                        chemifacta_environment::Phase::Solid
                    }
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
                let label = crate::translation::source(label);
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
/// The product of a market component (CH1b: sulfuric acid; SALT1b-2:
/// salt; else soda ash).
pub(crate) fn product_of(component: &str) -> chemifacta_economy::regional::FactoryProduct {
    use chemifacta_economy::regional::FactoryProduct;
    if component == FactoryProduct::SulfuricAcid.component() {
        FactoryProduct::SulfuricAcid
    } else if component == FactoryProduct::Salt.component() {
        FactoryProduct::Salt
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
    /// ENV2S: the cities' positions (the radon's ground concentration is read there).
    cities: Vec<(i64, i64)>,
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
            cities: region
                .truth()
                .cities()
                .iter()
                .map(|c| (i64::from(c.position.x_m), i64::from(c.position.z_m)))
                .collect(),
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
        // ENV2S: the radon's ground concentration (Bq/m³) at each city.
        "radon" => {
            for (id, (x, z)) in map.cities.iter().enumerate() {
                let at = Point { x_m: *x, z_m: *z };
                let value = env.radon_ground_bq_m3(at).map_err(|e| e.to_string())?;
                points.push(json!({"id":id,"x_m":x,"z_m":z,"chloride_mg_l":Value::Null,"ph":Value::Null,"ph_reason":"","hcl_ug_m3":Value::Null,"bq_m3":value,"outside_reference":Value::Null,"mass_kg":0.0}));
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
    // ENV2S: the radon ledger as activity (Bq = decay constant × atoms); no ledger, no radon rows.
    let ledger = env.radon_ledger();
    let radon = if ledger.is_empty() {
        Value::Null
    } else {
        let lambda = chemifacta_environment::radon_decay_constant().map_err(|e| e.to_string())?;
        json!({
            "received_bq": ledger.received as f64 * lambda,
            "decayed_bq": ledger.decayed as f64 * lambda,
            "exported_bq": ledger.exported as f64 * lambda,
        })
    };
    Ok(
        json!({"ok":true,"mode":mode,"day":env.day(),"points":points,"has_radon":!ledger.is_empty(),"radon":radon}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stock_rows_preserve_charge_phase_and_conventional_order() {
        use chemifacta_environment::Micrograms;
        let elements = ElementTable::builtin().unwrap();
        let stock = Stock::new([
            (
                Chemical::new("CaCO3", Phase::Solid).unwrap(),
                Micrograms(35_000_000_000),
            ),
            (
                Chemical::new("Mg(OH)2", Phase::Solid).unwrap(),
                Micrograms(12_000_000_000),
            ),
            (
                Chemical::new("HCO3-", Phase::Aqueous).unwrap(),
                Micrograms(2_000_000),
            ),
            (
                Chemical::new("OH-", Phase::Aqueous).unwrap(),
                Micrograms(3_000_000),
            ),
            (
                Chemical::new("SO4^2-", Phase::Aqueous).unwrap(),
                Micrograms(10_000_000),
            ),
            (
                Chemical::new("Ca^2+", Phase::Aqueous).unwrap(),
                Micrograms(40_000_000),
            ),
            (
                Chemical::new("NH4+", Phase::Aqueous).unwrap(),
                Micrograms(1_000_000),
            ),
            (
                Chemical::new("HSO4-", Phase::Aqueous).unwrap(),
                Micrograms(500_000),
            ),
            (
                Chemical::new("H2O", Phase::Liquid).unwrap(),
                Micrograms(50_000_000_000),
            ),
            (
                Chemical::new("H2O", Phase::Gas).unwrap(),
                Micrograms(5_000_000_000),
            ),
            (
                Chemical::new("SO2", Phase::Gas).unwrap(),
                Micrograms(4_000_000_000),
            ),
            (
                Chemical::new("NOHSO4", Phase::Solid).unwrap(),
                Micrograms(2_000_000_000),
            ),
            (
                Chemical::new("NaHSO4", Phase::Solid).unwrap(),
                Micrograms(1_500_000_000),
            ),
            (
                Chemical::new("FeS2", Phase::Solid).unwrap(),
                Micrograms(1_000_000_000),
            ),
            (
                Chemical::new("C", Phase::Solid).unwrap(),
                Micrograms(800_000_000),
            ),
        ])
        .unwrap();
        let rows = stock_rows(&stock);
        assert_eq!(rows.len(), 15);
        // Sorted descending by mass, keeping distinct phases of H2O.
        assert_eq!(rows[0]["component"], "H2O");
        assert_eq!(rows[0]["phase"], "liquid");
        assert_eq!(rows[1]["component"], "CaCO3");
        assert_eq!(rows[1]["charge"], 0);
        assert_eq!(rows[1]["phase"], "solid");
        assert_eq!(rows[2]["component"], "Mg(OH)2");
        assert_eq!(rows[2]["charge"], 0);
        assert_eq!(rows[2]["phase"], "solid");
        assert_eq!(rows[3]["component"], "H2O");
        assert_eq!(rows[3]["phase"], "gas");
        assert_eq!(rows[4]["component"], "SO2");
        assert_eq!(rows[5]["component"], "NOHSO4");
        assert_eq!(rows[6]["component"], "NaHSO4");
        assert_eq!(rows[7]["component"], "FeS2");
        assert_eq!(rows[8]["component"], "C");
        assert_eq!(rows[9]["component"], "Ca");
        assert_eq!(rows[9]["charge"], 2);
        assert_eq!(rows[9]["phase"], "aqueous");
        assert_eq!(rows[10]["component"], "SO4");
        assert_eq!(rows[10]["charge"], -2);
        assert_eq!(rows[10]["phase"], "aqueous");
        assert_eq!(rows[11]["component"], "OH");
        assert_eq!(rows[11]["charge"], -1);
        assert_eq!(rows[12]["component"], "HCO3");
        assert_eq!(rows[12]["charge"], -1);
        assert_eq!(rows[13]["component"], "NH4");
        assert_eq!(rows[13]["charge"], 1);
        assert_eq!(rows[14]["component"], "HSO4");
        assert_eq!(rows[14]["charge"], -1);

        // Verify formula_parts agrees with Formula::parse charge_number for every chemical.
        for c in stock.entries().keys() {
            let parsed = Formula::parse(c.formula(), &elements).unwrap();
            let (_, ch) = formula_parts(c.formula());
            assert_eq!(ch, parsed.charge_number(), "charge for {}", c.formula());
        }
    }

    #[test]
    fn factory_streams_are_sorted_merged_and_never_leak_hill_formulas() {
        use chemifacta_core::ammonia_recovery::RecoveryConditions;
        use chemifacta_core::brine_purification::{PurificationMethod, PurificationSettings};
        use chemifacta_economy::{
            Economy, LedgerCategory, LedgerRegion,
            regional::{FactoryDesign, FactorySize, LeadChamberPilotConditions, MerchantPrices},
        };
        use chemifacta_industry::scenario::fully_surveyed_knowledge;
        use chemifacta_process::soda::{SodaRoute, SodaSettings};

        let mut region = chemifacta_world::Region::generate(0x4348454d).unwrap();
        for report in fully_surveyed_knowledge(&region).unwrap().reports() {
            region.apply_survey(report.clone()).unwrap();
        }
        let topology =
            chemifacta_industry::public::PublicScenario::build(&region, region.knowledge())
                .unwrap();
        let shore = topology
            .network
            .nodes()
            .values()
            .min_by_key(|n| n.position.x_m)
            .unwrap()
            .id;
        let city = region.truth().cities()[0].position;
        let city_site = topology
            .network
            .nodes()
            .values()
            .find(|n| n.position == city)
            .unwrap()
            .id;
        let mut runtime = RegionalIndustry::new(&mut region).unwrap();
        let mut econ = Economy::new(77).unwrap();
        econ.credit(LedgerCategory::Sale, 200_000_000, "test")
            .unwrap();

        let bundled = PurificationSettings::bundled().unwrap();
        let solvay_settings = SodaSettings {
            ammonia_recovery_conditions: Some(RecoveryConditions::default()),
            ..SodaSettings::default()
        };
        let id_bypass = runtime
            .build_with_purification_in(
                &mut region,
                shore,
                SodaRoute::Solvay,
                solvay_settings.clone(),
                FactorySize::Pilot,
                1.0,
                None,
                Some(PurificationSettings {
                    method: PurificationMethod::Bypass,
                    ..bundled
                }),
                &mut econ,
                LedgerRegion::HOME,
            )
            .unwrap();
        let id_purify = runtime
            .build_with_purification_in(
                &mut region,
                shore,
                SodaRoute::Solvay,
                solvay_settings,
                FactorySize::Pilot,
                1.0,
                None,
                Some(bundled),
                &mut econ,
                LedgerRegion::HOME,
            )
            .unwrap();
        let id_leblanc = runtime
            .build_scaled_in(
                &mut region,
                city_site,
                SodaRoute::Leblanc,
                SodaSettings::default(),
                FactorySize::Pilot,
                0.25,
                &mut econ,
                LedgerRegion::HOME,
            )
            .unwrap();
        let prices = MerchantPrices::with_import_freight(10.026).unwrap();
        let id_acid = runtime
            .build_design_in(
                &mut region,
                city_site,
                FactoryDesign::LeadChamber(LeadChamberPilotConditions::default()),
                FactorySize::Pilot,
                1.0,
                None,
                Some(prices),
                &mut econ,
                LedgerRegion::HOME,
            )
            .unwrap();

        let empty = Vessel::empty(VesselSpec::beaker(1e6));
        let view = industry_view(Some(&runtime), &empty, None).unwrap();
        let forbidden = [
            "CCaO3", "H2MgO2", "CHO3", "HO4S", "O4S", "H3N", "H4N", "ClH", "ClNa", "CNa2O3",
            "Na2O4S", "H2O4S", "HNaO4S", "O2S", "HNO5S",
        ];
        let mut ammonia_h2o_phases = BTreeSet::new();
        let mut ammonia_nh3_phases = BTreeSet::new();
        let mut acid_components = BTreeSet::new();
        for id in [id_bypass, id_purify, id_leblanc, id_acid] {
            let f = view["factories"]
                .as_array()
                .unwrap()
                .iter()
                .find(|r| r["id"] == id)
                .unwrap();
            for list_key in ["inputs", "emissions"] {
                let list = f[list_key].as_array().unwrap();
                let mut prev = f64::INFINITY;
                for row in list {
                    let kg = row["kg_per_day"].as_f64().unwrap();
                    assert!(kg <= prev, "{list_key} not sorted descending for {id}");
                    prev = kg;
                    let comp = row["component"].as_str().unwrap();
                    assert!(
                        !forbidden.contains(&comp),
                        "Hill-order formula leaked: {comp} in {id}/{list_key}"
                    );
                    if list_key == "emissions" {
                        assert!(row.get("charge").and_then(Value::as_i64).is_some());
                        assert!(row.get("phase").and_then(Value::as_str).is_some());
                    }
                }
            }
            // No duplicate (component, charge, phase) in emissions.
            let mut seen = BTreeSet::new();
            for row in f["emissions"].as_array().unwrap() {
                let comp = row["component"].as_str().unwrap().to_owned();
                let phase = row["phase"].as_str().unwrap().to_owned();
                if id == id_purify && comp == "H2O" {
                    ammonia_h2o_phases.insert(phase.clone());
                }
                if id == id_purify && comp == "NH3" {
                    ammonia_nh3_phases.insert(phase.clone());
                }
                if id == id_acid {
                    acid_components.insert(comp.clone());
                }
                let key = (comp, row["charge"].as_i64().unwrap(), phase);
                assert!(
                    seen.insert(key.clone()),
                    "duplicate emission {key:?} in {id}"
                );
            }
            // No duplicate material label in inputs.
            let mut seen_inputs = BTreeSet::new();
            for row in f["inputs"].as_array().unwrap() {
                let label = row["component"].as_str().unwrap().to_owned();
                assert!(
                    seen_inputs.insert(label.clone()),
                    "duplicate input {label} in {id}"
                );
            }
        }
        assert_eq!(
            ammonia_h2o_phases,
            BTreeSet::from(["gas".to_owned(), "liquid".to_owned()])
        );
        assert_eq!(
            ammonia_nh3_phases,
            BTreeSet::from(["aqueous".to_owned(), "gas".to_owned()])
        );
        for expected in ["N2", "O2", "NaHSO4", "NO2", "NO", "N2O"] {
            assert!(
                acid_components.contains(expected),
                "lead chamber emissions contain {expected}"
            );
        }
    }
}
