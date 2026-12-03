//! POLY1d regenerated-cellulose bench:
//! broadleaf & conifer pulping (sulfite vs soda), bleaching/alkali purification,
//! CS2 manufacture (Gerard retort vs Taylor electric furnace), viscose process
//! (steeping/aging DP, xanthation DS, ripening & gelation, spinning viscose
//! rayon & casting glycerin-plasticized cellophane), cuprammonium dope & stretch
//! spinning (with equipment/operating Cu & NH3 recovery, no research lock), plus
//! dope, tensile/elongation, specific gravity, and chemical identification tests.
//!
//! All chemistry is delegated to `chemifacta_core::cellulose`; true compositions
//! and fed-reagent accounting stay in `Warning::Cellulose`, redacted by
//! `StepResult::player_view`. Refusals return `LabError::Invalid("cellulose:<code>")`.

use std::collections::BTreeMap;

use chemifacta_core::{
    cellulose::{self as core, CelluloseError, Cs2Route, PulpMethod, Tables, WoodKind, data, view},
    organic::OrganicLot,
};
use serde::{Deserialize, Serialize};

use crate::{
    Bench, Calibration, Instrument, InstrumentKind, Lab, LabError, Operation, StepResult, Unit,
    instruments::measure,
};

pub const MODEL_TAG: &str =
    "POLY1d-cellulose-bench-USDA620-Thorpe1912-Brandenberger1925-Hartmann1929-NBS361";

pub const BROADLEAF_WOOD: &str = "cellulose-broadleaf-wood";
pub const CONIFER_WOOD: &str = "cellulose-conifer-wood";
pub const DISSOLVING_PULP: &str = "cellulose-dissolving-pulp";
pub const CHARCOAL: &str = "cellulose-charcoal";

pub const BALANCE: &str = "cellulose-balance";
pub const THERMOMETER: &str = "cellulose-thermometer";
pub const TENSILE_METER: &str = "cellulose-tensile-tester";
pub const WET_TENSILE_METER: &str = "cellulose-wet-tensile-tester";
pub const ELONGATION_METER: &str = "cellulose-elongation-tester";
pub const SALT_METER: &str = "cellulose-salt-tester";
pub const DS_METER: &str = "cellulose-ds-meter";
pub const DENSITY_METER: &str = "cellulose-density-meter";
pub const ELECTRICITY_METER: &str = "cellulose-electricity-meter";

/// Convert textile tenacity in g/denier to SI tensile stress in Pa:
/// 1 denier = 1 g / 9000 m, 1 gf = 0.00980665 N; the stress is the force times
/// the density over the mass per length, so one g/denier of a fibre of specific
/// gravity `sg` is `sg` × 1000 kg/m³ × 0.00980665 N × 9 × 10⁶ m/kg Pa
/// (POLY1d-3: the earlier constant left out the 1000 and was a thousand times
/// too small).
const GF_PER_DENIER_TO_PA_PER_SG: f64 = 0.009_806_65 * 9_000_000.0 * 1000.0;

/// Redacted backend truth of a cellulose bench step.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CelluloseEvaluation {
    pub operation: String,
    pub materials: BTreeMap<String, String>,
    pub fed_reagent_elements: BTreeMap<String, f64>,
}

impl CelluloseEvaluation {
    /// Positive elemental adjustments for auxiliary process reagents/air fed
    /// outside pre-stocked bench vessels (S, CaCO3, O2, bath salts, acid, NH3).
    pub fn atmosphere_exchange(&self) -> impl Iterator<Item = (&String, f64)> {
        self.fed_reagent_elements.iter().map(|(k, v)| (k, *v))
    }
}

/// What the player observes on the cellulose bench (no composition or text).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CelluloseObservation {
    pub lot: String,
    pub trial: String,
    pub appearance_code: String,
    pub verdict_code: String,
    pub density_measured: bool,
}

pub fn data_fingerprint() -> String {
    let tables = include_str!("../../../data/poly1d/cellulose-tables.toml");
    let settings = include_str!("../../../data/poly1d/cellulose.toml");
    let mut hash = 0xcbf29ce484222325_u64;
    for byte in tables.bytes().chain(settings.bytes()) {
        hash = (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3);
    }
    format!("POLY1d-data-fnv1a64:{hash:016x}")
}

pub(crate) fn cellulose_err(e: CelluloseError) -> LabError {
    let code = match e {
        CelluloseError::Refused(c) => c,
        CelluloseError::Data(_) | CelluloseError::Organic(_) => "bad",
    };
    LabError::Invalid(format!("cellulose:{code}"))
}

