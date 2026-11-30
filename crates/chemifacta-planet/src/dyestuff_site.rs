//! ORG1f-2 (docs/design/org1-organic.md 「ORG1f の方針」「ORG1f の質問への
//! 答えと文言」, docs/process/ORG1f.md 2.7): the location comparison of the
//! synthetic alizarin works (「染料（合成アリザリン）」), per kg of alizarin
//! (the dye).
//!
//! At every candidate point of the shown region: an alizarin works of the
//! default size, its recipe `chemifacta_core::alizarin_works` as the works'
//! day's. The cost of a kg counts
//! - the crude anthracene, at a day of the tar distillery that makes it (the
//!   player's, else one of the default size at their coke ovens): its crew,
//!   upkeep, construction over 10 years, and any coal its stills need beyond
//!   its own heavy oil and pitch (at the cheapest coal's mining cost); the
//!   tar, the ovens' by-product, is not priced and the other cuts not
//!   credited [simplification]; and the crude's haul from the distillery;
//! - the sulfuric acid at the shown city's ECON2b price, hauled as a Glover
//!   chamber's 75.7 % acid from the city or a lead chamber (as the petroleum
//!   comparison);
//! - caustic soda at the merchants' reference price from the city or an
//!   electrolysis works [simplification: a works without it causticizes];
//! - the neutralising soda ash by its Na2CO3, from the city or a soda
//!   factory (BUG2);
//! - limestone by its CaCO3, of a surveyed deposit at its mining cost;
//! - potassium bichromate, fuming acid and potassium chlorate from the city's
//!   merchants at their [provisional] prices;
//! - the coal the vats need beyond the cake's residue, the works' crew,
//!   upkeep and construction, and the paste's haul to the city.
//!
//! The crude's yield is read from the tar the player holds, else from the tar
//! the coke ovens make of a surveyed coal that is a pilot coal
//! [simplification]. Only what the player knows enters. A point lacking a
//! road for an input, or whose river cannot give a day's water, is left
//! unestimated; water is free.

use std::collections::BTreeMap;

use chemifacta_core::alizarin_works as dye;
use chemifacta_economy::{
    EconomyConfig, Ware, WareSettings,
    regional::{
        FactoryProduct,
        works::{self, DyestuffWorksSettings, KilnFuel, TarReference, WorksKind},
    },
};
use chemifacta_world::{Position, Substance};

use crate::{
    IronSource, PlanetError, RegionNumber, Result, World,
    elec_site::FreightTable,
    fertilizer_site::acid_sources,
    kiln_site::{FuelKind, collect_kiln_sources, elements, invalid, mine_unit_cost, surveyed},
};

/// Construction spread over 10 years, as the other studies.
const CAPITAL_DAYS: f64 = 3650.0;
/// The acid hauled: a lead chamber with a Glover tower makes about this
/// (PET1c) [provisional], as the petroleum comparison.
const ACID_HAUL_FRACTION: f64 = 0.757;

