//! MET3a-2 (docs/process/MET3a-2.md): the location comparisons of lead,
//! 「鉛（反射炉）」 and 「鉛（溶鉱炉）」. For every candidate point of the shown
//! region: the cost of one tonne of lead bullion from a works of the
//! comparison's size (10 t of galena ore a day): the galena from a surveyed
//! deposit of the shown region (the mine's day cost and the road freight to
//! the candidate); for the blast furnace also the iron ore flux and the
//! limestone from surveyed deposits and the coke from a surveyed, carbonized
//! coal (the cheapest delivered source of each); and the works' wages, upkeep
//! and capital. The sulfur dioxide and the dust that reach the air per tonne
//! are reported with the cost, not priced.
//!
//! Simplifications: ore, fluxes and coal are taken from the shown region
//! only; the ore's grade is the surveyed lead sulfide, so its silver (not
//! known to the player before an assay, and not paid for until MET3b) is not
//! counted; the bullion's mass is its lead. The reverberatory works burns no
//! fuel in the model (its heat is not evaluated, MET3a-1), so its cost has no
//! coal; the source's coal for it (46 % of the ore, OCR) is not in the cost
//! [unresolved]. The slag, the water and the dust cost nothing.
use std::collections::BTreeMap;
use std::sync::OnceLock;

use chemifacta_core::metallurgy::{
    lead::{DUST_RECORD, LeadThermo, So2Equilibrium, reverberatory},
    lead_smelt::{SmeltValues, coke_kg},
    lot::{Component, Lot, species_molar_mass_formula},
    thermo::Species,
};
use chemifacta_economy::regional::works::{self, WorksKind, WorksSettings};
use chemifacta_logistics::NodeId;
use chemifacta_world::{DepositId, Position, Substance};

use crate::iron_site::{elements, grams, invalid, surveyed};
use crate::{PlanetError, RegionNumber, Result, World};

/// The comparison's plant size: galena ore a day [暫定].
pub const LEAD_ORE_GRAMS_PER_DAY: u64 = 10_000_000;
/// The notes printed with the comparisons: text keys; the coordinator's
/// wording is TODO (MET3a-3).
pub const NOTE_REVERBERATORY: &str = "location_study.lead_reverberatory.note";
pub const NOTE_BLAST_FURNACE: &str = "location_study.lead_blast_furnace.note";

/// Which works the comparison is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LeadWorks {
    Reverberatory,
    BlastFurnace,
}

