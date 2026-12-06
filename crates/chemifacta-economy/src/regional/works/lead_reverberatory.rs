//! MET3a-2 (docs/process/MET3a-2.md): the lead reverberatory works (反射炉).
//! Each working day it fires the day's galena ore (from the warehouse's mine
//! lots) in the roast-reaction batch of the core model
//! (`chemifacta_core::metallurgy::lead::reverberatory`) with the works'
//! settings. The bullion goes to the warehouse as its own item and keeps its
//! silver in the lot (not paid for, MET3a-2 decision); the furnace residue
//! goes to land; the dust and the SO2 go to the air as the environment
//! accounts record them.
//!
//! MET3a-2.3: the furnace burns coal. Hofman (1918) p. 92 (page image
//! checked): "The consumption of fuel was 4,600 lb., or 46 per cent. of the
//! ore charged" in the Silesian reverberatory of 1865; the works takes that
//! ratio [史料] of the day's ore from the warehouse's coal (taken as the
//! fuel; the source says "fuel"), burns it as the other works burn coal (CO2,
//! steam, SO2 of the coal's sulfur to the stack, its ash to the land, the air
//! drawn into the works' element account) and pays its haul. A day without
//! the coal does not smelt (`NoFuel`). The ratio is the source's, not
//! derived from a heat balance: no heat is evaluated.
//!
//! [simplification] The model's unmodelled list (slag, the reactions without
//! rate data, the lead fume, the hearth and wall losses) is carried in the
//! record, not in the accounts. No heat is evaluated for the reaction stage
//! above 900 K (the core model's rule).

use super::*;
use chemifacta_core::metallurgy::lead::{
    BULLION_RECORD, DUST_RECORD, LeadThermo, RESIDUE_RECORD, ReverbSettings, So2Equilibrium,
    reverberatory,
};
use std::sync::OnceLock;

/// The works' provisional roast-reaction settings (data/economy/works.toml
/// `[lead_reverberatory]`): all [provisional], inside the core model's ranges.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LeadReverberatorySettings {
    pub roast_k: f64,
    pub air_ratio: f64,
    pub roast_hold_s: f64,
    pub react_k: f64,
    pub so2_bar: f64,
    pub react_hold_s: f64,
    /// MET3a-2.3: coal burnt per kg of ore charged (Hofman 1918 p. 92: 0.46).
    pub coal_kg_per_kg_ore: f64,
}

impl LeadReverberatorySettings {
    pub fn reverb(&self) -> ReverbSettings {
        ReverbSettings {
            roast_k: self.roast_k,
            air_ratio: self.air_ratio,
            roast_hold_s: self.roast_hold_s,
            react_k: self.react_k,
            so2_bar: self.so2_bar,
            react_hold_s: self.react_hold_s,
        }
    }

    pub(super) fn validate(&self) -> Result<()> {
        if !(self.coal_kg_per_kg_ore.is_finite() && (0.0..=2.0).contains(&self.coal_kg_per_kg_ore))
        {
            return Err(error("invalid lead reverberatory coal ratio"));
        }
        self.reverb()
            .validate()
            .map_err(|_| error("invalid lead reverberatory settings"))
    }
}

/// The works' state: the reverberatory works carries no state of its own
/// (its ore is the warehouse's), so its presence marks the kind.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LeadReverberatoryState {}

/// What a lead reverberatory works made on its last working day.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LeadReverberatoryRecord {
    /// Ore taken, kg, and the lead in it, kg.
    pub ore_kg: f64,
    pub lead_in_kg: f64,
    /// Bullion made (the whole lot), kg, the lead in it and the silver in it, kg.
    pub bullion_kg: f64,
    pub lead_in_bullion_kg: f64,
    pub silver_in_bullion_kg: f64,
    /// Furnace residue to land, kg.
    pub residue_kg: f64,
    /// Dust to the air, kg.
    pub dust_kg: f64,
    /// SO2 to the air at the stack, kg.
    pub so2_kg: f64,
    /// MET3a-2.3: the coal burnt, kg, the carbon dioxide it made and the ash
    /// it left on the land, kg.
    #[serde(default)]
    pub coal_kg: f64,
    #[serde(default)]
    pub fuel_co2_kg: f64,
    #[serde(default)]
    pub fuel_ash_kg: f64,
    pub lead_recovery: f64,
    pub silver_recovery: f64,
    /// The model's unmodelled list for this day.
    pub unmodelled: Vec<String>,
}

