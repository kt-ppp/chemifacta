//! SALT1b-2: salt in the regional economy (docs/process/SALT1b.md, SALT1b-2).
//!
//! * The lake at the Environment/region boundary (decision 4a): a lake whose
//!   whole solute load, fully dissolved, exceeds the M3a boundary
//!   (`I > I_cut`) is a saturated mother liquor over an evaporite crust
//!   (`partition_supersaturated_brine`). Brine intakes draw the liquor only;
//!   the crust stays in the lake's water node, whose stored form and M13
//!   physics do not change. Other lakes are drawn as before.
//! * The city merchant's traditional salt (decisions 2, 3, 4c): the region's
//!   lake under the traditional settings (`SaltworksSettings::traditional_for`),
//!   or the raked crust with its adhering liquor; an external input to the
//!   region (like the merchant's nitre). A region whose lake gives no halite
//!   imports traditional sea salt (`data/world/seawater.toml`).
use super::*;
use chemifacta_core::{
    brine::{
        BRINE_IONIC_STRENGTH_CUTOFF_MOL_PER_KG, dissolve_evaporite_solids,
        partition_supersaturated_brine,
    },
    mixture::Mixture,
    species::Phase as CorePhase,
    units::{AmountOfSubstance, Temperature},
};
use chemifacta_process::{
    MolarFlow, Scale, Stream,
    salt::{SaltworksClimate, SaltworksSettings, evaluate_saltworks},
};

/// SALT1b-2: the plan of a saltworks design at its size's scale
/// (`RegionalError::NoSalt` when it makes no halite). A pure function of the
/// design: quotes, validation and the daily recipe share one solve (a small
/// bounded memo; never saved, never read by the simulation's order).
pub(super) fn saltworks_plan(
    design: &SaltworksDesign,
    size: FactorySize,
) -> Result<std::sync::Arc<chemifacta_industry::saltworks::SaltworksPlan>> {
    type Memo = Vec<(
        Vec<u8>,
        std::sync::Arc<chemifacta_industry::saltworks::SaltworksPlan>,
    )>;
    static MEMO: std::sync::Mutex<Memo> = std::sync::Mutex::new(Vec::new());
    // Everything the plan reads (not the installation, fixed when bought).
    let mut key = serde_json::to_vec(&(
        &design.conditions,
        design.feed_water_kg_per_day,
        design.annual_evaporation_mm,
        design.annual_precipitation_mm,
        design.ambient_temperature_k,
        &design.brine,
    ))
    .map_err(error)?;
    key.push(match size {
        FactorySize::Pilot => 0,
        FactorySize::Industry => 1,
    });
    if let Some(plan) = MEMO
        .lock()
        .ok()
        .and_then(|memo| memo.iter().find(|(k, _)| *k == key).map(|(_, p)| p.clone()))
    {
        return Ok(plan);
    }
    let model = saltworks_model()?;
    let feed = brine_stream(
        &design.brine,
        design.feed_water_kg_per_day / 86_400.0,
        design.ambient_temperature_k,
    )?;
    let plan = std::sync::Arc::new(
        chemifacta_industry::saltworks::SaltworksPlan::solve(
            model,
            &design.conditions,
            &feed,
            &design.climate(),
            size.scale(),
        )?
        .ok_or(RegionalError::NoSalt)?,
    );
    if let Ok(mut memo) = MEMO.lock() {
        if memo.len() >= 32 {
            memo.remove(0);
        }
        memo.push((key, plan.clone()));
    }
    Ok(plan)
}

/// The salt models' chemistry (M3a brine data, M7 calorics), as SALT1b-1.
pub(super) fn saltworks_model() -> Result<&'static ProcessModel> {
    static MODEL: std::sync::OnceLock<ProcessModel> = std::sync::OnceLock::new();
    if let Some(model) = MODEL.get() {
        return Ok(model);
    }
    let model = ProcessModel::builtin()?;
    let _ = MODEL.set(model);
    Ok(MODEL.get().expect("initialized model"))
}

fn core_phase(phase: Phase) -> CorePhase {
    match phase {
        Phase::Solid => CorePhase::Solid,
        Phase::Liquid => CorePhase::Liquid,
        Phase::Gas => CorePhase::Gas,
        Phase::Aqueous => CorePhase::Aqueous,
    }
}

/// An integer stock as amounts of substance (mol).
pub(super) fn stock_mixture(stock: &Stock) -> Result<Mixture> {
    let model = saltworks_model()?;
    let mut mix = Mixture::new();
    for (c, m) in stock.entries() {
        if m.0 == 0 {
            continue;
        }
        let species = model.species(c.formula(), core_phase(c.phase()))?;
        let molar = species
            .formula()
            .molar_mass(&model.elements)
            .map_err(error)?
            .0;
        let n = mix.amount(&species).0 + m.0 as f64 / 1e9 / molar;
        mix.set_amount(species, AmountOfSubstance(n))
            .map_err(error)?;
    }
    Ok(mix)
}

/// Amounts of substance scaled by `factor` (mol x factor -> kg) as an
/// integer stock (each species rounded to the microgram).
pub(super) fn mixture_stock(mix: &Mixture, factor: f64) -> Result<Stock> {
    let model = saltworks_model()?;
    let mut entries: BTreeMap<Chemical, f64> = BTreeMap::new();
    for (s, n) in mix.amounts() {
        if n.0 <= 0.0 {
            continue;
        }
        let molar = s.formula().molar_mass(&model.elements).map_err(error)?.0;
        *entries.entry(Chemical::from_species(s)?).or_default() += n.0 * molar * factor;
    }
    kg_stock(entries.into_iter().filter(|(_, kg)| *kg > 0.0))
}

/// Ionic strength (mol/kg water) of a stock with every salt fully dissolved
/// (no equilibrium): `1/2 sum m_i z_i^2` of `dissolve_evaporite_solids`.
pub(super) fn dissolved_ionic_strength(stock: &Stock) -> Result<f64> {
    let model = saltworks_model()?;
    let water = stock.water_mass().0 as f64 / 1e9;
    if water <= 0.0 {
        return Ok(f64::INFINITY);
    }
    let ions = dissolve_evaporite_solids(&stock_mixture(stock)?, &model.elements).map_err(error)?;
    let mut i = 0.0;
    for (s, n) in ions.amounts() {
        let z = f64::from(s.formula().charge_number());
        if s.phase() == CorePhase::Aqueous && z != 0.0 {
            i += 0.5 * n.0 / water * z * z;
        }
    }
    Ok(i)
}

/// The lake at the boundary (decision 4a).
#[derive(Debug, Clone, PartialEq)]
pub(super) struct LakeBrine {
    /// What a brine intake draws, at the scale of the whole node, in the
    /// lake's own species (water and its dissolved neutral salts). The node
    /// stock itself when it is not partitioned.
    pub liquor: Stock,
    /// The crust left in the node (mineral and bookkeeping solids, mol at
    /// the node's scale), and the liquor as M3a species (mol). None when the
    /// lake is not partitioned.
    pub crust: Option<(Mixture, Mixture)>,
}

/// The salts a lake holds (`chemifacta_world::generation`, seawater): their
/// liquor amounts follow from the liquor's element totals.
const LAKE_SALTS: [&str; 5] = ["KCl", "MgCl2", "CaCl2", "Na2SO4", "NaCl"];

/// A lake stock's water and its natural salts (`LAKE_SALTS`, dissolved):
/// what the boundary partition and the merchant read. Other species (a
/// works' emissions) stay in the lake untouched [simplification].
pub(super) fn natural_brine(stock: &Stock) -> Result<Stock> {
    let mut entries = vec![(
        Chemical::new("H2O", Phase::Liquid)?,
        Micrograms(stock.water_mass().0),
    )];
    for formula in LAKE_SALTS {
        let c = Chemical::new(formula, Phase::Aqueous)?;
        let m = stock.mass(&c).0;
        if m > 0 {
            entries.push((c, Micrograms(m)));
        }
    }
    Ok(Stock::new(entries)?)
}

/// Split a lake's water-node stock at the boundary (decision 4a). Lakes
/// within the M3a boundary when fully dissolved are drawn as they are.
pub(super) fn lake_brine(stock: &Stock, temperature_k: f64) -> Result<LakeBrine> {
    if dissolved_ionic_strength(stock)? <= BRINE_IONIC_STRENGTH_CUTOFF_MOL_PER_KG {
        return Ok(LakeBrine {
            liquor: stock.clone(),
            crust: None,
        });
    }
    type Entry = ((Stock, u64), LakeBrine);
    static CACHE: std::sync::OnceLock<std::sync::Mutex<std::collections::VecDeque<Entry>>> =
        std::sync::OnceLock::new();
    let key = (stock.clone(), temperature_k.to_bits());
    if let Some(hit) = CACHE
        .get_or_init(Default::default)
        .lock()
        .ok()
        .and_then(|c| c.iter().find(|(k, _)| *k == key).map(|(_, v)| v.clone()))
    {
        return Ok(hit);
    }
    let model = saltworks_model()?;
    let water_kg = stock.water_mass().0 as f64 / 1e9;
    // Partition one kilogram of the node's water (the node is the same
    // composition at any scale; amounts are mol per kg of water), its
    // natural salts only.
    let per_kg = stock_mixture(&natural_brine(stock)?)?;
    let mut basis = Mixture::new();
    for (s, n) in per_kg.amounts() {
        basis
            .set_amount(s.clone(), AmountOfSubstance(n.0 / water_kg))
            .map_err(error)?;
    }
    let tolerance = basis.total_charge().map_err(error)?.0.abs().max(1e-8) + 1e-6;
    let split = partition_supersaturated_brine(
        &basis,
        Temperature(temperature_k),
        &model.equilibrium_data,
        &model.pitzer,
        &model.elements,
        tolerance,
    )
    .map_err(error)?;
    // Element totals of the liquor (mol per kg of the node's water).
    let ions = dissolve_evaporite_solids(&split.liquid, &model.elements).map_err(error)?;
    let mut element = BTreeMap::<&str, f64>::new();
    let water_species = model.species("H2O", CorePhase::Liquid)?;
    let mut liquor_water = 0.0;
    for (s, n) in ions.amounts() {
        if *s == water_species {
            liquor_water += n.0;
            continue;
        }
        for (symbol, count) in s.formula().composition() {
            let key = match symbol.as_str() {
                "Na" => "Na",
                "K" => "K",
                "Mg" => "Mg",
                "Ca" => "Ca",
                "S" => "S",
                _ => continue,
            };
            *element.entry(key).or_default() += n.0 * f64::from(*count);
        }
    }
    let get = |k: &str| element.get(k).copied().unwrap_or(0.0);
    let amounts = [
        ("KCl", get("K")),
        ("MgCl2", get("Mg")),
        ("CaCl2", get("Ca")),
        ("Na2SO4", get("S")),
        ("NaCl", (get("Na") - 2.0 * get("S")).max(0.0)),
    ];
    // The liquor in the lake's own species, at the node's scale; never more
    // of a species than the node holds.
    let mut liquor = Vec::new();
    let water = Chemical::new("H2O", Phase::Liquid)?;
    let water_ug = ((liquor_water * model.molar_mass("H2O")? * water_kg * 1e9).round() as u128)
        .min(stock.mass(&water).0);
    liquor.push((water, Micrograms(water_ug)));
    for (formula, mol_per_kg) in amounts {
        debug_assert!(LAKE_SALTS.contains(&formula));
        let c = Chemical::new(formula, Phase::Aqueous)?;
        let ug = ((mol_per_kg * model.molar_mass(formula)? * water_kg * 1e9).round() as u128)
            .min(stock.mass(&c).0);
        if ug > 0 {
            liquor.push((c, Micrograms(ug)));
        }
    }
    let mut crust = split.solid.clone();
    let mut liquid = Mixture::new();
    for (s, n) in split.liquid.amounts() {
        liquid
            .set_amount(s.clone(), AmountOfSubstance(n.0 * water_kg))
            .map_err(error)?;
    }
    let mut scaled = Mixture::new();
    for (s, n) in crust.amounts() {
        scaled
            .set_amount(s.clone(), AmountOfSubstance(n.0 * water_kg))
            .map_err(error)?;
    }
    crust = scaled;
    let out = LakeBrine {
        liquor: Stock::new(liquor)?,
        crust: Some((crust, liquid)),
    };
    if let Ok(mut cache) = CACHE.get_or_init(Default::default).lock() {
        cache.push_front((key, out.clone()));
        cache.truncate(16);
    }
    Ok(out)
}

