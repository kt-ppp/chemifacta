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
use chemifacta_logistics::{CargoState, Catalog, LinkId, TransportMode};
use chemifacta_planet::{PlanetError, RegionNumber};

/// A refusal of a line command: a code the screen words from its catalog
/// (`no_line_route`, `no_pipe` with `cargo`, `line_in_use`, `line_cargo`),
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
pub(super) fn line_cargo(kind: LineKind, cargo: &str) -> Result<Option<String>, LineRefusal> {
    match (kind, cargo.is_empty()) {
        (LineKind::Wagonway, true) => Ok(None),
        (LineKind::Pipeline, false) => Ok(Some(cargo.into())),
        _ => Err(LineRefusal::Code(json!({"code": "line_cargo"}))),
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
    })
}
/// Every built line of a region with today's freight on it.
pub(super) fn lines_view(
    industry: &RegionalIndustry,
    region: &chemifacta_world::Region,
) -> Result<Value, String> {
    let terrain = region.truth().terrain();
    let flows = industry.line_flows();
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
            ..
        } = line;
        let flow = flows.get(id).copied().unwrap_or_default();
        lines.push(json!({
            "id": id,
            "kind": kind.code(),
            "cargo": cargo,
            "from": from.0,
            "to": to.0,
            "points": points(path.iter().filter_map(|&c| terrain.position(c))),
            "length_km": *length_mm as f64 / 1e6,
            "capacity_t_per_day": tonnes(*capacity_grams_per_day),
            "construction_silver": construction_silver,
            "upkeep_silver_per_day": settings.upkeep_per_day(*construction_silver),
            "built_day": built_day,
            "today_t": tonnes(flow.cargo_grams),
            "today_load_t": tonnes(flow.load_grams),
        }));
    }
    Ok(json!({"ok": true, "lines": lines,
        "pipeline_cargo": pipeline_cargo(industry.logistics().catalog())}))
}
/// Today's freight on every link of a region (cart roads included), for
/// the 「荷が通った経路」 overlay: the link's two end points, mode, line (when
/// it belongs to a built line), cargo and nominal load (t) and capacity.
pub(super) fn flows_view(industry: &RegionalIndustry) -> Value {
    let network = industry.logistics().network();
    let mut line_of = BTreeMap::<LinkId, u64>::new();
    for (id, line) in industry.lines() {
        for link in &line.links {
            line_of.insert(*link, *id);
        }
    }
    let links: Vec<_> = industry
        .day_flows()
        .iter()
        .filter_map(|(id, flow)| {
            let link = network.links().get(id)?;
            Some(json!({
                "link": id.0,
                "mode": serde_json::to_value(link.mode).ok()?,
                "line": line_of.get(id),
                "points": points(link.trace.iter().map(|p| p.position)),
                "today_t": tonnes(flow.cargo_grams),
                "today_load_t": tonnes(flow.load_grams),
                "capacity_t_per_day": tonnes(link.capacity_grams_per_day),
            }))
        })
        .collect();
    json!({"ok": true, "day": industry.day(), "links": links})
}