pub fn refusal_code(error: &LabError) -> Option<&str> {
    match error {
        LabError::Invalid(msg) => msg.strip_prefix("cellulose:"),
        _ => None,
    }
}

fn tables() -> Result<Tables, LabError> {
    Tables::builtin().map_err(cellulose_err)
}

fn settings() -> Result<&'static data::Settings, LabError> {
    Ok(tables()?.settings)
}

fn refusal(code: &'static str) -> LabError {
    cellulose_err(CelluloseError::Refused(code))
}

fn instrument(kind: InstrumentKind, resolution: f64, random_half_width: f64) -> Instrument {
    Instrument {
        kind,
        resolution,
        random_half_width,
        systematic_bias: 0.0,
        calibration: Calibration::Calibrated,
        uncalibrated_bias: 0.0,
    }
}

/// Standard POLY1d regenerated-cellulose bench [provisional stocks & instruments].
pub fn standard_bench() -> Result<Bench, LabError> {
    let t = tables()?;
    let st = &t.settings.bench;
    let ins = &t.settings.instruments;
    let mut bench = Bench::default();
    let stocks = [
        (
            BROADLEAF_WOOD,
            core::wood_lot(WoodKind::Broadleaf, st.broadleaf_wood_kg, "bench-stock", &t),
        ),
        (
            CONIFER_WOOD,
            core::wood_lot(WoodKind::Conifer, st.conifer_wood_kg, "bench-stock", &t),
        ),
        (
            DISSOLVING_PULP,
            core::dissolving_pulp_lot(2.0, "bench-stock", &t),
        ),
        (
            CHARCOAL,
            core::charcoal_lot(st.charcoal_kg, "bench-stock", &t),
        ),
    ];
    for (id, lot) in stocks {
        bench
            .organic_lots
            .insert(id.into(), lot.map_err(cellulose_err)?);
    }
    bench.instruments.insert(
        BALANCE.into(),
        instrument(
            InstrumentKind::Balance,
            ins.balance_resolution_kg,
            ins.balance_random_kg,
        ),
    );
    bench.instruments.insert(
        THERMOMETER.into(),
        instrument(
            InstrumentKind::Thermometer,
            ins.thermometer_resolution_k,
            ins.thermometer_random_k,
        ),
    );
    bench.instruments.insert(
        TENSILE_METER.into(),
        instrument(
            InstrumentKind::Balance,
            ins.tenacity_resolution_g_den * 1.50 * GF_PER_DENIER_TO_PA_PER_SG,
            ins.tenacity_random_g_den * 1.50 * GF_PER_DENIER_TO_PA_PER_SG,
        ),
    );
    bench.instruments.insert(
        WET_TENSILE_METER.into(),
        instrument(
            InstrumentKind::Balance,
            ins.tenacity_resolution_g_den * 1.50 * GF_PER_DENIER_TO_PA_PER_SG,
            ins.tenacity_random_g_den * 1.50 * GF_PER_DENIER_TO_PA_PER_SG,
        ),
    );
    bench.instruments.insert(
        ELONGATION_METER.into(),
        instrument(
            InstrumentKind::Balance,
            ins.elongation_resolution_pct / 100.0,
            ins.elongation_random_pct / 100.0,
        ),
    );
    bench.instruments.insert(
        SALT_METER.into(),
        instrument(
            InstrumentKind::Balance,
            ins.salt_index_resolution / 100.0,
            ins.salt_index_random / 100.0,
        ),
    );
    bench.instruments.insert(
        DS_METER.into(),
        instrument(InstrumentKind::Balance, 0.01, 0.01),
    );
    bench.instruments.insert(
        DENSITY_METER.into(),
        instrument(
            InstrumentKind::Hydrometer,
            ins.density_resolution,
            ins.density_random,
        ),
    );
    bench.instruments.insert(
        ELECTRICITY_METER.into(),
        instrument(InstrumentKind::ElectricityMeter, 0.01, 0.02),
    );
    Ok(bench)
}

pub fn cellulose_lab(seed: u64) -> Result<Lab, LabError> {
    Lab::new_cellulose(standard_bench()?, seed)
}

fn lot<'a>(b: &'a Bench, id: &str) -> Result<&'a OrganicLot, LabError> {
    b.organic_lots.get(id).ok_or_else(|| refusal("missing"))
}

fn empty(b: &Bench, ids: &[&str]) -> Result<(), LabError> {
    for i in 0..ids.len() {
        for j in i + 1..ids.len() {
            if ids[i] == ids[j] {
                return Err(refusal("container"));
            }
        }
    }
    for id in ids {
        if id.trim().is_empty() || b.organic_lots.contains_key(*id) {
            return Err(refusal("container"));
        }
    }
    Ok(())
}

