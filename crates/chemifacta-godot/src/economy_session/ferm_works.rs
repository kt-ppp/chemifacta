//! FERM1-3: the three fermentation works, the regional crop standing orders
//! and the two location comparisons (ethanol & vinegar) for the screens
//! (docs/design/ferm1-fermentation.md 「FERM1-3 の文言」). Numbers and codes
//! only; sentences are composed by the Godot panels from `game/text/ja.csv`.
use std::sync::OnceLock;

use super::resin_works::{outcome_view, stage_view};
use super::works::{id_arg, position_arg, quote_view, region_arg, works_refusal, works_response};
use super::*;
use crate::economy_session::mines::MineRefusal;
use chemifacta_core::fermentation::{
    AceticMethod, AceticStrain, Strain,
    works::{DistillBase, DistillSetting, Saccharify, VinegarSetting},
};
use chemifacta_core::pharma::works::{PharmaMake, SolventMake};
use chemifacta_core::provisions::works::{GlueSetting, PreserveSetting};
use chemifacta_economy::regional::works::{
    AdvMake, ExplosivesSettings, FermRecord, FermState, FermWorksSettings, PreMethod, Works,
    WorksKind, WorksQuote, WorksRefusal, WorksSettings,
};
use chemifacta_economy::{ANIMAL_SUPPLIES, CROP_GRAIN, CROP_ROOT, CROP_TUBER, CropRegionView};
use chemifacta_planet::World;

const DISTILL_BASES: [&str; 3] = ["grain", "dried_starch", "syrup"];
const SACCHARIFY_METHODS: [&str; 2] = ["malt", "acid"];
const YEAST_STRAINS: [&str; 3] = ["brewing_1", "brewing_2_cold", "wild_monosaccharide"];
const ACETIC_STRAINS: [&str; 2] = ["slow_cask", "fast_tower"];
const ACETIC_METHODS: [&str; 2] = ["cask", "tower"];
const CROPS: [&str; 3] = [CROP_GRAIN, CROP_ROOT, CROP_TUBER];
/// FERM2-4: what the pharmaceutical works and the solvent works may make.
const PHARMA_MAKES: [&str; 4] = [
    "salicylic_kolbe",
    "salicylic_schmitt",
    "aspirin",
    "acetanilide",
];
const SOLVENT_MAKES: [&str; 2] = ["ether", "chloroform"];

fn code_refusal(r: WorksRefusal) -> MineRefusal {
    MineRefusal::Code(json!({"code": r.code()}))
}

fn kind_arg(kind: &GString) -> Result<WorksKind, MineRefusal> {
    WorksKind::from_code(&kind.to_string())
        .filter(|k| k.is_ferm() || k.is_ferm2())
        .ok_or_else(|| code_refusal(WorksRefusal::InvalidFermWorks))
}

/// Fermentation works sizes are entered in kg/day and converted to grams/day.
fn grams_arg(kg_per_day: f64) -> Result<u64, MineRefusal> {
    if !(kg_per_day.is_finite() && (0.0..1e9).contains(&kg_per_day)) {
        return Err(code_refusal(WorksRefusal::InvalidFermRate));
    }
    Ok((kg_per_day * 1000.0).round() as u64)
}

fn pre_method_from_code(s: &str) -> Result<PreMethod, MineRefusal> {
    match s {
        "malting" => Ok(PreMethod::Malting),
        "sugar_press" => Ok(PreMethod::SugarPress),
        "starch_extraction" => Ok(PreMethod::StarchExtraction),
        _ => Err(code_refusal(WorksRefusal::InvalidFermWorks)),
    }
}

fn distill_base_code(b: DistillBase) -> &'static str {
    match b {
        DistillBase::Grain => "grain",
        DistillBase::DriedStarch => "dried_starch",
        DistillBase::Syrup => "syrup",
    }
}

