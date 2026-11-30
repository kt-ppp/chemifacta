//! HP1e-2 (docs/design/hp1e-nitric.md decision 2): a lead chamber's nitrogen
//! oxides (「窒素の酸化物」) from burning ammonia instead of its nitre pot
//! (「硝石の鍋」「アンモニアの酸化ガス」).
//!
//! The chamber's own model is not changed: the pot's part of the factory's
//! boundary is replaced at the same nitrogen. With the pot, NaNO3 + H2SO4 ->
//! NaHSO4 + HNO3 and 4 HNO3 -> 4 NO2 + 2 H2O + O2; per mole of NaNO3 that
//! reacts, the pot gives one NO2, half a water and a quarter O2 and leaves
//! one NaHSO4. Instead, 1/y mol of ammonia (y: HP1e's yield to NO at the
//! works' oxidation, 92 %) burns with air over platinum gauze at the works'
//! 10 % ammonia, the NO takes more O2 to NO2 in the chambers, and the water
//! the ammonia makes beyond the pot's takes the place of as much of the
//! chambers' steam water. The pot's nitre and acid are no longer bought, its
//! cake no longer made (any acid or nitre the pot would have left over is not
//! bought either), and the extra air leaves with the exit gas. Elements and
//! mass close exactly [simplification: the chambers behave as with the pot].
//!
//! The ammonia is the warehouse's liquid ammonia (the ammonia works'),
//! brought by road the day it is burnt; without it the factory waits. Its
//! trace of water goes to the air. The burner's gauze and care are charged
//! per kg of ammonia [provisional]; the burner's cost to build is not
//! counted [simplification].

use super::*;
use chemifacta_core::{
    high_pressure::molar_mass_kg,
    metallurgy::lot::Component,
    nitric::plant::{oxidation_yield, plant_params},
};
use chemifacta_process::soda::LocationLoad;

/// The ammonia burner's port: not transported by the factory (the works
/// store's liquid ammonia is brought on the day).
pub const AMMONIA_NOX_PORT: &str = "nitre-oxidizer:ammonia";

/// The elements (as formula compositions) a boundary species is matched by.
fn composition(model: &ProcessModel, formula: &str) -> Result<BTreeMap<String, u32>> {
    Ok(model
        .species(formula, chemifacta_core::species::Phase::Solid)?
        .formula()
        .composition()
        .clone())
}

fn port_mut<'a>(loads: &'a mut [LocationLoad], port: &str) -> Result<&'a mut LocationLoad> {
    loads
        .iter_mut()
        .find(|l| l.port == port)
        .ok_or_else(|| error("lead chamber boundary port"))
}

/// Moles of `formula` (any phase) in a load, per tonne.
fn load_mol(model: &ProcessModel, load: &LocationLoad, formula: &str) -> Result<f64> {
    let want = composition(model, formula)?;
    let kg: f64 = load
        .species_kg_per_t_product
        .iter()
        .filter(|(s, _)| *s.formula().composition() == want)
        .map(|(_, kg)| *kg)
        .sum();
    Ok(kg / model.molar_mass(formula)?)
}

/// Adds `mol` of `formula` to a load (the load's species of that formula, or
/// a new one in `phase`). Taking away more than is there is refused.
fn add_mol(
    model: &ProcessModel,
    load: &mut LocationLoad,
    formula: &str,
    phase: chemifacta_core::species::Phase,
    mol: f64,
) -> Result<()> {
    if mol == 0.0 {
        return Ok(());
    }
    let want = composition(model, formula)?;
    let key = load
        .species_kg_per_t_product
        .keys()
        .find(|s| *s.formula().composition() == want)
        .cloned();
    let key = match key {
        Some(k) => k,
        None => model.species(formula, phase)?,
    };
    let held = load
        .species_kg_per_t_product
        .get(&key)
        .copied()
        .unwrap_or(0.0);
    let next = held + mol * model.molar_mass(formula)?;
    ensure(
        next >= -1e-6,
        "ammonia oxidation takes more than the boundary holds",
    )?;
    if next <= 1e-9 {
        load.species_kg_per_t_product.remove(&key);
    } else {
        load.species_kg_per_t_product.insert(key, next);
    }
    load.mass_kg_per_t_product = load.species_kg_per_t_product.values().sum();
    Ok(())
}

