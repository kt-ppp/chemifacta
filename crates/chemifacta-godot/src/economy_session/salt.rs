//! SALT1c boundary: saltworks site comparison (LOC2 player knowledge), quote,
//! and construction on `EconomySession`.

use super::regions::region_arg;
use super::*;
use chemifacta_economy::regional::{FactoryDesign, FactorySize, SaltworksConditions};
use chemifacta_planet::RegionNumber;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SaltworksConditionsInput {
    #[serde(default)]
    solar_fraction: Option<f64>,
    #[serde(default)]
    crystallization_water_removal_fraction: Option<f64>,
    #[serde(default)]
    bittern_purge_fraction: Option<f64>,
    #[serde(default)]
    retained_liquor_fraction: Option<f64>,
    #[serde(default)]
    wash_water_per_solid_mass: Option<f64>,
    #[serde(default)]
    drying_fraction: Option<f64>,
}

pub(crate) fn parse_saltworks_conditions(input: &str) -> Result<SaltworksConditions, String> {
    let trimmed = input.trim();
    if trimmed.is_empty() || trimmed == "null" {
        return Ok(SaltworksConditions::traditional());
    }
    let parsed: SaltworksConditionsInput = serde_json::from_str(trimmed).map_err(|e| {
        crate::translation::diagnostic("Saltworks conditions", &e);
        crate::translation::source("RUST_COMMON_ERROR_INPUT").to_string()
    })?;
    let mut c = SaltworksConditions::traditional();
    if let Some(v) = parsed.solar_fraction {
        c.solar_fraction = v;
    }
    if let Some(v) = parsed.crystallization_water_removal_fraction {
        c.crystallization_water_removal_fraction = v;
    }
    if let Some(v) = parsed.bittern_purge_fraction {
        c.bittern_purge_fraction = v;
    }
    if let Some(v) = parsed.retained_liquor_fraction {
        c.retained_liquor_fraction = v;
    }
    if let Some(v) = parsed.wash_water_per_solid_mass {
        c.wash_water_per_solid_mass = v;
    }
    if let Some(v) = parsed.drying_fraction {
        c.drying_fraction = v;
    }
    c.validate().map_err(|e| {
        crate::translation::diagnostic("Saltworks conditions", &e);
        crate::translation::source("RUST_COMMON_ERROR_INPUT").to_string()
    })?;
    Ok(c)
}

fn intake_opt(intake: i64) -> Result<Option<NodeId>, String> {
    (intake >= 0)
        .then(|| u32::try_from(intake).map(NodeId))
        .transpose()
        .map_err(err)
}

fn check_build_region(session: &EconomySession, n: RegionNumber) -> Result<(), String> {
    if n == chemifacta_planet::HOME_REGION {
        Ok(())
    } else {
        session.factory_site_in(n)
    }
}

#[godot_api(secondary)]
impl EconomySession {
    /// SALT1c (LOC2): Compare saltworks candidate sites in region `region` from
    /// player-analyzed brine only (per tonne NaCl(s), PILOT pond baseline 1.0).
    #[func]
    fn compare_saltworks_sites_in(
        &self,
        world: Gd<WorldSession>,
        region: i64,
        conditions_json: GString,
    ) -> VarDictionary {
        response((|| {
            let n = region_arg(region)?;
            let conditions = parse_saltworks_conditions(&conditions_json.to_string())?;
            let planet = self.assembled(&world)?;
            let comparison = planet
                .compare_saltworks_sites(n, conditions)
                .map_err(planet_error)?;
            let network = self.region_freight_network(&world, region)?;
            let sites = comparison
                .sites
                .iter()
                .map(|s| match &s.estimate {
                    None => Ok(json!({
                        "candidate_id": s.site.0,
                        "x_m": s.position.x_m,
                        "z_m": s.position.z_m,
                        "route": "saltworks",
                        "unestimated": true
                    })),
                    Some(e) => {
                        let transport = e
                            .transport
                            .iter()
                            .map(|t| {
                                let quote = e.logistics.routes.get(&t.flow.id).ok_or(
                                    crate::translation::source("RUST_INDUSTRY_ERROR_QUOTE_MISSING"),
                                )?;
                                Ok(json!({
                                    "material": crate::regional_view::material_label(t.demand.material),
                                    "material_code": crate::industry_session::material_name(t.demand.material),
                                    "kg_per_t": t.demand.mass_kg_per_t,
                                    "direction": match t.flow.direction {
                                        chemifacta_logistics::FlowDirection::Procurement => "incoming",
                                        chemifacta_logistics::FlowDirection::Shipment => "outgoing",
                                    },
                                    "distance_km": t.distance_km,
                                    "cost_per_t": t.cost_per_t,
                                    "points": crate::industry_session::route_points(&network, quote)?
                                }))
                            })
                            .collect::<Result<Vec<_>, String>>()?;
                        Ok(json!({
                            "candidate_id": s.site.0,
                            "x_m": s.position.x_m,
                            "z_m": s.position.z_m,
                            "route": "saltworks",
                            "unestimated": false,
                            "total_cost_per_t": e.total_cost_per_t,
                            "costs": e.costs,
                            "cost_groups": crate::industry_session::cost_groups(&e.costs),
                            "pond_area_m2": e.pond_area_m2,
                            "halite_kg_per_day": e.halite_kg_per_day,
                            "wet_product_kg_per_day": e.wet_product_kg_per_day,
                            "dry_nacl_fraction": e.dry_nacl_fraction,
                            "transport": transport
                        }))
                    }
                })
                .collect::<Result<Vec<_>, String>>()?;
            let unestimated = comparison.brine_analysis_day.is_none() && !sites.is_empty();
            Ok(json!({
                "ok": true,
                "region": n,
                "route": "saltworks",
                "sites": sites,
                "rejected": comparison.rejected.iter().map(|s| s.0).collect::<Vec<_>>(),
                "unestimated": unestimated,
                "unestimated_message": unestimated.then(|| {
                    crate::translation::source("RUST_INDUSTRY_SALTWORKS_BRINE_UNESTIMATED")
                }),
                "brine_analysis_day": comparison.brine_analysis_day
            }))
        })())
    }