/// `liters` of a lake's drawable liquor (`LakeBrine::liquor`), each species
/// in proportion to its water (rounded down), as `preview_water` draws a node.
pub(super) fn liquor_lot(liquor: &Stock, liters: u64) -> Result<Stock> {
    let water = u128::from(liters) * 1_000_000_000;
    let available = liquor.water_mass().0;
    ensure(water <= available, "water withdrawal exceeds stock")?;
    if water == 0 {
        return Ok(Stock::default());
    }
    Stock::new(
        liquor
            .entries()
            .iter()
            .map(|(c, m)| {
                Ok((
                    c.clone(),
                    Micrograms(
                        m.0.checked_mul(water)
                            .ok_or_else(|| error("liquor lot overflow"))?
                            / available,
                    ),
                ))
            })
            .collect::<Result<Vec<_>>>()?,
    )
    .map_err(Into::into)
}

/// A stream of `water_kg_s` kg/s of a brine of `stock`'s composition (its
/// species per kg of its water), at `temperature`.
pub(super) fn brine_stream(stock: &Stock, water_kg_s: f64, temperature_k: f64) -> Result<Stream> {
    let model = saltworks_model()?;
    let water = stock.water_mass().0 as f64 / 1e9;
    ensure(water > 0.0, "brine without water")?;
    let mix = stock_mixture(stock)?;
    let mut stream = model.empty_stream();
    stream.temperature = Temperature(temperature_k);
    for (s, n) in mix.amounts() {
        stream.set_flow(s.clone(), MolarFlow(n.0 / water * water_kg_s))?;
    }
    Ok(stream)
}

/// The region's climate as the saltworks model reads it (annual E and P,
/// the mean temperature as the ponds' temperature).
pub(super) fn region_climate(region: &Region) -> SaltworksClimate {
    let c = region.truth().climate();
    SaltworksClimate {
        annual_evaporation_mm: f64::from(c.annual_evaporation_mm),
        annual_precipitation_mm: f64::from(c.annual_precipitation_mm),
        ambient_temperature_k: Temperature(f64::from(c.mean_temperature_millikelvin) / 1000.0),
    }
}

/// The traditional (boiled) salt of a brine of `stock`'s composition, per
/// kilogram of its halite (None when the traditional works makes none).
pub(super) fn traditional_boiled_salt(
    stock: &Stock,
    climate: &SaltworksClimate,
) -> Result<Option<Stock>> {
    let model = saltworks_model()?;
    let feed = brine_stream(stock, 1.0, climate.ambient_temperature_k.0)?;
    let settings = SaltworksSettings::traditional_for(model, &feed, Scale::Industry, "coal")?;
    let result = evaluate_saltworks(model, &feed, &settings, climate)?;
    per_kg_halite(&result.product.rates)
}

/// A salt product (mol/s) per kilogram of its halite NaCl(s) (None without
/// halite).
pub(super) fn per_kg_halite(product: &Mixture) -> Result<Option<Stock>> {
    let model = saltworks_model()?;
    let halite = model.species("NaCl", CorePhase::Solid)?;
    let kg = product.amount(&halite).0 * model.molar_mass("NaCl")?;
    if !(kg.is_finite() && kg > 0.0) {
        return Ok(None);
    }
    // Micrograms per kg of halite: the stock is a template, scaled later.
    mixture_stock(product, 1.0 / kg).map(Some)
}

/// The adhering liquor raked with a crust, as a fraction of the crust's mass
/// (decision 4c: the traditional alpha).
const CRUST_LIQUOR_FRACTION: f64 =
    chemifacta_process::salt::DEFAULT_TRADITIONAL_RETAINED_LIQUOR_FRACTION;

/// The raked crust of a partitioned lake with its adhering liquor, per
/// kilogram of its halite (decision 4c).
pub(super) fn raked_crust_salt(crust: &Mixture, liquor: &Mixture) -> Result<Option<Stock>> {
    let model = saltworks_model()?;
    let crust_kg = crust.total_mass(&model.elements).map_err(error)?.0;
    let liquor_kg = liquor.total_mass(&model.elements).map_err(error)?.0;
    ensure(liquor_kg > 0.0, "crust without liquor")?;
    let mut raked = crust.clone();
    let share = CRUST_LIQUOR_FRACTION * crust_kg / liquor_kg;
    for (s, n) in liquor.amounts() {
        let next = raked.amount(s).0 + n.0 * share;
        raked
            .set_amount(s.clone(), AmountOfSubstance(next))
            .map_err(error)?;
    }
    per_kg_halite(&raked)
}

/// Halite NaCl(s), the measure of a salt lot (decision 5).
pub(super) fn halite() -> Result<Chemical> {
    Ok(Chemical::new("NaCl", Phase::Solid)?)
}

/// A lot of `template` (per kg of halite) holding at least `halite_ug` of
/// halite: every species scaled and rounded up.
pub(super) fn salt_lot(template: &Stock, halite_ug: u128) -> Result<Stock> {
    let per_kg = template.mass(&halite()?).0;
    ensure(per_kg > 0, "salt template without halite")?;
    Stock::new(
        template
            .entries()
            .iter()
            .map(|(c, m)| {
                Ok((
                    c.clone(),
                    Micrograms(
                        m.0.checked_mul(halite_ug)
                            .ok_or_else(|| error("salt lot overflow"))?
                            .div_ceil(per_kg),
                    ),
                ))
            })
            .collect::<Result<Vec<_>>>()?,
    )
    .map_err(Into::into)
}

/// The region's mean temperature (K): the lake's temperature at the
/// boundary and the ponds' (SALT1b-1's climate).
pub(super) fn region_temperature_k(region: &Region) -> f64 {
    f64::from(region.truth().climate().mean_temperature_millikelvin) / 1000.0
}

/// The brine of 1,000 kg of `stock`'s water (each species in proportion,
/// rounded to the microgram): a saltworks' design composition.
pub(super) fn brine_per_tonne_water(stock: &Stock) -> Result<Stock> {
    let water = stock.water_mass().0;
    ensure(water > 0, "brine without water")?;
    let tonne: u128 = 1_000_000_000_000;
    Stock::new(
        stock
            .entries()
            .iter()
            .map(|(c, m)| {
                let scaled = m.0 as f64 * tonne as f64 / water as f64;
                ensure(scaled.is_finite() && scaled < 1e30, "brine composition")?;
                Ok((c.clone(), Micrograms(scaled.round() as u128)))
            })
            .collect::<Result<Vec<_>>>()?,
    )
    .map_err(Into::into)
}

/// Standard seawater (data/world/seawater.toml) with 1,000 kg of water.
fn seawater_tonne() -> Result<Stock> {
    let mut entries = vec![(
        Chemical::new("H2O", Phase::Liquid)?,
        Micrograms(1_000_000_000_000),
    )];
    for (substance, mg) in chemifacta_world::seawater_mg_per_kg_water()? {
        entries.push((
            Chemical::new(substance.formula(), Phase::Aqueous)?,
            Micrograms(u128::from(mg) * 1_000 * 1_000),
        ));
    }
    Ok(Stock::new(entries)?)
}

/// The lake's water node of `environment` at the boundary (decision 4a).
pub(super) fn lake_brine_in(environment: &Environment, region: &Region) -> Result<LakeBrine> {
    let node = environment
        .lake_node()
        .ok_or_else(|| error("missing lake"))?;
    lake_brine(
        environment
            .water_node_stock(node)
            .ok_or_else(|| error("missing lake node"))?,
        region_temperature_k(region),
    )
}
/// SALT1b-4 (rule 3): provenance of a city merchant's traditional salt price
/// (`[暫定]：モデルの在来の製塩の費用から`).
pub const MERCHANT_SALT_PROVENANCE: &str = "[provisional]: from traditional saltworks model cost";
/// SALT1b-4 (decision 2b): provenance of a crust lake's merchant salt price
/// (`[暫定]：殻をかき集める費用のモデルができるまでの上限（モデルの在来の製塩の費用から）`).
pub const CRUST_SALT_PROVENANCE: &str = "[provisional]: upper bound until crust-raking cost model (from traditional saltworks model cost)";

/// SALT1b-2 / SALT1b-4: the city merchant's traditional salt (rules 1-3):
/// a template per kilogram of halite `NaCl(s)`, its price per kg of the
/// (wet) salt, its source region, and its cost breakdown at world generation.
#[derive(Debug, Clone, PartialEq)]
pub struct MerchantSalt {
    pub template: Stock,
    pub silver_per_kg: f64,
    pub source_region: Option<u32>,
    pub production_silver_per_kg: f64,
    pub local_freight_silver_per_kg: f64,
    pub interregion_freight_silver_per_kg: f64,
    pub provenance: &'static str,
}

