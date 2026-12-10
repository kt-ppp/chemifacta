//! MET5 (docs/process/MET5.md): the mercury works: furnaces with their condensers, and, if the
//! works is set to, retorts that turn part of the day's mercury into vermilion.
//!
//! Each working day it takes the day's cinnabar ore from the warehouse's mine lots and roasts
//! it (`chemifacta_core::metallurgy::mercury`). The quicksilver goes to the warehouse; the
//! vapour that passes the condensers goes into the air and what the walls and foundations take
//! goes into the land, both as mercury in the works' releases; the burnt ore and the soot that
//! gives nothing more go to land; the sulfur dioxide goes up the stack. For vermilion the
//! sulfur is the warehouse's first and the merchants' for what lacks.
//!
//! The coal is the printed practice (Almaden: 18 cwt to 14.5 t of ore) and a provisional figure
//! for the retorts, not a heat balance; a day without it does not start.

use super::*;
use chemifacta_core::metallurgy::mercury::{
    self, MercuryAmounts, MercuryRoastSettings, MercuryThermo, MercuryValues, SublimeSettings,
};
use std::sync::OnceLock;

/// A rest of a purchase too small to move, kg.
const TRACE_KG: f64 = 1e-9;

/// data/economy/works.toml `[mercury]`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MercurySettings {
    pub furnace_k: f64,
    pub condenser_k: f64,
    pub air_ratio: f64,
    pub roast_hold_s: f64,
    pub coal_kg_per_kg_ore: f64,
    pub sublime_k: f64,
    pub sublime_hold_s: f64,
    pub coal_kg_per_kg_vermilion: f64,
    pub sulfur_silver_per_kg: f64,
}

impl MercurySettings {
    fn roast(&self) -> MercuryRoastSettings {
        MercuryRoastSettings {
            furnace_k: self.furnace_k,
            condenser_k: self.condenser_k,
            air_ratio: self.air_ratio,
            hold_s: self.roast_hold_s,
        }
    }

    fn sublime(&self) -> SublimeSettings {
        SublimeSettings {
            retort_k: self.sublime_k,
            hold_s: self.sublime_hold_s,
        }
    }

    pub(super) fn validate(&self) -> Result<()> {
        let v = values()?;
        let ratio = |x: f64| x.is_finite() && (0.0..=5.0).contains(&x);
        let inside = |k: f64, lo: f64, hi: f64| (lo..=hi).contains(&k);
        if !(inside(self.furnace_k, v.roast.min_k, v.roast.max_k)
            && inside(
                self.condenser_k,
                v.roast.condenser_min_k,
                v.roast.condenser_max_k,
            )
            && inside(self.air_ratio, 0.0, v.roast.air_ratio_max)
            && inside(self.sublime_k, v.vermilion.min_k, v.vermilion.max_k)
            && self.roast().seconds().is_ok()
            && self.sublime().seconds().is_ok()
            && ratio(self.coal_kg_per_kg_ore)
            && ratio(self.coal_kg_per_kg_vermilion)
            && self.sulfur_silver_per_kg.is_finite()
            && self.sulfur_silver_per_kg >= 0.0)
        {
            return Err(error("invalid mercury works settings"));
        }
        Ok(())
    }
}

/// What a mercury works is set to do.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MercuryWorksState {
    /// Share of the day's mercury made into vermilion (0 to 1).
    pub vermilion_share: f64,
    /// ENV2: how the works runs, fixed when it is built: 0 (absent from its save)
    /// as before, with all the walls-and-joints loss going into the land and the
    /// vapour into a lot lying in the air; 1: part of the walls' loss leaves as
    /// vapour into the region's air (the environment).
    #[serde(default, skip_serializing_if = "is_first_practice")]
    pub practice: u8,
}

fn is_first_practice(p: &u8) -> bool {
    *p == 0
}

impl MercuryWorksState {
    pub fn validate(&self) -> bool {
        self.vermilion_share.is_finite()
            && (0.0..=1.0).contains(&self.vermilion_share)
            && self.practice <= 1
    }
}

