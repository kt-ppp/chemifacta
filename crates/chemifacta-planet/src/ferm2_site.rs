//! FERM2-3 (docs/core/FERM2-3.md): the two location comparisons of the
//! pharmaceutical and food works, on the resin studies' graph and cost lines.
//!
//! - **サリチル酸 (the pharmaceutical works)**, per tonne of salicylic acid by
//!   the Kolbe-Schmitt route: the phenol of the player's phenol works of the
//!   shown region, the merchants' caustic soda and oil of vitriol at the city,
//!   the coal, the crew, upkeep and construction, and the acid's freight.
//! - **精製糖 (the sugar refinery)**, per tonne of granulated sugar: the syrup
//!   of the player's pre-treatment works of the shown region, the merchants'
//!   lime, carbon dioxide and fresh bone-black at the city, the coal, the crew,
//!   upkeep and construction, and the sugar's freight.
//!
//! The phenol and the syrup are not priced where they are made (their works'
//! day is not rebuilt here) [simplification]; the river water is not priced.

use chemifacta_core::{
    food::{self, works as food_works},
    metallurgy::lot::{Component, Lot},
    pharma::{
        self,
        works::{self as pharma_works, PharmaMake},
    },
};
use chemifacta_economy::regional::works::{FermWorksSettings, WorksKind};

use crate::{
    IronSource, RegionNumber, Result, World,
    kiln_site::invalid,
    resin_site::{Day, Input, ResinComparison, ResinUnestimated, coal_input, empty_day},
};

fn chem(record: &str, formula: &str, phase: &str, kg: f64, molar: f64) -> Component {
    Component::Chemical {
        record: record.into(),
        formula: formula.into(),
        phase: phase.into(),
        mol: kg / molar,
    }
}

impl World {
    /// The player's works of `kinds` in the shown region, as sources.
    fn own_sources(&self, number: RegionNumber, kinds: &[WorksKind]) -> Result<Vec<IronSource>> {
        Ok(self
            .region(number)?
            .industry()
            .works()
            .values()
            .filter(|w| kinds.contains(&w.kind))
            .map(|w| IronSource {
                region: number,
                position: w.position,
                deposit: None,
            })
            .collect())
    }

