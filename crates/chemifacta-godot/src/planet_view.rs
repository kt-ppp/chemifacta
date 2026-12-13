//! W2 planet-screen projection of `chemifacta_planet::World`. Codes, numbers
//! and catalog-resolved names only: the screen composes every sentence from
//! its own catalog keys (`planet.*` in `game/text/ja.csv`). Hidden regional
//! truth (deposit positions, grades) never reaches this view; a region that
//! is not established shows only the planet layer's public summary.
use chemifacta_economy::regional::{RegionalIndustry, ShipmentSource};
use chemifacta_logistics::Incompatibility;
use chemifacta_planet::{
    BaseKind, HOME_REGION, KnowledgeStage, PlanetError, RegionNumber, RouteKind, StandingRule,
    World,
};
use chemifacta_world::CrudeFamily;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// Top warehouse items shown on a region's panel (「倉庫の主な品目（上位 5 つ）」).
const WAREHOUSE_ROWS: usize = 5;
/// Planet events kept for the screen's notice line.
pub(crate) const NOTICE_LIMIT: usize = 8;

/// A planet event of a day update, for the screen's notices. Screen state
/// only: not saved (the simulation keeps the facts in the planet itself).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum PlanetNotice {
    /// 「{地域名} から {品目} {量} kg が届きました。」
    Arrived {
        day: u64,
        from: RegionNumber,
        to: RegionNumber,
        cargo: String,
        kg: f64,
    },
    /// FOR1 「伐採所が、%s 先の森へ移りました（%d 日で伐り始めます）。」
    CampMoved {
        day: u64,
        region: RegionNumber,
        distance_m: u64,
        days: u64,
    },
    /// The expedition report of `region` arrived on `day`.
    Surveyed { day: u64, region: RegionNumber },
    /// FAT1d: daily feedstock purchase fell short of the pool.
    SoapFeedShort {
        day: u64,
        region: RegionNumber,
        cargo: String,
        bought_kg: f64,
    },
    /// FAT1d: daily feedstock purchase skipped for insufficient funds.
    SoapFeedNoFunds {
        day: u64,
        region: RegionNumber,
        cargo: String,
    },
    /// POLY1e: the port's daily crude rubber fell short of the arrivals.
    RubberFeedShort {
        day: u64,
        region: RegionNumber,
        cargo: String,
        bought_kg: f64,
    },
    /// POLY1e: the day's crude rubber skipped for insufficient funds.
    RubberFeedNoFunds {
        day: u64,
        region: RegionNumber,
        cargo: String,
    },
    /// ACID2d-1: daily fertilizer feedstock purchase fell short of the pool.
    FertilizerFeedShort {
        day: u64,
        region: RegionNumber,
        cargo: String,
        bought_kg: f64,
    },
    /// ACID2d-1: daily fertilizer feedstock purchase skipped for insufficient funds.
    FertilizerFeedNoFunds {
        day: u64,
        region: RegionNumber,
        cargo: String,
    },
    /// LOG1 「資金が足りないため、%s の定期便を今日は送りませんでした。」
    StandingUnpaid {
        day: u64,
        from: RegionNumber,
        to: RegionNumber,
        cargo: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        seam: Option<String>,
    },
    /// LOG1b 「大事業「%s」に要る%sがそろったので、定期便を止めました。」
    StandingMet {
        day: u64,
        from: RegionNumber,
        to: RegionNumber,
        cargo: String,
        work: String,
    },
    /// ACID2e: powder magazine accident, refinery fire, or mine blasting accident.
    Incident {
        day: u64,
        region: RegionNumber,
        facility_kind: chemifacta_economy::regional::works::IncidentKind,
        mineral: Option<String>,
        cause: chemifacta_economy::regional::works::AccidentCause,
        lost_kg: f64,
        nearby_damaged: u32,
        city_compensation_silver: u64,
    },
}

fn code<T: Serialize>(value: &T) -> Result<Value, String> {
    serde_json::to_value(value).map_err(|e| e.to_string())
}

fn kg(micrograms: u128) -> f64 {
    micrograms as f64 / 1e9
}

