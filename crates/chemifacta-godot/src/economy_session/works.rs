//! MET1d-1: logging camps, charcoal kilns and coke ovens for the screens
//! (docs/design/met1d-iron-industry.md 「画面（MET1d-1）」). Every function
//! returns numbers and codes only; the screen builds the sentences from its
//! catalog. Refusals are `{"ok": false, "error": {"kind": "works", "code":
//! …}}` with the codes of `WorksRefusal::code` plus `funds` (with
//! `required` silver) and `factory_site` (a region other than 1 without a
//! factory site).
use super::*;
use crate::economy_session::mines::MineRefusal;
use crate::planet_view::Refusal;
use chemifacta_economy::{
    FertilizerFeedstock,
    regional::{
        OperationSettings, RegionalError, RegionalIndustry,
        works::{
            self, AmmoniumSulfateInput, FurnaceFuel, FurnaceInput, GlassInput, KilnForm, KilnFuel,
            SoapInput, SuperphosphateInput, Works, WorksKind, WorksQuote, WorksRefusal,
            WorksSettings,
        },
    },
};
use chemifacta_planet::{PlanetError, RegionNumber};
use chemifacta_world::{Mineral, Position, Region};

pub(super) fn works_refusal(error: PlanetError) -> MineRefusal {
    use chemifacta_economy::EconomyError;
    match error {
        PlanetError::Regional(RegionalError::Works(r)) => {
            MineRefusal::Code(json!({"code": r.code()}))
        }
        PlanetError::Regional(RegionalError::Economy(EconomyError::InsufficientFunds {
            required,
            ..
        }))
        | PlanetError::InsufficientFunds { required, .. } => {
            MineRefusal::Code(json!({"code": "funds", "required": required}))
        }
        PlanetError::Stage { .. } => MineRefusal::Code(json!({"code": "factory_site"})),
        other => MineRefusal::Other(crate::planet_view::refusal(other)),
    }
}
pub(super) fn works_response(result: Result<Value, MineRefusal>) -> VarDictionary {
    match result {
        Ok(v) => dictionary(v),
        Err(MineRefusal::Code(mut code)) => {
            code["kind"] = json!("works");
            dictionary(json!({"ok": false, "error": code}))
        }
        Err(MineRefusal::Other(refusal)) => planet_response(Err(refusal)),
    }
}
pub(super) fn region_arg(region: i64) -> Result<RegionNumber, String> {
    region_number(region)
}
pub(super) fn id_arg(id: i64) -> Result<u64, String> {
    u64::try_from(id).map_err(err)
}
fn kind_arg(kind: &GString) -> Result<WorksKind, MineRefusal> {
    WorksKind::from_code(&kind.to_string())
        .ok_or_else(|| MineRefusal::Other(Refusal::from(err("works kind"))))
}
/// Tonnes a day from the screen to grams a day (whole grams).
fn raw_source_arg(
    code: &GString,
) -> Result<chemifacta_economy::regional::raw::RawSource, MineRefusal> {
    chemifacta_economy::regional::raw::RawSource::from_code(&code.to_string())
        .ok_or_else(|| MineRefusal::Code(json!({"code": "no_raw_goods"})))
}
/// ECON5: a merchant's offer for raw goods.
fn raw_quote_view(n: RegionNumber, q: &chemifacta_planet::RawSaleQuote) -> Value {
    json!({"ok": true, "region": n, "code": q.code, "element": q.element,
        "lot_kg": q.lot_kg, "left_kg": q.left_kg, "counted_kg": q.counted_kg,
        "amount": q.amount, "freight": q.freight, "coefficient": q.coefficient,
        "room_kg": q.room_kg, "cap_kg": q.cap_kg})
}
fn grams_arg(tonnes_per_day: f64) -> Result<u64, MineRefusal> {
    if !tonnes_per_day.is_finite() || tonnes_per_day <= 0.0 || tonnes_per_day > 1e9 {
        return Err(MineRefusal::Code(json!({"code": "invalid_rate"})));
    }
    Ok((tonnes_per_day * 1e6).round() as u64)
}
pub(super) fn position_arg(x_m: i64, z_m: i64) -> Result<Position, String> {
    Ok(Position {
        x_m: u32::try_from(x_m).map_err(err)?,
        z_m: u32::try_from(z_m).map_err(err)?,
    })
}
fn temperature_arg(temperature_c: i64) -> Option<u32> {
    u32::try_from(temperature_c).ok()
}
/// MET1d-2: the furnace form from the screen (`fuel` code, limestone in
/// tonnes per tonne of ore, the stove, its blast temperature or -1).
fn furnace_arg(
    fuel: &GString,
    limestone_t_per_t: f64,
    stove: bool,
    blast_c: i64,
) -> Result<FurnaceInput, MineRefusal> {
    let fuel = FurnaceFuel::from_code(&fuel.to_string())
        .ok_or_else(|| MineRefusal::Other(Refusal::from(err("furnace fuel"))))?;
    if !limestone_t_per_t.is_finite() || !(0.0..=1000.0).contains(&limestone_t_per_t) {
        return Err(MineRefusal::Code(json!({"code": "invalid_limestone"})));
    }
    Ok(FurnaceInput {
        fuel,
        limestone_kg_per_t: (limestone_t_per_t * 1000.0).round() as u32,
        stove,
        blast_c: if stove {
            temperature_arg(blast_c)
        } else {
            None
        },
    })
}
/// The refusal of a fuel code the screen does not offer.
pub(super) const KILN_FUEL_ERROR: &str = "invalid_kiln";
/// CER1d: a kiln fuel code from the screen (`coal`, `charcoal`, `wood`).
pub(super) fn kiln_fuel_arg(fuel: &GString) -> Result<KilnFuel, MineRefusal> {
    kiln_fuel_code(&fuel.to_string())
}
/// HP1d: an ammonium sulfate works' 「原料」 (`liquor`, `liquid_ammonia`).
fn ammonia_feed_arg(feed: &GString) -> Result<works::AmmoniaFeed, MineRefusal> {
    works::AmmoniaFeed::from_code(&feed.to_string()).ok_or_else(|| {
        MineRefusal::Code(json!({"code": WorksRefusal::InvalidAmmoniumSulfate.code()}))
    })
}
fn kiln_fuel_code(fuel: &str) -> Result<KilnFuel, MineRefusal> {
    KilnFuel::from_code(fuel).ok_or_else(|| MineRefusal::Other(Refusal::from(err("kiln fuel"))))
}
/// CER1d: the glassworks' batch from the screen (each part in tonnes per
/// tonne of batch) and fuel.
fn glass_arg(
    sand: f64,
    soda_ash: f64,
    limestone: f64,
    cullet: f64,
    fuel: &GString,
) -> Result<GlassInput, MineRefusal> {
    glass_input(sand, soda_ash, limestone, cullet, &fuel.to_string())
}
fn glass_input(
    sand: f64,
    soda_ash: f64,
    limestone: f64,
    cullet: f64,
    fuel: &str,
) -> Result<GlassInput, MineRefusal> {
    let part = |t: f64| -> Result<u32, MineRefusal> {
        if !t.is_finite() || !(0.0..=1000.0).contains(&t) {
            return Err(MineRefusal::Code(json!({"code": "invalid_batch"})));
        }
        Ok((t * 1000.0).round() as u32)
    };
    Ok(GlassInput {
        sand_kg_per_t: part(sand)?,
        soda_ash_kg_per_t: part(soda_ash)?,
        limestone_kg_per_t: part(limestone)?,
        cullet_kg_per_t: part(cullet)?,
        fuel: kiln_fuel_code(fuel)?,
    })
}
/// GEO1d-5: the porcelain kiln's body (each part in tonnes per tonne of body),
/// firing (C, hours) and fuel from the screen.
fn porcelain_arg(
    kaolin: f64,
    sand: f64,
    feldspar_ore: f64,
    kiln_c: f64,
    hold_hours: f64,
    fuel: &str,
) -> Result<works::PorcelainInput, MineRefusal> {
    let invalid = || MineRefusal::Code(json!({"code": "invalid_batch"}));
    let part = |t: f64| -> Result<u32, MineRefusal> {
        if !t.is_finite() || !(0.0..=1000.0).contains(&t) {
            return Err(invalid());
        }
        Ok((t * 1000.0).round() as u32)
    };
    let whole = |x: f64| -> Result<u32, MineRefusal> {
        if !x.is_finite() || !(0.0..=10_000.0).contains(&x) {
            return Err(invalid());
        }
        Ok(x.round() as u32)
    };
    Ok(works::PorcelainInput {
        kaolin_kg_per_t: part(kaolin)?,
        sand_kg_per_t: part(sand)?,
        feldspar_ore_kg_per_t: part(feldspar_ore)?,
        kiln_c: whole(kiln_c)?,
        hold_hours: whole(hold_hours)?,
        fuel: kiln_fuel_code(fuel)?,
    })
}
fn porcelain_view(p: &works::PorcelainInput) -> Value {
    json!({
        "kaolin_t_per_t": f64::from(p.kaolin_kg_per_t) / 1000.0,
        "sand_t_per_t": f64::from(p.sand_kg_per_t) / 1000.0,
        "feldspar_ore_t_per_t": f64::from(p.feldspar_ore_kg_per_t) / 1000.0,
        "kiln_c": p.kiln_c,
        "hold_hours": p.hold_hours,
        "fuel": p.fuel.code(),
    })
}
fn glass_view(g: &GlassInput) -> Value {
    json!({
        "sand_t_per_t": f64::from(g.sand_kg_per_t) / 1000.0,
        "soda_ash_t_per_t": f64::from(g.soda_ash_kg_per_t) / 1000.0,
        "limestone_t_per_t": f64::from(g.limestone_kg_per_t) / 1000.0,
        "cullet_t_per_t": f64::from(g.cullet_kg_per_t) / 1000.0,
        "fuel": g.fuel.code(),
    })
}
fn soap_arg(
    batch_fat_t: f64,
    tallow_percent: i64,
    fuel: &GString,
) -> Result<SoapInput, MineRefusal> {
    let invalid = || MineRefusal::Code(json!({"code": WorksRefusal::InvalidSoap.code()}));
    if !batch_fat_t.is_finite() || batch_fat_t <= 0.0 || batch_fat_t >= 1e6 {
        return Err(invalid());
    }
    let batch_fat_grams = (batch_fat_t * 1_000_000.0).round() as u64;
    let tallow_percent = u32::try_from(tallow_percent).map_err(|_| invalid())?;
    let fuel = kiln_fuel_arg(fuel)?;
    Ok(SoapInput {
        batch_fat_grams,
        tallow_percent,
        fuel,
    })
}
/// FAT1e 「粗グリセリン %s kg/仕込み（純分 %s %%）」「中和に使う酸」「戻した
/// 食塩」「回収の燃料」, per batch.
fn glycerin_view(crude_kg: f64, purity: f64, acid_kg: f64, salt_kg: f64, fuel_kg: f64) -> Value {
    json!({
        "crude_kg": crude_kg,
        "purity_percent": purity * 100.0,
        "acid_kg": acid_kg,
        "salt_kg": salt_kg,
        "fuel_t": fuel_kg / 1000.0,
    })
}
fn soap_view(s: &SoapInput) -> Value {
    json!({
        "batch_fat_t": s.batch_fat_grams as f64 / 1_000_000.0,
        "tallow_percent": s.tallow_percent,
        "fuel": s.fuel.code(),
    })
}
fn feedstock_arg(code: &GString) -> Result<chemifacta_economy::Feedstock, MineRefusal> {
    match code.to_string().as_str() {
        "tallow" => Ok(chemifacta_economy::Feedstock::Tallow),
        "coconut_oil" => Ok(chemifacta_economy::Feedstock::CoconutOil),
        _ => Err(MineRefusal::Other(Refusal::from(err("feedstock")))),
    }
}
fn soap_market_json(planet: &chemifacta_planet::World, n: RegionNumber) -> Result<Value, String> {
    let analyzed = planet.city_water_analyzed(n).map_err(err)?;
    // PERF4: `analyzed_city_water_hardness_mg_l` without its second analysis check.
    let hardness = if analyzed {
        Some(planet.city_water_hardness_mg_l(n).map_err(err)?)
    } else {
        None
    };
    let view = planet.soap_market_view(n).map_err(err)?;
    let settings = chemifacta_economy::SoapMarketSettings::bundled().map_err(err)?;
    let (min_ratio, max_ratio) = settings
        .bands
        .iter()
        .fold((f64::INFINITY, 0.0_f64), |(lo, hi), b| {
            (lo.min(b.cost_low_ratio), hi.max(b.cost_high_ratio))
        });
    let min_ratio = if min_ratio.is_finite() {
        min_ratio
    } else {
        1.0
    };
    let Some(v) = view else {
        return Ok(json!({
            "started": false,
            "water_analyzed": analyzed,
            "current_hardness_mg_l": hardness,
            "tallow_price_per_kg": settings.tallow_price_per_kg,
            "coconut_oil_price_per_kg": settings.coconut_oil_price_per_kg,
            "coconut_oil_port": n == settings.coconut_oil_port_region,
            "incumbent_min_silver_per_kg": settings.reference_price_per_kg * min_ratio,
            "incumbent_max_silver_per_kg": settings.reference_price_per_kg * max_ratio,
        }));
    };
    Ok(json!({
        "started": true,
        "water_analyzed": analyzed,
        "current_hardness_mg_l": hardness,
        "opening_hardness_mg_l": if analyzed { Some(v.opening_hardness_mg_l) } else { None },
        "tallow_price_per_kg": v.tallow_price_per_kg,
        "coconut_oil_price_per_kg": v.coconut_oil_price_per_kg,
        "tallow_annual_cap_t": v.tallow_annual_cap_kg / 1000.0,
        "coconut_oil_annual_cap_t": v.coconut_oil_annual_cap_kg / 1000.0,
        "tallow_available_t": v.tallow_available_kg / 1000.0,
        "coconut_oil_available_t": v.coconut_oil_available_kg / 1000.0,
        "tallow_order_t_per_day": v.tallow_order_kg_per_day / 1000.0,
        "coconut_oil_order_t_per_day": v.coconut_oil_order_kg_per_day / 1000.0,
        "coconut_oil_port": v.coconut_oil_port,
        "incumbent_wet_kg_per_day": v.incumbent_wet_kg_per_day,
        "incumbent_utilization_previous_day": v.incumbent_utilization_previous_day,
        "reference_price_per_kg": v.reference_price_per_kg,
        "marginal_price_per_kg": v.marginal_price_per_kg,
        "incumbent_min_silver_per_kg": v.reference_price_per_kg * min_ratio,
        "incumbent_max_silver_per_kg": v.reference_price_per_kg * max_ratio,
    }))
}
/// CER1d: a ware code from the screen (`glass`, `lime`).
fn ware_arg(ware: &GString) -> Result<chemifacta_economy::Ware, MineRefusal> {
    match ware.to_string().as_str() {
        "glass" => Ok(chemifacta_economy::Ware::Glass),
        "lime" => Ok(chemifacta_economy::Ware::Lime),
        "bleaching_powder" => Ok(chemifacta_economy::Ware::BleachingPowder),
        "glycerin" => Ok(chemifacta_economy::Ware::Glycerin),
        // PET1d.
        "lamp_oil" => Ok(chemifacta_economy::Ware::LampOil),
        "paraffin_wax" => Ok(chemifacta_economy::Ware::ParaffinWax),
        "naphtha" => Ok(chemifacta_economy::Ware::Naphtha),
        // ORG1f: the alizarin paste, by its alizarin.
        "dye" => Ok(chemifacta_economy::Ware::Dye),
        // POLY1e.
        "rubber_goods" => Ok(chemifacta_economy::Ware::RubberGoods),
        "ebonite" => Ok(chemifacta_economy::Ware::Ebonite),
        // POLY1c-3.
        "phenolic_resin" => Ok(chemifacta_economy::Ware::PhenolicResin),
        "casein_plastic" => Ok(chemifacta_economy::Ware::CaseinPlastic),
        // FERM1-3.
        "ethanol" => Ok(chemifacta_economy::Ware::Ethanol),
        "acetic_acid" => Ok(chemifacta_economy::Ware::AceticAcid),
        "pressed_yeast" => Ok(chemifacta_economy::Ware::PressedYeast),
        // POLY1d-3.
        "rayon_fiber" => Ok(chemifacta_economy::Ware::RayonFiber),
        "cellophane" => Ok(chemifacta_economy::Ware::Cellophane),
        // ELEC3d.
        "refined_copper" => Ok(chemifacta_economy::Ware::RefinedCopper),
        "bluestone" => Ok(chemifacta_economy::Ware::Bluestone),
        // MET3a-2.
        "lead" => Ok(chemifacta_economy::Ware::Lead),
        // MET3b-2.
        "litharge" => Ok(chemifacta_economy::Ware::Litharge),
        // MET4.
        "zinc" => Ok(chemifacta_economy::Ware::Zinc),
        // MET5.
        "tin" => Ok(chemifacta_economy::Ware::Tin),
        "bronze" => Ok(chemifacta_economy::Ware::Bronze),
        "tinplate" => Ok(chemifacta_economy::Ware::Tinplate),
        "mercury" => Ok(chemifacta_economy::Ware::Mercury),
        "vermilion" => Ok(chemifacta_economy::Ware::Vermilion),
        "porcelain" => Ok(chemifacta_economy::Ware::Porcelain),
        // ADV1e.
        "accumulator" => Ok(chemifacta_economy::Ware::Accumulator),
        "photo_paper" => Ok(chemifacta_economy::Ware::PhotoPaper),
        "silicon_metal" => Ok(chemifacta_economy::Ware::SiliconMetal),
        "silicon_carbide" => Ok(chemifacta_economy::Ware::SiliconCarbide),
        "chlorosilane" => Ok(chemifacta_economy::Ware::Chlorosilane),
        "uranium_yellow" => Ok(chemifacta_economy::Ware::UraniumYellow),
        "thorium_nitrate" => Ok(chemifacta_economy::Ware::ThoriumNitrate),
        "rare_earth_oxalate" => Ok(chemifacta_economy::Ware::RareEarthOxalate),
        "radium_chloride" => Ok(chemifacta_economy::Ware::RadiumChloride),
        // ELEC4-3.
        "aluminium" => Ok(chemifacta_economy::Ware::Aluminium),
        // FERM2-4.
        "salicylic_acid" => Ok(chemifacta_economy::Ware::SalicylicAcid),
        "aspirin" => Ok(chemifacta_economy::Ware::Aspirin),
        "acetanilide" => Ok(chemifacta_economy::Ware::Acetanilide),
        "ether" => Ok(chemifacta_economy::Ware::Ether),
        "chloroform" => Ok(chemifacta_economy::Ware::Chloroform),
        "granulated_sugar" => Ok(chemifacta_economy::Ware::GranulatedSugar),
        // FERM3.
        "animal_glue" => Ok(chemifacta_economy::Ware::AnimalGlue),
        "edible_gelatin" => Ok(chemifacta_economy::Ware::EdibleGelatin),
        "starch" => Ok(chemifacta_economy::Ware::Starch),
        "preserved_food" => Ok(chemifacta_economy::Ware::PreservedFood),
        _ => Err(MineRefusal::Other(Refusal::from(err("ware")))),
    }
}
fn ware_view(
    economy: &chemifacta_economy::Economy,
    ware: chemifacta_economy::Ware,
    n: RegionNumber,
) -> Value {
    match economy.ware_view(ware, n) {
        Ok(Some(v)) => json!({
            "reference_price_per_kg": v.reference_price_per_kg,
            "marginal_price_per_kg": v.marginal_price_per_kg,
            "demand_kg_per_day": v.demand_kg_per_day,
            "supplied_today_kg": v.supplied_today_kg,
            "incumbent_supply_previous_day_kg": v.incumbent_supply_previous_day_kg,
            "incumbent_utilization_previous_day": v.incumbent_utilization_previous_day,
            "incumbent_capacity_kg_per_day": v.incumbent_capacity_kg_per_day,
            "consumed_kg": v.consumed_kg,
        }),
        _ => Value::Null,
    }
}
/// The region's mean air temperature, C (「送風の温度」 of a cold blast,
/// decision Q4: shown as the outside air, counted at 25 C).
fn ambient_c(region: &Region) -> f64 {
    f64::from(region.truth().climate().mean_temperature_millikelvin) / 1000.0 - 273.15
}
fn ammonium_sulfate_limits(settings: &WorksSettings) -> Value {
    let asw = &settings.ammonium_sulfate;
    // HP1d.1: the same sizes in liquid ammonia's own amount, kg a day.
    let liquid_kg = |grams| {
        works::grams_in_feed(grams, works::AmmoniaFeed::LiquidAmmonia)
            .ok()
            .map(|g| g as f64 / 1000.0)
    };
    json!({
        "min_t_per_day": asw.min_grams_per_day as f64 / 1e6,
        "max_t_per_day": asw.max_grams_per_day as f64 / 1e6,
        "default_t_per_day": asw.pilot_grams_per_day as f64 / 1e6,
        "min_kg": liquid_kg(asw.min_grams_per_day),
        "max_kg": liquid_kg(asw.max_grams_per_day),
    })
}
fn fertilizer_limits(settings: &WorksSettings) -> Value {
    ammonium_sulfate_limits(settings)
}
/// The furnace form's limits for the screen.
fn furnace_limits(settings: &WorksSettings) -> Value {
    json!({
        "min_blast_c": settings.furnace.min_hot_blast_c,
        "max_blast_c": settings.max_hot_blast_k().map(|k| (k - 273.15).round()).unwrap_or(0.0),
        "default_blast_c": settings.furnace.default_hot_blast_c,
        "max_limestone_t_per_t": f64::from(settings.furnace.max_limestone_kg_per_t) / 1000.0,
    })
}
fn pig_iron_view(economy: &chemifacta_economy::Economy, n: RegionNumber) -> Value {
    match economy.pig_iron_view(n) {
        Ok(Some(v)) => json!({
            "reference_price_per_kg": v.reference_price_per_kg,
            "marginal_price_per_kg": v.marginal_price_per_kg,
            "demand_kg_per_day": v.demand_kg_per_day,
            "supplied_today_kg": v.supplied_today_kg,
            "incumbent_supply_previous_day_kg": v.incumbent_supply_previous_day_kg,
            "incumbent_utilization_previous_day": v.incumbent_utilization_previous_day,
            "incumbent_capacity_kg_per_day": v.incumbent_capacity_kg_per_day,
            "consumed_kg": v.consumed_kg,
        }),
        _ => Value::Null,
    }
}
pub(super) fn quote_view(q: &WorksQuote, n: RegionNumber) -> Value {
    let mut v = json!({
        "region": n,
        "kind": q.kind.code(),
        "t_per_day": q.grams_per_day as f64 / 1e6,
        "temperature_c": q.temperature_c,
        "construction_silver": q.construction_silver,
        "crew": q.crew_count,
        "daily_silver": q.daily_silver(),
        "costs": {"wages": q.wages_per_day, "upkeep": q.upkeep_per_day},
        "stove_silver": q.stove_silver,
        "furnace": q.furnace.map(|f| json!({
            "fuel": f.fuel.code(),
            "limestone_t_per_t": f64::from(f.limestone_kg_per_t) / 1000.0,
            "stove": f.stove,
            "blast_c": f.blast_c,
        })),
        // CER1d: the glassworks' batch and fuel, or the lime kiln's fuel.
        "glass": match &q.kiln { Some(KilnForm::Glass(g)) => glass_view(g), _ => Value::Null },
        "lime_fuel": match &q.kiln { Some(KilnForm::Lime(f)) => json!(f.code()), _ => Value::Null },
        "porcelain": match &q.kiln { Some(KilnForm::Porcelain(p)) => porcelain_view(p), _ => Value::Null },
        "regenerative_silver": q.regenerative_silver,
        "superphosphate": q.superphosphate.map(|sp| json!({
            "feed": sp.feed.code(),
            "curing_days": sp.curing_days,
        })),
        "soap": q.soap.as_ref().map(soap_view),
    });
    super::electro_works::quote_extras(&mut v, q);
    super::ammonia_works::quote_extras(&mut v, q);
    super::nitric_works::quote_extras(&mut v, q);
    super::petroleum_works::quote_extras(&mut v, q);
    super::rubber_works::quote_extras(&mut v, q);
    super::resin_works::quote_extras(&mut v, q);
    super::ferm_works::quote_extras(&mut v, q);
    super::cellulose_works::quote_extras(&mut v, q);
    super::explosives::quote_extras(&mut v, q);
    v
}
/// MET3S: one printed slag range against the day's slag (percent).
fn slag_check_view(c: &chemifacta_economy::regional::works::LeadSlagCheck) -> Value {
    json!({"oxide": c.oxide, "percent": c.fraction * 100.0,
        "min_percent": c.min * 100.0, "max_percent": c.max * 100.0, "within": c.within})
}
fn record_view(w: &Works) -> Value {
    let Some(r) = &w.last else {
        return Value::Null;
    };
    let outputs: serde_json::Map<String, Value> = r
        .outputs_kg
        .iter()
        .map(|(item, kg)| (item.clone(), json!(kg / 1000.0)))
        .collect();
    let charcoal = r.outputs_kg.get(works::CHARCOAL).copied().unwrap_or(0.0);
    let mut v = json!({
        "day": r.day,
        "input_t": r.input_kg / 1000.0,
        "outputs_t": outputs,
        "gas_m3": r.gas_m3,
        "heating_gas_m3": r.heating_gas_m3,
        "coke_scrubber_nh3_kg": r.coke_scrubber_nh3_kg,
        // MET1d-3: 「1 日の費用」 of the last day (wages, freight).
        "wages_silver": r.wages_silver,
        "haul_silver": r.haul_silver,
        // 「炭の収率 %.1f%%」: charcoal over the wood taken (burned wood included).
        "yield_percent": if r.input_kg > 0.0 && w.kind == WorksKind::CharcoalKiln {
            json!(charcoal / r.input_kg * 100.0)
        } else {
            Value::Null
        },
        // MET1d-2: the furnace's day (no composition).
        "furnace": r.furnace.as_ref().map(|f| json!({
            "fuel_t": f.fuel_kg / 1000.0,
            "fuel_t_per_t_pig": if f.pig_iron_kg > 0.0 { json!(f.fuel_kg / f.pig_iron_kg) } else { Value::Null },
            "limestone_t": f.limestone_kg / 1000.0,
            "pig_iron_t": f.pig_iron_kg / 1000.0,
            "slag_made_t": f.slag_made_kg / 1000.0,
            "top_gas_m3": f.top_gas_m3,
            "stove_gas_m3": f.stove_gas_m3,
            "blast_c": f.blast_k - 273.15,
            "charge_share": f.charge_share,
            "slag_stiff": f.slag_stiff,
            // MET1d-2b: 「このスラグの組成は、判定に使う測定の範囲の外です。」
            "slag_out_of_range": f.slag_out_of_range,
            "heat_short": f.heat_short,
        })),
        // CER1d: a glassworks' or lime kiln's day (no composition): the fuel,
        // the product, the glass's colour code.
        "kiln": r.kiln.as_ref().map(|k| json!({
            "fuel": k.fuel.code(),
            "fuel_t": k.fuel_kg / 1000.0,
            "fuel_t_per_t": if k.product_kg > 0.0 { json!(k.fuel_kg / k.product_kg) } else { Value::Null },
            "product_t": k.product_kg / 1000.0,
            "charge_share": k.charge_share,
            // CER1d.1: 「窯の熱が足りず、生産が落ちています。」
            "heat_short": k.heat_short,
            "furnace": k.furnace.map(|f| f.code()),
            "color": k.grade.as_deref().and_then(|g| g.split('/').next()),
            // GEO1d-5: the porcelain's absorption grade, absorption (mass %) and the
            // silver paid to the merchants for the kaolin.
            "porcelain_grade": if k.absorption_percent.is_some() { json!(k.grade) } else { Value::Null },
            "absorption_percent": k.absorption_percent,
            "merchant_silver": k.merchant_silver,
        })),
        "superphosphate": r.superphosphate.as_ref().map(|sp| json!({
            "feed": sp.feed.code(),
            "curing_days": sp.curing_days,
            "feed_t": sp.feed_kg / 1000.0,
            "acid_t": sp.acid_kg / 1000.0,
            "h2so4_t": sp.h2so4_kg / 1000.0,
            "den_t": sp.den_kg / 1000.0,
            "den_batches": sp.den_batches,
            "released_t": sp.released_kg / 1000.0,
            "fluorine_gas_kg": sp.fluorine_gas_kg,
        })),
        "ammonium_sulfate": r.ammonium_sulfate.as_ref().map(|asw| json!({
            "fuel": asw.fuel.code(),
            "liquor_t": asw.liquor_kg / 1000.0,
            "acid_t": asw.acid_kg / 1000.0,
            "h2so4_t": asw.h2so4_kg / 1000.0,
            "fuel_t": asw.fuel_kg / 1000.0,
            "fuel_t_per_t": if asw.crystallized_kg > 0.0 {
                json!(asw.fuel_kg / asw.crystallized_kg)
            } else {
                Value::Null
            },
            "quicklime_t": asw.quicklime_kg / 1000.0,
            "crystallized_t": asw.crystallized_kg / 1000.0,
            "mother_liquor_t": asw.mother_liquor_kg / 1000.0,
            "effluent_t": asw.effluent_kg / 1000.0,
            "volatilized_nh3_kg": asw.volatilized_nh3_kg,
            "still_heat_gj": asw.still_heat_gj,
        })),
        "soap": r.soap.as_ref().map(|s| json!({
            "fuel": s.fuel.code(),
            "fuel_t": s.fuel_kg / 1000.0,
            "fuel_t_per_t": if s.soap_kg > 0.0 && s.days_total > 0 {
                json!(s.fuel_kg * (s.days_total as f64) / s.soap_kg)
            } else {
                Value::Null
            },
            "batch_fat_t": s.batch_fat_kg / 1000.0,
            "tallow_percent": s.tallow_percent,
            "days_done": s.days_done,
            "days_total": s.days_total,
            "batch_complete": s.batch_complete,
            "soap_t": s.soap_kg / 1000.0,
            "soap_kg": s.soap_kg,
            "active_fraction": s.active_fraction,
            "mud_scum_t": s.mud_scum_kg / 1000.0,
            "mud_scum_kg": s.mud_scum_kg,
            "hardness_loss_soap_kg": s.hardness_loss_soap_kg,
            "causticizers": s.causticizers,
            "heat_total_mj": s.heat_total_j / 1e6,
            "exit_c": s.exit_k - 273.15,
            // ELEC2d: bought caustic soda in the batch, t of NaOH.
            "caustic_naoh_t": s.caustic_naoh_kg / 1000.0,
            // FAT1e: the batch's glycerin recovery.
            "glycerin": s.glycerin.as_ref().map(|g| glycerin_view(
                g.crude_kg, g.purity, g.acid_kg, g.salt_kg, g.fuel_kg)),
            // FAT1f: salt fell short of the graining threshold.
            "salt_short": s.salt_short,
        })),
    });
    // MET3S: the lead works' day (numbers and codes; the screen words them).
    if let Some(z) = &r.zinc_smelter {
        // MET4: the zinc smelter's day (numbers; the screen words them).
        v["zinc_smelter"] = json!({
            "ore_kg": z.ore_kg,
            "zinc_in_kg": z.zinc_in_kg,
            "roasted_kg": z.roasted_kg,
            "powder_charged_kg": z.powder_charged_kg,
            "spelter_kg": z.spelter_kg,
            "blue_powder_kg": z.blue_powder_kg,
            "residue_kg": z.residue_kg,
            "residue_zinc_kg": z.residue_zinc_kg,
            "so2_kg": z.so2_kg,
            "co_kg": z.co_kg,
            "fume_kg": z.fume_kg,
            "roasting_coal_kg": z.roasting_coal_kg,
            "reducing_coal_kg": z.reducing_coal_kg,
            "heating_coal_kg": z.heating_coal_kg,
            "recovery": z.recovery,
        });
    }
    // MET5: the days of the tin, bronze, tinplate and mercury works: the records' own numbers
    // (the screen words them).
    if let Some(t) = &r.tin_smelter {
        v["tin_smelter"] = json!(t);
    }
    if let Some(b) = &r.bronze_foundry {
        v["bronze_foundry"] = json!(b);
    }
    if let Some(t) = &r.tinplate {
        v["tinplate"] = json!(t);
    }
    if let Some(m) = &r.mercury {
        v["mercury"] = json!(m);
    }
    // MET6S: the silver patio works' day.
    if let Some(p) = &r.silver_patio {
        v["silver_patio"] = json!(p);
    }
    if let Some(l) = &r.lead_reverberatory {
        v["lead_reverberatory"] = json!({
            "ore_t": l.ore_kg / 1000.0,
            "bullion_t": l.bullion_kg / 1000.0,
            "residue_t": l.residue_kg / 1000.0,
            "dust_kg": l.dust_kg,
            "so2_kg": l.so2_kg,
            "coal_t": l.coal_kg / 1000.0,
            "fuel_co2_t": l.fuel_co2_kg / 1000.0,
            "fuel_ash_t": l.fuel_ash_kg / 1000.0,
            "lead_recovery_percent": l.lead_recovery * 100.0,
            "unmodelled": l.unmodelled,
        });
    }
    // MET3b-2: the silver refinery's day (numbers; the screen words them).
    if let Some(l) = &r.silver_refinery {
        v["silver_refinery"] = json!({
            "raw_t": l.raw_kg / 1000.0,
            "silver_in_kg": l.silver_in_kg,
            "steps_run": l.steps_run,
            "limit_step": l.limit_step,
            "poor_lead_t": l.poor_kg / 1000.0,
            "silver_in_poor_kg": l.silver_in_poor_kg,
            "rich_t": l.rich_kg / 1000.0,
            "rich_silver_percent": l.rich_silver_fraction * 100.0,
            "skimmings_t": l.skimmings_kg / 1000.0,
            "bullion_kg": l.bullion_kg,
            "silver_in_bullion_kg": l.silver_in_bullion_kg,
            "gold_in_bullion_kg": l.gold_in_bullion_kg,
            "litharge_t": l.litharge_kg / 1000.0,
            "hearth_lead_t": l.hearth_kg / 1000.0,
            "reduced_lead_t": l.reduced_lead_kg / 1000.0,
            "slime_kg": l.slime_kg,
            "acid_kg": l.acid_kg,
            "bluestone_kg": l.bluestone_kg,
            "copper_dissolved_kg": l.copper_dissolved_kg,
            "dross_kg": l.dross_kg,
            "fume_kg": l.fume_kg,
            "coal_t": l.coal_kg / 1000.0,
            "person_days": l.person_days,
            "crew_days": l.crew_days,
            "silver_recovery_percent": l.silver_recovery * 100.0,
            "limit": l.limit,
            "unmodelled": l.unmodelled,
        });
        // MET4: the Parkes route's day.
        if let Some(p) = &l.parkes {
            v["silver_refinery"]["parkes"] = json!(p);
        }
    }
    if let Some(l) = &r.lead_blast {
        v["lead_blast"] = json!({
            "ore_t": l.ore_kg / 1000.0,
            "iron_flux_t": l.iron_flux_kg / 1000.0,
            "limestone_t": l.limestone_kg / 1000.0,
            "coke_t": l.coke_kg / 1000.0,
            "bullion_t": l.bullion_kg / 1000.0,
            "slag_t": l.slag_kg / 1000.0,
            "dust_kg": l.dust_kg,
            "so2_kg": l.so2_kg,
            "lead_recovery_percent": l.lead_recovery * 100.0,
            "iron_flux_kind": l.iron_flux_kind,
            "iron_flux_kg_per_kg_ore": l.iron_flux_kg_per_kg_ore,
            "limestone_kg_per_kg_ore": l.limestone_kg_per_kg_ore,
            "ratios_calculated": l.ratios_calculated,
            "slag": l.slag_checks.iter().map(slag_check_view).collect::<Vec<_>>(),
        });
    }
    super::copper_works::record_extras(&mut v, r);
    super::electro_works::record_extras(&mut v, w);
    super::ammonia_works::record_extras(&mut v, w);
    super::nitric_works::record_extras(&mut v, w);
    super::petroleum_works::record_extras(&mut v, w);
    super::dyestuff_works::record_extras(&mut v, w);
    super::rubber_works::record_extras(&mut v, w);
    super::resin_works::record_extras(&mut v, w);
    super::ferm_works::record_extras(&mut v, w);
    super::aluminium_works::record_extras(&mut v, w);
    super::nuc_works::record_extras(&mut v, w);
    super::cellulose_works::record_extras(&mut v, w);
    v
}
pub(super) fn works_view(
    w: &Works,
    industry: &RegionalIndustry,
    region: &Region,
    settings: &WorksSettings,
) -> Value {
    let today = industry.day() + 1;
    let mut v = json!({
        "works_id": w.id,
        "kind": w.kind.code(),
        "x_m": w.position.x_m,
        "z_m": w.position.z_m,
        "t_per_day": w.grams_per_day as f64 / 1e6,
        "temperature_c": w.temperature_c,
        "crew": w.crew_count,
        "construction_silver": w.construction_silver,
        "upkeep_per_day": settings.upkeep_per_day(w.construction_silver).unwrap_or(0),
        "start_day": w.start_day,
        "status": w.status(today).code(),
        "reason": w.reason.map(|r| r.code()),
        "reassembly_until": w.crew_ready_day.filter(|d| *d > today),
        "rate_change": w.rate_change.map(|c| json!({
            "t_per_day": c.grams_per_day as f64 / 1e6,
            "crew": c.crew_count,
            "from_day": c.from_day,
        })),
        "processed_t": w.processed_grams as f64 / 1e6,
        "last": record_view(w),
    });
    // 「森林の残り %s t」「年の成長 %s t」 of a camp's cell (today).
    if let Some(cell) = w.cell
        && let Ok(f) = region.forest_cell(cell)
    {
        v["forest_stock_t"] = json!(f.stock_g as f64 / 1e6);
        v["forest_growth_t_per_year"] = json!(f.growth_g_per_year as f64 / 1e6);
        // FOR1 「この区画の木：あと約 %d 日分」.
        v["forest_days_left"] = json!(f.stock_g / w.grams_per_day.max(1));
    }
    if w.kind == works::WorksKind::LoggingCamp {
        v["auto_move"] = json!(w.camp.is_some_and(|c| c.auto_move));
        // FOR1: the last move while its days are not over (a pause and
        // resume in them leaves the crew's re-forming instead).
        if w.enabled
            && let Some(m) = w.camp.and_then(|c| c.moved)
            && w.crew_ready_day == Some(m.ready_day)
            && m.ready_day > industry.day()
        {
            v["moving"] = json!({
                "distance_m": m.distance_m,
                "days": m.ready_day - industry.day(),
            });
        }
    }
    if let Some(f) = &w.furnace {
        v["furnace"] = json!({
            "fuel": f.fuel.code(),
            "limestone_t_per_t": f64::from(f.limestone_kg_per_t) / 1000.0,
            "stove": f.stove,
            "blast_c": f.blast_c,
            "ambient_c": ambient_c(region),
            "hold_up_t": f.hold_up.as_ref()
                .and_then(|l| l.mass_kg(&chemifacta_core::element::ElementTable::builtin().ok()?).ok())
                .map_or(0.0, |kg| kg / 1000.0),
            "stove_silver": settings.stove_silver(w.grams_per_day).unwrap_or(0),
        });
    }
    // MET3S: a lead blast furnace's settings and the last slag against the
    // printed ranges.
    if let Some(l) = &w.lead_blast {
        v["lead_blast"] = json!({
            "iron_flux": l.iron_flux,
            "ratios": match l.ratios {
                chemifacta_economy::regional::works::FluxRatios::Calculated => json!({"mode": "calculated"}),
                chemifacta_economy::regional::works::FluxRatios::Fixed {
                    iron_flux_kg_per_kg_ore, limestone_kg_per_kg_ore,
                } => json!({"mode": "fixed", "iron_flux": iron_flux_kg_per_kg_ore,
                    "limestone": limestone_kg_per_kg_ore}),
            },
            "last_slag": l.last_slag.iter().map(slag_check_view).collect::<Vec<_>>(),
        });
    }
    if let Some(sr) = &w.silver_refinery {
        v["silver_refinery"] = json!({"settings": {
            "pattinson_steps": sr.pattinson_steps,
            "crystal_share": sr.crystal_share,
            "cupel": sr.cupel,
            "reduce_litharge": sr.reduce_litharge,
            "slime_per_kg_rich_lead": sr.slime_per_kg_rich_lead,
            "hearth_c": sr.hearth_k - 273.15,
            "oxygen_ratio": sr.oxygen_ratio,
            // MET4S: 0 is the Pattinson chain.
            "parkes_zinc_per_lead": sr.parkes.as_ref().map_or(0.0, |p| p.zinc_per_lead),
        }});
    }
    // MET5S: a mercury works' share of its mercury made into vermilion.
    if let Some(m) = &w.mercury {
        v["mercury"] = json!({"vermilion_share": m.vermilion_share});
    }
    // MET6S: a silver patio works' days, shares and the heaps in work.
    if let Some(p) = &w.silver_patio {
        v["silver_patio"] = json!({
            "days": p.input.days,
            "salt_percent": p.input.salt_share * 100.0,
            "vitriol_percent": p.input.vitriol_share * 100.0,
            "mercury_per_silver": p.input.mercury_per_silver,
            "tortas": p.tortas.len(),
        });
    }
    if w.lead_reverberatory.is_some() {
        v["lead_reverberatory"] = json!({"settings": {
            "roast_c": settings.lead_reverberatory.roast_k - 273.15,
            "react_c": settings.lead_reverberatory.react_k - 273.15,
            "so2_atm": settings.lead_reverberatory.so2_bar / 1.01325,
        }});
    }
    super::copper_works::settings_extras(&mut v, w);
    if let Some(g) = &w.glassworks {
        v["glassworks"] = json!({
            "furnace": g.furnace.code(),
            "batch": glass_view(&g.input),
            "regenerative_silver": settings.regenerative_silver(w.grams_per_day).unwrap_or(0),
        });
    }
    if let Some(f) = w.lime_fuel {
        v["lime_fuel"] = json!(f.code());
    }
    if let Some(p) = &w.porcelain {
        v["porcelain"] = json!({
            "body": porcelain_view(p),
            "range": {
                "min_c": chemifacta_core::kiln::settings().map(|k| k.porcelain.min_c).unwrap_or(0.0),
                "max_c": chemifacta_core::kiln::settings().map(|k| k.porcelain.max_c).unwrap_or(0.0),
                "min_hold_hours": chemifacta_core::kiln::settings().map(|k| k.porcelain.min_hold_hours).unwrap_or(0.0),
                "max_hold_hours": chemifacta_core::kiln::settings().map(|k| k.porcelain.max_hold_hours).unwrap_or(0.0),
            },
        });
    }
    if let Some(sp) = &w.superphosphate {
        let day = industry.day();
        let next_release_days = sp
            .den
            .iter()
            .map(|b| b.ready_day.saturating_sub(day).max(1))
            .min();
        let den_kg: f64 = chemifacta_core::element::ElementTable::builtin()
            .ok()
            .map(|el| sp.den.iter().filter_map(|b| b.lot.mass_kg(&el).ok()).sum())
            .unwrap_or(0.0);
        v["superphosphate"] = json!({
            "feed": sp.feed.code(),
            "curing_days": sp.curing_days,
            "den_t": den_kg / 1000.0,
            "den_batches": sp.den.len(),
            "next_release_days": next_release_days,
        });
    }
    if let Some(st) = &w.soapworks {
        let e = ElementTable::builtin().ok();
        v["soapworks"] = json!({
            "input": soap_view(&st.input),
            // FAT1e 「グリセリンの回収」: fitted, or what fitting it costs.
            "recovery": st.recovery.as_ref().map(|r| json!({
                "acid_short": r.acid_short,
            })),
            "recovery_silver": settings
                .glycerin_recovery_silver(st.input.batch_fat_grams.div_ceil(4))
                .unwrap_or(0),
            "in_batch": st.in_batch.as_ref().map(|b| json!({
                "days_done": b.days_done,
                "days_total": b.days_total,
                "next_end_day": today + b.days_total.saturating_sub(b.days_done),
                "fat_t": b.fat_kg / 1000.0,
                "tallow_percent": b.tallow_percent,
                "causticizers": b.causticizers,
                "soap_t": e.as_ref().and_then(|el| b.soap.mass_kg(el).ok()).map_or(0.0, |kg| kg / 1000.0),
                "mud_scum_t": e.as_ref().and_then(|el| b.mud_scum.mass_kg(el).ok()).map_or(0.0, |kg| kg / 1000.0),
                "active_fraction": b.active_fraction,
                "hardness_loss_soap_kg": b.hardness_loss_soap_kg,
                "fuel_burned_t": b.fuel_burned_kg / 1000.0,
                "batch_fuel_t": b.batch_fuel_kg / 1000.0,
                "glycerin": b.glycerin.as_ref().map(|g| glycerin_view(
                    g.crude_kg, g.purity, g.hydrochloric_kg + g.sulfuric_kg,
                    g.salt_kg, g.fuel_kg)),
                "salt_short": b.salt_short,
            })),
        });
    }
    if let Some(asw) = &w.ammonium_sulfate {
        let ml_t = asw
            .mother_liquor
            .as_ref()
            .and_then(|l| {
                ElementTable::builtin()
                    .ok()
                    .and_then(|e| l.mass_kg(&e).ok())
            })
            .map_or(0.0, |k| k / 1000.0);
        v["ammonium_sulfate"] = json!({
            "fuel": asw.fuel.code(),
            // HP1d 「原料」.
            "feed": asw.feed.code(),
            "mother_liquor_t": ml_t,
        });
    }
    if w.kind == WorksKind::CokeOvens {
        v["has_scrubber"] = json!(w.has_scrubber);
        v["scrubber_silver"] = json!(settings.scrubber_silver(w.grams_per_day).unwrap_or(0));
    }
    super::electro_works::state_extras(&mut v, w);
    super::ammonia_works::state_extras(&mut v, w, industry.ammonia_catalyst_silver(w.id).ok());
    super::nitric_works::state_extras(&mut v, w, industry.nitric_gauze_silver(w.id).ok());
    super::petroleum_works::state_extras(&mut v, w, industry);
    super::rubber_works::state_extras(&mut v, w);
    super::resin_works::state_extras(&mut v, w);
    super::ferm_works::state_extras(&mut v, w);
    super::aluminium_works::state_extras(&mut v, w);
    super::nuc_works::state_extras(&mut v, w, industry);
    super::cellulose_works::state_extras(&mut v, w);
    super::explosives::state_extras(&mut v, w, industry);
    if w.kind == WorksKind::CharcoalKiln {
        v["temperatures"] = json!(
            region
                .forest_wood_sample()
                .ok()
                .and_then(|s| works::kiln_temperatures(&s).ok())
                .unwrap_or_default()
        );
    }
    v
}
/// MET4: a silver refinery's settings as they stand.
fn silver_state(
    planet: &chemifacta_planet::World,
    region: u32,
    works: u64,
) -> Option<&chemifacta_economy::regional::works::SilverRefineryState> {
    planet
        .region(region)
        .ok()?
        .industry()
        .works()
        .get(&works)?
        .silver_refinery
        .as_ref()
}

