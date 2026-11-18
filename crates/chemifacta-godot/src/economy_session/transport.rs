//! T1a: the transport lines of a region for the screen (T1b draws them).
//!
//! Views and refusals only: every simulation rule is in
//! `chemifacta_economy::regional::transport`. Player wording stays in the
//! screen's catalog: refusals are codes (`error.code`) with their values,
//! except the existing funds message (design 3: 「資金が足りません（必要
//! {費用} 銀）。」).
use super::*;
use crate::planet_view::Refusal;
use chemifacta_economy::regional::{Line, LineKind, LineQuote, RegionalError};
use chemifacta_logistics::{
    CargoState, Catalog, Link, LinkFlow, LinkId, LogisticsState, TransportMode,
};
use chemifacta_planet::{PlanetError, RegionNumber};

/// A refusal of a line command: a code the screen words from its catalog
/// (`no_line_route`, `no_pipe` with `cargo`, `line_in_use`),
/// the existing funds wording, or an internal error.
pub(super) enum LineRefusal {
    Code(Value),
    Other(Refusal),
}
impl From<String> for LineRefusal {
    fn from(message: String) -> Self {
        LineRefusal::Other(Refusal::from(message))
    }
}
impl From<Refusal> for LineRefusal {
    fn from(refusal: Refusal) -> Self {
        LineRefusal::Other(refusal)
    }
}
pub(super) fn line_refusal(error: PlanetError) -> LineRefusal {
    use chemifacta_economy::EconomyError;
    match error {
        PlanetError::Regional(RegionalError::NoLineRoute) => {
            LineRefusal::Code(json!({"code": "no_line_route"}))
        }
        PlanetError::Regional(RegionalError::NoPipe(cargo)) => {
            LineRefusal::Code(json!({"code": "no_pipe", "cargo": cargo}))
        }
        PlanetError::Regional(RegionalError::LineInUse) => {
            LineRefusal::Code(json!({"code": "line_in_use"}))
        }
        PlanetError::Regional(RegionalError::Economy(EconomyError::InsufficientFunds {
            required,
            ..
        })) => LineRefusal::Other(Refusal::Player(crate::translation::format_source(
            "RUST_PLANET_ERROR_FUNDS",
            &[("{}", grouped_money(required))],
        ))),
        other => LineRefusal::Other(crate::planet_view::refusal(other)),
    }
}
pub(super) fn line_response(result: Result<Value, LineRefusal>) -> VarDictionary {
    match result {
        Ok(v) => dictionary(v),
        Err(LineRefusal::Code(mut code)) => {
            code["kind"] = json!("transport");
            dictionary(json!({"ok": false, "error": code}))
        }
        Err(LineRefusal::Other(refusal)) => planet_response(Err(refusal)),
    }
}
pub(super) fn line_kind(kind: &str) -> Result<LineKind, LineRefusal> {
    LineKind::from_code(kind).ok_or_else(|| {
        LineRefusal::Other(Refusal::Player(
            crate::translation::source("RUST_COMMON_ERROR_INPUT").into(),
        ))
    })
}
/// The cargo argument: empty for a wagonway, an M11 cargo id for a pipeline.
/// T1b: the other combinations (the screen never sends them) are refused
/// with the common 「この操作はいまはできません。」.
pub(super) fn line_cargo(kind: LineKind, cargo: &str) -> Result<Option<String>, LineRefusal> {
    match (kind, cargo.is_empty()) {
        (LineKind::Wagonway, true) => Ok(None),
        (LineKind::Pipeline, false) => Ok(Some(cargo.into())),
        _ => Err(LineRefusal::Other(Refusal::Player(
            crate::translation::source("RUST_ECONOMY_ERROR_OPERATION").into(),
        ))),
    }
}
fn tonnes(grams: u64) -> f64 {
    grams as f64 / 1e6
}
fn points(positions: impl IntoIterator<Item = chemifacta_world::Position>) -> Vec<Value> {
    positions
        .into_iter()
        .map(|p| json!({"x_m": p.x_m, "z_m": p.z_m}))
        .collect()
}
/// The liquids a pipeline may be built for in this catalogue (M11 cargo
/// ids, fixed order), each with whether a pipe can carry it.
pub(super) fn pipeline_cargo(catalog: &Catalog) -> Vec<Value> {
    catalog
        .cargo
        .iter()
        .filter(|c| matches!(c.state, CargoState::Liquid | CargoState::CorrosiveLiquid))
        .map(|c| {
            json!({"cargo": c.id, "corrosive": c.corrosive,
                "pipe": catalog.incompatibility(c, TransportMode::Pipeline).is_none()})
        })
        .collect()
}
pub(super) fn quote_view(quote: &LineQuote, region: RegionNumber) -> Value {
    json!({
        "ok": true,
        "region": region,
        "kind": quote.kind.code(),
        "cargo": quote.cargo,
        "from": quote.from.0,
        "to": quote.to.0,
        "points": points(quote.positions.iter().copied()),
        "length_km": quote.length_mm as f64 / 1e6,
        "construction_silver": quote.construction_silver,
        "capacity_t_per_day": tonnes(quote.capacity_grams_per_day),
        "cargo_capacity_t_per_day": tonnes(quote.cargo_capacity_grams_per_day),
        "rate_silver_per_t_km": quote.rate_silver_per_t_km,
        "road_rate_silver_per_t_km": quote.road_rate_silver_per_t_km,
        "upkeep_silver_per_day": quote.upkeep_silver_per_day,
        "max_grade_percent": f64::from(quote.max_grade_ppm) / 1e4,
        "diameter_mm": quote.diameter_mm,
    })
}