/// Display name of an inter-region cargo (the M11 cargo id).
pub(crate) fn cargo_label(planet: Option<&World>, cargo: &str) -> String {
    // PET1d-2.1: crude brought from another region, by that region.
    if let Some((origin, family)) = chemifacta_economy::regional::works::crude_item_parts(cargo)
        && let Some(planet) = planet
        && let Some(name) = crude_name(planet, origin, family)
    {
        return name;
    }
    // POLY1e & ACID2e: rubber works items and explosives use their warehouse names.
    if matches!(
        cargo,
        "crude_rubber"
            | "rubber_goods"
            | "ebonite"
            | "black_powder"
            | "dynamite"
            | "methanol"
            | "acetic_acid"
            | "wood_tar"
            | "formalin"
            | "phenol"
            | "phenolic_resin"
            | "skim_milk"
            | "casein_plastic"
            | "wood_broadleaf"
            | "wood_conifer"
            | "ferm_grain"
            | "ferm_sugar_root"
            | "ferm_tuber"
            | "malt"
            | "dried_starch"
            | "sugar_syrup"
            | "ethanol"
            | "pressed_yeast"
            | "chalk"
            | "unbleached_pulp"
            | "dissolving_pulp"
            | "carbon_disulfide"
            | "rayon_fiber"
            | "cellophane"
            | "salicylic_acid"
            | "aspirin"
            | "acetanilide"
            | "ether"
            | "chloroform"
            | "granulated_sugar"
            | "bone_char"
            // FERM3.
            | "hide_pieces"
            | "animal_bone"
            | "animal_meat"
            | "animal_glue"
            | "edible_gelatin"
            | "preserved_food"
            // FIX7 (the name is a TODO).
            | "precipitated_phosphate"
            // NUC1S / ELEC4S.
            | "uranium_yellow"
            | "thorium_nitrate"
            | "rare_earth_oxalate"
            | "radium_chloride"
            | "radioactive_residue"
            | "radioactive_liquor"
            | "aluminium"
            | "alumina"
            // MET4 (the name is a TODO).
            | "zinc"
            // MET5 (the names are TODOs).
            | "tin"
            | "mercury"
    ) {
        return crate::translation::lookup(&format!("works.item.{cargo}"));
    }
    // MET2b-3.2: the kept pyrites cinder, by the name the warehouse already gives it.
    if cargo == chemifacta_economy::regional::CINDER_CARGO {
        return crate::translation::lookup("metallurgy_panel.name.cinder");
    }
    fixed_cargo_label(cargo).to_owned()
}

/// PET1d-2.1 「原油（%s）」, by the name of the region it came from; 「原油
/// （%s・%d）」 when two or more families of crude have been analysed there,
/// numbered in the order they were first analysed (their names are never
/// shown).
pub(crate) fn crude_name(planet: &World, origin: u32, family: CrudeFamily) -> Option<String> {
    let region = crate::translation::lookup(&planet.config().slot(origin).ok()?.name_key);
    let families = planet.analysed_crude_families(origin).ok()?;
    let number = families.iter().position(|&f| f == family);
    Some(match number {
        Some(i) if families.len() >= 2 => {
            crate::translation::lookup("works.item.crude_from_numbered")
                .replacen("%s", &region, 1)
                .replacen("%d", &(i + 1).to_string(), 1)
        }
        _ => crate::translation::lookup("works.item.crude_from").replacen("%s", &region, 1),
    })
}