/// The works' items in the warehouse (wood, charcoal, coke, tar, ammonia
/// liquor; screen order), kg.
fn store_view(industry: &RegionalIndustry) -> Result<Value, String> {
    let mut out = Vec::new();
    // PET1d-2: and the crude brought from other regions.
    let crude = works::CRUDE_ITEMS.iter().map(|c| c.2);
    for item in works::ITEMS.into_iter().chain(crude) {
        let kg = industry.works_item_kg(item).map_err(err)?;
        if kg > 0.0 {
            out.push(json!({"item": item, "kg": kg}));
        }
    }
    Ok(Value::Array(out))
}

#[godot_api(secondary)]
impl EconomySession {
    /// MET1d-1 地図の地点を選んだとき: the forest of the cell at (x_m, z_m) of
    /// region `region` (`forest`: whether the cell has woodland, today's
    /// `stock_t` and `growth_t_per_year`), whether the point is land, and the
    /// kiln temperatures of the region's wood. Read only.
    #[func]
    fn works_site_in(
        &self,
        world: Gd<WorldSession>,
        region: i64,
        x_m: i64,
        z_m: i64,
    ) -> VarDictionary {
        works_response((|| {
            let n = region_arg(region)?;
            let at = position_arg(x_m, z_m)?;
            let planet = self.assembled(&world)?;
            let state = planet.region(n).map_err(crate::planet_view::refusal)?;
            let region = state.region();
            let cell = region.truth().terrain().cell_at(at);
            let forest = cell.and_then(|c| region.forest_cell(c).ok());
            let land = state
                .industry()
                .environment()
                .world_grid()
                .and_then(|g| g.land_cell_at(at))
                .is_some();
            Ok(json!({
                "ok": true,
                "region": n,
                "forest": forest.is_some_and(|f| f.woodland_m2 > 0),
                // PH1g: the lime kiln's form starts on wood without coal.
                "has_coal": state.industry().mines().values().any(|m| m.mineral == Mineral::Coal)
                    || state.industry().warehouse_lots().iter()
                        .any(|(_, y)| y.lot.material == "material.coal"),
                "stock_t": forest.map_or(0.0, |f| f.stock_g as f64 / 1e6),
                "growth_t_per_year": forest.map_or(0.0, |f| f.growth_g_per_year as f64 / 1e6),
                "land": land,
                "temperatures": region.forest_wood_sample().ok()
                    .and_then(|s| works::kiln_temperatures(&s).ok()).unwrap_or_default(),
                // MET1d-2: the furnace form's outside air and limits.
                "ambient_c": ambient_c(region),
                "furnace_limits": furnace_limits(WorksSettings::bundled().map_err(err)?),
                "ammonium_sulfate_limits": ammonium_sulfate_limits(WorksSettings::bundled().map_err(err)?),
                // ELEC2d: the power house and cell house forms.
                "elec_limits": super::electro_works::limits(),
                // HP1d.
                "ammonia_limits": super::ammonia_works::limits(),
                // HP1e-2.
                "nitric_limits": super::nitric_works::limits(),
                // PET1d.
                "petroleum_limits": super::petroleum_works::limits(),
                "crude_sources": super::petroleum_works::sources_view(&planet, state.industry())?,
                "dyestuff_limits": super::dyestuff_works::limits(),
                // POLY1e.
                "rubber_limits": super::rubber_works::limits(),
                // POLY1c-3.
                "resin_limits": super::resin_works::limits(),
                // FERM1-3.
                "ferm_limits": super::ferm_works::limits(),
                "aluminium_limits": super::aluminium_works::limits(),
                // POLY1d-3.
                "cellulose_limits": super::cellulose_works::limits(),
                // ACID2e.
                "explosive_limits": super::explosives::limits(),
                "explosive_orders": super::explosives::orders_view(state.industry()),
            }))
        })())
    }

