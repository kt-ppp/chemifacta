//! CER1d (docs/design/cer1-ceramics.md CER1d decisions 1 and 4;
//! docs/process/CER1d.md): a glassworks' and a lime kiln's day.
//!
//! **Glassworks.** The set batch a day (sand, soda ash, limestone and cullet
//! by their proportions) is drawn from the warehouse, the cheapest haul
//! first (MET1d-3): sand and limestone lots, the region's soda ash (the soda
//! factories' warehouses and the depot of soda ash from other regions; never
//! bought at the city, GLMKT1a 2), and the warehouse's own glass as cullet.
//! When a raw material is short the batch is cut to it (a missing cullet
//! only takes the cullet out). The glass core melts it at the furnace's
//! temperature and hold (data/ceramics/kilns.toml: the crucible furnace or,
//! after the retrofit, the regenerative furnace); a batch that does not melt
//! stops the works before anything is taken. The fuel comes from the kiln
//! heat balance (`chemifacta_core::kiln`): the wall loss of the furnace's
//! size is paid first, so a short fuel cuts the batch. The glass (with its
//! grade: colour, stones, bubbles) goes to the warehouse at the works; the
//! batch's CO2 and steam and the fuel's flue gas go into the air, the fuel's
//! ash is a released lot on the land.
//!
//! **Lime kiln.** The set limestone a day, the lime core's burn at the
//! kiln's temperature (the whole stone burns: no rate), the fuel by the same
//! balance; the quicklime to the warehouse at the kiln.
//!
//! The fuel's heat per kg is taken from the mixture of the fuel the works
//! can reach by road [simplification: the lots burned first are the cheapest
//! to haul and may differ a little from the mixture].
use super::*;
use chemifacta_core::{
    glass::{
        self,
        model::{GlassColor, Level, MeltState},
    },
    kiln::{self, GlassFurnace, KilnHeat},
    metallurgy::{
        lot::{Component, species_molar_mass_formula},
        thermo::Species,
    },
    porcelain::{self as porcelain_core, AbsorptionClass, Condition},
};

/// The depot cargo of soda ash received from other regions.
pub(super) const SODA_ASH_CARGO: &str = "soda_ash";
/// The soda-ash component of the warehouses (measured by the market).
pub(super) const SODA_ASH: &str = "Na2CO3";
/// Below this share of the set charge the works does not fire (as the
/// blast furnace's hundredth).
pub(super) const MIN_SHARE: f64 = 0.01;

/// Where a glassworks' soda ash comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum SodaSource {
    Factory(u64),
    Depot,
}

/// A share of the region's soda ash, the cheapest haul first.
pub(super) struct SodaDraw {
    /// (source, µg to take, freight silver per kg).
    pub(super) parts: Vec<(SodaSource, u128, f64)>,
    pub(super) kg: f64,
    /// The composition of the draw (for the plan).
    pub(super) lot: Option<Lot>,
}
impl SodaDraw {
    pub(super) fn freight(&self, share: f64) -> f64 {
        self.parts
            .iter()
            .map(|(_, ug, rate)| ((*ug as f64) * share).floor() / 1e9 * rate)
            .sum()
    }
}

/// How a day's fuel is taken.
pub(super) enum FuelTake {
    Lots(Box<Draw>),
    Item(&'static str, ItemPlan),
}
impl FuelTake {
    pub(super) fn freight(&self) -> f64 {
        match self {
            Self::Lots(d) => d.freight(1.0),
            Self::Item(_, p) => p.freight,
        }
    }
}

/// The grade code of a melt (`colour/stones/bubbles`, the codes of
/// `crate::GlassGrade`).
pub fn grade_code(lot: &Lot) -> String {
    let melt = lot.glass.as_ref().map(|g| &g.melt);
    let color = match melt.and_then(|m| m.color) {
        Some(GlassColor::Colorless) => "colorless",
        Some(GlassColor::PaleGreen) => "pale_green",
        Some(GlassColor::Green) => "green",
        Some(GlassColor::DarkGreen) | None => "dark_green",
    };
    let level = |l: Option<Level>| match l {
        Some(Level::None) => "none",
        Some(Level::Few) => "few",
        Some(Level::Many) | None => "many",
    };
    crate::GlassGrade {
        color: color.into(),
        stones: level(melt.and_then(|m| m.stones)).into(),
        bubbles: level(melt.and_then(|m| m.bubbles)).into(),
    }
    .code()
}

/// A soda-ash stock as a lot for the glass core: its Na2CO3 as soda ash,
/// anything else as an unresolved mass of its formula (it passes into the
/// glass as one of its other oxides) [simplification].
pub(super) fn soda_lot(stock: &Stock) -> Result<Lot> {
    let e = elements()?;
    // The stock's chemicals carry normalized formulas.
    let soda = Chemical::new(SODA_ASH, Phase::Solid)?;
    let mut components = Vec::new();
    for (c, m) in stock.entries() {
        let kg = m.0 as f64 / 1e9;
        if kg <= 0.0 {
            continue;
        }
        if *c == soda {
            components.push(Component::Chemical {
                record: "species.legacy_027".into(),
                formula: SODA_ASH.into(),
                phase: "s".into(),
                mol: kg / species_molar_mass_formula(SODA_ASH, e).map_err(error)?,
            });
        } else {
            components.push(Component::Unresolved {
                record: format!("soda-ash:{}", c.formula()),
                mass_kg: kg,
            });
        }
    }
    Ok(Lot::new(
        glass::lots::MATERIAL_SODA_ASH,
        "soda-ash",
        components,
    ))
}

/// Chemicals of a lot's gas (CO2 and steam, mol) as a flue list.
pub(super) fn gas_list(off_gas: &BTreeMap<String, f64>) -> Result<Vec<(Chemical, f64)>> {
    let e = elements()?;
    let mut out = Vec::new();
    for (formula, mol) in off_gas {
        if *mol <= 0.0 {
            continue;
        }
        let kg = mol * species_molar_mass_formula(formula, e).map_err(error)?;
        out.push((Chemical::new(formula, Phase::Gas)?, kg));
    }
    Ok(out)
}

pub(super) fn ash_record(fuel: KilnFuel) -> &'static str {
    match fuel {
        KilnFuel::Coal => "material.coal_ash",
        KilnFuel::Charcoal | KilnFuel::Wood => WOOD_ASH_RECORD,
    }
}

/// BUG2: the mass share of free lime (CaO) in a quicklime lot. The kilns'
/// quicklime keeps the stone's silica as larnite and quartz, so it is not
/// pure.
pub fn free_lime_share(lot: &Lot) -> Result<f64> {
    let mol: f64 = lot
        .components
        .iter()
        .map(|c| match c {
            Component::Phase {
                species: Species::Lime,
                mol,
            } => *mol,
            Component::Chemical { formula, mol, .. } if formula == "CaO" => *mol,
            _ => 0.0,
        })
        .sum();
    let total = lot_kg(lot)?;
    let cao = species_molar_mass_formula("CaO", elements()?).map_err(error)?;
    Ok(if total > 0.0 {
        (mol * cao / total).min(1.0)
    } else {
        0.0
    })
}