    /// The merchants' lines of a day at the city.
    fn merchant_inputs(
        &self,
        number: RegionNumber,
        merchants: &[(&'static str, f64)],
    ) -> Result<Vec<Input>> {
        let prices = self.region(number)?.industry().input_prices()?;
        let city = self.study_city(number)?;
        let mut inputs = Vec::new();
        for (code, kg) in merchants {
            if *kg <= 1e-9 {
                continue;
            }
            inputs.push(Input {
                cargo: code,
                material: code,
                cost_key: format!("raw:{code}"),
                sources: vec![(city.clone(), prices.ferm2_price(code)?, *kg)],
            });
        }
        Ok(inputs)
    }

    /// 「製薬所」: per tonne of salicylic acid (the Kolbe-Schmitt route).
    pub fn compare_salicylic_sites(&self, number: RegionNumber) -> Result<ResinComparison> {
        let kind = WorksKind::PharmaWorks;
        let settings = FermWorksSettings::bundled()?;
        let grams = settings.pharma_works.size.default_grams_per_day;
        let sources = self.own_sources(
            number,
            &[WorksKind::TarPhenolWorks, WorksKind::SyntheticPhenolWorks],
        )?;
        if sources.is_empty() {
            return self.resin_study(
                number,
                &empty_day(kind, grams),
                Some(ResinUnestimated::NoPhenolSource),
            );
        }
        let t = pharma::Tables::builtin().map_err(invalid)?;
        let phenol_kg = grams as f64 / 1000.0;
        let feed = Lot::new(
            "material.phenol",
            "estimate",
            vec![chem("substance.phenol", "C6H5OH", "l", phenol_kg, 0.094_11)],
        );
        let batch =
            pharma_works::run_pharma(PharmaMake::SalicylicKolbe, &feed, &t).map_err(invalid)?;
        let acid_kg = batch.product.mass_kg(&t.elements).map_err(invalid)?;
        let mut inputs = vec![Input {
            cargo: "phenol",
            material: "phenol",
            cost_key: "raw:phenol".into(),
            sources: sources.into_iter().map(|s| (s, 0.0, phenol_kg)).collect(),
        }];
        inputs.extend(self.merchant_inputs(number, &batch.merchants)?);
        if batch.heat_j > 1e-3 {
            match coal_input(self, batch.heat_j)? {
                Some(c) => inputs.push(c),
                None => {
                    return self.resin_study(
                        number,
                        &empty_day(kind, grams),
                        Some(ResinUnestimated::NoCoal),
                    );
                }
            }
        }
        let (wages, upkeep, capital) = size_costs(self, kind, grams)?;
        let study = Day {
            inputs,
            product_cargo: "salicylic_acid",
            product_kg: acid_kg,
            grams,
            wages,
            upkeep,
            capital,
            extra_raw: Vec::new(),
        };
        self.resin_study(number, &study, None)
    }

    /// 「精糖所」: per tonne of granulated sugar.
    pub fn compare_sugar_sites(&self, number: RegionNumber) -> Result<ResinComparison> {
        let kind = WorksKind::SugarRefinery;
        let settings = FermWorksSettings::bundled()?;
        let grams = settings.sugar_refinery.size.default_grams_per_day;
        let sources = self.own_sources(number, &[WorksKind::StarchSugarWorks])?;
        if sources.is_empty() {
            return self.resin_study(
                number,
                &empty_day(kind, grams),
                Some(ResinUnestimated::NoSyrupSource),
            );
        }
        let t = food::Tables::builtin().map_err(invalid)?;
        let syrup_kg = grams as f64 / 1000.0;
        // A 40 % syrup of sucrose [estimate: the pressed juice's strength].
        let syrup = Lot::new(
            "material.sugar_syrup",
            "estimate",
            vec![
                chem("species.legacy_001", "H2O", "l", 0.6 * syrup_kg, 0.018_015),
                chem(food::SUCROSE, "C12H22O11", "aq", 0.4 * syrup_kg, 0.342_30),
            ],
        );
        // The steady state: the black the first day revivifies is the stock of
        // the next, so the merchants sell only what the black wears [simplification].
        let first = food_works::run_refinery(&syrup, None, &t).map_err(invalid)?;
        let r = food_works::run_refinery(&syrup, Some(&first.char_back), &t).map_err(invalid)?;
        let sugar_kg = r.batch.product.mass_kg(&t.elements).map_err(invalid)?;
        let mut inputs = vec![Input {
            cargo: "sugar_syrup",
            material: "sugar_syrup",
            cost_key: "raw:sugar_syrup".into(),
            sources: sources.into_iter().map(|s| (s, 0.0, syrup_kg)).collect(),
        }];
        inputs.extend(self.merchant_inputs(number, &r.batch.merchants)?);
        if r.batch.heat_j > 1e-3 {
            match coal_input(self, r.batch.heat_j)? {
                Some(c) => inputs.push(c),
                None => {
                    return self.resin_study(
                        number,
                        &empty_day(kind, grams),
                        Some(ResinUnestimated::NoCoal),
                    );
                }
            }
        }
        let (wages, upkeep, capital) = size_costs(self, kind, grams)?;
        let study = Day {
            inputs,
            product_cargo: "granulated_sugar",
            product_kg: sugar_kg,
            grams,
            wages,
            upkeep,
            capital,
            extra_raw: Vec::new(),
        };
        self.resin_study(number, &study, None)
    }
}

/// The crew, upkeep and construction by day of a FERM2 works of `grams`.
fn size_costs(world: &World, kind: WorksKind, grams: u64) -> Result<(f64, f64, f64)> {
    let plant = FermWorksSettings::bundled()?
        .plant(kind)
        .ok_or(crate::PlanetError::Missing("FERM2 works"))?;
    let construction = plant.size.construction_silver(grams)?;
    Ok((
        world.economy().labor_quote(plant.size.crew(grams))? as f64,
        chemifacta_economy::regional::works::WorksSettings::bundled()?
            .upkeep_per_day(construction)? as f64,
        construction as f64 / 3650.0,
    ))
}
