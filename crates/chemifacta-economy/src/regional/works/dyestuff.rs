//! ORG1f (docs/design/org1-organic.md 「ORG1f の質問への答え」,
//! docs/process/ORG1f.md): the tar distillery (「タール蒸留所」) and the
//! synthetic alizarin works (「アリザリン工場」), run by
//! `chemifacta_core::alizarin_works`.
//!
//! - **Tar distillery**: the coke ovens' tar of the warehouse, cut by ORG1c's
//!   measured aggregate; the anthracene oil pressed to crude anthracene
//!   (40 %) and its mother liquor. The stills burn the day's heavy oil, then
//!   its pitch, then warehouse coal; the still loss burns to the air. The
//!   condensers take river water and give it back. Everything else goes to the
//!   warehouse.
//! - **Alizarin works**: crude anthracene of the warehouse; the lead
//!   chambers' acid; bichromate, fuming acid and chlorate bought from the
//!   city's merchants every day; caustic soda from the warehouse, or soda ash
//!   and quicklime causticized in the works as the refinery does; soda ash to
//!   neutralise the sulphonic acid; limestone for the chalk. The residue of
//!   the anthracene's purification burns under the vats, then coal. The paste
//!   goes to the warehouse; the chromium liquor and the other liquors to the
//!   river; the gypsum mud to a dump; the gases to the air.
//!
//! Both work the most of their size that the feeds, the fuel, the river and
//! the day's funds allow [simplification: a short day is the same works at a
//! smaller flow].

use super::kilns::SodaDraw;
use super::refining::{
    CausticTake, causticize_heat_j, causticize_unit, short_of, split_acid, water_stock,
};
use super::superphosphate::{AcidDraw, acid_lot_from_stock};
use super::*;
use chemifacta_core::{
    alizarin_works::{self as dye, ChainFeed, Pool, Requirements},
    kiln,
    nitric::plant::plant_params,
    soap::{
        Amounts, Ion, MATERIAL_MIX, MATERIAL_SODA_ASH,
        causticize::{CausticizeSettings, causticize},
        works::works_settings as soap_settings,
    },
};

/// Specific heat of the cooling water, J/kg/K.
const WATER_J_PER_KG_K: f64 = 4184.0;
/// Heat below which no coal is drawn, J.
const HEAT_TRACE_J: f64 = 1e-3;
const CELSIUS_K: f64 = 273.15;
/// Limestone's lots in the warehouse.
const CHALK_FORMULA: &str = "CaCO3";

/// The warehouse items of the tar distillery's oils and pitch, the
/// byproducts the player may dispose of with the tar.
pub const TAR_PRODUCT_BYPRODUCTS: [&str; 5] = [
    ANTHRACENE_MOTHER_LIQUOR,
    TAR_LIGHT_OIL,
    TAR_MIDDLE_OIL,
    TAR_HEAVY_OIL,
    PITCH,
];

/// A works' size, crew and construction.
pub use super::refining::PlantSizeSettings;

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MerchantChemicalPrices {
    pub potassium_dichromate_silver_per_kg: f64,
    pub potassium_chlorate_silver_per_kg: f64,
    pub fuming_sulfuric_acid_silver_per_kg: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DyestuffWorksSettings {
    pub schema_version: u32,
    pub classification: String,
    pub tar_distillery: PlantSizeSettings,
    pub alizarin_works: PlantSizeSettings,
    pub merchant: MerchantChemicalPrices,
}

impl DyestuffWorksSettings {
    pub fn bundled() -> Result<&'static Self> {
        static S: OnceLock<std::result::Result<DyestuffWorksSettings, String>> = OnceLock::new();
        S.get_or_init(|| {
            let s: DyestuffWorksSettings = toml::from_str(include_str!(
                "../../../../../data/economy/dyestuff-works.toml"
            ))
            .map_err(|e| e.to_string())?;
            let prices = &s.merchant;
            if s.schema_version != 1
                || s.classification != "provisional"
                || !s.tar_distillery.valid()
                || !s.alizarin_works.valid()
                || ![
                    prices.potassium_dichromate_silver_per_kg,
                    prices.potassium_chlorate_silver_per_kg,
                    prices.fuming_sulfuric_acid_silver_per_kg,
                ]
                .iter()
                .all(|p| p.is_finite() && *p > 0.0)
            {
                return Err("invalid dyestuff works settings".into());
            }
            Ok(s)
        })
        .as_ref()
        .map_err(|e| error(e.clone()))
    }

    pub fn size(&self, kind: WorksKind) -> Option<&PlantSizeSettings> {
        match kind {
            WorksKind::TarDistillery => Some(&self.tar_distillery),
            WorksKind::AlizarinWorks => Some(&self.alizarin_works),
            _ => None,
        }
    }
}

/// A size of a tar distillery or an alizarin works within its range.
pub(super) fn checked_dyestuff(kind: WorksKind, grams_per_day: u64) -> Result<()> {
    let settings = DyestuffWorksSettings::bundled()?;
    match settings.size(kind) {
        Some(size) if size.in_range(grams_per_day) => Ok(()),
        _ => Err(refusal(match kind {
            WorksKind::TarDistillery => WorksRefusal::InvalidTarDistillery,
            _ => WorksRefusal::InvalidAlizarinWorks,
        })),
    }
}

/// What kept a day short of the size.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DyestuffLimit {
    Tar,
    CrudeAnthracene,
    Acid,
    SodaAsh,
    Quicklime,
    Limestone,
    Fuel,
    Water,
    /// The day's silver does not pay the merchants' chemicals.
    ReagentFunds,
    /// The day's silver does not pay the freight.
    Funds,
    /// No road brings the merchants' chemicals from the city.
    ReagentRoad,
}

impl DyestuffLimit {
    pub fn code(self) -> &'static str {
        match self {
            Self::Tar => "tar",
            Self::CrudeAnthracene => "crude_anthracene",
            Self::Acid => "acid",
            Self::SodaAsh => "soda_ash",
            Self::Quicklime => "quicklime",
            Self::Limestone => "limestone",
            Self::Fuel => "fuel",
            Self::Water => "water",
            Self::ReagentFunds => "reagent_funds",
            Self::Funds => "funds",
            Self::ReagentRoad => "reagent_road",
        }
    }
    fn reason(self) -> WorksReason {
        match self {
            Self::Tar => WorksReason::NoTar,
            Self::CrudeAnthracene => WorksReason::NoCrudeAnthracene,
            Self::Acid => WorksReason::NoSulfuricAcid,
            Self::SodaAsh => WorksReason::NoSodaAsh,
            Self::Quicklime => WorksReason::NoQuicklime,
            Self::Limestone => WorksReason::NoLimestone,
            Self::Fuel => WorksReason::NoFuel,
            Self::Water => WorksReason::NoWater,
            Self::ReagentFunds => WorksReason::NoReagentFunds,
            Self::Funds => WorksReason::OperatingFunds,
            Self::ReagentRoad => WorksReason::NoReagentRoad,
        }
    }
}