fn distill_base_from_code(s: &str) -> Result<DistillBase, MineRefusal> {
    match s {
        "grain" => Ok(DistillBase::Grain),
        "dried_starch" => Ok(DistillBase::DriedStarch),
        "syrup" => Ok(DistillBase::Syrup),
        _ => Err(code_refusal(WorksRefusal::InvalidFermWorks)),
    }
}

fn saccharify_code(s: Saccharify) -> &'static str {
    match s {
        Saccharify::Malt => "malt",
        Saccharify::Acid => "acid",
    }
}

fn saccharify_from_code(s: &str) -> Result<Saccharify, MineRefusal> {
    match s {
        "malt" => Ok(Saccharify::Malt),
        "acid" => Ok(Saccharify::Acid),
        _ => Err(code_refusal(WorksRefusal::InvalidFermWorks)),
    }
}

fn strain_code(s: Strain) -> &'static str {
    match s {
        Strain::Brewing1 => "brewing_1",
        Strain::Brewing2Cold => "brewing_2_cold",
        Strain::WildMonosaccharide => "wild_monosaccharide",
    }
}

fn strain_from_code(s: &str) -> Result<Strain, MineRefusal> {
    match s {
        "brewing_1" => Ok(Strain::Brewing1),
        "brewing_2_cold" => Ok(Strain::Brewing2Cold),
        "wild_monosaccharide" => Ok(Strain::WildMonosaccharide),
        _ => Err(code_refusal(WorksRefusal::InvalidFermWorks)),
    }
}

fn acetic_strain_code(s: AceticStrain) -> &'static str {
    match s {
        AceticStrain::SlowCask => "slow_cask",
        AceticStrain::FastTower => "fast_tower",
    }
}

fn acetic_strain_from_code(s: &str) -> Result<AceticStrain, MineRefusal> {
    match s {
        "slow_cask" => Ok(AceticStrain::SlowCask),
        "fast_tower" => Ok(AceticStrain::FastTower),
        _ => Err(code_refusal(WorksRefusal::InvalidFermWorks)),
    }
}

fn acetic_method_code(m: AceticMethod) -> &'static str {
    match m {
        AceticMethod::Cask => "cask",
        AceticMethod::Tower => "tower",
    }
}

fn acetic_method_from_code(s: &str) -> Result<AceticMethod, MineRefusal> {
    match s {
        "cask" => Ok(AceticMethod::Cask),
        "tower" => Ok(AceticMethod::Tower),
        _ => Err(code_refusal(WorksRefusal::InvalidFermWorks)),
    }
}

fn pharma_make_code(m: PharmaMake) -> &'static str {
    match m {
        PharmaMake::SalicylicKolbe => "salicylic_kolbe",
        PharmaMake::SalicylicSchmitt => "salicylic_schmitt",
        PharmaMake::Aspirin => "aspirin",
        PharmaMake::Acetanilide => "acetanilide",
    }
}

fn pharma_make_from_code(s: &str) -> Result<PharmaMake, MineRefusal> {
    match s {
        "salicylic_kolbe" => Ok(PharmaMake::SalicylicKolbe),
        "salicylic_schmitt" => Ok(PharmaMake::SalicylicSchmitt),
        "aspirin" => Ok(PharmaMake::Aspirin),
        "acetanilide" => Ok(PharmaMake::Acetanilide),
        _ => Err(code_refusal(WorksRefusal::InvalidFermWorks)),
    }
}

fn solvent_make_code(m: SolventMake) -> &'static str {
    match m {
        SolventMake::Ether => "ether",
        SolventMake::Chloroform => "chloroform",
    }
}

fn solvent_make_from_code(s: &str) -> Result<SolventMake, MineRefusal> {
    match s {
        "ether" => Ok(SolventMake::Ether),
        "chloroform" => Ok(SolventMake::Chloroform),
        _ => Err(code_refusal(WorksRefusal::InvalidFermWorks)),
    }
}

