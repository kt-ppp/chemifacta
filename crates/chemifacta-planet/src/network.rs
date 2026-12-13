//! Inter-region freight (地域間輸送). Routes come from the planet
//! configuration; containers, loading factors, compatibility, freight rates
//! and daily capacity come from the M11 catalogue through its public API.
use std::collections::BTreeMap;

use chemifacta_economy::regional::ShipmentSource;
use chemifacta_environment::Stock;
use chemifacta_logistics::{Catalog, Container, Grams};
use serde::{Deserialize, Serialize};

use crate::{PlanetConfig, PlanetError, RegionNumber, Result, RouteKind, ensure};

/// A priced, capacity-checked inter-region shipment before dispatch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShipmentQuote {
    pub route: u32,
    pub from: RegionNumber,
    pub to: RegionNumber,
    pub kind: RouteKind,
    pub cargo: String,
    pub container: Container,
    /// Freight mass proxy (g, rounded up from the physical lot).
    pub amount_grams: u64,
    /// Cargo mass / container load factor (M11 nominal load).
    pub nominal_load_grams: u64,
    pub distance_km: u32,
    pub days: u64,
    pub cost_silver: u64,
    pub departure_day: u64,
    pub arrival_day: u64,
    /// MET1d-3: the part of `cost_silver` that hauls a warehouse lot or a
    /// works item from the places it lies at to the city. Omitted when 0.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub haul_silver: u64,
}
fn is_zero(n: &u64) -> bool {
    *n == 0
}

/// MET1d-3: the M11 cargo a shipment cargo id is carried as. The ore, fuel
/// and pig iron of the works go by the bulk-solid rules of the existing
/// cargo `coal` (load factor 1, no residue) [simplification]; the others are
/// their own.
pub fn physical_cargo(cargo: &str) -> &str {
    match cargo {
        // ELEC3d: the copper in its plates and cakes goes as the pig iron does; the crystals and
        // the slime in sacks.
        "blister_copper" | "anode_copper" | "refined_copper" => "coal",
        "bluestone" | "nickel_vitriol" | "anode_slime" => "soda_ash",
        "hematite_ore"
        | "charcoal"
        | "coke"
        | "pig_iron"
        | "lead_bullion"
        | "silver_bullion"
        | "litharge"
        | "poor_lead"
        | "rich_lead"
        | "wood"
        | "river_sand"
        // GEO1d-5: the pegmatite ore (feldspar) for a porcelain kiln of another region.
        | "pegmatite_ore"
        // FIX9: the ores of the dry-cell and nickel benches.
        | "manganese_ore"
        | "nickel_sulfide_ore"
        | "mud_scum"
        | "phosphate_rock"
        | "bone_ash"
        | "superphosphate"
        | "ammonium_sulfate"
        | "nitre"
        | "nitre_cake"
        | "precipitated_phosphate" => "coal",
        "hydrochloric_acid" => "recovered_hydrochloric_acid",
        // HP1d: liquid ammonia in its pressure vessels is carried as a
        // liquid [simplification].
        // HP1e-2: nitric acid in carboys and the soda tower's liquor too.
        // PET1d-2: crude and the petroleum oils in barrels as the other
        // liquids; paraffin wax, a solid, in sacks.
        // POLY1c-2: the resin chain's liquids in carboys and barrels (methanol,
        // acetic acid, wood tar, formalin, skim milk); phenol, the resin and the
        // casein plastic, solids, in sacks.
        "methanol" | "acetic_acid" | "wood_tar" | "formalin" | "skim_milk" => "water",
        "phenol" | "phenolic_resin" | "casein_plastic" => "soda_ash",
        // FERM1-2: roots and tubers as bulk solids; grain, malt, dried starch
        // and pressed yeast in sacks; syrup and spirit in barrels
        // [simplification: the M11 cargoes have no foodstuffs of their own].
        "ferm_sugar_root" | "ferm_tuber" | "chalk" => "coal",
        // MET2b-3.2: the pyrites cinder of a lead chamber, a dry bulk solid like the ore it
        // replaces as the iron flux [simplification: M11 has no cargo of its own].
        chemifacta_economy::regional::CINDER_CARGO => "coal",
        "ferm_grain" | "malt" | "dried_starch" | "pressed_yeast" => "soda_ash",
        "sugar_syrup" | "ethanol" => "water",
        // FERM2-3: the powders and crystals of the pharmaceutical works and the
        // sugar in sacks; the solvents in barrels; the black as bulk solids.
        "salicylic_acid" | "aspirin" | "acetanilide" | "granulated_sugar" => "soda_ash",
        "ether" | "chloroform" => "water",
        "bone_char" => "coal",
        // FERM3: hide pieces and bones as bulk solids; meat, preserved food, glue and
        // gelatin in sacks and casks [simplification: M11 has no cargo of its own].
        "hide_pieces" | "animal_bone" => "coal",
        "animal_meat" | "preserved_food" | "animal_glue" | "edible_gelatin" => "soda_ash",
        // ADV1e: the accumulator cells, the photographic paper and the silicon
        // metal and carbide in cases and sacks; the chlorosilane in closed drums
        // [simplification: M11 has no cargo of its own].
        "accumulator" | "photo_paper" | "silicon_metal" | "silicon_carbide" => "soda_ash",
        "chlorosilane" => "water",
        // NUC1e: the colourant, the oxalate and the radium salt in sacks and tins; the
        // thorium nitrate as a solution in closed drums [simplification].
        "uranium_yellow" | "rare_earth_oxalate" | "radium_chloride" => "soda_ash",
        "thorium_nitrate" => "water",
        // ELEC4-3: aluminium ingots are carried as refined copper is, in pigs [simplification: M11 has no cargo of its own].
        "aluminium" => "coal",
        "tallow" | "coconut_oil" | "caustic_liquor" | "caustic_soda" | "crude_glycerin"
        | "liquid_ammonia" | "nitric_acid" | "nitrite_liquor" | "crude_oil"
        | "retort_crude_oil" | "lamp_oil" | "naphtha" | "heavy_oil" | "alizarin_paste" => "water",
        // ORG1f: the pressed cake as a bulk solid (before the crude items,
        // whose names also begin "crude_").
        "crude_anthracene" => "coal",
        crude if chemifacta_economy::regional::works::crude_item_parts(crude).is_some() => "water",
        // POLY1e & ACID2e: packaged solid goods & commercial explosives in cases/sacks.
        // POLY1d-2: baled pulp / rayon fiber / cellophane and closed-drum CS2.
        "carbon_disulfide" => "water",
        "soap" | "quicklime" | "porcelain" | "bleaching_powder" | "slaked_lime" | "paraffin_wax"
        | "crude_rubber" | "rubber_goods" | "ebonite" | "black_powder" | "dynamite"
        | "unbleached_pulp" | "dissolving_pulp" | "rayon_fiber" | "cellophane" => "soda_ash",
        other => other,
    }
}

