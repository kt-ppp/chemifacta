//! POLY1c-2.1: the resin works' own chemicals first.
//!
//! The tar acid and synthetic phenol works and the casein plastic works need oil
//! of vitriol, soda ash, caustic soda and slaked lime. ECON2 decision 3 says a
//! refiner's own acid goes to their own processes, so a day takes the
//! chemicals the warehouse holds first and buys only the rest from the city's
//! merchants:
//!
//! - oil of vitriol: the lead chambers' acid (any strength);
//! - caustic soda: the warehouse's caustic soda and cell liquor, then, as at
//!   the refinery, soda ash and quicklime causticized in the works;
//! - soda ash: the soda works' and the depot's;
//! - slaked lime: the warehouse's.
//!
//! [simplification] A warehouse chemical is weighed by its pure content, as the
//! soap works weighs its lye: the water and the impurities it carries leave
//! the works with the day's liquor (river) and solids (dump). The causticizing
//! is stoichiometric (Na2CO3 + CaO + H2O -> 2 NaOH + CaCO3); the mud holds
//! the chalk, the lime and soda ash left over and their impurities, as the
//! elements they are. The element account of the day is kept by the works
//! taking the merchants' part as the difference of its outputs and its feeds.

use super::kilns::SodaDraw;
use super::refining::split_acid;
use super::resin::{CAUSTIC_SODA_REAGENT, SLAKED_LIME, SODA_ASH, SULFURIC_ACID, molar_kg};
use super::superphosphate::{AcidDraw, acid_lot_from_stock};
use super::*;
use chemifacta_core::{
    alizarin_works as dye,
    soap::{MATERIAL_MIX, MATERIAL_SODA_ASH},
};

pub(super) const BLEACHING_POWDER_REAGENT: &str = "bleaching_powder";
pub(super) const AMMONIA_REAGENT: &str = "ammonia";
pub(super) const GLYCERIN_REAGENT: &str = "glycerin";
pub(super) const LIMESTONE_REAGENT: &str = "limestone";
pub(super) const SULFUR_REAGENT: &str = "sulfur";

/// A reagent's share of the day's need below which no merchant is paid.
const SETTLED: f64 = 1e-9;

