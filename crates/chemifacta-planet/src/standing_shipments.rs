//! LOG1 (docs/design/log1-standing-shipments.md): standing shipments between
//! regions. Each one names a good of a region, a destination, a mode and a
//! rule, and sends by itself once a day, after the day's great works, by the
//! same freight as a shipment sent by hand (`World::send`).
//!
//! LOG1b adds the third rule: only what a great work still lacks, after what
//! has arrived (at the work or in its region's warehouse) and what is on the
//! way. Once that is nothing the shipment stops by itself and says so.
//!
//! The good is a cargo (and, for coal, its seam), not one warehouse row: the
//! day takes it from every place of the region's warehouse that holds it, so
//! the shipment goes on when a factory or a mine is rebuilt.
use std::collections::BTreeMap;

use chemifacta_economy::regional::{RegionalError, ShipmentSource, works::delivery::CityGood};
use serde::{Deserialize, Serialize};

use crate::{
    GREAT_WORK_TOLERANCE_UG, InterRegionNetwork, PlanetError, RegionNumber, Result, RouteKind,
    World, ensure,
};

/// Less than this does not set out (and no lot may round to nothing).
const LEAST_UG: u128 = 1_000_000;
/// The most grams a rule names.
const MOST_GRAMS: u64 = 1_000_000_000_000_000;

/// What a standing shipment sends each day.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StandingRule {
    /// 「毎日 %s ずつ送る」: this many grams, or what there is.
    Daily { grams: u64 },
    /// 「倉庫に %s より多くある分を送る」: everything over this many grams.
    Above { grams: u64 },
    /// 「大事業「%s」に要る分だけ送る」 (LOG1b): the great work's key.
    GreatWork { work: String },
}

impl StandingRule {
    fn validate(&self) -> Result<()> {
        ensure(
            match self {
                Self::Daily { grams } => *grams > 0 && *grams <= MOST_GRAMS,
                Self::Above { grams } => *grams <= MOST_GRAMS,
                Self::GreatWork { work } => !work.is_empty(),
            },
            "standing shipment amount",
        )
    }
    /// µg to send of the `held` µg of the warehouse today. `lacking` is what
    /// the great work of the third rule still wants.
    fn amount(&self, held: u128, lacking: u128) -> u128 {
        match self {
            Self::Daily { grams } => held.min(u128::from(*grams) * 1_000_000),
            Self::Above { grams } => held.saturating_sub(u128::from(*grams) * 1_000_000),
            Self::GreatWork { .. } => held.min(lacking),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StandingShipment {
    pub id: u64,
    pub from: RegionNumber,
    pub to: RegionNumber,
    pub kind: RouteKind,
    /// The cargo id the routes see (`ShipmentQuote::cargo`).
    pub cargo: String,
    /// Coal only: the seam (`main` or `pyritic_bench`) its lots come from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seam: Option<String>,
    pub rule: StandingRule,
    #[serde(default, skip_serializing_if = "is_false")]
    pub paused: bool,
    /// Why nothing could set out on the last day, when the route was why.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blocked: Option<StandingBlock>,
}
fn is_false(b: &bool) -> bool {
    !*b
}

/// 「送れません（…）」 of the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StandingBlock {
    /// 「道がありません」: no road from the goods to the city, or no route
    /// that carries them.
    NoRoad,
    /// 「道の容量を超えます」
    Capacity,
}

/// What the day's standing shipments did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StandingDay {
    /// The shipments that set out today (`InterRegionShipment::id`).
    pub sent: Vec<u64>,
    /// 「資金が足りないため、%s の定期便を今日は送りませんでした。」
    pub unpaid: Vec<StandingShipment>,
    /// 「大事業「%s」に要る%sがそろったので、定期便を止めました。」
    pub met: Vec<StandingShipment>,
}

/// The seam of a coal lot: coal of two seams is two goods.
fn seam(cargo: &str, source: &ShipmentSource) -> Option<String> {
    if cargo == "coal"
        && let ShipmentSource::DepotLot { key } = source
    {
        return ["main", "pyritic_bench"]
            .into_iter()
            .find(|s| key.ends_with(&format!(":{s}")))
            .map(str::to_owned);
    }
    None
}

impl World {
    /// The cargo a source of region `from` travels as.
    fn source_cargo(&self, from: RegionNumber, source: &ShipmentSource) -> Result<String> {
        match source {
            ShipmentSource::CrudeTank { well } => Ok(self.crude_tank_item(from, *well)?.to_owned()),
            _ => Ok(self.region(from)?.industry().shipment_micrograms(source)?.0),
        }
    }