impl LeadWorks {
    fn kind(self) -> WorksKind {
        match self {
            Self::Reverberatory => WorksKind::LeadReverberatoryWorks,
            Self::BlastFurnace => WorksKind::LeadBlastFurnaceWorks,
        }
    }
    fn note(self) -> &'static str {
        match self {
            Self::Reverberatory => NOTE_REVERBERATORY,
            Self::BlastFurnace => NOTE_BLAST_FURNACE,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LeadSource {
    pub region: RegionNumber,
    pub position: Position,
    pub deposit: DepositId,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LeadEstimate {
    /// Silver per tonne of bullion.
    pub total_cost_per_t: f64,
    /// `raw:ore`, `transport:ore`, (blast furnace) `raw:iron_ore`,
    /// `transport:iron_ore`, `raw:limestone`, `transport:limestone`,
    /// `raw:coke`, `transport:coke`, then `wages`, `upkeep`, `capital`, `power`.
    pub costs: BTreeMap<String, f64>,
    pub ore_kg_per_t: f64,
    pub iron_ore_kg_per_t: f64,
    pub limestone_kg_per_t: f64,
    pub coke_kg_per_t: f64,
    pub bullion_t_per_day: f64,
    /// Reaching the air per tonne of bullion (not priced).
    pub so2_kg_per_t: f64,
    pub dust_kg_per_t: f64,
    pub source: LeadSource,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LeadSite {
    pub site: NodeId,
    pub position: Position,
    /// None: no surveyed galena (or flux or coke) reaches it by road.
    pub estimate: Option<LeadEstimate>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LeadComparison {
    pub works: LeadWorks,
    /// No surveyed galena in the shown region (or, for the blast furnace, no
    /// surveyed iron ore, limestone or carbonized coal).
    pub unestimated: bool,
    pub note: &'static str,
    /// Cheapest first, then by site; the sites without an estimate last.
    pub sites: Vec<LeadSite>,
}

fn thermo() -> Result<&'static LeadThermo> {
    static T: OnceLock<std::result::Result<LeadThermo, String>> = OnceLock::new();
    T.get_or_init(|| LeadThermo::builtin().map_err(|e| e.to_string()))
        .as_ref()
        .map_err(|e| PlanetError::Invalid(e.clone()))
}

fn so2_equilibrium() -> Result<&'static So2Equilibrium> {
    static S: OnceLock<std::result::Result<So2Equilibrium, String>> = OnceLock::new();
    S.get_or_init(|| So2Equilibrium::builtin().map_err(|e| e.to_string()))
        .as_ref()
        .map_err(|e| PlanetError::Invalid(e.clone()))
}

/// What the works makes of 1 kg of an ore of the surveyed grade: (lead
/// recovered, SO2, dust) per kg of ore, all kg.
struct Reference {
    lead: f64,
    so2: f64,
    dust: f64,
}

/// The reference day's values at a surveyed galena grade (ppm of the ore):
/// the reverberatory batch is run by the core model on a charge of that
/// grade; the blast furnace's by the operating values.
fn reference(
    works: LeadWorks,
    settings: &WorksSettings,
    values: &SmeltValues,
    grade_ppm: u64,
) -> Result<Reference> {
    let e = elements()?;
    let mass = |formula: &str| species_molar_mass_formula(formula, e).map_err(invalid);
    let (pbs_m, pb_m, s_m, so2_m) = (mass("PbS")?, mass("Pb")?, mass("S")?, mass("SO2")?);
    let g = grade_ppm as f64 / 1e6;
    let lead_in = g * pb_m / pbs_m;
    let sulfur_in = g * s_m / pbs_m;
    Ok(match works {
        LeadWorks::BlastFurnace => Reference {
            lead: lead_in * values.lead_to_bullion,
            so2: sulfur_in * values.sulfur_to_so2 * so2_m / s_m,
            dust: lead_in * values.lead_to_dust_matte + sulfur_in * values.sulfur_to_dust_matte,
        },
        LeadWorks::Reverberatory => {
            let kg = 1000.0;
            let lot = Lot::new(
                works::ORE_GALENA,
                "lead-site-reference",
                vec![
                    Component::Chemical {
                        record: "substance.galena".into(),
                        formula: "PbS".into(),
                        phase: "s".into(),
                        mol: g * kg / pbs_m,
                    },
                    Component::Phase {
                        species: Species::Quartz,
                        mol: (1.0 - g) * kg / mass("SiO2")?,
                    },
                ],
            );
            let r = reverberatory(
                &lot,
                &settings.lead_reverberatory.reverb(),
                thermo()?,
                so2_equilibrium()?,
                e,
            )
            .map_err(invalid)?;
            let s_out = (-r.atmosphere_exchange_mol.get("S").copied().unwrap_or(0.0)).max(0.0);
            Reference {
                lead: lead_in * r.lead_recovery,
                so2: s_out * so2_m / kg,
                dust: r
                    .dust
                    .lot(DUST_RECORD, "lead-site-reference")
                    .mass_kg(e)
                    .map_err(invalid)?
                    / kg,
            }
        }
    })
}

/// A delivered source of one input: the cheapest of the candidates.
struct Delivered {
    /// Silver per kg at the mine (or ovens) at the day's need.
    at_source: f64,
    /// Silver per kg of road to the candidate.
    road: f64,
}

impl World {
    /// MET3a-2: the lead location comparison of region `number` for `works`.
    pub fn compare_lead_sites(
        &self,
        number: RegionNumber,
        works: LeadWorks,
    ) -> Result<LeadComparison> {
        let settings = WorksSettings::bundled().map_err(invalid)?;
        let values = SmeltValues::bundled().map_err(invalid)?;
        let shown = self.region(number)?;
        let region = shown.region();
        let economy = self.economy();
        let candidates = shown.industry().site_candidates(region)?;
        let pick = |substance: Substance| -> Vec<(DepositId, u64, Position)> {
            region
                .truth()
                .deposits()
                .iter()
                .filter_map(|d| surveyed(region, d.id, substance).map(|(ppm, at)| (d.id, ppm, at)))
                .collect()
        };
        let galena = pick(Substance::Galena);
        let blast = works == LeadWorks::BlastFurnace;
        let iron_ores = if blast {
            pick(Substance::Fe2O3)
        } else {
            vec![]
        };
        let limestones = if blast {
            pick(Substance::CaCO3)
        } else {
            vec![]
        };
        // Coke: a coal whose pilot sample has been carbonized anywhere.
        let mut carbonized = std::collections::BTreeSet::new();
        for s in self.regions().values() {
            carbonized.extend(s.industry().carbonized().iter().cloned());
        }
        let mut coals = Vec::new();
        if blast {
            for d in region.truth().deposits() {
                if let Some((_, at)) = surveyed(region, d.id, Substance::C)
                    && let Some((_, dug, charged, sample)) =
                        works::coke_estimate(region, d.id).map_err(invalid)?
                    && carbonized.contains(&format!("coal:{sample}"))
                {
                    coals.push((d.id, dug, charged, at));
                }
            }
        }
        let unestimated = galena.is_empty()
            || (blast && (iron_ores.is_empty() || limestones.is_empty() || coals.is_empty()));
        let ore_day_kg = LEAD_ORE_GRAMS_PER_DAY as f64 / 1000.0;
        let day_cost = works::works_day_cost(economy, works.kind(), LEAD_ORE_GRAMS_PER_DAY, false)
            .map_err(invalid)?;
        let (iron_ratio, lime_ratio) = (
            settings.lead_blast_furnace.iron_ore_kg_per_kg_ore,
            settings.lead_blast_furnace.limestone_kg_per_kg_ore,
        );
        let charge_per_ore = 1.0 + iron_ratio + lime_ratio;
        let coke_per_ore = coke_kg(charge_per_ore, &values);
        let mut road = shown.industry().haul(region)?;
        let positions: Vec<Position> = candidates.iter().map(|c| c.1).collect();
        let rates = |road: &mut chemifacta_economy::regional::haul::Haul,
                     at: Position|
         -> Result<Vec<Option<(f64, f64)>>> {
            Ok(road.rates_from(region, at, &positions)?)
        };
        let mut galena_freight = Vec::new();
        for (_, _, at) in &galena {
            galena_freight.push(rates(&mut road, *at)?);
        }
        let mut iron_freight = Vec::new();
        for (_, _, at) in &iron_ores {
            iron_freight.push(rates(&mut road, *at)?);
        }
        let mut lime_freight = Vec::new();
        for (_, _, at) in &limestones {
            lime_freight.push(rates(&mut road, *at)?);
        }
        let mut coal_freight = Vec::new();
        for (_, _, _, at) in &coals {
            coal_freight.push(rates(&mut road, *at)?);
        }
        let mine = |deposit: DepositId, kg: f64| -> Result<f64> {
            Ok(shown
                .industry()
                .mine_day_cost(region, economy, deposit, grams(kg))
                .map_err(invalid)?
                .total()
                / kg)
        };
        // The cheapest delivered source of a flux at a candidate.
        let cheapest = |sources: &[(DepositId, u64, Position)],
                        freight: &[Vec<Option<(f64, f64)>>],
                        ci: usize,
                        day_kg: f64|
         -> Result<Option<Delivered>> {
            let mut best: Option<Delivered> = None;
            for (si, (deposit, _, _)) in sources.iter().enumerate() {
                let Some((road, _)) = freight[si][ci] else {
                    continue;
                };
                let at_source = mine(*deposit, day_kg)?;
                if best
                    .as_ref()
                    .is_none_or(|b| at_source + road < b.at_source + b.road)
                {
                    best = Some(Delivered { at_source, road });
                }
            }
            Ok(best)
        };
        let mut sites = Vec::with_capacity(candidates.len());
        for (ci, (site, position)) in candidates.iter().enumerate() {
            let mut best: Option<LeadEstimate> = None;
            if !unestimated {
                // The flux and the coke do not depend on the ore deposit.
                let iron = if blast {
                    cheapest(&iron_ores, &iron_freight, ci, ore_day_kg * iron_ratio)?
                } else {
                    None
                };
                let lime = if blast {
                    cheapest(&limestones, &lime_freight, ci, ore_day_kg * lime_ratio)?
                } else {
                    None
                };
                let mut coke: Option<Delivered> = None;
                if blast {
                    let day_kg = ore_day_kg * coke_per_ore;
                    for (si, (deposit, dug, charged, _)) in coals.iter().enumerate() {
                        let Some((road, _)) = coal_freight[si][ci] else {
                            continue;
                        };
                        let at_source = (mine(*deposit, day_kg * dug)? * dug
                            + works::works_day_cost(
                                economy,
                                WorksKind::CokeOvens,
                                grams(day_kg * charged),
                                false,
                            )
                            .map_err(invalid)?
                            .total()
                                / day_kg)
                            .max(0.0);
                        if coke
                            .as_ref()
                            .is_none_or(|b| at_source + road < b.at_source + b.road)
                        {
                            coke = Some(Delivered { at_source, road });
                        }
                    }
                }
                if blast && (iron.is_none() || lime.is_none() || coke.is_none()) {
                    sites.push(LeadSite {
                        site: *site,
                        position: *position,
                        estimate: None,
                    });
                    continue;
                }
                for (di, (deposit, ppm, at)) in galena.iter().enumerate() {
                    let Some((ore_road, _)) = galena_freight[di][ci] else {
                        continue;
                    };
                    let r = reference(works, settings, &values, *ppm)?;
                    if r.lead <= 0.0 {
                        continue;
                    }
                    let ore_kg_per_t = 1000.0 / r.lead;
                    let bullion_t_per_day = r.lead * ore_day_kg / 1000.0;
                    let per_t = |silver_per_day: f64| silver_per_day / bullion_t_per_day;
                    let mut costs = BTreeMap::new();
                    costs.insert(
                        "raw:ore".to_owned(),
                        ore_kg_per_t * mine(*deposit, ore_day_kg)?,
                    );
                    costs.insert("transport:ore".to_owned(), ore_kg_per_t * ore_road);
                    let (mut iron_kg, mut lime_kg, mut coke_kg_per_t) = (0.0, 0.0, 0.0);
                    if let (Some(i), Some(l), Some(c)) = (&iron, &lime, &coke) {
                        iron_kg = ore_kg_per_t * iron_ratio;
                        lime_kg = ore_kg_per_t * lime_ratio;
                        coke_kg_per_t = ore_kg_per_t * coke_per_ore;
                        costs.insert("raw:iron_ore".to_owned(), iron_kg * i.at_source);
                        costs.insert("transport:iron_ore".to_owned(), iron_kg * i.road);
                        costs.insert("raw:limestone".to_owned(), lime_kg * l.at_source);
                        costs.insert("transport:limestone".to_owned(), lime_kg * l.road);
                        costs.insert("raw:coke".to_owned(), coke_kg_per_t * c.at_source);
                        costs.insert("transport:coke".to_owned(), coke_kg_per_t * c.road);
                    }
                    costs.insert("wages".to_owned(), per_t(day_cost.wages));
                    costs.insert("upkeep".to_owned(), per_t(day_cost.upkeep));
                    costs.insert("capital".to_owned(), per_t(day_cost.capital));
                    costs.insert("power".to_owned(), per_t(day_cost.power));
                    let total_cost_per_t = costs.values().sum();
                    let estimate = LeadEstimate {
                        total_cost_per_t,
                        costs,
                        ore_kg_per_t,
                        iron_ore_kg_per_t: iron_kg,
                        limestone_kg_per_t: lime_kg,
                        coke_kg_per_t,
                        bullion_t_per_day,
                        so2_kg_per_t: ore_kg_per_t * r.so2,
                        dust_kg_per_t: ore_kg_per_t * r.dust,
                        source: LeadSource {
                            region: number,
                            position: *at,
                            deposit: *deposit,
                        },
                    };
                    if best
                        .as_ref()
                        .is_none_or(|b| estimate.total_cost_per_t < b.total_cost_per_t)
                    {
                        best = Some(estimate);
                    }
                }
            }
            sites.push(LeadSite {
                site: *site,
                position: *position,
                estimate: best,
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
        Ok(LeadComparison {
            works,
            unestimated,
            note: works.note(),
            sites,
        })
    }
}