impl MerchantSalt {
    /// SALT1b-4 (decision 3, case 4B): the city merchant's salt price per
    /// 1 kg of its halite `NaCl(s)`, the reference price of this city's
    /// salt market and its demand-driven salt orders.
    pub fn halite_silver_per_kg(&self) -> Result<f64> {
        let halite_ug = self.template.mass(&halite()?).0;
        ensure(halite_ug > 0, "salt template without halite")?;
        let wet_ug = self.template.total()?.0;
        Ok(self.silver_per_kg * (wet_ug as f64 / halite_ug as f64))
    }
}

/// SALT1b-4 (rules 1-2, decision 2b): a region's own traditional salt at
/// world generation.
#[derive(Debug, Clone, PartialEq)]
pub enum LocalTraditionalSalt {
    /// A lake whose brine gives boiled salt under the traditional settings
    /// (`PILOT 1.0`, 1 unit, at the lake shore's site).
    Boiled(MerchantSalt),
    /// A supersaturated lake with a surface crust (`I > I_cut`, region 6):
    /// its local template is the raked crust, priced in the planet by the
    /// cheapest imported boiled salt as an upper bound (decision 2b).
    Crust(Stock),
}

type LocalSaltKey = (u64, chemifacta_world::RegionKind, u32, u32, u32);

fn local_salt_key(region: &Region) -> LocalSaltKey {
    let t = region.truth();
    let c = t.climate();
    (
        t.seed(),
        t.kind(),
        c.mean_temperature_millikelvin,
        c.annual_precipitation_mm,
        c.annual_evaporation_mm,
    )
}

/// SALT1b-4 (rules 1-3): the region's own traditional salt at world
/// generation (day 0), memoized by its generation identity so it never moves
/// daily.
pub fn local_traditional_salt(region: &Region) -> Result<Option<LocalTraditionalSalt>> {
    if !region.water_is_delegated() && region.truth().day() == 0 {
        let env = Environment::from_region(region.truth())?;
        return local_traditional_salt_in(&env, region);
    }
    let key = local_salt_key(region);
    if let Some(found) = lookup_local_salt(&key) {
        return Ok(found);
    }
    if region.truth().kind() == chemifacta_world::RegionKind::SaltLakeBasin {
        let day0 = Region::generate(region.truth().seed())?;
        if local_salt_key(&day0) == key {
            let env = Environment::from_region(day0.truth())?;
            return local_traditional_salt_in(&env, &day0);
        }
    }
    if !region.water_is_delegated() {
        let env = Environment::from_region(region.truth())?;
        return local_traditional_salt_in(&env, region);
    }
    Ok(None)
}

fn lookup_local_salt(key: &LocalSaltKey) -> Option<Option<LocalTraditionalSalt>> {
    LOCAL_SALT_MEMO
        .lock()
        .ok()
        .and_then(|memo| memo.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone()))
}

static LOCAL_SALT_MEMO: std::sync::Mutex<Vec<(LocalSaltKey, Option<LocalTraditionalSalt>)>> =
    std::sync::Mutex::new(Vec::new());

pub(super) fn local_traditional_salt_in(
    environment: &Environment,
    region: &Region,
) -> Result<Option<LocalTraditionalSalt>> {
    let key = local_salt_key(region);
    if let Some(found) = lookup_local_salt(&key) {
        return Ok(found);
    }
    if region.truth().day() > 0
        && region.truth().kind() == chemifacta_world::RegionKind::SaltLakeBasin
    {
        let day0 = Region::generate(region.truth().seed())?;
        if local_salt_key(&day0) == key {
            let env = Environment::from_region(day0.truth())?;
            return local_traditional_salt_in(&env, &day0);
        }
    }
    let built = compute_local_traditional_salt(environment, region)?;
    if let Ok(mut memo) = LOCAL_SALT_MEMO.lock() {
        if memo.len() >= 64 {
            memo.remove(0);
        }
        memo.push((key, built.clone()));
    }
    Ok(built)
}

fn compute_local_traditional_salt(
    environment: &Environment,
    region: &Region,
) -> Result<Option<LocalTraditionalSalt>> {
    let lake = lake_brine_in(environment, region)?;
    if let Some((crust, liquor)) = &lake.crust {
        return Ok(raked_crust_salt(crust, liquor)?.map(LocalTraditionalSalt::Crust));
    }
    // A fresh lake (OPS1's fresh-water limit: a water intake, not a
    // brine) gives no traditional salt: its merchant imports.
    let fresh = dissolved_mg_per_kg(&lake.liquor)?
        <= OperationSettings::bundled()?.fresh_water_max_dissolved_mg_per_kg;
    if fresh || lake.liquor.water_mass().0 == 0 {
        return Ok(None);
    }
    let climate = region_climate(region);
    let natural = natural_brine(&lake.liquor)?;
    let Some(template) = traditional_boiled_salt(&natural, &climate)? else {
        return Ok(None);
    };
    let mut surveyed = region.clone();
    let base_id = surveyed
        .knowledge()
        .reports()
        .iter()
        .map(|r| r.id.0)
        .max()
        .unwrap_or(0);
    for (offset, mut report) in chemifacta_industry::scenario::fully_surveyed_knowledge(&surveyed)
        .map_err(error)?
        .reports()
        .iter()
        .cloned()
        .enumerate()
    {
        report.id = chemifacta_world::SurveyId(base_id + offset as u64 + 1);
        surveyed.apply_survey(report)?;
    }
    let topology = PublicScenario::build(&surveyed, surveyed.knowledge()).map_err(error)?;
    let Some(&shore_site) = topology.shore_sites.values().next() else {
        return Ok(None);
    };
    let Some(city_pos) = surveyed.truth().cities().first().map(|c| c.position) else {
        return Ok(None);
    };
    let Some(city_node) = topology
        .network
        .nodes()
        .values()
        .find(|n| n.position == city_pos)
        .map(|n| n.id)
    else {
        return Ok(None);
    };
    let conditions = chemifacta_industry::saltworks::SaltworksConditions::traditional();
    let size = FactorySize::Pilot;
    let design_factor = 1.0;
    let capital = chemifacta_industry::saltworks::SaltworksCapital::bundled()?;
    let mut design = SaltworksDesign {
        conditions,
        feed_water_kg_per_day: capital.feed_water_kg_per_day(1.0, design_factor),
        annual_evaporation_mm: climate.annual_evaporation_mm,
        annual_precipitation_mm: climate.annual_precipitation_mm,
        ambient_temperature_k: climate.ambient_temperature_k.0,
        brine: brine_per_tonne_water(&natural)?,
        installation: chemifacta_industry::saltworks::SaltworksInstallation {
            pan_area_m2: 0.0,
            dryer_area_m2: 0.0,
            pond_area_m2: 0.0,
            vessels: 0,
            construction_silver: 0,
            crew: 0,
        },
    };
    let Ok(plan) = saltworks_plan(&design, size) else {
        return Ok(None);
    };
    design.installation = capital.installation(
        saltworks_model()?,
        &plan,
        size.dimensions_scaled(design_factor)?,
    )?;
    let solved = SolvedDesign::saltworks_from(plan)?;
    if RegionalIndustry::check_plan_demands(&topology, &surveyed, &solved).is_err() {
        return Ok(None);
    }
    let capacity = saltworks_capacity(&solved);
    let product_kg_per_day = capacity.product_kg_per_day;
    let costs = bundled_costs()?;
    let labor = crate::EconomyConfig::bundled()?.labor_per_equipment_day;
    let evaluator = Evaluator {
        network: &topology.network,
        catalog: &topology.catalog,
        knowledge: surveyed.knowledge(),
        terminals: &topology.terminals,
        costs,
        product_t_per_day: product_kg_per_day / 1000.0,
    };
    let Ok((_, transport)) = evaluator.transport_at(&solved.demands, shore_site) else {
        return Ok(None);
    };
    let (feeds, outputs) = RegionalIndustry::collect_plan_feeds(
        &topology,
        &surveyed,
        shore_site,
        &solved,
        &transport,
        product_kg_per_day,
        None,
        None,
        true,
    )?;
    let mut operating = design
        .installation
        .crew
        .checked_mul(labor)
        .ok_or_else(|| error("labor overflow"))?;
    for feed in &feeds {
        operating = operating
            .checked_add(purchase_cost(feed, costs)?)
            .and_then(|n| n.checked_add(feed.route.cost_microcredits.div_ceil(1_000_000)))
            .ok_or_else(|| error("operating cost overflow"))?;
    }
    operating = operating
        .checked_add(disposal_cost(&outputs, costs)?)
        .ok_or_else(|| error("operating cost overflow"))?;
    let upkeep = OperationSettings::bundled()?.saltworks_upkeep_per_day(
        design.installation.construction_silver,
        design.floor_upkeep_per_year()?,
    );
    let daily_silver =
        operating as f64 + upkeep as f64 + design.installation.construction_silver as f64 / 3650.0;
    let wet_salt_kg_per_day = mass(
        outputs
            .get("product-salt")
            .ok_or_else(|| error("missing product-salt"))?,
    )? as f64
        / 1e9;
    ensure(wet_salt_kg_per_day > 0.0, "empty product-salt")?;
    let production_silver_per_kg = daily_silver / wet_salt_kg_per_day;
    let local_freight_silver_per_kg = if shore_site == city_node {
        0.0
    } else {
        let route = topology.network.route(
            &topology.catalog,
            &FreightRequest {
                from: shore_site,
                to: city_node,
                cargo: Material::Salt.cargo().into(),
                amount: FreightGrams(1_000_000),
                metric: RouteMetric::Cost,
            },
        )?;
        route.cost_microcredits as f64 / 1_000_000_000.0
    };
    let silver_per_kg = production_silver_per_kg + local_freight_silver_per_kg;
    Ok(Some(LocalTraditionalSalt::Boiled(MerchantSalt {
        template,
        silver_per_kg,
        source_region: None,
        production_silver_per_kg,
        local_freight_silver_per_kg,
        interregion_freight_silver_per_kg: 0.0,
        provenance: MERCHANT_SALT_PROVENANCE,
    })))
}

