//! ELEC4-3 (docs/process/ELEC4-3.md): the location comparison of aluminium
//! (「アルミニウム」), its direct current from a steam power house or a water
//! wheel. The metal takes some twenty kilowatt-hours a kilogram (the reference
//! pot of `data/elec/aluminium.toml`), so the price of the current decides.
//!
//! At every candidate point of the shown region: a power house of the largest
//! rating of an engine (its wheel's reach limiting it), the potline taking all
//! its current at the reference pot's figures
//! (`chemifacta_core::electro::aluminium::works::pot_reference`), the coal of the
//! boiler, the merchants' alumina, cryolite, aluminium fluoride and carbon anodes
//! (bought in the shown city and carried to the works) and the metal's freight to
//! that city. The cost of a tonne counts the coal (mine price and freight), the
//! merchants' chemicals and their freight, the crew, the upkeep and the
//! construction spread over ten years, as the other studies.
//!
//! FIX8: the city's merchants bring only so much of the alumina, cryolite,
//! aluminium fluoride and anodes in a year (ECON4c, the yearly cap of the shown
//! region's price table). The study keeps the works at the size the current
//! sets and takes what is over the cap as the player's own make, priced at the
//! merchants' price [simplification: the prices of these wares are their
//! cost formulas of the base era (ECON4b), so an own make costs about the same;
//! the own works' sites and freight are not studied], and lists the
//! kilograms a year of it in `own_kg_per_year`. A smaller works that lives on
//! the merchants alone would be the same at every site, and would hide the
//! power and coal that the study compares.
//!
//! Simplifications: one power house a cell (the works itself may take several
//! of a cell's houses, `PowerPool::plan`); the merchants' prices are the
//! game's, one per ware, at the city; the power house sources are ELEC2d's
//! search without its salt (the cell takes none), so the study is `unestimated`
//! where no coal (with a wheel, no river) is known.
use std::collections::BTreeMap;

use chemifacta_core::{electro::aluminium::works as alu, power};
use chemifacta_economy::regional::works::{
    self, FermWorksSettings, KilnFuel, PowerHouseInput, WorksInputPrices, WorksKind,
};

use crate::{
    IronSource, PowerMode, RegionNumber, Result, World,
    elec_site::{Delivered, ElecLeg, SiteInputs},
    kiln_site::{fuel_unit_cost, invalid},
};

const CAPITAL_DAYS: f64 = 3650.0;