/// ADV1e: what the four advanced-material works may make.
fn adv_make_from_code(s: &str) -> Result<AdvMake, MineRefusal> {
    [
        AdvMake::Accumulator,
        AdvMake::PhotoPaper,
        AdvMake::SiliconMetal,
        AdvMake::SiliconCarbide,
        AdvMake::ChlorosilaneHcl,
        AdvMake::ChlorosilaneChlorine,
    ]
    .into_iter()
    .find(|m| m.code() == s)
    .ok_or_else(|| code_refusal(WorksRefusal::InvalidFermWorks))
}

/// A setting's code as the save writes it.
fn serde_code<T: serde::de::DeserializeOwned>(s: &str) -> Result<T, MineRefusal> {
    serde_json::from_value(json!(s)).map_err(|_| code_refusal(WorksRefusal::InvalidFermWorks))
}

fn state_arg(
    kind: WorksKind,
    arg1: &GString,
    arg2: &GString,
    arg3: &GString,
) -> Result<FermState, MineRefusal> {
    let a1 = arg1.to_string();
    let a2 = arg2.to_string();
    let a3 = arg3.to_string();
    match kind {
        WorksKind::StarchSugarWorks => Ok(FermState::pre(pre_method_from_code(&a1)?)),
        WorksKind::AlcoholDistillery => Ok(FermState::distillery(DistillSetting {
            base: distill_base_from_code(&a1)?,
            saccharify: saccharify_from_code(&a2)?,
            strain: strain_from_code(&a3)?,
        })),
        WorksKind::VinegarWorks => Ok(FermState::vinegar(VinegarSetting {
            method: acetic_method_from_code(&a1)?,
            strain: acetic_strain_from_code(&a2)?,
        })),
        WorksKind::PharmaWorks => Ok(FermState::pharma(pharma_make_from_code(&a1)?)),
        WorksKind::SolventWorks => Ok(FermState::solvent(solvent_make_from_code(&a1)?)),
        WorksKind::SugarRefinery => Ok(FermState::refinery()),
        k if k.is_adv1() => Ok(FermState::adv(adv_make_from_code(&a1)?)),
        // FERM3: (raw, target) and (food, method).
        WorksKind::GlueWorks => Ok(FermState::glue(GlueSetting {
            raw: serde_code(&a1)?,
            target: serde_code(&a2)?,
        })),
        WorksKind::PreservingWorks => Ok(FermState::preserving(PreserveSetting {
            food: serde_code(&a1)?,
            method: serde_code(&a2)?,
        })),
        _ => Err(code_refusal(WorksRefusal::InvalidFermWorks)),
    }
}

fn state_view(state: &FermState) -> Value {
    let safeguards = ExplosivesSettings::bundled().ok();
    let bund_silver = safeguards.map_or(0, |s| s.refinery_safeguards.bund_silver);
    let lightning_silver =
        safeguards.map_or(0, |s| s.refinery_safeguards.lightning_conductor_silver);
    if let Some(pre) = state.pre {
        json!({"kind": "pre", "method": pre.code()})
    } else if let Some(d) = state.distill {
        json!({
            "kind": "distillery",
            "base": distill_base_code(d.base),
            "saccharify": saccharify_code(d.saccharify),
            "strain": strain_code(d.strain),
            "bund": state.bund,
            "lightning_conductor": state.lightning_conductor,
            "bund_silver": bund_silver,
            "lightning_silver": lightning_silver,
        })
    } else if let Some(v) = state.vinegar {
        json!({
            "kind": "vinegar",
            "method": acetic_method_code(v.method),
            "strain": acetic_strain_code(v.strain),
        })
    } else if let Some(make) = state.pharma {
        json!({"kind": "pharma", "make": pharma_make_code(make)})
    } else if let Some(make) = state.solvent {
        json!({
            "kind": "solvent",
            "make": solvent_make_code(make),
            "bund": state.bund,
            "lightning_conductor": state.lightning_conductor,
            "bund_silver": bund_silver,
            "lightning_silver": lightning_silver,
        })
    } else if state.refinery {
        json!({"kind": "refinery"})
    } else if let Some(make) = state.adv {
        json!({"kind": "adv", "make": make.code()})
    } else if let Some(glue) = state.glue {
        json!({"kind": "glue", "raw": glue.raw, "target": glue.target})
    } else if let Some(preserving) = state.preserving {
        json!({"kind": "preserving", "food": preserving.food, "method": preserving.method})
    } else {
        Value::Null
    }
}