    /// Every place of region `from`'s warehouse that holds the good, with its
    /// µg, in the order of the warehouse.
    pub fn standing_sources(
        &self,
        from: RegionNumber,
        cargo: &str,
        coal_seam: Option<&str>,
    ) -> Result<Vec<(ShipmentSource, u128)>> {
        let mut out = Vec::new();
        for (source, _, held) in self.region(from)?.industry().shipment_sources() {
            if self.source_cargo(from, &source)? == cargo
                && seam(cargo, &source).as_deref() == coal_seam
            {
                out.push((source, held));
            }
        }
        Ok(out)
    }

    /// µg of `cargo` on the way to region `to` from other regions.
    pub(crate) fn coming_ug(&self, to: RegionNumber, cargo: &str) -> Result<u128> {
        self.network()
            .shipments()
            .values()
            .filter(|s| s.quote.to == to && s.quote.cargo == cargo)
            .try_fold(0u128, |sum, s| Ok(sum.saturating_add(s.micrograms()?)))
    }

    /// LOG1b: µg of `cargo` great work `key` still lacks: what it asks, less
    /// what has arrived (at the work, or in its region's warehouse at the
    /// quality asked) and what is on the way. Under 1 g is nothing.
    pub fn great_work_lacking_ug(&self, key: &str, cargo: &str) -> Result<u128> {
        let data = self.great_work_data();
        let Some(work) = data.work(key) else {
            return Ok(0);
        };
        let Some(good) = work.goods.iter().find(|g| g.item == cargo) else {
            return Ok(0);
        };
        let state = self.great_works();
        if state.is_some_and(|s| s.completed_day(key).is_some()) {
            return Ok(0);
        }
        let held = match (self.regions().get(&work.region), CityGood::from_code(cargo)) {
            (Some(r), Some(city_good)) => {
                r.industry()
                    .city_stock(city_good, good.min_fraction)?
                    .passing_ug
            }
            _ => 0,
        };
        let have = [
            state.map_or(0, |s| s.delivered_ug(key, cargo)),
            state.map_or(0, |s| s.in_transit_ug(key, cargo)),
            held,
        ]
        .into_iter()
        .fold(self.coming_ug(work.region, cargo)?, |sum, ug| {
            sum.saturating_add(u128::from(ug))
        });
        let lacking = u128::from(good.required_ug()).saturating_sub(have);
        Ok(if lacking < u128::from(GREAT_WORK_TOLERANCE_UG) {
            0
        } else {
            lacking
        })
    }

    /// LOG1b: whether region `from` holds any of the good at the quality the
    /// great work asks (lots that would not count are not sent).
    fn passes_for_work(&self, from: RegionNumber, key: &str, cargo: &str) -> Result<bool> {
        let min = self
            .great_work_data()
            .work(key)
            .and_then(|w| w.goods.iter().find(|g| g.item == cargo))
            .and_then(|g| g.min_fraction);
        Ok(match (min, CityGood::from_code(cargo)) {
            (Some(min), Some(good)) => {
                let industry = self.region(from)?.industry();
                industry.city_stock(good, Some(min))?.passing_ug > 0
            }
            _ => true,
        })
    }

    pub fn standing_shipments(&self) -> &BTreeMap<u64, StandingShipment> {
        &self.network().standing
    }

    /// 「定期便にする」: the good of `source` (a row of region `from`'s
    /// warehouse) goes to `to` by `kind` from the next day on.
    pub fn add_standing_shipment(
        &mut self,
        from: RegionNumber,
        to: RegionNumber,
        kind: RouteKind,
        source: &ShipmentSource,
        rule: StandingRule,
    ) -> Result<u64> {
        ensure(from != to, "inter-region shipment needs two regions")?;
        self.region(to)?;
        rule.validate()?;
        let cargo = self.source_cargo(from, source)?;
        if let StandingRule::GreatWork { work } = &rule {
            ensure(
                self.great_work_data()
                    .work(work)
                    .is_some_and(|w| w.region == to && w.goods.iter().any(|g| g.item == cargo)),
                "standing shipment for a great work",
            )?;
        }
        // The mode must carry the good (a fresh network: today's use of the
        // route does not count).
        InterRegionNetwork::default().quote(
            self.config(),
            self.region(from)?.industry().logistics().catalog(),
            from,
            to,
            kind,
            &cargo,
            1000,
            self.today(),
        )?;
        let network = self.network_mut();
        let id = network
            .standing
            .last_key_value()
            .map_or(0, |(&id, _)| id)
            .checked_add(1)
            .ok_or(PlanetError::Overflow)?;
        network.standing.insert(
            id,
            StandingShipment {
                id,
                from,
                to,
                kind,
                seam: seam(&cargo, source),
                cargo,
                rule,
                paused: false,
                blocked: None,
            },
        );
        Ok(id)
    }