/// The city merchant's traditional salt (SALT1b-2 decisions 2-4c, SALT1b-4
/// rules 1-3): when `prices` carries a planet-resolved `MerchantSalt`, that
/// salt (the cheapest delivered across the planet's salt-producing regions);
/// otherwise the region's own traditional salt at world generation, or
/// imported sea salt at `prices.imported_salt_per_kg` when the lake is fresh.
pub(super) fn merchant_salt_in(
    environment: &Environment,
    region: &Region,
    prices: Option<MerchantPrices>,
) -> Result<Option<MerchantSalt>> {
    if let Some(ref p) = prices
        && let Some(ref salt) = p.salt
    {
        return Ok(Some(salt.clone()));
    }
    match local_traditional_salt_in(environment, region)? {
        Some(LocalTraditionalSalt::Boiled(salt)) => Ok(Some(salt)),
        Some(LocalTraditionalSalt::Crust(template)) => {
            let base = bundled_costs()?.salt_per_kg;
            let silver_per_kg = prices.as_ref().map_or(base, |p| p.imported_salt_per_kg);
            Ok(Some(MerchantSalt {
                template,
                silver_per_kg,
                source_region: None,
                production_silver_per_kg: base,
                local_freight_silver_per_kg: 0.0,
                interregion_freight_silver_per_kg: (silver_per_kg - base).max(0.0),
                provenance: CRUST_SALT_PROVENANCE,
            }))
        }
        None => {
            let Some(prices) = prices else {
                return Ok(None);
            };
            let climate = region_climate(region);
            let base = bundled_costs()?.salt_per_kg;
            Ok(
                traditional_boiled_salt(&seawater_tonne()?, &climate)?.map(|template| {
                    MerchantSalt {
                        template,
                        silver_per_kg: prices.imported_salt_per_kg,
                        source_region: None,
                        production_silver_per_kg: base,
                        local_freight_silver_per_kg: 0.0,
                        interregion_freight_silver_per_kg: (prices.imported_salt_per_kg - base)
                            .max(0.0),
                        provenance: MERCHANT_SALT_PROVENANCE,
                    }
                }),
            )
        }
    }
}
/// SALT1b-3 (decision 1 (A), [simplification]: the grade of the merchant's
/// traditional salt is common knowledge of the trade): the sulfate route's
/// salt design of the city merchant's salt for a site study over
/// `environment`: the local traditional salt, or the imported sea salt
/// where the lake gives none (its composition does not depend on its price,
/// so no freight is needed here). None only where neither makes halite.
pub fn merchant_salt_feed_design(
    environment: &Environment,
    region: &Region,
) -> Result<Option<chemifacta_process::soda::SaltFeedDesign>> {
    merchant_salt_in(
        environment,
        region,
        Some(MerchantPrices::with_import_freight(0.0)?),
    )?
    .map(|m| sulfate_salt_design(&m.template))
    .transpose()
}

/// MINE1-like outcome of ordering a salt lot from own salt.
pub(super) enum OwnSalt {
    NotAvailable,
    Funds,
    Procured {
        transport: u64,
        same_site: Option<Stock>,
    },
}

/// Where a salt port's next lot can come from among own salt: a saltworks'
/// warehouse, or salt received from other regions (the depot).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum OwnSaltSource {
    Warehouse { factory: u64 },
    Depot,
}

impl RegionalIndustry {
    /// The lake's water node at the boundary (decision 4a).
    pub(super) fn lake_brine_view(&self, region: &Region) -> Result<LakeBrine> {
        lake_brine_in(&self.environment, region)
    }
    /// SALT1b-2: the city merchant's salt of this region (decisions 2-4c,
    /// SALT1b-4 rules 1-3): see `merchant_salt_in`.
    pub fn merchant_salt(
        &self,
        region: &Region,
        prices: Option<MerchantPrices>,
    ) -> Result<Option<MerchantSalt>> {
        merchant_salt_in(&self.environment, region, prices)
    }
    /// SALT1b-2: the city merchant's salt holding `halite_kg` of halite and
    /// its price per kg of the (wet) lot (None: the merchant sells none here
    /// without the planet's import prices). For the screen (SALT1c) and the
    /// site studies; reads the true lake, like the merchant does.
    pub fn merchant_salt_lot(
        &self,
        region: &Region,
        prices: Option<MerchantPrices>,
        halite_kg: f64,
    ) -> Result<Option<(Stock, f64)>> {
        ensure(
            halite_kg.is_finite() && halite_kg > 0.0 && halite_kg < 1e9,
            "halite amount",
        )?;
        let Some(merchant) = self.merchant_salt(region, prices)? else {
            return Ok(None);
        };
        let lot = salt_lot(&merchant.template, (halite_kg * 1e9).round() as u128)?;
        Ok(Some((lot, merchant.silver_per_kg)))
    }
    /// Own salt holding `need` of a salt port's measure (`SaltPort`) now,
    /// in the order it is used: the saltworks' warehouses by factory id,
    /// then the depot.
    pub(super) fn own_salt_sources(
        &self,
        port: SaltPort,
        need: u128,
    ) -> Result<Vec<OwnSaltSource>> {
        let mut sources = Vec::new();
        for (id, f) in &self.factories {
            if f.product() == FactoryProduct::Salt
                && let Some(w) = self.warehouse.get(id)
                && port.measure(w)? >= need
            {
                sources.push(OwnSaltSource::Warehouse { factory: *id });
            }
        }
        if let Some(d) = self.depot.get(Material::Salt.cargo())
            && port.measure(d)? >= need
        {
            sources.push(OwnSaltSource::Depot);
        }
        Ok(sources)
    }
    /// Order one lot of a salt port from own salt (decision 5): the lot
    /// holds the port's daily halite and, in proportion, everything else of
    /// the source (its impurities and moisture). A source the freight cannot
    /// reach today is skipped.
    pub(super) fn procure_own_salt(
        &mut self,
        region: &Region,
        factory: &Factory,
        index: usize,
        funds: u64,
        closed: &std::collections::BTreeSet<chemifacta_logistics::LinkId>,
    ) -> Result<OwnSalt> {
        let feed = &factory.feeds[index];
        let Some(port) = SaltPort::of(feed) else {
            return Ok(OwnSalt::NotAvailable);
        };
        let need = port.need(&feed.daily_stock)?;
        if need == 0 {
            return Ok(OwnSalt::NotAvailable);
        }
        for source in self.own_salt_sources(port, need)? {
            let (from, stock) = match source {
                OwnSaltSource::Warehouse { factory: w } => {
                    (self.factories[&w].site, self.warehouse[&w].clone())
                }
                OwnSaltSource::Depot => (
                    self.warehouse_node(region)?,
                    self.depot[Material::Salt.cargo()].clone(),
                ),
            };
            let lot = port.portion(&stock, &feed.daily_stock)?;
            let mut remaining = stock;
            subtract(&mut remaining, &lot)?;
            let (transport, transit) = if from == factory.site {
                (0, None)
            } else {
                let mut logistics = self.logistics.clone();
                let mut request = feed.route.request.clone();
                request.from = from;
                request.amount =
                    FreightGrams(u64::try_from(mass(&lot)?.div_ceil(1_000_000)).map_err(error)?);
                logistics.deposit(request.from, &request.cargo, request.amount)?;
                let shipment = match logistics.dispatch_avoiding(&request, closed) {
                    Ok(shipment) => shipment,
                    Err(
                        chemifacta_logistics::LogisticsError::NoRoute
                        | chemifacta_logistics::LogisticsError::Capacity,
                    ) => continue,
                    Err(e) => return Err(e.into()),
                };
                let transport = logistics.shipments()[&shipment]
                    .quote
                    .cost_microcredits
                    .div_ceil(1_000_000);
                (transport, Some((logistics, shipment)))
            };
            if transport > funds {
                return Ok(OwnSalt::Funds);
            }
            match source {
                OwnSaltSource::Warehouse { factory: w } => {
                    self.warehouse.insert(w, remaining);
                }
                OwnSaltSource::Depot => {
                    if mass(&remaining)? == 0 {
                        self.depot.remove(Material::Salt.cargo());
                    } else {
                        self.depot.insert(Material::Salt.cargo().into(), remaining);
                    }
                }
            }
            let same_site = match transit {
                Some((logistics, shipment)) => {
                    self.logistics = logistics;
                    self.transit.insert(
                        shipment,
                        Transit {
                            factory: factory.id,
                            port: feed.port.clone(),
                            stock: lot,
                        },
                    );
                    None
                }
                None => Some(lot),
            };
            return Ok(OwnSalt::Procured {
                transport,
                same_site,
            });
        }
        Ok(OwnSalt::NotAvailable)
    }
}

/// SALT1b-2: a saltworks' capacity record: its feed rating is its only
/// limit (the halite the plan makes from it).
pub(super) fn saltworks_capacity(plan: &SolvedDesign) -> CapacityEvaluation {
    let halite = plan.product_kg_s * 86_400.0;
    CapacityEvaluation {
        product_kg_per_day: halite,
        design_limit_kg_per_day: halite,
        volume_limit_kg_per_day: halite,
        heat_limit_kg_per_day: halite,
        wet_bottleneck: "feed-rating".into(),
        thermal_bottleneck: "feed-rating".into(),
        unit_heat_limits: Vec::new(),
        recovery_volume_limit_kg_per_day: None,
        purification_equipment: None,
        direct_heat_equipment: None,
    }
}

/// The installed units of a saltworks: its pans, its drying pan and its
/// vessels.
pub(super) fn saltworks_equipment_count(
    installation: &chemifacta_industry::saltworks::SaltworksInstallation,
) -> u64 {
    u64::from(installation.pan_area_m2 > 0.0)
        + u64::from(installation.dryer_area_m2 > 0.0)
        + installation.vessels
}

