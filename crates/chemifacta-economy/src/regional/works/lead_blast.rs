//! MET3a-2 (docs/process/MET3a-2.md): the lead blast furnace works
//! (溶鉱炉). Each working day it smelts the day's galena ore from the
//! warehouse with an iron flux (the warehouse's iron ore, as the iron furnace
//! takes it), limestone and coke, in the operating-value model of the core
//! (`chemifacta_core::metallurgy::lead_smelt`). The fluxes are the lots the
//! warehouse really holds, with their gangue and clay: nothing is idealised to
//! a pure reagent, and the gangue of the ore and the rock of the fluxes go to
//! the slag. The slag composition is a result, reported in the record against
//! the printed ranges, never fitted.
//!
//! MET3a-2.1: the slag must be the source's. The works' iron flux is the
//! warehouse's iron ore or the kept pyrites cinder (burnt pyrite, Hofman 1918
//! pp. 202, 341, 343); the flux ratios are the works' setting, by default
//! *calculated* from the analysed compositions of the charge (the source's
//! slag calculation, Britannica 11th "Lead"; `lead_smelt::flux_plan`), and a
//! day whose charge would make a slag outside the printed ranges smelts
//! nothing: the ore, fluxes and coke stay in the warehouse and the reason is
//! the works' record.
//!
//! The bullion goes to the warehouse (its silver stays in the lot, not paid
//! for); the slag goes to land; the dust and matte, counted together, to the
//! air [simplification: the matte is not separated from the flue dust, which
//! errs on the side of more lead in the air]; the top gas is burned at the
//! throat (the iron furnace's rule) and its SO2, CO2 and steam go to the stack.
//! No heat is evaluated.

use super::*;
use chemifacta_core::metallurgy::lead::{BULLION_RECORD, DUST_RECORD};
use chemifacta_core::metallurgy::lead_smelt::{
    FluxError, SLAG_RECORD, SmeltValues, coke_kg, flux_plan, slag_in_range, smelt,
};

/// What iron-bearing flux the works charges.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IronFlux {
    /// The warehouse's iron ore (hematite ironstone), with its gangue.
    #[default]
    IronOre,
    /// The kept pyrites cinder of the lead chambers (the sulfuric acid works'
    /// roaster residue): iron(III) oxide with unburnt pyrite.
    Cinder,
}

/// How the flux ratios are set.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FluxRatios {
    /// Calculated each day from the analysed compositions of the charge
    /// (`lead_smelt::flux_plan`): the slag at the middle of the printed ranges.
    #[default]
    Calculated,
    /// The player's ratios, kg of the iron flux and of limestone per kg of
    /// ore. The day still smelts only when the slag is within the ranges.
    Fixed {
        iron_flux_kg_per_kg_ore: f64,
        limestone_kg_per_kg_ore: f64,
    },
}

fn is_default<T: Default + PartialEq>(v: &T) -> bool {
    *v == T::default()
}

/// The works' settings and the slag of the last charge examined.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LeadBlastState {
    #[serde(default, skip_serializing_if = "is_default")]
    pub iron_flux: IronFlux,
    #[serde(default, skip_serializing_if = "is_default")]
    pub ratios: FluxRatios,
    /// The slag of the last charge examined (made, or refused as out of the
    /// printed ranges) or, when the ratios could not be calculated, of the
    /// nearest calculable charge.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub last_slag: Vec<LeadSlagCheck>,
}

/// One printed slag range against the day's slag.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LeadSlagCheck {
    pub oxide: String,
    pub fraction: f64,
    pub min: f64,
    pub max: f64,
    pub within: bool,
}