fn pipe_diameters() -> Result<Vec<Value>, String> {
    let table = chemifacta_logistics::PipelineCatalog::bundled().map_err(err)?;
    Ok(table
        .specs()
        .iter()
        .map(|s| {
            json!({
                "diameter_mm": s.diameter_mm,
                "nominal_inches": s.nominal_inches,
                "capacity_t_per_day": tonnes(s.capacity_grams_per_day),
            })
        })
        .collect())
}
/// T1b: the market and merchant lots' freight on one link on the last
/// advanced day (they travel in their own freight states, W3), with the
/// link as that state holds it.
#[derive(Debug, Clone)]
pub(crate) struct MarketFlow {
    pub(crate) flow: LinkFlow,
    pub(crate) link: Link,
}

/// T1b: the market lots' freight entering each link on their freight
/// states' day (read before the day advances them), summed by planet
/// region and link. Display only.
pub(super) fn market_flows<'a>(
    states: impl Iterator<Item = (u32, &'a LogisticsState)>,
) -> Result<BTreeMap<u32, BTreeMap<LinkId, MarketFlow>>, String> {
    let mut result = BTreeMap::<u32, BTreeMap<LinkId, MarketFlow>>::new();
    for (region, state) in states {
        for (id, flow) in state.link_flows(state.day()).map_err(err)? {
            let link =
                state.network().links().get(&id).ok_or_else(|| {
                    crate::translation::source("RUST_COMMON_ERROR_DATA").to_string()
                })?;
            let entry = result
                .entry(region)
                .or_default()
                .entry(id)
                .or_insert_with(|| MarketFlow {
                    flow: LinkFlow::default(),
                    link: link.clone(),
                });
            entry.flow.cargo_grams = entry
                .flow
                .cargo_grams
                .checked_add(flow.cargo_grams)
                .ok_or_else(|| err("flow overflow"))?;
            entry.flow.load_grams = entry
                .flow
                .load_grams
                .checked_add(flow.load_grams)
                .ok_or_else(|| err("flow overflow"))?;
        }
    }
    Ok(result)
}

/// The built line each link belongs to.
fn line_of(industry: &RegionalIndustry) -> BTreeMap<LinkId, u64> {
    let mut line_of = BTreeMap::new();
    for (id, line) in industry.lines() {
        for link in &line.links {
            line_of.insert(*link, *id);
        }
    }
    line_of
}