/// Limits (kg/day), option lists and safeguard prices for fermentation forms.
pub(super) fn limits() -> Value {
    static LIMITS: OnceLock<Value> = OnceLock::new();
    LIMITS
        .get_or_init(|| {
            let Ok(settings) = FermWorksSettings::bundled() else {
                return Value::Null;
            };
            let mut works = serde_json::Map::new();
            for kind in WorksKind::FERM.into_iter().chain(WorksKind::FERM2) {
                let Some(plant) = settings.plant(kind) else {
                    continue;
                };
                works.insert(
                    kind.code().to_owned(),
                    json!({
                        "unit": "kg",
                        "min": plant.size.min_grams_per_day as f64 / 1000.0,
                        "max": plant.size.max_grams_per_day as f64 / 1000.0,
                        "default": plant.size.default_grams_per_day as f64 / 1000.0,
                    }),
                );
            }
            let safeguards = ExplosivesSettings::bundled().ok();
            json!({
                "works": works,
                "pre_methods": [PreMethod::Malting.code(), PreMethod::SugarPress.code(), PreMethod::StarchExtraction.code()],
                "distill_bases": DISTILL_BASES,
                "saccharify_methods": SACCHARIFY_METHODS,
                "yeast_strains": YEAST_STRAINS,
                "acetic_methods": ACETIC_METHODS,
                "acetic_strains": ACETIC_STRAINS,
                "crops": CROPS,
                "pharma_makes": PHARMA_MAKES,
                "solvent_makes": SOLVENT_MAKES,
                "bund_silver": safeguards.map_or(0, |s| s.refinery_safeguards.bund_silver),
                "lightning_silver": safeguards.map_or(0, |s| s.refinery_safeguards.lightning_conductor_silver),
            })
        })
        .clone()
}

pub(super) fn quote_extras(v: &mut Value, q: &WorksQuote) {
    if let Some(state) = &q.ferm {
        v["ferm_works"] = state_view(state);
    }
}

fn record_view(r: &FermRecord) -> Value {
    json!({
        "feed_kg": r.feed_kg,
        "used_kg": r.used_kg,
        "own_kg": r.own_kg,
        "coal_t": r.coal_kg / 1000.0,
        "water_t": r.water_t,
        "released_kg": r.released_kg,
        "reagent_silver": r.reagent_silver,
        "strength": r.strength,
        "beer_ethanol_fraction": r.beer_ethanol_fraction,
        "electric_kwh": r.electric_kwh,
        "limit": r.limit.map(|l| l.code()),
    })
}

pub(super) fn record_extras(v: &mut Value, w: &Works) {
    let Some(r) = w.last.as_ref().and_then(|last| last.ferm.as_ref()) else {
        return;
    };
    v["ferm"] = record_view(r);
}

pub(super) fn state_extras(v: &mut Value, w: &Works) {
    // ENV2S: the leak safeguards (only a works built with them; an old works has none).
    if let (Some(leak), Ok(settings)) = (
        w.ferm.as_ref().and_then(|f| f.leak),
        chemifacta_economy::regional::works::LeakSettings::bundled(),
    ) {
        v["leak_safety"] = json!({
            "ventilation": leak.ventilation,
            "sealing": leak.sealing,
            "ventilation_silver": settings.safeguards.ventilation_silver,
            "sealing_silver": settings.safeguards.sealing_silver,
        });
    }
    if let Some(state) = &w.ferm {
        v["ferm_works"] = state_view(state);
    }
}