fn fixed_cargo_label(cargo: &str) -> &'static str {
    match cargo {
        "soda_ash" => crate::translation::source("RUST_REGIONAL_MATERIAL_SODA"),
        "recovered_hydrochloric_acid" => {
            crate::translation::source("RUST_REGIONAL_MATERIAL_RECOVERED_ACID")
        }
        "salt" => crate::translation::source("RUST_REGIONAL_MATERIAL_SALT"),
        // MET1d-3 (Q5 b): the warehouse's own item names.
        "hematite_ore" => crate::translation::source("RUST_PLANET_CARGO_HEMATITE_ORE"),
        "river_sand" => crate::translation::source("RUST_PLANET_CARGO_RIVER_SAND"),
        // GEO1d-5: the pegmatite ore for a porcelain kiln of another region, and the ware.
        "pegmatite_ore" => crate::translation::source("RUST_PLANET_CARGO_PEGMATITE_ORE"),
        "porcelain" => crate::translation::source("RUST_PLANET_CARGO_PORCELAIN"),
        // FIX9: the names of the ores (the same words as `planet.resource.*`).
        "manganese_ore" => crate::translation::source("RUST_PLANET_CARGO_MANGANESE_ORE"),
        "nickel_sulfide_ore" => crate::translation::source("RUST_PLANET_CARGO_NICKEL_ORE"),
        "limestone" => crate::translation::source("RUST_PLANET_CARGO_LIMESTONE_ORE"),
        "coal" => crate::translation::source("RUST_PLANET_CARGO_COAL"),
        "charcoal" => crate::translation::source("RUST_PLANET_CARGO_CHARCOAL"),
        "coke" => crate::translation::source("RUST_PLANET_CARGO_COKE"),
        "pig_iron" => crate::translation::source("RUST_PLANET_CARGO_PIG_IRON"),
        // MET3a-2: the name is a TODO until the coordinator writes it.
        "lead_bullion" => crate::translation::source("RUST_PLANET_CARGO_LEAD_BULLION"),
        // ACID2d-1 / ACID2d-2
        "phosphate_rock" => crate::translation::source("RUST_PLANET_CARGO_PHOSPHATE_ROCK"),
        "bone_ash" => crate::translation::source("RUST_PLANET_CARGO_BONE_ASH"),
        "superphosphate" => crate::translation::source("RUST_PLANET_CARGO_SUPERPHOSPHATE"),
        "ammonium_sulfate" => crate::translation::source("RUST_PLANET_CARGO_AMMONIUM_SULFATE"),
        "hydrochloric_acid" => crate::translation::source("RUST_PLANET_CARGO_HYDROCHLORIC_ACID"),
        // FAT1d
        "tallow" => crate::translation::source("RUST_PLANET_CARGO_TALLOW"),
        "coconut_oil" => crate::translation::source("RUST_PLANET_CARGO_COCONUT_OIL"),
        "soap" => crate::translation::source("RUST_PLANET_CARGO_SOAP"),
        "quicklime" => crate::translation::source("RUST_PLANET_CARGO_QUICKLIME"),
        // ELEC2d
        "caustic_liquor" => crate::translation::source("RUST_PLANET_CARGO_CAUSTIC_LIQUOR"),
        "caustic_soda" => crate::translation::source("RUST_PLANET_CARGO_CAUSTIC_SODA"),
        "liquid_ammonia" => crate::translation::source("RUST_PLANET_CARGO_LIQUID_AMMONIA"),
        // HP1e-2
        "nitre" => crate::translation::source("RUST_PLANET_CARGO_NITRE"),
        "nitric_acid" => crate::translation::source("RUST_PLANET_CARGO_NITRIC_ACID"),
        "nitre_cake" => crate::translation::source("RUST_PLANET_CARGO_NITRE_CAKE"),
        "nitrite_liquor" => crate::translation::source("RUST_PLANET_CARGO_NITRITE_LIQUOR"),
        "bleaching_powder" => crate::translation::source("RUST_PLANET_CARGO_BLEACHING_POWDER"),
        "slaked_lime" => crate::translation::source("RUST_PLANET_CARGO_SLAKED_LIME"),
        // FAT1e
        "crude_glycerin" => crate::translation::source("RUST_PLANET_CARGO_CRUDE_GLYCERIN"),
        // PET1d-2.
        "retort_crude_oil" => crate::translation::source("RUST_PLANET_CARGO_RETORT_CRUDE"),
        "lamp_oil" => crate::translation::source("RUST_PLANET_CARGO_LAMP_OIL"),
        "paraffin_wax" => crate::translation::source("RUST_PLANET_CARGO_PARAFFIN_WAX"),
        "naphtha" => crate::translation::source("RUST_PLANET_CARGO_NAPHTHA"),
        "heavy_oil" => crate::translation::source("RUST_PLANET_CARGO_HEAVY_OIL"),
        // ORG1f.
        "crude_anthracene" => crate::translation::source("RUST_PLANET_CARGO_CRUDE_ANTHRACENE"),
        "alizarin_paste" => crate::translation::source("RUST_PLANET_CARGO_ALIZARIN_PASTE"),
        // Only the factory products / depot lots above can enter inter-region
        // freight.
        _ => crate::translation::source("RUST_PLANET_CARGO_OTHER"),
    }
}