/// One link of the 「今日、荷が通った経路」 overlay.
fn flow_view(link: &Link, flow: &LinkFlow, line: Option<&u64>) -> Option<Value> {
    Some(json!({
        "link": link.id.0,
        "mode": serde_json::to_value(link.mode).ok()?,
        "line": line,
        "points": points(link.trace.iter().map(|p| p.position)),
        "length_km": link.length_mm as f64 / 1e6,
        "today_t": tonnes(flow.cargo_grams),
        "today_load_t": tonnes(flow.load_grams),
        "capacity_t_per_day": tonnes(link.capacity_grams_per_day),
    }))
}

/// Every built line of a region with today's freight on it (the regional
/// freight and, T1b, the market lots on the line's links).
pub(super) fn lines_view(
    industry: &RegionalIndustry,
    region: &chemifacta_world::Region,
    market: Option<&BTreeMap<LinkId, MarketFlow>>,
) -> Result<Value, String> {
    let terrain = region.truth().terrain();
    let catalog = industry.logistics().catalog();
    let settings = chemifacta_economy::regional::OperationSettings::bundled().map_err(err)?;
    let mut lines = Vec::new();
    for (id, line) in industry.lines() {
        let Line {
            kind,
            cargo,
            from,
            to,
            path,
            length_mm,
            capacity_grams_per_day,
            construction_silver,
            built_day,
            diameter_mm,
            ..
        } = line;
        // Every lot on a line runs its whole length: the line's flow is the
        // largest among its links (as `RegionalIndustry::line_flows`).
        let mut flow = LinkFlow::default();
        for link in &line.links {
            let regional = industry.day_flows().get(link).copied().unwrap_or_default();
            let lots = market
                .and_then(|m| m.get(link))
                .map(|m| m.flow)
                .unwrap_or_default();
            flow.cargo_grams = flow
                .cargo_grams
                .max(regional.cargo_grams.saturating_add(lots.cargo_grams));
            flow.load_grams = flow
                .load_grams
                .max(regional.load_grams.saturating_add(lots.load_grams));
        }
        // Daily capacity in the line's own cargo (pipeline: its liquid in its
        // pipe; wagonway: bulk solids), as the estimate shows it.
        let load_factor = match cargo {
            Some(c) => catalog
                .compatible_rules(catalog.cargo(c).map_err(err)?, kind.mode())
                .map(|r| r.load_factor_ppm)
                .max()
                .unwrap_or(1_000_000),
            None => 1_000_000,
        };
        let cargo_capacity =
            (u128::from(*capacity_grams_per_day) * u128::from(load_factor) / 1_000_000) as u64;
        lines.push(json!({
            "id": id,
            "kind": kind.code(),
            "cargo": cargo,
            "from": from.0,
            "to": to.0,
            "points": points(path.iter().filter_map(|&c| terrain.position(c))),
            "length_km": *length_mm as f64 / 1e6,
            "capacity_t_per_day": tonnes(*capacity_grams_per_day),
            "cargo_capacity_t_per_day": tonnes(cargo_capacity),
            "construction_silver": construction_silver,
            "upkeep_silver_per_day": settings.upkeep_per_day(*construction_silver),
            "built_day": built_day,
            "today_t": tonnes(flow.cargo_grams),
            "today_load_t": tonnes(flow.load_grams),
            "diameter_mm": diameter_mm,
        }));
    }
    Ok(json!({"ok": true, "lines": lines,
        "pipeline_cargo": pipeline_cargo(industry.logistics().catalog()),
        "pipe_diameters": pipe_diameters()?}))
}
/// Today's freight on every link of a region (cart roads included), for
/// the 「荷が通った経路」 overlay: the link's two end points, mode, line (when
/// it belongs to a built line), cargo and nominal load (t) and capacity.
pub(super) fn flows_view(industry: &RegionalIndustry) -> Value {
    let network = industry.logistics().network();
    let line_of = line_of(industry);
    let links: Vec<_> = industry
        .day_flows()
        .iter()
        .filter_map(|(id, flow)| flow_view(network.links().get(id)?, flow, line_of.get(id)))
        .collect();
    json!({"ok": true, "day": industry.day(), "links": links})
}

