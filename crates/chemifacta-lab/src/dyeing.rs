//! ORG1d dyeing bench: cut samples from the same wool and cotton cloth; oil
//! cotton; mordant, dye and soap by the old recipes; cut test pieces for the
//! old light, washing and rubbing tests; look at cloths and baths
//! (docs/core/ORG1d-1.md).
//!
//! All dyeing is `chemifacta_core::dyeing`. The cloths are
//! `Bench::dye_samples`; the reagent stocks, spent baths and the waste are
//! organic lots in `Bench::organic_lots`, so every element, the mass without
//! a reported composition and the charge stay on the bench. The player sees
//! balance readings and what is seen: the old books' words for the colour and
//! the fastness, never a composition. Every operation advances the bench
//! clock by [`operation_seconds`] (RT1). This crate holds no display text.

use chemifacta_core::{
    dyeing::{
        self, ClothSample, DyeError, Dyestuff, Fibre, Mordant, Reagent, WASTE_MATERIAL, data,
        fastness::{self, TestKind},
        process::{self, Liquors},
        view::{self, DyeView},
    },
    ledger::Ledger,
};

use crate::{Lab, LabError, model::*};

/// Manifest tag of the ORG1d dyeing bench (replay selects it).
pub const MODEL_TAG: &str = "ORG1d-dyeing-Hummel1885-Knecht1893-Matthews1920";

// Bench IDs (opaque; display names are catalog entries). The reagent stocks
// are `Reagent::stock_id`.
/// The cloths every sample is cut from.
pub const WOOL_STOCK: &str = "dye-wool";
pub const COTTON_STOCK: &str = "dye-cotton";
/// The dyehouse waste (carried liquor, rinses, test soap and white cloth).
pub const WASTE: &str = "dye-waste";
pub const BALANCE: &str = "dye-balance";

/// Prefix of a refusal's code in [`LabError::Invalid`].
pub const REFUSAL_PREFIX: &str = "dyeing refusal: ";
/// The refusal of a container already in use.
pub const OCCUPIED: &str = "occupied";

pub fn stock_cloth_id(fibre: Fibre) -> &'static str {
    match fibre {
        Fibre::Wool => WOOL_STOCK,
        Fibre::Cotton => COTTON_STOCK,
    }
}

fn refusal(code: &str) -> LabError {
    LabError::Invalid(format!("{REFUSAL_PREFIX}{code}"))
}

/// The code of a dyeing refusal (`None`: another error).
pub fn refusal_code(error: &LabError) -> Option<&str> {
    match error {
        LabError::Invalid(m) => m.strip_prefix(REFUSAL_PREFIX),
        _ => None,
    }
}

pub(crate) fn dye_error(e: DyeError) -> LabError {
    match e {
        DyeError::Refused(r) => refusal(r.code()),
        DyeError::Data(m) | DyeError::Balance(m) => LabError::Chemistry(m),
    }
}

fn ledger() -> Result<Ledger, LabError> {
    crate::organic::ledger()
}

fn settings() -> Result<&'static data::Settings, LabError> {
    data::settings().map_err(dye_error)
}

/// Time an operation needs on the dyeing bench, s, from the operation and the
/// cloth it works (the same value is added to the bench clock). `None` for
/// other operations; an operation without its cloth or recipe also gives
/// `None`.
pub fn operation_seconds(bench: &Bench, op: &Operation) -> Option<f64> {
    let time = &data::settings().ok()?.time;
    let recipes = data::recipes().ok()?;
    let wet = |s: f64| time.prepare_s + s + time.wash_dry_s;
    let cloth = |id: &str| bench.dye_samples.get(id);
    match op {
        Operation::CutCloth { .. } => Some(time.cut_s),
        Operation::OilCloth { .. } => Some(wet(recipes.oiling.seconds)),
        Operation::MordantCloth {
            cloth: id, mordant, ..
        } => {
            let c = cloth(id)?;
            let recipe = *recipes.for_mordant(c.fibre, c.oiled, *mordant).first()?;
            (*mordant != Mordant::None).then(|| wet(recipe.mordant_seconds))
        }
        Operation::DyeCloth {
            cloth: id,
            dyestuff,
            low_temperature,
            ..
        } => {
            let c = cloth(id)?;
            let recipe = recipes.find(c.fibre, c.oiled, c.mordant(), *dyestuff)?;
            let extra = match &recipe.low_temperature {
                Some(low) if *low_temperature => low.extra_seconds,
                _ => 0.0,
            };
            Some(wet(recipe.dye_seconds + extra))
        }
        Operation::SoapCloth { cloth: id, .. } => {
            let recipe = process::recipe_of(cloth(id)?).ok()?;
            Some(wet(recipe.soaping.as_ref()?.seconds))
        }
        Operation::TestLightFastness { weeks, .. } => {
            Some(time.test_prepare_s + f64::from(*weeks) * 7.0 * 86_400.0)
        }
        Operation::TestWashingFastness { .. } => {
            Some(time.test_prepare_s + recipes.washing_test.seconds)
        }
        Operation::TestRubbingFastness { .. } => Some(time.rubbing_s),
        Operation::ObserveDye { .. } => Some(time.observe_s),
        Operation::ReceiveDyePaste { .. } => Some(time.prepare_s),
        _ => None,
    }
}

