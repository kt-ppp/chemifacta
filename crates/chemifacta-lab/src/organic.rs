//! ORG1c organic bench: pour spirits into a flask; distil coal tar into its
//! works cuts (the measured aggregate); distil ethanol and water by head
//! temperature; boil at total reflux and draw a head sample; take a
//! spirit's strength; work out the still's theoretical stages from the two
//! readings; look at a lot (docs/core/ORG1c.md).
//!
//! All chemistry is `chemifacta_core::organic_still`. Retort tars are the
//! metallurgy lots in `Bench::lots` (received, sampled and weighed as on the
//! metallurgy bench); distillates and spirits are structure-ID organic lots
//! in `Bench::organic_lots`. The still's holdup stays on the bench in
//! [`HOLDUP`]; uncondensed vapour leaves to the room. True compositions stay
//! in `Warning::Organic`, which `player_view` redacts; the player sees the
//! balance, thermometer and gravity readings and what is seen. Every
//! operation advances the bench clock by [`operation_seconds`] (RT1). This
//! crate holds no display text.

use std::collections::BTreeMap;

use chemifacta_core::{
    element::ElementTable,
    ledger::Ledger,
    metallurgy::{carbonization, lot::Lot, retort},
    organic::OrganicLot,
    organic_still::{
        self, SPIRIT_MIXTURE_MATERIAL, StillError, StillRun,
        binary::{self, BinaryStillSettings, RefluxRun, RefluxSettings, Spirit},
        data,
        tar::{self, TarStillSettings},
        view::{self, OrganicView},
    },
};
use serde::{Deserialize, Serialize};

use crate::{Lab, LabError, chemistry::finite, model::*};

/// Manifest tag of the ORG1c organic bench (replay selects it).
pub const MODEL_TAG: &str = "ORG1c-organic-still-Lunge1909-Roscoe1886-Rayleigh1902";

// Bench IDs (opaque; display names are catalog entries).
/// The retort tar vessel of the standard bench (a metallurgy lot).
pub const TAR: &str = "organic-retort-tar";
pub const ETHANOL: &str = "organic-ethanol";
pub const WATER: &str = "organic-water";
/// What the still head and condenser keep from every run.
pub const HOLDUP: &str = "organic-still-holdup";
pub const BALANCE: &str = "organic-balance";
pub const THERMOMETER: &str = "organic-thermometer";
pub const HYDROMETER: &str = "organic-hydrometer";
/// The container the still-stage calculation is reported under.
pub const CALCULATION: &str = "organic-still-calculation";
/// The derived "theoretical stages" of the calculation.
pub const STAGES: &str = "organic-still-stages";
/// The ethanol mass fraction worked out from a gravity reading.
pub const STRENGTH: &str = "organic-ethanol-fraction";

/// Backend truth of an organic bench operation (redacted from the player).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum OrganicEvaluation {
    Pour {
        mass_kg: f64,
        duration_s: f64,
    },
    CoalTar {
        settings: TarStillSettings,
        charge_kg: f64,
        run: Box<StillRun>,
        duration_s: f64,
        /// The vent leaving to the room (negative element amounts).
        atmosphere_exchange_mol: BTreeMap<String, f64>,
    },
    Spirit {
        settings: BinaryStillSettings,
        run: Box<StillRun>,
        duration_s: f64,
        atmosphere_exchange_mol: BTreeMap<String, f64>,
    },
    Reflux {
        settings: RefluxSettings,
        run: Box<RefluxRun>,
        duration_s: f64,
    },
    Strength {
        duration_s: f64,
    },
    Stages {
        stages: f64,
    },
    Observe {
        duration_s: f64,
    },
    /// ORG1f: a works' paste brought to the dyeing bench.
    ReceiveDyePaste {
        alizarin_mol: f64,
        water_mol: f64,
        duration_s: f64,
        /// The sample's elements, from outside the bench.
        atmosphere_exchange_mol: BTreeMap<String, f64>,
    },
}