/// What a lead blast furnace made on its last working day.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LeadBlastRecord {
    /// Galena ore, iron flux, limestone and coke charged, kg.
    pub ore_kg: f64,
    pub iron_flux_kg: f64,
    pub limestone_kg: f64,
    pub coke_kg: f64,
    pub lead_in_kg: f64,
    pub silver_in_kg: f64,
    /// Bullion made, kg, the lead in it and the silver in it, kg.
    pub bullion_kg: f64,
    pub lead_in_bullion_kg: f64,
    pub silver_in_bullion_kg: f64,
    /// Slag to land, kg.
    pub slag_kg: f64,
    /// Dust and matte to the air, kg.
    pub dust_kg: f64,
    /// SO2 at the stack, kg.
    pub so2_kg: f64,
    pub lead_recovery: f64,
    pub silver_recovery: f64,
    /// The slag against the printed ranges (all within on a day that smelts).
    pub slag_checks: Vec<LeadSlagCheck>,
    /// MET3a-2.1: the iron flux charged, the ratios of the day (kg per kg of
    /// ore) and whether the works calculated them.
    #[serde(default)]
    pub iron_flux_kind: IronFlux,
    #[serde(default)]
    pub iron_flux_kg_per_kg_ore: f64,
    #[serde(default)]
    pub limestone_kg_per_kg_ore: f64,
    #[serde(default)]
    pub ratios_calculated: bool,
}

/// The flux amounts of a day (kg of iron flux, kg of limestone, whether
/// calculated), or why the day cannot start with the slag it would make.
type FluxAmounts = std::result::Result<(f64, f64, bool), (WorksReason, Vec<LeadSlagCheck>)>;

/// The iron flux a day would charge.
pub(super) struct IronSource {
    pub(super) lot: Option<Lot>,
    pub(super) kg: f64,
    pub(super) freight: f64,
    /// The warehouse draw (iron ore); None for the cinder.
    pub(super) ore: Option<Draw>,
    /// µg of cinder to issue (0 for iron ore).
    pub(super) cinder_ug: u128,
}

fn smelt_values() -> Result<&'static SmeltValues> {
    static V: OnceLock<std::result::Result<SmeltValues, String>> = OnceLock::new();
    V.get_or_init(|| SmeltValues::bundled().map_err(|e| e.to_string()))
        .as_ref()
        .map_err(|e| error(e.clone()))
}

impl RegionalIndustry {
    /// Galena ore in the region (the day can start).
    pub(super) fn lead_blast_ready(&self) -> Result<std::result::Result<(), WorksReason>> {
        if self.furnace_lots(ORE_GALENA).is_empty() {
            return Ok(Err(WorksReason::NoOre));
        }
        Ok(Ok(()))
    }

    /// MET3a-2.1: the iron flux: up to `kg` of the warehouse's iron ore, or
    /// of the kept cinder (which lies in the depot: no haul is charged).
    pub(super) fn lead_iron_source(
        &self,
        kind: IronFlux,
        kg: f64,
        at: &mut Today<'_>,
        to: Position,
    ) -> Result<IronSource> {
        match kind {
            IronFlux::IronOre => {
                let draw = self.draw(ORE_MATERIAL, kg, at.road, at.region, to)?;
                Ok(IronSource {
                    lot: draw.lot.clone(),
                    kg: draw.kg,
                    freight: draw.freight(1.0),
                    ore: Some(draw),
                    cinder_ug: 0,
                })
            }
            IronFlux::Cinder => {
                let want = (kg.max(0.0) * 1e9).floor() as u128;
                let take = want.min(self.cinder_micrograms()?);
                let lot = if take > 0 {
                    self.preview_cinder_lot(take)?
                } else {
                    None
                };
                Ok(IronSource {
                    kg: if lot.is_some() {
                        take as f64 / 1e9
                    } else {
                        0.0
                    },
                    lot,
                    freight: 0.0,
                    ore: None,
                    cinder_ug: take,
                })
            }
        }
    }