/// The core model's thermochemistry, loaded once (the ledger is the same for
/// every works).
fn thermo() -> Result<&'static LeadThermo> {
    static T: OnceLock<std::result::Result<LeadThermo, String>> = OnceLock::new();
    T.get_or_init(|| LeadThermo::builtin().map_err(|e| e.to_string()))
        .as_ref()
        .map_err(|e| error(e.clone()))
}

fn so2_equilibrium() -> Result<&'static So2Equilibrium> {
    static S: OnceLock<std::result::Result<So2Equilibrium, String>> = OnceLock::new();
    S.get_or_init(|| So2Equilibrium::builtin().map_err(|e| e.to_string()))
        .as_ref()
        .map_err(|e| error(e.clone()))
}

impl RegionalIndustry {
    /// Galena ore in the region (the day can start).
    pub(super) fn lead_reverberatory_ready(&self) -> Result<std::result::Result<(), WorksReason>> {
        if self.furnace_lots(ORE_GALENA).is_empty() {
            return Ok(Err(WorksReason::NoOre));
        }
        // MET3a-2.3: no coal, no smelting.
        if !self.kiln_fuel_held(KilnFuel::Coal)? {
            return Ok(Err(WorksReason::NoFuel));
        }
        Ok(Ok(()))
    }

    /// One working day of a lead reverberatory works: the day's galena ore
    /// fired in the roast-reaction batch; the bullion to the warehouse, the
    /// residue to land, the dust to the air, the SO2 to the stack.
    pub(super) fn lead_reverberatory_day(
        &mut self,
        settings: &WorksSettings,
        works: &Works,
        day: u64,
        emissions: &mut Vec<chemifacta_environment::Emission>,
        at: Today<'_>,
    ) -> Result<std::result::Result<(WorksRecord, u64), WorksReason>> {
        let e = elements()?;
        let rate_kg = works.grams_per_day as f64 / 1000.0;
        let ore = self.draw(ORE_GALENA, rate_kg, at.road, at.region, works.position)?;
        let Some(ore_lot) = ore.lot.clone() else {
            return Ok(Err(WorksReason::NoOre));
        };
        let lead_in = ore_lot
            .element_mol(e)
            .map_err(error)?
            .get("Pb")
            .copied()
            .unwrap_or(0.0);
        if lead_in <= 0.0 {
            return Ok(Err(WorksReason::NoOre));
        }
        // MET3a-2.3: the day's coal, the source's share of the ore; the day
        // does not start without all of it (nothing leaves the warehouse).
        let coal_kg = ore.kg * settings.lead_reverberatory.coal_kg_per_kg_ore;
        let coal_draw = if coal_kg > 0.0 {
            let draw =
                self.fuel_take(KilnFuel::Coal, coal_kg, at.road, at.region, works.position)?;
            if let super::kilns::FuelTake::Lots(d) = &draw
                && d.kg < coal_kg * (1.0 - 1e-9)
            {
                return Ok(Err(WorksReason::NoFuel));
            }
            Some(draw)
        } else {
            None
        };
        let freight =
            charge_value(ore.freight(1.0) + coal_draw.as_ref().map_or(0.0, |d| d.freight()))?;
        if freight > at.available {
            return Ok(Err(WorksReason::OperatingFunds));
        }
        let ore_taken = self
            .take_draw(&ore, 1.0)?
            .ok_or_else(|| error("lead reverberatory ore"))?;
        let origin = format!("lead-reverberatory-{}", works.id);
        let result = reverberatory(
            &ore_taken,
            &settings.lead_reverberatory.reverb(),
            thermo()?,
            so2_equilibrium()?,
            e,
        )
        .map_err(error)?;
        let ore_kg = lot_kg(&ore_taken)?;
        self.works_account.inputs.add_lot(&ore_taken)?;

        let bullion = result.bullion.lot(BULLION_RECORD, &origin);
        let residue = result.residue.lot(RESIDUE_RECORD, &origin);
        let dust = result.dust.lot(DUST_RECORD, &origin);
        let bullion_kg = lot_kg(&bullion)?;
        let residue_kg = lot_kg(&residue)?;
        let dust_kg = lot_kg(&dust)?;
        let lead_in_bullion_kg = element_kg_lead(&bullion, e)?;
        let silver_in_bullion_kg = result.bullion.silver() * ag_kg(e)?;
        // The S the bench gave to the room is the SO2 at the stack (the
        // exchange is negative for what leaves the bench).
        let s_out_mol = -result
            .atmosphere_exchange_mol
            .get("S")
            .copied()
            .unwrap_or(0.0);
        let so2_mol = s_out_mol.max(0.0);
        let so2_kg = so2_mol * so2_kg_per_mol(e)?;
        // The air the roast drew: what the products and the stack gas hold
        // beyond the ore. Only oxygen may come from the air; any other
        // element that does not close is an error, not a silent gain.
        let mut balance: BTreeMap<String, f64> = BTreeMap::new();
        for lot in [&bullion, &residue, &dust] {
            for (el, n) in lot.element_mol(e).map_err(error)? {
                *balance.entry(el).or_default() += n;
            }
        }
        *balance.entry("S".into()).or_default() += so2_mol;
        *balance.entry("O".into()).or_default() += 2.0 * so2_mol;
        let scale = ore_taken
            .element_mol(e)
            .map_err(error)?
            .values()
            .sum::<f64>()
            .max(1.0);
        for (el, n) in ore_taken.element_mol(e).map_err(error)? {
            *balance.entry(el).or_default() -= n;
        }
        let mut air_in: BTreeMap<String, f64> = BTreeMap::new();
        for (el, diff) in balance {
            if el == "O" && diff > 0.0 {
                air_in.insert(el, diff);
            } else if diff.abs() > 1e-9 * scale {
                return Err(error(format!(
                    "lead reverberatory element balance: {el} off by {diff} mol"
                )));
            }
        }
        self.works_account.inputs.add_elements(&air_in);

        // MET3a-2.3: the coal burns (flue gas to the stack, ash to the land,
        // the air it draws into the account).
        let (coal_burnt_kg, fuel_co2_kg, fuel_ash_kg) = match &coal_draw {
            Some(draw) => {
                let coal = self
                    .take_fuel(draw)?
                    .ok_or_else(|| error("lead reverberatory coal"))?;
                let carbon = lot_elements(&without_ash(&coal))?
                    .get("C")
                    .copied()
                    .unwrap_or(0.0);
                let co2 = carbon * so2_co2_kg_per_mol("CO2", e)?;
                let ash = lot_kg(&ash_of(&coal, "material.coal_ash"))?;
                self.burn_fuel(works, KilnFuel::Coal, &coal, day, emissions)?;
                (lot_kg(&coal)?, co2, ash)
            }
            None => (0.0, 0.0, 0.0),
        };
        self.emit_flue(
            works,
            "lead-reverberatory-so2",
            kilns::gas_list(&BTreeMap::from([("SO2".to_string(), so2_mol)]))?,
            day,
            emissions,
        )?;
        if dust_kg > 0.0 {
            self.release_lot(
                works.id,
                "lead-reverberatory-dust",
                ReleaseTo::Air,
                works.position,
                dust,
                day,
            )?;
        }
        self.release_lot(
            works.id,
            "lead-reverberatory-residue",
            ReleaseTo::Land,
            works.position,
            residue,
            day,
        )?;
        self.store_add_at(LEAD_BULLION, bullion, Some(works.position))?;

        let mut record = WorksRecord::empty(day);
        record.input_kg = ore_kg;
        if bullion_kg > 0.0 {
            record.outputs_kg.insert(LEAD_BULLION.into(), bullion_kg);
        }
        record.lead_reverberatory = Some(LeadReverberatoryRecord {
            ore_kg,
            lead_in_kg: lead_in * element_mass_per_mol(e, "Pb")?,
            bullion_kg,
            lead_in_bullion_kg,
            silver_in_bullion_kg,
            residue_kg,
            dust_kg,
            so2_kg,
            coal_kg: coal_burnt_kg,
            fuel_co2_kg,
            fuel_ash_kg,
            lead_recovery: result.lead_recovery,
            silver_recovery: result.silver_recovery,
            unmodelled: result.unmodelled.clone(),
        });
        Ok(Ok((record, freight)))
    }
}

fn element_mass_per_mol(e: &ElementTable, symbol: &str) -> Result<f64> {
    // The helper gives kg per mol.
    chemifacta_core::metallurgy::lot::species_molar_mass_formula(symbol, e).map_err(error)
}

fn element_kg_lead(lot: &Lot, e: &ElementTable) -> Result<f64> {
    let mol = lot.element_mol(e).map_err(error)?;
    Ok(mol.get("Pb").copied().unwrap_or(0.0) * element_mass_per_mol(e, "Pb")?)
}

fn ag_kg(e: &ElementTable) -> Result<f64> {
    element_mass_per_mol(e, "Ag")
}

fn so2_kg_per_mol(e: &ElementTable) -> Result<f64> {
    so2_co2_kg_per_mol("SO2", e)
}

fn so2_co2_kg_per_mol(formula: &str, e: &ElementTable) -> Result<f64> {
    chemifacta_core::metallurgy::lot::species_molar_mass_formula(formula, e).map_err(error)
}
