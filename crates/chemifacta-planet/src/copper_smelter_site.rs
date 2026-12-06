//! MET2b-3 (docs/process/MET2b-3.md): the location comparison of blister
//! copper, 「粗銅（乾式）」. For every candidate point of the shown region: the
//! cost of one tonne of blister copper from a dry smelter of the comparison's
//! size (10 t of chalcopyrite ore a day): the ore from a surveyed deposit of
//! the shown region (the mine's day cost and the road freight to the
//! candidate), the iron flux, the silica and the limestone from surveyed
//! deposits at the ratios the works' own slag calculation gives on the
//! analysed compositions (`copper_reference`: a deposit not analysed
//! completely is not used), the coal from a surveyed coal deposit at the
//! printed ratios, and the works' wages, upkeep, capital and power.
//!
//! The SO2 of the roaster and converter gas that reaches the air per tonne is
//! reported with the cost, not priced. Where lead chambers that burn sulfur
//! stand on the cell of the candidate, the gas they can take (their daily
//! sulfur, and only gas of at least the chambers' floor of SO2) is credited at
//! the price of the sulfur the chambers would otherwise buy: the advantage of
//! a nearby acid works is *computed from the gas sent*, never a fixed bonus.
//!
//! MET2b-3.1: the pyrites cinder is the second iron flux of the comparison,
//! offered only where the player's own lead chamber (a pyrite-fired one that
//! keeps its cinder, in any region: the plateau itself has no pyrite) shows
//! what its cinder is: the cinder comes from the
//! chamber's place, with the haul from there to the candidate, and its price
//! is the cheapest surveyed iron ore's price converted by the iron it holds
//! [provisional: the cinder is a by-product with no market] (as the lead blast
//! furnace's, MET3a-2.2). A site whose reachable iron fluxes give no slag in
//! the printed ranges has no estimate, with its reason.
//!
//! Simplifications: the ore comes from the shown region, the fluxes and the coal from any
//! region (by the planet's routes); the silver of the ore is not credited (it is paid for on the
//! blister's sale); the slag, the ash and the furnace gas cost nothing; the
//! converter slag returned to the furnace is not in the reference day (the
//! first day's charge).
use std::collections::BTreeMap;

use chemifacta_core::metallurgy::copper_sulfide::Values as CuValues;
use chemifacta_economy::regional::{
    mine::analysed_ore_lot,
    works::{self, WorksKind, WorksReason, copper_reference},
};
use chemifacta_logistics::NodeId;
use chemifacta_world::{DepositId, Position, Substance};

use crate::{
    RegionNumber, Result, World,
    elec_site::FreightTable,
    iron_site::IronSource,
    iron_site::{elements, invalid, surveyed},
    kiln_site::{collect_kiln_sources, fuel_unit_cost, mine_unit_cost},
};
use chemifacta_core::metallurgy::lot::species_molar_mass_formula;
use chemifacta_economy::regional::works::KilnFuel;

/// The comparison's plant size: chalcopyrite ore a day [暫定].
pub const SMELTER_ORE_GRAMS_PER_DAY: u64 = 10_000_000;
/// The notes printed with the comparison: text keys (the wording is in
/// `docs/process/MET2b-3.md` section 10 until a screen uses them).
pub const SMELTER_NOTE: &str = "location_study.dry_copper.note";
/// Why a site has no estimate (text keys): no ratio of the fluxes within reach
/// of the site brings the slag into the printed ranges, a surveyed ore or flux
/// was not analysed completely, or the charge is outside the model.
pub const SMELTER_REASON_FLUX_OUT_OF_REACH: &str = "location_study.dry_copper.flux_out_of_reach";
pub const SMELTER_REASON_FLUX_NOT_ANALYSED: &str = "location_study.dry_copper.flux_not_analysed";
pub const SMELTER_REASON_OUT_OF_RANGE: &str = "location_study.dry_copper.out_of_range";
/// Why the whole comparison is unestimated (text keys): no surveyed chalcopyrite,
/// no surveyed coal, or no surveyed iron ore, sand or limestone in the shown region.
pub const SMELTER_NO_ORE: &str = "location_study.dry_copper.no_ore";
pub const SMELTER_NO_COAL: &str = "location_study.dry_copper.no_coal";
pub const SMELTER_NO_FLUX: &str = "location_study.dry_copper.no_flux";
/// MET2b-3.1: notes printed with an estimate whose iron flux is the cinder
/// (text keys; the wording is TODO): the cinder's price is the iron ore's by
/// its iron [provisional]; the chamber's cinder is less than the plant would
/// charge.
pub const SMELTER_NOTE_CINDER_PRICE: &str = "location_study.dry_copper.cinder_price_note";
pub const SMELTER_NOTE_CINDER_SUPPLY_SHORT: &str = "location_study.dry_copper.cinder_supply_short";