/// What a mercury works made on its last working day (kg).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MercuryRecord {
    pub ore_kg: f64,
    pub mercury_in_kg: f64,
    pub quicksilver_kg: f64,
    pub vermilion_kg: f64,
    /// Mercury to the air with the gas, and into the land with walls and soot.
    pub mercury_to_air_kg: f64,
    pub mercury_to_land_kg: f64,
    pub residue_kg: f64,
    pub so2_kg: f64,
    pub coal_kg: f64,
    pub sulfur_own_kg: f64,
    pub sulfur_bought_kg: f64,
    pub sulfur_silver: u64,
    /// Share of the ore's mercury drawn as quicksilver.
    pub recovery: f64,
    pub unmodelled: Vec<String>,
}

fn thermo() -> Result<&'static MercuryThermo> {
    static T: OnceLock<std::result::Result<MercuryThermo, String>> = OnceLock::new();
    T.get_or_init(|| MercuryThermo::builtin().map_err(|e| e.to_string()))
        .as_ref()
        .map_err(|e| error(e.clone()))
}

fn values() -> Result<&'static MercuryValues> {
    static V: OnceLock<std::result::Result<MercuryValues, String>> = OnceLock::new();
    V.get_or_init(|| MercuryValues::bundled().map_err(|e| e.to_string()))
        .as_ref()
        .map_err(|e| error(e.clone()))
}

fn kg_per_mol(formula: &str) -> Result<f64> {
    chemifacta_core::metallurgy::lot::species_molar_mass_formula(formula, elements()?)
        .map_err(error)
}

fn metal(mol: f64, record: &str, origin: &str) -> Lot {
    MercuryAmounts {
        hg: mol,
        ..MercuryAmounts::default()
    }
    .lot(record, origin)
}

impl RegionalIndustry {
    /// Change the share of a mercury works' mercury made into vermilion (from the next day).
    pub fn set_mercury_works(&mut self, id: u64, state: MercuryWorksState) -> Result<()> {
        if !state.validate() {
            return Err(refusal(WorksRefusal::InvalidMercuryWorks));
        }
        let works = self.works_mut(id)?;
        let held = works
            .mercury
            .as_mut()
            .ok_or_else(|| refusal(WorksRefusal::InvalidMercuryWorks))?;
        // The practice is fixed when the works is built (ENV2).
        *held = MercuryWorksState {
            practice: held.practice,
            ..state
        };
        Ok(())
    }

    /// Cinnabar ore and coal in the region (the day can start).
    pub(super) fn mercury_works_ready(&self) -> Result<std::result::Result<(), WorksReason>> {
        if self.furnace_lots(ORE_CINNABAR).is_empty() {
            return Ok(Err(WorksReason::NoOre));
        }
        if !self.kiln_fuel_held(KilnFuel::Coal)? {
            return Ok(Err(WorksReason::NoFuel));
        }
        Ok(Ok(()))
    }

