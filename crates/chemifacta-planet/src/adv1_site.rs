//! ADV1e (docs/process/ADV1e.md section 2): the location comparison of the
//! electric-furnace silicon metal (「金属ケイ素」), its direct current from a
//! steam power house or a water wheel.
//!
//! At every candidate point of the shown region: a power house of the largest
//! rating of an engine (its wheel's reach limiting it), the furnace works
//! taking all its current at the reference vat's figures
//! (`chemifacta_core::adv1_works::furnace_reference`), the coal of the boiler
//! and of the reducing carbon, and the metal's freight to the shown city. The
//! cost of a tonne counts the coal (mine price and freight), the crew, the
//! upkeep and the construction spread over ten years, as the other studies.
//!
//! Simplifications: the river sand is dug at the works and costs nothing;
//! the reducing carbon is bought as coal at 75 % carbon [暫定], not coked; the
//! power house sources are ELEC2d's search without its salt (the furnace takes
//! none), so the study is `unestimated` where no coal is known.
use std::collections::BTreeMap;

use chemifacta_core::{adv1_works, power};
use chemifacta_economy::regional::works::{
    self, FermWorksSettings, KilnFuel, PowerHouseInput, WorksKind,
};

use crate::{
    IronSource, PowerMode, RegionNumber, Result, World,
    elec_site::{Delivered, ElecLeg, SiteInputs},
    kiln_site::{fuel_unit_cost, invalid},
};

const CAPITAL_DAYS: f64 = 3650.0;
/// Carbon share of the coal bought as the reducing agent [暫定].
const COAL_CARBON_SHARE: f64 = 0.75;

#[derive(Debug, Clone, PartialEq)]
pub struct SiliconEstimate {
    /// Silver per tonne of silicon metal.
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
}

#[derive(Debug, Clone, PartialEq)]
pub struct SiliconSite {
    pub site: u64,
    pub position: chemifacta_world::Position,
    pub estimate: Option<SiliconEstimate>,
    /// No estimate only because today's river is too low for the wheel.
    pub low_water: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SiliconComparison {
    pub mode: PowerMode,
    /// The sources (the coal, and a wheel's river) are not yet surveyed.
    pub unestimated: bool,
    /// Cheapest first, then by site; sites without an estimate last.
    pub sites: Vec<SiliconSite>,
    /// The whole study is without one because the river is too low today.
    pub low_water: bool,
}

impl World {
    /// ADV1e: the electric-furnace silicon location comparison of region `number`.
    pub fn compare_silicon_sites(
        &self,
        number: RegionNumber,
        mode: PowerMode,
    ) -> Result<SiliconComparison> {
        let reference =
            adv1_works::furnace_reference(crate::kiln_site::elements()?).map_err(invalid)?;
        let mut coal_unit: BTreeMap<(usize, u64), f64> = BTreeMap::new();
        let (unestimated, estimates, low) =
            self.power_site_estimates_with(number, mode, false, |inputs| {
                let mut best: Option<SiliconEstimate> = None;
                for &(engine, _) in mode.sizes() {
                    if let Some(est) =
                        self.silicon_estimate(engine, &reference, inputs, &mut coal_unit)?
                        && best
                            .as_ref()
                            .is_none_or(|b| est.total_cost_per_t < b.total_cost_per_t)
                    {
                        best = Some(est);
                    }
                }
                Ok(best)
            })?;
        let mut sites: Vec<SiliconSite> = estimates
            .into_iter()
            .map(|(site, position, estimate)| SiliconSite {
                site,
                position,
                estimate,
                low_water: low.sites.contains(&site),
            })
            .collect();
        if !unestimated {
            sites.sort_by(|a, b| {
                let cost = |s: &SiliconSite| {
                    s.estimate
                        .as_ref()
                        .map_or(f64::INFINITY, |e| e.total_cost_per_t)
                };
                cost(a).total_cmp(&cost(b)).then(a.site.cmp(&b.site))
            });
        }
        Ok(SiliconComparison {
            mode,
            low_water: low.study,
            unestimated: unestimated || sites.iter().all(|s| s.estimate.is_none()),
            sites,
        })
    }

    fn silicon_estimate(
        &self,
        engine: power::Engine,
        reference: &adv1_works::FurnaceReference,
        at: &SiteInputs<'_>,
        coal_unit: &mut BTreeMap<(usize, u64), f64>,
    ) -> Result<Option<SiliconEstimate>> {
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
        let carbon_kg = vats * reference.carbon_kg;
        let grams = ((metal_kg * 1000.0).ceil() as u64).max(1);
        let plants = FermWorksSettings::bundled()?;
        let plant = plants
            .plant(WorksKind::SiliconFurnaceWorks)
            .ok_or(crate::PlanetError::Missing("silicon furnace settings"))?;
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

        let mut coal_kg = carbon_kg / COAL_CARBON_SHARE;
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
        legs_cost(&mut costs, "silicon_metal", metal_kg, rate, &at.city, true);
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
        Ok(Some(SiliconEstimate {
            total_cost_per_t: total,
            costs,
            power: power_input,
            metal_t_per_day: metal_kg / 1000.0,
            dc_mwh_per_t: dc_kwh / metal_kg,
            coal_t_per_t: coal_kg / metal_kg,
            head_m: wheel_site.map(|s| s.head_m),
            legs,
        }))
    }
}