    /// MET1d-1 「施設を建てる」の見積り (updated on every input): `kind`
    /// (`logging_camp`, `charcoal_kiln`, `coke_ovens`) at (x_m, z_m),
    /// `t_per_day` and a kiln's `temperature_c` (-1 for none). Read only.
    #[func]
    #[allow(clippy::too_many_arguments)] // The form's inputs.
    fn quote_works_in(
        &self,
        world: Gd<WorldSession>,
        region: i64,
        kind: GString,
        x_m: i64,
        z_m: i64,
        t_per_day: f64,
        temperature_c: i64,
    ) -> VarDictionary {
        works_response((|| {
            let n = region_arg(region)?;
            let kind = kind_arg(&kind)?;
            let grams = grams_arg(t_per_day)?;
            let at = position_arg(x_m, z_m)?;
            let planet = self.assembled(&world)?;
            let quote = planet
                .quote_works(n, kind, at, grams, temperature_arg(temperature_c), None)
                .map_err(works_refusal)?;
            let mut v = quote_view(&quote, n);
            v["ok"] = json!(true);
            Ok(v)
        })())
    }

    /// MET1d-1 「建設する」 (ledger original 「建設」). Returns `works_id`
    /// and the works.
    #[func]
    #[allow(clippy::too_many_arguments)] // The form's inputs.
    fn build_works_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        kind: GString,
        x_m: i64,
        z_m: i64,
        t_per_day: f64,
        temperature_c: i64,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| {
            let n = region_arg(region)?;
            let kind = kind_arg(&kind)?;
            let grams = grams_arg(t_per_day)?;
            let at = position_arg(x_m, z_m)?;
            self.mine_command(world, |planet| {
                let id = planet
                    .build_works(n, kind, at, grams, temperature_arg(temperature_c), None)
                    .map_err(works_refusal)?;
                let state = planet.region(n).map_err(crate::planet_view::refusal)?;
                let industry = state.industry();
                Ok(json!({"works_id": id, "region": n,
                    "works": works_view(&industry.works()[&id], industry, state.region(),
                        WorksSettings::bundled().map_err(err)?)}))
            })
        })())
    }

    /// MET1d-1: change a works' daily amount (伐る量, 1 日に焼く木の量, 1 日に
    /// 乾留する原炭の量): `from_day` and the crew's re-forming `days`.
    #[func]
    fn set_works_rate_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        works_id: i64,
        t_per_day: f64,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| {
            let n = region_arg(region)?;
            let id = id_arg(works_id)?;
            let grams = grams_arg(t_per_day)?;
            self.mine_command(world, |planet| {
                let today = planet
                    .region(n)
                    .map_err(crate::planet_view::refusal)?
                    .industry()
                    .day()
                    + 1;
                let from = planet.set_works_rate(n, id, grams).map_err(works_refusal)?;
                Ok(json!({"works_id": id, "region": n, "from_day": from,
                    "days": from.saturating_sub(today)}))
            })
        })())
    }

    /// MET3S: a lead blast furnace's iron flux (`iron_ore`, `cinder`) and flux
    /// ratios (`calculated`, or `fixed` with the kg of iron flux and of
    /// limestone per kg of ore), from the next day.
    #[func]
    #[allow(clippy::too_many_arguments)] // The form's inputs.
    fn set_lead_blast_flux_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        works_id: i64,
        iron_flux: GString,
        mode: GString,
        iron_flux_kg_per_kg: f64,
        limestone_kg_per_kg: f64,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| {
            let n = region_arg(region)?;
            let id = id_arg(works_id)?;
            let flux = match iron_flux.to_string().as_str() {
                "iron_ore" => chemifacta_economy::regional::works::IronFlux::IronOre,
                "cinder" => chemifacta_economy::regional::works::IronFlux::Cinder,
                _ => return Err(MineRefusal::Code(json!({"code": "invalid_flux"}))),
            };
            let ratios = match mode.to_string().as_str() {
                "calculated" => chemifacta_economy::regional::works::FluxRatios::Calculated,
                "fixed" => chemifacta_economy::regional::works::FluxRatios::Fixed {
                    iron_flux_kg_per_kg_ore: iron_flux_kg_per_kg,
                    limestone_kg_per_kg_ore: limestone_kg_per_kg,
                },
                _ => return Err(MineRefusal::Code(json!({"code": "invalid_flux"}))),
            };
            self.mine_command(world, |planet| {
                planet
                    .set_lead_blast_flux(n, id, flux, ratios)
                    .map_err(works_refusal)?;
                Ok(json!({"works_id": id, "region": n}))
            })
        })())
    }

    /// MET3b-2 a silver refinery's settings, from the next day.
    #[func]
    #[allow(clippy::too_many_arguments)] // The form's inputs.
    fn set_silver_refinery_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        works_id: i64,
        pattinson_steps: i64,
        crystal_share: f64,
        cupel: bool,
        reduce_litharge: bool,
        slime_per_kg_rich_lead: f64,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| {
            let n = region_arg(region)?;
            let id = id_arg(works_id)?;
            let state = chemifacta_economy::regional::works::SilverRefineryState {
                pattinson_steps: u32::try_from(pattinson_steps)
                    .map_err(|_| MineRefusal::Code(json!({"code": "invalid_silver_refinery"})))?,
                crystal_share,
                cupel,
                reduce_litharge,
                slime_per_kg_rich_lead,
                ..Default::default()
            };
            self.mine_command(world, |planet| {
                // MET4: this form does not choose the desilvering route; keep it.
                let parkes = silver_state(planet, n, id).and_then(|s| s.parkes.clone());
                let state =
                    chemifacta_economy::regional::works::SilverRefineryState { parkes, ..state };
                planet
                    .set_silver_refinery(n, id, state)
                    .map_err(works_refusal)?;
                Ok(json!({"works_id": id, "region": n}))
            })
        })())
    }

    /// MET5: the share of a mercury works' mercury made into vermilion, 0 to 1, from the next
    /// day (no screen yet).
    #[func]
    fn set_mercury_works_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        works_id: i64,
        vermilion_share: f64,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| {
            let n = region_arg(region)?;
            let id = id_arg(works_id)?;
            self.mine_command(world, |planet| {
                planet
                    .set_mercury_works(
                        n,
                        id,
                        chemifacta_economy::regional::works::MercuryWorksState {
                            vermilion_share,
                            practice: 0,
                        },
                    )
                    .map_err(works_refusal)?;
                Ok(json!({"works_id": id, "region": n}))
            })
        })())
    }

    /// MET6: a silver patio works' settings from the next heap: days a heap is worked, salt and
    /// blue vitriol as percent of the ore, quicksilver as a multiple of the silver.
    #[func]
    #[allow(clippy::too_many_arguments)] // The form's inputs.
    fn set_silver_patio_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        works_id: i64,
        days: i64,
        salt_percent: f64,
        vitriol_percent: f64,
        mercury_per_silver: f64,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| {
            let n = region_arg(region)?;
            let id = id_arg(works_id)?;
            self.mine_command(world, |planet| {
                planet
                    .set_silver_patio(
                        n,
                        id,
                        chemifacta_economy::regional::works::SilverPatioInput {
                            days: u64::try_from(days).unwrap_or(0),
                            salt_share: salt_percent / 100.0,
                            vitriol_share: vitriol_percent / 100.0,
                            mercury_per_silver,
                        },
                    )
                    .map_err(works_refusal)?;
                Ok(json!({"works_id": id, "region": n}))
            })
        })())
    }

    /// MET4: a silver refinery's desilvering route from the next day: the Parkes route with
    /// this zinc per lead by weight, or the Pattinson chain when it is 0.
    #[func]
    fn set_silver_desilvering_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        works_id: i64,
        parkes_zinc_per_lead: f64,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| {
            let n = region_arg(region)?;
            let id = id_arg(works_id)?;
            self.mine_command(world, |planet| {
                let mut state = silver_state(planet, n, id)
                    .cloned()
                    .ok_or_else(|| MineRefusal::Code(json!({"code": "invalid_silver_refinery"})))?;
                state.parkes = (parkes_zinc_per_lead != 0.0).then_some(
                    chemifacta_economy::regional::works::ParkesState {
                        zinc_per_lead: parkes_zinc_per_lead,
                    },
                );
                planet
                    .set_silver_refinery(n, id, state)
                    .map_err(works_refusal)?;
                Ok(json!({"works_id": id, "region": n}))
            })
        })())
    }

    /// MET3b-2: sell up to `kg` of the region's silver bullion to the mint (the rest stays in
    /// the warehouse).
    #[func]
    fn sell_silver_bullion_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        kg: f64,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| {
            let n = region_arg(region)?;
            self.mine_command(world, |planet| {
                let sale = planet.sell_silver_bullion(n, kg).map_err(works_refusal)?;
                Ok(json!({"region": n, "mass_kg": sale.quote.mass_kg.value, "amount": sale.quote.amount, "settlement_day": sale.settlement_day}))
            })
        })())
    }

    /// MET3b-2: sell the region's poor lead at its city as lead.
    #[func]
    fn sell_poor_lead_in(&mut self, world: Gd<WorldSession>, region: i64) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| {
            let n = region_arg(region)?;
            self.mine_command(world, |planet| {
                let sale = planet.sell_poor_lead(n).map_err(works_refusal)?;
                Ok(json!({"region": n, "mass_kg": sale.quote.mass_kg.value, "amount": sale.quote.amount, "settlement_day": sale.settlement_day}))
            })
        })())
    }

    /// MET1d-1 「最終の温度 %d ℃」 of a kiln (from the next day).
    #[func]
    fn set_kiln_temperature_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        works_id: i64,
        temperature_c: i64,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| {
            let n = region_arg(region)?;
            let id = id_arg(works_id)?;
            let t = temperature_arg(temperature_c)
                .ok_or_else(|| MineRefusal::Code(json!({"code": "invalid_temperature"})))?;
            self.mine_command(world, |planet| {
                planet
                    .set_kiln_temperature(n, id, t)
                    .map_err(works_refusal)?;
                Ok(json!({"works_id": id, "region": n, "temperature_c": t}))
            })
        })())
    }

    /// FOR1 「伐り尽くしたら、近くの森へ移る」 of a logging camp.
    #[func]
    fn set_camp_auto_move_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        works_id: i64,
        on: bool,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| {
            let n = region_arg(region)?;
            let id = id_arg(works_id)?;
            self.mine_command(world, |planet| {
                planet
                    .set_camp_auto_move(n, id, on)
                    .map_err(works_refusal)?;
                Ok(json!({"works_id": id, "region": n, "auto_move": on}))
            })
        })())
    }

    /// MET1d-1 「休止」 of a works (upkeep only).
    #[func]
    fn pause_works_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        works_id: i64,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| {
            let n = region_arg(region)?;
            let id = id_arg(works_id)?;
            self.mine_command(world, |planet| {
                let stopped = planet.pause_works(n, id).map_err(works_refusal)?;
                Ok(json!({"works_id": id, "region": n, "stopped_orders": stopped}))
            })
        })())
    }

    /// MET1d-1 「再開」: `start_day` is the first working day.
    #[func]
    fn resume_works_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        works_id: i64,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| {
            let n = region_arg(region)?;
            let id = id_arg(works_id)?;
            self.mine_command(world, |planet| {
                let start = planet.resume_works(n, id).map_err(works_refusal)?;
                Ok(json!({"works_id": id, "region": n, "start_day": start}))
            })
        })())
    }

    /// MET1d-1.1 「撤去する」 (「%sを撤去します。建設費は戻りません。…」).
    #[func]
    fn remove_works_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        works_id: i64,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| {
            let n = region_arg(region)?;
            let id = id_arg(works_id)?;
            self.mine_command(world, |planet| {
                let stopped = planet.remove_works(n, id).map_err(works_refusal)?;
                Ok(json!({"works_id": id, "region": n, "stopped_orders": stopped}))
            })
        })())
    }

    /// MET1d-1 「副産物を処分する（%s 銀）」: `silver` paid (ledger original
    /// 「廃棄物の処分」).
    #[func]
    fn dispose_byproducts_in(&mut self, world: Gd<WorldSession>, region: i64) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| {
            let n = region_arg(region)?;
            self.mine_command(world, |planet| {
                let silver = planet.dispose_works_byproducts(n).map_err(works_refusal)?;
                Ok(json!({"region": n, "silver": silver}))
            })
        })())
    }

    /// ACID2d-2 「タールを処分する（%s 銀）」: silver paid.
    #[func]
    fn dispose_tar_in(&mut self, world: Gd<WorldSession>, region: i64) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| {
            let n = region_arg(region)?;
            self.mine_command(world, |planet| {
                let silver = planet.dispose_works_tar(n).map_err(works_refusal)?;
                Ok(json!({"region": n, "silver": silver}))
            })
        })())
    }

    /// NUC1e 「放射性の残渣を処分する」: put the radioactive residue and liquor on the
    /// land at (x_m, z_m); silver paid.
    #[func]
    fn dispose_radioactive_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        x_m: i64,
        z_m: i64,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| {
            let n = region_arg(region)?;
            let (x, z) = (
                u32::try_from(x_m).map_err(|_| MineRefusal::Code(json!({"code": "not_land"})))?,
                u32::try_from(z_m).map_err(|_| MineRefusal::Code(json!({"code": "not_land"})))?,
            );
            self.mine_command(world, |planet| {
                let silver = planet
                    .dispose_radioactive_stores(n, x, z)
                    .map_err(works_refusal)?;
                Ok(json!({"region": n, "silver": silver}))
            })
        })())
    }

    /// ACID2d-2 「アンモニア水を処分する（%s 銀）」: silver paid.
    #[func]
    fn dispose_liquor_in(&mut self, world: Gd<WorldSession>, region: i64) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| {
            let n = region_arg(region)?;
            self.mine_command(world, |planet| {
                let silver = planet.dispose_works_liquor(n).map_err(works_refusal)?;
                Ok(json!({"region": n, "silver": silver}))
            })
        })())
    }

    /// ACID2d-2 「ガスの洗浄塔を付ける（建設費 %s 銀）」 on built coke ovens.
    #[func]
    fn add_scrubber_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        works_id: i64,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| {
            let n = region_arg(region)?;
            let id = id_arg(works_id)?;
            self.mine_command(world, |planet| {
                let silver = planet.add_scrubber(n, id).map_err(works_refusal)?;
                Ok(json!({"works_id": id, "region": n, "silver": silver}))
            })
        })())
    }

    /// ACID2d-2 「硫安工場」 quote.
    #[func]
    #[allow(clippy::too_many_arguments)] // The form's inputs.
    fn quote_ammonium_sulfate_works_in(
        &self,
        world: Gd<WorldSession>,
        region: i64,
        x_m: i64,
        z_m: i64,
        t_per_day: f64,
        fuel: GString,
        feed: GString,
    ) -> VarDictionary {
        works_response((|| {
            let n = region_arg(region)?;
            let at = position_arg(x_m, z_m)?;
            let grams = grams_arg(t_per_day)?;
            let fuel = KilnFuel::from_code(&fuel.to_string()).ok_or_else(|| {
                MineRefusal::Code(json!({"code": WorksRefusal::InvalidAmmoniumSulfate.code()}))
            })?;
            let feed = ammonia_feed_arg(&feed)?;
            let planet = self.assembled(&world)?;
            let quote = planet
                .quote_ammonium_sulfate_works(n, at, grams, AmmoniumSulfateInput { fuel, feed })
                .map_err(works_refusal)?;
            let mut v = quote_view(&quote, n);
            v["ok"] = json!(true);
            v["fuel"] = json!(fuel.code());
            v["feed"] = json!(feed.code());
            Ok(v)
        })())
    }

    /// ACID2d-2 「硫安工場」 build.
    #[func]
    #[allow(clippy::too_many_arguments)] // The form's inputs.
    fn build_ammonium_sulfate_works_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        x_m: i64,
        z_m: i64,
        t_per_day: f64,
        fuel: GString,
        feed: GString,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| {
            let n = region_arg(region)?;
            let at = position_arg(x_m, z_m)?;
            let grams = grams_arg(t_per_day)?;
            let fuel = KilnFuel::from_code(&fuel.to_string()).ok_or_else(|| {
                MineRefusal::Code(json!({"code": WorksRefusal::InvalidAmmoniumSulfate.code()}))
            })?;
            let feed = ammonia_feed_arg(&feed)?;
            self.mine_command(world, |planet| {
                let id = planet
                    .build_ammonium_sulfate_works(n, at, grams, AmmoniumSulfateInput { fuel, feed })
                    .map_err(works_refusal)?;
                let state = planet.region(n).map_err(crate::planet_view::refusal)?;
                let industry = state.industry();
                Ok(json!({
                    "works_id": id,
                    "region": n,
                    "works": works_view(&industry.works()[&id], industry, state.region(),
                        WorksSettings::bundled().map_err(err)?),
                }))
            })
        })())
    }

    /// ACID2d-2: change an ammonium sulfate works' boiler fuel.
    #[func]
    fn set_ammonium_sulfate_works_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        works_id: i64,
        fuel: GString,
        feed: GString,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| {
            let n = region_arg(region)?;
            let id = id_arg(works_id)?;
            let fuel = KilnFuel::from_code(&fuel.to_string()).ok_or_else(|| {
                MineRefusal::Code(json!({"code": WorksRefusal::InvalidAmmoniumSulfate.code()}))
            })?;
            let feed = ammonia_feed_arg(&feed)?;
            self.mine_command(world, |planet| {
                planet
                    .set_ammonium_sulfate_works(n, id, AmmoniumSulfateInput { fuel, feed })
                    .map_err(works_refusal)?;
                Ok(json!({"works_id": id, "region": n, "fuel": fuel.code(), "feed": feed.code()}))
            })
        })())
    }

    /// MET1d-2b 「スラグを処分する（%s 銀）」: `silver` paid (ledger original
    /// 「廃棄物の処分」).
    #[func]
    fn dispose_slag_in(&mut self, world: Gd<WorldSession>, region: i64) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| {
            let n = region_arg(region)?;
            self.mine_command(world, |planet| {
                let silver = planet.dispose_works_slag(n).map_err(works_refusal)?;
                Ok(json!({"region": n, "silver": silver}))
            })
        })())
    }

    /// MET1d-1: every works of region `region` (state and reason codes,
    /// daily amount, pending change, crew, the last day's products, a camp's
    /// forest, a kiln's temperatures), the works' items in the warehouse
    /// (`store`), the byproducts' disposal cost (`disposal_silver`) and the
    /// crew's re-forming days. Read only.
    #[func]
    fn works_in(&self, world: Gd<WorldSession>, region: i64) -> VarDictionary {
        works_response((|| {
            let n = region_arg(region)?;
            let planet = self.assembled(&world)?;
            let state = planet.region(n).map_err(crate::planet_view::refusal)?;
            let settings = WorksSettings::bundled().map_err(err)?;
            let industry = state.industry();
            let mut view = json!({
                "ok": true,
                "region": n,
                "works": industry.works().values()
                    .map(|w| works_view(w, industry, state.region(), settings))
                    .collect::<Vec<_>>(),
                "store": store_view(industry)?,
                "disposal_silver": industry.byproduct_disposal_silver().map_err(err)?,
                "tar_disposal_silver": industry.tar_disposal_silver().map_err(err)?,
                "liquor_disposal_silver": industry.liquor_disposal_silver().map_err(err)?,
                "ammonium_sulfate_limits": fertilizer_limits(settings),
                // MET1d-2b 「スラグを処分する（%s 銀）」.
                "slag_disposal_silver": industry.slag_disposal_silver().map_err(err)?,
                // FAT1d 「泥とかすを処分する（%s 銀）」.
                "mud_scum_disposal_silver": industry.mud_scum_disposal_silver().map_err(err)?,
                "byproducts_kg": works::BYPRODUCTS.iter()
                    .map(|i| industry.works_item_kg(i).unwrap_or(0.0)).sum::<f64>(),
                "reassembly_days": OperationSettings::bundled().map_err(err)?.crew_reassembly_days,
                "ambient_c": ambient_c(state.region()),
                "furnace_limits": furnace_limits(settings),
                "pig_iron_market": pig_iron_view(planet.economy(), n),
                // CER1d: the glass and lime markets, the form's limit.
                "glass_market": ware_view(planet.economy(), chemifacta_economy::Ware::Glass, n),
                "lime_market": ware_view(planet.economy(), chemifacta_economy::Ware::Lime, n),
                // ELEC2d.
                "bleaching_powder_market": ware_view(planet.economy(), chemifacta_economy::Ware::BleachingPowder, n),
                "caustic_market": ware_view(planet.economy(), chemifacta_economy::Ware::Caustic, n),
                // FAT1e.
                "glycerin_market": ware_view(planet.economy(), chemifacta_economy::Ware::Glycerin, n),
                "elec_limits": super::electro_works::limits(),
                // HP1d.
                "ammonia_limits": super::ammonia_works::limits(),
                // HP1e-2: the form's limits and the nitre order.
                "nitric_limits": super::nitric_works::limits(),
                "nitre_order": super::nitric_works::nitre_order_view(&planet, industry, n),
                // PET1d: the forms' limits, the crude sources and the markets.
                "petroleum_limits": super::petroleum_works::limits(),
                "crude_sources": super::petroleum_works::sources_view(&planet, industry)?,
                "lamp_oil_market": ware_view(planet.economy(), chemifacta_economy::Ware::LampOil, n),
                "paraffin_wax_market": ware_view(planet.economy(), chemifacta_economy::Ware::ParaffinWax, n),
                "naphtha_market": ware_view(planet.economy(), chemifacta_economy::Ware::Naphtha, n),
                // ORG1f: the forms' limits and the dye market (as alizarin).
                "dyestuff_limits": super::dyestuff_works::limits(),
                "dye_market": ware_view(planet.economy(), chemifacta_economy::Ware::Dye, n),
                "fertilizer_market": fertilizer_view(planet.economy(), n),
                "max_part_t_per_t": f64::from(settings.glass.max_part_kg_per_t) / 1000.0,
                "superphosphate_limits": {
                    "min_t_per_day": settings.superphosphate.min_grams_per_day as f64 / 1e6,
                    "max_t_per_day": settings.superphosphate.max_grams_per_day as f64 / 1e6,
                    "pilot_t_per_day": settings.superphosphate.pilot_grams_per_day as f64 / 1e6,
                    "default_curing_days": settings.superphosphate.default_curing_days,
                    "min_curing_days": settings.superphosphate.min_curing_days,
                    "max_curing_days": settings.superphosphate.max_curing_days,
                },
                // FAT1d: city soap market / feedstocks (water hardness gated on analysis) and form limits.
                "soap_market": soap_market_json(&planet, n).map_err(err)?,
                "soap_limits": json!({
                    "min_batch_t": 0.1,
                    "max_batch_t": (settings.max_grams_per_day.saturating_mul(4)) as f64 / 1_000_000.0,
                    "default_batch_t": 1.36,
                    "default_tallow_percent": 60,
                }),
            });
            // POLY1e: the form's sizes and cures, the port's crude rubber and
            // the markets (added here: the macro above is at its limit).
            view["rubber_limits"] = super::rubber_works::limits();
            view["rubber_import"] = super::rubber_works::import_view(&planet, n);
            // POLY1c-3: the six resin works' sizes, the milk order, the markets.
            view["resin_limits"] = super::resin_works::limits();
            view["milk_order"] = super::resin_works::milk_view(&planet, n);
            // FERM1-3: the three fermentation works, crop standing orders and markets.
            view["ferm_limits"] = super::ferm_works::limits();
            // NUC1S / ELEC4S.
            view["radioactive"] = super::nuc_works::stores_view(&planet, industry, n);
            view["aluminium_limits"] = super::aluminium_works::limits();
            view["crop_order"] = super::ferm_works::crop_view(&planet, n);
            view["animal_order"] = super::ferm_works::animal_view(&planet, n);
            // PH1g: a soap works short of tallow says when the river's
            // hardness is why.
            if let Some(hardness) = planet.economy().soap_hard_water_mg_l(n)
                && let Some(list) = view["works"].as_array_mut()
            {
                for row in list.iter_mut().filter(|w| {
                    w["kind"] == "soap_works"
                        && matches!(w["reason"].as_str(), Some("no_tallow" | "no_fat"))
                }) {
                    row["hard_water_mg_l"] = json!(hardness);
                }
            }
            // POLY1d-3: the four cellulose works' sizes and the markets.
            view["cellulose_limits"] = super::cellulose_works::limits();
            view["explosive_limits"] = super::explosives::limits();
            view["explosive_orders"] = super::explosives::orders_view(industry);
            // MET3S-2 「今日の残り %s kg」: the silver the region's mint still takes today.
            view["silver_mint_room_kg"] = json!(planet.economy().mint_room_kg(n).map_err(err)?);
            for (key, ware) in [
                ("rubber_goods_market", chemifacta_economy::Ware::RubberGoods),
                ("ebonite_market", chemifacta_economy::Ware::Ebonite),
                (
                    "phenolic_resin_market",
                    chemifacta_economy::Ware::PhenolicResin,
                ),
                (
                    "casein_plastic_market",
                    chemifacta_economy::Ware::CaseinPlastic,
                ),
                ("ethanol_market", chemifacta_economy::Ware::Ethanol),
                ("acetic_acid_market", chemifacta_economy::Ware::AceticAcid),
                (
                    "pressed_yeast_market",
                    chemifacta_economy::Ware::PressedYeast,
                ),
                ("rayon_fiber_market", chemifacta_economy::Ware::RayonFiber),
                ("cellophane_market", chemifacta_economy::Ware::Cellophane),
                // MET3S: the lead market (the warehouse's bullion).
                ("lead_market", chemifacta_economy::Ware::Lead),
                ("litharge_market", chemifacta_economy::Ware::Litharge),
                // MET4.
                ("zinc_market", chemifacta_economy::Ware::Zinc),
                // MET5.
                ("tin_market", chemifacta_economy::Ware::Tin),
                ("bronze_market", chemifacta_economy::Ware::Bronze),
                ("tinplate_market", chemifacta_economy::Ware::Tinplate),
                ("mercury_market", chemifacta_economy::Ware::Mercury),
                ("vermilion_market", chemifacta_economy::Ware::Vermilion),
                ("porcelain_market", chemifacta_economy::Ware::Porcelain),
                // ADV1e.
                ("accumulator_market", chemifacta_economy::Ware::Accumulator),
                ("photo_paper_market", chemifacta_economy::Ware::PhotoPaper),
                (
                    "silicon_metal_market",
                    chemifacta_economy::Ware::SiliconMetal,
                ),
                (
                    "silicon_carbide_market",
                    chemifacta_economy::Ware::SiliconCarbide,
                ),
                (
                    "chlorosilane_market",
                    chemifacta_economy::Ware::Chlorosilane,
                ),
                // ELEC4-3.
                ("aluminium_market", chemifacta_economy::Ware::Aluminium),
                (
                    "uranium_yellow_market",
                    chemifacta_economy::Ware::UraniumYellow,
                ),
                (
                    "thorium_nitrate_market",
                    chemifacta_economy::Ware::ThoriumNitrate,
                ),
                (
                    "rare_earth_oxalate_market",
                    chemifacta_economy::Ware::RareEarthOxalate,
                ),
                (
                    "radium_chloride_market",
                    chemifacta_economy::Ware::RadiumChloride,
                ),
                (
                    "refined_copper_market",
                    chemifacta_economy::Ware::RefinedCopper,
                ),
                ("bluestone_market", chemifacta_economy::Ware::Bluestone),
                // FERM2-4.
                (
                    "salicylic_acid_market",
                    chemifacta_economy::Ware::SalicylicAcid,
                ),
                ("aspirin_market", chemifacta_economy::Ware::Aspirin),
                ("acetanilide_market", chemifacta_economy::Ware::Acetanilide),
                ("ether_market", chemifacta_economy::Ware::Ether),
                ("chloroform_market", chemifacta_economy::Ware::Chloroform),
                (
                    "granulated_sugar_market",
                    chemifacta_economy::Ware::GranulatedSugar,
                ),
                // FERM3.
                ("animal_glue_market", chemifacta_economy::Ware::AnimalGlue),
                (
                    "edible_gelatin_market",
                    chemifacta_economy::Ware::EdibleGelatin,
                ),
                ("starch_market", chemifacta_economy::Ware::Starch),
                (
                    "preserved_food_market",
                    chemifacta_economy::Ware::PreservedFood,
                ),
            ] {
                view[key] = json!(ware_view(planet.economy(), ware, n));
            }
            // ECON5: the wood sold to the merchant in all (the tutorial).
            view["wood_sold_kg"] = json!(
                planet
                    .economy()
                    .raw_sold_in(n, "wood")
                    .map_or(0.0, |s| s.total_kg)
            );
            Ok(view)
        })())
    }

    /// MET1d-2 「施設を建てる」の見積り of a blast furnace: ore `t_per_day`,
    /// `fuel` (`charcoal`, `coke`), limestone per tonne of ore, the stove and
    /// its blast temperature (-1: the stove's default). Read only.
    #[func]
    #[allow(clippy::too_many_arguments)] // The form's inputs.
    fn quote_furnace_in(
        &self,
        world: Gd<WorldSession>,
        region: i64,
        x_m: i64,
        z_m: i64,
        t_per_day: f64,
        fuel: GString,
        limestone_t_per_t: f64,
        stove: bool,
        blast_c: i64,
    ) -> VarDictionary {
        works_response((|| {
            let n = region_arg(region)?;
            let grams = grams_arg(t_per_day)?;
            let at = position_arg(x_m, z_m)?;
            let input = furnace_arg(&fuel, limestone_t_per_t, stove, blast_c)?;
            let planet = self.assembled(&world)?;
            let quote = planet
                .quote_works(n, WorksKind::BlastFurnace, at, grams, None, Some(input))
                .map_err(works_refusal)?;
            let mut v = quote_view(&quote, n);
            v["ok"] = json!(true);
            Ok(v)
        })())
    }

    /// MET1d-2 「建設する」 of a blast furnace (with the stove if chosen).
    #[func]
    #[allow(clippy::too_many_arguments)] // The form's inputs.
    fn build_furnace_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        x_m: i64,
        z_m: i64,
        t_per_day: f64,
        fuel: GString,
        limestone_t_per_t: f64,
        stove: bool,
        blast_c: i64,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| {
            let n = region_arg(region)?;
            let grams = grams_arg(t_per_day)?;
            let at = position_arg(x_m, z_m)?;
            let input = furnace_arg(&fuel, limestone_t_per_t, stove, blast_c)?;
            self.mine_command(world, |planet| {
                let id = planet
                    .build_works(n, WorksKind::BlastFurnace, at, grams, None, Some(input))
                    .map_err(works_refusal)?;
                let state = planet.region(n).map_err(crate::planet_view::refusal)?;
                let industry = state.industry();
                Ok(json!({"works_id": id, "region": n,
                    "works": works_view(&industry.works()[&id], industry, state.region(),
                        WorksSettings::bundled().map_err(err)?)}))
            })
        })())
    }

    /// MET1d-2: a furnace's fuel, limestone and (with a stove) blast
    /// temperature, from the next day (「次の日から新しい量で動かします。」).
    #[func]
    fn set_furnace_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        works_id: i64,
        fuel: GString,
        limestone_t_per_t: f64,
        blast_c: i64,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| {
            let n = region_arg(region)?;
            let id = id_arg(works_id)?;
            let input = furnace_arg(&fuel, limestone_t_per_t, blast_c >= 0, blast_c)?;
            self.mine_command(world, |planet| {
                planet
                    .set_furnace(n, id, input.fuel, input.limestone_kg_per_t, input.blast_c)
                    .map_err(works_refusal)?;
                Ok(json!({"works_id": id, "region": n}))
            })
        })())
    }

    /// MET1d-2 「熱風炉をつける」 on a built furnace: `silver` paid (ledger
    /// original 「建設」).
    #[func]
    fn add_stove_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        works_id: i64,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| {
            let n = region_arg(region)?;
            let id = id_arg(works_id)?;
            self.mine_command(world, |planet| {
                let silver = planet.add_stove(n, id).map_err(works_refusal)?;
                let blast = WorksSettings::bundled()
                    .map_err(err)?
                    .furnace
                    .default_hot_blast_c;
                Ok(json!({"works_id": id, "region": n, "silver": silver, "blast_c": blast}))
            })
        })())
    }

    /// MET1d-2 「市場で売る」 of the region's pig iron: the quote (all of it,
    /// by weight). Read only.
    #[func]
    fn quote_pig_iron_in(&self, world: Gd<WorldSession>, region: i64) -> VarDictionary {
        works_response((|| {
            let n = region_arg(region)?;
            let planet = self.assembled(&world)?;
            let quote = planet.quote_pig_iron(n).map_err(works_refusal)?;
            // MET1d-3: the freight from where the pig iron lies to the city.
            let freight = planet.pig_iron_sale_freight(n).map_err(works_refusal)?;
            Ok(
                json!({"ok": true, "region": n, "mass_kg": quote.mass_kg.value,
                "amount": quote.amount, "freight_silver": freight,
                "price_per_kg": quote.base_price_per_kg * quote.demand_price_coefficient}),
            )
        })())
    }

    /// ECON5 「売る」の見積り: the merchant's offer for the raw good at
    /// `source` (`item:<item>`, `depot:<cargo>` or `lot:<key>`). Read only.
    #[func]
    fn quote_raw_in(&self, world: Gd<WorldSession>, region: i64, source: GString) -> VarDictionary {
        works_response((|| {
            let n = region_arg(region)?;
            let source = raw_source_arg(&source)?;
            let planet = self.assembled(&world)?;
            let quote = planet.quote_raw(n, &source).map_err(works_refusal)?;
            Ok(raw_quote_view(n, &quote))
        })())
    }

    /// The merchant's price of wood and the freight to the city from a point,
    /// silver per kg (`freight_per_kg` null: no road). Read only.
    #[func]
    fn wood_sale_from_in(
        &self,
        world: Gd<WorldSession>,
        region: i64,
        x_m: i64,
        z_m: i64,
    ) -> VarDictionary {
        works_response((|| {
            let n = region_arg(region)?;
            let at = position_arg(x_m, z_m)?;
            let planet = self.assembled(&world)?;
            let (price, freight) = planet
                .wood_price_and_freight(n, at)
                .map_err(works_refusal)?;
            Ok(json!({"ok": true, "price_per_kg": price, "freight_per_kg": freight}))
        })())
    }

    /// ECON5: sell it to the city's merchant (paid on arrival).
    #[func]
    fn sell_raw_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        source: GString,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| {
            let n = region_arg(region)?;
            let source = raw_source_arg(&source)?;
            self.mine_command(world, |planet| {
                let quote = planet.sell_raw(n, &source).map_err(works_refusal)?;
                Ok(raw_quote_view(n, &quote))
            })
        })())
    }

    /// MET1d-2: sell the region's pig iron at its city (paid on arrival).
    #[func]
    fn sell_pig_iron_in(&mut self, world: Gd<WorldSession>, region: i64) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| {
            let n = region_arg(region)?;
            self.mine_command(world, |planet| {
                let sale = planet.sell_pig_iron(n).map_err(works_refusal)?;
                Ok(json!({"region": n, "mass_kg": sale.quote.mass_kg.value,
                    "amount": sale.quote.amount, "settlement_day": sale.settlement_day}))
            })
        })())
    }
}