/// What the warehouse gives toward a day's chemicals.
#[derive(Default)]
pub(super) struct OwnReagents {
    acid: Option<AcidDraw>,
    caustic: Vec<(&'static str, ItemPlan)>,
    slaked: Option<ItemPlan>,
    quicklime: Option<ItemPlan>,
    soda: Option<SodaDraw>,
    bleach: Option<ItemPlan>,
    ammonia: Option<ItemPlan>,
    glycerin: Option<ItemPlan>,
    limestone: Option<Draw>,
    pub(super) depot_sulfur_kg: f64,
    /// Na2CO3 the soda ash gives directly and the Na2CO3 it causticizes, mol.
    direct_soda_mol: f64,
    causticize_mol: f64,
    /// Pure kg by reagent code the warehouse gives.
    pub(super) covered: BTreeMap<&'static str, f64>,
    /// The river water the causticizing's slaking takes, kg.
    pub(super) water_kg: f64,
    pub(super) freight: f64,
}

impl OwnReagents {
    /// What of `need` (kg by code) the merchants have to bring.
    pub(super) fn merchant(&self, need: &[(&'static str, f64)]) -> Vec<(&'static str, f64)> {
        need.iter()
            .filter_map(|(code, kg)| {
                let left = kg - self.covered.get(code).copied().unwrap_or(0.0);
                (left > SETTLED * kg).then_some((*code, left))
            })
            .collect()
    }
}

/// What taking the warehouse's chemicals gave.
#[derive(Default)]
pub(super) struct OwnTaken {
    /// The pure chemicals the works used, as a lot (a feed of the day's
    /// element account).
    pub(super) pure: Option<Lot>,
    /// Pure kg used by reagent code.
    pub(super) used_kg: BTreeMap<String, f64>,
    /// The river water the slaking kept, kg.
    pub(super) slaking_kg: f64,
}

fn pure_chemical(formula: &str, phase: &str, mol: f64) -> Component {
    Component::Chemical {
        record: "material.merchant_chemical".into(),
        formula: formula.into(),
        phase: phase.into(),
        mol,
    }
}

/// The mol of a formula's chemical components of a lot.
fn formula_mol(lot: &Lot, formula: &str) -> f64 {
    lot.components
        .iter()
        .map(|c| match c {
            Component::Chemical {
                formula: f, mol, ..
            } if f == formula => *mol,
            _ => 0.0,
        })
        .sum()
}

/// The free lime (mol) of a quicklime lot.
fn free_lime_mol(lot: &Lot) -> f64 {
    lot.components
        .iter()
        .map(|c| match c {
            Component::Phase {
                species: Species::Lime,
                mol,
            } => *mol,
            Component::Chemical { formula, mol, .. } if formula == "CaO" => *mol,
            _ => 0.0,
        })
        .sum()
}

/// The element amounts (mol, and `unresolved:` kg) of a lot.
fn balance(lot: &Lot) -> Result<BTreeMap<String, f64>> {
    let mut out: BTreeMap<String, f64> = BTreeMap::new();
    for (e, n) in lot.element_mol(elements()?).map_err(error)? {
        *out.entry(e).or_default() += n;
    }
    for (r, kg) in lot.unresolved_kg() {
        *out.entry(format!("unresolved:{r}")).or_default() += kg;
    }
    Ok(out)
}

fn add_balance(into: &mut BTreeMap<String, f64>, lot: &Lot, sign: f64) -> Result<()> {
    for (k, v) in balance(lot)? {
        *into.entry(k).or_default() += sign * v;
    }
    Ok(())
}

/// A lot of what is left (element amounts); a hair below zero is rounding, more
/// is an error.
pub(super) fn rest_lot(origin: &str, rest: &BTreeMap<String, f64>) -> Result<Option<Lot>> {
    let mut elements_mol = BTreeMap::new();
    let mut components = Vec::new();
    for (key, n) in rest {
        let scale = 1.0_f64.max(n.abs());
        if *n < -1e-9 * scale {
            return Err(error(format!("resin works {origin}: {key} {n} below zero")));
        }
        if *n <= 0.0 {
            continue;
        }
        match key.strip_prefix("unresolved:") {
            Some(label) => components.push(Component::Unresolved {
                record: label.to_owned(),
                mass_kg: *n,
            }),
            None => {
                elements_mol.insert(key.clone(), *n);
            }
        }
    }
    if let Some(matrix) =
        dye::element_matrix("material.merchant_chemical", &elements_mol, elements()?)
            .map_err(error)?
    {
        components.push(matrix);
    }
    Ok((!components.is_empty()).then(|| Lot::new(MATERIAL_MIX, origin, components)))
}

impl RegionalIndustry {
    /// What the warehouse can give toward `need` (kg of pure chemical by code).
    pub(super) fn plan_own_reagents(
        &self,
        need: &[(&'static str, f64)],
        road: &mut Haul,
        region: &Region,
        to: Position,
    ) -> Result<OwnReagents> {
        let kg_of = |code: &str| {
            need.iter()
                .find(|(c, _)| *c == code)
                .map_or(0.0, |(_, kg)| *kg)
        };
        let (m_naoh, m_na2co3, m_cao, m_h2o) = (
            molar_kg("NaOH")?,
            molar_kg("Na2CO3")?,
            molar_kg("CaO")?,
            molar_kg("H2O")?,
        );
        let mut own = OwnReagents::default();

        // Oil of vitriol: the chambers' acid.
        let h2so4_kg = kg_of(SULFURIC_ACID);
        if h2so4_kg > 0.0 {
            let draw = self.plan_acid_draw(h2so4_kg, road, region, to)?;
            if draw.h2so4_kg > 0.0 {
                own.freight += draw.freight;
                own.covered
                    .insert(SULFURIC_ACID, draw.h2so4_kg.min(h2so4_kg));
                own.acid = Some(draw);
            }
        }

        // Caustic soda: the warehouse's, then the works' own from soda ash and
        // quicklime.
        let naoh_kg = kg_of(CAUSTIC_SODA_REAGENT);
        let mut naoh_covered = 0.0;
        if naoh_kg > 0.0 {
            let take = self.caustic_for(naoh_kg, road, region, to)?;
            own.freight += take.parts.iter().map(|(_, p)| p.freight).sum::<f64>();
            naoh_covered = take.naoh_kg.min(naoh_kg);
            own.caustic = take.parts;
        }
        let rest_naoh_mol = (naoh_kg - naoh_covered) / m_naoh;
        let mut react_mol = 0.0;
        let share = self.quicklime_free_lime_share()?;
        if rest_naoh_mol > SETTLED * naoh_kg / m_naoh && share > 0.0 {
            let want = rest_naoh_mol / 2.0;
            let lime = self.plan_item(road, region, QUICKLIME, want * m_cao / share, to)?;
            react_mol = (lime.kg * share / m_cao).min(want);
        }

        // Soda ash: what is taken directly and what is causticized, in one draw.
        let soda_kg = kg_of(SODA_ASH);
        let soda_want_kg = soda_kg + react_mol * m_na2co3;
        if soda_want_kg > 0.0 {
            let (draw, got_kg) =
                self.soda_draw_by_na2co3(soda_want_kg, soap::soap_soda_lot, road, region, to)?;
            if got_kg > 0.0 {
                let direct_kg = got_kg.min(soda_kg);
                own.direct_soda_mol = direct_kg / m_na2co3;
                react_mol = react_mol.min((got_kg - direct_kg) / m_na2co3);
                if direct_kg > 0.0 {
                    own.covered.insert(SODA_ASH, direct_kg);
                }
                own.freight += draw.freight(1.0);
                own.soda = Some(draw);
            } else {
                react_mol = 0.0;
            }
        } else {
            react_mol = 0.0;
        }
        if react_mol > 0.0 {
            let lime = self.plan_item(
                road,
                region,
                QUICKLIME,
                react_mol * m_cao / share * (1.0 + SETTLED),
                to,
            )?;
            react_mol = react_mol.min(lime.kg * share / m_cao);
            own.freight += lime.freight;
            own.quicklime = Some(lime);
            own.causticize_mol = react_mol;
            own.water_kg = react_mol * m_h2o;
            naoh_covered += 2.0 * react_mol * m_naoh;
        }
        if naoh_covered > 0.0 {
            own.covered
                .insert(CAUSTIC_SODA_REAGENT, naoh_covered.min(naoh_kg));
        }

        // Slaked lime.
        let slaked_kg = kg_of(SLAKED_LIME);
        if slaked_kg > 0.0
            && let Some(lot) = self.works_store.get(SLAKED_LIME_ITEM)
        {
            let per_kg = formula_mol(lot, "Ca(OH)2") * molar_kg("Ca(OH)2")? / lot_kg(lot)?;
            if per_kg > 0.0 {
                let plan = self.plan_item(
                    road,
                    region,
                    SLAKED_LIME_ITEM,
                    slaked_kg / per_kg * (1.0 + SETTLED),
                    to,
                )?;
                if plan.kg > 0.0 {
                    own.freight += plan.freight;
                    own.covered
                        .insert(SLAKED_LIME, (plan.kg * per_kg).min(slaked_kg));
                    own.slaked = Some(plan);
                }
            }
        }

        // Bleaching powder (by CaCl2O.H2O).
        let bleach_kg = kg_of(BLEACHING_POWDER_REAGENT);
        if bleach_kg > 0.0
            && let Some(lot) = self.works_store.get(BLEACHING_POWDER)
        {
            let per_kg = formula_mol(lot, "CaCl2O.H2O") * molar_kg("CaCl2O.H2O")? / lot_kg(lot)?;
            if per_kg > 0.0 {
                let plan = self.plan_item(
                    road,
                    region,
                    BLEACHING_POWDER,
                    bleach_kg / per_kg * (1.0 + SETTLED),
                    to,
                )?;
                if plan.kg > 0.0 {
                    own.freight += plan.freight;
                    own.covered
                        .insert(BLEACHING_POWDER_REAGENT, (plan.kg * per_kg).min(bleach_kg));
                    own.bleach = Some(plan);
                }
            }
        }

        // Liquid ammonia (by NH3).
        let nh3_kg = kg_of(AMMONIA_REAGENT);
        if nh3_kg > 0.0
            && let Some(lot) = self.works_store.get(LIQUID_AMMONIA)
        {
            let per_kg = formula_mol(lot, "NH3") * molar_kg("NH3")? / lot_kg(lot)?;
            if per_kg > 0.0 {
                let plan = self.plan_item(
                    road,
                    region,
                    LIQUID_AMMONIA,
                    nh3_kg / per_kg * (1.0 + SETTLED),
                    to,
                )?;
                if plan.kg > 0.0 {
                    own.freight += plan.freight;
                    own.covered
                        .insert(AMMONIA_REAGENT, (plan.kg * per_kg).min(nh3_kg));
                    own.ammonia = Some(plan);
                }
            }
        }

        // Crude glycerin (by C3H8O3).
        let glyc_kg = kg_of(GLYCERIN_REAGENT);
        if glyc_kg > 0.0
            && let Some(lot) = self.works_store.get(GLYCERIN)
        {
            let per_kg = formula_mol(lot, "C3H8O3") * molar_kg("C3H8O3")? / lot_kg(lot)?;
            if per_kg > 0.0 {
                let plan = self.plan_item(
                    road,
                    region,
                    GLYCERIN,
                    glyc_kg / per_kg * (1.0 + SETTLED),
                    to,
                )?;
                if plan.kg > 0.0 {
                    own.freight += plan.freight;
                    own.covered
                        .insert(GLYCERIN_REAGENT, (plan.kg * per_kg).min(glyc_kg));
                    own.glycerin = Some(plan);
                }
            }
        }

        // Mined limestone (by CaCO3).
        let lime_stone_kg = kg_of(LIMESTONE_REAGENT);
        if lime_stone_kg > 0.0 && !self.furnace_lots(LIMESTONE_MATERIAL).is_empty() {
            let probe = self.draw(LIMESTONE_MATERIAL, lime_stone_kg, road, region, to)?;
            let share = match &probe.lot {
                Some(lot) => {
                    let caco3 = lot
                        .components
                        .iter()
                        .map(|c| match c {
                            Component::Phase {
                                species: Species::Calcite,
                                mol,
                            } => *mol,
                            Component::Chemical { formula, mol, .. } if formula == "CaCO3" => *mol,
                            _ => 0.0,
                        })
                        .sum::<f64>();
                    caco3 * molar_kg("CaCO3")? / lot_kg(lot)?.max(1e-12)
                }
                None => 0.0,
            };
            if share > 0.0 {
                let draw = self.draw(
                    LIMESTONE_MATERIAL,
                    lime_stone_kg / share * (1.0 + SETTLED),
                    road,
                    region,
                    to,
                )?;
                if draw.kg > 0.0 {
                    own.freight += draw.freight(1.0);
                    own.covered
                        .insert(LIMESTONE_REAGENT, (draw.kg * share).min(lime_stone_kg));
                    own.limestone = Some(draw);
                }
            }
        }

        // Depot elemental sulfur (at the city warehouse).
        let sulfur_kg = kg_of(SULFUR_REAGENT);
        if sulfur_kg > 0.0 {
            let depot_kg = self.depot_sulfur_kg()?.min(sulfur_kg);
            if depot_kg > 0.0 {
                let city = road.city;
                if let Some(rate) = road.per_kg(region, city, to)? {
                    own.freight += depot_kg * rate;
                    own.depot_sulfur_kg = depot_kg;
                    own.covered.insert(SULFUR_REAGENT, depot_kg);
                }
            }
        }
        Ok(own)
    }

    /// Take what `plan_own_reagents` planned (`need` is the day's total, kg of
    /// pure chemical by code): the pure chemicals as a lot of the day's feeds, the
    /// rest to the river and the dump.
    pub(super) fn take_own_reagents(
        &mut self,
        works: &Works,
        own: &OwnReagents,
        need: &[(&'static str, f64)],
        day: u64,
    ) -> Result<OwnTaken> {
        let kg_of = |code: &str| {
            need.iter()
                .find(|(c, _)| *c == code)
                .map_or(0.0, |(_, kg)| *kg)
        };
        let mut taken = OwnTaken::default();
        let mut pure: Vec<Component> = Vec::new();
        // What is left of the lots: liquor to the river, solids to the dump.
        let mut river: BTreeMap<String, f64> = BTreeMap::new();
        let mut dump: BTreeMap<String, f64> = BTreeMap::new();
        let mol_of =
            |lot_kg: f64, formula: &str| -> Result<f64> { Ok(lot_kg / molar_kg(formula)?) };

        // Oil of vitriol.
        if let Some(draw) = &own.acid {
            let stock = self.take_acid_draw(draw)?;
            let lot = acid_lot_from_stock(&stock)?;
            self.works_account.inputs.add_lot(&lot)?;
            let (h2so4_kg, _, _) = split_acid(&lot)?;
            let used = h2so4_kg.min(kg_of(SULFURIC_ACID));
            let comp = pure_chemical("H2SO4", "l", mol_of(used, "H2SO4")?);
            add_balance(&mut river, &lot, 1.0)?;
            add_balance(
                &mut river,
                &Lot::new(MATERIAL_MIX, "own", vec![comp.clone()]),
                -1.0,
            )?;
            pure.push(comp);
            taken.used_kg.insert(SULFURIC_ACID.into(), used);
        }

        // The warehouse's caustic soda.
        if !own.caustic.is_empty() {
            let mut lots = Vec::new();
            for (item, plan) in &own.caustic {
                lots.push(
                    self.store_take_parts(item, &plan.parts)?
                        .ok_or_else(|| error("resin works caustic soda"))?,
                );
            }
            let bought = soap::bought_caustic(&lots)?;
            let used = bought.naoh_kg.min(kg_of(CAUSTIC_SODA_REAGENT));
            let comp = pure_chemical("NaOH", "aq", mol_of(used, "NaOH")?);
            for lot in &lots {
                add_balance(&mut river, lot, 1.0)?;
            }
            add_balance(
                &mut river,
                &Lot::new(MATERIAL_MIX, "own", vec![comp.clone()]),
                -1.0,
            )?;
            pure.push(comp);
            *taken
                .used_kg
                .entry(CAUSTIC_SODA_REAGENT.into())
                .or_default() += used;
        }

        // Soda ash, directly and causticized.
        if let Some(draw) = &own.soda {
            let lot = soap::or_nothing(
                self.take_soap_soda(draw, 1.0)?,
                draw.kg,
                MATERIAL_SODA_ASH,
                "resin works soda ash",
            )?;
            self.works_account.inputs.add_lot(&lot)?;
            let held_mol = formula_mol(&lot, "Na2CO3");
            let direct_mol = own.direct_soda_mol.min(held_mol);
            let react_mol = own.causticize_mol.min(held_mol - direct_mol).max(0.0);
            add_balance(&mut dump, &lot, 1.0)?;
            if direct_mol > 0.0 {
                let comp = pure_chemical("Na2CO3", "s", direct_mol);
                add_balance(
                    &mut dump,
                    &Lot::new(MATERIAL_MIX, "own", vec![comp.clone()]),
                    -1.0,
                )?;
                pure.push(comp);
                taken
                    .used_kg
                    .insert(SODA_ASH.into(), direct_mol * molar_kg("Na2CO3")?);
            }
            if let Some(plan) = &own.quicklime
                && react_mol > 0.0
            {
                let lime = self
                    .store_take_parts(QUICKLIME, &plan.parts)?
                    .ok_or_else(|| error("resin works quicklime"))?;
                let react = react_mol.min(free_lime_mol(&lime));
                add_balance(&mut dump, &lime, 1.0)?;
                // Na2CO3 + CaO + H2O -> 2 NaOH + CaCO3: the water is the river's,
                // the NaOH is a feed, the chalk stays in the mud.
                let water = Lot::new(
                    MATERIAL_MIX,
                    "river",
                    vec![pure_chemical("H2O", "l", react)],
                );
                add_balance(&mut dump, &water, 1.0)?;
                let comp = pure_chemical("NaOH", "aq", 2.0 * react);
                add_balance(
                    &mut dump,
                    &Lot::new(MATERIAL_MIX, "own", vec![comp.clone()]),
                    -1.0,
                )?;
                pure.push(comp);
                taken.slaking_kg = react * molar_kg("H2O")?;
                *taken
                    .used_kg
                    .entry(CAUSTIC_SODA_REAGENT.into())
                    .or_default() += 2.0 * react * molar_kg("NaOH")?;
            }
        }

        // The warehouse's slaked lime.
        if let Some(plan) = &own.slaked {
            let lot = self
                .store_take_parts(SLAKED_LIME_ITEM, &plan.parts)?
                .ok_or_else(|| error("resin works slaked lime"))?;
            let used =
                (formula_mol(&lot, "Ca(OH)2") * molar_kg("Ca(OH)2")?).min(kg_of(SLAKED_LIME));
            let comp = pure_chemical("Ca(OH)2", "s", mol_of(used, "Ca(OH)2")?);
            add_balance(&mut dump, &lot, 1.0)?;
            add_balance(
                &mut dump,
                &Lot::new(MATERIAL_MIX, "own", vec![comp.clone()]),
                -1.0,
            )?;
            pure.push(comp);
            taken.used_kg.insert(SLAKED_LIME.into(), used);
        }

        // The warehouse's bleaching powder.
        if let Some(plan) = &own.bleach {
            let lot = self
                .store_take_parts(BLEACHING_POWDER, &plan.parts)?
                .ok_or_else(|| error("cellulose works bleaching powder"))?;
            let used = (formula_mol(&lot, "CaCl2O.H2O") * molar_kg("CaCl2O.H2O")?)
                .min(kg_of(BLEACHING_POWDER_REAGENT));
            let comp = pure_chemical("CaCl2O.H2O", "s", mol_of(used, "CaCl2O.H2O")?);
            add_balance(&mut dump, &lot, 1.0)?;
            add_balance(
                &mut dump,
                &Lot::new(MATERIAL_MIX, "own", vec![comp.clone()]),
                -1.0,
            )?;
            pure.push(comp);
            taken.used_kg.insert(BLEACHING_POWDER_REAGENT.into(), used);
        }

        // The warehouse's liquid ammonia.
        if let Some(plan) = &own.ammonia {
            let lot = self
                .store_take_parts(LIQUID_AMMONIA, &plan.parts)?
                .ok_or_else(|| error("cellulose works liquid ammonia"))?;
            let used = (formula_mol(&lot, "NH3") * molar_kg("NH3")?).min(kg_of(AMMONIA_REAGENT));
            let comp = pure_chemical("NH3", "aq", mol_of(used, "NH3")?);
            add_balance(&mut river, &lot, 1.0)?;
            add_balance(
                &mut river,
                &Lot::new(MATERIAL_MIX, "own", vec![comp.clone()]),
                -1.0,
            )?;
            pure.push(comp);
            taken.used_kg.insert(AMMONIA_REAGENT.into(), used);
        }

        // The warehouse's crude glycerin.
        if let Some(plan) = &own.glycerin {
            let lot = self
                .store_take_parts(GLYCERIN, &plan.parts)?
                .ok_or_else(|| error("cellulose works glycerin"))?;
            let used =
                (formula_mol(&lot, "C3H8O3") * molar_kg("C3H8O3")?).min(kg_of(GLYCERIN_REAGENT));
            let comp = pure_chemical("C3H8O3", "l", mol_of(used, "C3H8O3")?);
            add_balance(&mut river, &lot, 1.0)?;
            add_balance(
                &mut river,
                &Lot::new(MATERIAL_MIX, "own", vec![comp.clone()]),
                -1.0,
            )?;
            pure.push(comp);
            taken.used_kg.insert(GLYCERIN_REAGENT.into(), used);
        }

        // Mined limestone from regional lots.
        if let Some(draw) = &own.limestone
            && let Some(lot) = self.take_draw(draw, 1.0)?
        {
            self.works_account.inputs.add_lot(&lot)?;
            let caco3_mol = lot
                .components
                .iter()
                .map(|c| match c {
                    Component::Phase {
                        species: Species::Calcite,
                        mol,
                    } => *mol,
                    Component::Chemical { formula, mol, .. } if formula == "CaCO3" => *mol,
                    _ => 0.0,
                })
                .sum::<f64>();
            let used = (caco3_mol * molar_kg("CaCO3")?).min(kg_of(LIMESTONE_REAGENT));
            let comp = pure_chemical("CaCO3", "s", mol_of(used, "CaCO3")?);
            add_balance(&mut dump, &lot, 1.0)?;
            add_balance(
                &mut dump,
                &Lot::new(MATERIAL_MIX, "own", vec![comp.clone()]),
                -1.0,
            )?;
            pure.push(comp);
            taken.used_kg.insert(LIMESTONE_REAGENT.into(), used);
        }

        // Depot elemental sulfur.
        if own.depot_sulfur_kg > 0.0 {
            let taken_kg = self.take_depot_sulfur(own.depot_sulfur_kg)?;
            if taken_kg > 0.0 {
                let comp = pure_chemical("S", "s", mol_of(taken_kg, "S")?);
                let lot = Lot::new(MATERIAL_MIX, "depot-sulfur", vec![comp.clone()]);
                self.works_account.inputs.add_lot(&lot)?;
                pure.push(comp);
                taken.used_kg.insert(SULFUR_REAGENT.into(), taken_kg);
            }
        }

        if let Some(lot) = rest_lot("resin-reagent-liquor", &river)? {
            self.release_lot(
                works.id,
                "resin-reagent-liquor",
                ReleaseTo::River,
                works.position,
                lot,
                day,
            )?;
        }
        if let Some(lot) = rest_lot("resin-reagent-solids", &dump)? {
            self.release_lot(
                works.id,
                "resin-reagent-solids",
                ReleaseTo::Land,
                works.position,
                lot,
                day,
            )?;
        }
        if !pure.is_empty() {
            taken.pure = Some(Lot::new(MATERIAL_MIX, "own-reagents", pure));
        }
        Ok(taken)
    }
}
