//! POLY1c-2 (docs/design/pet1-petroleum-polymers.md 「POLY1c の方針」,
//! docs/process/POLY1c.md 2.6 and Q6/Q8): the three location comparisons of the
//! resin chain, as the rubber study:
//!
//! - **木材乾留所 (the wood distillery)**, per tonne of methanol: the wood of the
//!   shown region's forest (a hardwood forest gives about four times the
//!   methanol of a softwood one, so the works lies where the hardwood is); the
//!   coal for the heat the wood gas does not give; the crew, upkeep and
//!   construction; the methanol's freight to the shown city. The acetic acid,
//!   charcoal and tar are not credited [simplification].
//! - **合成フェノール工場 (the synthetic phenol works)**, per tonne of phenol: the
//!   benzene of the tar distillery's light oil of the shown region (the tar and
//!   its still are not priced, as the dye study), the merchants' oil of vitriol,
//!   lime, soda ash and caustic soda from the shown city, the coal, the crew,
//!   upkeep and construction, and the phenol's freight to the city.
//! - **カゼイン樹脂工場 (the casein plastic works)**, per tonne of plastic: the skim
//!   milk of the shown region's city at its climate's price and yearly cap, the
//!   merchants' oil of vitriol, the formalin of the player's formalin works
//!   (priced at that works' crew, upkeep and construction only; its methanol is
//!   not priced [simplification]), the coal, the crew, upkeep and construction,
//!   and the plastic's freight to the city.
//!
//! The coal is the surveyed deposit that delivers it cheapest, at a mine's
//! cost. The river water is not priced [simplification, as the other studies].

use std::collections::BTreeMap;

use chemifacta_core::{
    alizarin_works as dye,
    resin::{self, Tables, works as plant},
};
use chemifacta_economy::regional::works::{
    self, KilnFuel, ResinWorksSettings, WorksKind, WorksSettings,
};
use chemifacta_world::{Position, Substance};

use crate::{
    FertilizerLeg, IronSource, RegionNumber, Result, World,
    fertilizer_site::{CostAccumulator, DeliveryGraph, TaggedSource},
    kiln_site::{collect_kiln_sources, elements, fuel_unit_cost, invalid, surveyed},
};

/// Construction spread over 10 years, as the other studies.
const CAPITAL_DAYS: f64 = 3650.0;

/// Why a resin comparison has no estimate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResinUnestimated {
    /// No surveyed coal for the works' heat.
    NoCoal,
    /// The shown region's forest has no woodland.
    NoWood,
    /// No tar distillery (or coke ovens to build one) in the shown region.
    NoTarSource,
    /// No formalin works of the player's in the shown region.
    NoFormalinSource,
    /// The shown city's climate gives no milk.
    NoMilkSupply,
    /// FERM1-2: the shown city's climate gives no grain (or no spirit source).
    NoCropSupply,
    NoSpiritSource,
    /// FERM2-3: no phenol works / no pre-treatment works of the player's in the shown region.
    NoPhenolSource,
    NoSyrupSource,
    /// No road for any point.
    NoRoad,
}