impl OrganicEvaluation {
    /// Elements the bench gave (-) to the room.
    pub fn atmosphere_exchange(&self) -> BTreeMap<String, f64> {
        match self {
            Self::CoalTar {
                atmosphere_exchange_mol,
                ..
            }
            | Self::Spirit {
                atmosphere_exchange_mol,
                ..
            }
            | Self::ReceiveDyePaste {
                atmosphere_exchange_mol,
                ..
            } => atmosphere_exchange_mol.clone(),
            _ => BTreeMap::new(),
        }
    }
}

pub(crate) fn still(e: StillError) -> LabError {
    match e {
        StillError::Input(m) | StillError::Range(m) => LabError::Invalid(m.to_owned()),
        StillError::Data(m) | StillError::Balance(m) => LabError::Chemistry(m),
    }
}

pub(crate) fn ledger() -> Result<Ledger, LabError> {
    Ledger::builtin().map_err(|e| LabError::Chemistry(e.to_string()))
}

fn settings() -> Result<&'static data::Settings, LabError> {
    data::settings().map_err(still)
}

/// Time an operation needs on the organic bench, s, from the operation and
/// the lots it uses (the same value is added to the bench clock). `None` for
/// other operations; an operation the bench would refuse also gives `None`.
pub fn operation_seconds(bench: &Bench, op: &Operation) -> Option<f64> {
    let time = &data::settings().ok()?.time;
    let ledger = Ledger::builtin().ok()?;
    let elements = ElementTable::builtin().ok()?;
    match op {
        Operation::PourOrganic { .. } => Some(time.prepare_s),
        Operation::DistillCoalTar {
            source,
            charge_kg,
            settings,
            ..
        } => {
            let (charge, _) = tar::take_tar(bench.lots.get(source)?, *charge_kg, &elements).ok()?;
            let run = tar::distill(&charge, settings, &ledger, &elements).ok()?;
            organic_still::run_seconds(&run).ok()
        }
        Operation::DistillSpirit {
            charge, settings, ..
        } => {
            let run = binary::distill(
                bench.organic_lots.get(charge)?,
                settings,
                &ledger,
                &elements,
            )
            .ok()?;
            organic_still::run_seconds(&run).ok()
        }
        Operation::SampleAtTotalReflux { settings, .. } => {
            organic_still::reflux_seconds(settings).ok()
        }
        Operation::MeasureSpiritStrength { .. } => Some(time.strength_s),
        Operation::CalculateStillStages { .. } => Some(0.0),
        Operation::ObserveOrganic { .. } => Some(time.observe_s),
        _ => None,
    }
}

/// FNV-1a of the still data (change detector for the replay manifest).
pub(crate) fn data_fingerprint() -> String {
    let bytes = [
        data::TAR_SOURCE,
        data::VLE_SOURCE,
        data::THERMAL_SOURCE,
        data::DENSITY_SOURCE,
        data::SETTINGS_SOURCE,
    ]
    .concat();
    let hash = bytes.bytes().fold(0xcbf29ce484222325_u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
    });
    format!("ORG1c-data-fnv1a64:{hash:016x}")
}