struct Plan {
    next: Bench,
    duration_s: f64,
    measurements: Vec<crate::Measurement>,
    observations: Vec<crate::Observation>,
    evaluation: CelluloseEvaluation,
}

struct BenchBuilder {
    next: Bench,
    materials: BTreeMap<String, String>,
    fed_reagent_elements: BTreeMap<String, f64>,
}

impl BenchBuilder {
    fn new(b: &Bench) -> Self {
        Self {
            next: b.clone(),
            materials: BTreeMap::new(),
            fed_reagent_elements: BTreeMap::new(),
        }
    }
    fn put(&mut self, id: &str, lot: OrganicLot) {
        self.materials.insert(id.into(), lot.material.clone());
        self.next.organic_lots.insert(id.into(), lot);
    }
    fn keep_rest(&mut self, from: &str, used_kg: f64, t: &Tables) -> Result<OrganicLot, LabError> {
        let src = self
            .next
            .organic_lots
            .remove(from)
            .ok_or_else(|| refusal("missing"))?;
        let (taken, rest) = core::take_kg(&src, used_kg, t).map_err(cellulose_err)?;
        if let Some(r) = rest {
            self.put(from, r);
        }
        Ok(taken)
    }
}

fn appearance_token(code: view::AppearanceCode) -> &'static str {
    match code {
        view::AppearanceCode::TimberBillet => "timber_billet",
        view::AppearanceCode::ClearVolatileLiquid => "clear_volatile_liquid",
        view::AppearanceCode::SulfiteUnbleachedSheet => "sulfite_unbleached_sheet",
        view::AppearanceCode::SodaUnbleachedSheet => "soda_unbleached_sheet",
        view::AppearanceCode::WhiteDissolvingSheet => "white_dissolving_sheet",
        view::AppearanceCode::AlkaliCelluloseCrumbs => "alkali_cellulose_crumbs",
        view::AppearanceCode::OrangeXanthateCrumbs => "orange_xanthate_crumbs",
        view::AppearanceCode::AmberViscousDope => "amber_viscous_dope",
        view::AppearanceCode::GelledViscoseMass => "gelled_viscose_mass",
        view::AppearanceCode::DeepBlueCuoxamDope => "deep_blue_cuoxam_dope",
        view::AppearanceCode::LustrousViscoseYarn => "lustrous_viscose_yarn",
        view::AppearanceCode::FineCuoxamYarn => "fine_cuoxam_yarn",
        view::AppearanceCode::BrittleClearFilm => "brittle_clear_film",
        view::AppearanceCode::FlexibleCellophaneFilm => "flexible_cellophane_film",
        view::AppearanceCode::SpentLiquor => "spent_liquor",
    }
}

fn quality_token(q: Option<view::QualityCode>) -> &'static str {
    match q {
        Some(view::QualityCode::UnripenedViscose) => "unripened_viscose",
        Some(view::QualityCode::SpinnableViscose) => "spinnable_viscose",
        Some(view::QualityCode::OverripenedGel) => "overripened_gel",
        Some(view::QualityCode::StandardViscoseRayon) => "standard_viscose_rayon",
        Some(view::QualityCode::HighTenacityViscoseRayon) => "high_tenacity_viscose_rayon",
        Some(view::QualityCode::CuprammoniumFineRayon) => "cuprammonium_fine_rayon",
        Some(view::QualityCode::UnplasticizedBrittleFilm) => "unplasticized_brittle_film",
        Some(view::QualityCode::PlasticizedCellophane) => "plasticized_cellophane",
        Some(view::QualityCode::SpentOrWaste) => "spent_or_waste",
        None => "none",
    }
}

fn id_method_token(m: view::IdentificationMethod) -> &'static str {
    match m {
        view::IdentificationMethod::ConcentratedSulfuricAcid => "conc_h2so4",
        view::IdentificationMethod::CalciumThiocyanate70C => "ca_thiocyanate_70c",
        view::IdentificationMethod::FlameAndOdor => "flame_and_odor",
        view::IdentificationMethod::CellophaneFlex => "cellophane_flex",
    }
}

fn id_verdict_token(v: view::IdentificationVerdict) -> &'static str {
    match v {
        view::IdentificationVerdict::AcidYellowBrown => "acid_yellow_brown",
        view::IdentificationVerdict::AcidReddishBrown => "acid_reddish_brown",
        view::IdentificationVerdict::NoSpecificColor => "no_specific_color",
        view::IdentificationVerdict::InsolubleAt120DissolvesAt135 => "insol_120_dissolves_135",
        view::IdentificationVerdict::InsolubleInThiocyanate => "insoluble_thiocyanate",
        view::IdentificationVerdict::RapidFlamePaperOdor => "rapid_flame_paper_odor",
        view::IdentificationVerdict::NonFlammableLiquor => "non_flammable_liquor",
        view::IdentificationVerdict::PliableSheet => "pliable_sheet",
        view::IdentificationVerdict::CracksWhenFolded => "cracks_when_folded",
    }
}