/// A physical lot travelling between regions. It belongs to no region's
/// inventory until arrival and is part of the planet conservation audit.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InterRegionShipment {
    pub id: u64,
    pub quote: ShipmentQuote,
    pub source: ShipmentSource,
    pub lot: Stock,
    /// MET1d-3: the composition-preserving lot of a warehouse lot or works
    /// item (for a works item `lot` is empty: it is not in a regional mass
    /// account). Omitted for the other shipments.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub metal_lot: Option<chemifacta_core::metallurgy::lot::Lot>,
}
impl InterRegionShipment {
    /// The lot's mass, µg (a works item's from its lot).
    pub fn micrograms(&self) -> Result<u128> {
        match (&self.source, &self.metal_lot) {
            (ShipmentSource::WorksItem { .. }, Some(lot)) => Ok(works_lot_micrograms(lot)?),
            _ => Ok(self.lot.total()?.0),
        }
    }
}
/// MET1d-3: a works item's µg (its lot's mass, rounded).
pub fn works_lot_micrograms(lot: &chemifacta_core::metallurgy::lot::Lot) -> Result<u128> {
    let elements = chemifacta_core::element::ElementTable::builtin()
        .map_err(|e| PlanetError::Invalid(e.to_string()))?;
    let kg = lot
        .mass_kg(&elements)
        .map_err(|e| PlanetError::Invalid(e.to_string()))?;
    Ok((kg * 1e9).round() as u128)
}

/// Recent arrival, for the day report (「{地域名} から {品目} {量} kg が届きました」).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Arrival {
    pub shipment: u64,
    pub from: RegionNumber,
    pub to: RegionNumber,
    pub cargo: String,
    pub micrograms: u128,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InterRegionNetwork {
    shipments: BTreeMap<u64, InterRegionShipment>,
    next_id: u64,
    /// LOG1: the standing shipments (absent, and not saved, when there are
    /// none).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) standing: BTreeMap<u64, crate::StandingShipment>,
}

