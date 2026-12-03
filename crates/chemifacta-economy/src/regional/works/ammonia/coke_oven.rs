//! HP1f-2.1 (docs/design/hp1-high-pressure.md "HP1f-2b の答えと HP1f-2.1 の方針"):
//! a day of an ammonia works on coke-oven gas from the same cell's coke ovens
//! and cryogenic air separation (`chemifacta_core::high_pressure::coke_oven_plant`).

use super::super::soap::soap_soda_lot;
use super::coal::{LyeNeeds, causticize_settings, causticizing_pot};
use super::*;
use chemifacta_core::{
    high_pressure::{
        STP_MOLAR_VOLUME_M3,
        coke_oven_plant::{self, CokeOvenGasComposition, CokeOvenPlantTemplate},
        params::params,
    },
    soap::causticize::causticize,
};

/// A coke-oven gas ammonia works' cryogenic air-separation rows.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AirSeparationRecord {
    pub air_kg: f64,
    pub liquid_oxygen_kg: f64,
    pub separation_kw: f64,
}

/// A coke-oven gas ammonia works' cryogenic gas-separation rows.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CokeOvenGasRecord {
    pub gas_m3: f64,
    pub returned_gas_m3: f64,
    pub ethylene_kg: f64,
}

/// Day's raw coke-oven gas held for an ammonia works in the same terrain cell,
/// plus the residual methane/tail gas returned to heat the ovens.
#[derive(Debug, Clone, Default)]
pub(in crate::regional) struct CokeGasPool {
    pub supplies: Vec<CokeGasSupply>,
}

#[derive(Debug, Clone)]
pub(in crate::regional) struct CokeGasSupply {
    pub cell: Cell,
    pub works: Works,
    pub gases: Gases,
    pub returned: Gases,
}

impl CokeGasPool {
    pub fn available_mol(&self, cell: Cell) -> f64 {
        self.supplies
            .iter()
            .filter(|s| s.cell == cell)
            .map(|s| s.gases.total())
            .sum()
    }

    fn combined_gases(&self, cell: Cell) -> Gases {
        let mut sum = Gases::default();
        for s in self.supplies.iter().filter(|s| s.cell == cell) {
            sum = sum.plus(&s.gases);
        }
        sum
    }

    /// Take `mol` of raw coke-oven gas from the cell's ovens, returning the
    /// actual gas taken.
    fn take(&mut self, cell: Cell, mol: f64) -> Gases {
        let mut left = mol;
        let mut taken = Gases::default();
        for s in self.supplies.iter_mut().filter(|s| s.cell == cell) {
            let avail = s.gases.total();
            if left <= 0.0 || avail <= 0.0 {
                continue;
            }
            let share = (left / avail).min(1.0);
            let part = s.gases.scaled(share);
            s.gases = s.gases.minus(&part);
            taken = taken.plus(&part);
            left -= avail * share;
        }
        taken
    }

    fn return_to_ovens(&mut self, cell: Cell, returned: Gases) {
        if let Some(s) = self.supplies.iter_mut().find(|s| s.cell == cell) {
            s.returned = s.returned.plus(&returned);
        }
    }
}

/// Synthesis catalyst of a coke-oven gas ammonia works, kg, sized with the
/// reference B510 gas [provisional].
pub fn coke_oven_catalyst_kg(conditions: PlantConditions, grams_per_day: u64) -> Result<f64> {
    let gas = CokeOvenGasComposition::reference().map_err(error)?;
    let t = coke_oven_plant::template(conditions, gas).map_err(error)?;
    let per = t.ammonia_kg_per_mol_gas(elements()?).map_err(error)?;
    let gas_per_h = grams_per_day as f64 / 1000.0 / per / 24.0;
    let density = params().map_err(error)?.catalyst.bulk_density_kg_per_m3;
    Ok(t.catalyst_m3_per_mol_h * gas_per_h * density)
}

struct CokeOvenNeeds {
    power_parts: Vec<(SupplyPart, f64)>,
    boiler_coal_kg: f64,
    engine_steam_kg: f64,
    water_kg: f64,
    caustic: Vec<(&'static str, ItemPlan, f64)>,
    lye: Option<LyeNeeds>,
    freight: f64,
}

struct CokeOvenShift<'a> {
    template: &'a CokeOvenPlantTemplate,
    drive: CompressorDrive,
    position: Position,
    cell: Cell,
    full_mol: f64,
}