/// 「街道」「海路」.
pub(crate) fn route_label(kind: RouteKind) -> &'static str {
    match kind {
        RouteKind::Road => crate::translation::source("RUST_PLANET_ROUTE_ROAD"),
        RouteKind::Sea => crate::translation::source("RUST_PLANET_ROUTE_SEA"),
    }
}

fn reason_label(reason: Incompatibility) -> &'static str {
    match reason {
        Incompatibility::NoContainer => {
            crate::translation::source("RUST_PLANET_REASON_NO_CONTAINER")
        }
        Incompatibility::Corrosive => crate::translation::source("RUST_PLANET_REASON_CORROSIVE"),
        Incompatibility::Temperature => {
            crate::translation::source("RUST_PLANET_REASON_TEMPERATURE")
        }
        Incompatibility::Pressure => crate::translation::source("RUST_PLANET_REASON_PRESSURE"),
    }
}

pub(crate) fn parse_route(kind: &str) -> Result<RouteKind, String> {
    match kind {
        "road" => Ok(RouteKind::Road),
        "sea" => Ok(RouteKind::Sea),
        _ => Err(crate::translation::source("RUST_COMMON_ERROR_INPUT").into()),
    }
}

/// A planet command's refusal: wording the player can act on, or an internal
/// problem (logged; the screen shows the common data message).
#[derive(Debug)]
pub(crate) enum Refusal {
    Player(String),
    Internal(String),
}

impl From<String> for Refusal {
    /// Adapter messages that are already player wording stay player wording.
    fn from(message: String) -> Self {
        let player = [
            crate::translation::source("RUST_ECONOMY_ERROR_NOT_STARTED"),
            crate::translation::source("RUST_COMMON_ERROR_INPUT"),
            crate::translation::source("RUST_PLANET_ERROR_AMOUNT"),
            crate::translation::source("RUST_ECONOMY_ERROR_DRY_PRODUCT"),
            crate::translation::source("RUST_REGION_ERROR_NO_BASE"),
            crate::translation::source("RUST_REGION_ERROR_FACTORY_SITE"),
            crate::translation::source("RUST_REGIONAL_ERROR_SITE_TOO_LOW"),
        ]
        .contains(&message.as_str())
            || message.starts_with(crate::translation::lead("RUST_ECONOMY_ERROR_FUNDS"))
            || message.starts_with(crate::translation::lead(
                "RUST_ECONOMY_ERROR_MISSING_SOURCE",
            ));
        if player {
            Self::Player(message)
        } else {
            Self::Internal(message)
        }
    }
}

/// Player wording for a planet error, or an internal refusal.
pub(crate) fn refusal(error: PlanetError) -> Refusal {
    use crate::translation::{format_source, source};
    match error {
        PlanetError::InsufficientFunds { required, .. } => Refusal::Player(format_source(
            "RUST_PLANET_ERROR_FUNDS",
            &[("{}", crate::economy_session::grouped_money(required))],
        )),
        PlanetError::NoRoute { kind, .. } => Refusal::Player(format_source(
            "RUST_PLANET_ERROR_NO_ROUTE",
            &[("{}", route_label(kind).to_string())],
        )),
        PlanetError::IncompatibleCargo {
            cargo,
            kind,
            reason,
        } => Refusal::Player(format_source(
            "RUST_PLANET_ERROR_CARGO",
            &[
                ("{}", cargo_label(None, &cargo)),
                ("{}", route_label(kind).to_string()),
                ("{}", reason_label(reason).to_string()),
            ],
        )),
        PlanetError::Capacity => Refusal::Player(source("RUST_PLANET_ERROR_CAPACITY").into()),
        // PH1b: the key; the great work screens (PH1d) word it.
        PlanetError::GreatWork(reason) => Refusal::Player(reason.key().into()),
        PlanetError::Unsupported(_) => {
            Refusal::Player(source("RUST_PLANET_ERROR_UNSUPPORTED").into())
        }
        other => Refusal::Internal(other.to_string()),
    }
}

/// MET1d-3 (Q5 b): a source's name as the warehouse lists it (a coal seam
/// lot by its seam).
fn source_label(planet: &World, source: &ShipmentSource, cargo: &str) -> String {
    if let ShipmentSource::DepotLot { key } = source
        && cargo == "coal"
    {
        if key.ends_with(":main") {
            return crate::translation::source("RUST_PLANET_CARGO_COAL_MAIN").to_owned();
        }
        if key.ends_with(":pyritic_bench") {
            return crate::translation::source("RUST_PLANET_CARGO_COAL_PYRITIC").to_owned();
        }
    }
    cargo_label(Some(planet), cargo)
}