/// A tar distillery's running day, kg (coal and water: t).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TarDistilleryRecord {
    pub tar_kg: f64,
    pub crude_anthracene_kg: f64,
    pub mother_liquor_kg: f64,
    /// The oils and the pitch as made (before the stills burned any).
    pub light_oil_kg: f64,
    pub middle_oil_kg: f64,
    pub heavy_oil_kg: f64,
    pub pitch_kg: f64,
    /// Heavy oil and pitch burned under the stills.
    pub own_fuel_kg: f64,
    pub coal_kg: f64,
    pub water_t: f64,
    pub limit: Option<DyestuffLimit>,
}

/// An alizarin works' running day, kg (water: t).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AlizarinRecord {
    pub crude_anthracene_kg: f64,
    pub dichromate_kg: f64,
    /// The lead chambers' acid as drawn, and its H2SO4.
    pub acid_kg: f64,
    pub acid_h2so4_kg: f64,
    pub oleum_kg: f64,
    /// The pure caustic soda fused (from the warehouse and made in the
    /// works), and the warehouse's lots as drawn.
    pub naoh_kg: f64,
    pub caustic_kg: f64,
    pub causticizing_soda_ash_kg: f64,
    pub quicklime_kg: f64,
    pub causticizing_mud_kg: f64,
    pub neutralizing_soda_ash_kg: f64,
    pub limestone_kg: f64,
    pub chlorate_kg: f64,
    /// The dye (pure alizarin) and the 20 % paste.
    pub alizarin_kg: f64,
    pub paste_kg: f64,
    pub chrome_liquor_kg: f64,
    /// Chromium in the day's liquor to the river.
    pub chromium_kg: f64,
    pub liquor_kg: f64,
    pub mud_kg: f64,
    pub residue_burned_kg: f64,
    pub coal_kg: f64,
    pub water_t: f64,
    /// The merchants' chemicals paid today, silver.
    pub dichromate_silver: u64,
    pub oleum_silver: u64,
    pub chlorate_silver: u64,
    pub limit: Option<DyestuffLimit>,
}

impl AlizarinRecord {
    pub fn reagent_silver(&self) -> u64 {
        self.dichromate_silver + self.oleum_silver + self.chlorate_silver
    }
}

/// Elements as a fuel lot for the heating value.
fn fuel_j_per_kg(lot: &Lot) -> Result<f64> {
    let e = elements()?;
    let matrix = dye::element_matrix(
        "material.dyestuff_fuel",
        &lot.element_mol(e).map_err(error)?,
        e,
    )
    .map_err(error)?
    .ok_or_else(|| error("empty fuel"))?;
    Ok(kiln::fuel(
        &Lot::new("material.dyestuff_fuel", "works", vec![matrix]),
        e,
    )
    .map_err(error)?
    .combustion_j_per_kg)
}

fn molar_kg(formula: &str) -> Result<f64> {
    dye::molar_mass(formula, elements()?).map_err(error)
}

/// ORG1f-2: what a tar distillery's day makes of 1 kg of a tar, as the
/// works' day works it out (for the location comparison).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TarReference {
    /// Crude anthracene (40 %), kg.
    pub crude_kg: f64,
    /// A kg of the crude: its anthracene, mol, and the heat of the rest, J.
    pub anthracene_mol_per_crude_kg: f64,
    pub rest_j_per_crude_kg: f64,
    /// The stills' heat the day's heavy oil and pitch do not give, J.
    pub still_coal_j: f64,
    /// The condensers' once-through cooling water, kg.
    pub water_kg: f64,
}

pub fn tar_reference(tar: &Lot) -> Result<TarReference> {
    let e = elements()?;
    let kg = lot_kg(tar)?;
    let cuts = dye::distill_tar(&tar.scaled(1.0 / kg), e).map_err(error)?;
    let efficiency = dye::settings().map_err(error)?.tar_works.furnace_efficiency;
    let mut left_j = cuts.heat_j / efficiency;
    for lot in [&cuts.heavy_oil, &cuts.pitch] {
        left_j = (left_j - lot_kg(lot)? * fuel_j_per_kg(lot)?).max(0.0);
    }
    let rise = plant_params().map_err(error)?.works.cooling_water_rise_k;
    let crude_kg = lot_kg(&cuts.crude)?;
    let (anthracene_mol, rest) = dye::crude_parts(&cuts.crude, e).map_err(error)?;
    let (_, rest_lot) = take_formula(cuts.crude.clone(), "C14H10");
    let rest_j = if rest.is_empty() {
        0.0
    } else {
        lot_kg(&rest_lot)? * fuel_j_per_kg(&rest_lot)?
    };
    ensure(
        crude_kg > 0.0 && anthracene_mol > 0.0,
        "tar without anthracene",
    )?;
    Ok(TarReference {
        crude_kg,
        anthracene_mol_per_crude_kg: anthracene_mol / crude_kg,
        rest_j_per_crude_kg: rest_j / crude_kg,
        still_coal_j: left_j,
        water_kg: cuts.condenser_j / (WATER_J_PER_KG_K * rise),
    })
}

/// The chemicals of a pool as an integer environmental stock.
fn pool_stock(pool: &Pool) -> Result<Stock> {
    let mut entries = Vec::new();
    for (species, mol) in pool {
        if *mol <= 0.0 {
            continue;
        }
        let phase = match species.phase {
            "g" => Phase::Gas,
            "l" => Phase::Liquid,
            "aq" => Phase::Aqueous,
            "s" => Phase::Solid,
            _ => return Err(error("pool phase")),
        };
        entries.push((
            Chemical::new(species.formula, phase)?,
            mol * molar_kg(species.formula)?,
        ));
    }
    kg_stock(entries)
}