    /// MET3a-2.1: a drawn lot as analysed: a mine's lot as its deposit's
    /// sample analyses report it (None when the deposit was not analysed
    /// completely), a lot received from another region as its recorded
    /// composition. Scaled to the drawn mass.
    pub(super) fn analysed_draw(&self, draw: &Draw, region: &Region) -> Result<Option<Lot>> {
        let e = elements()?;
        let mut out: Option<Lot> = None;
        for (key, ug, _) in &draw.parts {
            let one = match key {
                LotKey::Mine(id) => {
                    let Some(mine) = self.mines.get(id) else {
                        return Ok(None);
                    };
                    match super::super::mine::analysed_ore_lot(region, mine.deposit)? {
                        Some(lot) => lot,
                        None => return Ok(None),
                    }
                }
                LotKey::Received(_) => match self.warehouse_lot(key) {
                    Some(yard) => yard.lot.clone(),
                    None => return Ok(None),
                },
                LotKey::Seam(..) => return Ok(None),
            };
            let mass = one.mass_kg(e).map_err(error)?;
            if mass.is_nan() || mass <= 0.0 {
                return Ok(None);
            }
            let part = one.scaled((*ug as f64 / 1e9) / mass);
            out = Some(match out {
                Some(held) => held.merged(&part).map_err(error)?,
                None => part,
            });
        }
        Ok(out)
    }

    /// MET3a-2.1: the flux amounts of a day, kg of the iron flux and of
    /// limestone, by the works' setting: its fixed ratios, or the slag
    /// calculation on the analysed compositions of the lots the day would
    /// draw (the draw and the calculation are repeated until the lots the
    /// amounts bring are the lots the calculation used).
    fn lead_flux_amounts(
        &self,
        state: &LeadBlastState,
        values: &SmeltValues,
        ore: &Draw,
        at: &mut Today<'_>,
        to: Position,
    ) -> Result<FluxAmounts> {
        let e = elements()?;
        if let FluxRatios::Fixed {
            iron_flux_kg_per_kg_ore: x,
            limestone_kg_per_kg_ore: y,
        } = state.ratios
        {
            return Ok(Ok((ore.kg * x, ore.kg * y, false)));
        }
        let Some(coke) = self.works_store.get(COKE) else {
            return Ok(Err((WorksReason::NoFuel, Vec::new())));
        };
        let coke = coke.clone();
        let ore_analysed = self.analysed_draw(ore, at.region)?;
        // The first probe: as much of each flux as of ore (at least a share
        // of it, so that the lots to analyse exist).
        let floor = ore.kg * 0.05;
        let mut want = (ore.kg, ore.kg);
        for _ in 0..4 {
            let iron = self.lead_iron_source(state.iron_flux, want.0.max(floor), at, to)?;
            let lime = self.draw(
                LIMESTONE_MATERIAL,
                want.1.max(floor),
                at.road,
                at.region,
                to,
            )?;
            if iron.lot.is_none() {
                return Ok(Err((WorksReason::NoIronFlux, Vec::new())));
            }
            if lime.lot.is_none() {
                return Ok(Err((WorksReason::NoLimestone, Vec::new())));
            }
            // The cinder's composition is the record of the lead chamber
            // that made it; the iron ore's is its deposit's analysis.
            let iron_analysed = match state.iron_flux {
                IronFlux::Cinder => iron.lot.clone(),
                IronFlux::IronOre => match &iron.ore {
                    Some(d) => self.analysed_draw(d, at.region)?,
                    None => None,
                },
            };
            let lime_analysed = self.analysed_draw(&lime, at.region)?;
            match flux_plan(
                ore_analysed.as_ref(),
                iron_analysed.as_ref(),
                lime_analysed.as_ref(),
                Some(&coke),
                values,
                e,
            ) {
                Ok(plan) => {
                    let next = (
                        ore.kg * plan.iron_flux_kg_per_kg_ore,
                        ore.kg * plan.limestone_kg_per_kg_ore,
                    );
                    let settled = (next.0 - want.0).abs() <= 1e-9 * (1.0 + next.0)
                        && (next.1 - want.1).abs() <= 1e-9 * (1.0 + next.1);
                    want = next;
                    if settled {
                        break;
                    }
                }
                Err(FluxError::NotAnalysed(_)) => {
                    return Ok(Err((WorksReason::FluxNotAnalysed, Vec::new())));
                }
                Err(FluxError::OutOfReach(nearest)) => {
                    let note = nearest
                        .slag_checks
                        .iter()
                        .map(|c| LeadSlagCheck {
                            oxide: c.oxide.to_owned(),
                            fraction: c.fraction,
                            min: c.min,
                            max: c.max,
                            within: c.within,
                        })
                        .collect();
                    return Ok(Err((WorksReason::FluxOutOfReach, note)));
                }
                Err(FluxError::Model(_)) => {
                    return Ok(Err((WorksReason::FurnaceOutOfRange, Vec::new())));
                }
            }
        }
        Ok(Ok((want.0, want.1, true)))
    }