fn source_rows(
    planet: &World,
    industry: &RegionalIndustry,
    region: &chemifacta_world::Region,
) -> Result<Vec<Value>, String> {
    let city = industry.warehouse_position(region).ok();
    industry
        .shipment_sources()
        .into_iter()
        .map(|(source, cargo, total)| {
            let factory = match &source {
                ShipmentSource::Warehouse { factory } | ShipmentSource::Byproduct { factory } => {
                    Some(*factory)
                }
                ShipmentSource::Depot { .. }
                | ShipmentSource::DepotLot { .. }
                | ShipmentSource::WorksItem { .. }
                | ShipmentSource::CrudeTank { .. } => None,
            };
            let mut row = json!({
                "source": serde_json::to_string(&source).map_err(|e| e.to_string())?,
                "cargo": cargo, "label": source_label(planet, &source, &cargo), "factory": factory,
                "kg": kg(total),
            });
            // PET1d-2: a tank is named by its well's place.
            if let ShipmentSource::CrudeTank { well } = &source
                && let Some(tank) = industry.petroleum_works().tanks().get(well)
            {
                row["tank_x_m"] = json!(tank.position.x_m);
                row["tank_z_m"] = json!(tank.position.z_m);
            }
            // MET1d-3.1 (design 「MET1d-3 の文言とデザイン」5): where a lot lies.
            if let ShipmentSource::DepotLot { key } = &source
                && let Some(k) = chemifacta_economy::regional::works::LotKey::from_code(key)
                && let Some(y) = industry.warehouse_lot(&k)
                && let Some(at) = y.place.or(city)
            {
                row["x_m"] = json!(at.x_m);
                row["z_m"] = json!(at.z_m);
            }
            Ok(row)
        })
        .collect()
}

/// 「倉庫の主な品目」: shippable stock summed by cargo, largest first.
fn warehouse_rows(planet: &World, industry: &RegionalIndustry) -> Result<Vec<Value>, String> {
    let mut by_cargo: std::collections::BTreeMap<String, u128> = Default::default();
    for (source, cargo, total) in industry.shipment_sources() {
        // PET1d-2: a tank's crude is not in the warehouse.
        if matches!(source, ShipmentSource::CrudeTank { .. }) {
            continue;
        }
        *by_cargo.entry(cargo).or_default() += total;
    }
    let mut rows: Vec<_> = by_cargo.into_iter().collect();
    rows.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    Ok(rows
        .into_iter()
        .take(WAREHOUSE_ROWS)
        .map(|(cargo, total)| {
            let label = cargo_label(Some(planet), &cargo);
            json!({"cargo": cargo, "label": label, "kg": kg(total)})
        })
        .collect())
}

/// A standing shipment's good as the warehouse lists it (coal by its seam).
fn standing_label(planet: &World, cargo: &str, seam: Option<&str>) -> String {
    match seam {
        Some("main") => crate::translation::source("RUST_PLANET_CARGO_COAL_MAIN").to_owned(),
        Some("pyritic_bench") => {
            crate::translation::source("RUST_PLANET_CARGO_COAL_PYRITIC").to_owned()
        }
        _ => cargo_label(Some(planet), cargo),
    }
}

/// LOG1b: the chosen great work the send dialog can send for (null: none).
fn chosen_work(planet: &World) -> Value {
    let chosen = planet.great_works().and_then(|g| {
        let key = g.selected.as_deref()?;
        g.completed_day(key).is_none().then_some(key)
    });
    match chosen.and_then(|key| planet.great_work_data().work(key)) {
        Some(work) => json!({"work": work.key, "region": work.region,
            "goods": work.goods.iter().map(|g| g.item.as_str()).collect::<Vec<_>>()}),
        None => Value::Null,
    }
}