/// The mol of `formula` in a lot and the rest of the lot.
fn take_formula(lot: Lot, formula: &str) -> (f64, Lot) {
    let mut mol = 0.0;
    let mut rest = lot.clone();
    rest.components.clear();
    for c in lot.components {
        match &c {
            Component::Chemical {
                formula: f, mol: n, ..
            } if f == formula => mol += n,
            Component::Phase {
                species: Species::Calcite,
                mol: n,
            } if formula == CHALK_FORMULA => mol += n,
            _ => rest.components.push(c),
        }
    }
    (mol, rest)
}

/// The mass share of `formula` in a lot.
fn formula_share(lot: &Lot, formula: &str) -> Result<f64> {
    let total = lot_kg(lot)?;
    let (mol, _) = take_formula(lot.clone(), formula);
    Ok(if total > 0.0 {
        mol * molar_kg(formula)? / total
    } else {
        0.0
    })
}

/// The reagents a merchant sells, as a lot of the day's purchase.
fn bought(parts: &[(&str, &str, &str, f64)]) -> Result<Lot> {
    let mut components = Vec::new();
    for (record, formula, phase, kg) in parts {
        if *kg > 0.0 {
            components.push(Component::Chemical {
                record: (*record).into(),
                formula: (*formula).into(),
                phase: (*phase).into(),
                mol: kg / molar_kg(formula)?,
            });
        }
    }
    Ok(Lot::new(
        "material.merchant_chemical",
        "merchant",
        components,
    ))
}

/// The causticizing in the works of `soda` and `lime` with `water_kg`: the
/// clear lye's ions and the mud.
fn causticize_in_works(soda: Lot, lime: Lot, water_kg: f64) -> Result<(Amounts, Option<Lot>)> {
    let e = elements()?;
    let water = chemifacta_core::soap::lots::water(water_kg, "alizarin-works", e).map_err(error)?;
    let mut components = soda.components;
    components.extend(lime.components);
    components.extend(water.components);
    let settings = soap_settings().map_err(error)?;
    let out = causticize(
        &Lot::new(MATERIAL_MIX, "alizarin-causticizing", components),
        CausticizeSettings {
            temperature_k: CELSIUS_K + settings.causticize.temperature_c,
            stir_s: settings.causticize.stir_hours * 3600.0,
        },
        e,
    )
    .map_err(error)?;
    Ok((Amounts::of(&out.lye, e).map_err(error)?, out.mud))
}

/// The causticizing of a day.
struct Causticizing {
    water_kg: f64,
    lime: ItemPlan,
}

/// A day of `grams` of alizarin.
struct AlizarinPlan {
    grams: u64,
    /// The requirements of the day's anthracene.
    need: Requirements,
    crude: ItemPlan,
    acid: AcidDraw,
    caustic: CausticTake,
    causticize: Option<Causticizing>,
    /// The causticizing and neutralising soda ash in one draw.
    soda: SodaDraw,
    neutralizing_share: f64,
    limestone: Draw,
    coal_kg: f64,
    water_kg: f64,
    dichromate_kg: f64,
    oleum_kg: f64,
    chlorate_kg: f64,
    silver: [u64; 3],
    freight: f64,
}

/// What a day's alizarin is worked out from.
struct AlizarinShift {
    /// A mole of anthracene.
    unit: Requirements,
    position: Position,
    /// Anthracene mol and the rest's heat, J, a kg of the stored cake.
    anthracene_per_kg: f64,
    rest_j_per_kg: f64,
    full_grams: u64,
}

/// A day of `grams` of tar.
struct TarPlan {
    grams: u64,
    tar: ItemPlan,
    /// Shares of the day's heavy oil and pitch burned.
    burn_heavy: f64,
    burn_pitch: f64,
    coal_kg: f64,
    water_kg: f64,
    freight: f64,
}

impl RegionalIndustry {
    pub(super) fn tar_distillery_ready(
        &self,
        _works: &Works,
    ) -> Result<std::result::Result<(), WorksReason>> {
        if self.works_item_kg(TAR)? <= 0.0 {
            return Ok(Err(WorksReason::NoTar));
        }
        Ok(Ok(()))
    }

    pub(super) fn alizarin_works_ready(
        &self,
        _works: &Works,
    ) -> Result<std::result::Result<(), WorksReason>> {
        if self.works_item_kg(CRUDE_ANTHRACENE)? <= 0.0 {
            return Ok(Err(WorksReason::NoCrudeAnthracene));
        }
        let h2so4 = Chemical::new("H2SO4", Phase::Liquid)?;
        if !self
            .acid_stocks()?
            .iter()
            .any(|(_, _, s)| s.entries().get(&h2so4).is_some_and(|m| m.0 > 0))
        {
            return Ok(Err(WorksReason::NoSulfuricAcid));
        }
        if self.glassworks_soda_ash_kg()? <= 0.0 {
            return Ok(Err(WorksReason::NoSodaAsh));
        }
        if self.works_item_kg(CAUSTIC_SODA)? + self.works_item_kg(CAUSTIC_LIQUOR)? <= 0.0
            && self.works_item_kg(QUICKLIME)? <= 0.0
        {
            return Ok(Err(WorksReason::NoQuicklime));
        }
        if self.furnace_lots(LIMESTONE_MATERIAL).is_empty() {
            return Ok(Err(WorksReason::NoLimestone));
        }
        Ok(Ok(()))
    }

    pub(super) fn river_kg(&self, node: u32) -> f64 {
        self.environment
            .water_node_stock(node)
            .map_or(0.0, |s| s.water_mass().0 as f64 / 1e9)
    }