#[derive(Debug, Clone, PartialEq)]
pub struct AluminiumEstimate {
    /// Silver per tonne of aluminium.
    pub total_cost_per_t: f64,
    /// `fuel:coal`, `transport:<material>`, `wages`, `upkeep`, `capital`.
    pub costs: BTreeMap<String, f64>,
    pub power: PowerHouseInput,
    pub metal_t_per_day: f64,
    /// Direct current, MWh per tonne of metal.
    pub dc_mwh_per_t: f64,
    pub coal_t_per_t: f64,
    pub head_m: Option<f64>,
    pub legs: Vec<ElecLeg>,
    /// FIX8: by code of the merchants' wares, the kilograms a year the works
    /// needs beyond what the shown city's merchants bring in a year (ECON4c);
    /// the player's own works must make them. Empty where the merchants bring
    /// all, or with a price table from before ECON4c (no limit).
    pub own_kg_per_year: BTreeMap<String, f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AluminiumSite {
    pub site: u64,
    pub position: chemifacta_world::Position,
    pub estimate: Option<AluminiumEstimate>,
    /// No estimate only because today's river is too low for the wheel.
    pub low_water: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AluminiumComparison {
    pub mode: PowerMode,
    /// The sources (the coal, or a wheel's river) are not yet surveyed.
    pub unestimated: bool,
    /// Cheapest first, then by site; sites without an estimate last.
    pub sites: Vec<AluminiumSite>,
    /// The whole study is without one because the river is too low today.
    pub low_water: bool,
}

impl World {
    /// ELEC4-3: the aluminium location comparison of region `number`.
    pub fn compare_aluminium_sites(
        &self,
        number: RegionNumber,
        mode: PowerMode,
    ) -> Result<AluminiumComparison> {
        let reference = alu::pot_reference(crate::kiln_site::elements()?).map_err(invalid)?;
        // The merchants' prices of the shown region (ECON3c.1, ECON4).
        let prices = self.region(number)?.industry().input_prices()?;
        let mut coal_unit: BTreeMap<(usize, u64), f64> = BTreeMap::new();
        let (unestimated, estimates, low) =
            self.power_site_estimates_with(number, mode, false, |inputs| {
                let mut best: Option<AluminiumEstimate> = None;
                for &(engine, _) in mode.sizes() {
                    if let Some(est) = self.aluminium_estimate(
                        engine,
                        &reference,
                        &prices,
                        inputs,
                        &mut coal_unit,
                    )? && best
                        .as_ref()
                        .is_none_or(|b| est.total_cost_per_t < b.total_cost_per_t)
                    {
                        best = Some(est);
                    }
                }
                Ok(best)
            })?;
        let mut sites: Vec<AluminiumSite> = estimates
            .into_iter()
            .map(|(site, position, estimate)| AluminiumSite {
                site,
                position,
                estimate,
                low_water: low.sites.contains(&site),
            })
            .collect();
        if !unestimated {
            sites.sort_by(|a, b| {
                let cost = |s: &AluminiumSite| {
                    s.estimate
                        .as_ref()
                        .map_or(f64::INFINITY, |e| e.total_cost_per_t)
                };
                cost(a).total_cmp(&cost(b)).then(a.site.cmp(&b.site))
            });
        }
        Ok(AluminiumComparison {
            mode,
            low_water: low.study,
            unestimated: unestimated || sites.iter().all(|s| s.estimate.is_none()),
            sites,
        })
    }

    fn aluminium_estimate(
        &self,
        engine: power::Engine,
        reference: &alu::PotReference,
        prices: &WorksInputPrices,
        at: &SiteInputs<'_>,
        coal_unit: &mut BTreeMap<(usize, u64), f64>,
    ) -> Result<Option<AluminiumEstimate>> {
        let settings = power::settings().map_err(invalid)?;
        let (low, high) = settings.rating_range(engine);
        let mut rated_kw = high as f64;
        let mut wheel_site = None;
        if engine == power::Engine::WaterWheel {
            let Some((site, kw)) = at.wheel else {
                return Ok(None);
            };
            rated_kw = rated_kw.min(kw.floor());
            wheel_site = Some(site);
        }
        if rated_kw < low as f64 {
            return Ok(None);
        }
        let dc_kwh = rated_kw * 24.0;
        let vats = dc_kwh / reference.electric_kwh;
        let metal_kg = vats * reference.metal_kg;
        let grams = ((metal_kg * 1000.0).ceil() as u64).max(1);
        let plants = FermWorksSettings::bundled()?;
        let plant = plants
            .plant(WorksKind::AluminiumWorks)
            .ok_or(crate::PlanetError::Missing("aluminium works settings"))?;
        if grams < plant.size.min_grams_per_day || grams > plant.size.max_grams_per_day {
            return Ok(None);
        }
        let power_input = PowerHouseInput {
            engine,
            rated_kw: rated_kw as u32,
            fuel: KilnFuel::Coal,
        };
        let construction = works::power_house_silver(power_input, wheel_site)?
            + plant.size.construction_silver(grams)?;
        let crew = settings.crew(engine) + plant.size.crew(grams);
        let economy = self.economy();
        let works_settings = works::WorksSettings::bundled()?;
        let per_t = 1000.0 / metal_kg;
        let mut costs: BTreeMap<String, f64> = BTreeMap::new();
        let mut legs = Vec::new();

        let mut coal_kg = 0.0;
        if let Some(s) = settings.engine(engine) {
            let steam_kg = power::steam_kg(s, rated_kw, dc_kwh, 24.0).map_err(invalid)?;
            let boiler_j = power::boiler_heat_j(steam_kg).map_err(invalid)?;
            // The boiler's coal at the delivered coal's own heat.
            let Some(first) = at.coal.first() else {
                return Ok(None);
            };
            coal_kg += boiler_j / first.1.heat.combustion_j_per_kg;
        }
        let mut leg_rate: Option<(f64, f64, &Delivered)> = None;
        if coal_kg > 0.0 {
            let mut best: Option<(f64, &Delivered)> = None;
            for (i, (delivered, kind)) in at.coal.iter().enumerate() {
                let key = (i, (coal_kg * 1000.0).round() as u64);
                let unit = match coal_unit.get(&key) {
                    Some(u) => *u,
                    None => {
                        let u = fuel_unit_cost(self, economy, &delivered.source, kind, coal_kg)?;
                        coal_unit.insert(key, u);
                        u
                    }
                };
                let cost = coal_kg * (unit + delivered.rate.0);
                if best.is_none_or(|b| cost < b.0) {
                    best = Some((cost, delivered));
                }
            }
            let Some((cost, delivered)) = best else {
                return Ok(None);
            };
            costs.insert(
                "fuel:coal".into(),
                (cost - coal_kg * delivered.rate.0) * per_t,
            );
            leg_rate = Some((coal_kg, delivered.rate.0, delivered));
        }
        let mut legs_cost = |costs: &mut BTreeMap<String, f64>,
                             material: &'static str,
                             kg: f64,
                             rate: (f64, f64),
                             source: &IronSource,
                             outgoing: bool| {
            let cost = kg * rate.0 * per_t;
            *costs.entry(format!("transport:{material}")).or_insert(0.0) += cost;
            legs.push(ElecLeg {
                material,
                kg_per_t: kg * per_t,
                km: rate.1,
                cost_per_t: cost,
                source: source.clone(),
                outgoing,
            });
        };
        if let Some((kg, _, delivered)) = leg_rate {
            legs_cost(
                &mut costs,
                "coal",
                kg,
                delivered.rate,
                &delivered.source,
                false,
            );
        }
        let Some(rate) = at.product_rate else {
            return Ok(None);
        };
        // The merchants' chemicals come from the shown city by the same rate as the metal goes.
        let merchants = [
            (alu::ALUMINA_CODE, reference.alumina_kg),
            (alu::CRYOLITE_CODE, reference.cryolite_kg),
            (
                alu::ALUMINIUM_FLUORIDE_CODE,
                reference.aluminium_fluoride_kg,
            ),
            (alu::CARBON_ANODE_CODE, reference.carbon_kg),
        ];
        let mut merchants_kg = 0.0;
        let mut merchants_silver = 0.0;
        let mut own_kg_per_year = BTreeMap::new();
        for (code, kg_per_pot) in merchants {
            let price = prices.ferm2_price(code)?;
            merchants_kg += vats * kg_per_pot;
            merchants_silver += vats * kg_per_pot * price;
            // FIX8: the yearly need against the merchants' year (a table without
            // a cap has none).
            if let Some(cap) = prices.annual_cap_kg.get(code) {
                let over = vats * kg_per_pot * works::MERCHANT_YEAR_DAYS as f64 - cap;
                if over > 0.0 {
                    own_kg_per_year.insert(code.to_owned(), over);
                }
            }
        }
        costs.insert("merchants".into(), merchants_silver * per_t);
        legs_cost(&mut costs, "merchants", merchants_kg, rate, &at.city, false);
        legs_cost(&mut costs, "aluminium", metal_kg, rate, &at.city, true);
        costs.insert("wages".into(), economy.labor_quote(crew)? as f64 * per_t);
        costs.insert(
            "upkeep".into(),
            works_settings.upkeep_per_day(construction)? as f64 * per_t,
        );
        costs.insert("capital".into(), construction as f64 / CAPITAL_DAYS * per_t);
        let total: f64 = costs.values().sum();
        if !total.is_finite() {
            return Ok(None);
        }
        Ok(Some(AluminiumEstimate {
            total_cost_per_t: total,
            costs,
            power: power_input,
            metal_t_per_day: metal_kg / 1000.0,
            dc_mwh_per_t: dc_kwh / metal_kg,
            coal_t_per_t: coal_kg / metal_kg,
            head_m: wheel_site.map(|s| s.head_m),
            legs,
            own_kg_per_year,
        }))
    }
}
