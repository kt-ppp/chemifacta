//! MET3S: the lead works' location comparison for the screens (docs/design/
//! met3-lead-silver.md 「立地の比較」). Numbers, codes and text keys only, as the
//! other works' (`works.rs`): the screen words them from the catalog.
use super::*;
use chemifacta_planet::{LeadComparison, LeadIronFlux, LeadWorks, RegionNumber};

fn stage_view(c: &LeadComparison) -> Value {
    let sites: Vec<Value> = c
        .sites
        .iter()
        .map(|s| match &s.estimate {
            None => json!({
                "candidate_id": s.site,
                "x_m": s.position.x_m,
                "z_m": s.position.z_m,
                "unestimated": true,
                "reason": s.reason,
            }),
            Some(e) => {
                let group = |prefix: &str| -> f64 {
                    e.costs
                        .iter()
                        .filter(|(k, _)| k.split(':').next() == Some(prefix))
                        .map(|(_, v)| *v)
                        .sum()
                };
                let (flux, cinder_at) = match e.iron_flux {
                    LeadIronFlux::IronOre => ("iron_ore", None),
                    LeadIronFlux::Cinder { position, .. } => {
                        ("cinder", Some((position.x_m, position.z_m)))
                    }
                };
                json!({
                    "candidate_id": s.site,
                    "x_m": s.position.x_m,
                    "z_m": s.position.z_m,
                    "unestimated": false,
                    "total_cost_per_t": e.total_cost_per_t,
                    "costs": e.costs,
                    "iron_groups": {
                        "raw": group("raw"),
                        "fuel": group("fuel"),
                        "waste": 0.0,
                        "transport": group("transport"),
                        "wages": group("wages"),
                        "upkeep": group("upkeep"),
                        "capital": group("capital"),
                    },
                    "lead": {
                        "ore_kg_per_t": e.ore_kg_per_t,
                        "iron_flux": flux,
                        "iron_ore_kg_per_t": e.iron_ore_kg_per_t,
                        "cinder_kg_per_t": e.cinder_kg_per_t,
                        "limestone_kg_per_t": e.limestone_kg_per_t,
                        "coke_kg_per_t": e.coke_kg_per_t,
                        "coal_kg_per_t": e.coal_kg_per_t,
                        "bullion_t_per_day": e.bullion_t_per_day,
                        "so2_kg_per_t": e.so2_kg_per_t,
                        "dust_kg_per_t": e.dust_kg_per_t,
                        "notes": e.notes,
                        "cinder_x_m": cinder_at.map(|c| c.0),
                        "cinder_z_m": cinder_at.map(|c| c.1),
                    },
                })
            }
        })
        .collect();
    json!({"sites": sites, "note": c.note, "unestimated": c.unestimated})
}

#[godot_api(secondary)]
impl EconomySession {
    /// MET3S 「鉛（反射炉）」「鉛（溶鉱炉）」: the location comparison (`works`:
    /// `lead_reverberatory_works` or `lead_blast_furnace_works`) off the main
    /// thread; research changes nothing in it.
    #[func]
    fn start_compare_lead_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        works: GString,
    ) -> VarDictionary {
        let job = (|| -> Result<super::background::Job, String> {
            let n: RegionNumber = region_number(region)?;
            let which = match works.to_string().as_str() {
                "lead_reverberatory_works" => LeadWorks::Reverberatory,
                "lead_blast_furnace_works" => LeadWorks::BlastFurnace,
                other => return Err(format!("unknown lead works {other}")),
            };
            let planet = self.assembled(&world)?;
            Ok(Box::new(move || {
                let c = planet.compare_lead_sites(n, which).map_err(planet_error)?;
                let stage = stage_view(&c);
                Ok(json!({
                    "ok": true,
                    "region": n,
                    "route": works.to_string(),
                    "unestimated": c.unestimated,
                    "before": stage.clone(),
                    "after": stage,
                }))
            }))
        })();
        let work = match job {
            Ok(job) => crate::background::Background::spawn("lead", job),
            Err(e) => Ok(crate::background::Background::ready(Err(e))),
        };
        match work {
            Ok(work) => dictionary(json!({"ok": true, "ticket": self.quotes.insert(work)})),
            Err(e) => response(Err(e)),
        }
    }
}