    /// One working day of a lead blast furnace.
    pub(super) fn lead_blast_day(
        &mut self,
        _settings: &WorksSettings,
        works: &mut Works,
        day: u64,
        emissions: &mut Vec<chemifacta_environment::Emission>,
        mut at: Today<'_>,
    ) -> Result<std::result::Result<(WorksRecord, u64), WorksReason>> {
        let e = elements()?;
        let values = smelt_values()?;
        let state = works.lead_blast.clone().unwrap_or_default();
        let rate_kg = works.grams_per_day as f64 / 1000.0;
        let ore = self.draw(ORE_GALENA, rate_kg, at.road, at.region, works.position)?;
        let Some(ore_lot) = ore.lot.clone() else {
            return Ok(Err(WorksReason::NoOre));
        };
        let lead_mol = ore_lot
            .element_mol(e)
            .map_err(error)?
            .get("Pb")
            .copied()
            .unwrap_or(0.0);
        if lead_mol <= 0.0 {
            return Ok(Err(WorksReason::NoOre));
        }
        // The fluxes: whole lots of the warehouse's iron flux and limestone,
        // in the amounts of the works' ratios (set, or calculated from the
        // analysed compositions).
        let (want_iron, want_lime, calculated) =
            match self.lead_flux_amounts(&state, values, &ore, &mut at, works.position)? {
                Ok(amounts) => amounts,
                Err((reason, note)) => {
                    if let Some(s) = works.lead_blast.as_mut()
                        && !note.is_empty()
                    {
                        s.last_slag = note;
                    }
                    return Ok(Err(reason));
                }
            };
        let iron = self.lead_iron_source(state.iron_flux, want_iron, &mut at, works.position)?;
        if want_iron > 0.0 && (iron.lot.is_none() || iron.kg < want_iron * (1.0 - 1e-9)) {
            return Ok(Err(WorksReason::NoIronFlux));
        }
        let lime = self.draw(
            LIMESTONE_MATERIAL,
            want_lime,
            at.road,
            at.region,
            works.position,
        )?;
        if want_lime > 0.0 && (lime.lot.is_none() || lime.kg < want_lime * (1.0 - 1e-9)) {
            return Ok(Err(WorksReason::NoLimestone));
        }
        // The coke: the sourced share of the whole charge, from the warehouse.
        let charge_kg = ore.kg + iron.kg + lime.kg;
        let coke_req = coke_kg(charge_kg, values);
        let coke_plan = self.plan_item(at.road, at.region, COKE, coke_req, works.position)?;
        if coke_plan.kg + 1e-9 < coke_req {
            return Ok(Err(WorksReason::NoFuel));
        }
        // The slag of this charge, before anything leaves the warehouse: the
        // source's slags lie in the printed ranges; a charge outside them
        // does not melt as they do, and is not smelted.
        let empty = |origin: &str| Lot::new("material.none", origin, Vec::new());
        let coke_prev = self
            .dry_store_take(COKE, coke_req)?
            .ok_or_else(|| error("lead blast furnace coke"))?;
        let preview = match smelt(
            &ore_lot,
            iron.lot.as_ref().unwrap_or(&empty("none")),
            lime.lot.as_ref().unwrap_or(&empty("none")),
            &coke_prev,
            values,
            e,
        ) {
            Ok(r) => r,
            Err(_) => return Ok(Err(WorksReason::FurnaceOutOfRange)),
        };
        let slag_note: Vec<LeadSlagCheck> = preview
            .slag_checks
            .iter()
            .map(|c| LeadSlagCheck {
                oxide: c.oxide.to_owned(),
                fraction: c.fraction,
                min: c.min,
                max: c.max,
                within: c.within,
            })
            .collect();
        if let Some(s) = works.lead_blast.as_mut() {
            s.last_slag = slag_note;
        }
        if !slag_in_range(&preview.slag_checks) {
            return Ok(Err(WorksReason::SlagOutOfRange));
        }
        let freight =
            charge_value(ore.freight(1.0) + iron.freight + lime.freight(1.0) + coke_plan.freight)?;
        if freight > at.available {
            return Ok(Err(WorksReason::OperatingFunds));
        }

        let ore_taken = self
            .take_draw(&ore, 1.0)?
            .ok_or_else(|| error("lead blast furnace ore"))?;
        let iron_taken = match (&iron.lot, &iron.ore) {
            (Some(_), Some(draw)) => self
                .take_draw(draw, 1.0)?
                .ok_or_else(|| error("lead blast furnace iron flux"))?,
            (Some(_), None) => self.issue_cinder_micrograms(iron.cinder_ug)?,
            (None, _) => empty("none"),
        };
        let lime_taken = match &lime.lot {
            Some(_) => self
                .take_draw(&lime, 1.0)?
                .ok_or_else(|| error("lead blast furnace limestone"))?,
            None => empty("none"),
        };
        let coke_taken = self
            .store_take_parts(COKE, &coke_plan.parts)?
            .ok_or_else(|| error("lead blast furnace coke"))?;
        let result =
            smelt(&ore_taken, &iron_taken, &lime_taken, &coke_taken, values, e).map_err(error)?;
        let origin = format!("lead-blast-furnace-{}", works.id);

        // Accounts: ore and fluxes leave the regional account as issued lots;
        // the coke was already held; the blast air is drawn in.
        self.works_account.inputs.add_lot(&ore_taken)?;
        self.works_account.inputs.add_lot(&iron_taken)?;
        self.works_account.inputs.add_lot(&lime_taken)?;
        let mut air: BTreeMap<String, f64> = BTreeMap::from([
            ("O".to_owned(), 2.0 * result.air_o2_mol),
            ("N".to_owned(), 2.0 * result.air_o2_mol * 79.0 / 21.0),
        ]);
        // The top gas burns at the throat: its elements to the stack.
        let mut gas: BTreeMap<String, f64> = BTreeMap::new();
        for (formula, mol) in &result.gas_mol {
            let f = Formula::parse(formula, e).map_err(error)?;
            for (el, a) in f.composition() {
                *gas.entry(el.clone()).or_default() += f64::from(*a) * mol;
            }
        }
        let (flue, burn_air) = combustion(&gas)?;
        for (el, n) in burn_air {
            *air.entry(el).or_default() += n;
        }
        self.works_account.inputs.add_elements(&air);
        let so2_mol = result.gas_mol.get("SO2").copied().unwrap_or(0.0);
        self.emit_flue(works, "lead-blast-furnace-flue", flue, day, emissions)?;

        let mut bullion = result.bullion.clone();
        bullion.material = BULLION_RECORD.into();
        bullion.origin = origin.clone();
        let mut slag = result.slag.clone();
        slag.material = SLAG_RECORD.into();
        slag.origin = origin.clone();
        let mut dust = result.dust.clone();
        dust.material = DUST_RECORD.into();
        dust.origin = origin;
        let bullion_kg = lot_kg(&bullion)?;
        let slag_kg = lot_kg(&slag)?;
        let dust_kg = lot_kg(&dust)?;
        let lead_in_bullion_kg = element_kg_of(&bullion, "Pb", e)?;
        let silver_in_bullion_kg = element_kg_of(&bullion, "Ag", e)?;
        self.store_add_at(LEAD_BULLION, bullion, Some(works.position))?;
        self.release_lot(
            works.id,
            "lead-blast-furnace-slag",
            ReleaseTo::Land,
            works.position,
            slag,
            day,
        )?;
        if dust_kg > 0.0 {
            self.release_lot(
                works.id,
                "lead-blast-furnace-dust",
                ReleaseTo::Air,
                works.position,
                dust,
                day,
            )?;
        }

        let mut record = WorksRecord::empty(day);
        let ore_kg = lot_kg(&ore_taken)?;
        record.input_kg = ore_kg;
        if bullion_kg > 0.0 {
            record.outputs_kg.insert(LEAD_BULLION.into(), bullion_kg);
        }
        record.lead_blast = Some(LeadBlastRecord {
            ore_kg,
            iron_flux_kg: lot_kg(&iron_taken)?,
            limestone_kg: lot_kg(&lime_taken)?,
            coke_kg: lot_kg(&coke_taken)?,
            lead_in_kg: element_kg_of(&ore_taken, "Pb", e)?,
            silver_in_kg: element_kg_of(&ore_taken, "Ag", e)?,
            bullion_kg,
            lead_in_bullion_kg,
            silver_in_bullion_kg,
            slag_kg,
            dust_kg,
            so2_kg: so2_mol
                * chemifacta_core::metallurgy::lot::species_molar_mass_formula("SO2", e)
                    .map_err(error)?,
            lead_recovery: result.lead_recovery,
            silver_recovery: result.silver_recovery,
            slag_checks: result
                .slag_checks
                .iter()
                .map(|c| LeadSlagCheck {
                    oxide: c.oxide.to_owned(),
                    fraction: c.fraction,
                    min: c.min,
                    max: c.max,
                    within: c.within,
                })
                .collect(),
            iron_flux_kind: state.iron_flux,
            iron_flux_kg_per_kg_ore: if ore_kg > 0.0 {
                lot_kg(&iron_taken)? / ore_kg
            } else {
                0.0
            },
            limestone_kg_per_kg_ore: if ore_kg > 0.0 {
                lot_kg(&lime_taken)? / ore_kg
            } else {
                0.0
            },
            ratios_calculated: calculated,
        });
        Ok(Ok((record, freight)))
    }
}

