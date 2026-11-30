//! PET1d (docs/design/pet1d-refinery.md decision 5): the location
//! comparisons of 「灯りの油（製油所）」 per tonne of lamp oil and
//! 「乾留の粗油（頁岩）」 per tonne of retort oil.
//!
//! At every candidate point of the shown region:
//! - **Lamp oil**: a refinery of the default size, cutting naphtha, kerosene
//!   and heavy oil, blending no naphtha, pressing no wax and dumping the
//!   sludge, so its own oil fires the still. Its crude is hauled from the
//!   cheapest analysed borehole, of this region or of another (PET1d-2.1:
//!   with the haul to its city, the freight between regions and the days on
//!   the way, which cost nothing); the
//!   kind of oil is read from that analysis (the family of nearest density
//!   with the same sign of wax). The sulfuric acid at the shown city's
//!   ECON2b price (the H2SO4 hauled as a Glover chamber's 75.7 % acid from
//!   the city or a lead chamber), caustic soda at the merchants' reference
//!   price from the city, the crew, upkeep, construction over 10 years and
//!   the lamp oil's freight to the shown city. The crude itself, from the
//!   player's wells, is not priced; the naphtha and heavy oil left over are
//!   not credited [simplification].
//! - **Lamp oil, cracked** (PET1e): the same refinery distilling slowly, with
//!   its cracked gas among its own fuel, for the crudes whose record it has
//!   (the paraffinic crude).
//! - **Retort oil**: a shale retort works of the default size on an oil shale
//!   bed whose outcrop has been assayed (the assay's oil yield). Its heat and
//!   gas are the bench's demonstration shale's [simplification]; the coal for
//!   what the gas lacks from a surveyed deposit. The rock, from the player's
//!   pits, is not priced, and the ammonia liquor not credited; water is free
//!   [simplification].

use std::collections::BTreeMap;

use chemifacta_core::petroleum_refining::{
    Cut, OilOrigin, RockGround, RockSample, data, distill,
    plant::{self, RefineForm},
    retort, stock,
};
use chemifacta_economy::{
    Ware, WareSettings,
    regional::works::{KilnFuel, PetroleumWorksSettings, WorksSettings},
};
use chemifacta_world::{
    BedKind, CrudeAssay, CrudeFamily, Finding, KnownHoleState, PetroleumData, Position,
};

use crate::{
    FertilizerLeg, InterRegionNetwork, IronSource, RegionNumber, Result, World,
    fertilizer_site::{CostAccumulator, DeliveryGraph, TaggedSource, acid_sources},
    kiln_site::{collect_kiln_sources, elements, fuel_unit_cost, invalid},
};

/// Construction spread over 10 years, as the other studies.
const CAPITAL_DAYS: f64 = 3650.0;
/// The acid hauled: a lead chamber with a Glover tower makes about this
/// (PET1c) [provisional].
const WASH_ACID_FRACTION: f64 = 0.757;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PetroleumStudy {
    /// 「灯りの油（製油所）」
    LampOil,
    /// PET1e 「灯りの油（製油所・分解）」
    LampOilCracking,
    /// 「乾留の粗油（頁岩）」
    ShaleOil,
}
impl PetroleumStudy {
    pub fn code(self) -> &'static str {
        match self {
            Self::LampOil => "lamp_oil",
            Self::LampOilCracking => "lamp_oil_cracking",
            Self::ShaleOil => "shale_oil",
        }
    }
}

