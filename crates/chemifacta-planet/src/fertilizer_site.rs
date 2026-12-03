//! ACID2d-2 (docs/design/acid2-acids-fertilizer.md Decisions 6-8 &
//! ACID2d-2 の追加の決定): location comparison for superphosphate
//! (`過リン酸石灰`) and ammonium sulfate (`硫安`) works.
//!
//! Only analyzed feedstocks enter (Decision 5):
//! - Superphosphate requires analyzed `"phosphate_rock"` and/or `"bone_ash"`;
//!   costs raw rock/ash at standing market prices plus 62.3% H2SO4 at the shown
//!   city's merchant benchmark price (hauled from city or built Lead Chambers).
//! - Ammonium sulfate requires at least one Coke Ovens in the shown region AND
//!   analyzed `"ammonia_liquor"`; models Feldmann still steam stripping (plus
//!   stoichiometric CaO liberation when lime is present or scrubber absent),
//!   H2SO4 saturator crystallization to steady-state mother liquor, and boiler
//!   fuel from coal/charcoal/wood at thermal efficiency.

use std::collections::{BTreeMap, BTreeSet};

use chemifacta_core::{
    fertilizer::{
        Amounts, MATERIAL_RETORT_LIQUOR, MATERIAL_WATER, NH3_AQ_RECORD,
        ammonium_sulfate::{
            AmmoniumSulfateSettings, combine_ammonia_feeds, crystallize_ammonium_sulfate,
        },
        lots,
        superphosphate::{cure_superphosphate, mix_superphosphate},
    },
    metallurgy::{
        carbonization,
        lot::{Component, Lot, species_molar_mass_formula},
    },
};
use chemifacta_economy::{
    FertilizerFeedstock, FertilizerMarketSettings, Ware, WareSettings,
    regional::{
        FactoryProduct,
        haul::Haul,
        works::{
            self, DayCost, KilnFuel, LIQUOR, QUICKLIME, WorksKind, WorksSettings, feedstock_lot,
        },
    },
};
use chemifacta_logistics::NodeId;
use chemifacta_world::Position;

use crate::{
    InterRegionNetwork, IronSource, PlanetError, RegionNumber, Result, World,
    kiln_site::{collect_kiln_sources, elements, fuel_unit_cost, invalid},
};

const SUPERPHOSPHATE_DEFAULT_FEED_G_PER_DAY: u64 = 3_600_000;
const SUPERPHOSPHATE_DEFAULT_CURING_DAYS: u32 = 14;
const AMMONIUM_SULFATE_DEFAULT_LIQUOR_G_PER_DAY: u64 = 5_000_000;
pub(crate) const CHAMBER_ACID_FRACTION: f64 = 0.623;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FertilizerProduct {
    Superphosphate,
    AmmoniumSulfate,
}