#[godot_api(secondary)]
impl EconomySession {
    /// CER1d 「施設を建てる」の見積り of a glassworks: batch `t_per_day`, its
    /// parts per tonne (sand, soda ash, limestone, cullet) and `fuel`
    /// (`coal`, `charcoal`, `wood`). Read only.
    #[func]
    #[allow(clippy::too_many_arguments)] // The form's inputs.
    fn quote_glassworks_in(
        &self,
        world: Gd<WorldSession>,
        region: i64,
        x_m: i64,
        z_m: i64,
        t_per_day: f64,
        sand: f64,
        soda_ash: f64,
        limestone: f64,
        cullet: f64,
        fuel: GString,
    ) -> VarDictionary {
        works_response((|| {
            let n = region_arg(region)?;
            let grams = grams_arg(t_per_day)?;
            let at = position_arg(x_m, z_m)?;
            let input = glass_arg(sand, soda_ash, limestone, cullet, &fuel)?;
            let planet = self.assembled(&world)?;
            let quote = planet
                .quote_kiln_works(
                    n,
                    WorksKind::Glassworks,
                    at,
                    grams,
                    None,
                    None,
                    Some(KilnForm::Glass(input)),
                )
                .map_err(works_refusal)?;
            let mut v = quote_view(&quote, n);
            v["ok"] = json!(true);
            Ok(v)
        })())
    }