    /// The draws of a day of `grams` of tar, or what falls short.
    fn tar_day(
        &self,
        position: Position,
        grams: u64,
        road: &mut Haul,
        region: &Region,
        node: u32,
        available: u64,
    ) -> Result<std::result::Result<TarPlan, DyestuffLimit>> {
        let e = elements()?;
        let kg = grams as f64 / 1000.0;
        let tar = self.plan_item(road, region, TAR, kg, position)?;
        if short_of(tar.kg, kg) {
            return Ok(Err(DyestuffLimit::Tar));
        }
        let mut freight = tar.freight;
        let preview = self
            .dry_store_take(TAR, tar.kg)?
            .ok_or_else(|| error("tar distillery tar"))?;
        let cuts = dye::distill_tar(&preview, e).map_err(error)?;
        let efficiency = dye::settings().map_err(error)?.tar_works.furnace_efficiency;
        // The day's heavy oil first, then its pitch, then coal.
        let mut left_j = cuts.heat_j / efficiency;
        let mut shares = [0.0; 2];
        for (share, lot) in shares.iter_mut().zip([&cuts.heavy_oil, &cuts.pitch]) {
            let held_j = lot_kg(lot)? * fuel_j_per_kg(lot)?;
            if left_j <= HEAT_TRACE_J || held_j <= 0.0 {
                continue;
            }
            *share = (left_j / held_j).min(1.0);
            left_j = (left_j - *share * held_j).max(0.0);
        }
        let mut coal_kg = 0.0;
        if left_j > HEAT_TRACE_J {
            let Some((combustion, reach)) =
                self.fuel_supply(KilnFuel::Coal, road, region, position)?
            else {
                return Ok(Err(DyestuffLimit::Fuel));
            };
            coal_kg = left_j / combustion;
            if coal_kg > reach + 1e-6 {
                return Ok(Err(DyestuffLimit::Fuel));
            }
            freight += self
                .fuel_take(KilnFuel::Coal, coal_kg, road, region, position)?
                .freight();
        }
        // Once-through cooling water of the condensers.
        let rise = plant_params().map_err(error)?.works.cooling_water_rise_k;
        let water_kg = cuts.condenser_j / (WATER_J_PER_KG_K * rise);
        if water_kg > 0.0 && water_kg + 1.0 > self.river_kg(node) {
            return Ok(Err(DyestuffLimit::Water));
        }
        if charge_value(freight)? > available {
            return Ok(Err(DyestuffLimit::Funds));
        }
        Ok(Ok(TarPlan {
            grams,
            tar,
            burn_heavy: shares[0],
            burn_pitch: shares[1],
            coal_kg,
            water_kg,
            freight,
        }))
    }

    /// One day of a tar distillery (see the module notes).
    pub(super) fn step_tar_distillery(
        &mut self,
        works: &Works,
        day: u64,
        emissions: &mut Vec<chemifacta_environment::Emission>,
        at: Today<'_>,
    ) -> Result<std::result::Result<(WorksRecord, u64), WorksReason>> {
        let e = elements()?;
        let position = works.position;
        let node = self.water_node_at_works(position)?;
        let (plan, limit) = match largest_day(works.grams_per_day, |grams| {
            self.tar_day(position, grams, at.road, at.region, node, at.available)
        })? {
            Ok(found) => found,
            Err(short) => return Ok(Err(short.reason())),
        };
        let tar = self
            .store_take_parts(TAR, &plan.tar.parts)?
            .ok_or_else(|| error("tar distillery tar"))?;
        let tar_kg = lot_kg(&tar)?;
        // Cut what was taken (the preview was its dry take).
        let cuts = dye::distill_tar(&tar, e).map_err(error)?;
        let parcel = self.draw_river(node, plan.water_kg)?;

        let crude_kg = lot_kg(&cuts.crude)?;
        let mother_kg = lot_kg(&cuts.mother_liquor)?;
        let light_kg = lot_kg(&cuts.light_oil)?;
        let middle_kg = lot_kg(&cuts.middle_oil)?;
        let heavy_kg = lot_kg(&cuts.heavy_oil)?;
        let pitch_kg = lot_kg(&cuts.pitch)?;

        let mut own_fuel_kg = 0.0;
        let mut outputs = vec![
            (CRUDE_ANTHRACENE, cuts.crude),
            (ANTHRACENE_MOTHER_LIQUOR, cuts.mother_liquor),
            (TAR_LIGHT_OIL, cuts.light_oil),
            (TAR_MIDDLE_OIL, cuts.middle_oil),
        ];
        let mut burnt: BTreeMap<String, f64> = BTreeMap::new();
        for (item, lot, share) in [
            (TAR_HEAVY_OIL, cuts.heavy_oil, plan.burn_heavy),
            (PITCH, cuts.pitch, plan.burn_pitch),
        ] {
            let kept = if share >= 1.0 {
                add_elements(&mut burnt, &lot)?;
                own_fuel_kg += lot_kg(&lot)?;
                None
            } else if share > 0.0 {
                let (taken, rest) = lot.split(share).map_err(error)?;
                add_elements(&mut burnt, &taken)?;
                own_fuel_kg += lot_kg(&taken)?;
                Some(rest)
            } else {
                Some(lot)
            };
            if let Some(rest) = kept {
                outputs.push((item, rest));
            }
        }
        self.burn_oil(works, "tar-still-flue", &burnt, day, emissions)?;
        self.burn_oil(
            works,
            "tar-still-vent",
            &cuts.vent.element_mol(e).map_err(error)?,
            day,
            emissions,
        )?;
        let mut coal_share = 1.0;
        if plan.coal_kg > 0.0 {
            let draw =
                self.fuel_take(KilnFuel::Coal, plan.coal_kg, at.road, at.region, position)?;
            let coal = self
                .take_fuel(&draw)?
                .ok_or_else(|| error("tar distillery coal"))?;
            coal_share = lot_kg(&coal)? / plan.coal_kg;
            self.burn_fuel(works, KilnFuel::Coal, &coal, day, emissions)?;
        }
        let water_t = self.return_river(
            works,
            node,
            parcel,
            0.0,
            "tar-cooling-water",
            day,
            emissions,
        )?;
        let mut outputs_kg = BTreeMap::new();
        for (item, lot) in outputs {
            let kg = lot_kg(&lot)?;
            if kg > 0.0 {
                outputs_kg.insert(item.to_owned(), kg);
                self.store_add_at(item, lot, Some(position))?;
            }
        }
        let record = TarDistilleryRecord {
            tar_kg,
            crude_anthracene_kg: crude_kg,
            mother_liquor_kg: mother_kg,
            light_oil_kg: light_kg,
            middle_oil_kg: middle_kg,
            heavy_oil_kg: heavy_kg,
            pitch_kg,
            own_fuel_kg,
            coal_kg: plan.coal_kg * coal_share,
            water_t,
            limit,
        };
        Ok(Ok((
            WorksRecord {
                input_kg: tar_kg,
                outputs_kg,
                tar_distillery: Some(record),
                ..WorksRecord::empty(day)
            },
            charge_value(plan.freight)?,
        )))
    }