/// The lead chamber's boundaries with the ammonia burner in place of the
/// nitre pot (module docs).
pub(super) fn ammonia_nox_loads(
    model: &ProcessModel,
    loads: &[LocationLoad],
) -> Result<Vec<LocationLoad>> {
    use chemifacta_core::species::Phase::{Gas, Liquid, Solid};
    use chemifacta_industry::lead_chamber::{
        AIR_PORT, EXIT_GAS_PORT, NITRE_PORT, POT_ACID_PORT, RESIDUE_PORT, STEAM_WATER_PORT,
    };
    let mut out = loads.to_vec();
    let nitre = load_mol(model, port_mut(&mut out, NITRE_PORT)?, "NaNO3")?;
    let acid = load_mol(model, port_mut(&mut out, POT_ACID_PORT)?, "H2SO4")?;
    let reacted = nitre.min(acid);
    ensure(reacted > 0.0, "lead chamber without a nitre pot")?;
    let y = oxidation_yield().map_err(error)?;
    let ammonia = reacted / y;
    let fraction = plant_params().map_err(error)?.oxidation.ammonia_fraction;
    let air = ammonia * (1.0 - fraction) / fraction;

    // The burner's air is the chambers' own air.
    let (n2, o2) = {
        let load = port_mut(&mut out, AIR_PORT)?;
        (load_mol(model, load, "N2")?, load_mol(model, load, "O2")?)
    };
    ensure(n2 > 0.0 && o2 > 0.0, "lead chamber air")?;
    let x = o2 / (n2 + o2);
    let load = port_mut(&mut out, AIR_PORT)?;
    add_mol(model, load, "N2", Gas, air * (1.0 - x))?;
    add_mol(model, load, "O2", Gas, air * x)?;

    let steam = port_mut(&mut out, STEAM_WATER_PORT)?;
    add_mol(
        model,
        steam,
        "H2O",
        Liquid,
        -(1.5 * ammonia - 0.5 * reacted),
    )?;

    let residue = port_mut(&mut out, RESIDUE_PORT)?;
    add_mol(model, residue, "NaHSO4", Solid, -reacted)?;
    add_mol(model, residue, "H2SO4", Liquid, -(acid - reacted))?;
    add_mol(model, residue, "NaNO3", Solid, -(nitre - reacted))?;

    // What the burner and the chambers take of the added air's oxygen, and
    // the quarter O2 the pot no longer gives.
    let oxygen = x * air - ammonia * (1.25 * y + 0.75 * (1.0 - y)) - 0.75 * reacted;
    let exit = port_mut(&mut out, EXIT_GAS_PORT)?;
    add_mol(
        model,
        exit,
        "N2",
        Gas,
        (1.0 - x) * air + 0.5 * (1.0 - y) * ammonia,
    )?;
    add_mol(model, exit, "O2", Gas, oxygen)?;

    out.retain(|l| l.port != NITRE_PORT && l.port != POT_ACID_PORT);
    let kg = ammonia * molar_mass_kg("NH3", &elements_table()?).map_err(error)?;
    let species = BTreeMap::from([(model.species("NH3", Gas)?, kg)]);
    out.push(LocationLoad {
        port: AMMONIA_NOX_PORT.into(),
        incoming: true,
        transport_required: false,
        mass_kg_per_t_product: kg,
        species_kg_per_t_product: species,
    });
    Ok(out)
}

fn elements_table() -> Result<chemifacta_core::element::ElementTable> {
    chemifacta_core::element::ElementTable::builtin().map_err(error)
}

/// The day's ammonia of a burner: the parts to bring and what it costs.
pub(super) struct ChamberDraw {
    parts: Vec<(Option<Position>, f64)>,
    /// Silver: the road freight, and the burner's gauze and care.
    pub transport: u64,
    pub burner: u64,
    /// The ammonia the day's boundary takes, µg.
    need_ug: u128,
}