/// The Na2CO3 of a soda ash stock, µg.
fn na2co3_micrograms(stock: &Stock) -> Result<u128> {
    let soda = Chemical::new(SODA_ASH, Phase::Solid)?;
    Ok(stock.entries().get(&soda).map_or(0, |m| m.0))
}

pub(super) fn kiln_error(e: chemifacta_core::metallurgy::Error) -> RegionalError {
    error(e)
}

impl RegionalIndustry {
    /// CER1d / FAT1d: the stocks held by `FactoryProduct` factory warehouses
    /// and the matching inter-region `depot` cargo.
    pub(super) fn product_depot_stocks(
        &self,
        product: super::super::FactoryProduct,
        depot_cargo: &str,
    ) -> Result<Vec<(SodaSource, Option<Position>, &Stock)>> {
        let mut out = Vec::new();
        for (id, f) in &self.factories {
            if f.product() != product {
                continue;
            }
            if let Some(stock) = self.warehouse.get(id)
                && mass(stock)? > 0
            {
                out.push((SodaSource::Factory(*id), Some(f.position), stock));
            }
        }
        if let Some(stock) = self.depot.get(depot_cargo)
            && mass(stock)? > 0
        {
            out.push((SodaSource::Depot, None, stock));
        }
        Ok(out)
    }
    /// CER1d: the soda ash the region holds for a glassworks: the soda
    /// factories' warehouses (by factory id) and the depot of soda ash from
    /// other regions, with where each lies.
    pub(super) fn soda_stocks(&self) -> Result<Vec<(SodaSource, Option<Position>, &Stock)>> {
        self.product_depot_stocks(super::super::FactoryProduct::SodaAsh, SODA_ASH_CARGO)
    }
    /// BUG2: the mass share of Na2CO3 in factory `id`'s soda ash, or None
    /// with none in its warehouse.
    pub fn factory_na2co3_share(&self, id: u64) -> Result<Option<f64>> {
        let Some(stock) = self.warehouse.get(&id) else {
            return Ok(None);
        };
        let total = mass(stock)?;
        let pure = na2co3_micrograms(stock)?;
        Ok((total > 0 && pure > 0).then(|| pure as f64 / total as f64))
    }
    /// BUG2: the Na2CO3 of all the soda ash the region holds, kg.
    pub(super) fn soda_na2co3_kg(&self) -> Result<f64> {
        let mut ug = 0u128;
        for (_, _, s) in self.soda_stocks()? {
            ug += na2co3_micrograms(s)?;
        }
        Ok(ug as f64 / 1e9)
    }
    /// BUG2: the free lime share of the warehouse's quicklime (0 without).
    pub(super) fn quicklime_free_lime_share(&self) -> Result<f64> {
        self.works_store
            .get(QUICKLIME)
            .map_or(Ok(0.0), free_lime_share)
    }
    /// BUG2: the soda ash holding `na2co3_kg` of Na2CO3, the cheapest haul
    /// first, and the Na2CO3 it holds, kg. Pure soda ash is drawn exactly as
    /// by its mass (`product_depot_draw`).
    pub(super) fn soda_draw_by_na2co3(
        &self,
        na2co3_kg: f64,
        convert: fn(&Stock) -> Result<Lot>,
        road: &mut Haul,
        region: &Region,
        to: Position,
    ) -> Result<(SodaDraw, f64)> {
        let mut ordered = Vec::new();
        for (source, place, stock) in self.soda_stocks()? {
            if let Some(rate) = road.per_kg(region, road.at(place), to)? {
                ordered.push((source, rate, stock));
            }
        }
        ordered.sort_by(|a, b| a.1.total_cmp(&b.1).then_with(|| a.0.cmp(&b.0)));
        let mut left = (na2co3_kg.max(0.0) * 1e9).floor() as u128;
        let mut got = 0u128;
        let mut draw = SodaDraw {
            parts: Vec::new(),
            kg: 0.0,
            lot: None,
        };
        // A few µg of rounding left over are not worth another source.
        const DONE_UG: u128 = 10;
        for (source, rate, stock) in ordered {
            if left == 0 || (got > 0 && left <= DONE_UG) {
                break;
            }
            let total = mass(stock)?;
            let pure = na2co3_micrograms(stock)?;
            if total == 0 || pure == 0 {
                continue;
            }
            let wanted = if pure >= total {
                left
            } else {
                left.checked_mul(total)
                    .ok_or_else(|| error("soda ash draw"))?
                    .div_ceil(pure)
            };
            let take = wanted.min(total);
            if take == 0 {
                continue;
            }
            let portion = super::super::portion(stock, take, total)?;
            let held = na2co3_micrograms(&portion)?;
            left = left.saturating_sub(held);
            got += held;
            let part = convert(&portion)?;
            draw.kg += take as f64 / 1e9;
            draw.lot = Some(match draw.lot {
                Some(l) => l.merged(&part).map_err(error)?,
                None => part,
            });
            draw.parts.push((source, take, rate));
        }
        Ok((draw, got as f64 / 1e9))
    }
    /// kg of soda ash a glassworks could take (all places).
    pub fn glassworks_soda_ash_kg(&self) -> Result<f64> {
        let mut ug = 0u128;
        for (_, _, s) in self.soda_stocks()? {
            ug += mass(s)?;
        }
        Ok(ug as f64 / 1e9)
    }
    #[allow(clippy::too_many_arguments)]
    pub(super) fn product_depot_draw(
        &self,
        product: super::super::FactoryProduct,
        depot_cargo: &str,
        convert: fn(&Stock) -> Result<Lot>,
        kg: f64,
        road: &mut Haul,
        region: &Region,
        to: Position,
    ) -> Result<SodaDraw> {
        let mut ordered = Vec::new();
        for (source, place, stock) in self.product_depot_stocks(product, depot_cargo)? {
            if let Some(rate) = road.per_kg(region, road.at(place), to)? {
                ordered.push((source, rate, stock));
            }
        }
        ordered.sort_by(|a, b| a.1.total_cmp(&b.1).then_with(|| a.0.cmp(&b.0)));
        let mut left = (kg.max(0.0) * 1e9).floor() as u128;
        let mut draw = SodaDraw {
            parts: Vec::new(),
            kg: 0.0,
            lot: None,
        };
        for (source, rate, stock) in ordered {
            if left == 0 {
                break;
            }
            let total = mass(stock)?;
            let take = left.min(total);
            if take == 0 {
                continue;
            }
            left -= take;
            let part = convert(&super::super::portion(stock, take, total)?)?;
            draw.kg += take as f64 / 1e9;
            draw.lot = Some(match draw.lot {
                Some(l) => l.merged(&part).map_err(error)?,
                None => part,
            });
            draw.parts.push((source, take, rate));
        }
        Ok(draw)
    }
    pub(super) fn dry_take_product_depot(
        &self,
        depot_cargo: &str,
        convert: fn(&Stock) -> Result<Lot>,
        draw: &SodaDraw,
        share: f64,
    ) -> Result<Option<Lot>> {
        let mut taken = Stock::default();
        for (source, ug, _) in &draw.parts {
            let take = ((*ug as f64) * share).floor() as u128;
            if take == 0 {
                continue;
            }
            let stock = match source {
                SodaSource::Factory(id) => self.warehouse.get(id),
                SodaSource::Depot => self.depot.get(depot_cargo),
            }
            .ok_or_else(|| error("works warehouse draw"))?;
            let total = mass(stock)?;
            let part = super::super::portion(stock, take.min(total), total)?;
            merge(&mut taken, &part)?;
        }
        if mass(&taken)? == 0 {
            return Ok(None);
        }
        Ok(Some(convert(&taken)?))
    }
    pub(super) fn take_product_depot(
        &mut self,
        depot_cargo: &str,
        convert: fn(&Stock) -> Result<Lot>,
        draw: &SodaDraw,
        share: f64,
    ) -> Result<Option<Lot>> {
        let mut taken = Stock::default();
        for (source, ug, _) in &draw.parts {
            let take = ((*ug as f64) * share).floor() as u128;
            if take == 0 {
                continue;
            }
            let stock = match source {
                SodaSource::Factory(id) => self.warehouse.get(id),
                SodaSource::Depot => self.depot.get(depot_cargo),
            }
            .cloned()
            .ok_or_else(|| error("works warehouse draw"))?;
            let total = mass(&stock)?;
            let part = super::super::portion(&stock, take.min(total), total)?;
            let mut rest = stock;
            super::super::subtract(&mut rest, &part)?;
            match source {
                SodaSource::Factory(id) => {
                    self.warehouse.insert(*id, rest);
                }
                SodaSource::Depot => {
                    if mass(&rest)? == 0 {
                        self.depot.remove(depot_cargo);
                    } else {
                        self.depot.insert(depot_cargo.into(), rest);
                    }
                }
            }
            merge(&mut self.lots_issued, &part)?;
            merge(&mut taken, &part)?;
        }
        if mass(&taken)? == 0 {
            return Ok(None);
        }
        Ok(Some(convert(&taken)?))
    }
    pub(super) fn soda_draw(
        &self,
        kg: f64,
        road: &mut Haul,
        region: &Region,
        to: Position,
    ) -> Result<SodaDraw> {
        self.product_depot_draw(
            super::super::FactoryProduct::SodaAsh,
            SODA_ASH_CARGO,
            soda_lot,
            kg,
            road,
            region,
            to,
        )
    }
    /// Take `share` of a soda draw: it leaves the warehouses (and the
    /// regional mass account, as an issued lot).
    pub(super) fn take_soda(&mut self, draw: &SodaDraw, share: f64) -> Result<Option<Lot>> {
        self.take_product_depot(SODA_ASH_CARGO, soda_lot, draw, share)
    }
    /// Every coal lot of the warehouse (whole lots, seam lots, received).
    fn coal_lot_keys(&self) -> Vec<LotKey> {
        self.warehouse_lots()
            .into_iter()
            .filter(|(_, y)| y.lot.material == "material.coal")
            .map(|(k, _)| k)
            .collect()
    }
    /// Up to `kg` of the warehouse lots `keys`, the cheapest haul first.
    fn draw_keys(
        &self,
        keys: &[LotKey],
        kg: f64,
        road: &mut Haul,
        region: &Region,
        to: Position,
    ) -> Result<Draw> {
        let mut left = (kg.max(0.0) * 1e9).floor() as u128;
        let mut draw = Draw {
            parts: Vec::new(),
            lot: None,
            kg: 0.0,
        };
        for (key, rate) in self.lots_by_freight(keys, road, region, to)? {
            if left == 0 {
                break;
            }
            let yard = self
                .warehouse_lot(&key)
                .ok_or_else(|| error("kiln fuel lot"))?;
            let total = mass(&yard.stock)?;
            let take = left.min(total);
            if take == 0 {
                continue;
            }
            left -= take;
            let part = yard.lot.scaled(take as f64 / total as f64);
            draw.kg += take as f64 / 1e9;
            draw.lot = Some(match draw.lot {
                Some(lot) => lot.merged(&part).map_err(error)?,
                None => part,
            });
            draw.parts.push((key, take, rate));
        }
        Ok(draw)
    }
    /// Whether the warehouse holds any of a kiln fuel.
    pub(super) fn kiln_fuel_held(&self, fuel: KilnFuel) -> Result<bool> {
        Ok(match self.fuel_item(fuel) {
            None => !self.coal_lot_keys().is_empty(),
            Some(item) => self.works_item_kg(item)? > 0.0,
        })
    }
    /// The fuel the works can reach by road: its mixture (1 kg) and kg.
    pub(super) fn fuel_reach(
        &self,
        fuel: KilnFuel,
        road: &mut Haul,
        region: &Region,
        to: Position,
    ) -> Result<Option<(Lot, f64)>> {
        let (lot, kg) = match self.fuel_item(fuel) {
            None => {
                let d = self.draw_keys(&self.coal_lot_keys(), f64::INFINITY, road, region, to)?;
                match d.lot {
                    Some(l) => (l, d.kg),
                    None => return Ok(None),
                }
            }
            Some(item) => {
                let plan = self.plan_item(road, region, item, f64::INFINITY, to)?;
                let Some(held) = self.works_store.get(item) else {
                    return Ok(None);
                };
                (held.clone(), plan.kg)
            }
        };
        if kg <= 0.0 {
            return Ok(None);
        }
        let lot_mass = lot_kg(&lot)?;
        Ok(Some((lot.scaled(1.0 / lot_mass), kg)))
    }
    pub(super) fn fuel_take(
        &self,
        fuel: KilnFuel,
        kg: f64,
        road: &mut Haul,
        region: &Region,
        to: Position,
    ) -> Result<FuelTake> {
        Ok(match self.fuel_item(fuel) {
            None => FuelTake::Lots(Box::new(self.draw_keys(
                &self.coal_lot_keys(),
                kg,
                road,
                region,
                to,
            )?)),
            Some(item) => FuelTake::Item(item, self.plan_item(road, region, item, kg, to)?),
        })
    }
    /// Take the planned fuel (coal lots leave the regional account and
    /// enter the works'; the works' own wood and charcoal are already in
    /// it).
    pub(super) fn take_fuel(&mut self, take: &FuelTake) -> Result<Option<Lot>> {
        match take {
            FuelTake::Lots(d) => {
                let lot = self.take_draw(d, 1.0)?;
                if let Some(l) = &lot {
                    self.works_account.inputs.add_lot(l)?;
                }
                Ok(lot)
            }
            FuelTake::Item(item, plan) => self.store_take_parts(item, &plan.parts),
        }
    }
    /// Burn a kiln's fuel: its flue gas into the air, its ash on the land.
    pub(super) fn burn_fuel(
        &mut self,
        works: &Works,
        fuel: KilnFuel,
        lot: &Lot,
        day: u64,
        emissions: &mut Vec<chemifacta_environment::Emission>,
    ) -> Result<()> {
        let (flue, air) = combustion(&lot_elements(&without_ash(lot))?)?;
        self.works_account.inputs.add_elements(&air);
        self.emit_flue(works, "kiln-flue", flue, day, emissions)?;
        self.release_lot(
            works.id,
            &format!("fuel-ash:{}", fuel.code()),
            ReleaseTo::Land,
            works.position,
            ash_of(lot, ash_record(fuel)),
            day,
        )
    }