    /// SALT1c (LOC2): Construction confirmation quote for a saltworks on
    /// player-analyzed brine (`UnanalysedBrine` when 4-salt analysis is missing).
    #[func]
    fn quote_saltworks_in(
        &self,
        world: Gd<WorldSession>,
        region: i64,
        candidate: i64,
        conditions_json: GString,
        capacity_factor: f64,
        intake: i64,
    ) -> VarDictionary {
        response(
            self.saltworks_quote_job(
                &world,
                region,
                candidate,
                &conditions_json,
                capacity_factor,
                intake,
            )
            .and_then(|job| job()),
        )
    }

    /// SALT1c: Construct a saltworks factory on `region`'s lake brine.
    #[func]
    fn build_saltworks_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        candidate: i64,
        conditions_json: GString,
        capacity_factor: f64,
        intake: i64,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        let inputs = (|| {
            let n = region_arg(region)?;
            check_build_region(self, n)?;
            Ok::<_, String>((
                n,
                parse_saltworks_conditions(&conditions_json.to_string())?,
                NodeId(u32::try_from(candidate).map_err(err)?),
                intake_opt(intake)?,
            ))
        })();
        let (n, conditions, candidate, intake) = match inputs {
            Ok(v) => v,
            Err(e) => return response(Err(e)),
        };
        let result = self.planet_command(world, |planet| {
            let id = planet
                .build_factory_design(
                    n,
                    candidate,
                    FactoryDesign::Saltworks(conditions),
                    FactorySize::Pilot,
                    capacity_factor,
                    intake,
                )
                .map_err(|e| crate::planet_view::Refusal::from(planet_error(e)))?;
            let start_day = planet
                .region(n)
                .map_err(crate::planet_view::refusal)?
                .industry()
                .factories()[&id]
                .start_day;
            Ok(json!({"factory_id": id, "start_day": start_day, "region": n}))
        });
        match result {
            Ok(v) => dictionary(v),
            Err(crate::planet_view::Refusal::Player(message)) => failure("sandbox", &message),
            Err(crate::planet_view::Refusal::Internal(detail)) => response(Err(detail)),
        }
    }
}

impl EconomySession {
    /// UI3: `quote_saltworks_in` as a job (`home_quote_job`).
    pub(crate) fn saltworks_quote_job(
        &self,
        world: &Gd<WorldSession>,
        region: i64,
        candidate: i64,
        conditions_json: &GString,
        capacity_factor: f64,
        intake: i64,
    ) -> Result<super::background::Job, String> {
        let n = region_arg(region)?;
        check_build_region(self, n)?;
        let conditions = parse_saltworks_conditions(&conditions_json.to_string())?;
        let candidate = NodeId(u32::try_from(candidate).map_err(err)?);
        let intake = intake_opt(intake)?;
        let planet = self.assembled(world)?;
        let day = self.live()?.economy.player_view().day;
        Ok(Box::new(move || {
            let quote = planet
                .quote_factory_saltworks(
                    n,
                    candidate,
                    conditions,
                    FactorySize::Pilot,
                    capacity_factor,
                    intake,
                )
                .map_err(planet_error)?;
            let state = planet.region(n).map_err(planet_error)?;
            let mut value = known_factory_quote(&quote, day, Value::Null, state.region());
            value["region"] = json!(n);
            Ok(value)
        }))
    }
}
