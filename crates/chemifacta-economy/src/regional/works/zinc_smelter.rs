//! MET4 (docs/process/MET4.md): the zinc smelter (亜鉛の製錬所): roasting furnaces and
//! distillation furnaces of the Belgian kind.
//!
//! Each working day it takes the day's zinc blende ore from the warehouse's mine lots, roasts
//! it (the sulfur dioxide goes up the stack), mixes the roasted ore with the blue powder kept
//! from the day before and with reducing coal, and distils it
//! (`chemifacta_core::metallurgy::zinc`). The spelter goes to the warehouse; the blue powder is
//! kept for the next charge; the retort residue goes to land with the zinc taken up by the
//! retorts, as oxide; the gas of the retorts burns at the condensers' mouths, and the zinc
//! vapour that gets out burns with it to a fume of zinc oxide.
//!
//! The coal is the printed practice, not a heat balance: the roasting furnaces burn 20 to 23 %
//! of the raw ore (Oberhausen), and a Belgian furnace takes 700 kg of reducing coal and 2,000 kg
//! of heating coal to 1,300 kg of ore charged (Engis) [Ingalls 1903, OCR]. A day without all of
//! it does not start.
//!
//! [simplification] Dust of the roast, the broken retorts and the carbonaceous residue's
//! reworking are not modelled.

use super::*;
use chemifacta_core::metallurgy::zinc::{
    self, BLUE_POWDER_RECORD, RESIDUE_RECORD, SPELTER_RECORD, ZincAmounts, ZincRetortSettings,
    ZincRoastSettings, ZincThermo, ZincValues,
};
use std::sync::OnceLock;

/// The works' settings (data/economy/works.toml `[zinc_smelter]`).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ZincSmelterSettings {
    pub roast_k: f64,
    pub air_ratio: f64,
    pub roast_hold_s: f64,
    pub charge_k: f64,
    pub condenser_k: f64,
    pub distil_hold_s: f64,
    /// Coal of the roasting furnaces per kg of raw ore.
    pub roasting_coal_kg_per_kg_ore: f64,
    /// Reducing and heating coal per kg of roasted ore charged to the retorts.
    pub reducing_coal_kg_per_kg_charge: f64,
    pub heating_coal_kg_per_kg_charge: f64,
}

impl ZincSmelterSettings {
    pub fn roast(&self) -> ZincRoastSettings {
        ZincRoastSettings {
            furnace_k: self.roast_k,
            air_ratio: self.air_ratio,
            hold_s: self.roast_hold_s,
        }
    }

    pub fn retort(&self) -> ZincRetortSettings {
        ZincRetortSettings {
            charge_k: self.charge_k,
            condenser_k: self.condenser_k,
            hold_s: self.distil_hold_s,
        }
    }

    pub(super) fn validate(&self) -> Result<()> {
        let ratio = |x: f64| x.is_finite() && (0.0..=5.0).contains(&x);
        let v = values()?;
        let roast_ok = (v.roast.min_k..=v.roast.max_k).contains(&self.roast_k)
            && (0.0..=v.roast.air_ratio_max).contains(&self.air_ratio)
            && self.roast().seconds().is_ok();
        if !(roast_ok
            && self.retort().validate(v).is_ok()
            && ratio(self.roasting_coal_kg_per_kg_ore)
            && ratio(self.reducing_coal_kg_per_kg_charge)
            && self.reducing_coal_kg_per_kg_charge > 0.0
            && ratio(self.heating_coal_kg_per_kg_charge))
        {
            return Err(error("invalid zinc smelter settings"));
        }
        Ok(())
    }
}

/// The works carries no state of its own (its ore and blue powder are the warehouse's), so
/// its presence marks the kind.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ZincSmelterState {}

/// What a zinc smelter made on its last working day.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ZincSmelterRecord {
    pub ore_kg: f64,
    /// Zinc in the day's ore and in the blue powder charged again, kg.
    pub zinc_in_kg: f64,
    pub roasted_kg: f64,
    pub powder_charged_kg: f64,
    pub spelter_kg: f64,
    pub blue_powder_kg: f64,
    /// Retort residue to land, kg, and the zinc in it.
    pub residue_kg: f64,
    pub residue_zinc_kg: f64,
    /// Sulfur dioxide of the roast, kg.
    pub so2_kg: f64,
    /// Carbon monoxide made in the retorts (it burns at the condensers), kg.
    pub co_kg: f64,
    /// Zinc oxide fume to the air, kg.
    pub fume_kg: f64,
    /// Coal of the roasting furnaces, reducing coal and heating coal, kg.
    pub roasting_coal_kg: f64,
    pub reducing_coal_kg: f64,
    pub heating_coal_kg: f64,
    /// Share of the charged zinc that is in the spelter.
    pub recovery: f64,
    pub unmodelled: Vec<String>,
}

