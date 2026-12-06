//! MET3S-2: the silver bullion location comparison for the screens (docs/design/
//! met3-lead-silver.md 「立地の比較」). Numbers, codes and text keys only: the screen words them
//! from the catalog. The costs are per kg of silver bullion (the silver's own credit left out, so
//! the figure is what a kilogram costs to make; the poor lead and the litharge credited).
use super::*;
use chemifacta_planet::{RegionNumber, SilverComparison};

/// Why no silver can be credited: the raw lead has not been assayed.
const NOT_ASSAYED: &str = "location_study.silver_bullion.not_assayed";
/// Why there is no estimate at all: no surveyed coal.
const NO_COAL: &str = "location_study.silver_bullion.no_coal";

fn groups(costs: &std::collections::BTreeMap<String, f64>, per_kg: f64) -> Value {
    let mut g = [0.0_f64; 6];
    for (k, v) in costs {
        let head = k.split(':').next().unwrap_or("");
        let i = match (head, k.as_str()) {
            ("raw" | "credit", _) => 0,
            ("fuel", _) => 1,
            ("transport", _) => 2,
            (_, "wages") => 3,
            (_, "upkeep") => 4,
            _ => 5,
        };
        g[i] += *v * per_kg;
    }
    json!({"raw": g[0], "fuel": g[1], "waste": 0.0, "transport": g[2],
        "wages": g[3], "upkeep": g[4], "capital": g[5]})
}

fn stage_view(c: &SilverComparison) -> Value {
    let sites: Vec<Value> = c
        .sites
        .iter()
        .map(|s| {
            let base =
                json!({"candidate_id": s.site, "x_m": s.position.x_m, "z_m": s.position.z_m});
            let mut v = base;
            match &s.estimate {
                // Without an assay of the raw lead the silver is unknown: no cost per kg.
                Some(e) if c.assayed && e.silver_kg_per_t > 0.0 => {
                    let per_kg = 1.0 / e.silver_kg_per_t;
                    let silver_credit = e.costs.get("credit:silver").copied().unwrap_or(0.0);
                    v["unestimated"] = json!(false);
                    v["total_cost_per_kg"] = json!((e.total_cost_per_t - silver_credit) * per_kg);
                    v["kg_per_day"] = json!(
                        e.silver_kg_per_t * chemifacta_planet::SILVER_GRAMS_PER_DAY as f64 / 1.0e6
                    );
                    v["iron_groups"] = groups(&e.costs, per_kg);
                    v["silver"] = json!({
                        "coal_kg_per_kg": e.coal_kg_per_t * per_kg,
                        "poor_lead_kg_per_kg": e.poor_lead_kg_per_t * per_kg,
                        "litharge_kg_per_kg": e.litharge_kg_per_t * per_kg,
                        "person_days_per_kg": e.person_days_per_t * per_kg,
                        "steps_run": e.steps_run,
                        "break_even_g_per_t": e.break_even_g_per_t,
                        "notes": [],
                    });
                    v["transport"] = json!([]);
                }
                _ => {
                    v["unestimated"] = json!(true);
                    v["reason"] = json!(if c.unestimated { NO_COAL } else { NOT_ASSAYED });
                }
            }
            v
        })
        .collect();
    json!({"sites": sites, "note": c.note, "unestimated": c.unestimated || !c.assayed})
}

#[godot_api(secondary)]
impl EconomySession {
    /// MET3S-2 「銀地金」: the silver bullion location comparison off the main thread.
    /// `silver_g_per_t` is the player's assay of the raw lead (negative: not assayed).
    #[func]
    fn start_compare_silver_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        silver_g_per_t: f64,
    ) -> VarDictionary {
        let job = (|| -> Result<super::background::Job, String> {
            let n: RegionNumber = region_number(region)?;
            let planet = self.assembled(&world)?;
            let assay = (silver_g_per_t >= 0.0).then_some(silver_g_per_t);
            Ok(Box::new(move || {
                let c = planet
                    .compare_silver_sites(n, assay)
                    .map_err(planet_error)?;
                let stage = stage_view(&c);
                Ok(json!({
                    "ok": true,
                    "region": n,
                    "route": "silver_bullion",
                    "unestimated": c.unestimated || !c.assayed,
                    "before": stage.clone(),
                    "after": stage,
                }))
            }))
        })();
        let work = match job {
            Ok(job) => crate::background::Background::spawn("silver", job),
            Err(e) => Ok(crate::background::Background::ready(Err(e))),
        };
        match work {
            Ok(work) => dictionary(json!({"ok": true, "ticket": self.quotes.insert(work)})),
            Err(e) => response(Err(e)),
        }
    }
}