    /// CER1d: the glass grades of the warehouse (code → kg).
    pub fn glass_grades(&self) -> &BTreeMap<String, f64> {
        &self.glass_grades
    }
    /// Keep the grade pool at the glass item's mass (empty without glass).
    fn sync_glass_grades(&mut self) -> Result<()> {
        let total = self.works_item_kg(GLASS)?;
        let sum: f64 = self.glass_grades.values().sum();
        if total <= 0.0 || sum <= 0.0 {
            self.glass_grades.clear();
            return Ok(());
        }
        let k = total / sum;
        for kg in self.glass_grades.values_mut() {
            *kg *= k;
        }
        self.glass_grades.retain(|_, kg| *kg > 0.0);
        Ok(())
    }
    /// Take the planned parts of the warehouse's glass (the grades in
    /// proportion).
    fn take_glass_parts(&mut self, parts: &[(Option<Position>, f64)]) -> Result<Option<Lot>> {
        let before = self.works_item_kg(GLASS)?;
        let lot = self.store_take_parts(GLASS, parts)?;
        let after = self.works_item_kg(GLASS)?;
        if before > 0.0 {
            for kg in self.glass_grades.values_mut() {
                *kg *= after / before;
            }
        }
        self.sync_glass_grades()?;
        Ok(lot)
    }