/// The standard organic bench: the tar vessel of one B510 900 C pilot
/// carbonization (run by the retort model), ethanol and water [provisional
/// stocks], a balance, a thermometer and a hydrometer.
pub fn standard_bench() -> Result<Bench, LabError> {
    let all = settings()?;
    let elements = ElementTable::builtin().map_err(|e| LabError::Chemistry(e.to_string()))?;
    let ledger = ledger()?;
    let mut bench = Bench::default();
    let stock = &all.bench;
    let entry = carbonization::pilot()
        .map_err(crate::metallurgy::met)?
        .entries
        .iter()
        .find(|e| e.sample == stock.tar_coal_sample)
        .ok_or_else(|| LabError::Chemistry("no pilot coal for the tar stock".into()))?;
    let coal = Lot::coal(&entry.analysis(), stock.tar_coal_charge_kg, &elements)
        .map_err(crate::metallurgy::met)?;
    let program = retort::RetortSettings {
        heating_rate_k_per_min: carbonization::rate_for(1173.15, 120.0),
        final_temperature_k: 1173.15,
        hold_minutes: 360.0,
        pressure_pa: 101_325.0,
    };
    let coked = retort::carbonize(&coal, &program, &elements).map_err(crate::metallurgy::met)?;
    bench.lots.insert(TAR.into(), coked.tar_and_loss);
    for (id, material, spirit) in [
        (
            ETHANOL,
            binary::ETHANOL_RECORD,
            Spirit {
                ethanol_kg: stock.ethanol_kg,
                water_kg: 0.0,
            },
        ),
        (
            WATER,
            binary::WATER_RECORD,
            Spirit {
                ethanol_kg: 0.0,
                water_kg: stock.water_kg,
            },
        ),
    ] {
        let lot = binary::spirit_lot(material, "bench-stock", spirit, &ledger, &elements)
            .map_err(still)?
            .ok_or_else(|| LabError::Chemistry("empty stock".into()))?;
        bench.organic_lots.insert(id.into(), lot);
    }
    // Scenario instrument assumptions [provisional]: a 10 mg balance, a 0.1 K
    // thermometer, and the hydrometer of data/organic/organic.toml.
    let instrument = |kind, resolution, half| Instrument {
        kind,
        resolution,
        random_half_width: half,
        systematic_bias: 0.0,
        calibration: Calibration::Calibrated,
        uncalibrated_bias: 0.0,
    };
    bench.instruments.insert(
        BALANCE.into(),
        instrument(InstrumentKind::Balance, 1e-5, 1e-5),
    );
    bench.instruments.insert(
        THERMOMETER.into(),
        instrument(InstrumentKind::Thermometer, 0.1, 0.1),
    );
    bench.instruments.insert(
        HYDROMETER.into(),
        instrument(
            InstrumentKind::Hydrometer,
            all.strength.resolution,
            all.strength.random_half_width,
        ),
    );
    Ok(bench)
}

/// A fresh standard organic bench.
pub fn organic_lab(seed: u64) -> Result<Lab, LabError> {
    Lab::new_organic(standard_bench()?, seed)
}

/// A reading of a bench instrument (nothing without the instrument).
fn read(
    b: &Bench,
    truth: f64,
    unit: Unit,
    vessel: &str,
    instrument: &str,
    r: &mut StepResult,
    rng: &mut u64,
) -> Result<(), LabError> {
    if let Some(i) = b.instruments.get(instrument) {
        r.measurements.push(crate::instruments::measure(
            truth,
            unit,
            vessel,
            instrument,
            b.elapsed_s,
            i,
            rng,
        )?);
    }
    Ok(())
}

impl Lab {
    /// ORG1c apparatus: tar vessels on the metallurgy bench's lot handling,
    /// organic lots for spirits and distillates.
    pub fn new_organic(bench: Bench, seed: u64) -> Result<Self, LabError> {
        let mut lab = Self::new_brine(bench, seed)?;
        lab.metallurgy_mode = true;
        lab.organic_mode = true;
        lab.manifest.model_version = "chemifacta-lab/0.1.0/model-8-organic".into();
        lab.manifest.models.push(MODEL_TAG.into());
        lab.manifest.models.push(data_fingerprint());
        let elements = &lab.chemistry.elements;
        for lot in lab.state.lots.values() {
            lot.validate(elements).map_err(crate::metallurgy::met)?;
        }
        Ok(lab)
    }

    fn organic(&self) -> Result<(), LabError> {
        if self.organic_mode {
            Ok(())
        } else {
            Err(LabError::Invalid(
                "use Lab::new_organic for the organic apparatus".into(),
            ))
        }
    }

    fn report_organic(&self, r: &mut StepResult, e: OrganicEvaluation) {
        r.warnings.push(Warning::Organic(Box::new(e)));
    }