/// T1b: the points a line may end at (「始点」「終点」 on the map): the
/// nodes of the region's freight network of today, without the private
/// points inside built lines (freight enters a line only at its ends).
pub(super) fn line_ends_view(
    industry: &RegionalIndustry,
    region: &chemifacta_world::Region,
) -> Result<Value, String> {
    let network = industry.freight_network(region).map_err(regional_error)?;
    let nodes: Vec<_> = network
        .nodes()
        .values()
        .filter(|n| n.id.0 < chemifacta_economy::regional::LINE_ID_BASE)
        .map(|n| json!({"node": n.id.0, "x_m": n.position.x_m, "z_m": n.position.z_m}))
        .collect();
    Ok(json!({"ok": true, "nodes": nodes}))
}

/// T1b: the market and merchant lots' freight of a region on the last
/// advanced day, in the shape of `flows_view` (T1.md 7: they travel apart
/// from the regional freight and share no capacity with it; display only).
pub(super) fn market_flows_view(
    industry: &RegionalIndustry,
    flows: Option<&BTreeMap<LinkId, MarketFlow>>,
) -> Value {
    let line_of = line_of(industry);
    let links: Vec<_> = flows
        .into_iter()
        .flatten()
        .filter_map(|(id, m)| flow_view(&m.link, &m.flow, line_of.get(id)))
        .collect();
    json!({"ok": true, "day": industry.day(), "links": links})
}

#[cfg(test)]
mod tests {
    use super::*;
    use chemifacta_economy::LedgerCategory;
    use chemifacta_industry::{
        Material, public::PublicScenario, scenario::fully_surveyed_knowledge,
    };
    use chemifacta_process::soda::{SodaRoute, SodaSettings};

    /// Region 1 of the standard seed, every source surveyed, one PILOT plant
    /// at the city, and its brine source, shore and limestone nodes.
    fn planet() -> (World, NodeId, NodeId, NodeId, NodeId) {
        planet_with_plant(None)
    }
    /// `planet` with the plant at `site` (the city when None).
    fn planet_with_plant(site: Option<NodeId>) -> (World, NodeId, NodeId, NodeId, NodeId) {
        let mut economy = Economy::new(12).unwrap();
        economy
            .credit(LedgerCategory::Sale, 100_000_000, "T1 test capital")
            .unwrap();
        let mut world = World::new(planet_config().unwrap().clone(), 8141, economy).unwrap();
        let fresh = world.config().generate_region(world.seed(), 1).unwrap();
        let knowledge = fully_surveyed_knowledge(&fresh).unwrap();
        world
            .with_region(1, |r, industry, _| {
                for report in knowledge.reports() {
                    industry.apply_survey(r, report.clone())?;
                }
                Ok(())
            })
            .unwrap();
        let state = world.region(1).unwrap();
        let topology = PublicScenario::build(state.region(), state.region().knowledge()).unwrap();
        let city = state.region().truth().cities()[0].position;
        let city = topology
            .network
            .nodes()
            .values()
            .find(|n| n.position == city)
            .unwrap()
            .id;
        let shore = *topology.shores.values().next().unwrap();
        let limestone = topology
            .terminals
            .iter()
            .find(|t| t.material == Material::Limestone && t.known(state.region().knowledge()))
            .unwrap()
            .node;
        let id = world
            .build_factory(
                1,
                site.unwrap_or(city),
                SodaRoute::Solvay,
                SodaSettings::default(),
                chemifacta_economy::regional::FactorySize::Pilot,
                1.0,
            )
            .unwrap();
        let brine = world.region(1).unwrap().industry().factories()[&id]
            .feeds
            .iter()
            .find(|f| f.material == Material::Brine)
            .unwrap()
            .source
            .node;
        (world, city, brine, shore, limestone)
    }