    /// CER1d 「建設する」 of a glassworks (the crucible furnace).
    #[func]
    #[allow(clippy::too_many_arguments)] // The form's inputs.
    fn build_glassworks_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        x_m: i64,
        z_m: i64,
        t_per_day: f64,
        sand: f64,
        soda_ash: f64,
        limestone: f64,
        cullet: f64,
        fuel: GString,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| {
            let n = region_arg(region)?;
            let grams = grams_arg(t_per_day)?;
            let at = position_arg(x_m, z_m)?;
            let input = glass_arg(sand, soda_ash, limestone, cullet, &fuel)?;
            self.mine_command(world, |planet| {
                let id = planet
                    .build_kiln_works(
                        n,
                        WorksKind::Glassworks,
                        at,
                        grams,
                        None,
                        None,
                        Some(KilnForm::Glass(input)),
                    )
                    .map_err(works_refusal)?;
                let state = planet.region(n).map_err(crate::planet_view::refusal)?;
                let industry = state.industry();
                Ok(json!({"works_id": id, "region": n,
                    "works": works_view(&industry.works()[&id], industry, state.region(),
                        WorksSettings::bundled().map_err(err)?)}))
            })
        })())
    }

    /// CER1d 「施設を建てる」の見積り of a lime kiln: limestone `t_per_day` and
    /// `fuel`. Read only.
    #[func]
    fn quote_lime_kiln_in(
        &self,
        world: Gd<WorldSession>,
        region: i64,
        x_m: i64,
        z_m: i64,
        t_per_day: f64,
        fuel: GString,
    ) -> VarDictionary {
        works_response((|| {
            let n = region_arg(region)?;
            let grams = grams_arg(t_per_day)?;
            let at = position_arg(x_m, z_m)?;
            let fuel = kiln_fuel_arg(&fuel)?;
            let planet = self.assembled(&world)?;
            let quote = planet
                .quote_kiln_works(
                    n,
                    WorksKind::LimeKiln,
                    at,
                    grams,
                    None,
                    None,
                    Some(KilnForm::Lime(fuel)),
                )
                .map_err(works_refusal)?;
            let mut v = quote_view(&quote, n);
            v["ok"] = json!(true);
            Ok(v)
        })())
    }

    /// CER1d 「建設する」 of a lime kiln.
    #[func]
    fn build_lime_kiln_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        x_m: i64,
        z_m: i64,
        t_per_day: f64,
        fuel: GString,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| {
            let n = region_arg(region)?;
            let grams = grams_arg(t_per_day)?;
            let at = position_arg(x_m, z_m)?;
            let fuel = kiln_fuel_arg(&fuel)?;
            self.mine_command(world, |planet| {
                let id = planet
                    .build_kiln_works(
                        n,
                        WorksKind::LimeKiln,
                        at,
                        grams,
                        None,
                        None,
                        Some(KilnForm::Lime(fuel)),
                    )
                    .map_err(works_refusal)?;
                let state = planet.region(n).map_err(crate::planet_view::refusal)?;
                let industry = state.industry();
                Ok(json!({"works_id": id, "region": n,
                    "works": works_view(&industry.works()[&id], industry, state.region(),
                        WorksSettings::bundled().map_err(err)?)}))
            })
        })())
    }

    /// CER1d: a glassworks' batch and fuel, from the next day
    /// (「次の日から新しい量で動かします。」).
    #[func]
    #[allow(clippy::too_many_arguments)] // The form's inputs.
    fn set_glassworks_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        works_id: i64,
        sand: f64,
        soda_ash: f64,
        limestone: f64,
        cullet: f64,
        fuel: GString,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| {
            let n = region_arg(region)?;
            let id = id_arg(works_id)?;
            let input = glass_arg(sand, soda_ash, limestone, cullet, &fuel)?;
            self.mine_command(world, |planet| {
                planet.set_glassworks(n, id, input).map_err(works_refusal)?;
                Ok(json!({"works_id": id, "region": n}))
            })
        })())
    }

    /// GEO1d-5 「施設を建てる」の見積り of a porcelain kiln: body `t_per_day`, its
    /// parts (tonnes per tonne of body), the kiln's temperature (C) and hold
    /// (hours) and `fuel`. Read only.
    #[func]
    #[allow(clippy::too_many_arguments)] // The form's inputs.
    fn quote_porcelain_kiln_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        x_m: i64,
        z_m: i64,
        t_per_day: f64,
        kaolin: f64,
        sand: f64,
        feldspar_ore: f64,
        kiln_c: f64,
        hold_hours: f64,
        fuel: GString,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| {
            let n = region_arg(region)?;
            let grams = grams_arg(t_per_day)?;
            let at = position_arg(x_m, z_m)?;
            let input = porcelain_arg(
                kaolin,
                sand,
                feldspar_ore,
                kiln_c,
                hold_hours,
                &fuel.to_string(),
            )?;
            let planet = self.assembled(&world)?;
            let quote = planet
                .quote_kiln_works(
                    n,
                    WorksKind::PorcelainKiln,
                    at,
                    grams,
                    None,
                    None,
                    Some(KilnForm::Porcelain(input)),
                )
                .map_err(works_refusal)?;
            let mut v = quote_view(&quote, n);
            v["ok"] = json!(true);
            Ok(v)
        })())
    }

    /// GEO1d-5 「建設する」 of a porcelain kiln.
    #[func]
    #[allow(clippy::too_many_arguments)] // The form's inputs.
    fn build_porcelain_kiln_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        x_m: i64,
        z_m: i64,
        t_per_day: f64,
        kaolin: f64,
        sand: f64,
        feldspar_ore: f64,
        kiln_c: f64,
        hold_hours: f64,
        fuel: GString,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| {
            let n = region_arg(region)?;
            let grams = grams_arg(t_per_day)?;
            let at = position_arg(x_m, z_m)?;
            let input = porcelain_arg(
                kaolin,
                sand,
                feldspar_ore,
                kiln_c,
                hold_hours,
                &fuel.to_string(),
            )?;
            self.mine_command(world, |planet| {
                let id = planet
                    .build_kiln_works(
                        n,
                        WorksKind::PorcelainKiln,
                        at,
                        grams,
                        None,
                        None,
                        Some(KilnForm::Porcelain(input)),
                    )
                    .map_err(works_refusal)?;
                let state = planet.region(n).map_err(crate::planet_view::refusal)?;
                let industry = state.industry();
                Ok(json!({"works_id": id, "region": n,
                    "works": works_view(&industry.works()[&id], industry, state.region(),
                        WorksSettings::bundled().map_err(err)?)}))
            })
        })())
    }

    /// GEO1d-5: a porcelain kiln's body, firing and fuel, from the next day.
    #[func]
    #[allow(clippy::too_many_arguments)] // The form's inputs.
    fn set_porcelain_kiln_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        works_id: i64,
        kaolin: f64,
        sand: f64,
        feldspar_ore: f64,
        kiln_c: f64,
        hold_hours: f64,
        fuel: GString,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| {
            let n = region_arg(region)?;
            let id = id_arg(works_id)?;
            let input = porcelain_arg(
                kaolin,
                sand,
                feldspar_ore,
                kiln_c,
                hold_hours,
                &fuel.to_string(),
            )?;
            self.mine_command(world, |planet| {
                planet
                    .set_porcelain_kiln(n, id, input)
                    .map_err(works_refusal)?;
                Ok(json!({"works_id": id, "region": n}))
            })
        })())
    }

    /// CER1d: a lime kiln's fuel, from the next day.
    #[func]
    fn set_lime_kiln_fuel_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        works_id: i64,
        fuel: GString,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| {
            let n = region_arg(region)?;
            let id = id_arg(works_id)?;
            let fuel = kiln_fuel_arg(&fuel)?;
            self.mine_command(world, |planet| {
                planet
                    .set_lime_kiln_fuel(n, id, fuel)
                    .map_err(works_refusal)?;
                Ok(json!({"works_id": id, "region": n}))
            })
        })())
    }

    /// CER1d 「蓄熱式の窯にする」 on a built glassworks: `silver` paid (ledger
    /// original 「建設」).
    #[func]
    fn make_regenerative_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        works_id: i64,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| {
            let n = region_arg(region)?;
            let id = id_arg(works_id)?;
            self.mine_command(world, |planet| {
                let silver = planet.make_regenerative(n, id).map_err(works_refusal)?;
                Ok(json!({"works_id": id, "region": n, "silver": silver}))
            })
        })())
    }

    /// FAT1e 「グリセリンの回収を付ける」 on a soap works: `silver` paid.
    #[func]
    fn add_glycerin_recovery_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        works_id: i64,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| {
            let n = region_arg(region)?;
            let id = id_arg(works_id)?;
            self.mine_command(world, |planet| {
                let silver = planet.add_glycerin_recovery(n, id).map_err(works_refusal)?;
                Ok(json!({"works_id": id, "region": n, "silver": silver}))
            })
        })())
    }

    /// CER1d 「市場で売る」 of the region's glass or quicklime (`ware`:
    /// `glass`, `lime`): the quote (all of it, by weight; glass with its
    /// grade coefficient). Read only.
    #[func]
    fn quote_ware_in(&self, world: Gd<WorldSession>, region: i64, ware: GString) -> VarDictionary {
        works_response((|| {
            let n = region_arg(region)?;
            let ware = ware_arg(&ware)?;
            let planet = self.assembled(&world)?;
            let quote = planet.quote_ware(n, ware).map_err(works_refusal)?;
            let freight = planet.ware_sale_freight(n, ware).map_err(works_refusal)?;
            let mut v = json!({"ok": true, "region": n, "ware": ware.code(),
                "mass_kg": quote.mass_kg.value, "amount": quote.amount,
                "freight_silver": freight,
                "quality_coefficient": quote.quality_coefficient,
                "price_per_kg": quote.base_price_per_kg * quote.demand_price_coefficient
                    * quote.quality_coefficient});
            // FAT1e: crude glycerin is shown by its own mass; its price comes
            // from the buyer's own measure of what is in it, which the
            // player has not analysed (the laboratory's analysis is later).
            if ware == chemifacta_economy::Ware::Glycerin {
                let state = planet.region(n).map_err(crate::planet_view::refusal)?;
                let crude_kg = state
                    .industry()
                    .works_item_kg(works::GLYCERIN)
                    .map_err(err)?;
                v["mass_kg"] = json!(crude_kg);
                v["price_per_kg"] = json!(quote.amount as f64 / crude_kg);
            }
            // ELEC2d.1: bleaching powder's strength, which sets its quality.
            if ware == chemifacta_economy::Ware::BleachingPowder {
                let state = planet.region(n).map_err(crate::planet_view::refusal)?;
                let grades = state.industry().bleach_grades().map_err(err)?;
                v["available_chlorine_percent"] = json!(
                    grades
                        .get(chemifacta_economy::AVAILABLE_CHLORINE)
                        .map(|f| f * 100.0)
                );
            }
            Ok(v)
        })())
    }

    /// CER1d: sell the region's glass or quicklime at its city (paid on
    /// arrival; the freight is booked out of the receipt).
    #[func]
    fn sell_ware_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        ware: GString,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| {
            let n = region_arg(region)?;
            let ware = ware_arg(&ware)?;
            self.mine_command(world, |planet| {
                match planet.sell_ware(n, ware).map_err(works_refusal) {
                    Ok(sale) => Ok(json!({
                        "region": n,
                        "ware": ware.code(),
                        "mass_kg": sale.quote.mass_kg.value,
                        "amount": sale.quote.amount,
                        "settlement_day": sale.settlement_day,
                        // FERM2-4: 1 when the sugar met the standard.
                        "quality_coefficient": sale.quote.quality_coefficient,
                    })),
                    Err(e) => Err(e),
                }
            })
        })())
    }

    /// ACID2d-1: quote building a superphosphate works (feed = phosphate_rock | bone_ash,
    /// curing_days = 1..=365, rate = 0.1..=36 t/day).
    #[func]
    #[allow(clippy::too_many_arguments)]
    fn quote_superphosphate_works_in(
        &self,
        world: Gd<WorldSession>,
        region: i64,
        x_m: i64,
        z_m: i64,
        t_per_day: f64,
        feed: GString,
        curing_days: i64,
    ) -> VarDictionary {
        works_response((|| {
            let n = region_arg(region)?;
            let grams = grams_arg(t_per_day)?;
            let at = position_arg(x_m, z_m)?;
            let input = superphosphate_arg(&feed, curing_days)?;
            let planet = self.assembled(&world)?;
            let quote = planet
                .quote_superphosphate_works(n, at, grams, input)
                .map_err(works_refusal)?;
            let mut v = quote_view(&quote, n);
            v["ok"] = json!(true);
            Ok(v)
        })())
    }

    /// ACID2d-1 「建設する」 of a superphosphate works.
    #[func]
    #[allow(clippy::too_many_arguments)]
    fn build_superphosphate_works_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        x_m: i64,
        z_m: i64,
        t_per_day: f64,
        feed: GString,
        curing_days: i64,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| {
            let n = region_arg(region)?;
            let grams = grams_arg(t_per_day)?;
            let at = position_arg(x_m, z_m)?;
            let input = superphosphate_arg(&feed, curing_days)?;
            self.mine_command(world, |planet| {
                let id = planet
                    .build_superphosphate_works(n, at, grams, input)
                    .map_err(works_refusal)?;
                let state = planet.region(n).map_err(crate::planet_view::refusal)?;
                let industry = state.industry();
                Ok(json!({
                    "works_id": id,
                    "region": n,
                    "works": works_view(
                        &industry.works()[&id],
                        industry,
                        state.region(),
                        WorksSettings::bundled().map_err(err)?,
                    ),
                }))
            })
        })())
    }

    /// ACID2d-1: change a superphosphate works' feed or curing days (for new batches).
    #[func]
    fn set_superphosphate_works_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        works_id: i64,
        feed: GString,
        curing_days: i64,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| {
            let n = region_arg(region)?;
            let id = id_arg(works_id)?;
            let input = superphosphate_arg(&feed, curing_days)?;
            self.mine_command(world, |planet| {
                planet
                    .set_superphosphate_works(n, id, input)
                    .map_err(works_refusal)?;
                Ok(json!({"works_id": id, "region": n}))
            })
        })())
    }

    /// ACID2d-1 / ACID2d-2: quote selling region `region`'s warehouse fertilizer (`superphosphate` or `ammonium_sulfate`).
    #[func]
    fn quote_fertilizer_item_in(
        &self,
        world: Gd<WorldSession>,
        region: i64,
        fertilizer: Variant,
        item: GString,
    ) -> VarDictionary {
        works_response((|| {
            let n = region_arg(region)?;
            let item_str = item.to_string();
            let planet = self.assembled(&world)?;
            let quote = planet
                .quote_fertilizer_for(n, &item_str)
                .map_err(works_refusal)?;
            let freight = planet
                .fertilizer_sale_freight_for(n, &item_str)
                .map_err(works_refusal)?;
            let warehouse_key = format!("works:{item_str}");
            let assay = fertilizer
                .try_to::<Gd<crate::fertilizer_session::FertilizerSession>>()
                .ok()
                .and_then(|fs| fs.bind().warehouse_assay_for(n, &warehouse_key));
            Ok(json!({
                "ok": true,
                "region": n,
                "item": item_str,
                "mass_kg": quote.total_mass_kg,
                "amount": quote.silver,
                "price_per_kg": quote.effective_price_per_kg,
                "freight_silver": freight,
                "analyzed": assay.is_some(),
                "n_percent": assay.as_ref().and_then(|a| a.n_percent),
                "p2o5_percent": assay.as_ref().and_then(|a| a.p2o5_percent),
                "p2o5_mode": assay.as_ref().and_then(|a| a.p2o5_mode.clone()),
                "k2o_percent": assay.as_ref().and_then(|a| a.k2o_percent),
            }))
        })())
    }

    /// ACID2d-1 / ACID2d-2: sell region `region`'s warehouse fertilizer (`superphosphate` or `ammonium_sulfate`).
    #[func]
    fn sell_fertilizer_item_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        item: GString,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| {
            let n = region_arg(region)?;
            let item_str = item.to_string();
            self.mine_command(world, |planet| {
                let sale = planet
                    .sell_fertilizer_for(n, &item_str)
                    .map_err(works_refusal)?;
                Ok(json!({
                    "region": n,
                    "item": item_str,
                    "mass_kg": sale.quote.mass_kg.value,
                    "amount": sale.quote.amount,
                }))
            })
        })())
    }

    /// ACID2d-1 「市場で売る」 of the region's cured superphosphate: market valuation
    /// plus the latest bench assay of a sample taken from that warehouse item, if any.
    #[func]
    fn quote_fertilizer_in(
        &self,
        world: Gd<WorldSession>,
        region: i64,
        fertilizer: Variant,
    ) -> VarDictionary {
        works_response((|| {
            let n = region_arg(region)?;
            let planet = self.assembled(&world)?;
            let quote = planet.quote_fertilizer(n).map_err(works_refusal)?;
            let freight = planet.fertilizer_sale_freight(n).map_err(works_refusal)?;
            let assay = fertilizer
                .try_to::<Gd<crate::fertilizer_session::FertilizerSession>>()
                .ok()
                .and_then(|fs| fs.bind().warehouse_assay_for(n, "works:superphosphate"));
            Ok(json!({
                "ok": true,
                "region": n,
                "mass_kg": quote.total_mass_kg,
                "amount": quote.silver,
                "freight_silver": freight,
                "price_per_kg": quote.effective_price_per_kg,
                "analyzed": assay.is_some(),
                "n_percent": assay.as_ref().and_then(|a| a.n_percent),
                "p2o5_percent": assay.as_ref().and_then(|a| a.p2o5_percent),
                "p2o5_mode": assay.as_ref().and_then(|a| a.p2o5_mode.clone()),
                "k2o_percent": assay.as_ref().and_then(|a| a.k2o_percent),
            }))
        })())
    }

    /// ACID2d-1: sell the region's cured superphosphate at its city market.
    #[func]
    fn sell_fertilizer_in(&mut self, world: Gd<WorldSession>, region: i64) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| {
            let n = region_arg(region)?;
            self.mine_command(world, |planet| {
                let sale = planet.sell_fertilizer(n).map_err(works_refusal)?;
                Ok(json!({
                    "region": n,
                    "mass_kg": sale.quote.mass_kg.value,
                    "amount": sale.quote.amount,
                    "settlement_day": sale.settlement_day,
                }))
            })
        })())
    }

    /// ACID2d-1: set a region's standing daily feedstock purchase order
    /// (`phosphate_rock` at port R2, `bone_ash` at any urban city market).
    #[func]
    fn set_fertilizer_feed_order_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        feedstock: GString,
        kg_per_day: f64,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| {
            let n = region_arg(region)?;
            let feed = FertilizerFeedstock::from_code(&feedstock.to_string())
                .ok_or_else(|| MineRefusal::Code(json!({"code": "invalid_superphosphate"})))?;
            self.mine_command(world, |planet| {
                planet
                    .set_fertilizer_feed_order(n, feed, kg_per_day)
                    .map_err(works_refusal)?;
                Ok(json!({
                    "region": n,
                    "feedstock": feed.code(),
                    "kg_per_day": kg_per_day,
                }))
            })
        })())
    }
}