/// Why a comparison has no estimate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PetroleumUnestimated {
    /// 「灯油の費用は、原油を分析するまで見積もれません。」
    NoCrudeAssay,
    /// 「粗油の費用は、岩を分析するまで見積もれません。」
    NoRockAssay,
    /// 「この地域の原油は、ゆっくり蒸留したときの記録がないため見積もれません。」
    NoCrackingRecord,
    /// No surveyed coal for the retorts.
    NoCoal,
}
impl PetroleumUnestimated {
    pub fn code(self) -> &'static str {
        match self {
            Self::NoCrudeAssay => "no_crude_assay",
            Self::NoRockAssay => "no_rock_assay",
            Self::NoCrackingRecord => "no_cracking_record",
            Self::NoCoal => "no_coal",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PetroleumEstimate {
    /// Silver per tonne of the product.
    pub total_cost_per_t: f64,
    /// `raw:sulfuric_acid`, `raw:caustic_soda`, `fuel:coal`,
    /// `transport:<material>`, `wages`, `upkeep`, `capital`.
    pub costs: BTreeMap<String, f64>,
    /// The compared works' size, g of crude or rock a day.
    pub grams_per_day: u64,
    /// The borehole or bed the estimate takes from, and its region.
    pub source: u32,
    pub source_region: RegionNumber,
    /// The family the lamp oil estimate read its crude as (None for retort
    /// oil).
    pub family: Option<CrudeFamily>,
    /// Days the crude spends between regions (0 from this region). They do
    /// not enter the cost.
    pub transit_days: u64,
    pub legs: Vec<FertilizerLeg>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PetroleumSiteEstimate {
    pub site: u64,
    pub position: Position,
    pub estimate: Option<PetroleumEstimate>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PetroleumComparison {
    pub study: PetroleumStudy,
    /// PET1d-2.1: whether another region's crude was among the sources.
    pub other_regions: bool,
    pub unestimated: Option<PetroleumUnestimated>,
    /// Cheapest first, then by site; sites without an estimate last.
    pub sites: Vec<PetroleumSiteEstimate>,
}

/// The family an analysed crude reads as: the nearest density among those
/// with its sign of wax on cooling.
fn family_of(assay: &CrudeAssay) -> Result<CrudeFamily> {
    let data = PetroleumData::bundled()?;
    [
        CrudeFamily::Paraffinic,
        CrudeFamily::Naphthenic,
        CrudeFamily::SourHeavy,
    ]
    .into_iter()
    .filter(|&f| data.family(f).wax_on_cooling == assay.wax_on_cooling)
    .min_by_key(|&f| {
        data.family(f)
            .density_kg_per_m3
            .abs_diff(assay.density_kg_per_m3.value)
    })
    .ok_or_else(|| invalid("crude family of the analysis"))
}

/// What a kg of crude of a family gives the compared refinery.
#[derive(Debug, Clone, Copy)]
struct PerCrude {
    lamp_kg: f64,
    h2so4_kg: f64,
    naoh_kg: f64,
}

/// What a kg of crude of a family gives the compared refinery, straight or
/// slowly (None: no record of cracking it).
fn per_crude(family: CrudeFamily, slow: bool) -> Result<Option<PerCrude>> {
    let origin = match family {
        CrudeFamily::Paraffinic => OilOrigin::Paraffinic,
        CrudeFamily::Naphthenic => OilOrigin::Naphthenic,
        CrudeFamily::SourHeavy => OilOrigin::SourHeavy,
    };
    let fractions = &PetroleumData::bundled()?.family(family).fractions;
    let charge = stock::crude_lot(origin, 1.0, fractions).map_err(invalid)?;
    if slow && !distill::has_cracking_record(&charge).map_err(invalid)? {
        return Ok(None);
    }
    let form = RefineForm {
        cuts: vec![Cut::Naphtha, Cut::Kerosene, Cut::Heavy],
        naphtha_blend_percent: 0,
        press_wax: false,
        slow,
    };
    let unit = plant::fractions(&charge, &form).map_err(invalid)?;
    let washed = plant::wash_lamp(&unit.lamp, WASH_ACID_FRACTION).map_err(invalid)?;
    Ok(Some(PerCrude {
        lamp_kg: washed.oil.mass_kg(),
        h2so4_kg: plant::wash_h2so4_kg(&unit.lamp).map_err(invalid)?,
        naoh_kg: washed.soda_naoh_kg,
    }))
}

fn sorted(mut sites: Vec<PetroleumSiteEstimate>) -> Vec<PetroleumSiteEstimate> {
    sites.sort_by(|a, b| {
        let cost = |s: &PetroleumSiteEstimate| {
            s.estimate
                .as_ref()
                .map_or(f64::INFINITY, |e| e.total_cost_per_t)
        };
        cost(a).total_cmp(&cost(b)).then(a.site.cmp(&b.site))
    });
    sites
}

/// What an estimate takes from where.
struct Taken {
    region: RegionNumber,
    source: u32,
    family: Option<CrudeFamily>,
    transit_days: u64,
}

fn estimate_of(acc: CostAccumulator, grams_per_day: u64, from: Taken) -> Option<PetroleumEstimate> {
    let total: f64 = acc.costs.values().sum();
    if !total.is_finite() {
        return None;
    }
    Some(PetroleumEstimate {
        total_cost_per_t: total,
        costs: acc.costs,
        grams_per_day,
        source: from.source,
        source_region: from.region,
        family: from.family,
        transit_days: from.transit_days,
        legs: acc.legs,
    })
}

impl World {
    fn unestimated_petroleum(
        study: PetroleumStudy,
        why: PetroleumUnestimated,
        candidates: &[(chemifacta_logistics::NodeId, Position)],
    ) -> PetroleumComparison {
        PetroleumComparison {
            study,
            other_regions: false,
            unestimated: Some(why),
            sites: candidates
                .iter()
                .map(|&(id, position)| PetroleumSiteEstimate {
                    site: u64::from(id.0),
                    position,
                    estimate: None,
                })
                .collect(),
        }
    }

    /// PET1d-2.1: the families of crude the player has analysed from region
    /// `number`'s boreholes, in the order they were first analysed (the
    /// screens number a region's crude by it when it has two or more).
    pub fn analysed_crude_families(&self, number: RegionNumber) -> Result<Vec<CrudeFamily>> {
        let Some(state) = self.regions().get(&number) else {
            return Ok(Vec::new());
        };
        let mut holes = state.region().petroleum_known().holes;
        holes.sort_by_key(|h| h.id);
        let mut families = Vec::new();
        for hole in holes {
            if let KnownHoleState::Reported {
                crude: Some(assay), ..
            } = hole.state
            {
                let family = family_of(&assay)?;
                if !families.contains(&family) {
                    families.push(family);
                }
            }
        }
        Ok(families)
    }

    /// PET1d: the location comparison of lamp oil from a refinery.
    pub fn compare_lamp_oil_sites(&self, number: RegionNumber) -> Result<PetroleumComparison> {
        self.lamp_oil_sites(number, PetroleumStudy::LampOil)
    }

    /// PET1e: the same for a refinery distilling slowly.
    pub fn compare_cracked_lamp_oil_sites(
        &self,
        number: RegionNumber,
    ) -> Result<PetroleumComparison> {
        self.lamp_oil_sites(number, PetroleumStudy::LampOilCracking)
    }

    fn lamp_oil_sites(
        &self,
        number: RegionNumber,
        study: PetroleumStudy,
    ) -> Result<PetroleumComparison> {
        let slow = study == PetroleumStudy::LampOilCracking;
        let shown = self.region(number)?;
        let candidates = shown.industry().site_candidates(shown.region())?;
        // The analysed crudes of every region (PET1d-2.1).
        let mut crudes = Vec::new();
        let mut without_record = false;
        for (&n, state) in self.regions() {
            for hole in state.region().petroleum_known().holes {
                if let KnownHoleState::Reported {
                    crude: Some(assay), ..
                } = hole.state
                {
                    let family = family_of(&assay)?;
                    let transit_days = if n == number {
                        0
                    } else {
                        match InterRegionNetwork::cargo_freight(
                            self.config(),
                            shown.industry().logistics().catalog(),
                            n,
                            number,
                            "crude_oil",
                        ) {
                            Ok(f) => f.days,
                            // No way there: no estimate from it.
                            Err(crate::PlanetError::Unreachable(_)) => continue,
                            Err(e) => return Err(e),
                        }
                    };
                    let from = Taken {
                        region: n,
                        source: hole.id,
                        family: Some(family),
                        transit_days,
                    };
                    match per_crude(family, slow)? {
                        Some(per) => crudes.push((from, hole.position, per)),
                        None => without_record = true,
                    }
                }
            }
        }
        let other_regions = crudes.iter().any(|(c, ..)| c.region != number);
        // What the sites without an estimate lack.
        let why = if without_record {
            PetroleumUnestimated::NoCrackingRecord
        } else {
            PetroleumUnestimated::NoCrudeAssay
        };
        if crudes.is_empty() {
            return Ok(Self::unestimated_petroleum(study, why, &candidates));
        }
        let mut graph = DeliveryGraph::build(self, number)?;
        let city = IronSource {
            region: number,
            position: graph.shown_city,
            deposit: None,
        };
        let mut sources: Vec<(IronSource, &'static str)> = crudes
            .iter()
            .map(|(from, position, _)| {
                (
                    IronSource {
                        region: from.region,
                        position: *position,
                        deposit: None,
                    },
                    "crude_oil",
                )
            })
            .collect();
        let acid_from = sources.len();
        sources.extend(
            acid_sources(self, number, graph.shown_city)
                .into_iter()
                .map(|s| (s, "sulfuric_acid")),
        );
        let soda_at = sources.len();
        sources.push((city.clone(), "caustic_soda"));
        let tagged: Vec<TaggedSource<'_>> = sources
            .iter()
            .map(|(source, cargo)| TaggedSource { source, cargo })
            .collect();
        let (_, delivered, product_rates) = graph.resolve(self, number, &candidates, &tagged)?;

        let size = &PetroleumWorksSettings::bundled()?.refinery;
        let grams = size.default_grams_per_day;
        let crude_kg_a_day = grams as f64 / 1000.0;
        let economy = self.economy();
        let construction = size.construction_silver(grams)?;
        let wages = economy.labor_quote(size.crew(grams))? as f64;
        let upkeep = WorksSettings::bundled()?.upkeep_per_day(construction)? as f64;
        let soda_price = WareSettings::bundled(Ware::Caustic)?.reference_price_per_kg;
        let mut acid_prices = Vec::with_capacity(crudes.len());
        for (_, _, per) in &crudes {
            acid_prices.push(self.quoted_acid_price(number, per.h2so4_kg * crude_kg_a_day)?);
        }

        let mut sites = Vec::with_capacity(candidates.len());
        for (ci, &(id, position)) in candidates.iter().enumerate() {
            let rates = &delivered[ci];
            let acid = (acid_from..soda_at)
                .filter_map(|i| rates[i].map(|r| (i, r)))
                .min_by(|a, b| a.1.0.total_cmp(&b.1.0).then(a.0.cmp(&b.0)));
            // The cheapest of the analysed crudes.
            let estimate = crudes
                .iter()
                .enumerate()
                .filter_map(|(k, (from, _, per))| {
                    let crude_rate = rates[k]?;
                    let (acid_source, acid_rate) = acid?;
                    let soda_rate = rates[soda_at]?;
                    let lamp_t = per.lamp_kg * crude_kg_a_day / 1000.0;
                    let per_t = 1.0 / lamp_t;
                    let mut acc = CostAccumulator::default();
                    acc.add_leg(
                        "crude_oil",
                        crude_kg_a_day,
                        crude_rate,
                        &sources[k].0,
                        per_t,
                        false,
                    );
                    let h2so4 = per.h2so4_kg * crude_kg_a_day;
                    acc.costs
                        .insert("raw:sulfuric_acid".into(), h2so4 * acid_prices[k] * per_t);
                    acc.add_leg(
                        "sulfuric_acid",
                        h2so4 / WASH_ACID_FRACTION,
                        acid_rate,
                        &sources[acid_source].0,
                        per_t,
                        false,
                    );
                    let naoh = per.naoh_kg * crude_kg_a_day;
                    acc.costs
                        .insert("raw:caustic_soda".into(), naoh * soda_price * per_t);
                    acc.add_leg("caustic_soda", naoh, soda_rate, &city, per_t, false);
                    acc.add_leg(
                        "lamp_oil",
                        per.lamp_kg * crude_kg_a_day,
                        product_rates[ci]?,
                        &city,
                        per_t,
                        true,
                    );
                    acc.costs.insert("wages".into(), wages * per_t);
                    acc.costs.insert("upkeep".into(), upkeep * per_t);
                    acc.costs
                        .insert("capital".into(), construction as f64 / CAPITAL_DAYS * per_t);
                    estimate_of(
                        acc,
                        grams,
                        Taken {
                            region: from.region,
                            source: from.source,
                            family: from.family,
                            transit_days: from.transit_days,
                        },
                    )
                })
                .min_by(|a, b| a.total_cost_per_t.total_cmp(&b.total_cost_per_t));
            sites.push(PetroleumSiteEstimate {
                site: u64::from(id.0),
                position,
                estimate,
            });
        }
        let sites = sorted(sites);
        Ok(PetroleumComparison {
            study,
            other_regions,
            unestimated: sites
                .iter()
                .all(|s| s.estimate.is_none())
                .then_some(PetroleumUnestimated::NoCrudeAssay),
            sites,
        })
    }

    /// PET1d: the location comparison of retort oil from oil shale.
    pub fn compare_shale_oil_sites(&self, number: RegionNumber) -> Result<PetroleumComparison> {
        let study = PetroleumStudy::ShaleOil;
        let shown = self.region(number)?;
        let candidates = shown.industry().site_candidates(shown.region())?;
        let known = shown.region().petroleum_known();
        let kg_per_l = data::settings()
            .map_err(invalid)?
            .retort_oil_volume
            .kg_per_l;
        // Assayed oil shale beds: (bed, where it is, kg of oil a kg of rock).
        let mut beds: BTreeMap<u32, (Position, f64)> = BTreeMap::new();
        for note in &known.notes {
            for finding in note.findings.iter().flatten() {
                if let Finding::Outcrop {
                    bed,
                    kind: BedKind::OilShale,
                    assay,
                } = finding
                    && let Some(&(_, _, position)) = known.beds.iter().find(|b| b.0 == *bed)
                {
                    let oil = assay.oil_l_per_t.value as f64 * kg_per_l / 1000.0;
                    beds.insert(*bed, (position, oil));
                }
            }
        }
        beds.retain(|_, (_, oil)| *oil > 0.0);
        if beds.is_empty() {
            return Ok(Self::unestimated_petroleum(
                study,
                PetroleumUnestimated::NoRockAssay,
                &candidates,
            ));
        }
        // The bench's demonstration shale gives the heat and the gas.
        let bench = &data::settings().map_err(invalid)?.bench.shale;
        let sample = RockSample::new(
            RockGround {
                kind: OilOrigin::Shale,
                oil_l_per_t: bench.oil_l_per_t.round() as u32,
                ammonium_sulfate_g_per_t: bench.ammonium_sulfate_g_per_t.round() as u32,
            },
            "location study",
            1.0,
            bench.mineral_fraction,
            &bench.organic,
        )
        .map_err(invalid)?;
        let run = retort::retort(&sample, &stock::water_lot(10.0)).map_err(invalid)?;
        let values = data::settings().map_err(invalid)?.plant;
        let need_j = run.heat.burner_j / values.furnace_efficiency;
        let gas_j: f64 = {
            let mut elements_kg: BTreeMap<String, f64> = BTreeMap::new();
            for part in &run.vent.parts {
                for (e, kg) in &part.elements_kg {
                    *elements_kg.entry(e.clone()).or_default() += kg;
                }
            }
            let mass: f64 = elements_kg.values().sum();
            let lot = chemifacta_core::metallurgy::lot::Lot::new(
                retort::GAS_RECORD,
                "location study",
                vec![chemifacta_core::metallurgy::lot::Component::Matrix {
                    record: retort::GAS_RECORD.into(),
                    mass_kg: mass,
                    mass_fractions: elements_kg
                        .into_iter()
                        .map(|(e, kg)| (e, kg / mass))
                        .collect(),
                }],
            );
            chemifacta_core::kiln::fuel(&lot, elements()?)
                .map_err(invalid)?
                .combustion_j_per_kg
                * mass
        };
        let short_j_per_kg = (need_j - gas_j).max(0.0);
        let collected = collect_kiln_sources(self, false, &Default::default())?;
        let coals: Vec<_> = collected
            .fuels
            .iter()
            .filter(|f| {
                f.fuel
                    .is_some_and(|k| collected.kinds[k].kind == KilnFuel::Coal)
            })
            .collect();
        if short_j_per_kg > 0.0 && coals.is_empty() {
            return Ok(Self::unestimated_petroleum(
                study,
                PetroleumUnestimated::NoCoal,
                &candidates,
            ));
        }
        let size = &PetroleumWorksSettings::bundled()?.shale_retort;
        let grams = size.default_grams_per_day;
        let rock_kg_a_day = grams as f64 / 1000.0;

        let mut graph = DeliveryGraph::build(self, number)?;
        let city = IronSource {
            region: number,
            position: graph.shown_city,
            deposit: None,
        };
        let bed_list: Vec<(u32, Position, f64)> =
            beds.iter().map(|(&b, &(p, oil))| (b, p, oil)).collect();
        let mut sources: Vec<(IronSource, &'static str)> = bed_list
            .iter()
            .map(|&(_, position, _)| {
                (
                    IronSource {
                        region: number,
                        position,
                        deposit: None,
                    },
                    "oil_shale",
                )
            })
            .collect();
        let coal_from = sources.len();
        sources.extend(coals.iter().map(|c| (c.source.clone(), "coal")));
        let tagged: Vec<TaggedSource<'_>> = sources
            .iter()
            .map(|(source, cargo)| TaggedSource { source, cargo })
            .collect();
        let (_, delivered, product_rates) = graph.resolve(self, number, &candidates, &tagged)?;

        let economy = self.economy();
        let construction = size.construction_silver(grams)?;
        let wages = economy.labor_quote(size.crew(grams))? as f64;
        let upkeep = WorksSettings::bundled()?.upkeep_per_day(construction)? as f64;
        // Each deposit's coal: kg a day and its own price a kg.
        let mut coal_unit = Vec::new();
        for c in &coals {
            let kind = &collected.kinds[c.fuel.ok_or_else(|| invalid("coal kind"))?];
            let kg = short_j_per_kg * rock_kg_a_day / kind.heat.combustion_j_per_kg;
            coal_unit.push(if kg > 0.0 {
                Some((kg, fuel_unit_cost(self, economy, &c.source, kind, kg)?))
            } else {
                None
            });
        }

        let mut sites = Vec::with_capacity(candidates.len());
        for (ci, &(id, position)) in candidates.iter().enumerate() {
            let rates = &delivered[ci];
            let coal = (0..coals.len())
                .filter_map(|j| {
                    let (kg, unit) = coal_unit[j]?;
                    let rate = rates[coal_from + j]?;
                    Some((kg * (unit + rate.0), kg, coal_from + j, rate))
                })
                .min_by(|a, b| a.0.total_cmp(&b.0).then(a.2.cmp(&b.2)));
            let estimate = bed_list
                .iter()
                .enumerate()
                .filter_map(|(k, &(bed, _, oil_per_kg))| {
                    let rock_rate = rates[k]?;
                    let oil_kg_a_day = oil_per_kg * rock_kg_a_day;
                    let per_t = 1000.0 / oil_kg_a_day;
                    let mut acc = CostAccumulator::default();
                    acc.add_leg(
                        "oil_shale",
                        rock_kg_a_day,
                        rock_rate,
                        &sources[k].0,
                        per_t,
                        false,
                    );
                    if short_j_per_kg > 0.0 {
                        let (cost, kg, i, rate) = coal?;
                        acc.costs
                            .insert("fuel:coal".into(), (cost - kg * rate.0) * per_t);
                        acc.add_leg("coal", kg, rate, &sources[i].0, per_t, false);
                    }
                    acc.add_leg(
                        "retort_oil",
                        oil_kg_a_day,
                        product_rates[ci]?,
                        &city,
                        per_t,
                        true,
                    );
                    acc.costs.insert("wages".into(), wages * per_t);
                    acc.costs.insert("upkeep".into(), upkeep * per_t);
                    acc.costs
                        .insert("capital".into(), construction as f64 / CAPITAL_DAYS * per_t);
                    estimate_of(
                        acc,
                        grams,
                        Taken {
                            region: number,
                            source: bed,
                            family: None,
                            transit_days: 0,
                        },
                    )
                })
                .min_by(|a, b| a.total_cost_per_t.total_cmp(&b.total_cost_per_t));
            sites.push(PetroleumSiteEstimate {
                site: u64::from(id.0),
                position,
                estimate,
            });
        }
        let sites = sorted(sites);
        Ok(PetroleumComparison {
            study,
            other_regions: false,
            unestimated: sites
                .iter()
                .all(|s| s.estimate.is_none())
                .then_some(PetroleumUnestimated::NoRockAssay),
            sites,
        })
    }
}
