//! FERM1-2 (docs/design/ferm1-fermentation.md 「FERM1-2 の方針」): the two
//! location comparisons of the fermentation chain, as the resin studies (they
//! share the delivery graph, the cost lines and the result types):
//!
//! - **エタノール (the distillery)**, per tonne of pure ethanol: the grain of the
//!   shown city's farms at its climate's price and yearly cap, the merchants'
//!   oil of vitriol and chalk of the acid method, the coal for the mash and
//!   the still, the crew, upkeep and construction, and the spirit's freight to
//!   the city. The pressed yeast, stillage and the vats' gas are not credited
//!   [simplification]. Only the grain/acid route of the three bases is
//!   compared [simplification: the malt, starch and syrup routes need a
//!   pre-treatment works first].
//! - **酢酸（発酵）(the vinegar works)**, per tonne of pure acetic acid: the
//!   spirit of the player's distillery of the shown region (priced at that
//!   works' day: the grain, the reagents, the crew, upkeep and construction,
//!   per kg of ethanol; the coal is not priced there), the coal of the vinegar
//!   works (none: the oxidation gives its own heat), the crew, upkeep and
//!   construction, and the acid's freight to the city.
//!
//! The river water is not priced [simplification, as the other studies].

use chemifacta_core::fermentation::{
    self as fx,
    works::{self as plant, DistillBase, DistillSetting, Saccharify, VinegarSetting},
};
use chemifacta_economy::regional::works::{FermWorksSettings, ResinWorksSettings, WorksKind};

use crate::{
    IronSource, RegionNumber, Result, World,
    kiln_site::invalid,
    resin_site::{Day, Input, ResinComparison, ResinUnestimated, coal_input, empty_day},
};

/// The default mash of the comparison: the grain with the works' own acid,
/// the first brewing strain.
fn study_setting() -> DistillSetting {
    DistillSetting {
        base: DistillBase::Grain,
        saccharify: Saccharify::Acid,
        strain: fx::Strain::Brewing1,
    }
}

/// What a day of `grain_kg` of grain in the distillery makes and asks.
struct DistilleryDay {
    ethanol_kg: f64,
    spirit_kg: f64,
    heat_j: f64,
    h2so4_kg: f64,
    chalk_kg: f64,
    spirit: chemifacta_core::metallurgy::lot::Lot,
}

fn distillery_day(grain_kg: f64) -> Result<DistilleryDay> {
    let t = fx::Tables::builtin().map_err(invalid)?;
    let grain = plant::grain_works_lot(grain_kg, "estimate", &t).map_err(invalid)?;
    let setting = study_setting();
    let need = plant::distill_need(&grain, setting, &t).map_err(invalid)?;
    let batch = plant::run_distillery(&grain, None, setting, &need, &t).map_err(invalid)?;
    Ok(DistilleryDay {
        ethanol_kg: plant::chemical_kg(&batch.spirit, fx::ETHANOL_RECORD, &t).map_err(invalid)?,
        spirit_kg: plant::lot_kg(&batch.spirit, &t).map_err(invalid)?,
        heat_j: batch.heat_j,
        h2so4_kg: need.h2so4_kg,
        chalk_kg: need.chalk_kg,
        spirit: batch.spirit,
    })
}

impl World {
    /// The grain's price and yearly cap in the shown city's climate.
    fn grain_price(&self, number: RegionNumber) -> Result<Option<f64>> {
        let zone = self.config().slot(number)?.climate_zone.code().to_owned();
        Ok(match self.economy().crop_supply_view(number, Some(&zone)) {
            Ok(Some(view)) => view
                .crops
                .iter()
                .find(|c| c.crop == chemifacta_economy::CROP_GRAIN)
                .filter(|c| c.daily_cap_kg > 0.0)
                .map(|c| c.price_silver_per_kg),
            _ => None,
        })
    }

    /// The distillery day's money by the kg of ethanol: the grain, the reagents
    /// at the city, the crew, upkeep and construction (the coal is priced by the
    /// study that carries it).
    fn distillery_inputs(
        &self,
        number: RegionNumber,
        grain_kg: f64,
        grain_price: f64,
        day: &DistilleryDay,
    ) -> Result<Vec<Input>> {
        let resin = ResinWorksSettings::bundled()?;
        let ferm = FermWorksSettings::bundled()?;
        let city = self.study_city(number)?;
        let mut inputs = vec![
            Input {
                cargo: "ferm_grain",
                material: "ferm_grain",
                cost_key: "raw:grain".into(),
                sources: vec![(city.clone(), grain_price, grain_kg)],
            },
            Input {
                cargo: "sulfuric_acid",
                material: "sulfuric_acid",
                cost_key: "raw:sulfuric_acid".into(),
                sources: vec![(
                    city.clone(),
                    resin.merchant.sulfuric_acid_silver_per_kg,
                    day.h2so4_kg,
                )],
            },
            Input {
                cargo: "chalk",
                material: "chalk",
                cost_key: "raw:chalk".into(),
                sources: vec![(city, ferm.chalk_silver_per_kg, day.chalk_kg)],
            },
        ];
        inputs.retain(|i| i.sources.iter().all(|(_, _, kg)| *kg > 1e-9));
        if let Some(coal) = coal_input(self, day.heat_j)? {
            inputs.push(coal);
        }
        Ok(inputs)
    }