/// Kg of one element in a lot.
fn element_kg_of(lot: &Lot, symbol: &str, e: &ElementTable) -> Result<f64> {
    let mol = lot.element_mol(e).map_err(error)?;
    let per_mol =
        chemifacta_core::metallurgy::lot::species_molar_mass_formula(symbol, e).map_err(error)?;
    Ok(mol.get(symbol).copied().unwrap_or(0.0) * per_mol)
}

impl RegionalIndustry {
    /// MET3a-2.1: a lead blast furnace's iron flux and flux ratios, from the
    /// next day. Fixed ratios must lie within the calculation's search bound
    /// (`flux_search_max_kg_per_kg_ore`).
    pub fn set_lead_blast_flux(
        &mut self,
        id: u64,
        iron_flux: IronFlux,
        ratios: FluxRatios,
    ) -> Result<()> {
        let max = smelt_values()?.flux_search_max_kg_per_kg_ore;
        if let FluxRatios::Fixed {
            iron_flux_kg_per_kg_ore: x,
            limestone_kg_per_kg_ore: y,
        } = ratios
        {
            let ok = |v: f64| v.is_finite() && (0.0..=max).contains(&v);
            if !(ok(x) && ok(y)) {
                return Err(refusal(WorksRefusal::InvalidFlux));
            }
        }
        let state = self
            .works_mut(id)?
            .lead_blast
            .as_mut()
            .ok_or_else(|| refusal(WorksRefusal::InvalidFlux))?;
        state.iron_flux = iron_flux;
        state.ratios = ratios;
        Ok(())
    }
}