fn obs(
    lot_id: &str,
    trial: &str,
    state: view::QualitativeState,
    verdict_override: Option<&str>,
    density_measured: bool,
) -> crate::Observation {
    crate::Observation {
        vessel: lot_id.into(),
        kind: crate::ObservationKind::Cellulose(CelluloseObservation {
            lot: lot_id.into(),
            trial: trial.into(),
            appearance_code: appearance_token(state.appearance).into(),
            verdict_code: verdict_override
                .unwrap_or_else(|| quality_token(state.quality))
                .into(),
            density_measured,
        }),
    }
}

fn record_thermometer(
    b: &Bench,
    lot_id: &str,
    temp_k: f64,
    at_s: f64,
    rng: &mut u64,
) -> Result<crate::Measurement, LabError> {
    let thm = b
        .instruments
        .get(THERMOMETER)
        .ok_or_else(|| refusal("instrument"))?;
    measure(temp_k, Unit::Kelvin, lot_id, THERMOMETER, at_s, thm, rng)
}

fn plan(b: &Bench, op: &Operation, rng: &mut u64) -> Result<Plan, LabError> {
    let t = tables()?;
    let s = &t.settings;
    let mut pb = BenchBuilder::new(b);
    let mut measurements = Vec::new();
    let mut observations = Vec::new();
    let duration_s;

    match op {
        Operation::PourCellulose { from, to, mass_kg } => {
            if from == to || to.trim().is_empty() {
                return Err(refusal("container"));
            }
            let src = lot(b, from)?;
            let mut dest_existing = b.organic_lots.get(to).cloned();
            if let Some(d) = &dest_existing
                && !core::pours_together(d, src)
            {
                return Err(refusal("pour"));
            }
            let taken = pb.keep_rest(from, *mass_kg, &t)?;
            let taken_kg = t.mass_kg(&taken).map_err(cellulose_err)?;
            let out = if let Some(d) = dest_existing.take() {
                d.merged(&taken, &t.ledger, &t.elements)
                    .map_err(|e| cellulose_err(e.into()))?
            } else {
                taken
            };
            pb.put(to, out);
            duration_s = s.time.pour_s;
            let bal = b
                .instruments
                .get(BALANCE)
                .ok_or_else(|| refusal("instrument"))?;
            measurements.push(measure(
                taken_kg,
                Unit::Kilogram,
                to,
                BALANCE,
                b.elapsed_s + duration_s,
                bal,
                rng,
            )?);
        }
        Operation::WeighCellulose { lot: id } => {
            let kg = t.mass_kg(lot(b, id)?).map_err(cellulose_err)?;
            duration_s = s.time.weigh_s;
            let bal = b
                .instruments
                .get(BALANCE)
                .ok_or_else(|| refusal("instrument"))?;
            measurements.push(measure(
                kg,
                Unit::Kilogram,
                id,
                BALANCE,
                b.elapsed_s + duration_s,
                bal,
                rng,
            )?);
        }
        Operation::MakeCs2Cellulose {
            charcoal,
            charcoal_kg,
            sulfur_kg,
            route,
            temperature_k,
            cs2_to,
            residue_to,
        } => {
            empty(b, &[cs2_to, residue_to])?;
            let res = core::make_cs2(
                lot(b, charcoal)?,
                *charcoal_kg,
                *sulfur_kg,
                *route,
                *temperature_k,
                &t,
            )
            .map_err(cellulose_err)?;
            let _ = pb.keep_rest(charcoal, *charcoal_kg, &t)?;
            pb.fed_reagent_elements = res.fed_reagent_elements;
            pb.put(cs2_to, res.cs2);
            pb.put(residue_to, res.residue);
            duration_s = s.time.make_cs2_s;
            let t_at = b.elapsed_s + duration_s;
            measurements.push(record_thermometer(b, cs2_to, *temperature_k, t_at, rng)?);
            if *route == Cs2Route::ElectricFurnace {
                let em = b
                    .instruments
                    .get(ELECTRICITY_METER)
                    .ok_or_else(|| refusal("instrument"))?;
                measurements.push(measure(
                    res.electric_kwh,
                    Unit::KilowattHour,
                    cs2_to,
                    ELECTRICITY_METER,
                    t_at,
                    em,
                    rng,
                )?);
            }
            let state = view::observe(pb.next.organic_lots.get(cs2_to).unwrap(), &t);
            observations.push(obs(cs2_to, "make_cs2", state, None, false));
        }
        Operation::CookPulpCellulose {
            wood,
            wood_kg,
            method,
            primary_reagent_kg,
            limestone_kg,
            water_kg,
            temperature_k,
            hours,
            pulp_to,
            liquor_to,
            offgas_to,
        } => {
            if *method == PulpMethod::Sulfite {
                let g_id = offgas_to.as_deref().ok_or_else(|| refusal("container"))?;
                empty(b, &[pulp_to, liquor_to, g_id])?;
            } else {
                empty(b, &[pulp_to, liquor_to])?;
            }
            let res = core::cook_pulp(
                lot(b, wood)?,
                *wood_kg,
                *method,
                *primary_reagent_kg,
                *limestone_kg,
                *water_kg,
                *temperature_k,
                *hours,
                &t,
            )
            .map_err(cellulose_err)?;
            let _ = pb.keep_rest(wood, *wood_kg, &t)?;
            pb.fed_reagent_elements = res.fed_reagent_elements;
            if let Some(gas) = res.offgas {
                let g_id = offgas_to.as_deref().ok_or_else(|| refusal("container"))?;
                pb.put(g_id, gas);
            }
            let state = view::observe(&res.pulp, &t);
            pb.put(pulp_to, res.pulp);
            pb.put(liquor_to, res.spent_liquor);
            duration_s = s.time.cook_pulp_s;
            let t_at = b.elapsed_s + duration_s;
            measurements.push(record_thermometer(b, pulp_to, *temperature_k, t_at, rng)?);
            observations.push(obs(pulp_to, "cook_pulp", state, None, false));
        }
        Operation::PurifyPulpCellulose {
            pulp,
            pulp_kg,
            bleach_powder_kg,
            naoh_kg,
            water_kg,
            purified_to,
            effluent_to,
        } => {
            empty(b, &[purified_to, effluent_to])?;
            let res = core::purify_pulp(
                lot(b, pulp)?,
                *pulp_kg,
                *bleach_powder_kg,
                *naoh_kg,
                *water_kg,
                &t,
            )
            .map_err(cellulose_err)?;
            let _ = pb.keep_rest(pulp, *pulp_kg, &t)?;
            pb.fed_reagent_elements = res.fed_reagent_elements;
            let state = view::observe(&res.dissolving_pulp, &t);
            pb.put(purified_to, res.dissolving_pulp);
            pb.put(effluent_to, res.wash_effluent);
            duration_s = s.time.purify_pulp_s;
            observations.push(obs(purified_to, "purify_pulp", state, None, false));
        }
        Operation::SteepAgeCellulose {
            pulp,
            pulp_kg,
            naoh_wt_pct,
            steep_liquor_kg,
            aging_temp_k,
            aging_hours,
            alkali_to,
            press_to,
        } => {
            empty(b, &[alkali_to, press_to])?;
            let res = core::steep_and_age(
                lot(b, pulp)?,
                *pulp_kg,
                *naoh_wt_pct,
                *steep_liquor_kg,
                *aging_temp_k,
                *aging_hours,
                &t,
            )
            .map_err(cellulose_err)?;
            let _ = pb.keep_rest(pulp, *pulp_kg, &t)?;
            pb.fed_reagent_elements = res.fed_reagent_elements;
            let state = view::observe(&res.alkali_cellulose, &t);
            pb.put(alkali_to, res.alkali_cellulose);
            pb.put(press_to, res.press_liquor);
            duration_s = s.time.steep_age_s;
            let t_at = b.elapsed_s + duration_s;
            measurements.push(record_thermometer(b, alkali_to, *aging_temp_k, t_at, rng)?);
            observations.push(obs(alkali_to, "steep_age", state, None, false));
        }
        Operation::XanthateCellulose {
            alkali,
            crumb_kg,
            cs2,
            cs2_kg,
            temperature_k,
            xanthate_to,
        } => {
            empty(b, &[xanthate_to])?;
            if let Some(cs2_id) = cs2 {
                let cs2_src = lot(b, cs2_id)?;
                if cs2_src.material != core::CS2_RECORD {
                    return Err(refusal("wrong_material"));
                }
            }
            let res = core::xanthate(lot(b, alkali)?, *crumb_kg, *cs2_kg, *temperature_k, &t)
                .map_err(cellulose_err)?;
            let _ = pb.keep_rest(alkali, *crumb_kg, &t)?;
            if let Some(cs2_id) = cs2 {
                let _ = pb.keep_rest(cs2_id, *cs2_kg, &t)?;
            } else {
                pb.fed_reagent_elements = res.fed_reagent_elements;
            }
            let state = view::observe(&res.xanthate, &t);
            pb.put(xanthate_to, res.xanthate);
            duration_s = s.time.xanthate_s;
            let t_at = b.elapsed_s + duration_s;
            measurements.push(record_thermometer(
                b,
                xanthate_to,
                *temperature_k,
                t_at,
                rng,
            )?);
            observations.push(obs(xanthate_to, "xanthate", state, None, false));
        }
        Operation::DissolveRipenCellulose {
            xanthate,
            xanthate_kg,
            naoh_kg,
            water_kg,
            ripening_temp_k,
            ripening_hours,
            viscose_to,
        } => {
            empty(b, &[viscose_to])?;
            let res = core::dissolve_and_ripen(
                lot(b, xanthate)?,
                *xanthate_kg,
                *naoh_kg,
                *water_kg,
                *ripening_temp_k,
                *ripening_hours,
                &t,
            )
            .map_err(cellulose_err)?;
            let _ = pb.keep_rest(xanthate, *xanthate_kg, &t)?;
            pb.fed_reagent_elements = res.fed_reagent_elements;
            let state = view::observe(&res.viscose, &t);
            pb.put(viscose_to, res.viscose);
            duration_s = s.time.dissolve_ripen_s;
            let t_at = b.elapsed_s + duration_s;
            measurements.push(record_thermometer(
                b,
                viscose_to,
                *ripening_temp_k,
                t_at,
                rng,
            )?);
            observations.push(obs(viscose_to, "dissolve_ripen", state, None, false));
        }
        Operation::SpinViscoseRayonCellulose {
            viscose,
            viscose_kg,
            bath,
            stretch_pct,
            desulfur_na2s_kg,
            rayon_to,
            offgas_to,
            spent_bath_to,
        } => {
            empty(b, &[rayon_to, offgas_to, spent_bath_to])?;
            let res = core::spin_viscose_rayon(
                lot(b, viscose)?,
                *viscose_kg,
                bath,
                *stretch_pct,
                *desulfur_na2s_kg,
                &t,
            )
            .map_err(cellulose_err)?;
            let _ = pb.keep_rest(viscose, *viscose_kg, &t)?;
            pb.fed_reagent_elements = res.fed_reagent_elements;
            let state = view::observe(&res.product, &t);
            pb.put(rayon_to, res.product);
            pb.put(offgas_to, res.offgas);
            pb.put(spent_bath_to, res.spent_bath);
            duration_s = s.time.spin_viscose_s;
            let t_at = b.elapsed_s + duration_s;
            measurements.push(record_thermometer(
                b,
                rayon_to,
                bath.temperature_k,
                t_at,
                rng,
            )?);
            observations.push(obs(rayon_to, "spin_viscose", state, None, false));
        }
        Operation::CastCellophaneCellulose {
            viscose,
            viscose_kg,
            bath,
            glycerin_bath_wt_pct,
            desulfur_na2s_kg,
            film_to,
            offgas_to,
            spent_bath_to,
        } => {
            empty(b, &[film_to, offgas_to, spent_bath_to])?;
            let res = core::cast_cellophane(
                lot(b, viscose)?,
                *viscose_kg,
                bath,
                *glycerin_bath_wt_pct,
                *desulfur_na2s_kg,
                &t,
            )
            .map_err(cellulose_err)?;
            let _ = pb.keep_rest(viscose, *viscose_kg, &t)?;
            pb.fed_reagent_elements = res.fed_reagent_elements;
            let state = view::observe(&res.product, &t);
            pb.put(film_to, res.product);
            pb.put(offgas_to, res.offgas);
            pb.put(spent_bath_to, res.spent_bath);
            duration_s = s.time.cast_cellophane_s;
            let t_at = b.elapsed_s + duration_s;
            measurements.push(record_thermometer(
                b,
                film_to,
                bath.temperature_k,
                t_at,
                rng,
            )?);
            observations.push(obs(film_to, "cast_cellophane", state, None, false));
        }
        Operation::PrepareCuprammoniumCellulose {
            pulp,
            pulp_kg,
            cuoh2_kg,
            nh3_aq_kg,
            nh3_wt_pct,
            dope_to,
        } => {
            empty(b, &[dope_to])?;
            let res = core::prepare_cuprammonium(
                lot(b, pulp)?,
                *pulp_kg,
                *cuoh2_kg,
                *nh3_aq_kg,
                *nh3_wt_pct,
                &t,
            )
            .map_err(cellulose_err)?;
            let _ = pb.keep_rest(pulp, *pulp_kg, &t)?;
            pb.fed_reagent_elements = res.fed_reagent_elements;
            let state = view::observe(&res.dope, &t);
            pb.put(dope_to, res.dope);
            duration_s = s.time.prepare_cupra_s;
            observations.push(obs(dope_to, "prepare_cupra", state, None, false));
        }
        Operation::SpinCuprammoniumCellulose {
            cuoxam,
            dope_kg,
            h2so4_bath_kg,
            wash_water_kg,
            stretch_factor,
            extra_recovery_vats,
            wash_temp_k,
            rayon_to,
            recovery_to,
            effluent_to,
        } => {
            empty(b, &[rayon_to, recovery_to, effluent_to])?;
            let res = core::spin_cuprammonium(
                lot(b, cuoxam)?,
                *dope_kg,
                *h2so4_bath_kg,
                *wash_water_kg,
                *stretch_factor,
                *extra_recovery_vats,
                *wash_temp_k,
                &t,
            )
            .map_err(cellulose_err)?;
            let _ = pb.keep_rest(cuoxam, *dope_kg, &t)?;
            pb.fed_reagent_elements = res.fed_reagent_elements;
            let state = view::observe(&res.rayon, &t);
            pb.put(rayon_to, res.rayon);
            pb.put(recovery_to, res.recovered_liquor);
            pb.put(effluent_to, res.waste_effluent);
            duration_s = s.time.spin_cupra_s;
            let t_at = b.elapsed_s + duration_s;
            measurements.push(record_thermometer(b, rayon_to, *wash_temp_k, t_at, rng)?);
            observations.push(obs(rayon_to, "spin_cupra", state, None, false));
        }
        Operation::MeasureCellulose { lot: id, wet } => {
            let l = lot(b, id)?;
            let state = view::observe(l, &t);
            if let Ok(dope) = view::measure_dope(l, &t) {
                if *wet {
                    return Err(refusal("wrong_material"));
                }
                duration_s = s.time.measure_dope_s;
                let t_at = b.elapsed_s + duration_s;
                let sm = b
                    .instruments
                    .get(SALT_METER)
                    .ok_or_else(|| refusal("instrument"))?;
                measurements.push(measure(
                    dope.salt_index / 100.0,
                    Unit::Fraction,
                    id,
                    SALT_METER,
                    t_at,
                    sm,
                    rng,
                )?);
                if let Some(ds) = dope.xanthate_ds {
                    let ds_m = b
                        .instruments
                        .get(DS_METER)
                        .ok_or_else(|| refusal("instrument"))?;
                    measurements.push(measure(ds, Unit::Fraction, id, DS_METER, t_at, ds_m, rng)?);
                }
                let visc_code = if dope.gelled {
                    "gelled"
                } else if dope.falling_ball_viscosity_s < 15.0 {
                    "viscosity_low"
                } else if dope.falling_ball_viscosity_s <= 80.0 {
                    "viscosity_spinnable"
                } else {
                    "viscosity_high"
                };
                observations.push(obs(id, "measure_dope", state, Some(visc_code), false));
            } else if let Ok(mech) = view::measure_mechanical(l, &t) {
                let sg = view::measure_specific_gravity(l, &t).map_err(cellulose_err)?;
                if *wet {
                    duration_s = s.time.measure_tensile_s;
                    let t_at = b.elapsed_s + duration_s;
                    let wm = b
                        .instruments
                        .get(WET_TENSILE_METER)
                        .ok_or_else(|| refusal("instrument"))?;
                    measurements.push(measure(
                        mech.wet_tenacity_g_per_denier * sg * GF_PER_DENIER_TO_PA_PER_SG,
                        Unit::Pascal,
                        id,
                        WET_TENSILE_METER,
                        t_at,
                        wm,
                        rng,
                    )?);
                    observations.push(obs(id, "measure_wet_fiber", state, None, false));
                } else {
                    duration_s = s.time.measure_tensile_s + s.time.measure_density_s;
                    let t_at = b.elapsed_s + duration_s;
                    let tm = b
                        .instruments
                        .get(TENSILE_METER)
                        .ok_or_else(|| refusal("instrument"))?;
                    measurements.push(measure(
                        mech.dry_tenacity_g_per_denier * sg * GF_PER_DENIER_TO_PA_PER_SG,
                        Unit::Pascal,
                        id,
                        TENSILE_METER,
                        t_at,
                        tm,
                        rng,
                    )?);
                    let em = b
                        .instruments
                        .get(ELONGATION_METER)
                        .ok_or_else(|| refusal("instrument"))?;
                    measurements.push(measure(
                        mech.breaking_elongation_percent / 100.0,
                        Unit::Fraction,
                        id,
                        ELONGATION_METER,
                        t_at,
                        em,
                        rng,
                    )?);
                    let dm = b
                        .instruments
                        .get(DENSITY_METER)
                        .ok_or_else(|| refusal("instrument"))?;
                    measurements.push(measure(
                        sg,
                        Unit::SpecificGravity,
                        id,
                        DENSITY_METER,
                        t_at,
                        dm,
                        rng,
                    )?);
                    observations.push(obs(id, "measure_fiber", state, None, true));
                }
            } else {
                return Err(refusal("wrong_material"));
            }
        }
        Operation::TestCelluloseIdentification { lot: id, method } => {
            let l = lot(b, id)?;
            let state = view::observe(l, &t);
            let verdict = view::test_identification(l, *method, &t).map_err(cellulose_err)?;
            duration_s = s.time.test_identify_s;
            observations.push(obs(
                id,
                id_method_token(*method),
                state,
                Some(id_verdict_token(verdict)),
                false,
            ));
        }
        Operation::ObserveCellulose { lot: id } => {
            let l = lot(b, id)?;
            let state = view::observe(l, &t);
            duration_s = s.time.observe_s;
            observations.push(obs(id, "look", state, None, false));
        }
        _ => return Err(LabError::Invalid("not a cellulose bench operation".into())),
    }

    Ok(Plan {
        next: pb.next,
        duration_s,
        measurements,
        observations,
        evaluation: CelluloseEvaluation {
            operation: format!("{op:?}")
                .split('{')
                .next()
                .unwrap_or("cellulose")
                .trim()
                .into(),
            materials: pb.materials,
            fed_reagent_elements: pb.fed_reagent_elements,
        },
    })
}