impl RegionalIndustry {
    /// Whether coke ovens stand in `cell`.
    pub(super) fn coke_ovens_in_cell(&self, region: &Region, cell: Cell) -> Result<bool> {
        for w in self.works.values() {
            if w.kind == WorksKind::CokeOvens && terrain_cell(region, w.position)? == cell {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Whether an ammonia works on coke-oven gas stands in the cell of
    /// `position`: then the coke ovens there hold their gas for it.
    pub(in crate::regional) fn coke_oven_ammonia_in_cell(
        &self,
        region: &Region,
        position: Position,
    ) -> Result<bool> {
        let cell = terrain_cell(region, position)?;
        for w in self.works.values() {
            if w.kind == WorksKind::AmmoniaWorks
                && w.ammonia
                    .as_ref()
                    .is_some_and(|a| a.input.source == HydrogenSource::CokeOvenGas)
                && terrain_cell(region, w.position)? == cell
            {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// At the day's end, burn any unseparated coke-oven gas plus the methane and
    /// tail gas returned from the ammonia works in the ovens' flues.
    pub(in crate::regional) fn close_coke_gas(
        &mut self,
        pool: CokeGasPool,
        day: u64,
        emissions: &mut Vec<chemifacta_environment::Emission>,
    ) -> Result<()> {
        let e = elements()?;
        for s in pool.supplies {
            let combined = s.gases.plus(&s.returned);
            if combined.total() <= 0.0 {
                continue;
            }
            let elems = combined.element_mol(e).map_err(error)?;
            let (flue, air) = super::super::combustion(&elems)?;
            self.works_account.inputs.add_elements(&air);
            self.emit_flue(&s.works, "oven-flue", flue, day, emissions)?;
        }
        Ok(())
    }

    pub(super) fn coke_oven_ammonia_ready(
        &self,
        works: &Works,
        region: &Region,
        pool: &PowerPool,
        coke_gas: &CokeGasPool,
    ) -> Result<std::result::Result<(), WorksReason>> {
        let cell = terrain_cell(region, works.position)?;
        if !self.coke_ovens_in_cell(region, cell)? {
            return Ok(Err(WorksReason::NoCokeOvens));
        }
        if coke_gas.available_mol(cell) <= 0.0 {
            return Ok(Err(WorksReason::NoCokeOvenGas));
        }
        if pool.plan(cell, 1.0, 24.0)?.hours <= 0.0 {
            return Ok(Err(WorksReason::NoPower));
        }
        if !self.kiln_fuel_held(KilnFuel::Coal)? {
            return Ok(Err(WorksReason::NoFuel));
        }
        if self.works_item_kg(CAUSTIC_SODA)? + self.works_item_kg(CAUSTIC_LIQUOR)? <= 0.0 {
            if self.glassworks_soda_ash_kg()? <= 0.0 {
                return Ok(Err(WorksReason::NoSodaAsh));
            }
            if self.works_item_kg(QUICKLIME)? <= 0.0 {
                return Ok(Err(WorksReason::NoQuicklime));
            }
        }
        Ok(Ok(()))
    }

    #[allow(clippy::too_many_arguments)]
    fn coke_oven_day_needs(
        &self,
        shift: &CokeOvenShift<'_>,
        gas_mol: f64,
        pool: &PowerPool,
        road: &mut Haul,
        region: &Region,
        node: u32,
        available: u64,
    ) -> Result<std::result::Result<CokeOvenNeeds, AmmoniaLimit>> {
        let t = shift.template;
        let e = elements()?;
        let to = shift.position;
        let boiler = &power::settings().map_err(error)?.boiler;
        let energy = t.drive_energy(shift.drive.core()).map_err(error)?;
        let engine_steam_kg = energy.steam_kg * gas_mol;
        let separation_kw = t.separation_electric_j * shift.full_mol / 3.6e6 / 24.0;
        let synth_kw = if shift.drive == CompressorDrive::Electric {
            energy.electric_j * shift.full_mol / 3.6e6 / 24.0
        } else {
            0.0
        };
        let hours = 24.0 * gas_mol / shift.full_mol;
        let plan = pool.plan(shift.cell, separation_kw + synth_kw, hours)?;
        if plan.hours + 1e-9 < hours {
            return Ok(Err(AmmoniaLimit::Power));
        }
        let mut power_parts = Vec::new();
        let mut need: BTreeMap<KilnFuel, f64> = BTreeMap::new();
        for part in &plan.parts {
            let supply = &pool.supplies[part.index];
            let mut kg = 0.0;
            if part.steam_kg > 0.0 {
                let Some((combustion, reach)) = self.fuel_supply(supply.fuel, road, region, to)?
                else {
                    return Ok(Err(AmmoniaLimit::Power));
                };
                kg = Self::steam_fuel_kg(part.steam_kg, combustion)?;
                let total = need.entry(supply.fuel).or_default();
                *total += kg;
                if *total > reach + 1e-6 {
                    return Ok(Err(AmmoniaLimit::Power));
                }
            }
            power_parts.push((*part, kg));
        }
        let boiler_steam_kg = engine_steam_kg + t.regeneration_steam_kg * gas_mol;
        let Some((combustion, reach)) = self.fuel_supply(KilnFuel::Coal, road, region, to)? else {
            return Ok(Err(AmmoniaLimit::Fuel));
        };
        let boiler_coal_kg = Self::steam_fuel_kg(boiler_steam_kg, combustion)?;
        let total = need.entry(KilnFuel::Coal).or_default();
        *total += boiler_coal_kg;
        if *total > reach + 1e-6 {
            return Ok(Err(AmmoniaLimit::Fuel));
        }
        let mut freight = 0.0;
        for (fuel, kg) in &need {
            freight += self.fuel_take(*fuel, *kg, road, region, to)?.freight();
        }
        // Caustic soda for air-separation CO2 and cold-box drying.
        let per_oh = params()
            .map_err(error)?
            .desiccant
            .caustic_soda_water_per_hydroxide;
        let mut hydroxide =
            (2.0 * t.caustic_co2_mol + t.caustic_water_mol / per_oh * 1.1) * gas_mol;
        let want_oh = hydroxide;
        let mut caustic = Vec::new();
        for item in [CAUSTIC_SODA, CAUSTIC_LIQUOR] {
            if hydroxide <= 0.0 {
                break;
            }
            let per_kg = self.hydroxide_per_kg(item)?;
            if per_kg <= 0.0 {
                continue;
            }
            let plan = self.plan_item(road, region, item, hydroxide / per_kg, to)?;
            if plan.kg <= 0.0 {
                continue;
            }
            let taken = (plan.kg * per_kg).min(hydroxide);
            hydroxide -= taken;
            freight += plan.freight;
            caustic.push((item, plan, taken));
        }
        let lye = if hydroxide > 1e-9 * want_oh {
            match self.lye_needs(hydroxide, road, region, to)? {
                Ok(lye) => {
                    freight += lye.soda.freight(1.0) + lye.lime.freight;
                    Some(lye)
                }
                Err(limit) => return Ok(Err(limit)),
            }
        } else {
            None
        };
        let water_molar = molar_mass_kg("H2O", e).map_err(error)?;
        let water_kg = boiler_steam_kg * (1.0 + boiler.blowdown_share)
            + (t.scrub_water_mol + t.purge_scrub_water_mol) * gas_mol * water_molar
            + lye.as_ref().map_or(0.0, |l| l.water_kg);
        let river_kg = self
            .environment
            .water_node_stock(node)
            .map_or(0.0, |s| s.water_mass().0 as f64 / 1e9);
        if water_kg + 1.0 > river_kg {
            return Ok(Err(AmmoniaLimit::Water));
        }
        if charge_value(freight)? > available {
            return Ok(Err(AmmoniaLimit::Funds));
        }
        let own = water_kg.ceil().max(1.0) as u64;
        if !self.day_water_fits(pool, &power_parts, (node, own))? {
            return Ok(Err(AmmoniaLimit::Water));
        }
        Ok(Ok(CokeOvenNeeds {
            power_parts,
            boiler_coal_kg,
            engine_steam_kg,
            water_kg,
            caustic,
            lye,
            freight,
        }))
    }

    /// One day of a coke-oven gas ammonia works.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn step_coke_oven_ammonia_works(
        &mut self,
        works: &mut Works,
        input: AmmoniaWorksInput,
        day: u64,
        emissions: &mut Vec<chemifacta_environment::Emission>,
        at: Today<'_>,
        pool: &mut PowerPool,
        coke_gas: &mut CokeGasPool,
    ) -> Result<std::result::Result<(WorksRecord, u64), WorksReason>> {
        let e = elements()?;
        let pos = works.position;
        let cell = terrain_cell(at.region, pos)?;
        if !self.coke_ovens_in_cell(at.region, cell)? {
            return Ok(Err(WorksReason::NoCokeOvens));
        }
        let held_mol = coke_gas.available_mol(cell);
        if held_mol <= 0.0 {
            return Ok(Err(WorksReason::NoCokeOvenGas));
        }
        let comp =
            CokeOvenGasComposition::from_gases(&coke_gas.combined_gases(cell)).map_err(error)?;
        let template = coke_oven_plant::template(input.conditions(), comp).map_err(error)?;
        let per = template.ammonia_kg_per_mol_gas(e).map_err(error)?;
        let full_mol = works.grams_per_day as f64 / 1000.0 / per;
        let shift = CokeOvenShift {
            template: &template,
            drive: input.drive,
            position: pos,
            cell,
            full_mol,
        };
        let node = self.water_node_at_works(pos)?;
        let mut take = full_mol;
        let mut limit = None;
        if held_mol < full_mol * (1.0 - 1e-9) {
            take = held_mol;
            limit = Some(AmmoniaLimit::CokeOvenGas);
        }
        let needs = match self.coke_oven_day_needs(
            &shift,
            take,
            pool,
            at.road,
            at.region,
            node,
            at.available,
        )? {
            Ok(needs) => needs,
            Err(mut short) => {
                let (mut low, mut high) = (0.0, take);
                let mut best = None;
                for _ in 0..40 {
                    let mid = 0.5 * (low + high);
                    if mid <= 1e-9 * full_mol {
                        break;
                    }
                    match self.coke_oven_day_needs(
                        &shift,
                        mid,
                        pool,
                        at.road,
                        at.region,
                        node,
                        at.available,
                    )? {
                        Ok(needs) => {
                            low = mid;
                            best = Some(needs);
                        }
                        Err(s) => {
                            high = mid;
                            short = s;
                        }
                    }
                }
                match best {
                    Some(needs) => {
                        take = low;
                        limit = Some(short);
                        needs
                    }
                    None => return Ok(Err(short.reason())),
                }
            }
        };

        // Take raw coke-oven gas from the cell's ovens and return methane + wash tail.
        let taken_gas = coke_gas.take(cell, take);
        let take = taken_gas.total();
        let returned_gas = template.returned_gas.scaled(take);
        coke_gas.return_to_ovens(cell, returned_gas);

        // Power houses and the works' own coal boiler.
        for (part, fuel_kg) in &needs.power_parts {
            self.run_supply(pool, part, *fuel_kg, at.road, at.region)?;
        }
        let draw = self.fuel_take(
            KilnFuel::Coal,
            needs.boiler_coal_kg,
            at.road,
            at.region,
            pos,
        )?;
        let coal = self
            .take_fuel(&draw)?
            .ok_or_else(|| error("ammonia works coal"))?;
        let boiler_coal_kg = lot_kg(&coal)?;
        self.burn_fuel(works, KilnFuel::Coal, &coal, day, emissions)?;

        // River water in; condensates, wash water, H2S and prewash NH3 back.
        let water_molar = molar_mass_kg("H2O", e).map_err(error)?;
        let liters = needs.water_kg.ceil().max(1.0) as u64;
        let parcel = self.environment.extract_water(node, liters)?;
        self.works_account.inputs.add_stock(&parcel)?;
        let lye_water_kg = needs.lye.as_ref().map_or(0.0, |l| l.water_kg);
        let engine_steam_kg = needs.engine_steam_kg;
        let kept_kg =
            (template.scrub_water_mol + template.purge_scrub_water_mol) * take * water_molar
                + lye_water_kg
                + engine_steam_kg;
        let kept_ug = ((kept_kg * 1e9).round() as u128).min(parcel.water_mass().0);
        let mut back = parcel;
        let kept = Stock::new([(Chemical::new("H2O", Phase::Liquid)?, Micrograms(kept_ug))])?;
        super::super::super::subtract(&mut back, &kept)?;
        let returned_water_kg = (template.water_returned_mol
            + template.deox_drain_mol
            + template.compression_drain_mol)
            * take
            * water_molar;
        let sulfide_kg =
            template.hydrogen_sulfide_mol * take * molar_mass_kg("H2S", e).map_err(error)?;
        let prewash_nh3_kg =
            template.prewash_ammonia_mol * take * molar_mass_kg("NH3", e).map_err(error)?;
        let mut parts: Vec<(Chemical, f64)> = Vec::new();
        if returned_water_kg > 0.0 {
            parts.push((Chemical::new("H2O", Phase::Liquid)?, returned_water_kg));
        }
        if sulfide_kg > 0.0 {
            parts.push((Chemical::new("H2S", Phase::Aqueous)?, sulfide_kg));
        }
        if prewash_nh3_kg > 0.0 {
            parts.push((Chemical::new("NH3", Phase::Aqueous)?, prewash_nh3_kg));
        }
        if !parts.is_empty() {
            let returned = super::super::super::kg_stock(parts)?;
            super::super::super::merge(&mut back, &returned)?;
        }
        self.emit_water(works, node, "ammonia-water-return", back, day, emissions)?;
        if engine_steam_kg > 0.0 {
            self.emit_flue(
                works,
                "compressor-steam",
                steam_flue(engine_steam_kg)?,
                day,
                emissions,
            )?;
        }

        // Cryogenic air separation air in; process vents, unliquefied O2 and loop purge out.
        let air = air_gases_for_mol(template.air_mol * take)?;
        let air_stock = super::super::super::kg_stock(gas_flue(&air)?)?;
        let air_kg = super::super::super::mass(&air_stock)? as f64 / 1e9;
        self.works_account.inputs.add_stock(&air_stock)?;
        let off = template
            .vented_process
            .plus(&template.gas_oxygen)
            .plus(&template.purge_vent)
            .plus(&template.leak)
            .scaled(take);
        self.emit_flue(works, "synthesis-vent", gas_flue(&off)?, day, emissions)?;

        // Caustic soda for air-separation CO2 and cold-box drying water.
        let co2 = template.caustic_co2_mol * take;
        let dried_water = template.caustic_water_mol * take;
        let from_store: f64 = needs.caustic.iter().map(|c| c.2).sum();
        let from_lye = needs.lye.as_ref().map_or(0.0, |l| l.hydroxide_mol);
        let hydroxide = (from_store + from_lye).max(1e-300);
        let spent_caustic_lot = |lot: &Lot, share: f64| -> Result<Lot> {
            let mut spent = plant::carbonated_liquor(lot, co2 * share).map_err(error)?;
            if dried_water * share > 0.0 {
                spent.components.push(Component::Chemical {
                    record: "species.legacy_001".into(),
                    formula: "H2O".into(),
                    phase: "l".into(),
                    mol: dried_water * share,
                });
            }
            Ok(spent)
        };
        for (item, plan, oh) in &needs.caustic {
            let portion = self
                .store_take_parts(item, &plan.parts)?
                .ok_or_else(|| error("ammonia works caustic"))?;
            let spent = spent_caustic_lot(&portion, oh / hydroxide)?;
            self.release_waste(works, "co2-wash", spent, day)?;
        }
        if let Some(lye) = &needs.lye {
            let soda = self
                .take_product_depot(
                    super::super::kilns::SODA_ASH_CARGO,
                    soap_soda_lot,
                    &lye.soda,
                    1.0,
                )?
                .ok_or_else(|| error("ammonia works soda ash"))?;
            self.works_account.inputs.add_lot(&soda)?;
            let lime = self
                .store_take_parts(QUICKLIME, &lye.lime.parts)?
                .ok_or_else(|| error("ammonia works quicklime"))?;
            let pot = causticizing_pot(&soda, &lime, lye.water_kg)?;
            let out = causticize(&pot, causticize_settings()?, e).map_err(error)?;
            if let Some(mud) = out.mud {
                self.release_waste(works, "causticize-mud", mud, day)?;
            }
            let spent = spent_caustic_lot(&out.lye, lye.hydroxide_mol / hydroxide)?;
            self.release_waste(works, "co2-wash", spent, day)?;
        }

        // Warehouse outputs: liquid ammonia, purge ammonia liquor, liquid oxygen, ethylene cut.
        let ammonia = template.ammonia_lot(take);
        let ammonia_kg = per * take;
        let ammonia_lot_kg = lot_kg(&ammonia)?;
        self.store_add_at(LIQUID_AMMONIA, ammonia, Some(pos))?;
        let mut outputs_kg = BTreeMap::from([(LIQUID_AMMONIA.to_owned(), ammonia_lot_kg)]);

        let washed_nh3_mol = template.washed_ammonia_mol * take;
        let share = plant::plant_params()
            .map_err(error)?
            .ammonia_water_mass_fraction;
        let nh3_molar = molar_mass_kg("NH3", e).map_err(error)?;
        let water_ammonia_kg = washed_nh3_mol * nh3_molar / share;
        if water_ammonia_kg > 0.0 {
            let liquor = chemifacta_core::fertilizer::lots::ammonia_liquor(
                water_ammonia_kg,
                share,
                "ammonia-synthesis",
                e,
            )
            .map_err(error)?;
            outputs_kg.insert(LIQUOR.to_owned(), lot_kg(&liquor)?);
            self.store_add_at(LIQUOR, liquor, Some(pos))?;
            self.liquor_free_nh3_mol += washed_nh3_mol;
        }

        let o2_lot = template.oxygen_lot(take);
        let o2_kg = lot_kg(&o2_lot)?;
        if o2_kg > 0.0 {
            outputs_kg.insert(OXYGEN.to_owned(), o2_kg);
            self.store_add_at(OXYGEN, o2_lot, Some(pos))?;
        }

        let eth_lot = template.ethylene_cut_lot(take);
        let eth_kg = lot_kg(&eth_lot)?;
        if eth_kg > 0.0 {
            outputs_kg.insert(ETHYLENE_FRACTION.to_owned(), eth_kg);
            self.store_add_at(ETHYLENE_FRACTION, eth_lot, Some(pos))?;
        }

        if let Some(st) = works.ammonia.as_mut() {
            st.catalyst_days_left = st.catalyst_days_left.saturating_sub(1);
        }
        let energy = template.drive_energy(input.drive.core()).map_err(error)?;
        let separation_kw = template.separation_electric_j * take / 3.6e6 / 24.0;
        let input_kg = gases_mass_kg(&taken_gas, e)?;
        let record = AmmoniaRecord {
            ammonia_kg,
            hydrogen_kg: 0.0,
            burnt_hydrogen_kg: 0.0,
            drive: input.drive,
            electric_kwh: energy.electric_j * take / 3.6e6,
            steam_t: engine_steam_kg / 1000.0,
            coal_kg: boiler_coal_kg,
            outlet_ammonia_fraction: template.outlet_ammonia_fraction,
            ammonia_water_kg: water_ammonia_kg,
            water_t: liters as f64 / 1000.0,
            limit,
            coal_gas: None,
            air_separation: Some(AirSeparationRecord {
                air_kg,
                liquid_oxygen_kg: o2_kg,
                separation_kw,
            }),
            coke_oven_gas: Some(CokeOvenGasRecord {
                gas_m3: take * STP_MOLAR_VOLUME_M3,
                returned_gas_m3: returned_gas.total() * STP_MOLAR_VOLUME_M3,
                ethylene_kg: eth_kg,
            }),
        };
        let freight = charge_value(needs.freight)?;
        Ok(Ok((
            WorksRecord {
                input_kg,
                outputs_kg,
                ammonia: Some(record),
                ..WorksRecord::empty(day)
            },
            freight,
        )))
    }
}

pub(super) fn air_gases_for_mol(air_mol: f64) -> Result<Gases> {
    let air = chemifacta_core::high_pressure::air_plant::raw_air_per_mol().map_err(error)?;
    Ok(air.scaled(air_mol))
}

pub(super) fn gases_mass_kg(g: &Gases, e: &chemifacta_core::element::ElementTable) -> Result<f64> {
    let mut kg = 0.0;
    for (gas, mol) in g.iter() {
        if mol > 0.0 {
            kg += mol
                * chemifacta_core::high_pressure::molar_mass_kg(gas.formula(), e).map_err(error)?;
        }
    }
    Ok(kg)
}