fn superphosphate_arg(
    feed: &GString,
    curing_days: i64,
) -> Result<SuperphosphateInput, MineRefusal> {
    let feed = FertilizerFeedstock::from_code(&feed.to_string())
        .ok_or_else(|| MineRefusal::Code(json!({"code": "invalid_superphosphate"})))?;
    let curing_days = u64::try_from(curing_days)
        .map_err(|_| MineRefusal::Code(json!({"code": "invalid_superphosphate"})))?;
    Ok(SuperphosphateInput { feed, curing_days })
}

fn fertilizer_view(economy: &chemifacta_economy::Economy, n: RegionNumber) -> Value {
    match economy.fertilizer_view(n) {
        Ok(Some(v)) => {
            let names = ["n", "p2o5", "k2o"];
            let mut weighted: Vec<(&str, f64, usize)> = v
                .soil_weights
                .iter()
                .enumerate()
                .filter(|&(_, &w)| w > 1.0)
                .map(|(i, &w)| (names[i], w, i))
                .collect();
            weighted.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.2.cmp(&b.2)));
            let deficient: Vec<&str> = weighted.into_iter().map(|(c, _, _)| c).collect();
            let nutrients: Vec<Value> = v
                .nutrients
                .iter()
                .map(|nv| {
                    json!({
                        "nutrient": nv.nutrient.code(),
                        "reference_price_per_kg": nv.reference_price_per_kg,
                        "marginal_price_per_kg": nv.marginal_price_per_kg,
                        "demand_kg_per_day": nv.demand_kg_per_day,
                        "daily_cap_kg": nv.daily_cap_kg,
                        "supplied_today_kg": nv.supplied_today_kg,
                        "supplied_previous_day_kg": nv.supplied_previous_day_kg,
                        "incumbent_supply_previous_day_kg": nv.incumbent_supply_previous_day_kg,
                        "incumbent_utilization_previous_day": nv.incumbent_utilization_previous_day,
                        "incumbent_capacity_kg": nv.incumbent_capacity_kg,
                        "consumed_kg": nv.consumed_kg,
                    })
                })
                .collect();
            json!({
                "started": v.started,
                "population": v.population,
                "soil_weights": v.soil_weights,
                "deficient": deficient,
                "arable_ha_per_person": v.arable_ha_per_person,
                "arable_ha": v.arable_ha,
                "nutrients": nutrients,
                "phosphate_rock_port": v.phosphate_rock_port,
                "phosphate_rock_price_per_kg": v.phosphate_rock_price_per_kg,
                "phosphate_rock_annual_cap_kg": v.phosphate_rock_annual_cap_kg,
                "phosphate_rock_annual_cap_t": v.phosphate_rock_annual_cap_kg / 1000.0,
                "phosphate_rock_available_kg": v.phosphate_rock_available_kg,
                "phosphate_rock_available_t": v.phosphate_rock_available_kg / 1000.0,
                "phosphate_rock_order_kg_per_day": v.phosphate_rock_order_kg_per_day,
                "phosphate_rock_order_t_per_day": v.phosphate_rock_order_kg_per_day / 1000.0,
                "bone_ash_price_per_kg": v.bone_ash_price_per_kg,
                "bone_ash_annual_cap_kg": v.bone_ash_annual_cap_kg,
                "bone_ash_annual_cap_t": v.bone_ash_annual_cap_kg / 1000.0,
                "bone_ash_available_kg": v.bone_ash_available_kg,
                "bone_ash_available_t": v.bone_ash_available_kg / 1000.0,
                "bone_ash_order_kg_per_day": v.bone_ash_order_kg_per_day,
                "bone_ash_order_t_per_day": v.bone_ash_order_kg_per_day / 1000.0,
            })
        }
        _ => Value::Null,
    }
}

/// MET1d-3: the iron comparison's conditions from the screen
/// (`{"fuel": "charcoal"|"coke", "limestone_t_per_t": t, "blast_c": C}`).
fn iron_conditions(json_text: &str) -> Result<chemifacta_planet::IronConditions, String> {
    let v: Value = serde_json::from_str(json_text).map_err(err)?;
    let fuel = v["fuel"]
        .as_str()
        .and_then(works::FurnaceFuel::from_code)
        .ok_or_else(|| err("fuel"))?;
    let limestone = v["limestone_t_per_t"]
        .as_f64()
        .ok_or_else(|| err("limestone"))?;
    let blast = v["blast_c"].as_f64().ok_or_else(|| err("blast"))?;
    if !(limestone.is_finite() && limestone >= 0.0 && blast.is_finite() && blast >= 0.0) {
        return Err(err("iron conditions"));
    }
    Ok(chemifacta_planet::IronConditions {
        fuel,
        limestone_kg_per_t: (limestone * 1000.0).round() as u32,
        hot_blast_c: blast.round() as u32,
    })
}

fn iron_stage_view(stage: &chemifacta_planet::IronStage) -> Value {
    let sites: Vec<Value> = stage
        .sites
        .iter()
        .map(|s| match &s.estimate {
            None => json!({"candidate_id": s.site.0, "x_m": s.position.x_m, "z_m": s.position.z_m,
                "unestimated": true}),
            Some(e) => {
                let group = |prefix: &str| -> f64 {
                    e.costs
                        .iter()
                        .filter(|(k, _)| k.split(':').next() == Some(prefix))
                        .map(|(_, v)| *v)
                        .sum()
                };
                json!({"candidate_id": s.site.0, "x_m": s.position.x_m, "z_m": s.position.z_m,
                    "unestimated": false,
                    "total_cost_per_t": e.total_cost_per_t,
                    "costs": e.costs,
                    // The breakdown's rows (the existing names, design 3).
                    "iron_groups": {
                        "raw": group("raw"), "fuel": group("fuel"), "waste": group("waste"),
                        "transport": group("transport"), "wages": group("wages"),
                        "upkeep": group("upkeep"), "capital": group("capital"),
                    },
                    "slag_t_per_t": e.slag_t_per_t,
                    "fuel_t_per_t": e.fuel_t_per_t,
                    "ore_t_per_t": e.ore_t_per_t,
                    "limestone_t_per_t": e.limestone_t_per_t,
                    "pig_iron_t_per_day": e.pig_iron_t_per_day,
                    "charge_share": e.charge_share,
                    "slag_flows": e.slag_flows,
                    "transport": e.legs.iter().map(|l| json!({
                        "material": l.material, "kg_per_t": l.kg_per_t,
                        "distance_km": l.km, "cost_per_t": l.cost_per_t,
                        "source_region": l.source.region,
                        "source_x_m": l.source.position.x_m, "source_z_m": l.source.position.z_m,
                    })).collect::<Vec<_>>(),
                })
            }
        })
        .collect();
    json!({"blast_c": stage.blast_c, "stove": stage.stove, "sites": sites})
}

#[godot_api(secondary)]
impl EconomySession {
    /// MET1d-3 (decision 3): the ironmaking location comparison of region
    /// `region` off the main thread (UI3): returns a `ticket` for
    /// `poll_quote`. `metallurgy` (may be null) gives the woods the
    /// laboratory retort carbonized.
    #[func]
    fn start_compare_iron_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        conditions_json: GString,
        lab_samples: PackedStringArray,
    ) -> VarDictionary {
        let job = (|| -> Result<super::background::Job, String> {
            let n = region_arg(region)?;
            let conditions = iron_conditions(&conditions_json.to_string())?;
            let lab: std::collections::BTreeSet<String> = lab_samples
                .as_slice()
                .iter()
                .map(|s| s.to_string())
                .collect();
            let planet = self.assembled(&world)?;
            Ok(Box::new(move || {
                let c = planet
                    .compare_iron_sites(n, conditions, &lab)
                    .map_err(planet_error)?;
                let settings = WorksSettings::bundled().map_err(err)?;
                Ok(json!({
                    "ok": true,
                    "region": n,
                    "limits": furnace_limits(settings),
                    "route": format!("iron_{}", c.fuel.code()),
                    "unestimated": c.unestimated,
                    "before": iron_stage_view(&c.before),
                    "after": iron_stage_view(&c.after),
                }))
            }))
        })();
        let work = match job {
            Ok(job) => crate::background::Background::spawn("iron", job),
            Err(e) => Ok(crate::background::Background::ready(Err(e))),
        };
        match work {
            Ok(work) => dictionary(json!({"ok": true, "ticket": self.quotes.insert(work)})),
            Err(e) => response(Err(e)),
        }
    }
}