impl RegionalIndustry {
    /// The warehouse's liquid ammonia for a day of the factory's boundary
    /// `external_inputs`, or None when there is not enough (or no road).
    pub(super) fn plan_chamber_ammonia(
        &self,
        region: &Region,
        external_inputs: &Stock,
        to: Position,
    ) -> Result<Option<ChamberDraw>> {
        let need_ug = external_inputs
            .entries()
            .iter()
            .find(|(c, _)| matches!(c.formula(), "NH3" | "H3N"))
            .map_or(0, |(_, m)| m.0);
        ensure(need_ug > 0, "ammonia burner without ammonia")?;
        let held_kg = self.works_item_kg(works::LIQUID_AMMONIA)?;
        let held_nh3 = self.liquid_ammonia_nh3_kg()?;
        if held_kg <= 0.0 || held_nh3 <= 0.0 {
            return Ok(None);
        }
        // Two micrograms more than the day's ammonia, so that the rounded
        // lot holds it all.
        let want = (need_ug + 2) as f64 / 1e9 * (held_kg / held_nh3) * (1.0 + 1e-12);
        let mut road = self.haul(region)?;
        let plan = self.plan_item(&mut road, region, works::LIQUID_AMMONIA, want, to)?;
        if plan.kg < want * (1.0 - 1e-12) {
            return Ok(None);
        }
        let settings = works::NitricSettings::bundled()?;
        let burner =
            charge_value(need_ug as f64 / 1e9 * settings.chamber_oxidizer_silver_per_kg_nh3)?;
        Ok(Some(ChamberDraw {
            parts: plan.parts,
            transport: charge_value(plan.freight)?,
            burner,
            need_ug,
        }))
    }

    /// Takes the planned ammonia on a production day. The day's boundary
    /// inputs hold its ammonia; the rest of the lot (its water and the extra
    /// ammonia) enters with it and goes to the air. Returns the ammonia taken,
    /// µg.
    pub(super) fn take_chamber_ammonia(
        &mut self,
        factory: &Factory,
        draw: &ChamberDraw,
        day: u64,
        emissions: &mut Vec<chemifacta_environment::Emission>,
    ) -> Result<u128> {
        let taken = self
            .store_take_parts(works::LIQUID_AMMONIA, &draw.parts)?
            .ok_or_else(|| error("chamber ammonia"))?;
        self.works_account.issued.add_lot(&taken)?;
        let e = elements_table()?;
        let (mut nh3, mut water) = (0.0, 0.0);
        for c in &taken.components {
            if let Component::Chemical { formula, mol, .. } = c {
                match formula.as_str() {
                    "NH3" => nh3 += mol,
                    _ => water += mol,
                }
            }
        }
        let nh3_ug = (nh3 * molar_mass_kg("NH3", &e).map_err(error)? * 1e9).round() as u128;
        let water_ug = (water * molar_mass_kg("H2O", &e).map_err(error)? * 1e9).round() as u128;
        let total = nh3_ug + water_ug;
        ensure(total >= draw.need_ug, "chamber ammonia short")?;
        let extra_nh3 = nh3_ug.saturating_sub(draw.need_ug);
        let rest = total - draw.need_ug;
        let trace = Stock::new(
            [
                (Chemical::new("NH3", Phase::Gas)?, extra_nh3),
                (
                    Chemical::new("H2O", Phase::Gas)?,
                    rest - extra_nh3.min(rest),
                ),
            ]
            .into_iter()
            .filter(|(_, m)| *m > 0)
            .map(|(c, m)| (c, chemifacta_environment::Micrograms(m))),
        )?;
        if mass(&trace)? > 0 {
            merge(&mut self.external_inputs, &trace)?;
            emissions.push(self.emission(factory, "ammonia-makeup-trace", trace, day)?);
        }
        Ok(draw.need_ug)
    }
}

impl Factory {
    /// HP1e-2: a nitre pot's port out of use while the chamber burns
    /// ammonia (its supply is not shown).
    pub fn retired_pot_feed(&self, feed: &Feed) -> bool {
        self.ammonia_nox && feed.daily_stock.entries().is_empty()
    }

    /// HP1e-2 「アンモニア %s kg/日（硝石の代わり）」: a lead chamber's
    /// ammonia a day (None on its nitre pot).
    pub fn chamber_ammonia_kg_per_day(&self) -> Result<Option<f64>> {
        if !self.ammonia_nox {
            return Ok(None);
        }
        if let Some(cache) = &self.process_cache.0
            && cache.ammonia_nox
        {
            let ug = cache
                .external_inputs
                .entries()
                .iter()
                .find(|(c, _)| matches!(c.formula(), "NH3" | "H3N"))
                .map_or(0, |(_, m)| m.0);
            return Ok(Some(ug as f64 / 1e9));
        }
        let plan = self.solved()?;
        Ok(plan
            .loads
            .iter()
            .find(|l| l.port == AMMONIA_NOX_PORT)
            .map(|l| l.mass_kg_per_t_product * self.product_kg_per_day / 1000.0))
    }
}