/// BAL6 P9: a city merchant's freight to the remote market, silver per kg of
/// soda ash (1 t quoted on the planet's routes at the bundled M11 rates).
#[derive(Debug, Clone, PartialEq)]
pub struct ExportFreight {
    /// The seaport the soda ash leaves from (the region itself if a port).
    pub port: RegionNumber,
    /// Regions on the cheapest road path to the port, from the city's own.
    pub path: Vec<RegionNumber>,
    pub road_km: u64,
    pub road_per_kg: f64,
    /// The sea beyond the port (`ExportRule::sea_km_beyond_port`).
    pub sea_per_kg: f64,
    pub freight_per_kg: f64,
}

/// SALT1b-4 (rule 2, BAL6 P9): cheapest inter-region freight of 1 t of `"salt"`
/// from `from`'s city to `to`'s city over the planet's road and sea routes
/// (ties by region number).
#[derive(Debug, Clone, PartialEq)]
pub struct SaltFreight {
    pub from: RegionNumber,
    pub to: RegionNumber,
    pub path: Vec<RegionNumber>,
    pub distance_km: u64,
    /// Days on the way along the path, one lot sent on from each region.
    pub days: u64,
    pub freight_per_kg: f64,
}

impl InterRegionNetwork {
    /// SALT1b-4 (rule 2): cheapest inter-region freight of 1 t of `"salt"`
    /// from `from` to `to` over the planet's road and sea routes (ties by
    /// region number). Pure: a fresh network, so no shipment uses any route
    /// capacity.
    pub fn salt_freight(
        config: &PlanetConfig,
        catalog: &Catalog,
        from: RegionNumber,
        to: RegionNumber,
    ) -> Result<SaltFreight> {
        Self::cargo_freight(config, catalog, from, to, "salt")
    }
    /// BAL7b (F2): cheapest delivered freight cost of sulfuric acid
    /// (1 kg wet lot including lined-tank container factor) from `from` to
    /// `to` over the planet's road and sea routes (ties by region number).
    /// Pure: a fresh network, so no shipment uses any route capacity.
    pub fn acid_freight(
        config: &PlanetConfig,
        catalog: &Catalog,
        from: RegionNumber,
        to: RegionNumber,
    ) -> Result<SaltFreight> {
        Self::cargo_freight(config, catalog, from, to, "sulfuric_acid")
    }
    /// MET1d-3 (decision 3): cheapest inter-region freight of 1 t of a bulk
    /// solid (the M11 rules of `coal`: ore, limestone, fuel, pig iron) from
    /// `from` to `to` (ties by region number). Pure.
    pub fn bulk_freight(
        config: &PlanetConfig,
        catalog: &Catalog,
        from: RegionNumber,
        to: RegionNumber,
    ) -> Result<SaltFreight> {
        Self::cargo_freight(config, catalog, from, to, "coal")
    }
    /// Cheapest inter-region freight of 1 t of `cargo` from `from` to `to`
    /// over the planet's road and sea routes (ties by region number). Pure.
    pub fn cargo_freight(
        config: &PlanetConfig,
        catalog: &Catalog,
        from: RegionNumber,
        to: RegionNumber,
        cargo: &str,
    ) -> Result<SaltFreight> {
        const TONNE: u64 = 1_000_000;
        let empty = Self::default();
        type Reach = (f64, u64, u64, Vec<RegionNumber>);
        let mut best: BTreeMap<RegionNumber, Reach> =
            BTreeMap::from([(from, (0.0, 0, 0, vec![from]))]);
        let mut done = std::collections::BTreeSet::new();
        loop {
            let (node, (cost, km, days, path)) = best
                .iter()
                .filter(|(n, _)| !done.contains(*n))
                .min_by(|a, b| a.1.0.total_cmp(&b.1.0).then(a.0.cmp(b.0)))
                .map(|(n, v)| (*n, v.clone()))
                .ok_or(PlanetError::Unreachable(to))?;
            if node == to {
                return Ok(SaltFreight {
                    from,
                    to,
                    path,
                    distance_km: km,
                    days,
                    freight_per_kg: cost,
                });
            }
            done.insert(node);
            for r in &config.routes {
                let other = if r.a == node {
                    r.b
                } else if r.b == node {
                    r.a
                } else {
                    continue;
                };
                if done.contains(&other) {
                    continue;
                }
                let q = match empty.quote(config, catalog, node, other, r.kind, cargo, TONNE, 1) {
                    Ok(q) => q,
                    Err(PlanetError::IncompatibleCargo { .. } | PlanetError::NoRoute { .. }) => {
                        continue;
                    }
                    Err(e) => return Err(e),
                };
                let c = cost + q.cost_silver as f64 / 1000.0;
                if best.get(&other).is_none_or(|old| c < old.0) {
                    let mut p = path.clone();
                    p.push(other);
                    best.insert(other, (c, km + u64::from(r.distance_km), days + q.days, p));
                }
            }
        }
    }
    /// BAL6 P9 (BAL5 case B): freight from `number`'s city to the remote
    /// market. Ports are the regions at either end of a sea route; the road
    /// path is the cheapest by freight (ties by region number); the sea leg
    /// beyond the port is charged at the sea route's rate per km. Pure: a
    /// fresh network, so no shipment uses any route capacity. A planet save
    /// without the rule uses the bundled one.
    pub fn export_freight(
        config: &PlanetConfig,
        catalog: &Catalog,
        number: RegionNumber,
    ) -> Result<ExportFreight> {
        const CARGO: &str = "soda_ash";
        const TONNE: u64 = 1_000_000;
        let rule = match &config.exports {
            Some(rule) => rule.clone(),
            None => PlanetConfig::bundled()?
                .exports
                .ok_or(PlanetError::Missing("export rule"))?,
        };
        let empty = Self::default();
        let per_kg = |from, to, kind| -> Result<f64> {
            let q = empty.quote(config, catalog, from, to, kind, CARGO, TONNE, 1)?;
            Ok(q.cost_silver as f64 / 1000.0)
        };
        let sea = config
            .routes
            .iter()
            .filter(|r| r.kind == RouteKind::Sea)
            .min_by_key(|r| r.id)
            .ok_or(PlanetError::Missing("sea route"))?;
        let sea_per_kg = per_kg(sea.a, sea.b, RouteKind::Sea)? / f64::from(sea.distance_km)
            * f64::from(rule.sea_km_beyond_port);
        let ports: std::collections::BTreeSet<RegionNumber> = config
            .routes
            .iter()
            .filter(|r| r.kind == RouteKind::Sea)
            .flat_map(|r| [r.a, r.b])
            .collect();
        // Dijkstra on silver per kg over the roads; ties by region number.
        let mut best: BTreeMap<RegionNumber, (f64, u64, Vec<RegionNumber>)> =
            BTreeMap::from([(number, (0.0, 0, vec![number]))]);
        let mut done = std::collections::BTreeSet::new();
        loop {
            let (node, (cost, km, path)) = best
                .iter()
                .filter(|(n, _)| !done.contains(*n))
                .min_by(|a, b| a.1.0.total_cmp(&b.1.0).then(a.0.cmp(b.0)))
                .map(|(n, v)| (*n, v.clone()))
                .ok_or(PlanetError::Missing("road path to a seaport"))?;
            if ports.contains(&node) {
                return Ok(ExportFreight {
                    port: node,
                    path,
                    road_km: km,
                    road_per_kg: cost,
                    sea_per_kg,
                    freight_per_kg: cost + sea_per_kg,
                });
            }
            done.insert(node);
            for r in config.routes.iter().filter(|r| r.kind == RouteKind::Road) {
                let other = if r.a == node {
                    r.b
                } else if r.b == node {
                    r.a
                } else {
                    continue;
                };
                if done.contains(&other) {
                    continue;
                }
                let c = cost + per_kg(node, other, RouteKind::Road)?;
                if best.get(&other).is_none_or(|old| c < old.0) {
                    let mut p = path.clone();
                    p.push(other);
                    best.insert(other, (c, km + u64::from(r.distance_km), p));
                }
            }
        }
    }
    pub fn shipments(&self) -> &BTreeMap<u64, InterRegionShipment> {
        &self.shipments
    }
    /// Quote `amount_grams` of `cargo` departing today. `catalog` is the
    /// source region's M11 catalogue (bundled cargo plus process cargo).
    #[allow(clippy::too_many_arguments)] // Explicit public quote inputs.
    pub fn quote(
        &self,
        config: &PlanetConfig,
        catalog: &Catalog,
        from: RegionNumber,
        to: RegionNumber,
        kind: RouteKind,
        cargo: &str,
        amount_grams: u64,
        departure_day: u64,
    ) -> Result<ShipmentQuote> {
        ensure(
            amount_grams > 0 && amount_grams <= 1_000_000_000_000_000,
            "shipment mass range",
        )?;
        let route = config
            .routes
            .iter()
            .filter(|r| r.kind == kind && r.joins(from, to))
            .min_by_key(|r| r.id)
            .ok_or(PlanetError::NoRoute { from, to, kind })?;
        let kind_definition = config.route_kind(kind)?;
        let definition = catalog.cargo(physical_cargo(cargo))?;
        if let Some(reason) = catalog.incompatibility(definition, kind_definition.m11_mode) {
            return Err(PlanetError::IncompatibleCargo {
                cargo: cargo.into(),
                kind,
                reason,
            });
        }
        let mode = catalog.mode(kind_definition.m11_mode)?;
        let amount = Grams(amount_grams);
        let length_mm = u64::from(route.distance_km) * 1_000_000;
        // M11's choice on a link: the cheapest compatible container, ties by
        // container order. Inter-region roads have no grade surcharge.
        let mut best: Option<(u64, Container, u64)> = None;
        for rule in catalog.compatible_rules(definition, kind_definition.m11_mode) {
            ensure(
                rule.handling_residue(amount, length_mm)?.0 == 0,
                "inter-region freight with handling residue is not supported (W1)",
            )?;
            let load = rule.nominal_load(amount)?.0;
            let cost = u128::from(load)
                .checked_mul(u128::from(route.distance_km))
                .and_then(|n| n.checked_mul(u128::from(mode.cost_microcredits_per_kg_km)))
                .ok_or(PlanetError::Overflow)?
                .div_ceil(1_000_000_000);
            let cost = u64::try_from(cost).map_err(|_| PlanetError::Overflow)?;
            if best.is_none_or(|(c, k, _)| (cost, rule.container) < (c, k)) {
                best = Some((cost, rule.container, load));
            }
        }
        let (cost_silver, container, nominal_load_grams) =
            best.ok_or(PlanetError::Missing("compatible container"))?;
        let used = self
            .shipments
            .values()
            .filter(|s| s.quote.route == route.id && s.quote.departure_day == departure_day)
            .try_fold(0u64, |n, s| n.checked_add(s.quote.nominal_load_grams))
            .ok_or(PlanetError::Overflow)?;
        if u128::from(used) + u128::from(nominal_load_grams)
            > u128::from(mode.capacity_grams_per_day)
        {
            return Err(PlanetError::Capacity);
        }
        let days = u64::from(route.distance_km)
            .div_ceil(u64::from(kind_definition.speed_km_per_day))
            .max(1);
        Ok(ShipmentQuote {
            route: route.id,
            from,
            to,
            kind,
            cargo: cargo.into(),
            container,
            amount_grams,
            nominal_load_grams,
            distance_km: route.distance_km,
            days,
            cost_silver,
            departure_day,
            arrival_day: departure_day
                .checked_add(days)
                .ok_or(PlanetError::Overflow)?,
            haul_silver: 0,
        })
    }
    pub(crate) fn insert(
        &mut self,
        quote: ShipmentQuote,
        source: ShipmentSource,
        lot: Stock,
        metal_lot: Option<chemifacta_core::metallurgy::lot::Lot>,
    ) -> Result<u64> {
        let id = self.next_id.checked_add(1).ok_or(PlanetError::Overflow)?;
        self.next_id = id;
        self.shipments.insert(
            id,
            InterRegionShipment {
                id,
                quote,
                source,
                lot,
                metal_lot,
            },
        );
        Ok(id)
    }
    /// Remove every shipment due on or before `day`, in shipment-id order.
    pub(crate) fn take_arrivals(&mut self, day: u64) -> Vec<InterRegionShipment> {
        let due: Vec<_> = self
            .shipments
            .values()
            .filter(|s| s.quote.arrival_day <= day)
            .map(|s| s.id)
            .collect();
        due.into_iter()
            .filter_map(|id| self.shipments.remove(&id))
            .collect()
    }
    pub(crate) fn validate(&self, config: &PlanetConfig, today: u64) -> Result<()> {
        for (id, s) in &self.shipments {
            let q = &s.quote;
            ensure(
                *id == s.id
                    && *id <= self.next_id
                    && q.departure_day <= today
                    && q.arrival_day > today
                    && q.arrival_day == q.departure_day + q.days
                    && config
                        .routes
                        .iter()
                        .any(|r| r.id == q.route && r.kind == q.kind && r.joins(q.from, q.to))
                    && u128::from(q.amount_grams) == s.micrograms()?.div_ceil(1_000_000)
                    && s.micrograms()? > 0
                    && matches!(
                        (&s.source, &s.metal_lot),
                        (
                            ShipmentSource::DepotLot { .. } | ShipmentSource::WorksItem { .. },
                            Some(_)
                        ) | (
                            ShipmentSource::Warehouse { .. }
                                | ShipmentSource::Byproduct { .. }
                                | ShipmentSource::Depot { .. },
                            None
                        )
                    ),
                "inter-region shipment",
            )?;
        }
        Ok(())
    }
}
