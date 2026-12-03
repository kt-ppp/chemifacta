//! HP1f-1.1 (docs/design/hp1-high-pressure.md, the HP1f-1.1 answers;
//! docs/process/HP1f-1.md): a day of an ammonia works on its own coal
//! synthesis gas. The chemistry is `chemifacta_core::high_pressure::coal_plant`
//! per kg of the warehouse's coke.
//!
//! - Coke from the warehouse (the player's coke ovens), hauled by road; its
//!   ash and the producer's lost carbon go to the land.
//! - Boiler coal from the warehouse for the generators' and the shift's steam,
//!   the copper liquor's heat and, with the steam drive, the compression; the
//!   engine's exhaust to the air. With the electric drive the power houses'
//!   direct current, as HP1d.
//! - River water: the boiler feed, the CO2 wash and the purge scrubber (what
//!   does not stay in the products goes back, with the coke's sulphur as
//!   hydrogen sulphide in the generators' wash water). Every withdrawal is
//!   checked against the river (BUG1).
//! - The last CO2 into caustic soda: the warehouse's caustic soda first; the
//!   rest is causticized in the works from warehouse soda ash and quicklime,
//!   as the soap works does (the lime mud to the land).
//! - The generators' blow gas, the wash's off-gas, the loop's vent and the
//!   ammonia lost with the copper liquor to the air.

use super::super::soap::soap_soda_lot;
use super::*;
use chemifacta_core::{
    high_pressure::{
        coal_gas::{COAL_ASH_RECORD, CokeCharge},
        coal_plant::{self, CoalPlantTemplate, CokeComposition},
    },
    soap::{
        self,
        causticize::{CausticizeSettings, causticize},
    },
};

const CELSIUS_K: f64 = 273.15;
/// Soda ash over what the caustic need asks of the causticized lye, so that
/// the lye covers it.
const LYE_MARGIN: f64 = 1.0 + 1e-6;

/// A coal synthesis gas works' last running day.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CoalGasRecord {
    pub coke_kg: f64,
    pub producer_share: f64,
    /// River water through the CO2 wash, kg.
    pub wash_water_kg: f64,
    /// Ammonia lost with the copper liquor and made up from the works' own
    /// (「銅の液の補給」), kg.
    pub copper_makeup_kg: f64,
    /// Warehouse caustic (soda and liquor) used, kg.
    pub caustic_kg: f64,
    /// Soda ash and quicklime causticized, kg.
    pub soda_ash_kg: f64,
    pub quicklime_kg: f64,
}

/// The synthesis catalyst of a coal works of `grams_per_day`, kg, sized with
/// the reference coke [provisional].
pub fn coal_catalyst_kg(conditions: PlantConditions, grams_per_day: u64) -> Result<f64> {
    let coke = CokeComposition::reference().map_err(error)?;
    let t = coal_plant::template(conditions, coke).map_err(error)?;
    let per = t.ammonia_kg_per_kg_coke(elements()?).map_err(error)?;
    let coke_per_h = grams_per_day as f64 / 1000.0 / per / 24.0;
    let density = chemifacta_core::high_pressure::params::params()
        .map_err(error)?
        .catalyst
        .bulk_density_kg_per_m3;
    Ok(t.catalyst_m3_per_kg_h * coke_per_h * density)
}

/// The warehouse's coke as the generators see it.
fn composition(coke: &Lot) -> Result<CokeComposition> {
    let charge = CokeCharge::from_lot(coke, elements()?).map_err(error)?;
    CokeComposition::of(&charge, lot_kg(coke)?).map_err(error)
}

/// What causticizing the soda ash holding 1 kg of Na2CO3 needs and gives.
#[derive(Debug, Clone, Copy)]
struct Causticizing {
    /// Quicklime as held, kg.
    lime_per_na2co3: f64,
    water_per_na2co3: f64,
    /// Hydroxide in the lye, mol.
    hydroxide_per_na2co3: f64,
}

pub(super) fn causticizing_pot(soda: &Lot, lime: &Lot, water_kg: f64) -> Result<Lot> {
    let water = soap::lots::water(water_kg, "causticize", elements()?).map_err(error)?;
    let mut components = Vec::new();
    for lot in [soda, lime, &water] {
        components.extend(lot.components.iter().cloned());
    }
    Ok(Lot::new(soap::MATERIAL_MIX, "ammonia-works", components))
}

pub(super) fn causticize_settings() -> Result<CausticizeSettings> {
    let s = soap::works::works_settings().map_err(error)?;
    Ok(CausticizeSettings {
        temperature_k: CELSIUS_K + s.causticize.temperature_c,
        stir_s: s.causticize.stir_hours * 3600.0,
    })
}