#[derive(Debug, Clone, PartialEq)]
pub struct DyestuffLeg {
    pub material: &'static str,
    pub kg_per_kg: f64,
    pub km: f64,
    pub cost_per_kg: f64,
    pub source: IronSource,
    pub outgoing: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DyestuffEstimate {
    /// Silver per kg of alizarin.
    pub total_cost_per_kg: f64,
    /// `raw:<material>`, `fuel:coal`, `transport:<material>`, `wages`,
    /// `upkeep`, `capital`.
    pub costs: BTreeMap<String, f64>,
    /// The compared works' size, g of alizarin a day.
    pub grams_per_day: u64,
    /// The region of the distillery the crude comes from.
    pub crude_region: RegionNumber,
    /// River water drawn, t a day.
    pub water_t_per_day: f64,
    pub legs: Vec<DyestuffLeg>,
}

/// What a point lacks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DyestuffShortage {
    /// 「この地点では、1 日に要る川の水（%s t）が足りません。」
    RiverWater { need_t_per_day: f64 },
    /// 「この地点には、原料を運ぶ道がありません。」: an input (or a source of
    /// one) or the paste has no way.
    Road,
    /// 「この地点には、工場を建てられません。」: a point on water.
    NoPlace,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DyestuffSite {
    pub site: u64,
    pub position: Position,
    pub estimate: Option<DyestuffEstimate>,
    pub shortage: Option<DyestuffShortage>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DyestuffComparison {
    /// No point has an estimate.
    pub unestimated: bool,
    /// 「アリザリンの費用は、タールの出どころ（コークス炉）がないため
    /// 見積もれません。」
    pub no_tar_source: bool,
    /// Cheapest first, then by site; sites without an estimate last.
    pub sites: Vec<DyestuffSite>,
}

/// A day of the compared works, kg (the coal's heat J).
#[derive(Debug, Clone, Copy)]
struct Day {
    alizarin_kg: f64,
    cake_kg: f64,
    coal_j: f64,
    h2so4_kg: f64,
    naoh_kg: f64,
    na2co3_kg: f64,
    chalk_kg: f64,
    dichromate_kg: f64,
    oleum_kg: f64,
    chlorate_kg: f64,
    water_kg: f64,
    paste_kg: f64,
}

fn day(grams: u64, tar: &TarReference) -> Result<Day> {
    let e = elements()?;
    let m = |formula: &str| dye::molar_mass(formula, e).map_err(invalid);
    let unit = dye::requirements(e).map_err(invalid)?;
    let recipe = &dye::settings().map_err(invalid)?.alizarin_works;
    let alizarin_kg = grams as f64 / 1000.0;
    let anthracene_mol = alizarin_kg / m("C14H8O4")? / unit.alizarin_mol;
    let need = unit.times(anthracene_mol);
    let cake_kg = anthracene_mol / tar.anthracene_mol_per_crude_kg;
    let process_j = recipe.process_heat_j_per_alizarin_kg * alizarin_kg;
    Ok(Day {
        alizarin_kg,
        cake_kg,
        coal_j: (process_j / recipe.furnace_efficiency - tar.rest_j_per_crude_kg * cake_kg)
            .max(0.0),
        h2so4_kg: (need.oxidation_h2so4_mol + need.precipitation_h2so4_mol) * m("H2SO4")?,
        naoh_kg: need.naoh_mol * m("NaOH")?,
        na2co3_kg: need.soda_mol * m("Na2CO3")?,
        chalk_kg: need.chalk_mol * m("CaCO3")?,
        dichromate_kg: need.dichromate_mol * m("K2Cr2O7")?,
        oleum_kg: need.oleum_so3_mol * m("SO3")? + need.oleum_h2so4_mol * m("H2SO4")?,
        chlorate_kg: need.chlorate_mol * m("KClO3")?,
        water_kg: need.water_kg,
        paste_kg: alizarin_kg / recipe.paste_alizarin_fraction,
    })
}

/// Where a crude comes from and what a kg of it costs at its distillery.
struct Crude {
    source: IronSource,
    silver_per_kg: f64,
}

struct Study<'a> {
    grams: u64,
    day: Day,
    crudes: Vec<Crude>,
    coals: Vec<(IronSource, &'a FuelKind)>,
    /// By soda source: its Na2CO3 share.
    soda_shares: Vec<f64>,
    /// By limestone source: its CaCO3 share and silver per kg of stone.
    stones: Vec<(f64, f64)>,
    /// The first of each material's sources in the freight table (the crudes
    /// are first).
    first_acid: usize,
    first_caustic: usize,
    first_soda: usize,
    first_stone: usize,
    first_coal: usize,
    merchant: usize,
    acid_price: f64,
    caustic_price: f64,
    soda_price: f64,
    construction: u64,
    wages: f64,
    upkeep: f64,
    city: IronSource,
}

enum Attempt {
    Costed(Box<DyestuffEstimate>),
    Short(DyestuffShortage),
}

impl World {
    /// The tar whose distillation the comparison reads: the player's tar
    /// (the shown region's first), else the coke ovens' tar of a surveyed
    /// pilot coal.
    fn reference_tar(&self, number: RegionNumber) -> Result<Option<TarReference>> {
        let mut order: Vec<RegionNumber> = vec![number];
        order.extend(self.regions().keys().copied().filter(|&n| n != number));
        for &n in &order {
            if let Some(tar) = self.region(n)?.industry().works_store().get(works::TAR)
                && tar.mass_kg(elements()?).map_err(invalid)? > 0.0
            {
                return Ok(Some(works::tar_reference(tar)?));
            }
        }
        for &n in &order {
            let region = self.region(n)?.region();
            for d in region.truth().deposits() {
                if surveyed(region, d.id, Substance::C).is_none() {
                    continue;
                }
                if let Some(tar) = works::coke_tar_estimate(region, d.id)? {
                    return Ok(Some(works::tar_reference(&tar)?));
                }
            }
        }
        Ok(None)
    }

    /// ORG1f-2: the alizarin location comparison of region `number`.
    pub fn compare_alizarin_sites(&self, number: RegionNumber) -> Result<DyestuffComparison> {
        let shown = self.region(number)?;
        let region = shown.region();
        let env = shown.industry().environment();
        let grid = env.world_grid().ok_or(PlanetError::Missing("water grid"))?;
        let candidates = shown.industry().site_candidates(region)?;
        let settings = DyestuffWorksSettings::bundled()?;
        let works_settings = works::WorksSettings::bundled()?;
        let economy = self.economy();
        let unestimated = |no_tar_source: bool| DyestuffComparison {
            unestimated: true,
            no_tar_source,
            sites: candidates
                .iter()
                .map(|&(id, position)| DyestuffSite {
                    site: u64::from(id.0),
                    position,
                    estimate: None,
                    shortage: None,
                })
                .collect(),
        };

        // The crude: from the player's tar distilleries, else from ones of the
        // default size at their coke ovens.
        let (mut distilleries, mut ovens) = (Vec::new(), Vec::new());
        for (&n, s) in self.regions() {
            for w in s.industry().works().values() {
                let source = IronSource {
                    region: n,
                    position: w.position,
                    deposit: None,
                };
                match w.kind {
                    WorksKind::TarDistillery => distilleries.push((source, w.grams_per_day)),
                    WorksKind::CokeOvens => {
                        ovens.push((source, settings.tar_distillery.default_grams_per_day))
                    }
                    _ => {}
                }
            }
        }
        let places = if distilleries.is_empty() {
            ovens
        } else {
            distilleries
        };
        let reference = self.reference_tar(number)?;
        let Some(tar) = reference.filter(|_| !places.is_empty()) else {
            return Ok(unestimated(true));
        };

        let collected = collect_kiln_sources(self, true, &Default::default())?;
        let kinds = collected.kinds;
        let coals: Vec<(IronSource, &FuelKind)> = collected
            .fuels
            .into_iter()
            .filter_map(|f| {
                let k = &kinds[f.fuel?];
                (k.kind == KilnFuel::Coal).then_some((f.source, k))
            })
            .collect();

        let mut crudes = Vec::new();
        for (source, grams) in places {
            let size = &settings.tar_distillery;
            let construction = size.construction_silver(grams)?;
            let tar_kg = grams as f64 / 1000.0;
            let mut day_silver = economy.labor_quote(size.crew(grams))? as f64
                + works_settings.upkeep_per_day(construction)? as f64
                + construction as f64 / CAPITAL_DAYS;
            let coal_j = tar.still_coal_j * tar_kg;
            if coal_j > 0.0 {
                let mut cheapest: Option<f64> = None;
                for (coal, kind) in &coals {
                    let kg = coal_j / kind.heat.combustion_j_per_kg;
                    let silver = kg * mine_unit_cost(self, economy, coal, kg)?;
                    cheapest = Some(cheapest.map_or(silver, |c| c.min(silver)));
                }
                // No coal known for the stills: this distillery cannot run.
                let Some(silver) = cheapest else {
                    continue;
                };
                day_silver += silver;
            }
            crudes.push(Crude {
                source,
                silver_per_kg: day_silver / (tar.crude_kg * tar_kg),
            });
        }
        if crudes.is_empty() {
            return Ok(unestimated(true));
        }

        let grams = settings.alizarin_works.default_grams_per_day;
        let day = day(grams, &tar)?;
        let city_position = shown.industry().warehouse_position(region)?;
        let city = IronSource {
            region: number,
            position: city_position,
            deposit: None,
        };
        let mut all: Vec<(&'static str, IronSource)> = crudes
            .iter()
            .map(|c| ("crude_anthracene", c.source.clone()))
            .collect();
        let first_acid = all.len();
        all.extend(
            acid_sources(self, number, city_position)
                .into_iter()
                .map(|s| ("sulfuric_acid", s)),
        );
        let first_caustic = all.len();
        all.push(("caustic_soda", city.clone()));
        for (&n, s) in self.regions() {
            for w in s.industry().works().values() {
                if w.kind == WorksKind::ChlorAlkaliWorks {
                    all.push((
                        "caustic_soda",
                        IronSource {
                            region: n,
                            position: w.position,
                            deposit: None,
                        },
                    ));
                }
            }
        }
        let first_soda = all.len();
        all.push(("soda_ash", city.clone()));
        let mut soda_shares = vec![1.0];
        for (&n, s) in self.regions() {
            for (&id, f) in s.industry().factories() {
                if f.product() == FactoryProduct::SodaAsh {
                    all.push((
                        "soda_ash",
                        IronSource {
                            region: n,
                            position: f.position,
                            deposit: None,
                        },
                    ));
                    soda_shares.push(self.estimate_soda_share(n, id)?);
                }
            }
        }
        let first_stone = all.len();
        let mut stones = Vec::new();
        for lime in &collected.limes {
            let share = lime.grade_ppm as f64 / 1e6;
            let kg = day.chalk_kg / share;
            let price = mine_unit_cost(self, economy, &lime.source, kg)?;
            stones.push((share, price));
            all.push(("limestone", lime.source.clone()));
        }
        let first_coal = all.len();
        all.extend(coals.iter().map(|c| ("coal", c.0.clone())));
        let merchant = all.len();
        all.push(("merchant_chemicals", city.clone()));

        let size = &settings.alizarin_works;
        let construction = size.construction_silver(grams)?;
        let market_price = |component: &str| -> Result<f64> {
            EconomyConfig::bundled()?
                .market_prices
                .iter()
                .find(|p| p.component == component)
                .map(|p| p.silver_per_kg)
                .ok_or(PlanetError::Missing("market price"))
        };
        let study = Study {
            grams,
            day,
            crudes,
            coals,
            soda_shares,
            stones,
            first_acid,
            first_caustic,
            first_soda,
            first_stone,
            first_coal,
            merchant,
            acid_price: self.quoted_acid_price(number, day.h2so4_kg)?,
            caustic_price: WareSettings::bundled(Ware::Caustic)?.reference_price_per_kg,
            soda_price: market_price("Na2CO3")?,
            construction,
            wages: economy.labor_quote(size.crew(grams))? as f64,
            upkeep: works_settings.upkeep_per_day(construction)? as f64,
            city,
        };

        let mut freight = FreightTable::new(self, number, all, city_position)?;
        let mut coal_prices: BTreeMap<usize, f64> = BTreeMap::new();
        let mut sites = Vec::with_capacity(candidates.len());
        for &(id, position) in &candidates {
            let site = u64::from(id.0);
            let node = grid.water_node_at(position);
            let (Some(node), Some(_)) = (node, grid.land_cell_at(position)) else {
                sites.push(DyestuffSite {
                    site,
                    position,
                    estimate: None,
                    shortage: Some(DyestuffShortage::NoPlace),
                });
                continue;
            };
            let (delivered, product_rate) = freight.at(region, position)?;
            let river_kg = env
                .water_node_stock(node)
                .map_or(0.0, |s| s.water_mass().0 as f64 / 1e9);
            let attempt = self.alizarin_estimate(
                &study,
                &delivered,
                &freight.all,
                product_rate,
                river_kg,
                &mut coal_prices,
            )?;
            let (estimate, shortage) = match attempt {
                Attempt::Costed(e) => (Some(*e), None),
                Attempt::Short(s) => (None, Some(s)),
            };
            sites.push(DyestuffSite {
                site,
                position,
                estimate,
                shortage,
            });
        }
        sites.sort_by(|a, b| {
            let cost = |s: &DyestuffSite| {
                s.estimate
                    .as_ref()
                    .map_or(f64::INFINITY, |e| e.total_cost_per_kg)
            };
            cost(a).total_cmp(&cost(b)).then(a.site.cmp(&b.site))
        });
        Ok(DyestuffComparison {
            unestimated: sites.iter().all(|s| s.estimate.is_none()),
            no_tar_source: false,
            sites,
        })
    }

    /// One point: the cheapest delivered source of each input.
    #[allow(clippy::too_many_arguments)]
    fn alizarin_estimate(
        &self,
        study: &Study<'_>,
        delivered: &[Option<(f64, f64)>],
        sources: &[(&'static str, IronSource)],
        product_rate: Option<(f64, f64)>,
        river_kg: f64,
        coal_prices: &mut BTreeMap<usize, f64>,
    ) -> Result<Attempt> {
        let economy = self.economy();
        let day = &study.day;
        let road = Ok(Attempt::Short(DyestuffShortage::Road));
        // The cheapest of `from..to` by `cost`, with its delivery rate.
        let cheapest = |from: usize, to: usize, cost: &dyn Fn(usize, f64) -> f64| {
            (from..to)
                .filter_map(|i| delivered[i].map(|r| (i, r)))
                .min_by(|a, b| {
                    cost(a.0, a.1.0)
                        .total_cmp(&cost(b.0, b.1.0))
                        .then(a.0.cmp(&b.0))
                })
        };
        let crude = cheapest(0, study.first_acid, &|i, rate| {
            study.crudes[i].silver_per_kg + rate
        });
        let acid = cheapest(study.first_acid, study.first_caustic, &|_, rate| rate);
        let caustic = cheapest(study.first_caustic, study.first_soda, &|_, rate| rate);
        let soda = cheapest(study.first_soda, study.first_stone, &|i, rate| {
            rate / study.soda_shares[i - study.first_soda]
        });
        let stone = cheapest(study.first_stone, study.first_coal, &|i, rate| {
            let (share, price) = study.stones[i - study.first_stone];
            (price + rate) / share
        });
        let (Some(crude), Some(acid), Some(caustic), Some(soda), Some(stone)) =
            (crude, acid, caustic, soda, stone)
        else {
            return road;
        };
        let (Some(merchant_rate), Some(product_rate)) = (delivered[study.merchant], product_rate)
        else {
            return road;
        };
        // The vats' coal beyond the cake's residue.
        let mut coal: Option<(f64, f64, usize, (f64, f64))> = None;
        if day.coal_j > 0.0 {
            for (i, (source, kind)) in study.coals.iter().enumerate() {
                let Some(rate) = delivered[study.first_coal + i] else {
                    continue;
                };
                let kg = day.coal_j / kind.heat.combustion_j_per_kg;
                let price = match coal_prices.get(&i) {
                    Some(&p) => p,
                    None => {
                        let p = mine_unit_cost(self, economy, source, kg)?;
                        coal_prices.insert(i, p);
                        p
                    }
                };
                let silver = kg * (price + rate.0);
                if coal.is_none_or(|c| silver < c.0) {
                    coal = Some((silver, kg, i, rate));
                }
            }
            if coal.is_none() {
                return road;
            }
        }
        if day.water_kg > river_kg {
            return Ok(Attempt::Short(DyestuffShortage::RiverWater {
                need_t_per_day: day.water_kg / 1000.0,
            }));
        }

        let per_kg = 1.0 / day.alizarin_kg;
        let mut costs: BTreeMap<String, f64> = BTreeMap::new();
        let mut legs = Vec::new();
        let mut leg = |costs: &mut BTreeMap<String, f64>,
                       material: &'static str,
                       kg: f64,
                       rate: (f64, f64),
                       source: &IronSource,
                       outgoing: bool| {
            let cost = kg * rate.0 * per_kg;
            *costs.entry(format!("transport:{material}")).or_insert(0.0) += cost;
            legs.push(DyestuffLeg {
                material,
                kg_per_kg: kg * per_kg,
                km: rate.1,
                cost_per_kg: cost,
                source: source.clone(),
                outgoing,
            });
        };
        let raw = |costs: &mut BTreeMap<String, f64>, material: &str, silver: f64| {
            costs.insert(format!("raw:{material}"), silver * per_kg);
        };

        let chosen_crude = &study.crudes[crude.0];
        raw(
            &mut costs,
            "crude_anthracene",
            day.cake_kg * chosen_crude.silver_per_kg,
        );
        leg(
            &mut costs,
            "crude_anthracene",
            day.cake_kg,
            crude.1,
            &sources[crude.0].1,
            false,
        );
        raw(&mut costs, "sulfuric_acid", day.h2so4_kg * study.acid_price);
        leg(
            &mut costs,
            "sulfuric_acid",
            day.h2so4_kg / ACID_HAUL_FRACTION,
            acid.1,
            &sources[acid.0].1,
            false,
        );
        raw(
            &mut costs,
            "caustic_soda",
            day.naoh_kg * study.caustic_price,
        );
        leg(
            &mut costs,
            "caustic_soda",
            day.naoh_kg,
            caustic.1,
            &sources[caustic.0].1,
            false,
        );
        raw(&mut costs, "soda_ash", day.na2co3_kg * study.soda_price);
        leg(
            &mut costs,
            "soda_ash",
            day.na2co3_kg / study.soda_shares[soda.0 - study.first_soda],
            soda.1,
            &sources[soda.0].1,
            false,
        );
        let (stone_share, stone_price) = study.stones[stone.0 - study.first_stone];
        let stone_kg = day.chalk_kg / stone_share;
        raw(&mut costs, "limestone", stone_kg * stone_price);
        leg(
            &mut costs,
            "limestone",
            stone_kg,
            stone.1,
            &sources[stone.0].1,
            false,
        );
        let merchant = &DyestuffWorksSettings::bundled()?.merchant;
        for (material, kg, price) in [
            (
                "potassium_dichromate",
                day.dichromate_kg,
                merchant.potassium_dichromate_silver_per_kg,
            ),
            (
                "fuming_sulfuric_acid",
                day.oleum_kg,
                merchant.fuming_sulfuric_acid_silver_per_kg,
            ),
            (
                "potassium_chlorate",
                day.chlorate_kg,
                merchant.potassium_chlorate_silver_per_kg,
            ),
        ] {
            raw(&mut costs, material, kg * price);
            leg(&mut costs, material, kg, merchant_rate, &study.city, false);
        }
        if let Some((silver, kg, i, rate)) = coal {
            costs.insert("fuel:coal".into(), (silver - kg * rate.0) * per_kg);
            leg(&mut costs, "coal", kg, rate, &study.coals[i].0, false);
        }
        leg(
            &mut costs,
            "alizarin_paste",
            day.paste_kg,
            product_rate,
            &study.city,
            true,
        );
        costs.insert("wages".into(), study.wages * per_kg);
        costs.insert("upkeep".into(), study.upkeep * per_kg);
        costs.insert(
            "capital".into(),
            study.construction as f64 / CAPITAL_DAYS * per_kg,
        );
        let total: f64 = costs.values().sum();
        if !total.is_finite() {
            return road;
        }
        Ok(Attempt::Costed(Box::new(DyestuffEstimate {
            total_cost_per_kg: total,
            costs,
            grams_per_day: study.grams,
            crude_region: chosen_crude.source.region,
            water_t_per_day: day.water_kg / 1000.0,
            legs,
        })))
    }
}