/// CER1d: a stage of the glass or lime comparison, in the iron comparison's
/// form (the screen's iron rendering), with the product's haul to the city
/// as an outgoing leg.
fn kiln_stage_view(stage: &chemifacta_planet::KilnStage) -> Value {
    let sites: Vec<Value> = stage
        .sites
        .iter()
        .map(|s| match &s.estimate {
            None => json!({"candidate_id": s.site.0, "x_m": s.position.x_m, "z_m": s.position.z_m,
                "unestimated": true}),
            Some(e) => {
                let group = |prefix: &str| -> f64 {
                    e.costs
                        .iter()
                        .filter(|(k, _)| k.split(':').next() == Some(prefix))
                        .map(|(_, v)| *v)
                        .sum()
                };
                json!({"candidate_id": s.site.0, "x_m": s.position.x_m, "z_m": s.position.z_m,
                    "unestimated": false,
                    "total_cost_per_t": e.total_cost_per_t,
                    "costs": e.costs,
                    "iron_groups": {
                        "raw": group("raw"), "fuel": group("fuel"), "waste": group("waste"),
                        "transport": group("transport"), "wages": group("wages"),
                        "upkeep": group("upkeep"), "capital": group("capital"),
                    },
                    "fuel": e.fuel.code(),
                    "fuel_t_per_t": e.fuel_t_per_t,
                    "product_t_per_day": e.product_t_per_day,
                    "transport": e.legs.iter().map(|l| json!({
                        "material": l.material, "kg_per_t": l.kg_per_t,
                        "distance_km": l.km, "cost_per_t": l.cost_per_t,
                        "outgoing": l.outgoing,
                        "source_region": l.source.region,
                        "source_x_m": l.source.position.x_m, "source_z_m": l.source.position.z_m,
                    })).collect::<Vec<_>>(),
                })
            }
        })
        .collect();
    json!({"furnace": stage.furnace.map(|f| f.code()), "sites": sites})
}

#[godot_api(secondary)]
impl EconomySession {
    /// CER1d (decision 3): the glassworks' (`product` `glass`) or lime
    /// kiln's (`lime`) location comparison of region `region` off the main
    /// thread (UI3): returns a `ticket` for `poll_quote`. `lab_samples` gives
    /// the woods the laboratory retort carbonized.
    #[func]
    fn start_compare_kiln_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        product: GString,
        lab_samples: PackedStringArray,
    ) -> VarDictionary {
        let job = (|| -> Result<super::background::Job, String> {
            let n = region_arg(region)?;
            let product = chemifacta_planet::KilnProduct::from_code(&product.to_string())
                .ok_or_else(|| err("kiln product"))?;
            let lab: std::collections::BTreeSet<String> = lab_samples
                .as_slice()
                .iter()
                .map(|s| s.to_string())
                .collect();
            let planet = self.assembled(&world)?;
            Ok(Box::new(move || {
                let c = planet
                    .compare_kiln_sites(n, product, &lab)
                    .map_err(planet_error)?;
                Ok(json!({
                    "ok": true,
                    "region": n,
                    "route": c.product.code(),
                    "unestimated": c.unestimated,
                    "before": kiln_stage_view(&c.before),
                    "after": kiln_stage_view(&c.after),
                }))
            }))
        })();
        let work = match job {
            Ok(job) => crate::background::Background::spawn("kiln", job),
            Err(e) => Ok(crate::background::Background::ready(Err(e))),
        };
        match work {
            Ok(work) => dictionary(json!({"ok": true, "ticket": self.quotes.insert(work)})),
            Err(e) => response(Err(e)),
        }
    }

    /// FAT1d: quote a soap works at (x_m, z_m) of `region`. Read only.
    #[func]
    #[allow(clippy::too_many_arguments)]
    fn quote_soap_works_in(
        &self,
        world: Gd<WorldSession>,
        region: i64,
        x_m: i64,
        z_m: i64,
        batch_fat_t: f64,
        tallow_percent: i64,
        fuel: GString,
    ) -> VarDictionary {
        works_response((|| -> Result<Value, MineRefusal> {
            let n = region_arg(region)?;
            let pos = position_arg(x_m, z_m)?;
            let soap = soap_arg(batch_fat_t, tallow_percent, &fuel)?;
            let planet = self.assembled(&world).map_err(err)?;
            let quote = planet
                .quote_soap_works(n, pos, soap)
                .map_err(works_refusal)?;
            let mut v = quote_view(&quote, n);
            v["ok"] = json!(true);
            Ok(v)
        })())
    }

    /// FAT1d: build a soap works at (x_m, z_m) of `region`.
    #[func]
    #[allow(clippy::too_many_arguments)]
    fn build_soap_works_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        x_m: i64,
        z_m: i64,
        batch_fat_t: f64,
        tallow_percent: i64,
        fuel: GString,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| -> Result<Value, MineRefusal> {
            let n = region_arg(region)?;
            let pos = position_arg(x_m, z_m)?;
            let soap = soap_arg(batch_fat_t, tallow_percent, &fuel)?;
            self.mine_command(world, |planet| {
                let id = planet
                    .build_soap_works(n, pos, soap)
                    .map_err(works_refusal)?;
                let state = planet.region(n).map_err(crate::planet_view::refusal)?;
                let industry = state.industry();
                Ok(json!({
                    "works_id": id,
                    "region": n,
                    "works": works_view(
                        &industry.works()[&id],
                        industry,
                        state.region(),
                        WorksSettings::bundled().map_err(err)?,
                    ),
                }))
            })
        })())
    }

    /// FAT1d: change a soap works' batch size, blend, or fuel (applied from next batch).
    #[func]
    fn set_soapworks_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        works_id: i64,
        batch_fat_t: f64,
        tallow_percent: i64,
        fuel: GString,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| -> Result<Value, MineRefusal> {
            let n = region_arg(region)?;
            let id = id_arg(works_id)?;
            let soap = soap_arg(batch_fat_t, tallow_percent, &fuel)?;
            self.mine_command(world, |planet| {
                planet.set_soapworks(n, id, soap).map_err(works_refusal)?;
                Ok(json!({"works_id": id, "region": n}))
            })
        })())
    }

    /// FAT1d 「泥とかすを処分する（%s 銀）」.
    #[func]
    fn dispose_mud_scum_in(&mut self, world: Gd<WorldSession>, region: i64) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| -> Result<Value, MineRefusal> {
            let n = region_arg(region)?;
            self.mine_command(world, |planet| {
                let silver = planet.dispose_works_mud_scum(n).map_err(works_refusal)?;
                Ok(json!({"region": n, "silver": silver}))
            })
        })())
    }

    /// FAT1d: configure daily feedstock standing purchase rate (t/day; 0 stops).
    #[func]
    fn set_soap_feed_order_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        feedstock: GString,
        tonnes_per_day: f64,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| -> Result<Value, MineRefusal> {
            let n = region_arg(region)?;
            let feed = feedstock_arg(&feedstock)?;
            if !tonnes_per_day.is_finite() || tonnes_per_day < 0.0 || tonnes_per_day >= 1e9 {
                return Err(MineRefusal::Other(Refusal::from(err(
                    "invalid feedstock rate",
                ))));
            }
            let code = feedstock.to_string();
            self.mine_command(world, |planet| {
                planet
                    .set_soap_feed_order(n, feed, tonnes_per_day * 1000.0)
                    .map_err(works_refusal)?;
                Ok(json!({
                    "region": n,
                    "feedstock": code,
                    "tonnes_per_day": tonnes_per_day,
                }))
            })
        })())
    }

    /// FAT1d: quote selling warehouse soap in `region`'s city (hardness gated on analysis). Read only.
    #[func]
    fn quote_soap_sale_in(&self, world: Gd<WorldSession>, region: i64) -> VarDictionary {
        works_response((|| -> Result<Value, MineRefusal> {
            let n = region_arg(region)?;
            let planet = self.assembled(&world).map_err(err)?;
            let analyzed = planet.city_water_analyzed(n).map_err(works_refusal)?;
            let hardness = if analyzed {
                planet
                    .analyzed_city_water_hardness_mg_l(n)
                    .map_err(works_refusal)?
            } else {
                None
            };
            let quote = planet.quote_soap_sale(n).map_err(works_refusal)?;
            let freight = planet.soap_sale_freight(n).map_err(works_refusal)?;
            Ok(json!({
                "ok": true,
                "region": n,
                "mass_kg": quote.kg,
                "active_fraction": quote.active_fraction,
                "mean_soap_kg_per_mol": quote.mean_soap_kg_per_mol,
                "free_alkali_oh_mol_per_kg": quote.free_alkali_oh_mol_per_kg,
                "water_analyzed": analyzed,
                "water_hardness_mg_l": hardness,
                "washes": quote.washes,
                "silver": quote.silver,
                "effective_price_per_kg": quote.effective_price_per_kg,
                "marginal_price_per_kg": quote.marginal_price_per_kg,
                "freight_silver": freight,
            }))
        })())
    }

    /// FAT1d: sell warehouse soap in `region`'s city.
    #[func]
    fn sell_soap_in(&mut self, world: Gd<WorldSession>, region: i64) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| -> Result<Value, MineRefusal> {
            let n = region_arg(region)?;
            self.mine_command(world, |planet| {
                let sale = planet.sell_soap(n).map_err(works_refusal)?;
                Ok(json!({
                    "region": n,
                    "mass_kg": sale.quote.mass_kg.value,
                    "amount": sale.quote.amount,
                    "settlement_day": sale.settlement_day,
                }))
            })
        })())
    }

    /// ACID2d-2 「過リン酸石灰」「硫安」 location comparison off the main thread.
    #[func]
    fn start_compare_fertilizer_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        route: GString,
        lab_samples: PackedStringArray,
        fertilizer: Variant,
    ) -> VarDictionary {
        let job = (|| -> Result<super::background::Job, String> {
            let n = region_arg(region)?;
            let product = chemifacta_planet::FertilizerProduct::from_code(&route.to_string())
                .ok_or_else(|| format!("unknown fertilizer product: {route}"))?;
            let lab: std::collections::BTreeSet<String> = lab_samples
                .as_slice()
                .iter()
                .map(|s| s.to_string())
                .collect();
            let analyzed_feedstocks = fertilizer
                .try_to::<Gd<crate::fertilizer_session::FertilizerSession>>()
                .ok()
                .map(|fs| fs.bind().analyzed_feedstock_keys())
                .unwrap_or_default();
            let planet = self.assembled(&world)?;
            Ok(Box::new(move || {
                let cmp = match product {
                    chemifacta_planet::FertilizerProduct::Superphosphate => planet
                        .compare_superphosphate_sites(n, &analyzed_feedstocks)
                        .map_err(planet_error)?,
                    chemifacta_planet::FertilizerProduct::AmmoniumSulfate => planet
                        .compare_ammonium_sulfate_sites(n, &analyzed_feedstocks, &lab)
                        .map_err(planet_error)?,
                };
                let stage = fertilizer_stage_view(&cmp);
                Ok(json!({
                    "ok": true,
                    "region": n,
                    "route": product.code(),
                    "unestimated": cmp.unestimated,
                    "unestimated_reason": cmp.unestimated_reason.code(),
                    "before": stage.clone(),
                    "after": stage,
                }))
            }))
        })();
        let work = match job {
            Ok(job) => crate::background::Background::spawn("fertilizer", job),
            Err(e) => Ok(crate::background::Background::ready(Err(e))),
        };
        match work {
            Ok(work) => dictionary(json!({"ok": true, "ticket": self.quotes.insert(work)})),
            Err(e) => response(Err(e)),
        }
    }

    /// FAT1d: location comparison for a soap works off the main thread.
    #[func]
    fn start_compare_soap_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        lab_samples: PackedStringArray,
    ) -> VarDictionary {
        let job = (|| -> Result<super::background::Job, String> {
            let n = region_arg(region)?;
            let lab: std::collections::BTreeSet<String> = lab_samples
                .as_slice()
                .iter()
                .map(|s| s.to_string())
                .collect();
            let planet = self.assembled(&world)?;
            Ok(Box::new(move || {
                let c = planet.compare_soap_sites(n, &lab).map_err(planet_error)?;
                let stage = soap_stage_view(&c);
                Ok(json!({
                    "ok": true,
                    "region": n,
                    "route": "soap",
                    "unestimated": c.unestimated,
                    "unestimated_water": c.unestimated_water,
                    "before": stage.clone(),
                    "after": stage,
                }))
            }))
        })();
        let work = match job {
            Ok(job) => crate::background::Background::spawn("soap", job),
            Err(e) => Ok(crate::background::Background::ready(Err(e))),
        };
        match work {
            Ok(work) => dictionary(json!({"ok": true, "ticket": self.quotes.insert(work)})),
            Err(e) => response(Err(e)),
        }
    }
}

fn fertilizer_stage_view(c: &chemifacta_planet::FertilizerComparison) -> Value {
    let sites: Vec<Value> = c
        .sites
        .iter()
        .map(|s| match &s.estimate {
            None => json!({
                "candidate_id": s.site.0,
                "x_m": s.position.x_m,
                "z_m": s.position.z_m,
                "unestimated": true,
            }),
            Some(e) => {
                let group = |prefix: &str| -> f64 {
                    e.costs
                        .iter()
                        .filter(|(k, _)| k.split(':').next() == Some(prefix))
                        .map(|(_, v)| *v)
                        .sum()
                };
                json!({
                    "candidate_id": s.site.0,
                    "x_m": s.position.x_m,
                    "z_m": s.position.z_m,
                    "unestimated": false,
                    "total_cost_per_t": e.total_cost_per_t,
                    "costs": e.costs,
                    "iron_groups": {
                        "raw": group("raw"),
                        "fuel": group("fuel"),
                        "waste": group("waste"),
                        "transport": group("transport"),
                        "wages": group("wages"),
                        "upkeep": group("upkeep"),
                        "capital": group("capital"),
                    },
                    "feedstock": e.feedstock.map(|f| f.code()),
                    "fuel": e.fuel.map(|f| f.code()),
                    "fuel_t_per_t": e.fuel_t_per_t,
                    "product_t_per_day": e.product_t_per_day,
                    "transport": e.legs.iter().map(|l| json!({
                        "material": l.material,
                        "kg_per_t": l.kg_per_t,
                        "distance_km": l.km,
                        "cost_per_t": l.cost_per_t,
                        "outgoing": l.outgoing,
                    })).collect::<Vec<_>>(),
                })
            }
        })
        .collect();
    json!({
        "product": c.product.code(),
        "default_feed_t_per_day": c.default_feed_t_per_day,
        "unestimated": c.unestimated,
        "unestimated_reason": c.unestimated_reason.code(),
        "sites": sites,
    })
}

fn soap_stage_view(c: &chemifacta_planet::SoapComparison) -> Value {
    let sites: Vec<Value> = c
        .sites
        .iter()
        .map(|s| {
            if !s.water_analyzed {
                return json!({
                    "candidate_id": s.site.0,
                    "x_m": s.position.x_m,
                    "z_m": s.position.z_m,
                    "water_analyzed": false,
                    "unestimated": true,
                    "unestimated_water": true,
                });
            }
            match &s.estimate {
                None => json!({
                    "candidate_id": s.site.0,
                    "x_m": s.position.x_m,
                    "z_m": s.position.z_m,
                    "water_analyzed": true,
                    "unestimated": true,
                    "unestimated_water": false,
                }),
                Some(e) => {
                    let group = |prefix: &str| -> f64 {
                        e.costs
                            .iter()
                            .filter(|(k, _)| k.split(':').next() == Some(prefix))
                            .map(|(_, v)| *v)
                            .sum()
                    };
                    json!({
                        "candidate_id": s.site.0,
                        "x_m": s.position.x_m,
                        "z_m": s.position.z_m,
                        "water_analyzed": true,
                        "unestimated": false,
                        "unestimated_water": false,
                        "total_cost_per_t": e.total_cost_per_t,
                        "costs": e.costs,
                        "iron_groups": {
                            "raw": group("raw"),
                            "fuel": group("fuel"),
                            "waste": group("waste"),
                            "transport": group("transport"),
                            "wages": group("wages"),
                            "upkeep": group("upkeep"),
                            "capital": group("capital"),
                        },
                        "fuel": e.fuel.code(),
                        "tallow_percent": e.tallow_percent,
                        "fuel_t_per_t": e.fuel_t_per_t,
                        "soap_t_per_batch": e.soap_t_per_batch,
                        "product_t_per_day": e.soap_t_per_day,
                        "soap_t_per_day": e.soap_t_per_day,
                        "water_hardness_mg_l": e.water_hardness_mg_l,
                        "hardness_loss_kg_per_batch": e.hardness_loss_kg_per_batch,
                        "active_fraction": e.active_fraction,
                        "transport": e.legs.iter().map(|l| json!({
                            "material": l.material,
                            "kg_per_t": l.kg_per_t,
                            "distance_km": l.km,
                            "cost_per_t": l.cost_per_t,
                            "outgoing": l.outgoing,
                            "source_region": l.source.region,
                            "source_x_m": l.source.position.x_m,
                            "source_z_m": l.source.position.z_m,
                        })).collect::<Vec<_>>(),
                    })
                }
            }
        })
        .collect();
    json!({"sites": sites})
}

#[cfg(test)]
mod tests {
    use super::*;
    use chemifacta_world::Region;

    #[test]
    fn works_views_are_numbers_and_codes() {
        let mut region = Region::generate(0x4348454d).unwrap();
        let mut runtime = RegionalIndustry::new(&mut region).unwrap();
        let mut economy = chemifacta_economy::Economy::new(3).unwrap();
        economy
            .credit(
                chemifacta_economy::LedgerCategory::Sale,
                50_000_000,
                "test capital",
            )
            .unwrap();
        let cell = region
            .forest_cells()
            .unwrap()
            .into_iter()
            .max_by_key(|c| (c.capacity_g, c.cell))
            .unwrap()
            .cell;
        let at = region.truth().terrain().position(cell).unwrap();
        let quote = runtime
            .quote_works(
                &region,
                &economy,
                WorksKind::LoggingCamp,
                at,
                1_000_000,
                None,
                None,
                None,
            )
            .unwrap();
        let v = quote_view(&quote, 1);
        assert_eq!(v["kind"], "logging_camp");
        assert_eq!(v["crew"], 1);
        assert_eq!(v["daily_silver"], quote.daily_silver());
        let camp = runtime
            .build_works_in(
                &region,
                WorksKind::LoggingCamp,
                at,
                1_000_000,
                None,
                None,
                None,
                &mut economy,
                chemifacta_economy::LedgerRegion::HOME,
            )
            .unwrap();
        let kiln = runtime
            .build_works_in(
                &region,
                WorksKind::CharcoalKiln,
                at,
                1_000_000,
                Some(400),
                None,
                None,
                &mut economy,
                chemifacta_economy::LedgerRegion::HOME,
            )
            .unwrap();
        runtime.advance_day(&mut region, &mut economy).unwrap();
        let settings = WorksSettings::bundled().unwrap();
        let v = works_view(&runtime.works()[&camp], &runtime, &region, settings);
        assert_eq!(v["status"], "running");
        assert_eq!(v["reason"], Value::Null);
        assert_eq!(v["last"]["outputs_t"]["wood_conifer"], 1.0);
        assert!(v["forest_stock_t"].as_f64().unwrap() > 0.0);
        let v = works_view(&runtime.works()[&kiln], &runtime, &region, settings);
        // Region 1's wood is pine: 0.8 x 22.5 % at 400 C.
        assert!((v["last"]["yield_percent"].as_f64().unwrap() - 18.0).abs() < 1e-9);
        assert_eq!(v["temperatures"], json!([250, 300, 350, 400, 500]));
        // The kiln took the camp's wood: the store holds the charcoal.
        let store = store_view(&runtime).unwrap();
        assert_eq!(store[0]["item"], "charcoal");
        // The view never carries element amounts or analyses.
        assert!(!v.to_string().contains("element") && !v.to_string().contains("analysis"));
        // MET1d-2: a blast furnace without ore in the warehouse.
        let input = FurnaceInput {
            fuel: FurnaceFuel::Charcoal,
            limestone_kg_per_t: 500,
            stove: false,
            blast_c: None,
        };
        let quote = runtime
            .quote_works(
                &region,
                &economy,
                WorksKind::BlastFurnace,
                at,
                2_000_000,
                None,
                Some(input),
                None,
            )
            .unwrap();
        let q = quote_view(&quote, 1);
        assert_eq!(q["furnace"]["fuel"], "charcoal");
        assert_eq!(q["furnace"]["limestone_t_per_t"], 0.5);
        assert!(q["stove_silver"].as_u64().unwrap() > 0);
        let furnace = runtime
            .build_works_in(
                &region,
                WorksKind::BlastFurnace,
                at,
                2_000_000,
                None,
                Some(input),
                None,
                &mut economy,
                chemifacta_economy::LedgerRegion::HOME,
            )
            .unwrap();
        runtime.advance_day(&mut region, &mut economy).unwrap();
        let v = works_view(&runtime.works()[&furnace], &runtime, &region, settings);
        assert_eq!(v["kind"], "blast_furnace");
        assert_eq!(v["reason"], "no_ore");
        assert_eq!(v["furnace"]["stove"], false);
        assert_eq!(v["furnace"]["blast_c"], Value::Null);
        assert_eq!(v["furnace"]["hold_up_t"], 0.0);
        assert!(v["furnace"]["ambient_c"].as_f64().is_some());
        assert!(!v.to_string().contains("element") && !v.to_string().contains("mol"));
        // The pig iron market started with the furnace.
        assert!(pig_iron_view(&economy, 1).is_object());
    }