    pub(super) fn glassworks_ready(
        &self,
        works: &Works,
    ) -> Result<std::result::Result<(), WorksReason>> {
        let state = works
            .glassworks
            .ok_or_else(|| error("glassworks without its settings"))?;
        let i = state.input;
        if i.sand_kg_per_t > 0 && self.furnace_lots(SAND_MATERIAL).is_empty() {
            return Ok(Err(WorksReason::NoSand));
        }
        if i.soda_ash_kg_per_t > 0 && self.soda_stocks()?.is_empty() {
            return Ok(Err(WorksReason::NoSodaAsh));
        }
        if i.limestone_kg_per_t > 0 && self.furnace_lots(LIMESTONE_MATERIAL).is_empty() {
            return Ok(Err(WorksReason::NoLimestone));
        }
        if !self.kiln_fuel_held(i.fuel)? {
            return Ok(Err(WorksReason::NoFuel));
        }
        Ok(Ok(()))
    }

    pub(super) fn lime_kiln_ready(
        &self,
        works: &Works,
    ) -> Result<std::result::Result<(), WorksReason>> {
        let fuel = works
            .lime_fuel
            .ok_or_else(|| error("lime kiln without its fuel"))?;
        if self.furnace_lots(LIMESTONE_MATERIAL).is_empty() {
            return Ok(Err(WorksReason::NoLimestone));
        }
        if !self.kiln_fuel_held(fuel)? {
            return Ok(Err(WorksReason::NoFuel));
        }
        Ok(Ok(()))
    }