    #[test]
    fn line_views_and_refusal_codes_for_the_screen() {
        let (mut world, city, brine, shore, limestone) = planet();
        // The estimate in screen units.
        let quote = world
            .quote_line(1, LineKind::Pipeline, Some("brine"), brine, city)
            .unwrap();
        let view = quote_view(&quote, 1);
        assert_eq!(view["kind"], "pipeline");
        assert_eq!(view["cargo"], "brine");
        assert_eq!(view["from"], brine.0);
        assert_eq!(view["to"], city.0);
        assert_eq!(view["points"].as_array().unwrap().len(), quote.path.len());
        assert!(view["length_km"].as_f64().unwrap() > 1.0);
        assert_eq!(view["construction_silver"], quote.construction_silver);
        assert_eq!(view["rate_silver_per_t_km"], 1.01);
        assert_eq!(view["road_rate_silver_per_t_km"], 16.308);
        assert_eq!(view["upkeep_silver_per_day"], quote.upkeep_silver_per_day);
        for key in [
            "capacity_t_per_day",
            "cargo_capacity_t_per_day",
            "max_grade_percent",
        ] {
            assert!(view[key].as_f64().is_some(), "{key}");
        }
        // Refusals are codes (the screen words them from its catalog).
        let code = |e| match line_refusal(e) {
            LineRefusal::Code(v) => v,
            LineRefusal::Other(_) => json!(null),
        };
        let no_route = world
            .quote_line(1, LineKind::Wagonway, None, limestone, shore)
            .unwrap_err();
        assert_eq!(code(no_route), json!({"code": "no_line_route"}));
        assert_eq!(
            code(PlanetError::Regional(RegionalError::NoPipe("x".into()))),
            json!({"code": "no_pipe", "cargo": "x"})
        );
        assert_eq!(
            code(PlanetError::Regional(RegionalError::LineInUse)),
            json!({"code": "line_in_use"})
        );
        // T1b: the common 「この操作はいまはできません。」 (never from the screen).
        for (kind, cargo) in [(LineKind::Wagonway, "brine"), (LineKind::Pipeline, "")] {
            assert!(matches!(
                line_cargo(kind, cargo),
                Err(LineRefusal::Other(Refusal::Player(m)))
                    if m == crate::translation::source("RUST_ECONOMY_ERROR_OPERATION")
            ));
        }
        assert!(matches!(line_cargo(LineKind::Wagonway, ""), Ok(None)));
        assert!(line_kind("rail").is_err() && line_kind("pipeline").is_ok());
        // Built and run one day: the line and today's flows.
        let id = world
            .build_line(1, LineKind::Pipeline, Some("brine"), brine, city)
            .unwrap();
        world.advance_day().unwrap();
        world.advance_day().unwrap();
        let state = world.region(1).unwrap();
        let lines = lines_view(state.industry(), state.region(), None).unwrap();
        let line = &lines["lines"][0];
        assert_eq!(line["id"], id);
        assert_eq!(line["kind"], "pipeline");
        assert_eq!(line["construction_silver"], quote.construction_silver);
        assert!(line["today_t"].as_f64().unwrap() > 0.0);
        let liquids = lines["pipeline_cargo"].as_array().unwrap();
        assert!(
            liquids
                .iter()
                .any(|c| c["cargo"] == "brine" && c["pipe"] == true)
        );
        assert!(
            liquids
                .iter()
                .any(|c| c["cargo"] == "sulfuric_acid" && c["corrosive"] == true)
        );
        let diameters = lines["pipe_diameters"].as_array().unwrap();
        assert_eq!(
            diameters
                .iter()
                .map(|d| d["diameter_mm"].as_u64().unwrap())
                .collect::<Vec<_>>(),
            vec![25, 50, 75, 150, 300]
        );
        assert!(line["diameter_mm"].is_null());
        let small = world
            .quote_line_sized(1, LineKind::Pipeline, Some("brine"), brine, city, Some(25))
            .unwrap();
        let small_view = quote_view(&small, 1);
        assert_eq!(small_view["diameter_mm"], 25);
        assert_eq!(small_view["rate_silver_per_t_km"], 6280.0 / 1000.0);
        assert!(small.construction_silver * 5 < quote.construction_silver);
        let flows = flows_view(state.industry());
        let links = flows["links"].as_array().unwrap();
        assert!(
            links
                .iter()
                .any(|l| l["line"] == id && l["mode"] == "pipeline")
        );
        assert!(
            links
                .iter()
                .all(|l| l["points"].as_array().unwrap().len() >= 2)
        );
        // The points a line may end at: today's nodes, not inside a line.
        let ends = line_ends_view(state.industry(), state.region()).unwrap();
        let ends = ends["nodes"].as_array().unwrap();
        assert!(
            ends.iter().any(|n| n["node"] == city.0) && ends.iter().any(|n| n["node"] == brine.0)
        );
        assert!(
            ends.iter().all(|n| n["node"].as_u64().unwrap()
                < u64::from(chemifacta_economy::regional::LINE_ID_BASE))
        );
        // Reading the views changes nothing.
        let before = world.save_json().unwrap();
        let state = world.region(1).unwrap();
        let _ = (
            lines_view(state.industry(), state.region(), None),
            flows_view(state.industry()),
            market_flows_view(state.industry(), None),
        );
        assert_eq!(world.save_json().unwrap(), before);
    }