/// LOG1: the standing shipments, in the order they were made.
fn standing_rows(planet: &World) -> Result<Vec<Value>, String> {
    planet
        .standing_shipments()
        .values()
        .map(|s| {
            let (rule, grams, work) = match &s.rule {
                StandingRule::Daily { grams } => ("daily", *grams, None),
                StandingRule::Above { grams } => ("above", *grams, None),
                StandingRule::GreatWork { work } => ("great_work", 0, Some(work)),
            };
            Ok(
                json!({"id": s.id, "from": s.from, "to": s.to, "kind": code(&s.kind)?,
                "cargo": s.cargo,
                "cargo_label": standing_label(planet, &s.cargo, s.seam.as_deref()),
                "rule": rule, "work": work, "kg": grams as f64 / 1000.0, "paused": s.paused,
                "blocked": s.blocked.map(|b| code(&b)).transpose()?}),
            )
        })
        .collect()
}

/// The planet screen DTO (map, region panels, routes, freight in transit).
pub(crate) fn planet_view(world: &World, notices: &[PlanetNotice]) -> Result<Value, String> {
    let config = world.config();
    let mut regions = Vec::new();
    for summary in world.summaries().map_err(|e| e.to_string())? {
        let n = summary.region;
        let knowledge = world.knowledge().region(n).map_err(|e| e.to_string())?;
        let expedition = knowledge.expedition.as_ref().map(|e| {
            // Days to reach the region (the map's survey-party marker).
            let outbound = e
                .distance_km
                .div_ceil(u64::from(config.expedition.speed_km_per_day))
                .max(1);
            json!({"departure_day": e.departure_day, "arrival_day": e.arrival_day,
                "cost": e.cost_silver, "distance_km": e.distance_km, "outbound_days": outbound})
        });
        let mut expedition_refusal = None;
        let expedition_quote = match (summary.stage, &knowledge.expedition) {
            (KnowledgeStage::Rumor, None) => match world.quote_expedition(n) {
                Ok(e) => Some(
                    json!({"cost": e.cost_silver, "days": e.arrival_day - e.departure_day,
                    "distance_km": e.distance_km}),
                ),
                // PH1c: not in this phase; PH1d words the key.
                Err(PlanetError::GreatWork(reason)) => {
                    expedition_refusal = Some(reason.key());
                    None
                }
                Err(_) => None,
            },
            _ => None,
        };
        let report = match &summary.report {
            Some(r) => Some(json!({
                "day": r.day, "climate": code(&r.climate_zone)?,
                "temperature_c": (f64::from(r.mean_temperature_millikelvin) / 1000.0 - 273.15),
                "precipitation_mm": r.annual_precipitation_mm,
                "geology": r.geology.iter().map(|(g, p)| Ok(json!({"code": code(g)?, "percent": p})))
                    .collect::<Result<Vec<_>, String>>()?,
                "resources": r.resources.iter().map(code).collect::<Result<Vec<_>, String>>()?,
                // PET1b: signs of oil seen at the surface (yes or no).
                "oil_signs": world.petroleum_signs(n).map_err(|e| e.to_string())?,
            })),
            None => None,
        };
        let bases = knowledge
            .bases
            .iter()
            .map(|b| Ok(json!({"kind": code(&b.kind)?, "day": b.day})))
            .collect::<Result<Vec<_>, String>>()?;
        let mut base_quotes = Vec::new();
        let mut base_supported = false;
        if summary.stage != KnowledgeStage::Rumor {
            for definition in &config.bases {
                let quote = world.quote_base(n, definition.kind);
                base_supported |= quote.is_ok();
                base_quotes.push(json!({"kind": code(&definition.kind)?,
                    "cost": quote.ok().unwrap_or(definition.cost_silver)}));
            }
        }
        let (warehouse, sources) = match world.regions().get(&n) {
            Some(state) => (
                warehouse_rows(world, state.industry())?,
                source_rows(world, state.industry(), state.region())?,
            ),
            None => (Vec::new(), Vec::new()),
        };
        regions.push(json!({
            "region": n, "name_key": summary.name_key, "city_name_key": summary.city_name_key,
            "x_km": summary.position_km.x, "z_km": summary.position_km.z,
            "population_ten_thousands": summary.population_ten_thousands,
            "stage": code(&summary.stage)?, "expedition": expedition,
            "expedition_quote": expedition_quote, "report": report, "bases": bases,
            "home": n == HOME_REGION, "base_quotes": base_quotes, "base_supported": base_supported,
            "warehouse": warehouse, "sources": sources,
            // W3: every region with a base opens in the regional screens.
            "can_view": world.regions().contains_key(&n),
            "has_factory_site": knowledge.bases.iter().any(|b| b.kind == BaseKind::FactorySite),
            "has_research_station": knowledge.bases.iter().any(|b| b.kind == BaseKind::ResearchStation),
            "analysis_days": world.regions().contains_key(&n)
                .then(|| crate::economy_session::regions::analysis_days(world, n)).transpose()?,
        }));
        if let (Some(key), Some(row)) = (expedition_refusal, regions.last_mut()) {
            row["expedition_refusal"] = json!(key);
            // PH1d: the first phase that opens the region, for the sentence.
            row["expedition_phase"] = json!(
                world
                    .great_work_data()
                    .phases
                    .iter()
                    .find(|p| p.survey_regions.contains(&n))
                    .map(|p| p.number)
            );
        }
    }
    let mut routes = Vec::new();
    for r in &config.routes {
        let speed = config
            .route_kind(r.kind)
            .map_err(|e| e.to_string())?
            .speed_km_per_day;
        routes.push(
            json!({"id": r.id, "a": r.a, "b": r.b, "kind": code(&r.kind)?,
            "label": route_label(r.kind), "distance_km": r.distance_km,
            "days": u64::from(r.distance_km).div_ceil(u64::from(speed)).max(1)}),
        );
    }
    let mut shipments = Vec::new();
    for s in world.network().shipments().values() {
        let q = &s.quote;
        shipments.push(
            json!({"id": s.id, "from": q.from, "to": q.to, "route": q.route,
            "kind": code(&q.kind)?, "kind_label": route_label(q.kind), "cargo": q.cargo,
            "cargo_label": cargo_label(Some(world), &q.cargo),
            "kg": kg(s.lot.total().map_err(|e| e.to_string())?.0),
            "departure_day": q.departure_day, "arrival_day": q.arrival_day}),
        );
    }
    let notices = notices
        .iter()
        .map(|n| {
            let mut value = code(n)?;
            match n {
                PlanetNotice::Arrived { cargo, .. }
                | PlanetNotice::SoapFeedShort { cargo, .. }
                | PlanetNotice::SoapFeedNoFunds { cargo, .. }
                | PlanetNotice::FertilizerFeedShort { cargo, .. }
                | PlanetNotice::FertilizerFeedNoFunds { cargo, .. }
                | PlanetNotice::RubberFeedShort { cargo, .. }
                | PlanetNotice::RubberFeedNoFunds { cargo, .. } => {
                    value["cargo_label"] = json!(cargo_label(Some(world), cargo));
                }
                PlanetNotice::StandingUnpaid { cargo, seam, .. } => {
                    value["cargo_label"] = json!(standing_label(world, cargo, seam.as_deref()));
                }
                PlanetNotice::StandingMet { cargo, .. } => {
                    value["cargo_label"] = json!(standing_label(world, cargo, None));
                }
                PlanetNotice::CampMoved { .. }
                | PlanetNotice::Surveyed { .. }
                | PlanetNotice::Incident { .. } => {}
            }
            Ok(value)
        })
        .collect::<Result<Vec<_>, String>>()?;
    Ok(
        json!({"ok": true, "today": world.today(), "displayed": world.displayed(),
        "regions": regions, "routes": routes, "shipments": shipments, "notices": notices,
        "standing": standing_rows(world)?, "great_work": chosen_work(world)}),
    )
}

/// Planet material balance for tests and diagnostics (all regions + transit).
pub(crate) fn audit_view(world: &World) -> Result<Value, String> {
    let audit = world.conservation_audit().map_err(|e| e.to_string())?;
    let regions: Vec<_> = audit
        .regions
        .iter()
        .map(|(n, a)| json!({"region": n, "balanced": a.balanced}))
        .collect();
    Ok(
        json!({"ok": true, "balanced": audit.balanced, "transit_closed": audit.transit_closed,
        "regions": regions,
        // Strings: µg totals exceed the doubles Godot uses for numbers.
        "sent_ug": audit.sent.0.to_string(), "received_ug": audit.received.0.to_string(),
        "in_transit_ug": audit.in_transit.0.to_string(), "present_ug": audit.present.0.to_string()}),
    )
}