/// FNV-1a of the dyeing recipes and settings (change detector for the replay
/// manifest; the reference colours do not enter a step).
pub(crate) fn data_fingerprint() -> String {
    let bytes = [data::RECIPES_SOURCE, data::SETTINGS_SOURCE].concat();
    let hash = bytes.bytes().fold(0xcbf29ce484222325_u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
    });
    format!("ORG1d-data-fnv1a64:{hash:016x}")
}

/// The standard dyeing bench: the stock wool and cotton cloth, the reagent
/// stocks [provisional amounts] and a balance.
pub fn standard_bench() -> Result<Bench, LabError> {
    let settings = settings()?;
    let ledger = ledger()?;
    let elements = chemifacta_core::element::ElementTable::builtin()
        .map_err(|e| LabError::Chemistry(e.to_string()))?;
    let mut bench = Bench::default();
    for (fibre, kg) in [
        (Fibre::Wool, settings.stocks.wool_cloth),
        (Fibre::Cotton, settings.stocks.cotton_cloth),
    ] {
        let cloth = process::stock_cloth(fibre, kg, &ledger, &elements).map_err(dye_error)?;
        bench
            .dye_samples
            .insert(stock_cloth_id(fibre).into(), cloth);
    }
    for reagent in Reagent::ALL {
        let lot = process::reagent_lot(reagent, settings.stocks.of(reagent), &ledger, &elements)
            .map_err(dye_error)?;
        bench.organic_lots.insert(reagent.stock_id().into(), lot);
    }
    bench.instruments.insert(
        BALANCE.into(),
        Instrument {
            kind: InstrumentKind::Balance,
            resolution: settings.balance.resolution_kg,
            random_half_width: settings.balance.random_half_width_kg,
            systematic_bias: 0.0,
            calibration: Calibration::Calibrated,
            uncalibrated_bias: 0.0,
        },
    );
    Ok(bench)
}

/// A fresh standard dyeing bench.
pub fn dyeing_lab(seed: u64) -> Result<Lab, LabError> {
    Lab::new_dyeing(standard_bench()?, seed)
}

/// What a wet step does to a cloth.
type WetStep<'a> = Box<
    dyn FnOnce(
            &ClothSample,
            &mut process::Stores,
            &Ledger,
            &chemifacta_core::element::ElementTable,
        ) -> Result<(ClothSample, Liquors), DyeError>
        + 'a,
>;

impl Lab {
    /// ORG1d apparatus: cloth samples and organic lots of reagents and baths.
    pub fn new_dyeing(bench: Bench, seed: u64) -> Result<Self, LabError> {
        let mut lab = Self::new_brine(bench, seed)?;
        lab.dyeing_mode = true;
        lab.manifest.model_version = "chemifacta-lab/0.1.0/model-9-dyeing".into();
        lab.manifest.models.push(MODEL_TAG.into());
        lab.manifest.models.push(data_fingerprint());
        Ok(lab)
    }

    fn dyeing(&self) -> Result<(), LabError> {
        if self.dyeing_mode {
            Ok(())
        } else {
            Err(LabError::Invalid(
                "use Lab::new_dyeing for the dyeing apparatus".into(),
            ))
        }
    }