    /// One day of a glassworks (see the module notes).
    pub(super) fn melt_glass(
        &mut self,
        works: &Works,
        day: u64,
        emissions: &mut Vec<chemifacta_environment::Emission>,
        at: Today<'_>,
    ) -> Result<std::result::Result<(WorksRecord, u64), WorksReason>> {
        let e = elements()?;
        let state = works
            .glassworks
            .ok_or_else(|| error("glassworks without its settings"))?;
        let input = state.input;
        let pos = works.position;
        let rated_kg = works.grams_per_day as f64 / 1000.0;
        let sum = f64::from(input.parts_kg_per_t());
        let need = |part: u32| rated_kg * f64::from(part) / sum;
        let (n_sand, n_soda, n_lime, n_cullet) = (
            need(input.sand_kg_per_t),
            need(input.soda_ash_kg_per_t),
            need(input.limestone_kg_per_t),
            need(input.cullet_kg_per_t),
        );
        // The day's plan: nothing is taken until the batch melts, its fuel
        // and its freight are covered.
        let sand = self.draw(SAND_MATERIAL, n_sand, at.road, at.region, pos)?;
        let soda = self.soda_draw(n_soda, at.road, at.region, pos)?;
        let lime = self.draw(LIMESTONE_MATERIAL, n_lime, at.road, at.region, pos)?;
        if n_sand > 0.0 && sand.kg <= 0.0 {
            return Ok(Err(WorksReason::NoSand));
        }
        if n_soda > 0.0 && soda.kg <= 0.0 {
            return Ok(Err(WorksReason::NoSodaAsh));
        }
        if n_lime > 0.0 && lime.kg <= 0.0 {
            return Ok(Err(WorksReason::NoLimestone));
        }
        let mut raw_share: f64 = 1.0;
        for (have, needed) in [(sand.kg, n_sand), (soda.kg, n_soda), (lime.kg, n_lime)] {
            if needed > 0.0 {
                raw_share = raw_share.min(have / needed);
            }
        }
        let cullet_held = if n_cullet > 0.0 {
            self.plan_item(at.road, at.region, GLASS, f64::INFINITY, pos)?
                .kg
        } else {
            0.0
        };
        let Some((fuel_lot, fuel_reach)) = self.fuel_reach(input.fuel, at.road, at.region, pos)?
        else {
            return Ok(Err(WorksReason::NoFuel));
        };
        let fuel = kiln::fuel(&fuel_lot, e).map_err(kiln_error)?;
        // The batch at a share of the set day (cullet only as far as held).
        let glass_item = self.works_store.get(GLASS).cloned();
        let batch_at = |share: f64| -> Result<(Option<Lot>, f64)> {
            let mut batch: Option<Lot> = None;
            let mut add = |part: Option<Lot>| -> Result<()> {
                if let Some(p) = part
                    && !p.components.is_empty()
                {
                    batch = Some(glass::lots::add_to_batch(batch.take(), p).map_err(error)?);
                }
                Ok(())
            };
            for (d, needed) in [(&sand, n_sand), (&lime, n_lime)] {
                if needed > 0.0 {
                    add(d.lot.as_ref().map(|l| l.scaled(share * needed / d.kg)))?;
                }
            }
            if n_soda > 0.0 {
                add(soda
                    .lot
                    .as_ref()
                    .map(|l| l.scaled(share * n_soda / soda.kg)))?;
            }
            let cullet_kg = (n_cullet * share).min(cullet_held);
            if cullet_kg > 0.0
                && let Some(g) = &glass_item
            {
                add(Some(g.scaled(cullet_kg / lot_kg(g)?)))?;
            }
            Ok((batch, cullet_kg))
        };
        let rated_t = rated_kg / 1000.0;
        let day_heat = |batch: &Lot| -> Result<
            Option<(chemifacta_core::glass::model::MeltResult, KilnHeat)>,
        > {
            match kiln::glass_day(batch, state.furnace, rated_t, &fuel, e) {
                Ok(x) => Ok(Some(x)),
                Err(chemifacta_core::metallurgy::Error::Range(_))
                | Err(chemifacta_core::metallurgy::Error::Input(_)) => Ok(None),
                Err(other) => Err(error(other)),
            }
        };
        let melted = |m: &chemifacta_core::glass::model::MeltResult| {
            m.product
                .glass
                .as_ref()
                .is_some_and(|g| g.melt.state == MeltState::Melted)
        };
        let (Some(batch), _) = batch_at(raw_share)? else {
            return Ok(Err(WorksReason::NoSand));
        };
        let Some((melt, heat)) = day_heat(&batch)? else {
            return Ok(Err(WorksReason::NotMelting));
        };
        if !melted(&melt) {
            return Ok(Err(WorksReason::NotMelting));
        }
        // The fuel keeps the furnace hot first (its wall loss), then melts
        // what it can.
        let fuel_share = heat.charge_share(fuel_reach);
        if fuel_share < MIN_SHARE {
            return Ok(Err(WorksReason::NoFuel));
        }
        let share = raw_share * fuel_share;
        let (heat, cullet_kg) = if fuel_share < 1.0 {
            let (Some(batch), cullet) = batch_at(share)? else {
                return Ok(Err(WorksReason::NoFuel));
            };
            match day_heat(&batch)? {
                Some((_, h)) => (h, cullet),
                None => return Ok(Err(WorksReason::NotMelting)),
            }
        } else {
            (heat, batch_at(share)?.1)
        };
        let fuel_kg = heat.fuel_kg.min(fuel_reach);
        // The freight of the day, before anything is taken.
        let fraction = |needed: f64, have: f64| {
            if needed > 0.0 && have > 0.0 {
                (share * needed / have).min(1.0)
            } else {
                0.0
            }
        };
        let (f_sand, f_soda, f_lime) = (
            fraction(n_sand, sand.kg),
            fraction(n_soda, soda.kg),
            fraction(n_lime, lime.kg),
        );
        let cullet_plan = self.plan_item(at.road, at.region, GLASS, cullet_kg, pos)?;
        let fuel_plan = self.fuel_take(input.fuel, fuel_kg, at.road, at.region, pos)?;
        let freight = charge_value(
            sand.freight(f_sand)
                + soda.freight(f_soda)
                + lime.freight(f_lime)
                + cullet_plan.freight
                + fuel_plan.freight(),
        )?;
        if freight > at.available {
            return Ok(Err(WorksReason::OperatingFunds));
        }
        // Take the batch and the fuel.
        let mut parts = Vec::new();
        for lot in [
            self.take_draw(&sand, f_sand)?,
            self.take_soda(&soda, f_soda)?,
            self.take_draw(&lime, f_lime)?,
        ]
        .into_iter()
        .flatten()
        {
            // These left the regional account (issued lots).
            self.works_account.inputs.add_lot(&lot)?;
            parts.push(lot);
        }
        if cullet_plan.kg > 0.0
            && let Some(c) = self.take_glass_parts(&cullet_plan.parts)?
        {
            parts.push(c);
        }
        let mut batch: Option<Lot> = None;
        for p in parts {
            batch = Some(glass::lots::add_to_batch(batch, p).map_err(error)?);
        }
        let batch = batch.ok_or_else(|| error("glassworks batch"))?;
        let fuel_taken = self
            .take_fuel(&fuel_plan)?
            .ok_or_else(|| error("glassworks fuel"))?;
        let (melt, heat) =
            kiln::glass_day(&batch, state.furnace, rated_t, &fuel, e).map_err(kiln_error)?;
        // The batch's gas, the fuel's flue gas and ash.
        self.emit_flue(
            works,
            "glass-batch-gas",
            gas_list(&melt.off_gas_mol)?,
            day,
            emissions,
        )?;
        self.burn_fuel(works, input.fuel, &fuel_taken, day, emissions)?;
        let product = melt.product.clone();
        let grade = grade_code(&product);
        let glass_kg = lot_kg(&product)?;
        self.store_add_at(GLASS, product, Some(pos))?;
        *self.glass_grades.entry(grade.clone()).or_default() += glass_kg;
        self.sync_glass_grades()?;
        Ok(Ok((
            WorksRecord {
                day,
                input_kg: lot_kg(&batch)?,
                outputs_kg: [(GLASS.to_owned(), glass_kg)].into_iter().collect(),
                gas_m3: None,
                heating_gas_m3: None,
                coke_scrubber_nh3_kg: None,
                furnace: None,
                kiln: Some(KilnRecord {
                    fuel: input.fuel,
                    fuel_kg: lot_kg(&fuel_taken)?,
                    product_kg: glass_kg,
                    charge_share: share,
                    heat_short: fuel_share < 1.0,
                    furnace: Some(state.furnace),
                    grade: Some(grade),
                    absorption_percent: None,
                    merchant_silver: 0,
                    process_j: heat.process_j,
                    wall_j: heat.wall_j,
                    exit_k: heat.exit_k,
                }),
                superphosphate: None,
                wet_copper: None,
                lead_reverberatory: None,
                zinc_smelter: None,
                tin_smelter: None,
                bronze_foundry: None,
                tinplate: None,
                mercury: None,
                silver_patio: None,
                lead_blast: None,
                copper_smelter: None,
                silver_refinery: None,
                nuc: None,
                ammonium_sulfate: None,
                soap: None,
                power: None,
                chlor_alkali: None,
                ammonia: None,
                nitric: None,
                refinery: None,
                shale_retort: None,
                tar_distillery: None,
                alizarin: None,
                rubber: None,
                resin: None,
                ferm: None,
                cellulose: None,
                fire_refinery: None,
                electrolytic: None,
                haul_silver: 0,
                wages_silver: 0,
            },
            freight,
        )))
    }