    /// River water for a works' day: the parcel and its litres.
    pub(super) fn draw_river(&mut self, node: u32, water_kg: f64) -> Result<Option<(Stock, u64)>> {
        if water_kg <= 0.0 {
            return Ok(None);
        }
        let liters = water_kg.ceil().max(1.0) as u64;
        let parcel = self.environment.extract_water(node, liters)?;
        self.works_account.inputs.add_stock(&parcel)?;
        Ok(Some((parcel, liters)))
    }

    /// The parcel less the water a works kept goes back to the river;
    /// returns the water drawn, t.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn return_river(
        &mut self,
        works: &Works,
        node: u32,
        parcel: Option<(Stock, u64)>,
        kept_kg: f64,
        port: &str,
        day: u64,
        emissions: &mut Vec<chemifacta_environment::Emission>,
    ) -> Result<f64> {
        let Some((mut back, liters)) = parcel else {
            return Ok(0.0);
        };
        let kept_ug = ((kept_kg.max(0.0) * 1e9).round() as u128).min(back.water_mass().0);
        super::super::subtract(&mut back, &water_stock(kept_ug as f64 / 1e9)?)?;
        self.emit_water(works, node, port, back, day, emissions)?;
        Ok(liters as f64 / 1000.0)
    }

    /// The draws of a day of `grams` of alizarin, or what falls short.
    fn alizarin_day(
        &self,
        shift: &AlizarinShift,
        grams: u64,
        road: &mut Haul,
        region: &Region,
        node: u32,
        available: u64,
    ) -> Result<std::result::Result<AlizarinPlan, DyestuffLimit>> {
        let settings = DyestuffWorksSettings::bundled()?;
        let recipe = &dye::settings().map_err(error)?.alizarin_works;
        let to = shift.position;
        let alizarin_kg = grams as f64 / 1000.0;
        let anthracene_mol = alizarin_kg / molar_kg("C14H8O4")? / shift.unit.alizarin_mol;
        let need = shift.unit.times(anthracene_mol);
        let cake_kg = anthracene_mol / shift.anthracene_per_kg;
        let crude = self.plan_item(road, region, CRUDE_ANTHRACENE, cake_kg, to)?;
        if short_of(crude.kg, cake_kg) {
            return Ok(Err(DyestuffLimit::CrudeAnthracene));
        }
        let mut freight = crude.freight;
        let h2so4_kg =
            (need.oxidation_h2so4_mol + need.precipitation_h2so4_mol) * molar_kg("H2SO4")?;
        let acid = self.plan_acid_draw(h2so4_kg, road, region, to)?;
        if acid.h2so4_kg < h2so4_kg * (1.0 - 1e-9) {
            return Ok(Err(DyestuffLimit::Acid));
        }
        freight += acid.freight;

        // The warehouse's caustic soda, the rest causticized in the works at
        // the soap works' pot proportions, by the pure Na2CO3 and the
        // quicklime's free lime.
        let naoh_kg = need.naoh_mol * molar_kg("NaOH")?;
        let caustic = self.caustic_for(naoh_kg, road, region, to)?;
        freight += caustic.parts.iter().map(|(_, p)| p.freight).sum::<f64>();
        let rest = naoh_kg - caustic.naoh_kg;
        let mut causticizing = None;
        let mut causticizing_na2co3_kg = 0.0;
        let mut causticizing_lime_kg = 0.0;
        let mut causticize_water_kg = 0.0;
        if rest > naoh_kg * 1e-9 {
            let unit = causticize_unit()?;
            causticizing_na2co3_kg = rest * unit.soda_kg;
            let lime_share = self.quicklime_free_lime_share()?;
            if lime_share <= 0.0 {
                return Ok(Err(DyestuffLimit::Quicklime));
            }
            causticizing_lime_kg = rest * unit.lime_kg / lime_share;
            let lime = self.plan_item(road, region, QUICKLIME, causticizing_lime_kg, to)?;
            if short_of(lime.kg, causticizing_lime_kg) {
                return Ok(Err(DyestuffLimit::Quicklime));
            }
            freight += lime.freight;
            causticize_water_kg = rest * unit.water_kg;
            causticizing = Some(Causticizing {
                water_kg: causticize_water_kg,
                lime,
            });
        }
        // The neutralising and the causticizing soda ash in one draw, by
        // their Na2CO3.
        let na2co3_kg = need.soda_mol * molar_kg("Na2CO3")?;
        let total_na2co3_kg = na2co3_kg + causticizing_na2co3_kg;
        let (soda, held_na2co3_kg) =
            self.soda_draw_by_na2co3(total_na2co3_kg, soap::soap_soda_lot, road, region, to)?;
        if short_of(held_na2co3_kg, total_na2co3_kg) {
            return Ok(Err(DyestuffLimit::SodaAsh));
        }
        let neutralizing_share = na2co3_kg / total_na2co3_kg;
        freight += soda.freight(1.0);
        let causticize_j = if causticizing.is_some() {
            causticize_heat_j(
                soda.kg * (1.0 - neutralizing_share),
                causticizing_lime_kg,
                causticize_water_kg,
            )?
        } else {
            0.0
        };
        // The limestone by its CaCO3.
        let chalk_kg = need.chalk_mol * molar_kg(CHALK_FORMULA)?;
        let probe = self.draw(LIMESTONE_MATERIAL, chalk_kg, road, region, to)?;
        let share = match &probe.lot {
            Some(lot) => formula_share(lot, CHALK_FORMULA)?,
            None => 0.0,
        };
        if share <= 0.5 {
            return Ok(Err(DyestuffLimit::Limestone));
        }
        let limestone = self.draw(LIMESTONE_MATERIAL, chalk_kg / share, road, region, to)?;
        if short_of(limestone.kg, chalk_kg / share) {
            return Ok(Err(DyestuffLimit::Limestone));
        }
        freight += limestone.freight(1.0);

        // The merchants' chemicals from the city.
        let dichromate_kg = need.dichromate_mol * molar_kg("K2Cr2O7")?;
        let chlorate_kg = need.chlorate_mol * molar_kg("KClO3")?;
        let oleum_kg =
            need.oleum_so3_mol * molar_kg("SO3")? + need.oleum_h2so4_mol * molar_kg("H2SO4")?;
        let city = road.city;
        let Some(rate) = road.per_kg(region, city, to)? else {
            return Ok(Err(DyestuffLimit::ReagentRoad));
        };
        freight += (dichromate_kg + chlorate_kg + oleum_kg) * rate;
        let prices = &settings.merchant;
        let silver = [
            charge_value(dichromate_kg * prices.potassium_dichromate_silver_per_kg)?,
            charge_value(oleum_kg * prices.fuming_sulfuric_acid_silver_per_kg)?,
            charge_value(chlorate_kg * prices.potassium_chlorate_silver_per_kg)?,
        ];

        // The vats' heat: the cake's residue first, then coal.
        let process_j = recipe.process_heat_j_per_alizarin_kg * alizarin_kg + causticize_j;
        let residue_j = shift.rest_j_per_kg * crude.kg;
        let left_j = (process_j / recipe.furnace_efficiency - residue_j).max(0.0);
        let mut coal_kg = 0.0;
        if left_j > HEAT_TRACE_J {
            let Some((combustion, reach)) = self.fuel_supply(KilnFuel::Coal, road, region, to)?
            else {
                return Ok(Err(DyestuffLimit::Fuel));
            };
            coal_kg = left_j / combustion;
            if coal_kg > reach + 1e-6 {
                return Ok(Err(DyestuffLimit::Fuel));
            }
            freight += self
                .fuel_take(KilnFuel::Coal, coal_kg, road, region, to)?
                .freight();
        }
        let water_kg = need.water_kg + causticize_water_kg;
        if water_kg + 1.0 > self.river_kg(node) {
            return Ok(Err(DyestuffLimit::Water));
        }
        let reagents: u64 = silver.iter().sum();
        if reagents > available {
            return Ok(Err(DyestuffLimit::ReagentFunds));
        }
        if reagents + charge_value(freight)? > available {
            return Ok(Err(DyestuffLimit::Funds));
        }
        Ok(Ok(AlizarinPlan {
            grams,
            need,
            crude,
            acid,
            caustic,
            causticize: causticizing,
            soda,
            neutralizing_share,
            limestone,
            coal_kg,
            water_kg,
            dichromate_kg,
            oleum_kg,
            chlorate_kg,
            silver,
            freight,
        }))
    }

    /// One day of an alizarin works (see the module notes).
    pub(super) fn step_alizarin_works(
        &mut self,
        works: &Works,
        day: u64,
        emissions: &mut Vec<chemifacta_environment::Emission>,
        at: Today<'_>,
    ) -> Result<std::result::Result<(WorksRecord, u64), WorksReason>> {
        let e = elements()?;
        let position = works.position;
        let node = self.water_node_at_works(position)?;
        let Some(held) = self.works_store.get(CRUDE_ANTHRACENE) else {
            return Ok(Err(WorksReason::NoCrudeAnthracene));
        };
        let held_kg = lot_kg(held)?;
        let (anthracene_mol, _) = dye::crude_parts(held, e).map_err(error)?;
        let (_, rest_lot) = take_formula(held.clone(), "C14H10");
        let rest_j = if lot_kg(&rest_lot)? > 0.0 {
            lot_kg(&rest_lot)? * fuel_j_per_kg(&rest_lot)?
        } else {
            0.0
        };
        if !(held_kg > 0.0 && anthracene_mol > 0.0) {
            return Ok(Err(WorksReason::NoCrudeAnthracene));
        }
        let shift = AlizarinShift {
            unit: dye::requirements(e).map_err(error)?,
            position,
            anthracene_per_kg: anthracene_mol / held_kg,
            rest_j_per_kg: rest_j / held_kg,
            full_grams: works.grams_per_day,
        };
        let (plan, limit) = match largest_day(shift.full_grams, |grams| {
            self.alizarin_day(&shift, grams, at.road, at.region, node, at.available)
        })? {
            Ok(found) => found,
            Err(short) => return Ok(Err(short.reason())),
        };

        // The cake, and what its purification leaves.
        let cake = self
            .store_take_parts(CRUDE_ANTHRACENE, &plan.crude.parts)?
            .ok_or_else(|| error("alizarin works crude anthracene"))?;
        let cake_kg = lot_kg(&cake)?;
        let (anthracene_mol, cake_rest) = dye::crude_parts(&cake, e).map_err(error)?;

        // The lead chambers' acid.
        let stock = self.take_acid_draw(&plan.acid)?;
        let acid = acid_lot_from_stock(&stock)?;
        self.works_account.inputs.add_lot(&acid)?;
        let acid_kg = lot_kg(&acid)?;
        let (acid_h2so4_kg, acid_water_kg, acid_rest) = split_acid(&acid)?;
        let acid_mol = acid_h2so4_kg / molar_kg("H2SO4")?;

        // The merchants' chemicals.
        let dichromate = bought(&[(
            "substance.potassium_dichromate",
            "K2Cr2O7",
            "s",
            plan.dichromate_kg,
        )])?;
        let chlorate = bought(&[(
            "substance.potassium_chlorate",
            "KClO3",
            "s",
            plan.chlorate_kg,
        )])?;
        let so3_kg = plan.need.oleum_so3_mol * molar_kg("SO3")?;
        let oleum = bought(&[
            ("species.legacy_064", "SO3", "l", so3_kg),
            ("species.legacy_047", "H2SO4", "l", plan.oleum_kg - so3_kg),
        ])?;
        for lot in [&dichromate, &chlorate, &oleum] {
            self.works_account.inputs.add_lot(lot)?;
        }
        let formula_mol = |lot: &Lot, formula: &str| take_formula(lot.clone(), formula).0;

        // Water of the works.
        let parcel = self.draw_river(node, plan.water_kg)?;

        // The caustic soda: the warehouse's, then the works' own.
        let mut caustic_lots = Vec::new();
        let mut caustic_kg = 0.0;
        for (item, item_plan) in &plan.caustic.parts {
            let lot = self
                .store_take_parts(item, &item_plan.parts)?
                .ok_or_else(|| error("alizarin works caustic soda"))?;
            caustic_kg += lot_kg(&lot)?;
            caustic_lots.push(lot);
        }
        let mut liquor_extra = Stock::default();
        let mut naoh_mol = 0.0;
        if !caustic_lots.is_empty() {
            let b = soap::bought_caustic(&caustic_lots)?;
            naoh_mol += b.naoh_kg / molar_kg("NaOH")?;
            let spent = kg_stock([
                (Chemical::new("NaCl", Phase::Aqueous)?, b.salt_kg),
                (Chemical::new("H2O", Phase::Liquid)?, b.water_kg),
            ])?;
            merge(&mut liquor_extra, &spent)?;
            merge(&mut liquor_extra, &b.chlorate)?;
        }
        let soda = soap::or_nothing(
            self.take_soap_soda(&plan.soda, 1.0)?,
            plan.soda.kg,
            MATERIAL_SODA_ASH,
            "alizarin works soda ash",
        )?;
        self.works_account.inputs.add_lot(&soda)?;
        let soda_total_kg = lot_kg(&soda)?;
        let neutralizing = soda.scaled(plan.neutralizing_share);
        let causticizing_part = soda.scaled(1.0 - plan.neutralizing_share);
        let (mut quicklime_kg, mut causticizing_mud_kg) = (0.0, 0.0);
        let mut causticizing_soda_kg = 0.0;
        let mut causticize_water_kg = 0.0;
        if let Some(c) = &plan.causticize {
            let lime = soap::or_nothing(
                self.store_take_parts(QUICKLIME, &c.lime.parts)?,
                c.lime.kg,
                MATERIAL_MIX,
                "alizarin works quicklime",
            )?;
            quicklime_kg = lot_kg(&lime)?;
            causticizing_soda_kg = lot_kg(&causticizing_part)?;
            causticize_water_kg = c.water_kg;
            let (mut lye, mud) = causticize_in_works(causticizing_part, lime, c.water_kg)?;
            let hydroxide = lye.ion(Ion::Hydroxide).min(lye.ion(Ion::Sodium));
            *lye.ion_mut(Ion::Hydroxide) -= hydroxide;
            *lye.ion_mut(Ion::Sodium) -= hydroxide;
            naoh_mol += hydroxide;
            merge(
                &mut liquor_extra,
                &soap::effluent_stock(&lye, &Stock::default(), e)?,
            )?;
            if let Some(mud) = mud {
                causticizing_mud_kg = lot_kg(&mud)?;
                self.release_lot(
                    works.id,
                    "causticizing-mud",
                    ReleaseTo::Land,
                    position,
                    mud,
                    day,
                )?;
            }
        } else {
            // Without causticizing the whole draw neutralises.
            ensure(
                plan.neutralizing_share >= 1.0 - 1e-12,
                "alizarin works soda ash split",
            )?;
        }
        let (soda_mol, soda_rest) = take_formula(neutralizing, "Na2CO3");
        let neutralizing_kg = soda_total_kg - causticizing_soda_kg;
        let limestone = self
            .take_draw(&plan.limestone, 1.0)?
            .ok_or_else(|| error("alizarin works limestone"))?;
        self.works_account.inputs.add_lot(&limestone)?;
        let limestone_kg = lot_kg(&limestone)?;
        let (chalk_mol, limestone_rest) = take_formula(limestone, CHALK_FORMULA);

        let oxidation_mol = plan.need.oxidation_h2so4_mol.min(acid_mol);
        let result = dye::run_chain(
            &ChainFeed {
                anthracene_mol,
                dichromate_mol: formula_mol(&dichromate, "K2Cr2O7"),
                oxidation_h2so4_mol: oxidation_mol,
                oleum_so3_mol: formula_mol(&oleum, "SO3"),
                oleum_h2so4_mol: formula_mol(&oleum, "H2SO4"),
                chalk_mol,
                soda_mol,
                naoh_mol,
                chlorate_mol: formula_mol(&chlorate, "KClO3"),
                precipitation_h2so4_mol: acid_mol - oxidation_mol,
                water_kg: plan.water_kg - causticize_water_kg,
            },
            e,
        )
        .map_err(error)?;

        // The paste to the warehouse.
        let paste = result.paste("alizarin-works").map_err(error)?;
        let paste_kg = lot_kg(&paste)?;
        let alizarin_kg = result.alizarin_mol * molar_kg("C14H8O4")?;
        self.store_add_at(ALIZARIN_PASTE, paste, Some(position))?;

        // The residue under the vats, then coal.
        let mut residue = cake_rest;
        for (symbol, n) in &result.residue {
            *residue.entry(symbol.clone()).or_default() += n;
        }
        let residue_burned_kg = dye::element_matrix("material.dyestuff_fuel", &residue, e)
            .map_err(error)?
            .map_or(Ok(0.0), |m| {
                lot_kg(&Lot::new("material.dyestuff_fuel", "works", vec![m]))
            })?;
        self.burn_oil(works, "alizarin-flue", &residue, day, emissions)?;
        let mut coal_share = 1.0;
        if plan.coal_kg > 0.0 {
            let draw =
                self.fuel_take(KilnFuel::Coal, plan.coal_kg, at.road, at.region, position)?;
            let coal = self
                .take_fuel(&draw)?
                .ok_or_else(|| error("alizarin works coal"))?;
            coal_share = lot_kg(&coal)? / plan.coal_kg;
            self.burn_fuel(works, KilnFuel::Coal, &coal, day, emissions)?;
        }
        // Gases to the air.
        let gas = pool_stock(&result.gas)?;
        if mass(&gas)? > 0 {
            self.works_account.emitted.add_stock(&gas)?;
            merge(&mut self.works_emitted, &gas)?;
            emissions.push(self.emission_at(works.id, position, "alizarin-gas", gas, day)?);
        }
        // The gypsum mud with what the solids carried.
        let mut mud = dye::pool_lot(&result.mud, "material.gypsum_mud", "alizarin-works");
        mud.components.extend(
            dye::pool_lot(&result.unused, "material.gypsum_mud", "alizarin-works").components,
        );
        mud.components.extend(limestone_rest.components);
        mud.components.extend(soda_rest.components);
        mud.components.extend(acid_rest);
        let mud_kg = lot_kg(&mud)?;
        self.release_lot(
            works.id,
            "alizarin-mud",
            ReleaseTo::Land,
            position,
            mud,
            day,
        )?;
        // The liquors to the river, the chromium's own first.
        let chrome = pool_stock(&result.chrome_liquor)?;
        let chrome_liquor_kg = mass(&chrome)? as f64 / 1e9;
        let chromium_mol: f64 = result
            .chrome_liquor
            .iter()
            .map(|(s, mol)| match s.formula {
                "Cr2(SO4)3" | "K2Cr2O7" => 2.0 * mol,
                _ => 0.0,
            })
            .sum();
        let chromium_kg = chromium_mol * molar_kg("Cr")?;
        self.emit_water(
            works,
            node,
            "alizarin-chrome-liquor",
            chrome,
            day,
            emissions,
        )?;
        let mut liquor = pool_stock(&result.liquor)?;
        merge(&mut liquor, &liquor_extra)?;
        merge(&mut liquor, &water_stock(acid_water_kg)?)?;
        let liquor_kg = mass(&liquor)? as f64 / 1e9;
        self.emit_water(works, node, "alizarin-liquor", liquor, day, emissions)?;
        // The river's water the works did not put into the liquors.
        let water_t = self.return_river(
            works,
            node,
            parcel,
            plan.water_kg,
            "alizarin-water-return",
            day,
            emissions,
        )?;

        let mut outputs_kg = BTreeMap::new();
        outputs_kg.insert(ALIZARIN_PASTE.to_owned(), paste_kg);
        let record = AlizarinRecord {
            crude_anthracene_kg: cake_kg,
            dichromate_kg: plan.dichromate_kg,
            acid_kg,
            acid_h2so4_kg,
            oleum_kg: plan.oleum_kg,
            naoh_kg: naoh_mol * molar_kg("NaOH")?,
            caustic_kg,
            causticizing_soda_ash_kg: causticizing_soda_kg,
            quicklime_kg,
            causticizing_mud_kg,
            neutralizing_soda_ash_kg: neutralizing_kg,
            limestone_kg,
            chlorate_kg: plan.chlorate_kg,
            alizarin_kg,
            paste_kg,
            chrome_liquor_kg,
            chromium_kg,
            liquor_kg,
            mud_kg,
            residue_burned_kg,
            coal_kg: plan.coal_kg * coal_share,
            water_t,
            dichromate_silver: plan.silver[0],
            oleum_silver: plan.silver[1],
            chlorate_silver: plan.silver[2],
            limit,
        };
        Ok(Ok((
            WorksRecord {
                input_kg: cake_kg,
                outputs_kg,
                alizarin: Some(record),
                ..WorksRecord::empty(day)
            },
            charge_value(plan.freight)?,
        )))
    }

    // ------------------------------------------------------- the player's

    /// 「見積もる」 for a tar distillery or an alizarin works.
    pub fn quote_dyestuff_works(
        &self,
        economy: &crate::Economy,
        kind: WorksKind,
        position: Position,
        grams_per_day: u64,
    ) -> Result<WorksQuote> {
        checked_dyestuff(kind, grams_per_day)?;
        self.check_land(position)?;
        let size = DyestuffWorksSettings::bundled()?
            .size(kind)
            .ok_or_else(|| refusal(WorksRefusal::InvalidRate))?;
        let mut quote = self.electric_quote(
            economy,
            kind,
            position,
            size.construction_silver(grams_per_day)?,
            size.crew(grams_per_day),
        )?;
        quote.grams_per_day = grams_per_day;
        Ok(quote)
    }

    /// 「建設する」 for a tar distillery or an alizarin works.
    pub fn build_dyestuff_works_in(
        &mut self,
        region: &Region,
        kind: WorksKind,
        position: Position,
        grams_per_day: u64,
        economy: &mut crate::Economy,
        ledger_region: crate::LedgerRegion,
    ) -> Result<u64> {
        let quote = self.quote_dyestuff_works(economy, kind, position, grams_per_day)?;
        self.insert_quoted_works(region, economy, ledger_region, false, quote)
    }

    /// The pure alizarin of the warehouse's paste, kg.
    pub fn alizarin_paste_dye_kg(&self) -> Result<f64> {
        let Some(lot) = self.works_store().get(ALIZARIN_PASTE) else {
            return Ok(0.0);
        };
        Ok(take_formula(lot.clone(), "C14H8O4").0 * molar_kg("C14H8O4")?)
    }

    /// ORG1f 「実験台へ送る」: `grams` of the warehouse's paste leave the
    /// works for the dyeing bench: the alizarin and water, mol.
    pub fn issue_alizarin_paste(&mut self, grams: u64) -> Result<(f64, f64)> {
        let kg = grams as f64 / 1000.0;
        let held = self.works_item_kg(ALIZARIN_PASTE)?;
        if grams == 0 || kg > held * (1.0 + 1e-12) {
            return Err(refusal(WorksRefusal::NoAlizarinPaste));
        }
        let lot = self
            .store_take_even(ALIZARIN_PASTE, kg)?
            .ok_or_else(|| refusal(WorksRefusal::NoAlizarinPaste))?;
        let (alizarin, rest) = take_formula(lot.clone(), "C14H8O4");
        let (water, rest) = take_formula(rest, "H2O");
        ensure(rest.components.is_empty(), "alizarin paste composition")?;
        self.works_account.issued.add_lot(&lot)?;
        Ok((alizarin, water))
    }
}