    fn organic_lot<'a>(&self, b: &'a Bench, id: &str) -> Result<&'a OrganicLot, LabError> {
        b.organic_lots
            .get(id)
            .ok_or_else(|| LabError::MissingVessel(id.into()))
    }

    /// Receivers and a residue container: distinct, named and empty.
    fn empty_containers(&self, b: &Bench, ids: &[&str]) -> Result<(), LabError> {
        for (i, id) in ids.iter().enumerate() {
            if id.is_empty() || ids[..i].contains(id) || *id == HOLDUP {
                return Err(LabError::Invalid("choose different receivers".into()));
            }
            if b.organic_lots.contains_key(*id)
                || b.lots.contains_key(*id)
                || b.vessels.contains_key(*id)
            {
                return Err(LabError::Invalid(format!("container {id} is not empty")));
            }
        }
        Ok(())
    }

    /// Put the run's products on the bench; returns the vent's elements as
    /// the (negative) exchange with the room.
    fn shelve(
        &self,
        b: &mut Bench,
        run: &StillRun,
        receivers: &[String],
        residue: &str,
        ledger: &Ledger,
    ) -> Result<BTreeMap<String, f64>, LabError> {
        let elements = &self.chemistry.elements;
        for (receiver, id) in run.receivers.iter().zip(receivers) {
            if let Some(lot) = &receiver.lot {
                b.organic_lots.insert(id.clone(), lot.clone());
            }
        }
        if let Some(lot) = &run.residue {
            b.organic_lots.insert(residue.into(), lot.clone());
        }
        if let Some(held) = &run.holdup {
            let merged = match b.organic_lots.remove(HOLDUP) {
                Some(mut earlier) => {
                    // Washings of several runs: one lot, its origin the last
                    // run's [simplification: no history of the film].
                    earlier.origin = held.origin.clone();
                    earlier
                        .merged(held, ledger, elements)
                        .map_err(|e| LabError::Chemistry(e.to_string()))?
                }
                None => held.clone(),
            };
            b.organic_lots.insert(HOLDUP.into(), merged);
        }
        let mut exchange = BTreeMap::new();
        if let Some(vent) = &run.vent {
            for (e, n) in vent
                .element_mol(ledger, elements)
                .map_err(|e| LabError::Chemistry(e.to_string()))?
            {
                exchange.insert(e, -n);
            }
        }
        Ok(exchange)
    }

    /// Balance readings of the cooled receivers and still residue.
    fn weigh_products(
        &self,
        b: &Bench,
        run: &StillRun,
        receivers: &[String],
        residue: &str,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        let ledger = ledger()?;
        let elements = &self.chemistry.elements;
        let lots = run
            .receivers
            .iter()
            .zip(receivers)
            .filter_map(|(x, id)| x.lot.as_ref().map(|l| (id.as_str(), l)))
            .chain(run.residue.as_ref().map(|l| (residue, l)));
        for (id, lot) in lots {
            let kg = lot
                .mass_kg(&ledger, elements)
                .map_err(|e| LabError::Chemistry(e.to_string()))?;
            read(b, kg, Unit::Kilogram, id, BALANCE, r, rng)?;
        }
        Ok(())
    }

    /// 「量る」 organic liquids into a flask.
    pub(crate) fn pour_organic(
        &self,
        b: &mut Bench,
        from: &str,
        to: &str,
        mass_kg: f64,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.organic()?;
        if from == to || to.is_empty() || to == HOLDUP {
            return Err(LabError::Invalid("pour into another container".into()));
        }
        if b.lots.contains_key(to) || b.vessels.contains_key(to) {
            return Err(LabError::Invalid(format!("container {to} is not empty")));
        }
        let ledger = ledger()?;
        let elements = &self.chemistry.elements;
        let chem = |e: chemifacta_core::organic::OrganicError| LabError::Chemistry(e.to_string());
        let source = self.organic_lot(b, from)?;
        let available = source.mass_kg(&ledger, elements).map_err(chem)?;
        if !(mass_kg.is_finite() && mass_kg > 0.0) || mass_kg > available * (1.0 + 1e-12) {
            return Err(LabError::Invalid("requested mass exceeds the lot".into()));
        }
        let all = mass_kg >= available * (1.0 - 1e-12);
        let (mut taken, rest) = if all {
            (source.clone(), None)
        } else {
            let (t, rest) = source
                .split(mass_kg / available, &ledger, elements)
                .map_err(chem)?;
            (t, Some(rest))
        };
        let mixed = match b.organic_lots.get(to) {
            Some(existing) => {
                let mut existing = existing.clone();
                if existing.material != taken.material {
                    binary::spirit_of(&existing, &ledger, elements)
                        .and_then(|_| binary::spirit_of(&taken, &ledger, elements))
                        .map_err(|_| LabError::Invalid("only spirits are mixed here".into()))?;
                    existing.material = SPIRIT_MIXTURE_MATERIAL.into();
                    taken.material = SPIRIT_MIXTURE_MATERIAL.into();
                }
                existing.merged(&taken, &ledger, elements).map_err(chem)?
            }
            None => taken,
        };
        b.organic_lots.remove(from);
        if let Some(rest) = rest {
            b.organic_lots.insert(from.into(), rest);
        }
        b.organic_lots.insert(to.into(), mixed);
        r.warnings.push(Warning::IdealDispensing);
        let duration_s = settings()?.time.prepare_s;
        self.advance(b, duration_s)?;
        read(b, mass_kg, Unit::Kilogram, to, BALANCE, r, rng)?;
        self.report_organic(
            r,
            OrganicEvaluation::Pour {
                mass_kg,
                duration_s,
            },
        );
        Ok(())
    }

    /// 「分留する」 (coal tar).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn distill_coal_tar(
        &self,
        b: &mut Bench,
        source: &str,
        charge_kg: f64,
        receivers: &[String],
        residue: &str,
        tar_settings: &TarStillSettings,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.organic()?;
        if receivers.len() != tar_settings.cut_temperatures_k.len() {
            return Err(LabError::Invalid("one receiver for each cut".into()));
        }
        let ids: Vec<&str> = receivers
            .iter()
            .map(String::as_str)
            .chain(std::iter::once(residue))
            .collect();
        self.empty_containers(b, &ids)?;
        let ledger = ledger()?;
        let elements = &self.chemistry.elements;
        let lot = b
            .lots
            .get(source)
            .ok_or_else(|| LabError::MissingVessel(source.into()))?;
        let (charge, rest) = tar::take_tar(lot, charge_kg, elements).map_err(still)?;
        let run = tar::distill(&charge, tar_settings, &ledger, elements).map_err(still)?;
        match rest {
            Some(rest) => b.lots.insert(source.into(), rest),
            None => b.lots.remove(source),
        };
        let exchange = self.shelve(b, &run, receivers, residue, &ledger)?;
        let duration_s = organic_still::run_seconds(&run).map_err(still)?;
        self.advance(b, duration_s)?;
        self.weigh_products(b, &run, receivers, residue, r, rng)?;
        self.report_organic(
            r,
            OrganicEvaluation::CoalTar {
                settings: tar_settings.clone(),
                charge_kg,
                run: Box::new(run),
                duration_s,
                atmosphere_exchange_mol: exchange,
            },
        );
        Ok(())
    }

    /// 「分留する」 (ethanol and water).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn distill_spirit(
        &self,
        b: &mut Bench,
        charge: &str,
        receivers: &[String],
        residue: &str,
        still_settings: &BinaryStillSettings,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.organic()?;
        if charge == HOLDUP {
            return Err(LabError::Invalid(
                "pour the holdup into a flask first".into(),
            ));
        }
        if receivers.len() != still_settings.cut_temperatures_k.len() {
            return Err(LabError::Invalid("one receiver for each cut".into()));
        }
        let ledger = ledger()?;
        let elements = &self.chemistry.elements;
        let feed = self.organic_lot(b, charge)?.clone();
        let run = binary::distill(&feed, still_settings, &ledger, elements).map_err(still)?;
        // The charge goes into the still; its flask is free again.
        b.organic_lots.remove(charge);
        let ids: Vec<&str> = receivers
            .iter()
            .map(String::as_str)
            .chain(std::iter::once(residue))
            .collect();
        self.empty_containers(b, &ids)?;
        let exchange = self.shelve(b, &run, receivers, residue, &ledger)?;
        let duration_s = organic_still::run_seconds(&run).map_err(still)?;
        self.advance(b, duration_s)?;
        // The head thermometer at the first drop (noted during the run), on
        // the receiver that took it.
        let first_receiver = run
            .receivers
            .iter()
            .zip(receivers)
            .find(|(x, _)| x.lot.is_some())
            .map(|(_, id)| id.as_str());
        if let (Some(first), Some(id)) = (run.first_drop_k, first_receiver) {
            read(b, first, Unit::Kelvin, id, THERMOMETER, r, rng)?;
        }
        self.weigh_products(b, &run, receivers, residue, r, rng)?;
        self.report_organic(
            r,
            OrganicEvaluation::Spirit {
                settings: still_settings.clone(),
                run: Box::new(run),
                duration_s,
                atmosphere_exchange_mol: exchange,
            },
        );
        Ok(())
    }

    /// 「全還流して留出液を取る」: the pot stays in the charge flask.
    pub(crate) fn sample_at_total_reflux(
        &self,
        b: &mut Bench,
        charge: &str,
        sample: &str,
        reflux: &RefluxSettings,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.organic()?;
        if charge == HOLDUP {
            return Err(LabError::Invalid(
                "pour the holdup into a flask first".into(),
            ));
        }
        if charge == sample {
            return Err(LabError::Invalid("choose different receivers".into()));
        }
        self.empty_containers(b, &[sample])?;
        let ledger = ledger()?;
        let elements = &self.chemistry.elements;
        let feed = self.organic_lot(b, charge)?;
        let run = binary::reflux_sample(feed, reflux, &ledger, elements).map_err(still)?;
        b.organic_lots.insert(charge.into(), run.residue.clone());
        b.organic_lots.insert(sample.into(), run.sample.clone());
        let duration_s = organic_still::reflux_seconds(reflux).map_err(still)?;
        self.advance(b, duration_s)?;
        read(
            b,
            run.head_temperature_k,
            Unit::Kelvin,
            sample,
            THERMOMETER,
            r,
            rng,
        )?;
        let kg = run
            .sample
            .mass_kg(&ledger, elements)
            .map_err(|e| LabError::Chemistry(e.to_string()))?;
        read(b, kg, Unit::Kilogram, sample, BALANCE, r, rng)?;
        self.report_organic(
            r,
            OrganicEvaluation::Reflux {
                settings: *reflux,
                run: Box::new(run),
                duration_s,
            },
        );
        Ok(())
    }

    /// 「比重で濃さを測る」: the hydrometer reads the gravity of a sample at
    /// 15 C, and the strength is worked out from that reading alone.
    pub(crate) fn measure_spirit_strength(
        &self,
        b: &mut Bench,
        lot: &str,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.organic()?;
        let ledger = ledger()?;
        let spirit =
            binary::spirit_of(self.organic_lot(b, lot)?, &ledger, &self.chemistry.elements)
                .map_err(still)?;
        if !b.instruments.contains_key(HYDROMETER) {
            return Err(LabError::MissingEquipment(HYDROMETER.into()));
        }
        let duration_s = settings()?.time.strength_s;
        self.advance(b, duration_s)?;
        let gravity = binary::specific_gravity(spirit.strength()).map_err(still)?;
        read(b, gravity, Unit::SpecificGravity, lot, HYDROMETER, r, rng)?;
        let gravity_reading = r
            .measurements
            .iter()
            .rfind(|m| m.instrument == HYDROMETER && m.vessel == lot)
            .cloned()
            .ok_or_else(|| LabError::MissingEquipment(HYDROMETER.into()))?;
        let (strength, per_gravity) =
            binary::strength_from_gravity(gravity_reading.value).map_err(still)?;
        // The reading's resolution and uncertainty carried to the strength.
        let resolution = (per_gravity * gravity_reading.resolution).max(f64::MIN_POSITIVE);
        let standard_uncertainty =
            (per_gravity * gravity_reading.standard_uncertainty).max(resolution / 12.0_f64.sqrt());
        r.measurements.push(Measurement {
            vessel: lot.into(),
            instrument: STRENGTH.into(),
            time_s: b.elapsed_s,
            value: strength,
            unit: Unit::Fraction,
            resolution,
            standard_uncertainty,
            maximum_error: (per_gravity * gravity_reading.maximum_error).max(standard_uncertainty),
            calibration: gravity_reading.calibration,
        });
        self.report_organic(r, OrganicEvaluation::Strength { duration_s });
        Ok(())
    }

    /// The still's theoretical stages from the pot's and the head sample's
    /// strength readings, with the hydrometer's uncertainty carried through.
    pub(crate) fn calculate_still_stages(
        &self,
        b: &mut Bench,
        pot_fraction: f64,
        distillate_fraction: f64,
        r: &mut StepResult,
    ) -> Result<(), LabError> {
        self.organic()?;
        finite(pot_fraction, "pot strength")?;
        finite(distillate_fraction, "distillate strength")?;
        let stages =
            binary::stages_from_strengths(pot_fraction, distillate_fraction).map_err(still)?;
        let i = b
            .instruments
            .get(HYDROMETER)
            .ok_or_else(|| LabError::MissingEquipment(HYDROMETER.into()))?;
        let bias = if i.calibration == Calibration::Calibrated {
            0.0
        } else {
            i.uncalibrated_bias.abs()
        };
        // The gravity reading's uncertainty, sqrt(a^2/3 + r^2/12 + b^2), and
        // bound, a + r/2 + |b|, carried to each strength through the table.
        let gravity_u =
            (i.random_half_width.powi(2) / 3.0 + i.resolution.powi(2) / 12.0 + bias.powi(2)).sqrt();
        let gravity_bound = i.random_half_width + i.resolution / 2.0 + bias;
        let per_gravity = |strength: f64| -> Result<f64, LabError> {
            let gravity = binary::specific_gravity(strength).map_err(still)?;
            Ok(binary::strength_from_gravity(gravity).map_err(still)?.1)
        };
        let (kp, kd) = (
            per_gravity(pot_fraction)?,
            per_gravity(distillate_fraction)?,
        );
        // Change of the stages for a change of one strength (one side only
        // where the other leaves the equilibrium's range).
        let slope = |dp: f64, dd: f64, h: f64| -> f64 {
            let at = |s: f64| {
                binary::stages_from_strengths(
                    pot_fraction + s * h * dp,
                    distillate_fraction + s * h * dd,
                )
                .ok()
            };
            match (at(1.0), at(-1.0)) {
                (Some(a), Some(c)) => (a - c).abs() / (2.0 * h),
                (Some(a), None) => (a - stages).abs() / h,
                (None, Some(c)) => (stages - c).abs() / h,
                (None, None) => f64::INFINITY,
            }
        };
        let h = (gravity_bound * kp.max(kd)).max(1e-5);
        let (sp, sd) = (slope(1.0, 0.0, h), slope(0.0, 1.0, h));
        let standard_uncertainty = (sp * kp * gravity_u).hypot(sd * kd * gravity_u);
        let maximum_error = (sp * kp + sd * kd) * gravity_bound;
        if !(standard_uncertainty.is_finite() && maximum_error.is_finite()) {
            return Err(LabError::Invalid(
                "strength readings too close to the edge of the equilibrium".into(),
            ));
        }
        // The smallest change of stages one step of the gravity reading makes.
        let resolution = ((sp * kp).max(sd * kd) * i.resolution).max(f64::MIN_POSITIVE);
        let standard_uncertainty = standard_uncertainty.max(resolution / 12.0_f64.sqrt());
        r.measurements.push(Measurement {
            vessel: CALCULATION.into(),
            instrument: STAGES.into(),
            time_s: b.elapsed_s,
            value: stages,
            unit: Unit::TheoreticalStages,
            resolution,
            standard_uncertainty,
            maximum_error: maximum_error.max(standard_uncertainty),
            calibration: i.calibration,
        });
        self.report_organic(r, OrganicEvaluation::Stages { stages });
        Ok(())
    }

    /// 「観察する」: a tar vessel or an organic lot.
    pub(crate) fn observe_organic(
        &self,
        b: &mut Bench,
        id: &str,
        r: &mut StepResult,
    ) -> Result<(), LabError> {
        self.organic()?;
        let ledger = ledger()?;
        let elements = &self.chemistry.elements;
        let seen: OrganicView = match (b.organic_lots.get(id), b.lots.get(id)) {
            (Some(lot), _) => view::view_lot(lot, &ledger, elements).map_err(still)?,
            (None, Some(lot)) => view::view_tar_source(lot).map_err(still)?,
            (None, None) => return Err(LabError::MissingVessel(id.into())),
        };
        r.observations.push(Observation {
            vessel: id.into(),
            kind: ObservationKind::Organic(seen),
        });
        let duration_s = settings()?.time.observe_s;
        self.report_organic(r, OrganicEvaluation::Observe { duration_s });
        self.advance(b, duration_s)
    }
}