    /// One day of a lime kiln (see the module notes).
    pub(super) fn burn_lime(
        &mut self,
        works: &Works,
        day: u64,
        emissions: &mut Vec<chemifacta_environment::Emission>,
        at: Today<'_>,
    ) -> Result<std::result::Result<(WorksRecord, u64), WorksReason>> {
        let e = elements()?;
        let fuel_kind = works
            .lime_fuel
            .ok_or_else(|| error("lime kiln without its fuel"))?;
        let pos = works.position;
        let rated_kg = works.grams_per_day as f64 / 1000.0;
        let stone = self.draw(LIMESTONE_MATERIAL, rated_kg, at.road, at.region, pos)?;
        let Some(stone_lot) = stone.lot.clone() else {
            return Ok(Err(WorksReason::NoLimestone));
        };
        let Some((fuel_lot, fuel_reach)) = self.fuel_reach(fuel_kind, at.road, at.region, pos)?
        else {
            return Ok(Err(WorksReason::NoFuel));
        };
        let fuel = kiln::fuel(&fuel_lot, e).map_err(kiln_error)?;
        let rated_t = rated_kg / 1000.0;
        let (_, heat) = kiln::lime_day(&stone_lot, rated_t, &fuel).map_err(kiln_error)?;
        let fuel_share = heat.charge_share(fuel_reach);
        if fuel_share < MIN_SHARE {
            return Ok(Err(WorksReason::NoFuel));
        }
        let heat = if fuel_share < 1.0 {
            kiln::lime_day(&stone_lot.scaled(fuel_share), rated_t, &fuel)
                .map_err(kiln_error)?
                .1
        } else {
            heat
        };
        let fuel_kg = heat.fuel_kg.min(fuel_reach);
        let fuel_plan = self.fuel_take(fuel_kind, fuel_kg, at.road, at.region, pos)?;
        let freight = charge_value(stone.freight(fuel_share) + fuel_plan.freight())?;
        if freight > at.available {
            return Ok(Err(WorksReason::OperatingFunds));
        }
        let charge = self
            .take_draw(&stone, fuel_share)?
            .ok_or_else(|| error("lime kiln limestone"))?;
        self.works_account.inputs.add_lot(&charge)?;
        let fuel_taken = self
            .take_fuel(&fuel_plan)?
            .ok_or_else(|| error("lime kiln fuel"))?;
        let (burnt, heat) = kiln::lime_day(&charge, rated_t, &fuel).map_err(kiln_error)?;
        self.emit_flue(
            works,
            "lime-stone-gas",
            gas_list(&burnt.off_gas_mol)?,
            day,
            emissions,
        )?;
        self.burn_fuel(works, fuel_kind, &fuel_taken, day, emissions)?;
        let lime_kg = lot_kg(&burnt.product)?;
        self.store_add_at(QUICKLIME, burnt.product, Some(pos))?;
        let share = (lot_kg(&charge)? / rated_kg).min(1.0);
        Ok(Ok((
            WorksRecord {
                day,
                input_kg: lot_kg(&charge)?,
                outputs_kg: [(QUICKLIME.to_owned(), lime_kg)].into_iter().collect(),
                gas_m3: None,
                heating_gas_m3: None,
                coke_scrubber_nh3_kg: None,
                furnace: None,
                kiln: Some(KilnRecord {
                    fuel: fuel_kind,
                    fuel_kg: lot_kg(&fuel_taken)?,
                    product_kg: lime_kg,
                    charge_share: share,
                    heat_short: fuel_share < 1.0,
                    furnace: None,
                    grade: None,
                    absorption_percent: None,
                    merchant_silver: 0,
                    process_j: heat.process_j,
                    wall_j: heat.wall_j,
                    exit_k: heat.exit_k,
                }),
                superphosphate: None,
                wet_copper: None,
                lead_reverberatory: None,
                zinc_smelter: None,
                tin_smelter: None,
                bronze_foundry: None,
                tinplate: None,
                mercury: None,
                silver_patio: None,
                lead_blast: None,
                copper_smelter: None,
                silver_refinery: None,
                nuc: None,
                ammonium_sulfate: None,
                soap: None,
                power: None,
                chlor_alkali: None,
                ammonia: None,
                nitric: None,
                refinery: None,
                shale_retort: None,
                tar_distillery: None,
                alizarin: None,
                rubber: None,
                resin: None,
                ferm: None,
                cellulose: None,
                fire_refinery: None,
                electrolytic: None,
                haul_silver: 0,
                wages_silver: 0,
            },
            freight,
        )))
    }

    /// CER1d: a glassworks' batch and fuel (from the next day).
    pub fn set_glassworks(&mut self, id: u64, input: GlassInput) -> Result<()> {
        let settings = WorksSettings::bundled()?;
        let input = checked_batch(settings, input)?;
        let works = self.works_mut(id)?;
        let state = works
            .glassworks
            .as_mut()
            .ok_or_else(|| refusal(WorksRefusal::InvalidKiln))?;
        state.input = input;
        Ok(())
    }
    /// CER1d: a lime kiln's fuel (from the next day).
    pub fn set_lime_kiln_fuel(&mut self, id: u64, fuel: KilnFuel) -> Result<()> {
        let works = self.works_mut(id)?;
        let slot = works
            .lime_fuel
            .as_mut()
            .ok_or_else(|| refusal(WorksRefusal::InvalidKiln))?;
        *slot = fuel;
        Ok(())
    }
    /// CER1d 「蓄熱式の窯にする」: rebuild a glassworks' crucible furnace as a
    /// regenerative furnace (its cost is booked now; it melts at the new
    /// furnace from the next day).
    pub fn make_regenerative(
        &mut self,
        id: u64,
        economy: &mut crate::Economy,
        ledger_region: crate::LedgerRegion,
    ) -> Result<u64> {
        let settings = WorksSettings::bundled()?;
        let mut next = self.clone();
        let works = next.works_mut(id)?;
        let grams = works.grams_per_day;
        let state = works
            .glassworks
            .as_mut()
            .filter(|g| g.furnace == GlassFurnace::Crucible)
            .ok_or_else(|| refusal(WorksRefusal::InvalidKiln))?;
        state.furnace = GlassFurnace::Regenerative;
        let cost = settings.regenerative_silver(grams)?;
        works.construction_silver = works
            .construction_silver
            .checked_add(cost)
            .ok_or_else(|| error("construction overflow"))?;
        let mut account = economy.clone();
        account.expense_in(
            LedgerCategory::Construction,
            cost,
            crate::saved::LEDGER_CONSTRUCTION,
            ledger_region,
        )?;
        *self = next;
        *economy = account;
        Ok(cost)
    }
    /// CER1d 「市場で売る」: the warehouse's whole glass leaves as sold, with
    /// its grades (the economy is credited by the caller in the same
    /// operation).
    pub fn take_glass_for_sale(&mut self) -> Result<(Lot, BTreeMap<String, f64>)> {
        let lot = self
            .works_store
            .remove(GLASS)
            .ok_or_else(|| refusal(WorksRefusal::NoGlass))?;
        self.works_places.remove(GLASS);
        self.works_account.sold.add_lot(&lot)?;
        let grades = std::mem::take(&mut self.glass_grades);
        Ok((lot, grades))
    }
    /// CER1d 「市場で売る」: the warehouse's whole quicklime leaves as sold.
    pub fn take_quicklime_for_sale(&mut self) -> Result<Lot> {
        let lot = self
            .works_store
            .remove(QUICKLIME)
            .ok_or_else(|| refusal(WorksRefusal::NoQuicklime))?;
        self.works_places.remove(QUICKLIME);
        self.works_account.sold.add_lot(&lot)?;
        Ok(lot)
    }
    /// CER1d: the freight of the whole of an item (glass, quicklime) to the
    /// city market (silver).
    pub fn item_sale_freight(&self, region: &Region, item: &str) -> Result<u64> {
        let kg = self.works_item_kg(item)?;
        if kg <= 0.0 {
            return Ok(0);
        }
        charge_value(self.item_to_city(region, item, kg)?.freight)
    }
    /// CER1d: the grade pool matches the warehouse's glass.
    pub(super) fn validate_glass_grades(&self) -> Result<()> {
        let total = self.works_item_kg(GLASS)?;
        let sum: f64 = self.glass_grades.values().sum();
        ensure(
            self.glass_grades.iter().all(|(c, kg)| {
                crate::GlassGrade::from_code(c).is_some() && kg.is_finite() && *kg > 0.0
            }) && if total > 0.0 {
                (sum - total).abs() <= 1e-9 * total
            } else {
                self.glass_grades.is_empty()
            },
            "glass grades",
        )
    }