fn crop_region_json(view: &CropRegionView) -> Value {
    let crops: Vec<Value> = view
        .crops
        .iter()
        .map(|c| {
            json!({
                "crop": c.crop,
                "price_per_kg": c.price_silver_per_kg,
                "annual_cap_kg": c.annual_cap_kg,
                "daily_cap_kg": c.daily_cap_kg,
                "available_today_kg": c.available_today_kg,
                "order_kg_per_day": c.order_kg_per_day,
                "last_buy": outcome_view(&c.last_buy),
            })
        })
        .collect();
    json!({
        "available": true,
        "started": view.started,
        "climate_zone": view.climate_zone,
        "crops": crops,
    })
}

/// The region's farm crop supply (`grain`, `root`, `tuber`).
pub(super) fn crop_view(planet: &World, n: chemifacta_planet::RegionNumber) -> Value {
    match planet.crop_supply_view(n).ok().flatten() {
        Some(view) => crop_region_json(&view),
        None => json!({"available": false}),
    }
}

/// FERM3: the region's supply of hide pieces, bones and meat (`hide`, `bone`,
/// `meat`).
pub(super) fn animal_view(planet: &World, n: chemifacta_planet::RegionNumber) -> Value {
    let Some(view) = planet.animal_supply_view(n).ok().flatten() else {
        return json!({"available": false});
    };
    let supplies: Vec<Value> = view
        .supplies
        .iter()
        .map(|s| {
            json!({
                "supply": s.supply,
                "price_per_kg": s.price_silver_per_kg,
                "daily_cap_kg": s.daily_cap_kg,
                "available_today_kg": s.available_today_kg,
                "order_kg_per_day": s.order_kg_per_day,
                "last_buy": outcome_view(&s.last_buy),
            })
        })
        .collect();
    json!({"available": true, "started": view.started, "supplies": supplies})
}

fn built_view(
    planet: &World,
    n: chemifacta_planet::RegionNumber,
    id: u64,
) -> Result<Value, MineRefusal> {
    let state = planet.region(n).map_err(crate::planet_view::refusal)?;
    let industry = state.industry();
    Ok(json!({
        "works_id": id,
        "region": n,
        "works": super::works::works_view(
            &industry.works()[&id],
            industry,
            state.region(),
            WorksSettings::bundled().map_err(err)?,
        ),
    }))
}

#[godot_api(secondary)]
impl EconomySession {
    /// FERM1-3 「見積もる」 for a fermentation works. Read only.
    #[func]
    #[allow(clippy::too_many_arguments)] // The form's inputs.
    fn quote_ferm_works_in(
        &self,
        world: Gd<WorldSession>,
        region: i64,
        x_m: i64,
        z_m: i64,
        kind: GString,
        kg_per_day: f64,
        arg1: GString,
        arg2: GString,
        arg3: GString,
    ) -> VarDictionary {
        works_response((|| {
            let n = region_arg(region)?;
            let at = position_arg(x_m, z_m)?;
            let kind = kind_arg(&kind)?;
            let state = state_arg(kind, &arg1, &arg2, &arg3)?;
            let grams = grams_arg(kg_per_day)?;
            let planet = self.assembled(&world)?;
            let quote = planet
                .quote_ferm_works(n, kind, at, grams, state)
                .map_err(works_refusal)?;
            let mut v = quote_view(&quote, n);
            v["ok"] = json!(true);
            Ok(v)
        })())
    }