    /// 「蒸留所」: per tonne of ethanol.
    pub fn compare_ethanol_sites(&self, number: RegionNumber) -> Result<ResinComparison> {
        let kind = WorksKind::AlcoholDistillery;
        let settings = FermWorksSettings::bundled()?;
        let grams = settings.alcohol_distillery.size.default_grams_per_day;
        let grain_kg = grams as f64 / 1000.0;
        let Some(grain_price) = self.grain_price(number)? else {
            return self.resin_study(
                number,
                &empty_day(kind, grams),
                Some(ResinUnestimated::NoCropSupply),
            );
        };
        let day = distillery_day(grain_kg)?;
        let inputs = self.distillery_inputs(number, grain_kg, grain_price, &day)?;
        if day.heat_j > 1e-3 && !inputs.iter().any(|i| i.cargo == "coal") {
            return self.resin_study(
                number,
                &empty_day(kind, grams),
                Some(ResinUnestimated::NoCoal),
            );
        }
        let (wages, upkeep, capital) = size_costs_ferm(self, kind, grams)?;
        let study = Day {
            inputs,
            product_cargo: "ethanol",
            product_kg: day.ethanol_kg,
            grams,
            wages,
            upkeep,
            capital,
            extra_raw: Vec::new(),
        };
        self.resin_study(number, &study, None)
    }

    /// 「酢の工場」: per tonne of acetic acid.
    pub fn compare_vinegar_sites(&self, number: RegionNumber) -> Result<ResinComparison> {
        let shown = self.region(number)?;
        let kind = WorksKind::VinegarWorks;
        let settings = FermWorksSettings::bundled()?;
        let grams = settings.vinegar_works.size.default_grams_per_day;
        let t = fx::Tables::builtin().map_err(invalid)?;
        let spirit_kg = grams as f64 / 1000.0;
        // The player's distilleries of the shown region are the spirit's sources.
        let stills: Vec<IronSource> = shown
            .industry()
            .works()
            .values()
            .filter(|w| w.kind == WorksKind::AlcoholDistillery)
            .map(|w| IronSource {
                region: number,
                position: w.position,
                deposit: None,
            })
            .collect();
        let grain_price = self.grain_price(number)?;
        let (Some(grain_price), false) = (grain_price, stills.is_empty()) else {
            return self.resin_study(
                number,
                &empty_day(kind, grams),
                Some(ResinUnestimated::NoSpiritSource),
            );
        };
        // The spirit's price at its works: a day's grain, reagents, crew,
        // upkeep and construction per kg of spirit.
        let dist = settings.alcohol_distillery.size.default_grams_per_day;
        let dist_grain = dist as f64 / 1000.0;
        let dd = distillery_day(dist_grain)?;
        let resin = ResinWorksSettings::bundled()?;
        let (dw, du, dc) = size_costs_ferm(self, WorksKind::AlcoholDistillery, dist)?;
        let day_money = dist_grain * grain_price
            + dd.h2so4_kg * resin.merchant.sulfuric_acid_silver_per_kg
            + dd.chalk_kg * settings.chalk_silver_per_kg
            + dw
            + du
            + dc;
        let spirit_unit = day_money / dd.spirit_kg;
        // The vinegar day on a spirit of the distillery's strength.
        let spirit = dd.spirit.scaled(spirit_kg / dd.spirit_kg);
        let setting = VinegarSetting {
            strain: fx::AceticStrain::FastTower,
            method: fx::AceticMethod::Tower,
        };
        let water = plant::vinegar_water(&spirit, setting, &t).map_err(invalid)?;
        let batch = plant::run_vinegar_works(&spirit, water, setting, &t).map_err(invalid)?;
        let acid_kg =
            plant::chemical_kg(&batch.vinegar, fx::ACETIC_ACID_RECORD, &t).map_err(invalid)?;
        let (wages, upkeep, capital) = size_costs_ferm(self, kind, grams)?;
        let study = Day {
            inputs: vec![Input {
                cargo: "ethanol",
                material: "ethanol",
                cost_key: "raw:ethanol".into(),
                sources: stills
                    .into_iter()
                    .map(|s| (s, spirit_unit, spirit_kg))
                    .collect(),
            }],
            product_cargo: "acetic_acid",
            product_kg: acid_kg,
            grams,
            wages,
            upkeep,
            capital,
            extra_raw: Vec::new(),
        };
        self.resin_study(number, &study, None)
    }
}

/// The crew, upkeep and construction by day of a fermentation works of
/// `grams` (the resin studies' `size_costs` reads the resin settings).
fn size_costs_ferm(world: &World, kind: WorksKind, grams: u64) -> Result<(f64, f64, f64)> {
    let plant = FermWorksSettings::bundled()?
        .plant(kind)
        .ok_or(crate::PlanetError::Missing("fermentation works"))?;
    let construction = plant.size.construction_silver(grams)?;
    Ok((
        world.economy().labor_quote(plant.size.crew(grams))? as f64,
        chemifacta_economy::regional::works::WorksSettings::bundled()?
            .upkeep_per_day(construction)? as f64,
        construction as f64 / 3650.0,
    ))
}