/// MET2b-3.1: the iron flux of an estimate.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SmelterIronFlux {
    IronOre,
    /// The pyrites cinder of the player's lead chamber `factory` at `position`
    /// of region `region`.
    Cinder {
        region: RegionNumber,
        factory: u64,
        position: Position,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct SmelterSource {
    pub region: RegionNumber,
    pub position: Position,
    pub deposit: DepositId,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SmelterEstimate {
    /// Silver per tonne of blister copper (the acid works' credit taken off).
    pub total_cost_per_t: f64,
    /// `raw:ore`, `transport:ore`, `raw:iron_ore`, `transport:iron_ore`,
    /// `raw:sand`, `transport:sand`, `raw:limestone`, `transport:limestone`,
    /// `raw:coal`, `transport:coal`, `wages`, `upkeep`, `capital`, `power`,
    /// and `credit:acid_works` (negative, only where chambers stand).
    pub costs: BTreeMap<String, f64>,
    /// MET2b-3.1: the roast's air ratio of the reference day.
    pub roast_air_ratio: f64,
    pub ore_kg_per_t: f64,
    pub iron_ore_kg_per_t: f64,
    /// MET2b-3.1: the cinder charged (iron flux `Cinder`), per tonne.
    pub cinder_kg_per_t: f64,
    pub sand_kg_per_t: f64,
    pub limestone_kg_per_t: f64,
    pub coal_kg_per_t: f64,
    pub blister_t_per_day: f64,
    /// SO2 per tonne of blister: all, sent to the chambers, and reaching the
    /// air (not priced).
    pub so2_kg_per_t: f64,
    pub so2_sent_kg_per_t: f64,
    pub so2_air_kg_per_t: f64,
    pub source: SmelterSource,
    /// MET2b-3.1: which iron flux the estimate charges.
    pub iron_flux: SmelterIronFlux,
    /// The cinder the chamber made on its last day, kg (0 for iron ore).
    pub cinder_supply_kg_per_day: f64,
    /// Text keys of the notes of this estimate (`SMELTER_NOTE_CINDER_*`).
    pub notes: Vec<&'static str>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SmelterSite {
    pub site: NodeId,
    pub position: Position,
    pub estimate: Option<SmelterEstimate>,
    /// Why the slag cannot be brought into the printed ranges from what the
    /// site can reach (see `SMELTER_REASON_*`); None for a site without a road
    /// to its inputs.
    pub reason: Option<&'static str>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SmelterComparison {
    /// No surveyed chalcopyrite, iron ore, sand, limestone or coal in the
    /// shown region.
    pub unestimated: bool,
    /// Which input is missing when `unestimated` (the first of ore, coal, flux).
    pub unestimated_reason: Option<&'static str>,
    pub note: &'static str,
    /// Cheapest first, then by site; the sites without an estimate last.
    pub sites: Vec<SmelterSite>,
}

impl World {
    /// MET2b-3: the dry copper location comparison of region `number`.
    pub fn compare_smelter_sites(&self, number: RegionNumber) -> Result<SmelterComparison> {
        let settings = works::WorksSettings::bundled().map_err(invalid)?;
        let values = CuValues::bundled().map_err(invalid)?;
        let shown = self.region(number)?;
        let region = shown.region();
        let economy = self.economy();
        let candidates = shown.industry().site_candidates(region)?;
        // The inputs: the ore of the shown region; the fluxes and the coal of any
        // region (the others' reach the shown region by the planet's routes, as the
        // refinery's coal does).
        let mut ores: Vec<IronSource> = Vec::new();
        let mut irons: Vec<IronSource> = Vec::new();
        for d in region.truth().deposits() {
            if let Some((_, at)) = surveyed(region, d.id, Substance::Chalcopyrite) {
                ores.push(IronSource {
                    region: number,
                    position: at,
                    deposit: Some(d.id),
                });
            }
        }
        for (&n, s) in self.regions() {
            let r = s.region();
            for d in r.truth().deposits() {
                if let Some((_, at)) = surveyed(r, d.id, Substance::Fe2O3) {
                    irons.push(IronSource {
                        region: n,
                        position: at,
                        deposit: Some(d.id),
                    });
                }
            }
        }
        let collected = collect_kiln_sources(self, true, &std::collections::BTreeSet::new())?;
        let kinds = &collected.kinds;
        let sands: Vec<IronSource> = collected.sands.iter().map(|s| s.source.clone()).collect();
        let limes: Vec<IronSource> = collected.limes.iter().map(|s| s.source.clone()).collect();
        let coals: Vec<IronSource> = collected
            .fuels
            .iter()
            .filter(|f| {
                f.source.deposit.is_some()
                    && f.fuel.is_some_and(|k| kinds[k].kind == KilnFuel::Coal)
            })
            .map(|f| f.source.clone())
            .collect();
        let coal_kind = collected
            .fuels
            .iter()
            .find(|f| f.fuel.is_some_and(|k| kinds[k].kind == KilnFuel::Coal))
            .and_then(|f| f.fuel)
            .map(|k| &kinds[k]);
        // MET2b-3.1: the cinder of the player's own lead chambers (the shown
        // region's), only where a surveyed iron ore gives the price it is
        // converted from.
        let mut cinders: Vec<(RegionNumber, chemifacta_economy::regional::CinderSource)> =
            Vec::new();
        if !irons.is_empty() {
            for (&n, s) in self.regions() {
                for c in s.industry().cinder_sources().map_err(invalid)? {
                    cinders.push((n, c));
                }
            }
        }
        let unestimated = ores.is_empty()
            || irons.is_empty()
            || sands.is_empty()
            || limes.is_empty()
            || coals.is_empty();
        let unestimated_reason = if ores.is_empty() {
            Some(SMELTER_NO_ORE)
        } else if coals.is_empty() {
            Some(SMELTER_NO_COAL)
        } else if irons.is_empty() || sands.is_empty() || limes.is_empty() {
            Some(SMELTER_NO_FLUX)
        } else {
            None
        };
        let cinder_src: Vec<IronSource> = cinders
            .iter()
            .map(|(n, c)| IronSource {
                region: *n,
                position: c.position,
                deposit: None,
            })
            .collect();
        let ore_day_kg = SMELTER_ORE_GRAMS_PER_DAY as f64 / 1000.0;
        let day_cost = works::works_day_cost(
            economy,
            WorksKind::CopperSmelterWorks,
            SMELTER_ORE_GRAMS_PER_DAY,
            false,
        )
        .map_err(invalid)?;
        // One freight table over every source: ore, iron, sand, limestone, coal (all go
        // as the bulk solid `coal` does).
        let (n_ore, n_iron, n_sand, n_lime) = (ores.len(), irons.len(), sands.len(), limes.len());
        let all: Vec<(&'static str, IronSource)> = ores
            .iter()
            .chain(&irons)
            .chain(&sands)
            .chain(&limes)
            .chain(&coals)
            .chain(&cinder_src)
            .map(|s| ("coal", s.clone()))
            .collect();
        let i_iron = n_ore;
        let i_sand = i_iron + n_iron;
        let i_lime = i_sand + n_sand;
        let i_coal = i_lime + n_lime;
        let i_cinder = i_coal + coals.len();
        let mut freight = FreightTable::new(
            self,
            number,
            all,
            shown.industry().warehouse_position(region)?,
        )?;
        let mine =
            |src: &IronSource, kg: f64| -> Result<f64> { mine_unit_cost(self, economy, src, kg) };
        let analysed =
            |list: &[IronSource]| -> Result<Vec<Option<chemifacta_core::metallurgy::lot::Lot>>> {
                list.iter()
                    .map(|s| {
                        let r = self.region(s.region)?.region();
                        let deposit = s.deposit.ok_or(crate::PlanetError::Missing("deposit"))?;
                        analysed_ore_lot(r, deposit).map_err(invalid)
                    })
                    .collect()
            };
        let (ore_lot, iron_lot, sand_lot, lime_lot) = (
            analysed(&ores)?,
            analysed(&irons)?,
            analysed(&sands)?,
            analysed(&limes)?,
        );
        // The works' day on every combination of inputs (it does not depend
        // on the site): the reference per kg of ore, or why not.
        #[derive(Clone, Copy)]
        enum IronChoice {
            Ore(usize),
            Cinder(usize),
        }
        struct Combo {
            ore: usize,
            iron: IronChoice,
            sand: usize,
            lime: usize,
            reference: std::result::Result<works::CopperReference, WorksReason>,
        }
        let mut combos = Vec::new();
        if !unestimated {
            for (oi, o) in ore_lot.iter().enumerate() {
                let choices: Vec<(IronChoice, Option<&chemifacta_core::metallurgy::lot::Lot>)> =
                    iron_lot
                        .iter()
                        .enumerate()
                        .map(|(i, l)| (IronChoice::Ore(i), l.as_ref()))
                        .chain(
                            cinders
                                .iter()
                                .enumerate()
                                .map(|(i, c)| (IronChoice::Cinder(i), Some(&c.1.lot))),
                        )
                        .collect();
                for (ii, i) in &choices {
                    for (si, s) in sand_lot.iter().enumerate() {
                        for (li, l) in lime_lot.iter().enumerate() {
                            let reference = match (o, *i, s, l) {
                                (Some(o), Some(i), Some(s), Some(l)) => {
                                    copper_reference(o, i, s, l, settings).map_err(invalid)?
                                }
                                _ => Err(WorksReason::FluxNotAnalysed),
                            };
                            combos.push(Combo {
                                ore: oi,
                                iron: *ii,
                                sand: si,
                                lime: li,
                                reference,
                            });
                        }
                    }
                }
            }
        }
        let e = elements()?;
        let fe_kg = species_molar_mass_formula("Fe", e).map_err(invalid)?;
        let sulfur_per_so2 = species_molar_mass_formula("S", e).map_err(invalid)?
            / species_molar_mass_formula("SO2", e).map_err(invalid)?;
        let sulfur_price =
            chemifacta_economy::bundled_deposit_sulfur_price_per_kg().map_err(invalid)?;
        let floor = values.gas.chamber_so2_min_fraction;
        let mut sites = Vec::with_capacity(candidates.len());
        for (site, position) in candidates.iter() {
            let mut best: Option<SmelterEstimate> = None;
            let mut reason: Option<&'static str> = None;
            if !unestimated {
                let (delivered, _) = freight.at(region, *position)?;
                let chamber_s_day = shown
                    .industry()
                    .acid_works_sulfur_kg_per_day(region, *position)
                    .map_err(invalid)?;
                let (mut out_of_reach, mut not_analysed, mut out_of_range) = (false, false, false);
                for c in &combos {
                    let iron_at_site = match c.iron {
                        IronChoice::Ore(i) => delivered[i_iron + i],
                        IronChoice::Cinder(i) => delivered[i_cinder + i],
                    };
                    let (Some(ore_rate), Some(iron_rate), Some(sand_rate), Some(lime_rate)) = (
                        delivered[c.ore],
                        iron_at_site,
                        delivered[i_sand + c.sand],
                        delivered[i_lime + c.lime],
                    ) else {
                        continue;
                    };
                    let (ore_road, iron_road, sand_road, lime_road) =
                        (ore_rate.0, iron_rate.0, sand_rate.0, lime_rate.0);
                    let r = match &c.reference {
                        Ok(r) => r,
                        Err(WorksReason::FluxOutOfReach) => {
                            out_of_reach = true;
                            continue;
                        }
                        Err(WorksReason::FluxNotAnalysed) => {
                            not_analysed = true;
                            continue;
                        }
                        Err(_) => {
                            out_of_range = true;
                            continue;
                        }
                    };
                    if r.blister_kg <= 0.0 {
                        continue;
                    }
                    // The cheapest delivered coal.
                    let coal_kg_day = ore_day_kg * r.coal_kg;
                    let mut coal_pick: Option<(f64, f64, f64)> = None;
                    for (ki, cs) in coals.iter().enumerate() {
                        let Some(rate) = delivered[i_coal + ki] else {
                            continue;
                        };
                        let kind = coal_kind.ok_or_else(|| invalid("coal kind"))?;
                        let unit = fuel_unit_cost(self, economy, cs, kind, coal_kg_day)?;
                        let total = unit + rate.0;
                        if coal_pick.is_none_or(|p| total < p.0) {
                            coal_pick = Some((total, unit, rate.0));
                        }
                    }
                    let Some((_, coal_unit, coal_road)) = coal_pick else {
                        continue;
                    };
                    let ore_kg_per_t = 1000.0 / r.blister_kg;
                    let blister_t_per_day = r.blister_kg * ore_day_kg / 1000.0;
                    let per_t = |silver_per_day: f64| silver_per_day / blister_t_per_day;
                    let per_ore_t = |kg_per_kg_ore: f64| kg_per_kg_ore * ore_kg_per_t;
                    let (iron_kg, sand_kg, lime_kg, coal_kg) = (
                        per_ore_t(r.iron_flux_kg),
                        per_ore_t(r.silica_kg),
                        per_ore_t(r.limestone_kg),
                        per_ore_t(r.coal_kg),
                    );
                    let at_mine = |src: &IronSource, kg_per_t: f64| -> Result<f64> {
                        if kg_per_t <= 0.0 {
                            return Ok(0.0);
                        }
                        mine(src, kg_per_t * blister_t_per_day)
                    };
                    let mut costs = BTreeMap::new();
                    costs.insert(
                        "raw:ore".to_owned(),
                        ore_kg_per_t * mine(&ores[c.ore], ore_day_kg)?,
                    );
                    costs.insert("transport:ore".to_owned(), ore_kg_per_t * ore_road);
                    let flux_key = match c.iron {
                        IronChoice::Ore(_) => "iron_ore",
                        IronChoice::Cinder(_) => "cinder",
                    };
                    let iron_unit = match c.iron {
                        IronChoice::Ore(i) => at_mine(&irons[i], iron_kg)?,
                        // The cheapest surveyed iron ore's price by the iron
                        // the cinder holds [provisional].
                        IronChoice::Cinder(ci) => {
                            let lot = &cinders[ci].1.lot;
                            let fe_of = |l: &chemifacta_core::metallurgy::lot::Lot| -> Result<f64> {
                                Ok(l.element_mol(e)
                                    .map_err(invalid)?
                                    .get("Fe")
                                    .copied()
                                    .unwrap_or(0.0)
                                    * fe_kg
                                    / l.mass_kg(e).map_err(invalid)?)
                            };
                            let fe_cinder = fe_of(lot)?;
                            let mut cheapest: Option<f64> = None;
                            for (ji, ore_lot) in iron_lot.iter().enumerate() {
                                let Some(ore_lot) = ore_lot else { continue };
                                let fe_ore = fe_of(ore_lot)?;
                                if fe_ore <= 0.0 || fe_cinder <= 0.0 || iron_kg <= 0.0 {
                                    continue;
                                }
                                let ratio = fe_cinder / fe_ore;
                                let price = at_mine(&irons[ji], iron_kg * ratio)? * ratio;
                                cheapest = Some(cheapest.map_or(price, |c: f64| c.min(price)));
                            }
                            cheapest.unwrap_or(0.0)
                        }
                    };
                    costs.insert(format!("raw:{flux_key}"), iron_kg * iron_unit);
                    costs.insert(format!("transport:{flux_key}"), iron_kg * iron_road);
                    costs.insert(
                        "raw:sand".to_owned(),
                        sand_kg * at_mine(&sands[c.sand], sand_kg)?,
                    );
                    costs.insert("transport:sand".to_owned(), sand_kg * sand_road);
                    costs.insert(
                        "raw:limestone".to_owned(),
                        lime_kg * at_mine(&limes[c.lime], lime_kg)?,
                    );
                    costs.insert("transport:limestone".to_owned(), lime_kg * lime_road);
                    costs.insert("raw:coal".to_owned(), coal_kg * coal_unit);
                    costs.insert("transport:coal".to_owned(), coal_kg * coal_road);
                    costs.insert("wages".to_owned(), per_t(day_cost.wages));
                    costs.insert("upkeep".to_owned(), per_t(day_cost.upkeep));
                    costs.insert("capital".to_owned(), per_t(day_cost.capital));
                    costs.insert("power".to_owned(), per_t(day_cost.power));
                    // The gas: what the chambers of the cell take (the roaster's
                    // and the converter's, of at least their floor).
                    let sendable_so2_day = ore_day_kg
                        * ((if r.roaster_so2_fraction >= floor {
                            r.roaster_so2_kg
                        } else {
                            0.0
                        }) + (if r.converter_so2_fraction >= floor {
                            r.converter_so2_kg
                        } else {
                            0.0
                        }));
                    let sent_so2_day =
                        (sendable_so2_day * sulfur_per_so2).min(chamber_s_day) / sulfur_per_so2;
                    if sent_so2_day > 0.0 {
                        costs.insert(
                            "credit:acid_works".to_owned(),
                            -per_t(sent_so2_day * sulfur_per_so2 * sulfur_price),
                        );
                    }
                    let total_cost_per_t = costs.values().sum();
                    let so2_day = ore_day_kg * r.so2_kg;
                    let estimate = SmelterEstimate {
                        total_cost_per_t,
                        costs,
                        roast_air_ratio: r.roast_air_ratio,
                        ore_kg_per_t,
                        iron_ore_kg_per_t: match c.iron {
                            IronChoice::Ore(_) => iron_kg,
                            IronChoice::Cinder(_) => 0.0,
                        },
                        cinder_kg_per_t: match c.iron {
                            IronChoice::Ore(_) => 0.0,
                            IronChoice::Cinder(_) => iron_kg,
                        },
                        sand_kg_per_t: sand_kg,
                        limestone_kg_per_t: lime_kg,
                        coal_kg_per_t: coal_kg,
                        blister_t_per_day,
                        so2_kg_per_t: so2_day / blister_t_per_day,
                        so2_sent_kg_per_t: sent_so2_day / blister_t_per_day,
                        so2_air_kg_per_t: (so2_day - sent_so2_day) / blister_t_per_day,
                        source: SmelterSource {
                            region: number,
                            position: ores[c.ore].position,
                            deposit: ores[c.ore].deposit.ok_or_else(|| invalid("ore deposit"))?,
                        },
                        iron_flux: match c.iron {
                            IronChoice::Ore(_) => SmelterIronFlux::IronOre,
                            IronChoice::Cinder(i) => SmelterIronFlux::Cinder {
                                region: cinders[i].0,
                                factory: cinders[i].1.factory,
                                position: cinders[i].1.position,
                            },
                        },
                        cinder_supply_kg_per_day: match c.iron {
                            IronChoice::Ore(_) => 0.0,
                            IronChoice::Cinder(i) => cinders[i].1.kg_per_day,
                        },
                        notes: match c.iron {
                            IronChoice::Ore(_) => Vec::new(),
                            IronChoice::Cinder(i) => {
                                let mut notes = vec![SMELTER_NOTE_CINDER_PRICE];
                                if cinders[i].1.kg_per_day < ore_day_kg * r.iron_flux_kg {
                                    notes.push(SMELTER_NOTE_CINDER_SUPPLY_SHORT);
                                }
                                notes
                            }
                        },
                    };
                    if best
                        .as_ref()
                        .is_none_or(|b| estimate.total_cost_per_t < b.total_cost_per_t)
                    {
                        best = Some(estimate);
                    }
                }
                if best.is_none() {
                    reason = if out_of_reach {
                        Some(SMELTER_REASON_FLUX_OUT_OF_REACH)
                    } else if not_analysed {
                        Some(SMELTER_REASON_FLUX_NOT_ANALYSED)
                    } else if out_of_range {
                        Some(SMELTER_REASON_OUT_OF_RANGE)
                    } else {
                        None
                    };
                }
            }
            sites.push(SmelterSite {
                site: *site,
                position: *position,
                estimate: best,
                reason,
            });
        }
        sites.sort_by(|a, b| match (&a.estimate, &b.estimate) {
            (Some(x), Some(y)) => x
                .total_cost_per_t
                .total_cmp(&y.total_cost_per_t)
                .then(a.site.cmp(&b.site)),
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => a.site.cmp(&b.site),
        });
        Ok(SmelterComparison {
            unestimated,
            unestimated_reason,
            note: SMELTER_NOTE,
            sites,
        })
    }
}