fn thermo() -> Result<&'static ZincThermo> {
    static T: OnceLock<std::result::Result<ZincThermo, String>> = OnceLock::new();
    T.get_or_init(|| ZincThermo::builtin().map_err(|e| e.to_string()))
        .as_ref()
        .map_err(|e| error(e.clone()))
}

fn values() -> Result<&'static ZincValues> {
    static V: OnceLock<std::result::Result<ZincValues, String>> = OnceLock::new();
    V.get_or_init(|| ZincValues::bundled().map_err(|e| e.to_string()))
        .as_ref()
        .map_err(|e| error(e.clone()))
}

fn kg_per_mol(formula: &str, e: &ElementTable) -> Result<f64> {
    chemifacta_core::metallurgy::lot::species_molar_mass_formula(formula, e).map_err(error)
}

impl RegionalIndustry {
    /// Zinc ore and coal in the region (the day can start).
    pub(super) fn zinc_smelter_ready(&self) -> Result<std::result::Result<(), WorksReason>> {
        if self.furnace_lots(ORE_SPHALERITE).is_empty() {
            return Ok(Err(WorksReason::NoOre));
        }
        if !self.kiln_fuel_held(KilnFuel::Coal)? {
            return Ok(Err(WorksReason::NoFuel));
        }
        Ok(Ok(()))
    }