    /// FERM1-3 「建設する」 for a fermentation works.
    #[func]
    #[allow(clippy::too_many_arguments)] // The form's inputs.
    fn build_ferm_works_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        x_m: i64,
        z_m: i64,
        kind: GString,
        kg_per_day: f64,
        arg1: GString,
        arg2: GString,
        arg3: GString,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| -> Result<Value, MineRefusal> {
            let n = region_arg(region)?;
            let at = position_arg(x_m, z_m)?;
            let kind = kind_arg(&kind)?;
            let state = state_arg(kind, &arg1, &arg2, &arg3)?;
            let grams = grams_arg(kg_per_day)?;
            self.mine_command(world, |planet| {
                let id = planet
                    .build_ferm_works(n, kind, at, grams, state)
                    .map_err(works_refusal)?;
                built_view(planet, n, id)
            })
        })())
    }

    /// FERM1-3: update a built fermentation works' method/strains (from the next day).
    #[func]
    #[allow(clippy::too_many_arguments)] // Settings for all 3 fermentation works.
    fn set_ferm_works_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        works_id: i64,
        kind: GString,
        arg1: GString,
        arg2: GString,
        arg3: GString,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| -> Result<Value, MineRefusal> {
            let n = region_arg(region)?;
            let id = id_arg(works_id)?;
            let kind = kind_arg(&kind)?;
            let state = state_arg(kind, &arg1, &arg2, &arg3)?;
            self.mine_command(world, |planet| {
                planet.set_ferm_works(n, id, state).map_err(works_refusal)?;
                built_view(planet, n, id)
            })
        })())
    }

    /// FERM1-3 / ACID2e 「防油堤を築く」 on a distillery.
    #[func]
    fn add_distillery_bund_in(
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
                let silver = planet.add_distillery_bund(n, id).map_err(works_refusal)?;
                Ok(json!({"works_id": id, "region": n, "silver": silver}))
            })
        })())
    }

    /// ENV2S 「換気の設備を付ける」「継ぎ目を密閉する」 on a chlorosilane or fluoride works.
    #[func]
    fn add_leak_safeguard_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        works_id: i64,
        safeguard: GString,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| {
            let n = region_arg(region)?;
            let id = id_arg(works_id)?;
            let safeguard = match safeguard.to_string().as_str() {
                "ventilation" => chemifacta_economy::regional::works::LeakSafeguard::Ventilation,
                "sealing" => chemifacta_economy::regional::works::LeakSafeguard::Sealing,
                _ => return Err(code_refusal(WorksRefusal::InvalidFermSafeguard)),
            };
            self.mine_command(world, |planet| {
                let silver = planet
                    .add_leak_safeguard(n, id, safeguard)
                    .map_err(works_refusal)?;
                Ok(json!({"works_id": id, "region": n, "silver": silver}))
            })
        })())
    }

    /// FERM1-3 / ACID2e 「避雷針を付ける」 on a distillery.
    #[func]
    fn add_distillery_lightning_in(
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
                let silver = planet
                    .add_distillery_lightning(n, id)
                    .map_err(works_refusal)?;
                Ok(json!({"works_id": id, "region": n, "silver": silver}))
            })
        })())
    }

    /// FERM1-3: a region's daily standing order of a crop (`grain`, `root`, `tuber`), kg (0 stops).
    #[func]
    fn set_crop_order_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        crop: GString,
        kg_per_day: f64,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| -> Result<Value, MineRefusal> {
            let n = region_arg(region)?;
            let crop_str = crop.to_string();
            if !CROPS.contains(&crop_str.as_str()) {
                return Err(code_refusal(WorksRefusal::InvalidFermWorks));
            }
            if !(kg_per_day.is_finite() && (0.0..1e9).contains(&kg_per_day)) {
                return Err(code_refusal(WorksRefusal::InvalidFermRate));
            }
            self.mine_command(world, |planet| {
                planet
                    .set_crop_order(n, &crop_str, kg_per_day)
                    .map_err(works_refusal)?;
                Ok(json!({
                    "region": n,
                    "crop": crop_str,
                    "kg_per_day": kg_per_day,
                    "crop_order": crop_view(planet, n),
                }))
            })
        })())
    }

    /// FERM3: a region's daily standing order of hide pieces, bones or meat
    /// (`hide`, `bone`, `meat`), kg (0 stops).
    #[func]
    fn set_animal_order_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        supply: GString,
        kg_per_day: f64,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| -> Result<Value, MineRefusal> {
            let n = region_arg(region)?;
            let supply = supply.to_string();
            if !ANIMAL_SUPPLIES.contains(&supply.as_str()) {
                return Err(code_refusal(WorksRefusal::InvalidFermWorks));
            }
            if !(kg_per_day.is_finite() && (0.0..1e9).contains(&kg_per_day)) {
                return Err(code_refusal(WorksRefusal::InvalidFermRate));
            }
            self.mine_command(world, |planet| {
                planet
                    .set_animal_order(n, &supply, kg_per_day)
                    .map_err(works_refusal)?;
                Ok(json!({
                    "region": n,
                    "supply": supply,
                    "kg_per_day": kg_per_day,
                    "animal_order": animal_view(planet, n),
                }))
            })
        })())
    }

    /// FERM1-3 「エタノール（蒸留所）」「酢酸（発酵）」: location comparison off the main thread.
    #[func]
    fn start_compare_ferm_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        route: GString,
    ) -> VarDictionary {
        let route = route.to_string();
        let job = (|| -> Result<super::background::Job, String> {
            let n = region_number(region)?;
            if !["ethanol", "acetic", "salicylic", "sugar"].contains(&route.as_str()) {
                return Err(err("ferm route"));
            }
            let planet = self.assembled(&world)?;
            Ok(Box::new(move || {
                let c = match route.as_str() {
                    "ethanol" => planet.compare_ethanol_sites(n),
                    "salicylic" => planet.compare_salicylic_sites(n),
                    "sugar" => planet.compare_sugar_sites(n),
                    _ => planet.compare_vinegar_sites(n),
                }
                .map_err(planet_error)?;
                let stage = stage_view(&c);
                Ok(json!({
                    "ok": true,
                    "region": n,
                    "route": format!("ferm_{route}"),
                    "unestimated": c.unestimated.is_some(),
                    "before": stage.clone(),
                    "after": stage,
                }))
            }))
        })();
        let work = match job {
            Ok(job) => crate::background::Background::spawn("ferm", job),
            Err(e) => Ok(crate::background::Background::ready(Err(e))),
        };
        match work {
            Ok(work) => dictionary(json!({"ok": true, "ticket": self.quotes.insert(work)})),
            Err(e) => response(Err(e)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limits_and_state_round_trip() {
        let lim = limits();
        assert!(lim["works"]["starch_sugar_works"]["default"].is_number());
        assert!(lim["works"]["alcohol_distillery"]["default"].is_number());
        assert!(lim["works"]["vinegar_works"]["default"].is_number());
        assert!(lim["works"]["glue_works"]["default"].is_number());
        assert!(lim["works"]["preserving_works"]["default"].is_number());

        let pre = FermState::pre(PreMethod::Malting);
        assert_eq!(state_view(&pre)["method"], json!("malting"));

        let dist = FermState::distillery(DistillSetting {
            base: DistillBase::Grain,
            saccharify: Saccharify::Acid,
            strain: Strain::Brewing1,
        });
        assert_eq!(state_view(&dist)["kind"], json!("distillery"));
        assert_eq!(state_view(&dist)["base"], json!("grain"));
        assert_eq!(state_view(&dist)["strain"], json!("brewing_1"));

        let vin = FermState::vinegar(VinegarSetting {
            method: AceticMethod::Tower,
            strain: AceticStrain::FastTower,
        });
        assert_eq!(state_view(&vin)["method"], json!("tower"));
        assert_eq!(state_view(&vin)["strain"], json!("fast_tower"));
    }
}