impl FertilizerProduct {
    pub fn code(self) -> &'static str {
        match self {
            Self::Superphosphate => "superphosphate",
            Self::AmmoniumSulfate => "ammonium_sulfate",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "superphosphate" => Some(Self::Superphosphate),
            "ammonium_sulfate" => Some(Self::AmmoniumSulfate),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FertilizerUnestimated {
    None,
    NoPhosphateAnalysis,
    NoCokeOvens,
    NoLiquorAnalysis,
}

impl FertilizerUnestimated {
    pub fn code(self) -> &'static str {
        match self {
            Self::None => "",
            Self::NoPhosphateAnalysis => "phosphate",
            Self::NoCokeOvens => "no_coke_ovens",
            Self::NoLiquorAnalysis => "liquor",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FertilizerLeg {
    pub material: &'static str,
    pub kg_per_t: f64,
    pub km: f64,
    pub cost_per_t: f64,
    pub source: IronSource,
    pub outgoing: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FertilizerEstimate {
    pub total_cost_per_t: f64,
    pub costs: BTreeMap<String, f64>,
    pub product: FertilizerProduct,
    pub feedstock: Option<FertilizerFeedstock>,
    pub fuel: Option<KilnFuel>,
    pub fuel_t_per_t: f64,
    pub product_t_per_day: f64,
    pub legs: Vec<FertilizerLeg>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FertilizerSite {
    pub site: NodeId,
    pub position: Position,
    pub estimate: Option<FertilizerEstimate>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FertilizerComparison {
    pub product: FertilizerProduct,
    /// ECON2c: pilot scale feed (or liquor) per day used by the estimate, t/day.
    pub default_feed_t_per_day: f64,
    pub unestimated: bool,
    pub unestimated_reason: FertilizerUnestimated,
    pub sites: Vec<FertilizerSite>,
}

fn default_feed_t_per_day(product: FertilizerProduct) -> f64 {
    match product {
        FertilizerProduct::Superphosphate => SUPERPHOSPHATE_DEFAULT_FEED_G_PER_DAY as f64 / 1e6,
        FertilizerProduct::AmmoniumSulfate => {
            AMMONIUM_SULFATE_DEFAULT_LIQUOR_G_PER_DAY as f64 / 1e6
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct TaggedSource<'a> {
    pub(crate) source: &'a IronSource,
    pub(crate) cargo: &'a str,
}

pub(crate) struct DeliveryGraph {
    pub(crate) roads: BTreeMap<RegionNumber, Haul>,
    pub(crate) shown_city: Position,
}

pub(crate) type DeliveryResolution = (
    Vec<Position>,
    Vec<Vec<Option<(f64, f64)>>>,
    Vec<Option<(f64, f64)>>,
);

impl DeliveryGraph {
    pub(crate) fn build(world: &World, shown_number: RegionNumber) -> Result<Self> {
        let mut roads = BTreeMap::new();
        for (&n, s) in world.regions() {
            roads.insert(n, s.industry().haul(s.region())?);
        }
        let shown_city = roads
            .get(&shown_number)
            .ok_or(PlanetError::Missing("shown region road"))?
            .city;
        Ok(Self { roads, shown_city })
    }

    pub(crate) fn resolve(
        &mut self,
        world: &World,
        shown_number: RegionNumber,
        candidates: &[(NodeId, Position)],
        sources: &[TaggedSource<'_>],
    ) -> Result<DeliveryResolution> {
        let shown = world.region(shown_number)?;
        let catalog = shown.industry().logistics().catalog();
        let mut to_city: Vec<Option<(f64, f64)>> = Vec::with_capacity(sources.len());
        let mut between: BTreeMap<(RegionNumber, String), Option<(f64, f64)>> = BTreeMap::new();
        let mut points: Vec<Position> = Vec::with_capacity(sources.len() + 1);

        for src in sources {
            let n = src.source.region;
            if n == shown_number {
                to_city.push(Some((0.0, 0.0)));
                points.push(src.source.position);
            } else {
                let road = self
                    .roads
                    .get_mut(&n)
                    .ok_or(PlanetError::Missing("region road"))?;
                let region = world.region(n)?.region();
                to_city.push(road.rates_from(region, src.source.position, &[road.city])?[0]);
                points.push(self.shown_city);
                between
                    .entry((n, src.cargo.to_string()))
                    .or_insert_with(|| {
                        if src.cargo == "sulfuric_acid" {
                            InterRegionNetwork::acid_freight(
                                world.config(),
                                catalog,
                                n,
                                shown_number,
                            )
                            .ok()
                            .map(|f| (f.freight_per_kg, f.distance_km as f64))
                        } else {
                            InterRegionNetwork::cargo_freight(
                                world.config(),
                                catalog,
                                n,
                                shown_number,
                                src.cargo,
                            )
                            .ok()
                            .map(|f| (f.freight_per_kg, f.distance_km as f64))
                        }
                    });
            }
        }
        points.push(self.shown_city);

        let shown_road = self
            .roads
            .get_mut(&shown_number)
            .ok_or(PlanetError::Missing("shown region road"))?;
        let mut per_candidate = Vec::with_capacity(candidates.len());
        let mut product_rates = Vec::with_capacity(candidates.len());
        for &(_, at) in candidates {
            let rates = shown_road.rates_from(shown.region(), at, &points)?;
            let mut delivered = Vec::with_capacity(sources.len());
            for (i, src) in sources.iter().enumerate() {
                let Some(here) = rates[i] else {
                    delivered.push(None);
                    continue;
                };
                if src.source.region == shown_number {
                    delivered.push(Some(here));
                    continue;
                }
                let Some((c1, k1)) = to_city[i] else {
                    delivered.push(None);
                    continue;
                };
                let Some((c2, k2)) = between
                    .get(&(src.source.region, src.cargo.to_string()))
                    .copied()
                    .flatten()
                else {
                    delivered.push(None);
                    continue;
                };
                delivered.push(Some((c1 + c2 + here.0, k1 + k2 + here.1)));
            }
            product_rates.push(rates[sources.len()]);
            per_candidate.push(delivered);
        }
        Ok((points, per_candidate, product_rates))
    }
}

pub(crate) fn acid_sources(
    world: &World,
    shown_number: RegionNumber,
    shown_city: Position,
) -> Vec<IronSource> {
    let mut out = vec![IronSource {
        region: shown_number,
        position: shown_city,
        deposit: None,
    }];
    for (&n, s) in world.regions() {
        for f in s.industry().factories().values() {
            if f.product() == FactoryProduct::SulfuricAcid {
                out.push(IronSource {
                    region: n,
                    position: f.position,
                    deposit: None,
                });
            }
        }
    }
    out
}

fn sorted_sites(mut sites: Vec<FertilizerSite>) -> Vec<FertilizerSite> {
    sites.sort_by(|a, b| {
        let ca = a
            .estimate
            .as_ref()
            .map_or(f64::INFINITY, |e| e.total_cost_per_t);
        let cb = b
            .estimate
            .as_ref()
            .map_or(f64::INFINITY, |e| e.total_cost_per_t);
        ca.total_cmp(&cb).then(a.site.cmp(&b.site))
    });
    sites
}

fn fixed_cost_entries(c: &mut BTreeMap<String, f64>, day_cost: DayCost, per_t: f64) {
    c.insert("wages".into(), day_cost.wages * per_t);
    c.insert("upkeep".into(), day_cost.upkeep * per_t);
    c.insert("capital".into(), day_cost.capital * per_t);
}

#[derive(Default)]
pub(crate) struct CostAccumulator {
    pub(crate) costs: BTreeMap<String, f64>,
    pub(crate) legs: Vec<FertilizerLeg>,
}

impl CostAccumulator {
    pub(crate) fn add_leg(
        &mut self,
        material: &'static str,
        kg: f64,
        rate: (f64, f64),
        source: &IronSource,
        per_t: f64,
        outgoing: bool,
    ) {
        let cost = kg * rate.0 * per_t;
        *self
            .costs
            .entry(format!("transport:{material}"))
            .or_insert(0.0) += cost;
        self.legs.push(FertilizerLeg {
            material,
            kg_per_t: kg * per_t,
            km: rate.1,
            cost_per_t: cost,
            source: source.clone(),
            outgoing,
        });
    }
}

fn unestimated_comparison(
    product: FertilizerProduct,
    reason: FertilizerUnestimated,
    candidates: &[(NodeId, Position)],
) -> FertilizerComparison {
    FertilizerComparison {
        product,
        default_feed_t_per_day: default_feed_t_per_day(product),
        unestimated: true,
        unestimated_reason: reason,
        sites: candidates
            .iter()
            .map(|&(id, at)| FertilizerSite {
                site: id,
                position: at,
                estimate: None,
            })
            .collect(),
    }
}

/// Representative daily (`1000 kg`) ammonia liquor feed plus free NH3 moles for
/// region `shown`, honoring held liquor first and falling back to coke-oven model.
fn representative_liquor(
    world: &World,
    number: RegionNumber,
    cfg: &WorksSettings,
) -> Result<(Lot, f64)> {
    let shown = world.region(number)?;
    let e = elements()?;
    let target_kg = AMMONIUM_SULFATE_DEFAULT_LIQUOR_G_PER_DAY as f64 / 1000.0;
    if let Some(held) = shown.industry().works_store().get(LIQUOR) {
        let held_kg = held.mass_kg(e).map_err(invalid)?;
        if held_kg > 1e-6 {
            let amt = Amounts::of(held).map_err(invalid)?;
            let total_nh3 = amt.nh3_aq + amt.nh4_plus;
            if total_nh3 > 1e-9 {
                let scale = target_kg / held_kg;
                let free = shown.industry().liquor_free_nh3_mol().min(total_nh3) * scale;
                return Ok((held.scaled(scale), free));
            }
        }
    }
    // Model coke oven liquor (`usbm-b510-390` @ 900 C): 0.439 kg/t fixed NH3,
    // 36.56 kg/t H2O, plus 90% of 1.920 kg/t volatile NH3 + wash water when scrubber active.
    let pilot = carbonization::pilot().map_err(invalid)?;
    let _entry = pilot
        .entries
        .iter()
        .find(|e| e.sample == "usbm-b510-390")
        .ok_or(PlanetError::Missing("carbonization pilot entry"))?;
    let nh3_m = species_molar_mass_formula("NH3", e).map_err(invalid)?;
    let h2o_m = species_molar_mass_formula("H2O", e).map_err(invalid)?;
    let has_scrubber = shown
        .industry()
        .works()
        .values()
        .any(|w| w.kind == WorksKind::CokeOvens && w.has_scrubber);
    let fixed_nh3_kg_per_t = 0.439;
    let base_water_kg_per_t = 36.56;
    let (free_nh3_kg_per_t, wash_water_kg_per_t) = if has_scrubber {
        (
            1.920 * cfg.coke_scrubber.capture_fraction,
            cfg.coke_scrubber.water_per_kg_coal * 1000.0,
        )
    } else {
        (0.0, 0.0)
    };
    let total_per_t =
        fixed_nh3_kg_per_t + base_water_kg_per_t + free_nh3_kg_per_t + wash_water_kg_per_t;
    let scale = target_kg / total_per_t;
    let total_nh3_mol = ((fixed_nh3_kg_per_t + free_nh3_kg_per_t) * scale) / nh3_m;
    let free_mol = (free_nh3_kg_per_t * scale) / nh3_m;
    let water_mol = ((base_water_kg_per_t + wash_water_kg_per_t) * scale) / h2o_m;
    let lot = Lot::new(
        MATERIAL_RETORT_LIQUOR,
        "location-study-liquor",
        vec![
            Component::Chemical {
                record: MATERIAL_WATER.into(),
                formula: "H2O".into(),
                phase: "l".into(),
                mol: water_mol,
            },
            Component::Chemical {
                record: NH3_AQ_RECORD.into(),
                formula: "NH3".into(),
                phase: "aq".into(),
                mol: total_nh3_mol,
            },
        ],
    );
    Ok((lot, free_mol))
}

struct SteadySaturator {
    as_kg_per_day: f64,
    h2so4_kg_per_day: f64,
    wet_acid_kg_per_day: f64,
    quicklime_cao_kg_per_day: f64,
    still_boiler_heat_j: f64,
}

fn steady_state_saturator(
    world: &World,
    number: RegionNumber,
    cfg: &WorksSettings,
) -> Result<Option<SteadySaturator>> {
    let e = elements()?;
    let shown = world.region(number)?;
    let (liq_lot, free_nh3_mol) = representative_liquor(world, number, cfg)?;
    let liq_amt = Amounts::of(&liq_lot).map_err(invalid)?;
    let total_nh3 = liq_amt.nh3_aq + liq_amt.nh4_plus;
    let fixed_nh3 = (total_nh3 - free_nh3_mol).max(0.0);

    let has_lime = shown.industry().works_store().contains_key(QUICKLIME)
        || shown
            .industry()
            .works()
            .values()
            .any(|w| w.kind == WorksKind::LimeKiln);
    let liberate_fixed = (has_lime || free_nh3_mol <= 1e-9) && fixed_nh3 > 1e-9;
    let cao_m = species_molar_mass_formula("CaO", e).map_err(invalid)?;
    let h2so4_m = species_molar_mass_formula("H2SO4", e).map_err(invalid)?;
    let quicklime_kg = if liberate_fixed {
        0.5 * fixed_nh3 * cao_m
    } else {
        0.0
    };
    let stripped_nh3 = free_nh3_mol + if liberate_fixed { fixed_nh3 } else { 0.0 };
    if stripped_nh3 <= 1e-9 {
        return Ok(None);
    }
    let overhead_water_mol = liq_amt.water * cfg.ammonium_sulfate.still_overhead_water_share;
    let fresh_feed = Lot::new(
        MATERIAL_RETORT_LIQUOR,
        "location-study-still",
        vec![
            Component::Chemical {
                record: MATERIAL_WATER.into(),
                formula: "H2O".into(),
                phase: "l".into(),
                mol: overhead_water_mol,
            },
            Component::Chemical {
                record: NH3_AQ_RECORD.into(),
                formula: "NH3".into(),
                phase: "aq".into(),
                mol: stripped_nh3,
            },
        ],
    );

    // Run short cyclic saturator pass so steady-state mother liquor is seeded.
    let mut mother: Option<Lot> = None;
    let mut last_crystals_kg = 0.0;
    let mut last_h2so4_kg = 0.0;
    for _ in 0..8 {
        let combined = match &mother {
            Some(ml) => combine_ammonia_feeds(&fresh_feed, ml, e).map_err(invalid)?,
            None => fresh_feed.clone(),
        };
        let comb_amt = Amounts::of(&combined).map_err(invalid)?;
        let req_h2so4_mol = 0.5 * (comb_amt.nh3_aq - comb_amt.h_plus).max(0.0);
        let h2so4_kg = req_h2so4_mol * h2so4_m;
        let wet_acid_kg = (h2so4_kg / CHAMBER_ACID_FRACTION).max(1e-6);
        let acid_lot =
            lots::sulfuric_acid(wet_acid_kg, CHAMBER_ACID_FRACTION, "bench", e).map_err(invalid)?;
        let res = crystallize_ammonium_sulfate(
            &combined,
            &acid_lot,
            AmmoniumSulfateSettings {
                evaporate_water_share: cfg.ammonium_sulfate.saturator_evaporate_water_share,
                crystallization_temperature_k: cfg.ammonium_sulfate.saturator_temperature_k,
                contact_ntu: cfg.ammonium_sulfate.saturator_contact_ntu,
            },
            e,
        )
        .map_err(invalid)?;
        mother = Some(res.mother_liquor);
        last_crystals_kg = res.crystallized_kg;
        last_h2so4_kg = h2so4_kg;
    }
    if last_crystals_kg <= 1e-6 {
        return Ok(None);
    }
    let liq_kg = AMMONIUM_SULFATE_DEFAULT_LIQUOR_G_PER_DAY as f64 / 1000.0;
    let still_boiler_heat_j = (cfg.ammonium_sulfate.still_duty_j_per_kg_liquor() * liq_kg)
        / cfg.ammonium_sulfate.boiler_efficiency;
    Ok(Some(SteadySaturator {
        as_kg_per_day: last_crystals_kg,
        h2so4_kg_per_day: last_h2so4_kg,
        wet_acid_kg_per_day: last_h2so4_kg / CHAMBER_ACID_FRACTION,
        quicklime_cao_kg_per_day: quicklime_kg,
        still_boiler_heat_j,
    }))
}

impl World {
    /// ACID2d-2 「過リン酸石灰」 location comparison across `shown` region's candidates.
    pub fn compare_superphosphate_sites(
        &self,
        number: RegionNumber,
        analyzed_feedstocks: &BTreeSet<String>,
    ) -> Result<FertilizerComparison> {
        let shown = self.region(number)?;
        let candidates = shown.industry().site_candidates(shown.region())?;
        let has_rock = analyzed_feedstocks.contains("phosphate_rock");
        let has_bone = analyzed_feedstocks.contains("bone_ash");
        if !has_rock && !has_bone {
            return Ok(unestimated_comparison(
                FertilizerProduct::Superphosphate,
                FertilizerUnestimated::NoPhosphateAnalysis,
                &candidates,
            ));
        }

        let e = elements()?;
        let works_cfg = WorksSettings::bundled()?;
        let fert_cfg = FertilizerMarketSettings::bundled()?;
        let economy = self.economy();
        let day_cost = works::works_day_cost(
            economy,
            WorksKind::SuperphosphateWorks,
            SUPERPHOSPHATE_DEFAULT_FEED_G_PER_DAY,
            false,
        )?;

        let mut graph = DeliveryGraph::build(self, number)?;
        let acids = acid_sources(self, number, graph.shown_city);

        struct FeedOption {
            feed: FertilizerFeedstock,
            material: &'static str,
            raw_price: f64,
            feed_kg: f64,
            h2so4_kg: f64,
            /// ECON2b-1: the city's acid price for this option's day.
            acid_price: f64,
            wet_acid_kg: f64,
            ssp_kg: f64,
            src_start: usize,
            src_end: usize,
        }

        let mut all_sources: Vec<(IronSource, &'static str)> = Vec::new();
        let mut feed_opts = Vec::new();

        for (enabled, feed, material, raw_price) in [
            (
                has_rock,
                FertilizerFeedstock::PhosphateRock,
                "phosphate_rock",
                fert_cfg.feedstock.phosphate_rock_price_per_kg,
            ),
            (
                has_bone,
                FertilizerFeedstock::BoneAsh,
                "bone_ash",
                fert_cfg.feedstock.bone_ash_price_per_kg,
            ),
        ] {
            if !enabled {
                continue;
            }
            let src_start = all_sources.len();
            match feed {
                FertilizerFeedstock::PhosphateRock => {
                    let port_region = if self
                        .regions()
                        .contains_key(&fert_cfg.feedstock.phosphate_rock_port_region)
                    {
                        fert_cfg.feedstock.phosphate_rock_port_region
                    } else {
                        number
                    };
                    let city_pos = graph
                        .roads
                        .get(&port_region)
                        .map_or(graph.shown_city, |r| r.city);
                    all_sources.push((
                        IronSource {
                            region: port_region,
                            position: city_pos,
                            deposit: None,
                        },
                        "coal",
                    ));
                }
                FertilizerFeedstock::BoneAsh => {
                    for (&n, r) in &graph.roads {
                        all_sources.push((
                            IronSource {
                                region: n,
                                position: r.city,
                                deposit: None,
                            },
                            "coal",
                        ));
                    }
                }
            }
            let src_end = all_sources.len();
            if src_end == src_start {
                continue;
            }
            let feed_kg = SUPERPHOSPHATE_DEFAULT_FEED_G_PER_DAY as f64 / 1000.0;
            let h2so4_kg = feed_kg * works_cfg.superphosphate.h2so4_per_kg_feed(feed);
            let wet_acid_kg = h2so4_kg / CHAMBER_ACID_FRACTION;
            let feed_lot = feedstock_lot(feed, feed_kg)?;
            let acid_lot = lots::sulfuric_acid(wet_acid_kg, CHAMBER_ACID_FRACTION, "bench", e)
                .map_err(invalid)?;
            let mixed = mix_superphosphate(&feed_lot, &acid_lot, e).map_err(invalid)?;
            let cured = cure_superphosphate(
                &mixed.product,
                f64::from(SUPERPHOSPHATE_DEFAULT_CURING_DAYS),
                e,
            )
            .map_err(invalid)?;
            let ssp_kg = cured.product.mass_kg(e).map_err(invalid)?;
            feed_opts.push(FeedOption {
                feed,
                material,
                raw_price,
                feed_kg,
                h2so4_kg,
                acid_price: self.quoted_acid_price(number, h2so4_kg)?,
                wet_acid_kg,
                ssp_kg,
                src_start,
                src_end,
            });
        }

        let acid_start = all_sources.len();
        for a in &acids {
            all_sources.push((a.clone(), "sulfuric_acid"));
        }
        let tagged: Vec<TaggedSource<'_>> = all_sources
            .iter()
            .map(|(s, c)| TaggedSource {
                source: s,
                cargo: c,
            })
            .collect();
        let (_pts, delivered, product_rates) = graph.resolve(self, number, &candidates, &tagged)?;
        let city_source = IronSource {
            region: number,
            position: graph.shown_city,
            deposit: None,
        };

        let mut sites = Vec::with_capacity(candidates.len());
        for (ci, &(id, at)) in candidates.iter().enumerate() {
            let deliv = &delivered[ci];
            let acid_pick = (acid_start..all_sources.len())
                .filter_map(|i| deliv[i].map(|r| (i, r)))
                .min_by(|a, b| a.1.0.total_cmp(&b.1.0).then(a.0.cmp(&b.0)));
            let Some((acid_i, acid_rate)) = acid_pick else {
                sites.push(FertilizerSite {
                    site: id,
                    position: at,
                    estimate: None,
                });
                continue;
            };
            let prod_rate = product_rates[ci];

            let mut best: Option<FertilizerEstimate> = None;
            for opt in &feed_opts {
                let Some((feed_i, feed_rate)) = (opt.src_start..opt.src_end)
                    .filter_map(|i| deliv[i].map(|r| (i, r)))
                    .min_by(|a, b| a.1.0.total_cmp(&b.1.0).then(a.0.cmp(&b.0)))
                else {
                    continue;
                };
                if opt.ssp_kg <= 0.0 {
                    continue;
                }
                let per_t = 1000.0 / opt.ssp_kg;
                let mut acc = CostAccumulator::default();
                acc.costs.insert(
                    format!("raw:{}", opt.material),
                    opt.feed_kg * opt.raw_price * per_t,
                );
                acc.add_leg(
                    opt.material,
                    opt.feed_kg,
                    feed_rate,
                    &all_sources[feed_i].0,
                    per_t,
                    false,
                );
                acc.costs.insert(
                    "raw:sulfuric_acid".into(),
                    opt.h2so4_kg * opt.acid_price * per_t,
                );
                acc.add_leg(
                    "sulfuric_acid",
                    opt.wet_acid_kg,
                    acid_rate,
                    &all_sources[acid_i].0,
                    per_t,
                    false,
                );
                if let Some(rate) = prod_rate {
                    acc.add_leg(
                        "superphosphate",
                        opt.ssp_kg,
                        rate,
                        &city_source,
                        per_t,
                        true,
                    );
                }
                fixed_cost_entries(&mut acc.costs, day_cost, per_t);
                let total: f64 = acc.costs.values().sum();
                if total.is_finite() && best.as_ref().is_none_or(|b| total < b.total_cost_per_t) {
                    best = Some(FertilizerEstimate {
                        total_cost_per_t: total,
                        costs: acc.costs,
                        product: FertilizerProduct::Superphosphate,
                        feedstock: Some(opt.feed),
                        fuel: None,
                        fuel_t_per_t: 0.0,
                        product_t_per_day: opt.ssp_kg / 1000.0,
                        legs: acc.legs,
                    });
                }
            }
            sites.push(FertilizerSite {
                site: id,
                position: at,
                estimate: best,
            });
        }

        let sites = sorted_sites(sites);
        let unestimated = sites.iter().all(|s| s.estimate.is_none());
        Ok(FertilizerComparison {
            product: FertilizerProduct::Superphosphate,
            default_feed_t_per_day: default_feed_t_per_day(FertilizerProduct::Superphosphate),
            unestimated,
            unestimated_reason: FertilizerUnestimated::None,
            sites,
        })
    }

    /// ACID2d-2 「硫安」 location comparison across `shown` region's candidates.
    pub fn compare_ammonium_sulfate_sites(
        &self,
        number: RegionNumber,
        analyzed_feedstocks: &BTreeSet<String>,
        carbonized: &BTreeSet<String>,
    ) -> Result<FertilizerComparison> {
        let shown = self.region(number)?;
        let candidates = shown.industry().site_candidates(shown.region())?;
        let oven_sources: Vec<IronSource> = shown
            .industry()
            .works()
            .values()
            .filter(|w| w.kind == WorksKind::CokeOvens)
            .map(|w| IronSource {
                region: number,
                position: w.position,
                deposit: None,
            })
            .collect();
        if oven_sources.is_empty() {
            return Ok(unestimated_comparison(
                FertilizerProduct::AmmoniumSulfate,
                FertilizerUnestimated::NoCokeOvens,
                &candidates,
            ));
        }
        if !analyzed_feedstocks.contains("ammonia_liquor") {
            return Ok(unestimated_comparison(
                FertilizerProduct::AmmoniumSulfate,
                FertilizerUnestimated::NoLiquorAnalysis,
                &candidates,
            ));
        }

        let works_cfg = WorksSettings::bundled()?;
        let Some(sat) = steady_state_saturator(self, number, works_cfg)? else {
            return Ok(unestimated_comparison(
                FertilizerProduct::AmmoniumSulfate,
                FertilizerUnestimated::NoLiquorAnalysis,
                &candidates,
            ));
        };
        let collected = collect_kiln_sources(self, false, carbonized)?;
        if collected.fuels.is_empty() {
            return Ok(unestimated_comparison(
                FertilizerProduct::AmmoniumSulfate,
                FertilizerUnestimated::NoLiquorAnalysis,
                &candidates,
            ));
        }

        let shown_acid_price = self.quoted_acid_price(number, sat.h2so4_kg_per_day)?;
        let lime_price = WareSettings::bundled(Ware::Lime)?.reference_price_per_kg;
        let lime_free_share = self.estimate_quicklime(number)?.free_share;
        let economy = self.economy();
        let day_cost = works::works_day_cost(
            economy,
            WorksKind::AmmoniumSulfateWorks,
            AMMONIUM_SULFATE_DEFAULT_LIQUOR_G_PER_DAY,
            false,
        )?;

        let mut graph = DeliveryGraph::build(self, number)?;
        let acids = acid_sources(self, number, graph.shown_city);
        let lime_sources: Vec<IronSource> = shown
            .industry()
            .works()
            .values()
            .filter(|w| w.kind == WorksKind::LimeKiln)
            .map(|w| IronSource {
                region: number,
                position: w.position,
                deposit: None,
            })
            .chain(std::iter::once(IronSource {
                region: number,
                position: graph.shown_city,
                deposit: None,
            }))
            .collect();

        let mut all_sources: Vec<(IronSource, &'static str)> = Vec::new();
        let liq_start = 0;
        for o in &oven_sources {
            all_sources.push((o.clone(), "coal"));
        }
        let acid_start = all_sources.len();
        for a in &acids {
            all_sources.push((a.clone(), "sulfuric_acid"));
        }
        let lime_start = all_sources.len();
        for l in &lime_sources {
            all_sources.push((l.clone(), "quicklime"));
        }
        let fuel_start = all_sources.len();
        for f in &collected.fuels {
            all_sources.push((f.source.clone(), "coal"));
        }

        let tagged: Vec<TaggedSource<'_>> = all_sources
            .iter()
            .map(|(s, c)| TaggedSource {
                source: s,
                cargo: c,
            })
            .collect();
        let (_pts, delivered, product_rates) = graph.resolve(self, number, &candidates, &tagged)?;
        let city_source = IronSource {
            region: number,
            position: graph.shown_city,
            deposit: None,
        };

        let liq_kg = AMMONIUM_SULFATE_DEFAULT_LIQUOR_G_PER_DAY as f64 / 1000.0;
        let per_t = 1000.0 / sat.as_kg_per_day;
        let fuel_specs: Vec<(f64, f64, &crate::kiln_site::FuelKind, &IronSource)> = collected
            .fuels
            .iter()
            .filter_map(|f| {
                let ki = f.fuel?;
                let kind = &collected.kinds[ki];
                let fuel_kg = sat.still_boiler_heat_j / kind.heat.combustion_j_per_kg;
                if fuel_kg <= 0.0 || !fuel_kg.is_finite() {
                    return None;
                }
                let unit = fuel_unit_cost(self, economy, &f.source, kind, fuel_kg).ok()?;
                Some((fuel_kg, unit, kind, &f.source))
            })
            .collect();

        let mut sites = Vec::with_capacity(candidates.len());
        for (ci, &(id, at)) in candidates.iter().enumerate() {
            let deliv = &delivered[ci];
            let liq_pick = (liq_start..acid_start)
                .filter_map(|i| deliv[i].map(|r| (i, r)))
                .min_by(|a, b| a.1.0.total_cmp(&b.1.0).then(a.0.cmp(&b.0)));
            let acid_pick = (acid_start..lime_start)
                .filter_map(|i| deliv[i].map(|r| (i, r)))
                .min_by(|a, b| a.1.0.total_cmp(&b.1.0).then(a.0.cmp(&b.0)));
            let lime_pick = (lime_start..fuel_start)
                .filter_map(|i| deliv[i].map(|r| (i, r)))
                .min_by(|a, b| a.1.0.total_cmp(&b.1.0).then(a.0.cmp(&b.0)));
            let (Some((liq_i, liq_rate)), Some((acid_i, acid_rate))) = (liq_pick, acid_pick) else {
                sites.push(FertilizerSite {
                    site: id,
                    position: at,
                    estimate: None,
                });
                continue;
            };
            let prod_rate = product_rates[ci];

            let mut best: Option<FertilizerEstimate> = None;
            for (fi, &(fuel_kg, fuel_unit, kind, fuel_src)) in fuel_specs.iter().enumerate() {
                let Some(fuel_rate) = deliv[fuel_start + fi] else {
                    continue;
                };
                let mut acc = CostAccumulator::default();
                acc.add_leg(
                    "ammonia_liquor",
                    liq_kg,
                    liq_rate,
                    &all_sources[liq_i].0,
                    per_t,
                    false,
                );
                acc.costs.insert(
                    "raw:sulfuric_acid".into(),
                    sat.h2so4_kg_per_day * shown_acid_price * per_t,
                );
                acc.add_leg(
                    "sulfuric_acid",
                    sat.wet_acid_kg_per_day,
                    acid_rate,
                    &all_sources[acid_i].0,
                    per_t,
                    false,
                );
                if sat.quicklime_cao_kg_per_day > 0.0
                    && let Some((lime_i, lime_rate)) = lime_pick
                {
                    let quicklime_kg = sat.quicklime_cao_kg_per_day / lime_free_share;
                    acc.costs
                        .insert("raw:quicklime".into(), quicklime_kg * lime_price * per_t);
                    acc.add_leg(
                        "quicklime",
                        quicklime_kg,
                        lime_rate,
                        &all_sources[lime_i].0,
                        per_t,
                        false,
                    );
                }
                acc.costs.insert(
                    format!("fuel:{}", kind.kind.code()),
                    fuel_kg * fuel_unit * per_t,
                );
                let fuel_mat = match kind.kind {
                    KilnFuel::Coal => "coal",
                    KilnFuel::Wood => "wood",
                    KilnFuel::Charcoal => "charcoal",
                };
                acc.add_leg(fuel_mat, fuel_kg, fuel_rate, fuel_src, per_t, false);
                if let Some(rate) = prod_rate {
                    acc.add_leg(
                        "ammonium_sulfate",
                        sat.as_kg_per_day,
                        rate,
                        &city_source,
                        per_t,
                        true,
                    );
                }
                fixed_cost_entries(&mut acc.costs, day_cost, per_t);
                let total: f64 = acc.costs.values().sum();
                if total.is_finite() && best.as_ref().is_none_or(|b| total < b.total_cost_per_t) {
                    best = Some(FertilizerEstimate {
                        total_cost_per_t: total,
                        costs: acc.costs,
                        product: FertilizerProduct::AmmoniumSulfate,
                        feedstock: None,
                        fuel: Some(kind.kind),
                        fuel_t_per_t: fuel_kg * per_t / 1000.0,
                        product_t_per_day: sat.as_kg_per_day / 1000.0,
                        legs: acc.legs,
                    });
                }
            }
            sites.push(FertilizerSite {
                site: id,
                position: at,
                estimate: best,
            });
        }

        let sites = sorted_sites(sites);
        let unestimated = sites.iter().all(|s| s.estimate.is_none());
        Ok(FertilizerComparison {
            product: FertilizerProduct::AmmoniumSulfate,
            default_feed_t_per_day: default_feed_t_per_day(FertilizerProduct::AmmoniumSulfate),
            unestimated,
            unestimated_reason: FertilizerUnestimated::None,
            sites,
        })
    }
}