    /// One working day of a zinc smelter.
    pub(super) fn zinc_smelter_day(
        &mut self,
        settings: &WorksSettings,
        works: &Works,
        day: u64,
        emissions: &mut Vec<chemifacta_environment::Emission>,
        at: Today<'_>,
    ) -> Result<std::result::Result<(WorksRecord, u64), WorksReason>> {
        let e = elements()?;
        let s = &settings.zinc_smelter;
        let (v, t) = (values()?, thermo()?);
        let rate_kg = works.grams_per_day as f64 / 1000.0;
        let ore = self.draw(ORE_SPHALERITE, rate_kg, at.road, at.region, works.position)?;
        let Some(ore_preview) = ore.lot.clone() else {
            return Ok(Err(WorksReason::NoOre));
        };
        let zinc_in_ore = ore_preview
            .element_mol(e)
            .map_err(error)?
            .get("Zn")
            .copied()
            .unwrap_or(0.0);
        if zinc_in_ore <= 0.0 {
            return Ok(Err(WorksReason::NoOre));
        }
        // The roast, before anything leaves the warehouse: the coal depends on what it gives.
        let preview = zinc::roast(&ore_preview, &s.roast(), v, t, e).map_err(error)?;
        let roasted_preview = preview.product_lot("preview");
        let charge_kg = lot_kg(&roasted_preview)?;
        let roasting_kg = ore.kg * s.roasting_coal_kg_per_kg_ore;
        let reducing_kg = charge_kg * s.reducing_coal_kg_per_kg_charge;
        let heating_kg = charge_kg * s.heating_coal_kg_per_kg_charge;
        let coal_kg = roasting_kg + reducing_kg + heating_kg;
        let coal_draw =
            self.fuel_take(KilnFuel::Coal, coal_kg, at.road, at.region, works.position)?;
        if let super::kilns::FuelTake::Lots(d) = &coal_draw
            && d.kg < coal_kg * (1.0 - 1e-9)
        {
            return Ok(Err(WorksReason::NoFuel));
        }
        // All the blue powder kept in the warehouse goes into the same charge.
        let powder_plan = self.plan_item(
            at.road,
            at.region,
            ZINC_BLUE_POWDER,
            self.works_item_kg(ZINC_BLUE_POWDER)?,
            works.position,
        )?;
        let freight = charge_value(ore.freight(1.0) + coal_draw.freight() + powder_plan.freight)?;
        if freight > at.available {
            return Ok(Err(WorksReason::OperatingFunds));
        }

        let ore_taken = self
            .take_draw(&ore, 1.0)?
            .ok_or_else(|| error("zinc smelter ore"))?;
        let coal = self
            .take_fuel(&coal_draw)?
            .ok_or_else(|| error("zinc smelter coal"))?;
        self.works_account.inputs.add_lot(&ore_taken)?;
        let reducing = coal.scaled(reducing_kg / coal_kg);
        let burnt = coal.scaled((roasting_kg + heating_kg) / coal_kg);
        let origin = format!("zinc-smelter-{}", works.id);

        let roast = zinc::roast(&ore_taken, &s.roast(), v, t, e).map_err(error)?;
        let roasted = roast.product_lot(&origin);
        let powder = if powder_plan.kg > 0.0 {
            self.store_take_parts(ZINC_BLUE_POWDER, &powder_plan.parts)?
        } else {
            None
        };
        let powder_kg = match &powder {
            Some(l) => lot_kg(l)?,
            None => 0.0,
        };
        let mut charge = roasted.clone();
        if let Some(mut p) = powder {
            // The powder becomes part of the charge of roasted ore.
            p.material.clone_from(&roasted.material);
            charge = charge.merged(&p).map_err(error)?;
        }
        let result = zinc::retort(&charge, &reducing, &s.retort(), v, t, e).map_err(error)?;

        let mut residue = result.residue_lot(&origin);
        // The zinc the retorts take up goes to land with them, as oxide.
        let walls = ZincAmounts {
            zno: result.lost_to_walls_mol,
            ..ZincAmounts::default()
        }
        .lot(RESIDUE_RECORD, &origin);
        residue.components.extend(walls.components);
        let fume = ZincAmounts {
            zno: result.uncondensed_mol,
            ..ZincAmounts::default()
        }
        .lot(BLUE_POWDER_RECORD, &origin);
        let spelter = result.spelter.lot(SPELTER_RECORD, &origin);
        let new_powder = result.blue_powder_lot(&origin);

        // The retort gas (and the coal's volatile matter) burns at the condensers' mouths.
        let gas: BTreeMap<String, f64> = result
            .atmosphere_exchange_mol
            .iter()
            .filter(|(el, n)| el.as_str() != "Zn" && **n < 0.0)
            .map(|(el, n)| (el.clone(), -n))
            .collect();
        let (flue, burn_air) = combustion(&gas)?;
        self.works_account.inputs.add_elements(&burn_air);
        // The oxygen of the roast and of the zinc oxide of the walls and the fume.
        let so2_mol = roast.so2_out_mol;
        let air_o = roast
            .atmosphere_exchange_mol
            .get("O")
            .copied()
            .unwrap_or(0.0)
            + 2.0 * so2_mol
            + result.lost_to_walls_mol
            + result.uncondensed_mol;
        self.works_account
            .inputs
            .add_elements(&BTreeMap::from([("O".to_owned(), air_o)]));
        self.emit_flue(
            works,
            "zinc-smelter-so2",
            kilns::gas_list(&BTreeMap::from([("SO2".to_string(), so2_mol)]))?,
            day,
            emissions,
        )?;
        self.emit_flue(works, "zinc-smelter-retort-flue", flue, day, emissions)?;
        self.burn_fuel(works, KilnFuel::Coal, &burnt, day, emissions)?;

        let spelter_kg = lot_kg(&spelter)?;
        let new_powder_kg = lot_kg(&new_powder)?;
        let residue_kg = lot_kg(&residue)?;
        let fume_kg = lot_kg(&fume)?;
        let residue_zinc_kg = residue
            .element_mol(e)
            .map_err(error)?
            .get("Zn")
            .copied()
            .unwrap_or(0.0)
            * kg_per_mol("Zn", e)?;
        if fume_kg > 0.0 {
            self.release_lot(
                works.id,
                "zinc-smelter-fume",
                ReleaseTo::Air,
                works.position,
                fume,
                day,
            )?;
        }
        self.release_lot(
            works.id,
            "zinc-smelter-residue",
            ReleaseTo::Land,
            works.position,
            residue,
            day,
        )?;
        if spelter_kg > 0.0 {
            self.store_add_at(ZINC, spelter, Some(works.position))?;
        }
        if new_powder_kg > 0.0 {
            self.store_add_at(ZINC_BLUE_POWDER, new_powder, Some(works.position))?;
        }

        let ore_kg = lot_kg(&ore_taken)?;
        let mut record = WorksRecord::empty(day);
        record.input_kg = ore_kg;
        if spelter_kg > 0.0 {
            record.outputs_kg.insert(ZINC.into(), spelter_kg);
        }
        record.zinc_smelter = Some(ZincSmelterRecord {
            ore_kg,
            zinc_in_kg: result.zinc_in_charge_mol * kg_per_mol("Zn", e)?,
            roasted_kg: lot_kg(&roasted)?,
            powder_charged_kg: powder_kg,
            spelter_kg,
            blue_powder_kg: new_powder_kg,
            residue_kg,
            residue_zinc_kg,
            so2_kg: so2_mol * kg_per_mol("SO2", e)?,
            co_kg: result.co_out_mol * kg_per_mol("CO", e)?,
            fume_kg,
            roasting_coal_kg: roasting_kg,
            reducing_coal_kg: reducing_kg,
            heating_coal_kg: heating_kg,
            recovery: result.recovery,
            unmodelled: result.unmodelled.clone(),
        });
        Ok(Ok((record, freight)))
    }
}
