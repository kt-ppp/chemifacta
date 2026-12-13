//! PH1g (docs/design/ph1g-friction.md 1): a daily order of crops, animal
//! by-products or other raw materials stops when the last works that takes it
//! is paused or removed, so that a shelved factory does not go on buying.
//!
//! Only the player's own pause or removal stops an order: a day run never
//! does, so a save advances as before until the player acts.
use chemifacta_economy::{Feedstock, FertilizerFeedstock};

use crate::{RegionNumber, Result, World};

impl World {
    /// The standing daily order of `code` in region `number`, kg (0: none).
    pub(crate) fn standing_order_kg(&self, number: RegionNumber, code: &str) -> Result<f64> {
        let economy = self.economy();
        Ok(match code {
            "grain" | "root" | "tuber" => self
                .crop_supply_view(number)?
                .and_then(|v| v.crops.into_iter().find(|c| c.crop == code))
                .map_or(0.0, |c| c.order_kg_per_day),
            "hide" | "bone" | "meat" => self
                .animal_supply_view(number)?
                .and_then(|v| v.supplies.into_iter().find(|s| s.supply == code))
                .map_or(0.0, |s| s.order_kg_per_day),
            "milk" => economy
                .milk_supply_view(number, None)?
                .map_or(0.0, |v| v.order_kg_per_day),
            "rubber" => economy
                .rubber_import()
                .filter(|r| r.settings.port_region == number)
                .map_or(0.0, |r| r.order_kg_per_day),
            "tallow" | "coconut_oil" => self.soap_market_view(number)?.map_or(0.0, |v| {
                if code == "tallow" {
                    v.tallow_order_kg_per_day
                } else {
                    v.coconut_oil_order_kg_per_day
                }
            }),
            "phosphate_rock" | "bone_ash" => {
                self.fertilizer_market_view(number)?.map_or(0.0, |v| {
                    if code == "phosphate_rock" {
                        v.phosphate_rock_order_kg_per_day
                    } else {
                        v.bone_ash_order_kg_per_day
                    }
                })
            }
            _ => 0.0,
        })
    }

    fn stop_standing_order(&mut self, number: RegionNumber, code: &str) -> Result<()> {
        match code {
            "grain" | "root" | "tuber" => self.set_crop_order(number, code, 0.0),
            "hide" | "bone" | "meat" => self.set_animal_order(number, code, 0.0),
            "milk" => self.set_milk_order(number, 0.0),
            "rubber" => self.set_rubber_order(number, 0.0),
            "tallow" => self.set_soap_feed_order(number, Feedstock::Tallow, 0.0),
            "coconut_oil" => self.set_soap_feed_order(number, Feedstock::CoconutOil, 0.0),
            "phosphate_rock" => {
                self.set_fertilizer_feed_order(number, FertilizerFeedstock::PhosphateRock, 0.0)
            }
            "bone_ash" => self.set_fertilizer_feed_order(number, FertilizerFeedstock::BoneAsh, 0.0),
            _ => Ok(()),
        }
    }

    /// Stops, in every region, the orders among `codes` that no works left
    /// running anywhere takes. Returns the codes whose orders were stopped.
    pub(crate) fn stop_unused_orders(&mut self, codes: &[&'static str]) -> Result<Vec<String>> {
        let mut stopped = Vec::new();
        for &code in codes {
            let taken = self.regions().values().any(|r| {
                r.industry()
                    .works()
                    .values()
                    .any(|w| w.enabled && w.order_codes().contains(&code))
            });
            if taken {
                continue;
            }
            let numbers: Vec<RegionNumber> = self.regions().keys().copied().collect();
            let mut any = false;
            for number in numbers {
                if self.standing_order_kg(number, code)? > 0.0 {
                    self.stop_standing_order(number, code)?;
                    any = true;
                }
            }
            if any {
                stopped.push(code.to_owned());
            }
        }
        Ok(stopped)
    }

    /// The orders the works `id` of region `number` takes.
    pub(crate) fn works_order_codes(&self, number: RegionNumber, id: u64) -> Vec<&'static str> {
        self.regions()
            .get(&number)
            .and_then(|r| r.industry().works().get(&id))
            .map_or_else(Vec::new, |w| w.order_codes())
    }
}