    #[test]
    fn cer1d_glassworks_and_lime_kiln_views_are_numbers_and_codes() {
        let mut region = Region::generate(0x4348454d).unwrap();
        let mut runtime = RegionalIndustry::new(&mut region).unwrap();
        let mut economy = chemifacta_economy::Economy::new(3).unwrap();
        economy
            .credit(
                chemifacta_economy::LedgerCategory::Sale,
                50_000_000,
                "test capital",
            )
            .unwrap();
        let at = region.truth().cities()[0].position;
        let Ok(input) = glass_input(0.62, 0.19, 0.19, 0.0, "wood") else {
            panic!("batch");
        };
        assert_eq!(input.sand_kg_per_t, 620);
        assert!(glass_input(-1.0, 0.19, 0.19, 0.0, "wood").is_err());
        assert!(kiln_fuel_code("coke").is_err());
        let quote = runtime
            .quote_works(
                &region,
                &economy,
                WorksKind::Glassworks,
                at,
                500_000,
                None,
                None,
                Some(KilnForm::Glass(input)),
            )
            .unwrap();
        let q = quote_view(&quote, 1);
        assert_eq!(q["glass"]["sand_t_per_t"], 0.62);
        assert_eq!(q["glass"]["fuel"], "wood");
        assert!(q["regenerative_silver"].as_u64().unwrap() > 0);
        // 0.5 t of batch at 0.06 t a person-day: 9 persons.
        assert_eq!(q["crew"], 9);
        let id = runtime
            .build_works_in(
                &region,
                WorksKind::Glassworks,
                at,
                500_000,
                None,
                None,
                Some(KilnForm::Glass(input)),
                &mut economy,
                chemifacta_economy::LedgerRegion::HOME,
            )
            .unwrap();
        let kiln = runtime
            .build_works_in(
                &region,
                WorksKind::LimeKiln,
                at,
                4_000_000,
                None,
                None,
                Some(KilnForm::Lime(KilnFuel::Coal)),
                &mut economy,
                chemifacta_economy::LedgerRegion::HOME,
            )
            .unwrap();
        runtime.advance_day(&mut region, &mut economy).unwrap();
        let settings = WorksSettings::bundled().unwrap();
        let v = works_view(&runtime.works()[&id], &runtime, &region, settings);
        assert_eq!(v["kind"], "glassworks");
        // Region 1 has no river sand.
        assert_eq!(v["reason"], "no_sand");
        assert_eq!(v["glassworks"]["furnace"], "crucible");
        assert_eq!(v["glassworks"]["batch"]["soda_ash_t_per_t"], 0.19);
        assert!(v["glassworks"]["regenerative_silver"].as_u64().unwrap() > 0);
        let v = works_view(&runtime.works()[&kiln], &runtime, &region, settings);
        assert_eq!(v["kind"], "lime_kiln");
        assert_eq!(v["lime_fuel"], "coal");
        assert_eq!(v["reason"], "no_limestone");
        // CER1d.1: a fuel-short day's flag (「窯の熱が足りず…」).
        let mut short = runtime.works()[&kiln].clone();
        short.last = Some(chemifacta_economy::regional::works::WorksRecord {
            day: 1,
            input_kg: 600.0,
            outputs_kg: [("quicklime".to_owned(), 340.0)].into_iter().collect(),
            gas_m3: None,
            heating_gas_m3: None,
            coke_scrubber_nh3_kg: None,
            furnace: None,
            kiln: Some(chemifacta_economy::regional::works::KilnRecord {
                fuel: KilnFuel::Coal,
                fuel_kg: 900.0,
                product_kg: 340.0,
                charge_share: 0.15,
                heat_short: true,
                furnace: None,
                grade: None,
                absorption_percent: None,
                merchant_silver: 0,
                process_j: 1.0e9,
                wall_j: 2.0e10,
                exit_k: 573.15,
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
        });
        let s = works_view(&short, &runtime, &region, settings);
        assert_eq!(s["last"]["kiln"]["heat_short"], true);
        assert_eq!(s["last"]["kiln"]["charge_share"], 0.15);
        for text in [v.to_string(), q.to_string()] {
            assert!(!text.contains("mol") && !text.contains("element") && !text.contains("SiO2"));
        }
        // Both markets started with their first works.
        assert!(ware_view(&economy, chemifacta_economy::Ware::Glass, 1).is_object());
        assert!(ware_view(&economy, chemifacta_economy::Ware::Lime, 1).is_object());
    }

    #[test]
    fn geo1d5_porcelain_kiln_views_are_numbers_and_codes() {
        let fuel = "coal";
        let Ok(input) = porcelain_arg(0.45, 0.15, 0.4, 1300.0, 8.0, fuel) else {
            panic!("body");
        };
        assert_eq!(
            (input.kaolin_kg_per_t, input.kiln_c, input.hold_hours),
            (450, 1300, 8)
        );
        assert!(porcelain_arg(-1.0, 0.15, 0.4, 1300.0, 8.0, fuel).is_err());
        assert!(porcelain_arg(0.45, 0.15, 0.4, f64::NAN, 8.0, fuel).is_err());
        let v = porcelain_view(&input);
        assert_eq!(v["feldspar_ore_t_per_t"], 0.4);
        assert_eq!(v["fuel"], "coal");
        let mut region = Region::generate(0x4348454d).unwrap();
        let mut runtime = RegionalIndustry::new(&mut region).unwrap();
        let mut economy = chemifacta_economy::Economy::new(3).unwrap();
        economy
            .credit(
                chemifacta_economy::LedgerCategory::Sale,
                50_000_000,
                "test capital",
            )
            .unwrap();
        let at = region.truth().cities()[0].position;
        let id = runtime
            .build_works_in(
                &region,
                WorksKind::PorcelainKiln,
                at,
                500_000,
                None,
                None,
                Some(KilnForm::Porcelain(input)),
                &mut economy,
                chemifacta_economy::LedgerRegion::HOME,
            )
            .unwrap();
        runtime.advance_day(&mut region, &mut economy).unwrap();
        let settings = WorksSettings::bundled().unwrap();
        let v = works_view(&runtime.works()[&id], &runtime, &region, settings);
        assert_eq!(v["kind"], "porcelain_kiln");
        // No feldspar ore (nor sand) in the warehouse of a new works.
        assert!(
            ["no_sand", "no_feldspar_ore", "no_kaolin"].contains(&v["reason"].as_str().unwrap()),
            "{}",
            v["reason"]
        );
        assert_eq!(v["porcelain"]["body"]["kaolin_t_per_t"], 0.45);
        assert_eq!(v["porcelain"]["range"]["min_c"], 1000.0);
        assert!(!v.to_string().contains("mol") && !v.to_string().contains("element"));
        assert!(ware_view(&economy, chemifacta_economy::Ware::Porcelain, 1).is_object());
    }

    #[test]
    fn met1d3_iron_conditions_and_stage_views_are_numbers_and_codes() {
        let c = iron_conditions(r#"{"fuel": "coke", "limestone_t_per_t": 1.0, "blast_c": 400}"#)
            .unwrap();
        assert_eq!(c.fuel, works::FurnaceFuel::Coke);
        assert_eq!((c.limestone_kg_per_t, c.hot_blast_c), (1000, 400));
        assert!(
            iron_conditions(r#"{"fuel": "wood", "limestone_t_per_t": 1, "blast_c": 400}"#).is_err()
        );
        assert!(
            iron_conditions(r#"{"fuel": "coke", "limestone_t_per_t": -1, "blast_c": 400}"#)
                .is_err()
        );
        let mut costs = std::collections::BTreeMap::new();
        for (k, v) in [
            ("raw:ore", 10.0),
            ("raw:limestone", 2.0),
            ("fuel:coke", 30.0),
            ("transport:ore", 5.0),
            ("waste:slag", 1.0),
            ("wages", 4.0),
            ("upkeep", 1.0),
            ("capital", 3.0),
        ] {
            costs.insert(k.to_string(), v);
        }
        let stage = chemifacta_planet::IronStage {
            blast_c: 12.0,
            stove: false,
            sites: vec![
                chemifacta_planet::IronSite {
                    site: chemifacta_logistics::NodeId(7),
                    position: Position {
                        x_m: 1000,
                        z_m: 2000,
                    },
                    estimate: Some(chemifacta_planet::IronEstimate {
                        total_cost_per_t: 56.0,
                        costs,
                        ore_t_per_t: 2.0,
                        fuel_t_per_t: 1.5,
                        limestone_t_per_t: 2.0,
                        slag_t_per_t: 1.2,
                        pig_iron_t_per_day: 0.5,
                        charge_share: 1.0,
                        slag_flows: true,
                        legs: Vec::new(),
                    }),
                },
                chemifacta_planet::IronSite {
                    site: chemifacta_logistics::NodeId(8),
                    position: Position { x_m: 0, z_m: 0 },
                    estimate: None,
                },
            ],
        };
        let v = iron_stage_view(&stage);
        let groups = &v["sites"][0]["iron_groups"];
        assert_eq!(groups["raw"], 12.0);
        assert_eq!(groups["transport"], 5.0);
        assert_eq!(groups["capital"], 3.0);
        assert_eq!(v["sites"][1]["unestimated"], true);
        assert!(!v.to_string().contains("mol") && !v.to_string().contains("Fe2O3"));
    }

    #[test]
    fn acid2d1_superphosphate_and_fertilizer_views_keep_numbers_only_and_sort_deficiencies() {
        let mut region = Region::generate(0x4348454d).unwrap();
        let mut runtime = RegionalIndustry::new(&mut region).unwrap();
        let mut economy = chemifacta_economy::Economy::new(3).unwrap();
        economy
            .credit(
                chemifacta_economy::LedgerCategory::Sale,
                50_000_000,
                "ACID2d-1 view test",
            )
            .unwrap();
        let at = region.truth().cities()[0].position;
        let sp = runtime
            .build_superphosphate_works_in(
                &region,
                at,
                3_600_000,
                SuperphosphateInput {
                    feed: FertilizerFeedstock::PhosphateRock,
                    curing_days: 14,
                },
                &mut economy,
                chemifacta_economy::LedgerRegion::HOME,
            )
            .unwrap();
        let settings = WorksSettings::bundled().unwrap();
        let v = works_view(&runtime.works()[&sp], &runtime, &region, settings);
        assert_eq!(v["kind"], "superphosphate_works");
        assert_eq!(v["crew"], 4);
        assert_eq!(v["superphosphate"]["feed"], "phosphate_rock");
        assert_eq!(v["superphosphate"]["curing_days"], 14);
        assert_eq!(v["superphosphate"]["den_batches"], 0);
        assert!(!v.to_string().contains("element") && !v.to_string().contains("Ca5(PO4)3F"));

        let fm = fertilizer_view(&economy, 1);
        assert_eq!(fm["started"], true);
        assert_eq!(fm["deficient"], json!(["n", "p2o5"]));
        assert_eq!(fm["nutrients"].as_array().unwrap().len(), 3);
    }

    #[test]
    fn fat1d_soapworks_and_market_views_enforce_water_analysis_privacy_and_codes() {
        let eco = chemifacta_economy::Economy::new(12).unwrap();
        let planet = chemifacta_planet::World::new(
            chemifacta_planet::PlanetConfig::bundled().unwrap(),
            8141,
            eco,
        )
        .unwrap();
        let unanalyzed_market = soap_market_json(&planet, 1).unwrap();
        assert_eq!(unanalyzed_market["water_analyzed"], false);
        assert!(unanalyzed_market["current_hardness_mg_l"].is_null());

        let cmp = chemifacta_planet::SoapComparison {
            unestimated: false,
            unestimated_water: false,
            sites: vec![
                chemifacta_planet::SoapSite {
                    site: chemifacta_logistics::NodeId(5),
                    position: Position { x_m: 500, z_m: 750 },
                    water_analyzed: false,
                    estimate: None,
                },
                chemifacta_planet::SoapSite {
                    site: chemifacta_logistics::NodeId(7),
                    position: Position {
                        x_m: 1000,
                        z_m: 1250,
                    },
                    water_analyzed: true,
                    estimate: Some(chemifacta_planet::SoapEstimate {
                        total_cost_per_t: 32000.0,
                        costs: BTreeMap::from([
                            ("raw:tallow".into(), 20000.0),
                            ("fuel:wood".into(), 50.0),
                            ("waste:mud_scum".into(), 10.0),
                            ("transport:tallow".into(), 100.0),
                            ("wages".into(), 300.0),
                            ("upkeep".into(), 200.0),
                            ("capital".into(), 100.0),
                        ]),
                        tallow_percent: 60,
                        fuel: KilnFuel::Wood,
                        fuel_t_per_t: 0.21,
                        soap_t_per_batch: 2.2,
                        soap_t_per_day: 0.55,
                        water_hardness_mg_l: 21.5,
                        hardness_loss_kg_per_batch: 0.4,
                        active_fraction: 0.61,
                        legs: Vec::new(),
                    }),
                },
            ],
        };
        let stage = soap_stage_view(&cmp);
        assert_eq!(stage["sites"][0]["unestimated_water"], true);
        assert!(stage["sites"][0].get("water_hardness_mg_l").is_none());
        assert_eq!(stage["sites"][1]["water_hardness_mg_l"], 21.5);
        assert_eq!(stage["sites"][1]["iron_groups"]["raw"], 20000.0);
        assert_eq!(stage["sites"][1]["fuel"], "wood");
        assert!(!stage.to_string().contains("oleate") && !stage.to_string().contains("Ca^2+"));
    }

    #[test]
    fn soapworks_fuel_per_t_uses_daily_soap_output() {
        use chemifacta_economy::regional::works::{SoapRecord, WorksRecord};

        let w = Works {
            id: 42,
            kind: WorksKind::SoapWorks,
            position: Position {
                x_m: 1000,
                z_m: 1000,
            },
            cell: None,
            camp: None,
            grams_per_day: 340_000,
            temperature_c: None,
            crew_count: 6,
            construction_silver: 1000,
            start_day: 1,
            enabled: true,
            crew_ready_day: None,
            rate_change: None,
            reason: None,
            processed_grams: 0,
            last: Some(WorksRecord {
                day: 24,
                input_kg: 0.0,
                outputs_kg: BTreeMap::from([(works::SOAP.into(), 749.0)]),
                gas_m3: None,
                heating_gas_m3: None,
                coke_scrubber_nh3_kg: None,
                furnace: None,
                kiln: None,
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
                soap: Some(SoapRecord {
                    fuel: KilnFuel::Wood,
                    fuel_kg: 36.0,
                    batch_fat_kg: 500.0,
                    tallow_percent: 60,
                    days_done: 4,
                    days_total: 4,
                    batch_complete: true,
                    soap_kg: 749.0,
                    active_fraction: 0.61,
                    mud_scum_kg: 100.0,
                    hardness_loss_soap_kg: 0.5,
                    causticizers: 2,
                    heat_total_j: 1.0e8,
                    exit_k: 450.0,
                    caustic_naoh_kg: 0.0,
                    glycerin: Some(chemifacta_economy::regional::works::GlycerinRecord {
                        crude_kg: 144.0,
                        glycerol_kg: 115.2,
                        purity: 0.8,
                        acid_kg: 12.5,
                        salt_kg: 245.0,
                        fuel_kg: 300.0,
                    }),
                    salt_short: false,
                }),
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
                haul_silver: 10,
                wages_silver: 60,
            }),
            furnace: None,
            glassworks: None,
            porcelain: None,
            lime_fuel: None,
            superphosphate: None,
            wet_copper: None,
            lead_reverberatory: None,
            zinc_smelter: None,
            mercury: None,
            silver_patio: None,
            lead_blast: None,
            copper_smelter: None,
            silver_refinery: None,
            nuc: None,
            ammonium_sulfate: None,
            has_scrubber: false,
            soapworks: None,
            power: None,
            chlor_alkali: None,
            ammonia: None,
            nitric: None,
            refinery: None,
            shale_retort: None,
            rubber: None,
            resin: None,
            ferm: None,
            magazine: None,
            damaged: None,
            pulp_mill: None,
            cs2_works: None,
            viscose: None,
            cuprammonium: None,
            electrolytic: None,
        };
        let rv = record_view(&w);
        let g = &rv["soap"]["glycerin"];
        assert_eq!(g["crude_kg"], 144.0);
        assert_eq!(g["purity_percent"], 80.0);
        assert_eq!(g["acid_kg"], 12.5);
        assert_eq!(g["salt_kg"], 245.0);
        assert_eq!(g["fuel_t"], 0.3);
        assert!(g.get("glycerol_kg").is_none());
        let fuel_per_t = rv["soap"]["fuel_t_per_t"].as_f64().unwrap();
        let expected = 36.0 / (749.0 / 4.0);
        assert!(
            (fuel_per_t - expected).abs() < 1e-12,
            "got {fuel_per_t}, expected {expected}"
        );

        assert_eq!(rv["soap"]["salt_short"], false);

        let mut short_w = w.clone();
        short_w
            .last
            .as_mut()
            .unwrap()
            .soap
            .as_mut()
            .unwrap()
            .salt_short = true;
        assert_eq!(record_view(&short_w)["soap"]["salt_short"], true);

        let mut zero_w = w.clone();
        zero_w.last.as_mut().unwrap().soap.as_mut().unwrap().soap_kg = 0.0;
        assert!(record_view(&zero_w)["soap"]["fuel_t_per_t"].is_null());

        let mut zero_days = w;
        zero_days
            .last
            .as_mut()
            .unwrap()
            .soap
            .as_mut()
            .unwrap()
            .days_total = 0;
        assert!(record_view(&zero_days)["soap"]["fuel_t_per_t"].is_null());
    }
}
