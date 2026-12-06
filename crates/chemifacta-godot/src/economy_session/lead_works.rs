//! MET3S: the lead works' location comparison for the screens (docs/design/
//! met3-lead-silver.md 「立地の比較」). Numbers, codes and text keys only, as the
//! other works' (`works.rs`): the screen words them from the catalog.
use super::*;
use chemifacta_planet::{LeadComparison, LeadIronFlux, LeadWorks, RegionNumber};

/// TXT5: a cost group of a lead estimate. The coal a reverberatory works
/// burns and the coke a blast furnace charges (`raw:coal`, `raw:coke`) are
/// fuel, not raw material, and the power is counted with the fuel, so the
/// groups add up to the total.
fn group(costs: &std::collections::BTreeMap<String, f64>, prefix: &str) -> f64 {
    let is_fuel = |k: &str| {
        matches!(k.split(':').next(), Some("fuel" | "power")) || k == "raw:coal" || k == "raw:coke"
    };
    costs
        .iter()
        .filter(|(k, _)| {
            if prefix == "fuel" {
                is_fuel(k)
            } else {
                k.split(':').next() == Some(prefix) && !is_fuel(k)
            }
        })
        .map(|(_, v)| *v)
        .sum()
}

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
                        "raw": group(&e.costs, "raw"),
                        "fuel": group(&e.costs, "fuel"),
                        "waste": 0.0,
                        "transport": group(&e.costs, "transport"),
                        "wages": group(&e.costs, "wages"),
                        "upkeep": group(&e.costs, "upkeep"),
                        "capital": group(&e.costs, "capital"),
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

#[cfg(test)]
mod tests {
    use super::group;
    use std::collections::BTreeMap;

    fn costs(items: &[(&str, f64)]) -> BTreeMap<String, f64> {
        items.iter().map(|(k, v)| ((*k).to_owned(), *v)).collect()
    }

    /// TXT5: the reverberatory works' coal is fuel (it showed 「燃料 0」), the
    /// coal's freight stays transport, and the groups add up to the total.
    #[test]
    fn reverberatory_coal_is_fuel() {
        let c = costs(&[
            ("raw:ore", 100.0),
            ("transport:ore", 10.0),
            ("raw:coal", 40.0),
            ("transport:coal", 5.0),
            ("wages", 3.0),
            ("upkeep", 2.0),
            ("capital", 1.0),
            ("power", 0.5),
        ]);
        assert_eq!(group(&c, "fuel"), 40.5);
        assert_eq!(group(&c, "raw"), 100.0);
        assert_eq!(group(&c, "transport"), 15.0);
        let sum: f64 = ["raw", "fuel", "transport", "wages", "upkeep", "capital"]
            .iter()
            .map(|p| group(&c, p))
            .sum();
        assert_eq!(sum, c.values().sum::<f64>());
    }

    /// The blast furnace's coke is its fuel too (as the iron works' `fuel:coke`).
    #[test]
    fn blast_furnace_coke_is_fuel() {
        let c = costs(&[
            ("raw:iron_ore", 7.0),
            ("raw:limestone", 3.0),
            ("raw:coke", 20.0),
        ]);
        assert_eq!(group(&c, "fuel"), 20.0);
        assert_eq!(group(&c, "raw"), 10.0);
    }
}
