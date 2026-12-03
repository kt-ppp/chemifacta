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
//! The bullion goes to the warehouse (its silver stays in the lot, not paid
//! for); the slag goes to land; the dust and matte, counted together, to the
//! air [simplification: the matte is not separated from the flue dust, which
//! errs on the side of more lead in the air]; the top gas is burned at the
//! throat (the iron furnace's rule) and its SO2, CO2 and steam go to the stack.
//! The flux ratios are the works' settings [provisional]; no heat is
//! evaluated.

use super::*;
use chemifacta_core::metallurgy::lead::{BULLION_RECORD, DUST_RECORD};
use chemifacta_core::metallurgy::lead_smelt::{SLAG_RECORD, SmeltValues, coke_kg, smelt};

/// The works' flux ratios (data/economy/works.toml `[lead_blast_furnace]`):
/// kg of the warehouse's iron ore and of limestone per kg of galena ore
/// [provisional].
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LeadBlastSettings {
    pub iron_ore_kg_per_kg_ore: f64,
    pub limestone_kg_per_kg_ore: f64,
}

impl LeadBlastSettings {
    pub(super) fn validate(&self) -> Result<()> {
        let ok = |x: f64| x.is_finite() && (0.0..=5.0).contains(&x);
        ensure(
            ok(self.iron_ore_kg_per_kg_ore) && ok(self.limestone_kg_per_kg_ore),
            "invalid lead blast furnace settings",
        )
    }
}

/// The works' state: it carries none of its own (its charge is the
/// warehouse's), so its presence marks the kind.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LeadBlastState {}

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
    /// The slag against the printed ranges (a result, not a target).
    pub slag_checks: Vec<LeadSlagCheck>,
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

    /// One working day of a lead blast furnace.
    pub(super) fn lead_blast_day(
        &mut self,
        settings: &WorksSettings,
        works: &Works,
        day: u64,
        emissions: &mut Vec<chemifacta_environment::Emission>,
        at: Today<'_>,
    ) -> Result<std::result::Result<(WorksRecord, u64), WorksReason>> {
        let e = elements()?;
        let values = smelt_values()?;
        let s = &settings.lead_blast_furnace;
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
        // The fluxes: whole lots of the warehouse's iron ore and limestone.
        let want_iron = ore.kg * s.iron_ore_kg_per_kg_ore;
        let want_lime = ore.kg * s.limestone_kg_per_kg_ore;
        let iron = self.draw(ORE_MATERIAL, want_iron, at.road, at.region, works.position)?;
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
        let freight = charge_value(
            ore.freight(1.0) + iron.freight(1.0) + lime.freight(1.0) + coke_plan.freight,
        )?;
        if freight > at.available {
            return Ok(Err(WorksReason::OperatingFunds));
        }

        let ore_taken = self
            .take_draw(&ore, 1.0)?
            .ok_or_else(|| error("lead blast furnace ore"))?;
        let empty = |origin: &str| Lot::new("material.none", origin, Vec::new());
        let iron_taken = match &iron.lot {
            Some(_) => self
                .take_draw(&iron, 1.0)?
                .ok_or_else(|| error("lead blast furnace iron flux"))?,
            None => empty("none"),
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
        let result = smelt(
            &ore_taken,
            &iron_taken,
            &lime_taken,
            &coke_taken,
            values,
            e,
        )
        .map_err(error)?;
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
