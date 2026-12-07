//! ADV1S: the location comparison of the electric-furnace silicon metal
//! (docs/design/adv1-advanced-materials.md 「分野 j の画面の文言」, 立地の比較).
//! The four works themselves are built and set through `ferm_works`. Numbers
//! and codes only; the screen words them from the catalog.
use super::*;
use chemifacta_planet::{PowerMode, RIVER_SITE_BASE, SiliconComparison};

/// The study's sites in the location screen's shape.
fn silicon_stage_view(c: &SiliconComparison) -> Value {
    let sites: Vec<Value> = c
        .sites
        .iter()
        .map(|s| match &s.estimate {
            None => json!({
                "candidate_id": s.site,
                "x_m": s.position.x_m,
                "z_m": s.position.z_m,
                "river_cell": s.site >= RIVER_SITE_BASE,
                "unestimated": true,
                "low_water": c.low_water || s.low_water,
            }),
            Some(e) => {
                let group = |prefix: &str| -> f64 {
                    e.costs
                        .iter()
                        .filter(|(k, _)| k.split(':').next() == Some(prefix))
                        .map(|(_, v)| *v)
                        .sum()
                };
                json!({
                    "candidate_id": s.site,
                    "x_m": s.position.x_m,
                    "z_m": s.position.z_m,
                    "river_cell": s.site >= RIVER_SITE_BASE,
                    "unestimated": false,
                    "total_cost_per_t": e.total_cost_per_t,
                    "iron_groups": {
                        "raw": 0.0,
                        "fuel": group("fuel"),
                        "waste": 0.0,
                        "transport": group("transport"),
                        "wages": group("wages"),
                        "upkeep": group("upkeep"),
                        "capital": group("capital"),
                    },
                    "dc_mwh_per_t": e.dc_mwh_per_t,
                    "metal_t_per_day": e.metal_t_per_day,
                    "transport": e.legs.iter().map(|l| json!({
                        "material": l.material,
                        "kg_per_t": l.kg_per_t,
                        "distance_km": l.km,
                        "cost_per_t": l.cost_per_t,
                        "outgoing": l.outgoing,
                        "source_region": l.source.region,
                        "source_x_m": l.source.position.x_m,
                        "source_z_m": l.source.position.z_m,
                    })).collect::<Vec<_>>(),
                })
            }
        })
        .collect();
    json!({"sites": sites})
}

#[godot_api(secondary)]
impl EconomySession {
    /// 「金属ケイ素」: the location comparison off the main thread (`mode`:
    /// `steam` or `water`).
    #[func]
    fn start_compare_silicon_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        mode: GString,
    ) -> VarDictionary {
        let job = (|| -> Result<super::background::Job, String> {
            let n = region_number(region)?;
            let mode = PowerMode::from_code(&mode.to_string())
                .ok_or_else(|| format!("unknown power: {mode}"))?;
            let planet = self.assembled(&world)?;
            Ok(Box::new(move || {
                let c = planet
                    .compare_silicon_sites(n, mode)
                    .map_err(planet_error)?;
                let stage = silicon_stage_view(&c);
                Ok(json!({
                    "ok": true,
                    "region": n,
                    "route": "silicon_metal",
                    "power_mode": mode.code(),
                    "unestimated": c.unestimated,
                    "before": stage.clone(),
                    "after": stage,
                }))
            }))
        })();
        let work = match job {
            Ok(job) => crate::background::Background::spawn("silicon", job),
            Err(e) => Ok(crate::background::Background::ready(Err(e))),
        };
        match work {
            Ok(work) => dictionary(json!({"ok": true, "ticket": self.quotes.insert(work)})),
            Err(e) => response(Err(e)),
        }
    }
}