    /// GEO1d-5: the grades of the warehouse's porcelain.
    pub fn porcelain_grades(&self) -> &BTreeMap<String, f64> {
        &self.porcelain_grades
    }
    /// Keep the porcelain grade pool at the item's mass (empty without ware).
    fn sync_porcelain_grades(&mut self) -> Result<()> {
        let total = self.works_item_kg(PORCELAIN)?;
        let sum: f64 = self.porcelain_grades.values().sum();
        if total <= 0.0 || sum <= 0.0 {
            self.porcelain_grades.clear();
            return Ok(());
        }
        let k = total / sum;
        for kg in self.porcelain_grades.values_mut() {
            *kg *= k;
        }
        self.porcelain_grades.retain(|_, kg| *kg > 0.0);
        Ok(())
    }
    /// GEO1d-5 「市場で売る」: the warehouse's whole porcelain leaves as sold,
    /// with its grades.
    pub fn take_porcelain_for_sale(&mut self) -> Result<(Lot, BTreeMap<String, f64>)> {
        let lot = self
            .works_store
            .remove(PORCELAIN)
            .ok_or_else(|| refusal(WorksRefusal::NoPorcelain))?;
        self.works_places.remove(PORCELAIN);
        self.works_account.sold.add_lot(&lot)?;
        Ok((lot, std::mem::take(&mut self.porcelain_grades)))
    }
    /// GEO1d-5: the grade pool matches the warehouse's porcelain.
    pub(super) fn validate_porcelain_grades(&self) -> Result<()> {
        let total = self.works_item_kg(PORCELAIN)?;
        let sum: f64 = self.porcelain_grades.values().sum();
        ensure(
            self.porcelain_grades.iter().all(|(c, kg)| {
                matches!(
                    c.as_str(),
                    "impervious" | "vitreous" | "semivitreous" | "nonvitreous" | "bloated"
                ) && kg.is_finite()
                    && *kg > 0.0
            }) && if total > 0.0 {
                (sum - total).abs() <= 1e-9 * total
            } else {
                self.porcelain_grades.is_empty()
            },
            "porcelain grades",
        )
    }
    /// GEO1d-5: a porcelain kiln's body, firing and fuel (from the next day).
    pub fn set_porcelain_kiln(&mut self, id: u64, input: PorcelainInput) -> Result<()> {
        let settings = WorksSettings::bundled()?;
        let input = checked_porcelain(settings, input)?;
        let works = self.works_mut(id)?;
        let slot = works
            .porcelain
            .as_mut()
            .ok_or_else(|| refusal(WorksRefusal::InvalidKiln))?;
        *slot = input;
        Ok(())
    }

    pub(super) fn porcelain_kiln_ready(
        &self,
        works: &Works,
    ) -> Result<std::result::Result<(), WorksReason>> {
        let i = works
            .porcelain
            .ok_or_else(|| error("porcelain kiln without its settings"))?;
        if i.sand_kg_per_t > 0 && self.furnace_lots(SAND_MATERIAL).is_empty() {
            return Ok(Err(WorksReason::NoSand));
        }
        if i.feldspar_ore_kg_per_t > 0 && self.furnace_lots(PEGMATITE_MATERIAL).is_empty() {
            return Ok(Err(WorksReason::NoFeldsparOre));
        }
        if !self.kiln_fuel_held(i.fuel)? {
            return Ok(Err(WorksReason::NoFuel));
        }
        Ok(Ok(()))
    }