fn add_elements(into: &mut BTreeMap<String, f64>, lot: &Lot) -> Result<()> {
    for (symbol, n) in lot.element_mol(elements()?).map_err(error)? {
        *into.entry(symbol).or_default() += n;
    }
    Ok(())
}

/// A day's plan, or the reason it cannot be done at all.
trait DayPlanned {
    fn grams(&self) -> u64;
}
impl DayPlanned for TarPlan {
    fn grams(&self) -> u64 {
        self.grams
    }
}
impl DayPlanned for AlizarinPlan {
    fn grams(&self) -> u64 {
        self.grams
    }
}

/// The largest day up to `full` that `day` allows, with what kept it short.
#[allow(clippy::type_complexity)]
fn largest_day<P: DayPlanned>(
    full: u64,
    mut day: impl FnMut(u64) -> Result<std::result::Result<P, DyestuffLimit>>,
) -> Result<std::result::Result<(P, Option<DyestuffLimit>), DyestuffLimit>> {
    let mut short = match day(full)? {
        Ok(plan) => return Ok(Ok((plan, None))),
        Err(short) => short,
    };
    let (mut low, mut high) = (0, full);
    let mut best: Option<P> = None;
    // Down to a millionth of the size (at least a gram).
    while high - low > (full / 1_000_000).max(1) {
        let mid = low + (high - low) / 2;
        match day(mid)? {
            Ok(plan) => {
                low = plan.grams();
                best = Some(plan);
            }
            Err(s) => {
                high = mid;
                short = s;
            }
        }
    }
    Ok(match best {
        Some(plan) => Ok((plan, Some(short))),
        None => Err(short),
    })
}