    /// T1.md 7: the market and merchant lots travel in their own freight
    /// states (W3) and share no capacity with the region's freight; T1b shows
    /// them in 「今日、荷が通った経路」 in the shape of the day flows.
    #[test]
    fn market_lots_are_shown_with_the_days_freight() {
        // A plant at the limestone site (13000): its soda ash travels to the
        // city by cart road.
        let (mut world, _, _, _, _) = planet_with_plant(Some(NodeId(13000)));
        while crate::regional_view::warehouse_vessel(world.region(1).unwrap().industry())
            .unwrap()
            .inventory
            .is_empty()
        {
            world.advance_day().unwrap();
        }
        let mut state = State::new(12).unwrap();
        state.economy = world.economy().clone();
        let region = world.region(1).unwrap().region().clone();
        let runtime = world.region(1).unwrap().industry().clone();
        let map = crate::regional_view::RegionalMap::new(&region);
        let (after, sale) = regional_sale(
            &mut state,
            runtime.clone(),
            &region,
            &map,
            1,
            "Na2CO3",
            false,
        )
        .unwrap();
        assert_eq!(sale["ok"], true);
        // The sale books no capacity in the region's own freight.
        assert_eq!(
            after.logistics().reservations(),
            runtime.logistics().reservations()
        );
        assert_eq!(after.day_flows(), runtime.day_flows());
        let freight = LogisticsState::load_json(
            state
                .regional_market_freight
                .last()
                .unwrap()
                .logistics_json
                .as_bytes(),
        )
        .unwrap();
        let lot = freight.shipments().values().next().unwrap().clone();
        let flows = market_flows([(1, &freight)].into_iter()).unwrap();
        let region_flows = &flows[&1];
        // Every link the lot enters on its first day, with its mass.
        let first_day: Vec<_> = lot
            .quote
            .legs
            .iter()
            .zip(&lot.leg_entry_days)
            .filter(|(_, d)| **d == freight.day())
            .map(|(l, _)| l.link)
            .collect();
        assert!(!first_day.is_empty());
        assert_eq!(region_flows.keys().copied().collect::<Vec<_>>(), {
            let mut ids = first_day.clone();
            ids.sort();
            ids
        });
        for link in &first_day {
            assert_eq!(
                region_flows[link].flow.cargo_grams,
                lot.quote.request.amount.0
            );
        }
        let view = market_flows_view(&after, Some(region_flows));
        let links = view["links"].as_array().unwrap();
        assert_eq!(links.len(), first_day.len());
        assert!(links.iter().all(|l| l["mode"] == "road"
            && l["points"].as_array().unwrap().len() >= 2
            && (l["today_t"].as_f64().unwrap() - lot.quote.request.amount.0 as f64 / 1e6).abs()
                < 1e-9
            && l["length_km"].as_f64().unwrap() > 0.0));
        // Nothing to show for a region without lots.
        assert!(
            market_flows_view(&after, None)["links"]
                .as_array()
                .unwrap()
                .is_empty()
        );
    }
}