impl ResinUnestimated {
    pub fn code(self) -> &'static str {
        match self {
            Self::NoCoal => "no_coal",
            Self::NoWood => "no_wood",
            Self::NoTarSource => "no_tar_source",
            Self::NoFormalinSource => "no_formalin_source",
            Self::NoMilkSupply => "no_milk_supply",
            Self::NoCropSupply => "no_crop_supply",
            Self::NoSpiritSource => "no_spirit_source",
            Self::NoPhenolSource => "no_phenol_source",
            Self::NoSyrupSource => "no_syrup_source",
            Self::NoRoad => "no_road",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ResinEstimate {
    /// Silver per tonne of the compared product.
    pub total_cost_per_t: f64,
    /// `raw:<material>`, `fuel:coal`, `transport:<material>`, `wages`,
    /// `upkeep`, `capital`.
    pub costs: BTreeMap<String, f64>,
    /// The compared works' size, g of its main feed a day.
    pub grams_per_day: u64,
    /// The product a day at that size, kg.
    pub product_kg_per_day: f64,
    pub legs: Vec<FertilizerLeg>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ResinSiteEstimate {
    pub site: u64,
    pub position: Position,
    pub estimate: Option<ResinEstimate>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ResinComparison {
    pub unestimated: Option<ResinUnestimated>,
    /// Cheapest first, then by site; sites without an estimate last.
    pub sites: Vec<ResinSiteEstimate>,
}

/// One input of a compared day: its candidate sources with each one's price at
/// the source (silver a kg) and the kg it would take there.
pub(crate) struct Input {
    /// The freight cargo and the cost line's name.
    pub(crate) cargo: &'static str,
    pub(crate) material: &'static str,
    /// `fuel:coal`-style key of the price line.
    pub(crate) cost_key: String,
    pub(crate) sources: Vec<(IronSource, f64, f64)>,
}

/// The compared day's whole.
pub(crate) struct Day {
    pub(crate) inputs: Vec<Input>,
    pub(crate) product_cargo: &'static str,
    pub(crate) product_kg: f64,
    pub(crate) grams: u64,
    /// Money that is not freight: crew, upkeep and construction by day, and what
    /// the compared works' inputs priced nothing for.
    pub(crate) wages: f64,
    pub(crate) upkeep: f64,
    pub(crate) capital: f64,
    /// Added price lines, silver a day (the reagents' prices at the city).
    pub(crate) extra_raw: Vec<(String, f64)>,
}

pub(crate) fn size_costs(world: &World, kind: WorksKind, grams: u64) -> Result<(f64, f64, f64)> {
    let plant = ResinWorksSettings::bundled()?
        .plant(kind)
        .ok_or(crate::PlanetError::Missing("resin works"))?;
    let construction = plant.size.construction_silver(grams)?;
    Ok((
        world.economy().labor_quote(plant.size.crew(grams))? as f64,
        WorksSettings::bundled()?.upkeep_per_day(construction)? as f64,
        construction as f64 / CAPITAL_DAYS,
    ))
}

/// The coal sources of the study: each surveyed deposit's coal at a mine's
/// cost, with the kg of it that gives `heat_j`.
pub(crate) fn coal_input(world: &World, heat_j: f64) -> Result<Option<Input>> {
    let collected = collect_kiln_sources(world, false, &Default::default())?;
    let kinds = collected.kinds;
    let mut sources = Vec::new();
    for f in collected.fuels {
        let Some(k) = f.fuel else { continue };
        if kinds[k].kind != KilnFuel::Coal {
            continue;
        }
        let kg = heat_j / kinds[k].heat.combustion_j_per_kg;
        let unit = fuel_unit_cost(world, world.economy(), &f.source, &kinds[k], kg.max(1.0))?;
        sources.push((f.source, unit, kg));
    }
    if sources.is_empty() {
        return Ok(None);
    }
    Ok(Some(Input {
        cargo: "coal",
        material: "coal",
        cost_key: "fuel:coal".into(),
        sources,
    }))
}

impl World {
    /// The city as a source of the merchants' goods.
    pub(crate) fn study_city(&self, number: RegionNumber) -> Result<IronSource> {
        let shown = self.region(number)?;
        Ok(IronSource {
            region: number,
            position: shown.industry().warehouse_position(shown.region())?,
            deposit: None,
        })
    }

    /// Cost every candidate point of the shown region for `day`, cheapest first.
    pub(crate) fn resin_study(
        &self,
        number: RegionNumber,
        day: &Day,
        unestimated: Option<ResinUnestimated>,
    ) -> Result<ResinComparison> {
        let shown = self.region(number)?;
        let candidates = shown.industry().site_candidates(shown.region())?;
        let blank = |why| ResinComparison {
            unestimated: Some(why),
            sites: candidates
                .iter()
                .map(|&(id, position)| ResinSiteEstimate {
                    site: u64::from(id.0),
                    position,
                    estimate: None,
                })
                .collect(),
        };
        if let Some(why) = unestimated {
            return Ok(blank(why));
        }
        let mut graph = DeliveryGraph::build(self, number)?;
        let mut flat: Vec<(&IronSource, &'static str)> = Vec::new();
        let mut first = Vec::with_capacity(day.inputs.len());
        for input in &day.inputs {
            first.push(flat.len());
            for (source, _, _) in &input.sources {
                flat.push((source, input.cargo));
            }
        }
        let tagged: Vec<TaggedSource<'_>> = flat
            .iter()
            .map(|&(source, cargo)| TaggedSource { source, cargo })
            .collect();
        let (_, delivered, product_rates) = graph.resolve(self, number, &candidates, &tagged)?;
        let per_t = 1000.0 / day.product_kg;
        let mut sites = Vec::with_capacity(candidates.len());
        for (ci, &(id, position)) in candidates.iter().enumerate() {
            let rates = &delivered[ci];
            let estimate = (|| {
                let mut acc = CostAccumulator::default();
                for (input, &start) in day.inputs.iter().zip(&first) {
                    // The source that delivers the input cheapest.
                    let best = input
                        .sources
                        .iter()
                        .enumerate()
                        .filter_map(|(j, (_, unit, kg))| {
                            let rate = rates[start + j]?;
                            Some((kg * (unit + rate.0), j, rate))
                        })
                        .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)))?;
                    let (_, j, rate) = best;
                    let (source, unit, kg) = &input.sources[j];
                    acc.costs.insert(input.cost_key.clone(), kg * unit * per_t);
                    acc.add_leg(input.material, *kg, rate, source, per_t, false);
                }
                for (key, silver) in &day.extra_raw {
                    acc.costs.insert(key.clone(), silver * per_t);
                }
                let product_rate = product_rates[ci]?;
                acc.add_leg(
                    day.product_cargo,
                    day.product_kg,
                    product_rate,
                    &self.study_city(number).ok()?,
                    per_t,
                    true,
                );
                acc.costs.insert("wages".into(), day.wages * per_t);
                acc.costs.insert("upkeep".into(), day.upkeep * per_t);
                acc.costs.insert("capital".into(), day.capital * per_t);
                let total: f64 = acc.costs.values().sum();
                total.is_finite().then_some(ResinEstimate {
                    total_cost_per_t: total,
                    costs: acc.costs,
                    grams_per_day: day.grams,
                    product_kg_per_day: day.product_kg,
                    legs: acc.legs,
                })
            })();
            sites.push(ResinSiteEstimate {
                site: u64::from(id.0),
                position,
                estimate,
            });
        }
        sites.sort_by(|a, b| {
            let cost = |s: &ResinSiteEstimate| {
                s.estimate
                    .as_ref()
                    .map_or(f64::INFINITY, |e| e.total_cost_per_t)
            };
            cost(a).total_cmp(&cost(b)).then(a.site.cmp(&b.site))
        });
        let unestimated = sites
            .iter()
            .all(|s| s.estimate.is_none())
            .then_some(ResinUnestimated::NoRoad);
        Ok(ResinComparison { unestimated, sites })
    }

    /// 「木材乾留所」: per tonne of methanol.
    pub fn compare_wood_distillery_sites(&self, number: RegionNumber) -> Result<ResinComparison> {
        let shown = self.region(number)?;
        let region = shown.region();
        let kind = WorksKind::WoodDistillery;
        let settings = ResinWorksSettings::bundled()?;
        let grams = settings.wood_distillery.size.default_grams_per_day;
        let t = Tables::builtin().map_err(invalid)?;
        let e = elements()?;
        // The wood's yields: the region's forest sample.
        let sample = region.forest_wood_sample().map_err(invalid)?;
        let analysis = chemifacta_world::wood_analysis(&sample).map_err(invalid)?;
        let wood_kg = grams as f64 / 1000.0;
        let lot =
            chemifacta_core::metallurgy::lot::Lot::wood(&analysis, wood_kg, e).map_err(invalid)?;
        let batch = match plant::run_wood_distillery(&lot, &t) {
            Ok(b) => b,
            Err(resin::ResinError::Refused(_)) => {
                return self.resin_study(
                    number,
                    &empty_day(kind, grams),
                    Some(ResinUnestimated::NoWood),
                );
            }
            Err(other) => return Err(invalid(other)),
        };
        let methanol_kg =
            plant::lot_chemical_kg(&batch.methanol, resin::METHANOL_RECORD, &t).map_err(invalid)?;
        // The wood of the shown region's forest at a camp's cost a kg.
        let collected = collect_kiln_sources(self, false, &Default::default())?;
        let mut wood_sources = Vec::new();
        for f in &collected.fuels {
            let Some(k) = f.fuel else { continue };
            let kind_k = &collected.kinds[k];
            if kind_k.kind == KilnFuel::Wood && f.source.region == number {
                let unit = fuel_unit_cost(self, self.economy(), &f.source, kind_k, wood_kg)?;
                wood_sources.push((f.source.clone(), unit, wood_kg));
            }
        }
        if wood_sources.is_empty() {
            return self.resin_study(
                number,
                &empty_day(kind, grams),
                Some(ResinUnestimated::NoWood),
            );
        }
        let mut inputs = vec![Input {
            cargo: "wood",
            material: "wood",
            cost_key: "raw:wood".into(),
            sources: wood_sources,
        }];
        if batch.net_fuel_heat_j > 0.0 {
            let Some(coal) = coal_input(self, batch.net_fuel_heat_j)? else {
                return self.resin_study(
                    number,
                    &empty_day(kind, grams),
                    Some(ResinUnestimated::NoCoal),
                );
            };
            inputs.push(coal);
        }
        let (wages, upkeep, capital) = size_costs(self, kind, grams)?;
        let day = Day {
            inputs,
            product_cargo: "methanol",
            product_kg: methanol_kg,
            grams,
            wages,
            upkeep,
            capital,
            extra_raw: Vec::new(),
        };
        self.resin_study(number, &day, None)
    }

    /// The tar the study reads: a held tar of any region, else the coke ovens'
    /// tar of a surveyed pilot coal.
    fn light_oil_per_kg_tar(
        &self,
        number: RegionNumber,
    ) -> Result<Option<chemifacta_core::metallurgy::lot::Lot>> {
        let e = elements()?;
        let mut order: Vec<RegionNumber> = vec![number];
        order.extend(self.regions().keys().copied().filter(|&n| n != number));
        let mut tar = None;
        for &n in &order {
            if let Some(lot) = self.region(n)?.industry().works_store().get(works::TAR)
                && lot.mass_kg(e).map_err(invalid)? > 0.0
            {
                tar = Some(lot.clone());
                break;
            }
        }
        if tar.is_none() {
            'search: for &n in &order {
                let region = self.region(n)?.region();
                for d in region.truth().deposits() {
                    if surveyed(region, d.id, Substance::C).is_none() {
                        continue;
                    }
                    if let Some(lot) = works::coke_tar_estimate(region, d.id)? {
                        tar = Some(lot);
                        break 'search;
                    }
                }
            }
        }
        let Some(tar) = tar else { return Ok(None) };
        let kg = tar.mass_kg(e).map_err(invalid)?;
        let cuts = dye::distill_tar(&tar.scaled(1.0 / kg), e).map_err(invalid)?;
        Ok(Some(cuts.light_oil))
    }

    /// 「合成フェノール工場」: per tonne of phenol.
    pub fn compare_phenol_sites(&self, number: RegionNumber) -> Result<ResinComparison> {
        let shown = self.region(number)?;
        let kind = WorksKind::SyntheticPhenolWorks;
        let settings = ResinWorksSettings::bundled()?;
        let grams = settings.synthetic_phenol_works.size.default_grams_per_day;
        let t = Tables::builtin().map_err(invalid)?;
        let benzene_kg = grams as f64 / 1000.0;
        // The tar distilleries (or coke ovens) of the shown region.
        let mut places = Vec::new();
        let (mut stills, mut ovens) = (Vec::new(), Vec::new());
        for w in shown.industry().works().values() {
            let source = IronSource {
                region: number,
                position: w.position,
                deposit: None,
            };
            match w.kind {
                WorksKind::TarDistillery => stills.push(source),
                WorksKind::CokeOvens => ovens.push(source),
                _ => {}
            }
        }
        places.extend(if stills.is_empty() { ovens } else { stills });
        let Some(per_kg_tar) = self
            .light_oil_per_kg_tar(number)?
            .filter(|_| !places.is_empty())
        else {
            return self.resin_study(
                number,
                &empty_day(kind, grams),
                Some(ResinUnestimated::NoTarSource),
            );
        };
        // The light oil that carries `benzene_kg` of benzene.
        let benzene_share = plant::lot_chemical_kg(&per_kg_tar, resin::BENZENE_RECORD, &t)
            .map_err(invalid)?
            / per_kg_tar.mass_kg(elements()?).map_err(invalid)?;
        if benzene_share <= 0.0 {
            return self.resin_study(
                number,
                &empty_day(kind, grams),
                Some(ResinUnestimated::NoTarSource),
            );
        }
        let oil = per_kg_tar
            .scaled(benzene_kg / benzene_share / per_kg_tar.mass_kg(elements()?).map_err(invalid)?);
        let batch = plant::run_synthetic_phenol_works(&oil, 1.0, 0.0, 0.0, &t).map_err(invalid)?;
        let phenol_kg =
            plant::lot_chemical_kg(&batch.phenol, resin::PHENOL_RECORD, &t).map_err(invalid)?;
        let need = plant::synthetic_phenol_requirements(benzene_kg, &t).map_err(invalid)?;
        let m = |f: &str| t.molar_kg(f).map_err(invalid);
        let merchant = &settings.merchant;
        let city = self.study_city(number)?;
        let mut inputs = vec![Input {
            cargo: "tar_light_oil",
            material: "tar_light_oil",
            // The oil is a by-product of the tar distillery: not priced.
            cost_key: "raw:tar_light_oil".into(),
            sources: places
                .into_iter()
                .map(|s| (s, 0.0, benzene_kg / benzene_share))
                .collect(),
        }];
        let mut extra_raw = Vec::new();
        for (code, label, kg, price) in [
            (
                "sulfuric_acid",
                "raw:sulfuric_acid",
                need.h2so4_total_mol * m("H2SO4")?,
                merchant.sulfuric_acid_silver_per_kg,
            ),
            (
                "slaked_lime",
                "raw:slaked_lime",
                need.cao_lime_mol * m("Ca(OH)2")?,
                merchant.slaked_lime_silver_per_kg,
            ),
            (
                "soda_ash",
                "raw:soda_ash",
                need.soda_ash_mol * m("Na2CO3")?,
                merchant.soda_ash_silver_per_kg,
            ),
            (
                "caustic_soda",
                "raw:caustic_soda",
                need.naoh_mol * m("NaOH")?,
                merchant.caustic_soda_silver_per_kg,
            ),
        ] {
            let cargo = match code {
                "sulfuric_acid" => "sulfuric_acid",
                "slaked_lime" => "slaked_lime",
                "soda_ash" => "soda_ash",
                _ => "caustic_soda",
            };
            inputs.push(Input {
                cargo,
                material: cargo,
                cost_key: label.into(),
                sources: vec![(city.clone(), 0.0, kg)],
            });
            extra_raw.push((label.to_owned(), kg * price));
        }
        if batch.fuel_heat_j > 0.0 {
            let Some(coal) = coal_input(self, batch.fuel_heat_j)? else {
                return self.resin_study(
                    number,
                    &empty_day(kind, grams),
                    Some(ResinUnestimated::NoCoal),
                );
            };
            inputs.push(coal);
        }
        let (wages, upkeep, capital) = size_costs(self, kind, grams)?;
        let day = Day {
            inputs,
            product_cargo: "phenol",
            product_kg: phenol_kg,
            grams,
            wages,
            upkeep,
            capital,
            extra_raw,
        };
        self.resin_study(number, &day, None)
    }

    /// 「カゼイン樹脂工場」: per tonne of casein plastic.
    pub fn compare_casein_sites(&self, number: RegionNumber) -> Result<ResinComparison> {
        let shown = self.region(number)?;
        let kind = WorksKind::CaseinPlasticWorks;
        let settings = ResinWorksSettings::bundled()?;
        let grams = settings.casein_plastic_works.size.default_grams_per_day;
        let t = Tables::builtin().map_err(invalid)?;
        let milk_kg = grams as f64 / 1000.0;
        // The milk of the shown city at its climate.
        let climate = self.milk_profile(number)?.climate_zone;
        let milk_price = match self.economy().milk_supply_view(number, Some(&climate)) {
            Ok(Some(view)) if view.daily_cap_kg > 0.0 => view.price_silver_per_kg,
            _ => {
                return self.resin_study(
                    number,
                    &empty_day(kind, grams),
                    Some(ResinUnestimated::NoMilkSupply),
                );
            }
        };
        // The formalin of the player's formalin works in the shown region.
        let formalin_works: Vec<IronSource> = shown
            .industry()
            .works()
            .values()
            .filter(|w| w.kind == WorksKind::FormalinWorks)
            .map(|w| IronSource {
                region: number,
                position: w.position,
                deposit: None,
            })
            .collect();
        if formalin_works.is_empty() {
            return self.resin_study(
                number,
                &empty_day(kind, grams),
                Some(ResinUnestimated::NoFormalinSource),
            );
        }
        let need = plant::casein_plastic_requirements(milk_kg, &t).map_err(invalid)?;
        let milk = plant::skim_milk_works_lot(milk_kg, "estimate", &t).map_err(invalid)?;
        let formalin =
            plant::formalin_works_lot(need.formalin_kg, "estimate", &t).map_err(invalid)?;
        let acid_water = need.h2so4_kg * (1.0 / settings.merchant.acid_solution_wt_fraction - 1.0);
        let batch =
            plant::run_casein_plastic_works(&milk, need.h2so4_kg, acid_water, &formalin, &t)
                .map_err(invalid)?;
        let plastic_kg = batch.plastic.mass_kg(elements()?).map_err(invalid)?;
        // The formalin at its works' crew, upkeep and construction a kg.
        let fm = &settings.formalin_works.size;
        let fm_kg = fm.default_grams_per_day as f64 / 1000.0;
        let fm_batch = plant::run_formalin_works(
            &plant::methanol_works_lot(fm_kg, "estimate", &t).map_err(invalid)?,
            &t,
        )
        .map_err(invalid)?;
        let fm_out_kg = fm_batch.formalin.mass_kg(elements()?).map_err(invalid)?;
        let (fw, fu, fc) = size_costs(self, WorksKind::FormalinWorks, fm.default_grams_per_day)?;
        let formalin_unit = (fw + fu + fc) / fm_out_kg;
        let city = self.study_city(number)?;
        let merchant = &settings.merchant;
        let mut inputs = vec![
            Input {
                cargo: "skim_milk",
                material: "skim_milk",
                cost_key: "raw:skim_milk".into(),
                sources: vec![(city.clone(), milk_price, milk_kg)],
            },
            Input {
                cargo: "sulfuric_acid",
                material: "sulfuric_acid",
                cost_key: "raw:sulfuric_acid".into(),
                sources: vec![(city, merchant.sulfuric_acid_silver_per_kg, need.h2so4_kg)],
            },
            Input {
                cargo: "formalin",
                material: "formalin",
                cost_key: "raw:formalin".into(),
                sources: formalin_works
                    .into_iter()
                    .map(|s| (s, formalin_unit, need.formalin_kg))
                    .collect(),
            },
        ];
        if batch.fuel_heat_j > 0.0 {
            let Some(coal) = coal_input(self, batch.fuel_heat_j)? else {
                return self.resin_study(
                    number,
                    &empty_day(kind, grams),
                    Some(ResinUnestimated::NoCoal),
                );
            };
            inputs.push(coal);
        }
        let (wages, upkeep, capital) = size_costs(self, kind, grams)?;
        let day = Day {
            inputs,
            product_cargo: "casein_plastic",
            product_kg: plastic_kg,
            grams,
            wages,
            upkeep,
            capital,
            extra_raw: Vec::new(),
        };
        self.resin_study(number, &day, None)
    }
}

pub(crate) fn empty_day(_kind: WorksKind, grams: u64) -> Day {
    Day {
        inputs: Vec::new(),
        product_cargo: "methanol",
        product_kg: 1.0,
        grams,
        wages: 0.0,
        upkeep: 0.0,
        capital: 0.0,
        extra_raw: Vec::new(),
    }
}