fn hydroxide_mol(lot: &Lot) -> f64 {
    lot.components
        .iter()
        .map(|c| match c {
            Component::Chemical { formula, mol, .. } if formula == "OH-" => *mol,
            _ => 0.0,
        })
        .sum()
}

/// What a day of coke takes.
struct CoalNeeds {
    coke: ItemPlan,
    power_parts: Vec<(SupplyPart, f64)>,
    boiler_coal_kg: f64,
    engine_steam_kg: f64,
    water_kg: f64,
    caustic: Vec<(&'static str, ItemPlan, f64)>,
    lye: Option<LyeNeeds>,
    freight: f64,
}

pub(super) struct LyeNeeds {
    pub soda: super::super::kilns::SodaDraw,
    pub lime: ItemPlan,
    pub water_kg: f64,
    /// Hydroxide the lye must give, mol.
    pub hydroxide_mol: f64,
}

struct CoalShift<'a> {
    template: &'a CoalPlantTemplate,
    drive: CompressorDrive,
    position: Position,
    cell: Cell,
    /// The coke of a full day at the works' size, kg.
    full_kg: f64,
}

impl RegionalIndustry {
    pub(super) fn coal_ammonia_ready(
        &self,
        works: &Works,
        region: &Region,
        pool: &PowerPool,
        drive: CompressorDrive,
    ) -> Result<std::result::Result<(), WorksReason>> {
        if self.works_item_kg(COKE)? <= 0.0 {
            return Ok(Err(WorksReason::NoCoke));
        }
        if !self.kiln_fuel_held(KilnFuel::Coal)? {
            return Ok(Err(WorksReason::NoFuel));
        }
        if drive == CompressorDrive::Electric
            && pool
                .plan(terrain_cell(region, works.position)?, 1.0, 24.0)?
                .hours
                <= 0.0
        {
            return Ok(Err(WorksReason::NoPower));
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

    /// The causticizing of the lye still needed, or what falls short.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn lye_needs(
        &self,
        hydroxide: f64,
        road: &mut Haul,
        region: &Region,
        to: Position,
    ) -> Result<std::result::Result<LyeNeeds, AmmoniaLimit>> {
        let e = elements()?;
        // BUG2: the soap works' pot proportions are of pure soda ash and
        // quicklime: here per kg of Na2CO3, the lime as free CaO.
        let f = &soap::works::works_settings().map_err(error)?.formulation;
        let cao_per_na2co3 = f.quicklime_per_fat_kg / f.soda_ash_per_fat_kg;
        let water_per_na2co3 = f.causticize_water_per_fat_kg / f.soda_ash_per_fat_kg;
        let lime_share = self.quicklime_free_lime_share()?;
        if lime_share <= 0.0 {
            return Ok(Err(AmmoniaLimit::Quicklime));
        }
        let lime_per_na2co3 = cao_per_na2co3 / lime_share;
        // A kilogram of Na2CO3's worth, of the soda ash and quicklime as held.
        let (reference, held_na2co3_kg) =
            self.soda_draw_by_na2co3(1.0, soap_soda_lot, road, region, to)?;
        let Some(soda_ref) = reference.lot.filter(|_| held_na2co3_kg > 0.0) else {
            return Ok(Err(AmmoniaLimit::SodaAsh));
        };
        let soda_ref = soda_ref.scaled(1.0 / held_na2co3_kg);
        let Some(lime_ref) = self.dry_store_take(QUICKLIME, lime_per_na2co3)? else {
            return Ok(Err(AmmoniaLimit::Quicklime));
        };
        let lime_ref = lime_ref.scaled(lime_per_na2co3 / lot_kg(&lime_ref)?);
        let pot = causticizing_pot(&soda_ref, &lime_ref, water_per_na2co3)?;
        let lye = causticize(&pot, causticize_settings()?, e)
            .map_err(error)?
            .lye;
        let c = Causticizing {
            lime_per_na2co3,
            water_per_na2co3,
            hydroxide_per_na2co3: hydroxide_mol(&lye),
        };
        if c.hydroxide_per_na2co3 <= 0.0 {
            return Err(error("causticizing makes no lye"));
        }
        let na2co3_kg = hydroxide / c.hydroxide_per_na2co3 * LYE_MARGIN;
        let (soda, held_na2co3_kg) =
            self.soda_draw_by_na2co3(na2co3_kg, soap_soda_lot, road, region, to)?;
        if held_na2co3_kg < na2co3_kg - 1e-6 {
            return Ok(Err(AmmoniaLimit::SodaAsh));
        }
        let lime_kg = held_na2co3_kg * c.lime_per_na2co3;
        let lime = self.plan_item(road, region, QUICKLIME, lime_kg, to)?;
        if lime.kg < lime_kg - 1e-6 {
            return Ok(Err(AmmoniaLimit::Quicklime));
        }
        Ok(Ok(LyeNeeds {
            water_kg: held_na2co3_kg * c.water_per_na2co3,
            soda,
            lime,
            hydroxide_mol: hydroxide,
        }))
    }

    /// The draws of a day charging `coke_kg`, or what falls short.
    #[allow(clippy::too_many_arguments)] // One day's shared accounts.
    fn coal_day_needs(
        &self,
        shift: &CoalShift<'_>,
        coke_kg: f64,
        pool: &PowerPool,
        road: &mut Haul,
        region: &Region,
        node: u32,
        available: u64,
    ) -> Result<std::result::Result<CoalNeeds, AmmoniaLimit>> {
        let t = shift.template;
        let e = elements()?;
        let to = shift.position;
        let boiler = &power::settings().map_err(error)?.boiler;
        let coke = self.plan_item(road, region, COKE, coke_kg, to)?;
        if coke.kg < coke_kg * (1.0 - 1e-9) {
            return Ok(Err(AmmoniaLimit::Coke));
        }
        let mut freight = coke.freight;
        let energy = t.drive_energy(shift.drive.core()).map_err(error)?;
        let engine_steam_kg = energy.steam_kg * coke_kg;
        let mut power_parts = Vec::new();
        let mut need: BTreeMap<KilnFuel, f64> = BTreeMap::new();
        if shift.drive == CompressorDrive::Electric {
            let load_kw = energy.electric_j * shift.full_kg / 3.6e6 / 24.0;
            let hours = 24.0 * coke_kg / shift.full_kg;
            let plan = pool.plan(shift.cell, load_kw, hours)?;
            if plan.hours + 1e-9 < hours {
                return Ok(Err(AmmoniaLimit::Power));
            }
            for part in &plan.parts {
                let supply = &pool.supplies[part.index];
                let mut kg = 0.0;
                if part.steam_kg > 0.0 {
                    let Some((combustion, reach)) =
                        self.fuel_supply(supply.fuel, road, region, to)?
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
        }
        // The works' own boiler on coal (beside any power house's).
        let boiler_steam_kg = engine_steam_kg + t.process_steam_kg(e).map_err(error)? * coke_kg;
        let Some((combustion, reach)) = self.fuel_supply(KilnFuel::Coal, road, region, to)? else {
            return Ok(Err(AmmoniaLimit::Fuel));
        };
        let boiler_coal_kg = Self::steam_fuel_kg(boiler_steam_kg, combustion)?;
        let total = need.entry(KilnFuel::Coal).or_default();
        *total += boiler_coal_kg;
        if *total > reach + 1e-6 {
            return Ok(Err(AmmoniaLimit::Fuel));
        }
        for (fuel, kg) in &need {
            freight += self.fuel_take(*fuel, *kg, road, region, to)?.freight();
        }
        // The caustic for the last CO2: the warehouse's first.
        let mut hydroxide = 2.0 * t.caustic_co2_mol * coke_kg;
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
        let lye = if hydroxide > 1e-9 * 2.0 * t.caustic_co2_mol * coke_kg {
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
            + (t.scrub_water_mol + t.purge_scrub_water_mol) * coke_kg * water_molar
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
        // BUG1: with the power houses' boilers, every withdrawal of the day
        // fits (checked last, as HP1d's).
        let own = water_kg.ceil().max(1.0) as u64;
        if !self.day_water_fits(pool, &power_parts, (node, own))? {
            return Ok(Err(AmmoniaLimit::Water));
        }
        Ok(Ok(CoalNeeds {
            coke,
            power_parts,
            boiler_coal_kg,
            engine_steam_kg,
            water_kg,
            caustic,
            lye,
            freight,
        }))
    }

    /// One day of a coal synthesis gas works.
    pub(super) fn step_coal_ammonia_works(
        &mut self,
        works: &mut Works,
        input: AmmoniaWorksInput,
        day: u64,
        emissions: &mut Vec<chemifacta_environment::Emission>,
        at: Today<'_>,
        pool: &mut PowerPool,
    ) -> Result<std::result::Result<(WorksRecord, u64), WorksReason>> {
        let e = elements()?;
        let pos = works.position;
        let cell = terrain_cell(at.region, pos)?;
        let Some(store) = self.works_store.get(COKE).cloned() else {
            return Ok(Err(WorksReason::NoCoke));
        };
        let template: Arc<CoalPlantTemplate> =
            coal_plant::template(input.conditions(), composition(&store)?).map_err(error)?;
        let per = template.ammonia_kg_per_kg_coke(e).map_err(error)?;
        let full_kg = works.grams_per_day as f64 / 1000.0 / per;
        let shift = CoalShift {
            template: &template,
            drive: input.drive,
            position: pos,
            cell,
            full_kg,
        };
        let node = self.water_node_at_works(pos)?;
        // The coke the road reaches, then the longest part of the day that
        // the drive, the boiler coal, the water, the caustic and the funds
        // allow.
        let reach = self.plan_item(at.road, at.region, COKE, full_kg, pos)?;
        let mut take = full_kg;
        let mut limit = None;
        if reach.kg < full_kg * (1.0 - 1e-9) {
            if reach.kg <= 0.0 {
                return Ok(Err(WorksReason::NoCoke));
            }
            take = reach.kg;
            limit = Some(AmmoniaLimit::Coke);
        }
        let needs = match self.coal_day_needs(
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
                    if mid <= 1e-9 * full_kg {
                        break;
                    }
                    match self.coal_day_needs(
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
                        limit = Some(short);
                        needs
                    }
                    None => return Ok(Err(short.reason())),
                }
            }
        };

        // The coke: its ash and the producer's lost carbon to the land.
        let coke = self
            .store_take_parts(COKE, &needs.coke.parts)?
            .ok_or_else(|| error("ammonia works coke"))?;
        let coke_kg = lot_kg(&coke)?;
        let charge = CokeCharge::from_lot(&coke, e).map_err(error)?;
        let mut ash = charge.ash.clone();
        if template.ash_carbon_mol > 0.0 {
            ash.push(template.ash_carbon(coke_kg));
        }
        self.release_waste(
            works,
            "generator-ash",
            Lot::new(COAL_ASH_RECORD, "", ash),
            day,
        )?;
        // The power houses, then the works' own boiler.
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

        // River water in. What stays in the process or the products is the
        // generators' and the shift's steam, the washes', the causticizing
        // water and the engine's steam; the condensed water and the wash
        // water come back, with the coke's sulphur.
        let water_molar = molar_mass_kg("H2O", e).map_err(error)?;
        let liters = needs.water_kg.ceil().max(1.0) as u64;
        let parcel = self.environment.extract_water(node, liters)?;
        self.works_account.inputs.add_stock(&parcel)?;
        let lye_water_kg = needs.lye.as_ref().map_or(0.0, |l| l.water_kg);
        let engine_steam_kg = needs.engine_steam_kg;
        let kept_kg = (template.generator_steam_mol
            + template.shift_steam_mol
            + template.scrub_water_mol
            + template.purge_scrub_water_mol)
            * coke_kg
            * water_molar
            + lye_water_kg
            + engine_steam_kg;
        let kept_ug = ((kept_kg * 1e9).round() as u128).min(parcel.water_mass().0);
        let mut back = parcel;
        let kept = Stock::new([(Chemical::new("H2O", Phase::Liquid)?, Micrograms(kept_ug))])?;
        super::super::super::subtract(&mut back, &kept)?;
        let returned_kg = template.water_returned_mol * coke_kg * water_molar;
        let sulfide_kg =
            template.hydrogen_sulfide_mol * coke_kg * molar_mass_kg("H2S", e).map_err(error)?;
        let mut parts: Vec<(Chemical, f64)> =
            vec![(Chemical::new("H2O", Phase::Liquid)?, returned_kg)];
        if sulfide_kg > 0.0 {
            parts.push((Chemical::new("H2S", Phase::Aqueous)?, sulfide_kg));
        }
        let returned = super::super::super::kg_stock(parts)?;
        super::super::super::merge(&mut back, &returned)?;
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

        // The generators' air in; their blow gas, the wash's off-gas, the
        // loop's vent and the lost ammonia out.
        let air = template.air.scaled(coke_kg);
        let air_stock = super::super::super::kg_stock(gas_flue(&air)?)?;
        self.works_account.inputs.add_stock(&air_stock)?;
        let mut off = template
            .blow_gas
            .plus(&template.released)
            .plus(&template.purge_vent)
            .plus(&template.leak)
            .scaled(coke_kg);
        off.ammonia += template.ammonia_loss_mol * coke_kg;
        self.emit_flue(works, "synthesis-vent", gas_flue(&off)?, day, emissions)?;

        // The last CO2 into caustic: the warehouse's, then the works' lye.
        let co2 = template.caustic_co2_mol * coke_kg;
        let from_store: f64 = needs.caustic.iter().map(|c| c.2).sum();
        let from_lye = needs.lye.as_ref().map_or(0.0, |l| l.hydroxide_mol);
        let hydroxide = (from_store + from_lye).max(1e-300);
        let mut caustic_kg = 0.0;
        for (item, plan, oh) in &needs.caustic {
            let portion = self
                .store_take_parts(item, &plan.parts)?
                .ok_or_else(|| error("ammonia works caustic"))?;
            caustic_kg += lot_kg(&portion)?;
            let spent = plant::carbonated_liquor(&portion, co2 * oh / hydroxide).map_err(error)?;
            self.release_waste(works, "co2-wash", spent, day)?;
        }
        let (mut soda_ash_kg, mut quicklime_kg) = (0.0, 0.0);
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
            soda_ash_kg = lot_kg(&soda)?;
            quicklime_kg = lot_kg(&lime)?;
            let pot = causticizing_pot(&soda, &lime, lye.water_kg)?;
            let out = causticize(&pot, causticize_settings()?, e).map_err(error)?;
            if let Some(mud) = out.mud {
                self.release_waste(works, "causticize-mud", mud, day)?;
            }
            let spent = plant::carbonated_liquor(&out.lye, co2 * lye.hydroxide_mol / hydroxide)
                .map_err(error)?;
            self.release_waste(works, "co2-wash", spent, day)?;
        }

        // The products.
        let liquid_nh3_mol = template.liquid_ammonia_mol * coke_kg;
        let ammonia = Lot::new(
            plant::LIQUID_AMMONIA_RECORD,
            "",
            [
                ("species.legacy_032", "NH3", liquid_nh3_mol),
                (
                    "species.legacy_001",
                    "H2O",
                    template.liquid_water_mol * coke_kg,
                ),
            ]
            .into_iter()
            .filter(|(_, _, mol)| *mol > 0.0)
            .map(|(record, formula, mol)| Component::Chemical {
                record: record.into(),
                formula: formula.into(),
                phase: "l".into(),
                mol,
            })
            .collect(),
        );
        let ammonia_kg = per * coke_kg;
        let ammonia_lot_kg = lot_kg(&ammonia)?;
        self.store_add_at(LIQUID_AMMONIA, ammonia, Some(pos))?;
        let washed_nh3_mol = template.washed_ammonia_mol * coke_kg;
        let share = plant::plant_params()
            .map_err(error)?
            .ammonia_water_mass_fraction;
        let nh3_molar = molar_mass_kg("NH3", e).map_err(error)?;
        let water_ammonia_kg = washed_nh3_mol * nh3_molar / share;
        let mut outputs_kg = BTreeMap::from([(LIQUID_AMMONIA.to_owned(), ammonia_lot_kg)]);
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

        if let Some(st) = works.ammonia.as_mut() {
            st.catalyst_days_left = st.catalyst_days_left.saturating_sub(1);
        }
        let record = AmmoniaRecord {
            ammonia_kg,
            hydrogen_kg: 0.0,
            burnt_hydrogen_kg: 0.0,
            drive: input.drive,
            electric_kwh: energy_kwh(&template, input.drive, coke_kg)?,
            steam_t: engine_steam_kg / 1000.0,
            coal_kg: boiler_coal_kg,
            outlet_ammonia_fraction: template.outlet_ammonia_fraction,
            ammonia_water_kg: water_ammonia_kg,
            water_t: liters as f64 / 1000.0,
            limit,
            coal_gas: Some(CoalGasRecord {
                coke_kg,
                producer_share: template.producer_share,
                wash_water_kg: template.scrub_water_mol * coke_kg * water_molar,
                copper_makeup_kg: template.ammonia_loss_mol * coke_kg * nh3_molar,
                caustic_kg,
                soda_ash_kg,
                quicklime_kg,
            }),
            air_separation: None,
            coke_oven_gas: None,
        };
        let freight = charge_value(needs.freight)?;
        Ok(Ok((
            WorksRecord {
                input_kg: coke_kg,
                outputs_kg,
                ammonia: Some(record),
                ..WorksRecord::empty(day)
            },
            freight,
        )))
    }
}

fn energy_kwh(template: &CoalPlantTemplate, drive: CompressorDrive, coke_kg: f64) -> Result<f64> {
    let energy = template.drive_energy(drive.core()).map_err(error)?;
    Ok(energy.electric_j * coke_kg / 3.6e6)
}