pub fn operation_seconds(bench: &Bench, op: &Operation) -> Option<f64> {
    let s = settings().ok()?;
    Some(match op {
        Operation::PourCellulose { .. } => s.time.pour_s,
        Operation::WeighCellulose { .. } => s.time.weigh_s,
        Operation::MakeCs2Cellulose { .. } => s.time.make_cs2_s,
        Operation::CookPulpCellulose { .. } => s.time.cook_pulp_s,
        Operation::PurifyPulpCellulose { .. } => s.time.purify_pulp_s,
        Operation::SteepAgeCellulose { .. } => s.time.steep_age_s,
        Operation::XanthateCellulose { .. } => s.time.xanthate_s,
        Operation::DissolveRipenCellulose { .. } => s.time.dissolve_ripen_s,
        Operation::SpinViscoseRayonCellulose { .. } => s.time.spin_viscose_s,
        Operation::CastCellophaneCellulose { .. } => s.time.cast_cellophane_s,
        Operation::PrepareCuprammoniumCellulose { .. } => s.time.prepare_cupra_s,
        Operation::SpinCuprammoniumCellulose { .. } => s.time.spin_cupra_s,
        Operation::MeasureCellulose { lot, wet } => {
            let is_dope = bench.organic_lots.get(lot).is_some_and(|l| {
                l.material == core::VISCOSE_RECORD
                    || l.material == core::CELLULOSE_XANTHATE_RECORD
                    || l.material == core::CUPRAMMONIUM_CELLULOSE_RECORD
            });
            if *wet {
                s.time.measure_tensile_s
            } else if is_dope {
                s.time.measure_dope_s
            } else {
                s.time.measure_tensile_s + s.time.measure_density_s
            }
        }
        Operation::TestCelluloseIdentification { .. } => s.time.test_identify_s,
        Operation::ObserveCellulose { .. } => s.time.observe_s,
        _ => return None,
    })
}

impl Lab {
    /// POLY1d apparatus: regenerated-cellulose & CS2 bench.
    pub fn new_cellulose(bench: Bench, seed: u64) -> Result<Self, LabError> {
        let mut lab = Self::new(bench, seed)?;
        lab.cellulose_mode = true;
        lab.manifest.model_version = "chemifacta-lab/0.1.0/model-17-cellulose".into();
        lab.manifest.models.push(data_fingerprint());
        lab.manifest.models.push(MODEL_TAG.into());
        Ok(lab)
    }

    pub(crate) fn apply_cellulose(
        &self,
        b: &mut Bench,
        op: &Operation,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        if !self.cellulose_mode {
            return Err(LabError::Invalid(
                "use Lab::new_cellulose for the cellulose bench".into(),
            ));
        }
        let mut p = plan(b, op, rng)?;
        p.next.elapsed_s += p.duration_s;
        *b = p.next;
        r.time_s = p.duration_s;
        r.measurements.extend(p.measurements);
        r.observations.extend(p.observations);
        r.warnings
            .push(crate::Warning::Cellulose(Box::new(p.evaluation)));
        Ok(())
    }
}