    /// One day of a porcelain kiln (see the module notes): the set body is
    /// mixed of the merchants' kaolin, the warehouse's washed river sand and
    /// pegmatite ore, fired by the porcelain core at the set temperature and
    /// hold, and the ware goes to the warehouse with its absorption grade.
    pub(super) fn fire_porcelain(
        &mut self,
        works: &Works,
        day: u64,
        emissions: &mut Vec<chemifacta_environment::Emission>,
        at: Today<'_>,
    ) -> Result<std::result::Result<(WorksRecord, u64), WorksReason>> {
        let e = elements()?;
        let input = works
            .porcelain
            .ok_or_else(|| error("porcelain kiln without its settings"))?;
        let pos = works.position;
        let rated_kg = works.grams_per_day as f64 / 1000.0;
        let rated_t = rated_kg / 1000.0;
        let sum = f64::from(input.parts_kg_per_t());
        let need = |part: u32| rated_kg * f64::from(part) / sum;
        let (n_kaolin, n_sand, n_ore) = (
            need(input.kaolin_kg_per_t),
            need(input.sand_kg_per_t),
            need(input.feldspar_ore_kg_per_t),
        );
        // The merchants bring the kaolin over the road from the city.
        let merchant_rate = at.road.per_kg(at.region, at.road.city, pos)?;
        if n_kaolin > 0.0 && merchant_rate.is_none() {
            return Ok(Err(WorksReason::NoKaolin));
        }
        let sand = self.draw(SAND_MATERIAL, n_sand, at.road, at.region, pos)?;
        let ore = self.draw(PEGMATITE_MATERIAL, n_ore, at.road, at.region, pos)?;
        if n_sand > 0.0 && sand.kg <= 0.0 {
            return Ok(Err(WorksReason::NoSand));
        }
        if n_ore > 0.0 && ore.kg <= 0.0 {
            return Ok(Err(WorksReason::NoFeldsparOre));
        }
        let mut raw_share: f64 = 1.0;
        for (have, needed) in [(sand.kg, n_sand), (ore.kg, n_ore)] {
            if needed > 0.0 {
                raw_share = raw_share.min(have / needed);
            }
        }
        if raw_share < MIN_SHARE {
            return Ok(Err(WorksReason::NoSand));
        }
        let Some((fuel_lot, fuel_reach)) = self.fuel_reach(input.fuel, at.road, at.region, pos)?
        else {
            return Ok(Err(WorksReason::NoFuel));
        };
        let fuel = kiln::fuel(&fuel_lot, e).map_err(kiln_error)?;
        // The body at a share of the set day: the kaolin is the merchants' pure
        // kaolinite [simplification: no accessory minerals].
        let kaolin_at = |share: f64| -> Result<Option<Lot>> {
            let kg = share * n_kaolin;
            if kg <= 0.0 {
                return Ok(None);
            }
            Ok(Some(Lot::new(
                "material.kaolin",
                "merchant",
                vec![Component::Phase {
                    species: Species::Kaolinite,
                    mol: kg
                        / chemifacta_core::metallurgy::lot::species_molar_mass(
                            Species::Kaolinite,
                            e,
                        )
                        .map_err(error)?,
                }],
            )))
        };
        let body_at = |share: f64| -> Result<Lot> {
            let mut components = Vec::new();
            if let Some(k) = kaolin_at(share)? {
                components.extend(k.components);
            }
            for (d, needed) in [(&sand, n_sand), (&ore, n_ore)] {
                if needed > 0.0
                    && let Some(l) = &d.lot
                {
                    components.extend(l.scaled(share * needed / d.kg).components);
                }
            }
            Ok(Lot::new(
                porcelain_core::MATERIAL_BODY,
                "porcelain-kiln",
                components,
            ))
        };
        let day_heat = |body: &Lot| -> Result<Option<(porcelain_core::FireResult, KilnHeat)>> {
            match kiln::porcelain_day(
                body,
                f64::from(input.kiln_c),
                f64::from(input.hold_hours),
                rated_t,
                &fuel,
                e,
            ) {
                Ok(x) => Ok(Some(x)),
                Err(chemifacta_core::metallurgy::Error::Range(_))
                | Err(chemifacta_core::metallurgy::Error::Input(_)) => Ok(None),
                Err(other) => Err(error(other)),
            }
        };
        let Some((fired, heat)) = day_heat(&body_at(raw_share)?)? else {
            return Ok(Err(WorksReason::NotFiring));
        };
        // A body that stays raw or runs down is not ware: the day stops before
        // anything is taken.
        if matches!(fired.state.condition, Condition::Raw | Condition::Slumped) {
            return Ok(Err(WorksReason::NotFiring));
        }
        let fuel_share = heat.charge_share(fuel_reach);
        if fuel_share < MIN_SHARE {
            return Ok(Err(WorksReason::NoFuel));
        }
        let share = raw_share * fuel_share;
        let heat = if fuel_share < 1.0 {
            match day_heat(&body_at(share)?)? {
                Some((_, h)) => h,
                None => return Ok(Err(WorksReason::NotFiring)),
            }
        } else {
            heat
        };
        let fuel_kg = heat.fuel_kg.min(fuel_reach);
        let fraction = |needed: f64, have: f64| {
            if needed > 0.0 && have > 0.0 {
                (share * needed / have).min(1.0)
            } else {
                0.0
            }
        };
        let (f_sand, f_ore) = (fraction(n_sand, sand.kg), fraction(n_ore, ore.kg));
        let fuel_plan = self.fuel_take(input.fuel, fuel_kg, at.road, at.region, pos)?;
        let kaolin_kg = share * n_kaolin;
        let merchant_silver = charge_value(kaolin_kg * kaolin_silver_per_kg()?)?;
        let haul = merchant_rate.unwrap_or(0.0) * kaolin_kg;
        let freight =
            charge_value(sand.freight(f_sand) + ore.freight(f_ore) + fuel_plan.freight() + haul)?;
        if freight.saturating_add(merchant_silver) > at.available {
            return Ok(Err(WorksReason::OperatingFunds));
        }
        // Take the body's parts and the fuel.
        let mut components = Vec::new();
        for lot in [self.take_draw(&sand, f_sand)?, self.take_draw(&ore, f_ore)?]
            .into_iter()
            .flatten()
        {
            // These left the regional account (issued lots).
            self.works_account.inputs.add_lot(&lot)?;
            components.extend(lot.components);
        }
        // The merchants' kaolin enters the works' account as an input.
        if let Some(k) = kaolin_at(share)? {
            self.works_account.inputs.add_lot(&k)?;
            components.extend(k.components);
        }
        let body = Lot::new(porcelain_core::MATERIAL_BODY, "porcelain-kiln", components);
        let fuel_taken = self
            .take_fuel(&fuel_plan)?
            .ok_or_else(|| error("porcelain kiln fuel"))?;
        let (fired, heat) = kiln::porcelain_day(
            &body,
            f64::from(input.kiln_c),
            f64::from(input.hold_hours),
            rated_t,
            &fuel,
            e,
        )
        .map_err(kiln_error)?;
        self.emit_flue(
            works,
            "porcelain-body-gas",
            gas_list(&fired.released_mol)?,
            day,
            emissions,
        )?;
        self.burn_fuel(works, input.fuel, &fuel_taken, day, emissions)?;
        let absorption = fired.state.absorption_percent().map_err(kiln_error)?;
        let grade = porcelain_grade_code(&fired.state)?;
        let ware_kg = lot_kg(&fired.lot)?;
        self.store_add_at(PORCELAIN, fired.lot, Some(pos))?;
        *self.porcelain_grades.entry(grade.to_owned()).or_default() += ware_kg;
        self.sync_porcelain_grades()?;
        let mut record = WorksRecord::empty(day);
        record.input_kg = lot_kg(&body)?;
        record.outputs_kg.insert(PORCELAIN.to_owned(), ware_kg);
        record.kiln = Some(KilnRecord {
            fuel: input.fuel,
            fuel_kg: lot_kg(&fuel_taken)?,
            product_kg: ware_kg,
            charge_share: share.min(1.0),
            heat_short: fuel_share < 1.0,
            furnace: None,
            grade: Some(grade.to_owned()),
            absorption_percent: Some(absorption),
            merchant_silver,
            process_j: heat.process_j,
            wall_j: heat.wall_j,
            exit_k: heat.exit_k,
        });
        Ok(Ok((record, freight)))
    }
}

/// GEO1d-5: the grade code of a fired state: `bloated` for an over-fired
/// piece, else the trade class of its water absorption.
pub fn porcelain_grade_code(state: &porcelain_core::FiredState) -> Result<&'static str> {
    if state.condition == Condition::Bloated {
        return Ok("bloated");
    }
    Ok(match state.absorption_class().map_err(kiln_error)? {
        AbsorptionClass::Impervious => "impervious",
        AbsorptionClass::Vitreous => "vitreous",
        AbsorptionClass::Semivitreous => "semivitreous",
        AbsorptionClass::Nonvitreous => "nonvitreous",
    })
}