/// SALT1c (LOC2): player-knowledge cost estimate for a saltworks candidate,
/// per tonne of halite NaCl(s), with PILOT baseline pond area (1.0).
#[derive(Debug, Clone, PartialEq)]
pub struct SaltworksSiteEstimate {
    pub costs: BTreeMap<String, f64>,
    pub total_cost_per_t: f64,
    pub pond_area_m2: f64,
    pub halite_kg_per_day: f64,
    pub wet_product_kg_per_day: f64,
    pub dry_nacl_fraction: Option<f64>,
    pub transport: Vec<chemifacta_industry::TransportContribution>,
    pub logistics: chemifacta_logistics::SiteEvaluation,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SaltworksSite {
    pub site: NodeId,
    pub position: chemifacta_world::Position,
    pub estimate: Option<SaltworksSiteEstimate>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SaltworksComparison {
    pub sites: Vec<SaltworksSite>,
    pub rejected: Vec<NodeId>,
    pub brine_analysis_day: Option<u64>,
}

/// SALT1c: wet product rate and dry NaCl fraction from a saltworks design's
/// memoized plan (returns None only before planning, never reads true lake).
pub fn saltworks_quote_metrics(
    design: &SaltworksDesign,
    size: FactorySize,
) -> Result<(f64, Option<f64>)> {
    let plan = saltworks_plan(design, size)?;
    Ok((
        plan.metrics.product_kg_per_day,
        plan.metrics.dry_nacl_fraction,
    ))
}

/// Shared saltworks solve + installation sizing from an arbitrary brine `Stock`
/// (either live lake brine or player-analyzed survey brine).
pub(super) fn saltworks_quote_for_stock(
    region: &Region,
    natural_stock: &Stock,
    conditions: &chemifacta_industry::saltworks::SaltworksConditions,
    size: FactorySize,
    design_factor: f64,
) -> Result<(SolvedDesign, SaltworksDesign)> {
    conditions.validate().map_err(error)?;
    capacity::validate_capacity_factor(design_factor)?;
    let capital = chemifacta_industry::saltworks::SaltworksCapital::bundled()?;
    let ratio = match size {
        FactorySize::Pilot => 1.0,
        FactorySize::Industry => capital.industry_ratio,
    };
    let climate = region_climate(region);
    let mut design = SaltworksDesign {
        conditions: *conditions,
        feed_water_kg_per_day: capital.feed_water_kg_per_day(ratio, design_factor),
        annual_evaporation_mm: climate.annual_evaporation_mm,
        annual_precipitation_mm: climate.annual_precipitation_mm,
        ambient_temperature_k: climate.ambient_temperature_k.0,
        brine: brine_per_tonne_water(natural_stock)?,
        installation: chemifacta_industry::saltworks::SaltworksInstallation {
            pan_area_m2: 0.0,
            dryer_area_m2: 0.0,
            pond_area_m2: 0.0,
            vessels: 0,
            construction_silver: 0,
            crew: 0,
        },
    };
    let plan = saltworks_plan(&design, size)?;
    design.installation = capital.installation(
        saltworks_model()?,
        &plan,
        size.dimensions_scaled(design_factor)?,
    )?;
    Ok((SolvedDesign::saltworks_from(plan)?, design))
}

fn saltworks_process_costs(
    plan: &chemifacta_industry::saltworks::SaltworksPlan,
    costs: &Costs,
) -> Result<BTreeMap<String, f64>> {
    let mut out = BTreeMap::new();
    for load in &plan.loads {
        match load.port.as_str() {
            chemifacta_industry::saltworks::BRINE_PORT => {
                let mut h2o = 0.0;
                let mut salts = 0.0;
                for (species, kg) in &load.species_kg_per_t_product {
                    if Chemical::from_species(species)?.formula() == "H2O" {
                        h2o += kg;
                    } else {
                        salts += kg;
                    }
                }
                *out.entry("raw:brine".into()).or_default() +=
                    h2o * costs.water_per_kg + salts * costs.brine_salt_per_kg;
            }
            chemifacta_industry::saltworks::WASH_WATER_PORT => {
                *out.entry("raw:water".into()).or_default() +=
                    load.mass_kg_per_t_product * costs.water_per_kg;
            }
            chemifacta_industry::saltworks::FUEL_PORT => {
                *out.entry("fuel:carbon".into()).or_default() +=
                    load.mass_kg_per_t_product * costs.carbon_per_kg;
            }
            chemifacta_industry::saltworks::GYPSUM_PORT => {
                *out.entry("waste:solid".into()).or_default() +=
                    load.mass_kg_per_t_product * costs.solid_waste_per_kg;
            }
            chemifacta_industry::saltworks::BITTERN_PORT
            | chemifacta_industry::saltworks::WASH_EFFLUENT_PORT => {
                *out.entry("waste:liquid".into()).or_default() +=
                    load.mass_kg_per_t_product * costs.liquid_waste_per_kg;
            }
            _ => {}
        }
    }
    Ok(out)
}

impl RegionalIndustry {
    pub(super) fn saltworks_quote(
        &self,
        region: &Region,
        topology: &PublicScenario,
        conditions: &chemifacta_industry::saltworks::SaltworksConditions,
        size: FactorySize,
        design_factor: f64,
    ) -> Result<(SolvedDesign, SaltworksDesign)> {
        conditions.validate().map_err(error)?;
        capacity::validate_capacity_factor(design_factor)?;
        if !topology
            .terminals
            .iter()
            .any(|t| t.material == Material::Brine && t.known(region.knowledge()))
        {
            return Err(RegionalError::MissingSource(Material::Brine));
        }
        let lake = self.lake_brine_view(region)?;
        saltworks_quote_for_stock(
            region,
            &natural_brine(&lake.liquor)?,
            conditions,
            size,
            design_factor,
        )
    }
    /// SALT1c (LOC2): Compare candidate sites for a saltworks using ONLY
    /// player-analyzed brine (`DissolvedComponentMgPerWaterLiter`). Without a
    /// complete 4-salt analysis, returns candidate locations with `estimate: None`
    /// and never reads true lake water. Returns [`RegionalError::NoSalt`] when
    /// the analyzed brine and `conditions` crystallize no halite.
    pub fn compare_saltworks_sites(
        &self,
        region: &Region,
        conditions: chemifacta_industry::saltworks::SaltworksConditions,
    ) -> Result<SaltworksComparison> {
        self.check_region(region)?;
        conditions.validate().map_err(error)?;
        let topology = self.planning_topology(region)?;
        if !topology
            .terminals
            .iter()
            .any(|t| t.material == Material::Brine && t.known(region.knowledge()))
        {
            return Ok(SaltworksComparison {
                sites: Vec::new(),
                rejected: topology.candidates,
                brine_analysis_day: None,
            });
        }
        let Some((stock, day)) = brine::analyzed_brine_stock(region)? else {
            let mut sites = Vec::new();
            let mut rejected = Vec::new();
            for &candidate in &topology.candidates {
                match Self::check_candidate_topology(region, &topology, candidate) {
                    Ok(()) => sites.push(SaltworksSite {
                        site: candidate,
                        position: topology.network.nodes()[&candidate].position,
                        estimate: None,
                    }),
                    Err(RegionalError::SiteTooLow) => rejected.push(candidate),
                    Err(e) => return Err(e),
                }
            }
            return Ok(SaltworksComparison {
                sites,
                rejected,
                brine_analysis_day: None,
            });
        };
        let (solved, design) =
            saltworks_quote_for_stock(region, &stock, &conditions, FactorySize::Pilot, 1.0)?;
        let sw_plan = solved
            .saltworks
            .as_ref()
            .ok_or_else(|| error("saltworks without a plan"))?;
        let costs_table = bundled_costs()?;
        let base_costs = saltworks_process_costs(sw_plan, costs_table)?;
        let evaluator = Evaluator {
            network: &topology.network,
            catalog: &topology.catalog,
            knowledge: region.knowledge(),
            terminals: &topology.terminals,
            costs: costs_table,
            product_t_per_day: sw_plan.metrics.halite_kg_per_day / 1000.0,
        };
        let mut sites = Vec::new();
        let mut rejected = Vec::new();
        for &candidate in &topology.candidates {
            match Self::check_candidate_topology(region, &topology, candidate) {
                Ok(()) => {}
                Err(RegionalError::SiteTooLow) => {
                    rejected.push(candidate);
                    continue;
                }
                Err(e) => return Err(e),
            }
            let (position, transport, logistics) =
                match evaluator.evaluate_demands(&sw_plan.demands, candidate) {
                    Ok(v) => v,
                    Err(chemifacta_industry::IndustryError::Logistics(
                        chemifacta_logistics::LogisticsError::NoRoute,
                    )) => {
                        rejected.push(candidate);
                        continue;
                    }
                    Err(e) => return Err(e.into()),
                };
            let mut site_costs = base_costs.clone();
            for t in &transport {
                *site_costs
                    .entry(format!("transport:{:?}", t.demand.material))
                    .or_default() += t.cost_per_t;
            }
            let total_cost_per_t: f64 = site_costs.values().sum();
            ensure(total_cost_per_t.is_finite(), "saltworks cost overflow")?;
            sites.push(SaltworksSite {
                site: candidate,
                position,
                estimate: Some(SaltworksSiteEstimate {
                    costs: site_costs,
                    total_cost_per_t,
                    pond_area_m2: design.installation.pond_area_m2,
                    halite_kg_per_day: sw_plan.metrics.halite_kg_per_day,
                    wet_product_kg_per_day: sw_plan.metrics.product_kg_per_day,
                    dry_nacl_fraction: sw_plan.metrics.dry_nacl_fraction,
                    transport,
                    logistics,
                }),
            });
        }
        sites.sort_by(|a, b| {
            let ca = a
                .estimate
                .as_ref()
                .map_or(f64::INFINITY, |e| e.total_cost_per_t);
            let cb = b
                .estimate
                .as_ref()
                .map_or(f64::INFINITY, |e| e.total_cost_per_t);
            ca.total_cmp(&cb).then(a.site.cmp(&b.site))
        });
        Ok(SaltworksComparison {
            sites,
            rejected,
            brine_analysis_day: Some(day),
        })
    }
}

/// PERF3 2-A: whether a saltworks' held brine (`held`, a day's lot `daily`;
/// per tonne of water `actual`) left its recipe `recipe` (per tonne of
/// water) by more than `RECIPE_TOLERANCE`, on the basis of every works: each
/// species (water included) per kg of the brine's NaCl, after the ions are
/// counted as their neutral salts; or holds a surplus over one day's
/// tolerance (`recipe_surplus_exceeded`). `rounding` is the held stock's
/// accumulated ug rounding. A brine without NaCl changes on any difference.
fn saltworks_recipe_changed(
    held: &Stock,
    daily: &Stock,
    actual: &Stock,
    recipe: &Stock,
    rounding: f64,
) -> Result<bool> {
    let nacl = Chemical::new("NaCl", Phase::Aqueous)?;
    let (actual, recipe) = (
        super::brine::neutral_brine_stock(actual)?,
        super::brine::neutral_brine_stock(recipe)?,
    );
    let (a_nacl, r_nacl) = (actual.mass(&nacl).0 as f64, recipe.mass(&nacl).0 as f64);
    let held_nacl = super::brine::neutral_brine_stock(held)?.mass(&nacl).0 as f64;
    let daily_nacl = super::brine::neutral_brine_stock(daily)?.mass(&nacl).0 as f64;
    if a_nacl == 0.0 || r_nacl == 0.0 {
        return Ok(actual != recipe);
    }
    Ok(actual
        .entries()
        .keys()
        .chain(recipe.entries().keys())
        .any(|c| {
            let a = actual.mass(c).0 as f64 / a_nacl;
            let r = recipe.mass(c).0 as f64 / r_nacl;
            recipe_changed(a, r, held_nacl, rounding)
                || (daily_nacl > 0.0
                    && recipe_surplus_exceeded(a, r, held_nacl, daily_nacl, rounding))
        }))
}

impl RegionalIndustry {
    /// SALT1b-2: a saltworks re-solves its daily recipe from its held brine
    /// when the held composition (a lake changes daily) has left the recipe
    /// by more than `RECIPE_TOLERANCE` (PERF3 2-A: the rule of every works,
    /// per kg of the brine's NaCl, `saltworks_recipe_changed`), or when it
    /// holds a day's water but not a day's lot. The installation stays as
    /// bought.
    pub(super) fn refresh_saltworks_batches(&mut self) -> Result<()> {
        let ids: Vec<u64> = self
            .factories
            .iter()
            .filter(|(_, f)| f.saltworks.is_some())
            .map(|(id, _)| *id)
            .collect();
        if ids.is_empty() {
            return Ok(());
        }
        let costs = bundled_costs()?;
        let labor = crate::EconomyConfig::bundled()?.labor_per_equipment_day;
        for id in ids {
            let f = &self.factories[&id];
            let design = f.saltworks.clone().expect("saltworks design");
            let Some(i) = f
                .feeds
                .iter()
                .position(|p| p.port == chemifacta_industry::saltworks::BRINE_PORT)
            else {
                continue;
            };
            let held = &f.feeds[i].stock;
            let daily = &f.feeds[i].daily_stock;
            if held.water_mass().0 == 0 || held.water_mass().0 < daily.water_mass().0 {
                continue;
            }
            let actual = brine_per_tonne_water(held)?;
            let shortage = !contains(held, daily);
            let changed = saltworks_recipe_changed(
                held,
                daily,
                &actual,
                &design.brine,
                16.0 * (f.produced_days + 2) as f64,
            )?;
            if !(shortage || changed) {
                continue;
            }
            let mut next = design.clone();
            next.brine = actual;
            // A held brine that makes no halite, or that the model cannot
            // solve (a species of a works' emission it does not know), keeps
            // the last recipe; what the recipe does not take stays owned in
            // the port [simplification].
            let Ok(plan) = saltworks_plan(&next, f.size) else {
                continue;
            };
            let solved = SolvedDesign::saltworks_from(plan)?;
            let capacity = saltworks_capacity(&solved);
            let product = capacity.product_kg_per_day;
            let mut feeds = f.feeds.clone();
            let mut outputs = BTreeMap::new();
            for load in &solved.loads {
                let stock = load_stock(load, product)?;
                if mass(&stock)? == 0 {
                    continue;
                }
                if !load.incoming {
                    outputs.insert(load.port.clone(), stock);
                    continue;
                }
                if !load.transport_required {
                    continue;
                }
                // A port the new recipe needs that the works was not built
                // with (wash water, fuel): keep the last recipe.
                let Some(feed) = feeds.iter_mut().find(|p| p.port == load.port) else {
                    outputs.clear();
                    break;
                };
                feed.daily_stock = stock;
                let mut request = feed.route.request.clone();
                request.amount = FreightGrams(
                    u64::try_from(mass(&feed.daily_stock)?.div_ceil(1_000_000)).map_err(error)?,
                );
                feed.route = self
                    .logistics
                    .network()
                    .route(self.logistics.catalog(), &request)?;
            }
            if outputs.is_empty() {
                continue;
            }
            // Ports the new recipe no longer needs take nothing.
            for feed in &mut feeds {
                if !solved
                    .loads
                    .iter()
                    .any(|l| l.incoming && l.transport_required && l.port == feed.port)
                {
                    feed.daily_stock = Stock::default();
                }
            }
            let mut operating = f
                .crew_count
                .checked_mul(labor)
                .ok_or_else(|| error("labor overflow"))?;
            for feed in feeds.iter().filter(|p| !p.daily_stock.entries().is_empty()) {
                operating = operating
                    .checked_add(purchase_cost(feed, costs)?)
                    .and_then(|n| n.checked_add(feed.route.cost_microcredits.div_ceil(1_000_000)))
                    .ok_or_else(|| error("operating cost overflow"))?;
            }
            operating = operating
                .checked_add(disposal_cost(&outputs, costs)?)
                .ok_or_else(|| error("operating cost overflow"))?;
            let f = self.factories.get_mut(&id).expect("factory");
            f.saltworks = Some(next);
            f.product_kg_per_day = product;
            f.capacity = capacity;
            f.feeds = feeds;
            f.outputs = outputs;
            f.operating_silver_per_day = operating;
            f.process_cache = ProcessCache::default();
        }
        Ok(())
    }
}

impl RegionalIndustry {
    /// SALT1b-2 (decision 7) / SALT1b-4 (rule 5): a salt port saved before
    /// SALT1b-2 took pure NaCl from the lake shore; a salt port saved before
    /// SALT1b-4 paid the 0.25 silver/kg placeholder at the city merchant.
    /// Both keep their name, daily halite, held stock and lots on their way;
    /// their next lots pay the city merchant's traditional salt price.
    pub(super) fn adopt_merchant_salt(
        &mut self,
        region: &Region,
        prices: Option<MerchantPrices>,
    ) -> Result<()> {
        const PRE_SALT1B4_SALT_PER_KG: f64 = 0.25;
        let ports: Vec<(u64, usize)> = self
            .factories
            .iter()
            .flat_map(|(id, f)| {
                f.feeds
                    .iter()
                    .enumerate()
                    .filter(|(_, p)| {
                        p.material == Material::Salt
                            && (p.source.origin != Origin::Public
                                || p.silver_per_kg == Some(PRE_SALT1B4_SALT_PER_KG))
                            && !p.daily_stock.entries().is_empty()
                    })
                    .map(move |(i, _)| (*id, i))
            })
            .collect();
        if ports.is_empty() {
            return Ok(());
        }
        let merchant = self
            .merchant_salt(region, prices)?
            .ok_or(RegionalError::MissingSource(Material::Salt))?;
        let topology = self.planning_topology(region)?;
        let costs = bundled_costs()?;
        for (id, i) in ports {
            let f = &self.factories[&id];
            let feed = &f.feeds[i];
            let mut next = feed.clone();
            if feed.source.origin != Origin::Public {
                let grams = FreightGrams(
                    u64::try_from(mass(&feed.daily_stock)?.div_ceil(1_000_000)).map_err(error)?,
                );
                let mut best: Option<(u128, NodeId, chemifacta_logistics::RouteQuote, Terminal)> =
                    None;
                for t in topology
                    .terminals
                    .iter()
                    .filter(|t| t.material == Material::Salt && t.origin == Origin::Public)
                {
                    let request = FreightRequest {
                        from: t.node,
                        to: f.site,
                        cargo: Material::Salt.cargo().into(),
                        amount: grams,
                        metric: RouteMetric::Cost,
                    };
                    match topology.network.route(&topology.catalog, &request) {
                        Ok(route) => {
                            let key = (u128::from(route.cost_microcredits), t.node);
                            if best.as_ref().is_none_or(|b| key < (b.0, b.1)) {
                                best = Some((key.0, key.1, route, t.clone()));
                            }
                        }
                        Err(chemifacta_logistics::LogisticsError::NoRoute) => {}
                        Err(e) => return Err(e.into()),
                    }
                }
                let (_, _, route, terminal) =
                    best.ok_or(RegionalError::MissingSource(Material::Salt))?;
                next.source = terminal;
                next.route = route;
                let port = SaltPort::of(&next).ok_or_else(|| error("salt feed port"))?;
                next.merchant_lot = Some(port.lot(&merchant.template, &next.daily_stock)?);
            }
            let old = purchase_cost(feed, costs)?
                .checked_add(feed.route.cost_microcredits.div_ceil(1_000_000))
                .ok_or_else(|| error("operating cost overflow"))?;
            next.silver_per_kg = Some(merchant.silver_per_kg);
            let new = purchase_cost(&next, costs)?
                .checked_add(next.route.cost_microcredits.div_ceil(1_000_000))
                .ok_or_else(|| error("operating cost overflow"))?;
            let f = self.factories.get_mut(&id).expect("factory");
            f.operating_silver_per_day = f
                .operating_silver_per_day
                .saturating_sub(old)
                .checked_add(new)
                .ok_or_else(|| error("operating cost overflow"))?;
            f.feeds[i] = next;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Decision 4a: a lake beyond the M3a boundary when fully dissolved
    /// (region 6's generation) gives a saturated liquor (Mg- and
    /// sulfate-rich: its halite is in the crust); a lot of it is an exact
    /// parcel of the node, which keeps the rest (the environment's audit
    /// holds). A lake within the boundary is drawn as it is.
    #[test]
    fn a_lake_beyond_the_boundary_gives_its_liquor_and_keeps_its_crust() {
        let config = chemifacta_world::GenerationConfig {
            kind: chemifacta_world::RegionKind::AridPlateau,
            floor_elevation_mm: 1_800_000,
            mean_temperature_millikelvin: 284_150,
            annual_precipitation_mm: 120,
            annual_evaporation_mm: 1_800,
            population: Some(12_000),
            ..chemifacta_world::GenerationConfig::bundled().unwrap()
        };
        let mut region = Region::generate_with(0x504c4154, &config).unwrap();
        let runtime = RegionalIndustry::new(&mut region).unwrap();
        let node = runtime.environment.lake_node().unwrap();
        let stock = runtime.environment.water_nodes()[&node].stock.clone();
        assert!(dissolved_ionic_strength(&stock).unwrap() > BRINE_IONIC_STRENGTH_CUTOFF_MOL_PER_KG);
        let lake = runtime.lake_brine_view(&region).unwrap();
        assert!(lake.crust.is_some());
        for (c, m) in lake.liquor.entries() {
            assert!(m.0 <= stock.mass(c).0, "{c:?}");
        }
        // The liquor (fully dissolved; its complexes apart) is at the
        // boundary, far below the whole inventory.
        let i = dissolved_ionic_strength(&lake.liquor).unwrap();
        assert!((5.0..=12.5).contains(&i), "{i}");
        let ratio = |s: &Stock| {
            s.mass(&Chemical::new("MgCl2", Phase::Aqueous).unwrap()).0 as f64
                / s.mass(&Chemical::new("NaCl", Phase::Aqueous).unwrap()).0 as f64
        };
        assert!(ratio(&lake.liquor) > 2.0 * ratio(&stock));
        // A lot of 1,000 L: an exact parcel of the node.
        let lot = liquor_lot(&lake.liquor, 1_000).unwrap();
        assert_eq!(lot.water_mass().0, 1_000 * 1_000_000_000);
        let mut environment = runtime.environment.clone();
        assert_eq!(environment.extract_parcel(node, &lot).unwrap(), lot);
        let after = &environment.water_nodes()[&node].stock;
        for (c, m) in stock.entries() {
            assert_eq!(after.mass(c).0 + lot.mass(c).0, m.0, "{c:?}");
        }
        assert!(environment.conservation_audit().unwrap().balanced);
        // More than the node holds is refused, nothing changes.
        let mut whole = lot.clone();
        merge(&mut whole, &stock).unwrap();
        let mut refused = runtime.environment.clone();
        assert!(refused.extract_parcel(node, &whole).is_err());
        assert_eq!(refused, runtime.environment);
        // Deterministic.
        assert_eq!(runtime.lake_brine_view(&region).unwrap(), lake);
        // A lake within the boundary is drawn as it is.
        let mut basin = Region::generate(0x4348454d).unwrap();
        let basin_runtime = RegionalIndustry::new(&mut basin).unwrap();
        let view = basin_runtime.lake_brine_view(&basin).unwrap();
        assert!(view.crust.is_none());
        let basin_node = basin_runtime.environment.lake_node().unwrap();
        assert_eq!(
            view.liquor,
            basin_runtime.environment.water_nodes()[&basin_node].stock
        );
    }
}

/// SALT1b-3: the salt ports and how a lot is measured and kept there.
/// `Neutral`: the sulfate route's `salt-intake:feed`, kept as neutral
/// anhydrous salts and water (`neutral_salt_stock`), measured by its NaCl.
/// `Dissolved`: an ammonia works' `salt-dissolver:feed`, kept as ions
/// (`dissolved_salt_stock`; its water joins the dissolving water), measured
/// by its sodium.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum SaltPort {
    Neutral,
    Dissolved,
}
pub(super) const SALT_INTAKE_PORT: &str = "salt-intake:feed";
pub(super) const SALT_DISSOLVER_PORT: &str = "salt-dissolver:feed";
pub(super) const DISSOLVING_WATER_PORT: &str = "dissolving-water-intake:feed";
impl SaltPort {
    pub(super) fn of(feed: &Feed) -> Option<Self> {
        (feed.material == Material::Salt)
            .then(|| Self::from_port(&feed.port))
            .flatten()
    }
    pub(super) fn from_port(port: &str) -> Option<Self> {
        match port {
            SALT_INTAKE_PORT => Some(Self::Neutral),
            SALT_DISSOLVER_PORT => Some(Self::Dissolved),
            _ => None,
        }
    }
    /// The port's measure of any salt lot (ug).
    pub(super) fn measure(self, stock: &Stock) -> Result<u128> {
        if stock.entries().is_empty() {
            return Ok(0);
        }
        Ok(match self {
            Self::Neutral => neutral_salt_stock(stock)?.mass(&halite()?).0,
            Self::Dissolved => {
                dissolved_salt_stock(stock)?
                    .0
                    .mass(&Chemical::new("Na+", Phase::Aqueous)?)
                    .0
            }
        })
    }
    /// What one daily lot needs of the measure.
    pub(super) fn need(self, daily: &Stock) -> Result<u128> {
        Ok(match self {
            Self::Neutral => daily.mass(&halite()?).0,
            Self::Dissolved => daily.mass(&Chemical::new("Na+", Phase::Aqueous)?).0,
        })
    }
    /// The salt as the port holds it (neutral salts and water, or the
    /// dissolved ions; their water goes to the dissolving-water port).
    fn form(self, stock: &Stock) -> Result<Stock> {
        match self {
            Self::Neutral => neutral_salt_stock(stock),
            Self::Dissolved => Ok(dissolved_salt_stock(stock)?.0),
        }
    }
    /// SALT1b-3: whether `lot`, as the port holds it, covers every species
    /// of `daily` that `source` holds (the ug rounding of the conversion
    /// could otherwise leave a trace short and re-solve the works' design,
    /// as PROC5's trace rule does, for no change of composition).
    fn covers(self, lot: &Stock, daily: &Stock, source: &Stock) -> Result<bool> {
        let held = self.form(lot)?;
        Ok(daily
            .entries()
            .iter()
            .filter(|(c, _)| source.mass(c).0 > 0)
            .all(|(c, m)| held.mass(c).0 >= m.0))
    }
    /// The part of `stock` holding at least the daily lot's measure (every
    /// species in the same proportion), and every species of `daily` the
    /// stock holds, unless that takes more than 0.01 % beyond the measure
    /// (a stock of another composition: its design is re-solved).
    pub(super) fn portion(self, stock: &Stock, daily: &Stock) -> Result<Stock> {
        let need = self.need(daily)?;
        let have = self.measure(stock)?;
        ensure(have >= need && need > 0, "own salt lot")?;
        let source = self.form(stock)?;
        let cap = need + need / 10_000;
        let mut take = need;
        loop {
            let lot = portion(stock, take, have)?;
            if take == have
                || (self.measure(&lot)? >= need
                    && (take >= cap || self.covers(&lot, daily, &source)?))
            {
                return Ok(lot);
            }
            take = (take + 1 + need / 1_000_000).min(have);
        }
    }
    /// A lot of `template` (any salt) holding at least the daily lot's
    /// measure, and every species of `daily` the template holds unless that
    /// takes more than 0.01 % beyond the measure (as `portion`).
    pub(super) fn lot(self, template: &Stock, daily: &Stock) -> Result<Stock> {
        let need = self.need(daily)?;
        let per = self.measure(template)?;
        ensure(per > 0 && need > 0, "salt template")?;
        let source = self.form(template)?;
        let cap = need + need / 10_000;
        let mut scaled = need;
        loop {
            let lot = Stock::new(
                template
                    .entries()
                    .iter()
                    .map(|(c, m)| {
                        Ok((
                            c.clone(),
                            Micrograms(
                                m.0.checked_mul(scaled)
                                    .ok_or_else(|| error("salt lot overflow"))?
                                    .div_ceil(per),
                            ),
                        ))
                    })
                    .collect::<Result<Vec<_>>>()?,
            )?;
            if self.measure(&lot)? >= need
                && (scaled >= cap || self.covers(&lot, daily, &source)?)
            {
                return Ok(lot);
            }
            scaled += 1 + need / 1_000_000;
        }
    }
}

/// Element amounts (mol) of the salt elements of a stock.
fn salt_elements(stock: &Stock) -> Result<BTreeMap<&'static str, f64>> {
    let model = saltworks_model()?;
    let mut out = BTreeMap::new();
    for (s, n) in stock_mixture(stock)?.amounts() {
        for (symbol, count) in s.formula().composition() {
            let key = match symbol.as_str() {
                "Na" => "Na",
                "K" => "K",
                "Mg" => "Mg",
                "Ca" => "Ca",
                "S" => "S",
                "Cl" => "Cl",
                _ => continue,
            };
            *out.entry(key).or_insert(0.0) += n.0 * f64::from(*count);
        }
    }
    let _ = model;
    Ok(out)
}

/// `entries` (formula, phase, mol) as an integer stock whose total is exactly
/// `total`: each rounded to the microgram, the remainder `H2O(l)` (the lot's
/// water and the traces of other species), or taken from the largest entry
/// if the rounding overshoots. A bookkeeping change of form only.
fn exact_stock(entries: &[(&str, Phase, f64)], total: u128) -> Result<Stock> {
    let model = saltworks_model()?;
    let mut out: Vec<(Chemical, u128)> = Vec::new();
    for (f, p, mol) in entries {
        if *mol <= 0.0 {
            continue;
        }
        let ug = (mol * model.molar_mass(f)? * 1e9).round();
        ensure(ug.is_finite() && ug >= 0.0, "salt bookkeeping")?;
        if ug > 0.0 {
            out.push((Chemical::new(f, *p)?, ug as u128));
        }
    }
    let assigned: u128 = out.iter().map(|(_, m)| *m).sum();
    if assigned <= total {
        if total > assigned {
            out.push((Chemical::new("H2O", Phase::Liquid)?, total - assigned));
        }
    } else {
        let over = assigned - total;
        let largest = out
            .iter_mut()
            .max_by_key(|(_, m)| *m)
            .ok_or_else(|| error("salt bookkeeping"))?;
        ensure(largest.1 > over, "salt bookkeeping")?;
        largest.1 -= over;
    }
    let mut merged: BTreeMap<Chemical, u128> = BTreeMap::new();
    for (c, m) in out {
        *merged.entry(c).or_default() += m;
    }
    Ok(Stock::new(
        merged.into_iter().map(|(c, m)| (c, Micrograms(m))),
    )?)
}

/// SALT1b-3: a salt lot (any form: crystals, hydrates, adhering liquor) as
/// the sulfate route keeps it: neutral anhydrous salts paired from its
/// element totals (sulfate to Ca, then Mg, then Na; K as KCl; the rest of
/// Mg and Ca as chlorides; the rest of Na as NaCl) and water (all the rest,
/// with any trace of other species). Mass exact; elements to the microgram.
pub(super) fn neutral_salt_stock(stock: &Stock) -> Result<Stock> {
    let total = mass(stock)?;
    let e = salt_elements(stock)?;
    let get = |k: &str| e.get(k).copied().unwrap_or(0.0).max(0.0);
    let caso4 = get("Ca").min(get("S"));
    let s1 = get("S") - caso4;
    let mgso4 = get("Mg").min(s1);
    let s2 = s1 - mgso4;
    let na2so4 = (get("Na") / 2.0).min(s2);
    let s = Phase::Solid;
    exact_stock(
        &[
            ("NaCl", s, get("Na") - 2.0 * na2so4),
            ("KCl", s, get("K")),
            ("MgCl2", s, get("Mg") - mgso4),
            ("CaCl2", s, get("Ca") - caso4),
            ("Na2SO4", s, na2so4),
            ("MgSO4", s, mgso4),
            ("CaSO4", s, caso4),
        ],
        total,
    )
}

/// SALT1b-3: a salt lot dissolved for an ammonia works: its ions (Na+, K+,
/// Mg2+, Ca2+, SO4^2- from its element totals, Cl- from electroneutrality,
/// as the sulfate port's neutral salts) and its water (all the rest). Mass
/// exact. A lot's liquor ions are rounded to the microgram one by one, so
/// its Cl differs from the neutral amount by that rounding (a scaled lot by
/// the scaled rounding); counting it as water keeps the ions neutral, so
/// PROC5's reading of a raw brine (`neutral_brine_stock`) pairs Mg and Ca
/// as chlorides instead of keeping them as unpaired ions.
pub(super) fn dissolved_salt_stock(stock: &Stock) -> Result<(Stock, Stock)> {
    let total = mass(stock)?;
    let e = salt_elements(stock)?;
    let get = |k: &str| e.get(k).copied().unwrap_or(0.0).max(0.0);
    let chloride =
        (get("Na") + get("K") + 2.0 * get("Mg") + 2.0 * get("Ca") - 2.0 * get("S")).max(0.0);
    let aq = Phase::Aqueous;
    let all = exact_stock(
        &[
            ("Na+", aq, get("Na")),
            ("K+", aq, get("K")),
            ("Mg^2+", aq, get("Mg")),
            ("Ca^2+", aq, get("Ca")),
            ("Cl-", aq, chloride),
            ("SO4^2-", aq, get("S")),
        ],
        total,
    )?;
    let water = Chemical::new("H2O", Phase::Liquid)?;
    let w = all.mass(&water).0;
    let mut ions = all;
    subtract(&mut ions, &Stock::new([(water.clone(), Micrograms(w))])?)?;
    Ok((
        ions,
        Stock::new(
            [(water, Micrograms(w))]
                .into_iter()
                .filter(|(_, m)| m.0 > 0),
        )?,
    ))
}

/// SALT1b-3: the sulfate route's salt design of a salt (any form), per kg
/// of its NaCl (None without NaCl).
/// SALT1b-3: `stock` scaled exactly (whole multiples of every mass) to at
/// least 1e15 ug, so that a design read from a small template (the
/// merchant's 1 kg) does not carry the template's microgram rounding into
/// every daily lot (a 1 kg template converted to neutral salts is good to
/// about 1e-9 per kg; a 124 kg daily lot would then miss PROC5's rounding
/// envelope of 32 ug and re-solve the works on its first day).
fn magnified(stock: &Stock) -> Result<Stock> {
    let total = mass(stock)?;
    ensure(total > 0, "salt bookkeeping")?;
    let k = (1_000_000_000_000_000u128 / total).max(1);
    Stock::new(
        stock
            .entries()
            .iter()
            .map(|(c, m)| {
                Ok((
                    c.clone(),
                    Micrograms(
                        m.0.checked_mul(k)
                            .ok_or_else(|| error("salt bookkeeping"))?,
                    ),
                ))
            })
            .collect::<Result<Vec<_>>>()?,
    )
    .map_err(Into::into)
}

pub(super) fn salt_feed_design(
    stock: &Stock,
) -> Result<Option<chemifacta_process::soda::SaltFeedDesign>> {
    if mass(stock)? == 0 {
        return Ok(None);
    }
    let neutral = neutral_salt_stock(&magnified(stock)?)?;
    let nacl = neutral.mass(&halite()?).0 as f64;
    if nacl <= 0.0 {
        return Ok(None);
    }
    let mut impurities = BTreeMap::new();
    for f in chemifacta_process::soda::SALT_FEED_IMPURITIES {
        let m = neutral.mass(&Chemical::new(f, Phase::Solid)?).0 as f64;
        if m > 0.0 {
            impurities.insert(f.to_string(), m / nacl);
        }
    }
    Ok(Some(chemifacta_process::soda::SaltFeedDesign {
        impurities_kg_per_kg_nacl: impurities,
        water_kg_per_kg_nacl: neutral.mass(&Chemical::new("H2O", Phase::Liquid)?).0 as f64 / nacl,
    }))
}

impl Factory {
    /// SALT1b-3: put a delivered lot into feed `index`. A salt port keeps its
    /// own form (`SaltPort`); a dissolver's water joins its dissolving water.
    /// Every other port merges the lot as it is. Mass exact.
    pub(super) fn deliver(&mut self, index: usize, lot: &Stock) -> Result<()> {
        match SaltPort::of(&self.feeds[index]) {
            Some(SaltPort::Neutral) => {
                merge(&mut self.feeds[index].stock, &neutral_salt_stock(lot)?)
            }
            Some(SaltPort::Dissolved) => {
                let (ions, water) = dissolved_salt_stock(lot)?;
                merge(&mut self.feeds[index].stock, &ions)?;
                let w = self
                    .feeds
                    .iter()
                    .position(|f| f.port == DISSOLVING_WATER_PORT)
                    .ok_or_else(|| error("dissolver without its water"))?;
                merge(&mut self.feeds[w].stock, &water)
            }
            None => merge(&mut self.feeds[index].stock, lot),
        }
    }
}

/// SALT1b-3: the purification design of an ammonia works dissolving `salt`
/// (any salt lot) in fresh water under `conditions`.
pub fn dissolved_salt_design(
    salt: &Stock,
    conditions: PurificationSettings,
) -> Result<chemifacta_process::brine_purification::BrinePurificationDesign> {
    let (ions, _) = dissolved_salt_stock(&magnified(salt)?)?;
    let mut design = brine::design_from_stock_with(&ions, conditions)?;
    design.dissolved_salt = true;
    Ok(design)
}
/// SALT1b-3: the sulfate route's salt design of `salt` (any salt lot).
pub fn sulfate_salt_design(salt: &Stock) -> Result<chemifacta_process::soda::SaltFeedDesign> {
    salt_feed_design(salt)?.ok_or(RegionalError::MissingSource(Material::Salt))
}

impl RegionalIndustry {
    /// SALT1b-3: the sulfate route's salt design of the city merchant's salt
    /// from today's lake of this runtime (decision 1 (A)); the site study of
    /// a region whose lake belongs to the runtime reads it here (the region's
    /// own lake is then empty, `Region::delegate_water`).
    pub fn merchant_salt_feed_design_now(
        &self,
        region: &Region,
    ) -> Result<Option<chemifacta_process::soda::SaltFeedDesign>> {
        self.merchant_salt_feed_design_with(region, None)
    }
    /// SALT1b-4: `merchant_salt_feed_design_now` with the planet's merchant
    /// prices (whose `salt` carries the imported traditional salt where
    /// another region's salt is cheaper).
    pub fn merchant_salt_feed_design_with(
        &self,
        region: &Region,
        prices: Option<MerchantPrices>,
    ) -> Result<Option<chemifacta_process::soda::SaltFeedDesign>> {
        let prices = match prices {
            Some(p) => Some(p),
            None => Some(MerchantPrices::with_import_freight(0.0)?),
        };
        self.merchant_salt(region, prices)?
            .map(|m| sulfate_salt_design(&m.template))
            .transpose()
    }
    /// SALT1b-3: the purification design of an ammonia works here dissolving
    /// the city merchant's salt (the works' setting 「塩を溶かして使う」;
    /// the default stays the lake's brine).
    pub fn merchant_dissolved_salt_design(
        &self,
        region: &Region,
        conditions: PurificationSettings,
        prices: Option<MerchantPrices>,
    ) -> Result<chemifacta_process::brine_purification::BrinePurificationDesign> {
        let merchant = self
            .merchant_salt(region, prices)?
            .ok_or(RegionalError::MissingSource(Material::Salt))?;
        dissolved_salt_design(&merchant.template, conditions)
    }
    /// SALT1b-3: a sulfate works re-solves its daily recipe from the salt it
    /// holds when that salt's composition has changed (own salt after the
    /// merchant's, say) beyond the microgram rounding of its lots, or when it
    /// holds a day's NaCl but not a day's lot (PROC5's rule for the raw
    /// brine). The salt it holds stays owned.
    pub(super) fn refresh_salt_feeds(&mut self, region: &Region) -> Result<()> {
        let halite = halite()?;
        let mut changed = Vec::new();
        for (id, f) in &self.factories {
            let Some(current) = &f.salt_feed else {
                continue;
            };
            let Some(feed) = f
                .feeds
                .iter()
                .find(|p| SaltPort::of(p) == Some(SaltPort::Neutral))
            else {
                continue;
            };
            let nacl = feed.stock.mass(&halite).0;
            if nacl == 0 || nacl < feed.daily_stock.mass(&halite).0 {
                continue;
            }
            let Some(actual) = salt_feed_design(&feed.stock)? else {
                continue;
            };
            let rounding = 16.0 * (f.produced_days + 2) as f64 + 64.0 * f64::EPSILON * nacl as f64;
            // PERF3 2-A: the shared `RECIPE_TOLERANCE` over the ug rounding,
            // and its bound on the port's surplus (per kg of the salt's NaCl).
            let daily_nacl = feed.daily_stock.mass(&halite).0 as f64;
            let off = |a: f64, b: f64| {
                recipe_changed(a, b, nacl as f64, rounding)
                    || (daily_nacl > 0.0
                        && recipe_surplus_exceeded(a, b, nacl as f64, daily_nacl, rounding))
            };
            let chemical_change = off(actual.water_kg_per_kg_nacl, current.water_kg_per_kg_nacl)
                || chemifacta_process::soda::SALT_FEED_IMPURITIES
                    .iter()
                    .any(|k| {
                        off(
                            actual
                                .impurities_kg_per_kg_nacl
                                .get(*k)
                                .copied()
                                .unwrap_or(0.0),
                            current
                                .impurities_kg_per_kg_nacl
                                .get(*k)
                                .copied()
                                .unwrap_or(0.0),
                        )
                    });
            let shortage = !contains(&feed.stock, &feed.daily_stock);
            if chemical_change || shortage {
                changed.push((*id, actual));
            }
        }
        let ids: Vec<u64> = changed.iter().map(|(id, _)| *id).collect();
        for (id, design) in changed {
            self.factories.get_mut(&id).expect("factory").salt_feed = Some(design);
        }
        self.refresh_existing_brine_templates(region, &ids)
    }
    /// SALT1b-3 (decision 7's way): a sulfate works saved before SALT1b-3
    /// took its salt as pure NaCl. It adopts the design of the salt it buys
    /// (its merchant lot, else the merchant's salt now): the held salt is
    /// kept in the port's form, the daily lots and running cost follow the
    /// design; the lots on their way, the ledger and past days are kept.
    pub(super) fn adopt_salt_feed(
        &mut self,
        region: &Region,
        prices: Option<MerchantPrices>,
    ) -> Result<()> {
        let ids: Vec<u64> = self
            .factories
            .iter()
            .filter(|(_, f)| f.method == FactoryMethod::Sulfate && f.salt_feed.is_none())
            .map(|(id, _)| *id)
            .collect();
        if ids.is_empty() {
            return Ok(());
        }
        let mut merchant = None;
        for id in &ids {
            let f = self.factories.get(id).expect("factory");
            let Some(i) = f.feeds.iter().position(|p| p.port == SALT_INTAKE_PORT) else {
                continue;
            };
            let source = match &f.feeds[i].merchant_lot {
                Some(lot) => lot.clone(),
                None => {
                    if merchant.is_none() {
                        merchant = Some(
                            self.merchant_salt(region, prices.clone())?
                                .ok_or(RegionalError::MissingSource(Material::Salt))?,
                        );
                    }
                    merchant.as_ref().expect("merchant").template.clone()
                }
            };
            let design = sulfate_salt_design(&source)?;
            let f = self.factories.get_mut(id).expect("factory");
            f.feeds[i].stock = neutral_salt_stock(&f.feeds[i].stock)?;
            f.salt_feed = Some(design);
        }
        self.refresh_existing_brine_templates(region, &ids)
    }
}