    /// A container that nothing is in.
    fn free_dye_container(&self, b: &Bench, id: &str) -> Result<(), LabError> {
        let reserved = [WOOL_STOCK, COTTON_STOCK, WASTE]
            .into_iter()
            .chain(Reagent::ALL.iter().map(|r| r.stock_id()))
            .any(|x| x == id);
        if id.is_empty()
            || reserved
            || b.dye_samples.contains_key(id)
            || b.organic_lots.contains_key(id)
            || b.lots.contains_key(id)
            || b.vessels.contains_key(id)
        {
            return Err(refusal(OCCUPIED));
        }
        Ok(())
    }

    /// A cut sample or test piece (never the stock cloth).
    fn sample<'a>(&self, b: &'a Bench, id: &str) -> Result<&'a ClothSample, LabError> {
        if id == WOOL_STOCK || id == COTTON_STOCK {
            return Err(refusal(dyeing::Refusal::NoCloth.code()));
        }
        b.dye_samples
            .get(id)
            .ok_or_else(|| refusal(dyeing::Refusal::NoCloth.code()))
    }

    fn weigh_cloth(
        &self,
        b: &Bench,
        id: &str,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        let cloth = b
            .dye_samples
            .get(id)
            .ok_or_else(|| LabError::MissingVessel(id.into()))?;
        let kg = cloth
            .lot
            .mass_kg(&ledger()?, &self.chemistry.elements)
            .map_err(|e| LabError::Chemistry(e.to_string()))?;
        let balance = b
            .instruments
            .get(BALANCE)
            .ok_or_else(|| LabError::MissingEquipment(BALANCE.into()))?;
        r.measurements.push(crate::instruments::measure(
            kg,
            Unit::Kilogram,
            id,
            BALANCE,
            b.elapsed_s,
            balance,
            rng,
        )?);
        Ok(())
    }

    fn see(&self, r: &mut StepResult, id: &str, view: DyeView) {
        r.observations.push(Observation {
            vessel: id.into(),
            kind: ObservationKind::Dye(view),
        });
    }

    fn see_cloth(&self, b: &Bench, id: &str, r: &mut StepResult) -> Result<(), LabError> {
        let cloth = b
            .dye_samples
            .get(id)
            .ok_or_else(|| LabError::MissingVessel(id.into()))?;
        let seen = view::cloth_view(cloth).map_err(dye_error)?;
        self.see(r, id, DyeView::Cloth(seen));
        Ok(())
    }

    fn see_liquor(&self, b: &Bench, id: &str, r: &mut StepResult) -> Result<(), LabError> {
        let lot = b
            .organic_lots
            .get(id)
            .ok_or_else(|| refusal("nothing_to_see"))?;
        let seen = view::liquor_view(lot, &ledger()?, &self.chemistry.elements)
            .map_err(dye_error)?
            .ok_or_else(|| refusal("nothing_to_see"))?;
        self.see(r, id, DyeView::Liquor(seen));
        Ok(())
    }

    /// Add to the dyehouse waste.
    fn pour_waste(
        &self,
        b: &mut Bench,
        waste: chemifacta_core::organic::OrganicLot,
    ) -> Result<(), LabError> {
        debug_assert_eq!(waste.material, WASTE_MATERIAL);
        let ledger = ledger()?;
        let merged = match b.organic_lots.remove(WASTE) {
            Some(earlier) => earlier
                .merged(&waste, &ledger, &self.chemistry.elements)
                .map_err(|e| LabError::Chemistry(e.to_string()))?,
            None => waste,
        };
        b.organic_lots.insert(WASTE.into(), merged);
        Ok(())
    }

    /// 「布を切る」.
    pub(crate) fn cut_cloth(
        &self,
        b: &mut Bench,
        fibre: Fibre,
        to: &str,
        mass_kg: f64,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.dyeing()?;
        self.free_dye_container(b, to)?;
        let id = stock_cloth_id(fibre);
        let stock = b
            .dye_samples
            .get(id)
            .ok_or_else(|| refusal(dyeing::Refusal::Short.code()))?;
        let (piece, rest) =
            process::cut_sample(stock, mass_kg, &ledger()?, &self.chemistry.elements)
                .map_err(dye_error)?;
        b.dye_samples.insert(id.into(), rest);
        b.dye_samples.insert(to.into(), piece);
        self.advance(b, settings()?.time.cut_s)?;
        self.weigh_cloth(b, to, r, rng)
    }

    /// One wet step on a cloth: the new cloth, its spent bath and the waste.
    #[allow(clippy::too_many_arguments)]
    fn wet_step(
        &self,
        b: &mut Bench,
        cloth: &str,
        spent: &str,
        duration_s: Option<f64>,
        step: WetStep,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.dyeing()?;
        self.free_dye_container(b, spent)?;
        let current = self.sample(b, cloth)?.clone();
        let ledger = ledger()?;
        let (next, liquors) = step(
            &current,
            &mut b.organic_lots,
            &ledger,
            &self.chemistry.elements,
        )
        .map_err(dye_error)?;
        b.dye_samples.insert(cloth.into(), next);
        b.organic_lots.insert(spent.into(), liquors.spent);
        self.pour_waste(b, liquors.waste)?;
        let duration_s =
            duration_s.ok_or_else(|| LabError::Chemistry("no time for the step".into()))?;
        self.advance(b, duration_s)?;
        self.weigh_cloth(b, cloth, r, rng)?;
        self.see_cloth(b, cloth, r)?;
        self.see_liquor(b, spent, r)
    }

    /// The oil, mordant, dye and soap operations.
    pub(crate) fn wet_operation(
        &self,
        b: &mut Bench,
        op: &Operation,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        let duration_s = operation_seconds(b, op);
        let (cloth, spent, step): (&str, &str, WetStep) = match op {
            Operation::OilCloth { cloth, spent } => (cloth, spent, Box::new(process::oil)),
            Operation::MordantCloth {
                cloth,
                mordant,
                mordant_owf,
                tartar_owf,
                spent,
            } => {
                let (mordant, owf, tartar) = (*mordant, *mordant_owf, *tartar_owf);
                (
                    cloth,
                    spent,
                    Box::new(move |c, s, l, e| process::mordant(c, mordant, owf, tartar, s, l, e)),
                )
            }
            Operation::DyeCloth {
                cloth,
                dyestuff,
                dye_owf,
                lime_share,
                low_temperature,
                spent,
            } => {
                let (dye, owf, lime, low): (Dyestuff, f64, f64, bool) =
                    (*dyestuff, *dye_owf, *lime_share, *low_temperature);
                (
                    cloth,
                    spent,
                    Box::new(move |c, s, l, e| process::dye(c, dye, owf, lime, low, s, l, e)),
                )
            }
            Operation::SoapCloth { cloth, spent } => (cloth, spent, Box::new(process::soap)),
            _ => return Err(LabError::Chemistry("not a wet dyeing step".into())),
        };
        self.wet_step(b, cloth, spent, duration_s, step, r, rng)
    }

    /// 「堅牢度を調べる」: a test piece cut from a dyed cloth.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn fastness_test(
        &self,
        b: &mut Bench,
        op: &Operation,
        cloth: &str,
        piece: &str,
        piece_kg: f64,
        kind: TestKind,
        weeks: u32,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.dyeing()?;
        self.free_dye_container(b, piece)?;
        let ledger = ledger()?;
        let elements = &self.chemistry.elements;
        let current = self.sample(b, cloth)?;
        let (cut, rest) =
            fastness::cut_test_piece(current, piece_kg, &ledger, elements).map_err(dye_error)?;
        b.dye_samples.insert(cloth.into(), rest);
        let (tested, waste) = match kind {
            TestKind::Light => (fastness::light(&cut, weeks).map_err(dye_error)?, None),
            TestKind::Washing => {
                let mut wool = b
                    .dye_samples
                    .get(WOOL_STOCK)
                    .cloned()
                    .ok_or_else(|| refusal(dyeing::Refusal::Short.code()))?;
                let mut cotton = b
                    .dye_samples
                    .get(COTTON_STOCK)
                    .cloned()
                    .ok_or_else(|| refusal(dyeing::Refusal::Short.code()))?;
                let (tested, waste) = fastness::washing(
                    &cut,
                    &mut wool,
                    &mut cotton,
                    &mut b.organic_lots,
                    &ledger,
                    elements,
                )
                .map_err(dye_error)?;
                b.dye_samples.insert(WOOL_STOCK.into(), wool);
                b.dye_samples.insert(COTTON_STOCK.into(), cotton);
                (tested, Some(waste))
            }
            TestKind::Rubbing => {
                let mut cotton = b
                    .dye_samples
                    .get(COTTON_STOCK)
                    .cloned()
                    .ok_or_else(|| refusal(dyeing::Refusal::Short.code()))?;
                let (tested, waste) =
                    fastness::rubbing(&cut, &mut cotton, &ledger, elements).map_err(dye_error)?;
                b.dye_samples.insert(COTTON_STOCK.into(), cotton);
                (tested, Some(waste))
            }
        };
        let result = tested
            .test
            .clone()
            .ok_or_else(|| LabError::Chemistry("a test without a result".into()))?;
        b.dye_samples.insert(piece.into(), tested);
        if let Some(waste) = waste {
            self.pour_waste(b, waste)?;
        }
        let duration_s = operation_seconds(b, op)
            .ok_or_else(|| LabError::Chemistry("no time for the test".into()))?;
        self.advance(b, duration_s)?;
        self.weigh_cloth(b, piece, r, rng)?;
        self.see(r, piece, DyeView::Fastness(result));
        Ok(())
    }

    /// ORG1f 「実験台へ送る」: a works' 20 % alizarin paste joins the bench's
    /// paste stock (the recipes read the stock as that paste, so a sample of
    /// another strength is refused).
    pub(crate) fn receive_dye_paste(
        &self,
        b: &mut Bench,
        alizarin_mol: f64,
        water_mol: f64,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.dyeing()?;
        if !(alizarin_mol.is_finite() && alizarin_mol > 0.0)
            || !(water_mol.is_finite() && water_mol > 0.0)
        {
            return Err(LabError::Invalid("dyeing paste sample".into()));
        }
        let ledger = ledger()?;
        let elements = &self.chemistry.elements;
        let stock = Reagent::AlizarinPaste.stock_id();
        let sample = chemifacta_core::organic::OrganicLot::new(
            Reagent::AlizarinPaste.material(),
            "alizarin-works",
            vec![
                chemifacta_core::organic::OrganicComponent {
                    record: dyeing::ALIZARIN.into(),
                    phase: chemifacta_core::species::Phase::Solid,
                    mol: alizarin_mol,
                },
                chemifacta_core::organic::OrganicComponent {
                    record: dyeing::WATER.into(),
                    phase: chemifacta_core::species::Phase::Liquid,
                    mol: water_mol,
                },
            ],
            Vec::new(),
            &ledger,
            elements,
        )
        .map_err(|e| LabError::Chemistry(e.to_string()))?;
        let kg = sample
            .mass_kg(&ledger, elements)
            .map_err(|e| LabError::Chemistry(e.to_string()))?;
        let alizarin_kg = alizarin_mol
            * chemifacta_core::alizarin_works::molar_mass("C14H8O4", elements)
                .map_err(|e| LabError::Chemistry(e.to_string()))?;
        let paste = settings()?.dyestuffs.paste_alizarin_fraction;
        if (alizarin_kg / kg - paste).abs() > 1e-4 {
            return Err(LabError::Invalid("dyeing paste strength".into()));
        }
        let exchange = sample
            .element_mol(&ledger, elements)
            .map_err(|e| LabError::Chemistry(e.to_string()))?;
        let merged = match b.organic_lots.remove(stock) {
            Some(held) => held
                .merged(&sample, &ledger, elements)
                .map_err(|e| LabError::Chemistry(e.to_string()))?,
            None => sample,
        };
        b.organic_lots.insert(stock.into(), merged);
        let duration_s = settings()?.time.prepare_s;
        r.warnings.push(Warning::Organic(Box::new(
            crate::organic::OrganicEvaluation::ReceiveDyePaste {
                alizarin_mol,
                water_mol,
                duration_s,
                atmosphere_exchange_mol: exchange,
            },
        )));
        self.advance(b, duration_s)?;
        let balance = b
            .instruments
            .get(BALANCE)
            .ok_or_else(|| LabError::MissingEquipment(BALANCE.into()))?;
        r.measurements.push(crate::instruments::measure(
            kg,
            Unit::Kilogram,
            stock,
            BALANCE,
            b.elapsed_s,
            balance,
            rng,
        )?);
        Ok(())
    }

    /// 「観察する」: a cloth or a bath.
    pub(crate) fn observe_dye(
        &self,
        b: &mut Bench,
        target: &str,
        r: &mut StepResult,
    ) -> Result<(), LabError> {
        self.dyeing()?;
        if b.dye_samples.contains_key(target) {
            self.see_cloth(b, target, r)?;
        } else {
            self.see_liquor(b, target, r)?;
        }
        self.advance(b, settings()?.time.observe_s)
    }
}