    /// One working day of a mercury works.
    pub(super) fn mercury_works_day(
        &mut self,
        settings: &WorksSettings,
        works: &Works,
        day: u64,
        emissions: &mut Vec<chemifacta_environment::Emission>,
        at: Today<'_>,
    ) -> Result<std::result::Result<(WorksRecord, u64), WorksReason>> {
        let e = elements()?;
        let s = &settings.mercury;
        let (v, t) = (values()?, thermo()?);
        let share = works.mercury.as_ref().map_or(0.0, |m| m.vermilion_share);
        let practice = works.mercury.as_ref().map_or(0, |m| m.practice);
        let rate_kg = works.grams_per_day as f64 / 1000.0;
        let ore = self.draw(ORE_CINNABAR, rate_kg, at.road, at.region, works.position)?;
        let Some(ore_preview) = ore.lot.clone() else {
            return Ok(Err(WorksReason::NoOre));
        };
        let mercury_mol = |lot: &Lot| -> Result<f64> {
            Ok(lot
                .element_mol(e)
                .map_err(error)?
                .get("Hg")
                .copied()
                .unwrap_or(0.0))
        };
        if mercury_mol(&ore_preview)? <= 0.0 {
            return Ok(Err(WorksReason::NoOre));
        }
        let preview = mercury::roast(&ore_preview, &s.roast(), v, t, e).map_err(error)?;
        // Sulfur for vermilion in the printed charge, 84 of mercury to 16.
        let hg_for_red = preview.quicksilver.hg * share;
        let sulfur_kg =
            hg_for_red * kg_per_mol("Hg")? * v.vermilion.sulfur_parts / v.vermilion.mercury_parts;
        let sulfur_own = sulfur_kg.min(self.depot_sulfur_kg()?);
        let short = (sulfur_kg - sulfur_own).max(0.0);
        let city_rate = if short > TRACE_KG {
            at.road.per_kg(at.region, at.road.city, works.position)?
        } else {
            None
        };
        if short > TRACE_KG && city_rate.is_none() {
            return Ok(Err(WorksReason::NoSulfurRoad));
        }
        let sulfur_bought = if city_rate.is_some() { short } else { 0.0 };
        let sulfur_silver = charge_value(sulfur_bought * s.sulfur_silver_per_kg)?;
        let vermilion_kg_plan = hg_for_red * kg_per_mol("HgS")?;
        let coal_kg =
            ore.kg * s.coal_kg_per_kg_ore + vermilion_kg_plan * s.coal_kg_per_kg_vermilion;
        let coal_draw =
            self.fuel_take(KilnFuel::Coal, coal_kg, at.road, at.region, works.position)?;
        if let super::kilns::FuelTake::Lots(d) = &coal_draw
            && d.kg < coal_kg * (1.0 - 1e-9)
        {
            return Ok(Err(WorksReason::NoFuel));
        }
        let freight = charge_value(
            ore.freight(1.0) + coal_draw.freight() + city_rate.unwrap_or(0.0) * sulfur_bought,
        )?;
        if freight.saturating_add(sulfur_silver) > at.available {
            return Ok(Err(WorksReason::OperatingFunds));
        }

        let ore_taken = self
            .take_draw(&ore, 1.0)?
            .ok_or_else(|| error("mercury works ore"))?;
        let coal = self
            .take_fuel(&coal_draw)?
            .ok_or_else(|| error("mercury works coal"))?;
        self.works_account.inputs.add_lot(&ore_taken)?;
        let origin = format!("mercury-works-{}", works.id);
        let roast = mercury::roast(&ore_taken, &s.roast(), v, t, e).map_err(error)?;
        let mut so2_mol = roast.so2_out_mol;
        // The oxygen the burnt ore kept and what left as sulfur dioxide.
        let mut air_o = roast
            .atmosphere_exchange_mol
            .get("O")
            .copied()
            .unwrap_or(0.0)
            + 2.0 * so2_mol;
        let mut quicksilver_mol = roast.quicksilver.hg;
        let mut residue = roast.residue_lot(&origin);
        // ENV2 (practice 1): part of the walls-and-joints loss leaves as vapour into
        // the air with what escaped the condenser; the rest soaks into the land.
        let walls_air_mol = if practice >= 1 {
            roast.to_walls_mol * v.roast.walls_to_air
        } else {
            0.0
        };
        let to_land_mol = roast.to_walls_mol - walls_air_mol + roast.soot.hg;
        let mut vermilion_lot = None;
        let mut vermilion_kg = 0.0;
        let mut unmodelled = roast.unmodelled.clone();
        let red_mol = quicksilver_mol * share;
        if red_mol > 0.0 {
            let own_kg = self.take_depot_sulfur(sulfur_own)?;
            let sulfur = Lot::new(
                "species.legacy_063",
                &origin,
                vec![Component::Chemical {
                    record: "species.legacy_063".into(),
                    formula: "S".into(),
                    phase: "s".into(),
                    mol: (own_kg + sulfur_bought) / kg_per_mol("S")?,
                }],
            );
            self.works_account.inputs.add_lot(&sulfur)?;
            let black = mercury::grind(
                &metal(red_mol, mercury::QUICKSILVER_RECORD, &origin),
                &sulfur,
                t,
                e,
            )
            .map_err(error)?;
            let red = mercury::sublime(&black.ethiops_lot(&origin), &s.sublime(), v, t, e)
                .map_err(error)?;
            quicksilver_mol += red.quicksilver.hg - red_mol;
            so2_mol += red.so2_out_mol;
            air_o += 2.0 * red.so2_out_mol;
            let lost = red.residue_lot(&origin);
            residue.components.extend(lost.components);
            let product = red.vermilion_lot(&origin);
            vermilion_kg = lot_kg(&product)?;
            vermilion_lot = Some(product);
            unmodelled.extend(red.unmodelled.clone());
        }
        self.works_account
            .inputs
            .add_elements(&BTreeMap::from([("O".to_owned(), air_o)]));
        self.emit_flue(
            works,
            "mercury-works-so2",
            kilns::gas_list(&BTreeMap::from([("SO2".to_string(), so2_mol)]))?,
            day,
            emissions,
        )?;
        self.burn_fuel(works, KilnFuel::Coal, &coal, day, emissions)?;

        let hg_kg = kg_per_mol("Hg")?;
        let vapour_mol = roast.vapour_to_air_mol + walls_air_mol;
        let to_air = metal(vapour_mol, mercury::QUICKSILVER_RECORD, &origin);
        let to_air_kg = vapour_mol * hg_kg;
        if practice >= 1 && vapour_mol > 0.0 {
            // The vapour is a gas of the region's air: it goes to the environment.
            self.emit_flue(
                works,
                "mercury-works-vapour",
                kilns::gas_list(&BTreeMap::from([("Hg".to_string(), vapour_mol)]))?,
                day,
                emissions,
            )?;
        } else if vapour_mol > 0.0 {
            self.release_lot(
                works.id,
                "mercury-works-vapour",
                ReleaseTo::Air,
                works.position,
                to_air,
                day,
            )?;
        }
        let residue_kg = lot_kg(&residue)?;
        for (port, lot) in [
            (
                "mercury-works-walls-and-soot",
                metal(to_land_mol, mercury::SOOT_RECORD, &origin),
            ),
            ("mercury-works-residue", residue),
        ] {
            if !lot.components.is_empty() {
                self.release_lot(works.id, port, ReleaseTo::Land, works.position, lot, day)?;
            }
        }
        let quicksilver_kg = quicksilver_mol * hg_kg;
        if quicksilver_mol > 0.0 {
            self.store_add_at(
                QUICKSILVER,
                metal(quicksilver_mol, mercury::QUICKSILVER_RECORD, &origin),
                Some(works.position),
            )?;
        }
        if let Some(lot) = vermilion_lot {
            self.store_add_at(VERMILION, lot, Some(works.position))?;
        }

        let ore_kg = lot_kg(&ore_taken)?;
        let mut record = WorksRecord::empty(day);
        record.input_kg = ore_kg;
        if quicksilver_kg > 0.0 {
            record.outputs_kg.insert(QUICKSILVER.into(), quicksilver_kg);
        }
        if vermilion_kg > 0.0 {
            record.outputs_kg.insert(VERMILION.into(), vermilion_kg);
        }
        record.mercury = Some(MercuryRecord {
            ore_kg,
            mercury_in_kg: mercury_mol(&ore_taken)? * hg_kg,
            quicksilver_kg,
            vermilion_kg,
            mercury_to_air_kg: to_air_kg,
            mercury_to_land_kg: to_land_mol * hg_kg,
            residue_kg,
            so2_kg: so2_mol * kg_per_mol("SO2")?,
            coal_kg,
            sulfur_own_kg: sulfur_own,
            sulfur_bought_kg: sulfur_bought,
            sulfur_silver,
            recovery: roast.recovery,
            unmodelled,
        });
        Ok(Ok((record, freight)))
    }
}