    /// 「止める」「再開する」.
    pub fn set_standing_paused(&mut self, id: u64, paused: bool) -> Result<()> {
        let standing = self
            .network_mut()
            .standing
            .get_mut(&id)
            .ok_or(PlanetError::Missing("standing shipment"))?;
        standing.paused = paused;
        standing.blocked = None;
        Ok(())
    }

    /// 「消す」. Lots already on the way arrive.
    pub fn remove_standing_shipment(&mut self, id: u64) -> Result<()> {
        self.network_mut()
            .standing
            .remove(&id)
            .map(|_| ())
            .ok_or(PlanetError::Missing("standing shipment"))
    }

    /// The day's standing shipments, in the order they were made.
    pub(crate) fn advance_standing_shipments(&mut self) -> Result<StandingDay> {
        let mut day = StandingDay::default();
        let running: Vec<StandingShipment> = self
            .network()
            .standing
            .values()
            .filter(|s| !s.paused)
            .cloned()
            .collect();
        for standing in running {
            let sources =
                self.standing_sources(standing.from, &standing.cargo, standing.seam.as_deref())?;
            let held = sources.iter().map(|(_, ug)| ug).sum();
            let (lacking, passes) = match &standing.rule {
                StandingRule::GreatWork { work } => (
                    self.great_work_lacking_ug(work, &standing.cargo)?,
                    self.passes_for_work(standing.from, work, &standing.cargo)?,
                ),
                _ => (0, true),
            };
            let for_work = matches!(standing.rule, StandingRule::GreatWork { .. });
            if for_work && lacking == 0 {
                self.stop_met(&standing, &mut day);
                continue;
            }
            let mut left = if passes {
                standing.rule.amount(held, lacking)
            } else {
                0
            };
            // What the great work lacks after today's lots.
            let mut unsent = lacking;
            let mut sent = false;
            let mut blocked = None;
            for (source, held) in sources {
                let amount = left.min(held);
                if amount < LEAST_UG {
                    continue;
                }
                match self.send_micrograms(
                    standing.from,
                    standing.to,
                    standing.kind,
                    source,
                    amount,
                ) {
                    Ok(id) => {
                        day.sent.push(id);
                        left -= amount;
                        unsent = unsent.saturating_sub(amount);
                        sent = true;
                    }
                    Err(PlanetError::InsufficientFunds { .. }) => {
                        day.unpaid.push(standing.clone());
                        break;
                    }
                    // No road from this place to the city: the others may go.
                    Err(PlanetError::Regional(RegionalError::Logistics(
                        chemifacta_logistics::LogisticsError::NoRoute,
                    ))) => blocked = Some(StandingBlock::NoRoad),
                    // The route is full, or no longer carries the good.
                    Err(PlanetError::Capacity) => {
                        blocked = Some(StandingBlock::Capacity);
                        break;
                    }
                    Err(PlanetError::NoRoute { .. } | PlanetError::IncompatibleCargo { .. }) => {
                        blocked = Some(StandingBlock::NoRoad);
                        break;
                    }
                    Err(e) => return Err(e),
                }
            }
            if let Some(s) = self.network_mut().standing.get_mut(&standing.id) {
                s.blocked = blocked.filter(|_| !sent);
            }
            // The last of it set out today.
            if for_work && unsent < u128::from(GREAT_WORK_TOLERANCE_UG) {
                self.stop_met(&standing, &mut day);
            }
        }
        Ok(day)
    }

    /// LOG1b: stops a shipment whose great work has enough, and says so.
    fn stop_met(&mut self, standing: &StandingShipment, day: &mut StandingDay) {
        if let Some(s) = self.network_mut().standing.get_mut(&standing.id) {
            s.paused = true;
            s.blocked = None;
            day.met.push(s.clone());
        }
    }

    /// LOG1b: another great work was chosen. What was sent for the others
    /// stops, or the new one would take the goods and they would never be
    /// enough.
    pub(crate) fn stop_standing_for_other_works(&mut self, chosen: &str) {
        for s in self.network_mut().standing.values_mut() {
            if matches!(&s.rule, StandingRule::GreatWork { work } if work != chosen) {
                s.paused = true;
                s.blocked = None;
            }
        }
    }

    pub(crate) fn validate_standing_shipments(&self) -> Result<()> {
        for (&id, s) in &self.network().standing {
            s.rule.validate()?;
            if let StandingRule::GreatWork { work } = &s.rule {
                ensure(
                    self.great_work_data().work(work).is_some(),
                    "standing shipment great work",
                )?;
            }
            ensure(
                id == s.id
                    && s.from != s.to
                    && self.regions().contains_key(&s.from)
                    && self.regions().contains_key(&s.to)
                    && !s.cargo.is_empty(),
                "standing shipment",
            )?;
        }
        Ok(())
    }
}
