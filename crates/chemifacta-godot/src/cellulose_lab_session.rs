//! POLY1d-3 boundary of the regenerated-cellulose bench: cook wood into pulp,
//! purify it, make carbon disulfide, steep, xanthate and ripen it into viscose,
//! spin rayon and cast cellophane, dissolve pulp in a cuprammonium liquor and
//! spin it, and try, weigh and look at what is made
//! (docs/design/pet1-petroleum-polymers.md 「POLY1d-3 の文言」). Works are
//! grouped, the newest three, as the resin bench's (docs/process/POLY1c.md).
//!
//! Returns numbers, codes, container IDs, ledger material records and what is
//! seen or read, never a lot's composition or a backend result. The complete
//! laboratory record stays in this backend archive and is replay-validated on
//! restore.
//!
//! Screen choices that the design leaves to the worker, reported in
//! docs/process/POLY1d.md 6 章: the screen asks few numbers, so the rest of an
//! operation's inputs follow its asked ones by fixed ratios (`LIQUOR_RATIO`
//! and the like): the sulfur of a sulfite cook follows the limestone, the
//! sulfur of the retort the charcoal, the bleach of a purification the pulp,
//! the bath of a spinning the dope.
use chemifacta_core::cellulose::{
    self as core, Cs2Route, PulpMethod, SpinningBathSpec, Tables, data, view::IdentificationMethod,
};
use chemifacta_lab::{
    Calibration, ExperimentRecord, Lab, LabError, Measurement, ObservationKind, Operation,
    RecordedStep,
    cellulose::{self, operation_seconds},
};
use godot::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeSet;

const CELSIUS_ZERO_K: f64 = 273.15;
/// Works whose results the screen shows.
const MAXIMUM_SHOWN_BATCHES: usize = 3;
/// kg of sulfur per kg of charcoal in the retort (Gerard: 530 lb S to 242 lb
/// charcoal; docs/core/POLY1d-1.md).
const SULFUR_PER_CHARCOAL: f64 = 530.0 / 242.0;
/// The soda cook's liquor, kg of water per kg of wood.
const SODA_LIQUOR_RATIO: f64 = 6.0;
/// Bleaching powder and caustic soda of a purification, kg per kg of pulp,
/// and its wash water.
const BLEACH_PER_PULP: f64 = 0.16;
const NAOH_PER_PULP: f64 = 0.08;
const WASH_PER_PULP: f64 = 6.0;
/// The steeping liquor, kg per kg of pulp.
const STEEP_LIQUOR_RATIO: f64 = 10.0;
/// The ripening: ripening temperature, caustic soda and water per kg of
/// xanthate.
const RIPEN_TEMPERATURE_K: f64 = 291.15;
const RIPEN_NAOH_PER_XANTHATE: f64 = 0.2667;
const RIPEN_WATER_PER_XANTHATE: f64 = 4.0;
/// The xanthation temperature.
const XANTHATE_TEMPERATURE_K: f64 = 298.15;
/// The spinning bath of the viscose process (Müller bath), by weight, and its
/// mass per kg of dope; the desulfuring sodium sulfide per kg of dope.
const BATH: SpinningBathSpec = SpinningBathSpec {
    h2so4_wt_pct: 0.09,
    na2so4_wt_pct: 0.16,
    znso4_wt_pct: 0.01,
    glucose_wt_pct: 0.02,
    temperature_k: 318.15,
    bath_kg: 0.0,
};
const BATH_PER_DOPE: f64 = 4.0;
const NA2S_PER_DOPE: f64 = 0.02;
/// The glycerin bath of the cellophane, by weight.
const GLYCERIN_BATH: f64 = 0.045;
/// The cuprammonium liquor of a kg of dissolving pulp: copper hydroxide,
/// aqueous ammonia (25 %).
const CUOH2_PER_PULP: f64 = 0.56;
const AMMONIA_AQ_PER_PULP: f64 = 3.6;
const AMMONIA_WT: f64 = 0.25;
/// The acid bath and the wash water of the cuprammonium spinning, kg per kg
/// of dope.
const CUPRA_BATH_PER_DOPE: f64 = 0.45;
const CUPRA_WASH_PER_DOPE: f64 = 2.0;

/// The bench's stocks: container ID and the tag the screen names it by.
const STOCKS: [(&str, &str); 4] = [
    (cellulose::BROADLEAF_WOOD, "broadleaf_wood"),
    (cellulose::CONIFER_WOOD, "conifer_wood"),
    (cellulose::CHARCOAL, "charcoal"),
    (cellulose::DISSOLVING_PULP, "dissolving_pulp"),
];

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct WorkBatch {
    start: usize,
    end: usize,
    action: String,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct CelluloseFile {
    serial: u64,
    experiment: Option<ExperimentRecord>,
    /// The research notebook's claim the 「研究ノート」 column works on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    claim: Option<u64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    works: Vec<WorkBatch>,
}

/// One step of a work (the screen sends a JSON array). A container may be an
/// ID or `auto:<tag>` / `auto:<tag>:<number>`: the newest of that kind, also
/// one made earlier in the same work.
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum Step {
    Pour {
        from: String,
        #[serde(default)]
        to: Option<String>,
        grams: f64,
    },
    Weigh {
        lot: String,
    },
    Observe {
        lot: String,
    },
    /// 「二硫化炭素をつくる」: `route` is `retort` or `electric`.
    Cs2 {
        charcoal: String,
        grams: f64,
        route: String,
        temperature_c: f64,
    },
    /// 「亜硫酸で蒸解する」 / 「ソーダで蒸解する」: `method` is `sulfite`
    /// or `soda`. A sulfite cook asks the liquor (kg) and the limestone (g);
    /// a soda cook the caustic soda's strength (%).
    Cook {
        wood: String,
        grams: f64,
        method: String,
        #[serde(default)]
        liquor_kg: f64,
        #[serde(default)]
        limestone_grams: f64,
        #[serde(default)]
        naoh_percent: f64,
        temperature_c: f64,
        hours: f64,
    },
    /// 「パルプを精製する」.
    Purify {
        pulp: String,
        grams: f64,
    },
    /// 「アルカリに浸して老成させる」.
    Steep {
        pulp: String,
        grams: f64,
        naoh_percent: f64,
        temperature_c: f64,
        hours: f64,
    },
    /// 「二硫化炭素と反応させる」: `cs2` is a container (none: the
    /// reaction without it, which the bench refuses).
    Xanthate {
        alkali: String,
        grams: f64,
        #[serde(default)]
        cs2: Option<String>,
        cs2_percent: f64,
    },
    /// 「溶かして熟成させる」.
    Ripen {
        xanthate: String,
        grams: f64,
        hours: f64,
    },
    /// 「酸の浴に紡ぐ」.
    SpinViscose {
        viscose: String,
        grams: f64,
        stretch_percent: f64,
    },
    /// 「膜に流す」: with the glycerin bath or without it.
    Cast {
        viscose: String,
        grams: f64,
        glycerin: bool,
    },
    /// 「銅アンモニア液に溶かす」.
    Cupra {
        pulp: String,
        grams: f64,
    },
    /// 「銅アンモニア液を紡ぐ」.
    SpinCupra {
        cuoxam: String,
        grams: f64,
        stretch_percent: f64,
        extra_vats: bool,
        wash_temperature_c: f64,
    },
    /// 「糸と膜を試験する」: a dope's dope tests; a yarn's or film's
    /// strength, stretch, density and identification, dry or wet.
    Test {
        lot: String,
        #[serde(default)]
        wet: bool,
    },
}

/// A refusal the screen words (`code`), or an internal problem.
#[derive(Debug)]
enum Fail {
    Code(&'static str),
    Other(String),
}

impl From<String> for Fail {
    fn from(message: String) -> Self {
        Fail::Other(message)
    }
}

type Work = crate::background::Background<Result<(String, Vec<String>), Fail>>;

#[derive(GodotClass)]
#[class(base=RefCounted)]
pub(crate) struct CelluloseLabSession {
    file: CelluloseFile,
    live_lab: Option<Lab>,
    work: Option<Work>,
    estimates: crate::background::Tickets<Result<(String, Vec<String>), Fail>>,
    base: Base<RefCounted>,
}

#[godot_api]
impl IRefCounted for CelluloseLabSession {
    fn init(base: Base<RefCounted>) -> Self {
        Self {
            file: CelluloseFile::default(),
            live_lab: None,
            work: None,
            estimates: crate::background::Tickets::default(),
            base,
        }
    }
}

fn reason(error: impl std::fmt::Display) -> String {
    error.to_string()
}

fn classify(error: LabError) -> Fail {
    let code = match &error {
        LabError::MissingVessel(_) => Some("short"),
        _ => cellulose::refusal_code(&error).and_then(|c| match c {
            "missing"
            | "insufficient_material"
            | "insufficient_reagent"
            | "insufficient_combined_so2" => Some("short"),
            "wrong_material" => Some("kind"),
            "container" | "pour" => Some("container"),
            "temperature_out_of_range"
            | "cook_condition_out_of_range"
            | "aging_out_of_range"
            | "ripening_out_of_range"
            | "bath_out_of_range"
            | "spin_condition_out_of_range" => Some("temperature"),
            "viscose_gelled" | "over_ripened" => Some("gel"),
            "unripened" => Some("unripe"),
            "instrument" => Some("instrument"),
            "charge_out_of_range"
            | "liquor_ratio_out_of_range"
            | "steep_condition_out_of_range"
            | "stretch_out_of_range"
            | "glycerin_out_of_range"
            | "ammonia_out_of_range" => Some("input"),
            _ => None,
        }),
    };
    match code {
        Some(code) => Fail::Code(code),
        None => Fail::Other(error.to_string()),
    }
}

fn steps(file: &CelluloseFile) -> &[RecordedStep] {
    file.experiment.as_ref().map_or(&[], |r| &r.steps[..])
}

/// The containers the recorded steps made (or poured into).
fn made(file: &CelluloseFile) -> BTreeSet<&str> {
    steps(file)
        .iter()
        .flat_map(|s| match &s.operation {
            Operation::PourCellulose { to, .. } => vec![to.as_str()],
            Operation::MakeCs2Cellulose {
                cs2_to, residue_to, ..
            } => vec![cs2_to.as_str(), residue_to.as_str()],
            Operation::CookPulpCellulose {
                pulp_to,
                liquor_to,
                offgas_to,
                ..
            } => {
                let mut v = vec![pulp_to.as_str(), liquor_to.as_str()];
                v.extend(offgas_to.as_deref());
                v
            }
            Operation::PurifyPulpCellulose {
                purified_to,
                effluent_to,
                ..
            } => vec![purified_to.as_str(), effluent_to.as_str()],
            Operation::SteepAgeCellulose {
                alkali_to,
                press_to,
                ..
            } => vec![alkali_to.as_str(), press_to.as_str()],
            Operation::XanthateCellulose { xanthate_to, .. } => vec![xanthate_to.as_str()],
            Operation::DissolveRipenCellulose { viscose_to, .. } => vec![viscose_to.as_str()],
            Operation::SpinViscoseRayonCellulose {
                rayon_to,
                offgas_to,
                spent_bath_to,
                ..
            } => vec![
                rayon_to.as_str(),
                offgas_to.as_str(),
                spent_bath_to.as_str(),
            ],
            Operation::CastCellophaneCellulose {
                film_to,
                offgas_to,
                spent_bath_to,
                ..
            } => vec![film_to.as_str(), offgas_to.as_str(), spent_bath_to.as_str()],
            Operation::PrepareCuprammoniumCellulose { dope_to, .. } => vec![dope_to.as_str()],
            Operation::SpinCuprammoniumCellulose {
                rayon_to,
                recovery_to,
                effluent_to,
                ..
            } => vec![
                rayon_to.as_str(),
                recovery_to.as_str(),
                effluent_to.as_str(),
            ],
            _ => Vec::new(),
        })
        .collect()
}

/// A new container `cellulose-<tag>-<step>-<number>`: the 1-based step that
/// makes it, and its number among those of its tag in the order made (the
/// screen and the research notebook name it by this number).
fn new_id(file: &CelluloseFile, tag: &str) -> String {
    let number = made(file).iter().filter(|c| tag_of(c) == tag).count() + 1;
    format!("cellulose-{tag}-{}-{number}", steps(file).len() + 1)
}

/// The container's role: the bench stocks by name, else `<tag>` of
/// `cellulose-<tag>-<step>-<number>`.
fn tag_of(id: &str) -> &str {
    if let Some((_, tag)) = STOCKS.iter().find(|(stock, _)| *stock == id) {
        return tag;
    }
    let parts: Vec<&str> = id.split('-').collect();
    if parts.len() == 4
        && parts[0] == "cellulose"
        && parts[2].parse::<usize>().is_ok()
        && parts[3].parse::<u32>().is_ok()
    {
        return parts[1];
    }
    "received"
}

/// The step that made a container (0: a stock).
fn made_in(id: &str) -> usize {
    if STOCKS.iter().any(|(stock, _)| *stock == id) {
        return 0;
    }
    id.split('-')
        .nth(2)
        .and_then(|part| part.parse::<usize>().ok())
        .unwrap_or(0)
}

/// The number of a made container (`None`: a stock).
fn number_of(id: &str) -> Option<u32> {
    if STOCKS.iter().any(|(stock, _)| *stock == id) {
        return None;
    }
    id.strip_prefix("cellulose-")?
        .split('-')
        .nth(2)?
        .parse()
        .ok()
}

/// A container by ID, or `auto:<tag>[:<number>]`.
fn target(lab: &Lab, id: &str) -> Result<String, Fail> {
    let Some(wanted) = id.strip_prefix("auto:") else {
        return if id.is_empty() {
            Err(Fail::Code("short"))
        } else {
            Ok(id.to_owned())
        };
    };
    let (tag, number) = match wanted.split_once(':') {
        Some((tag, k)) => (
            tag,
            Some(k.parse::<u32>().map_err(|_| Fail::Code("input"))?),
        ),
        None => (wanted, None),
    };
    lab.state()
        .organic_lots
        .keys()
        .filter(|c| tag_of(c) == tag && number.is_none_or(|k| number_of(c) == Some(k)))
        .max_by_key(|c| (made_in(c), (*c).clone()))
        .cloned()
        .ok_or(Fail::Code("short"))
}

fn kg(grams: f64) -> Result<f64, Fail> {
    if grams.is_finite() && grams > 0.0 {
        Ok(grams * 1e-3)
    } else {
        Err(Fail::Code("input"))
    }
}

fn celsius(c: f64) -> Result<f64, Fail> {
    if c.is_finite() {
        Ok(c + CELSIUS_ZERO_K)
    } else {
        Err(Fail::Code("input"))
    }
}

fn percent(p: f64) -> Result<f64, Fail> {
    if p.is_finite() && p >= 0.0 {
        Ok(p / 100.0)
    } else {
        Err(Fail::Code("input"))
    }
}

fn hours(h: f64) -> Result<f64, Fail> {
    if h.is_finite() && h >= 0.0 {
        Ok(h)
    } else {
        Err(Fail::Code("input"))
    }
}

/// The operations a step asks for on the bench as it is now (a test is
/// several readings of one piece).
fn operations(file: &CelluloseFile, lab: &Lab, step: &Step) -> Result<Vec<Operation>, Fail> {
    Ok(match step {
        Step::Pour { from, to, grams } => vec![Operation::PourCellulose {
            from: target(lab, from)?,
            to: match to.as_deref().filter(|s| !s.is_empty()) {
                Some(to) => target(lab, to)?,
                None => new_id(file, "piece"),
            },
            mass_kg: kg(*grams)?,
        }],
        Step::Weigh { lot } => vec![Operation::WeighCellulose {
            lot: target(lab, lot)?,
        }],
        Step::Observe { lot } => vec![Operation::ObserveCellulose {
            lot: target(lab, lot)?,
        }],
        Step::Cs2 {
            charcoal,
            grams,
            route,
            temperature_c,
        } => {
            let route = match route.as_str() {
                "retort" => Cs2Route::Retort,
                "electric" => Cs2Route::ElectricFurnace,
                _ => return Err(Fail::Code("input")),
            };
            let charcoal_kg = kg(*grams)?;
            vec![Operation::MakeCs2Cellulose {
                charcoal: target(lab, charcoal)?,
                charcoal_kg,
                sulfur_kg: charcoal_kg * SULFUR_PER_CHARCOAL,
                route,
                temperature_k: celsius(*temperature_c)?,
                cs2_to: new_id(file, "cs2"),
                residue_to: new_id(file, "residue"),
            }]
        }
        Step::Cook {
            wood,
            grams,
            method,
            liquor_kg,
            limestone_grams,
            naoh_percent,
            temperature_c,
            hours: cook_hours,
        } => {
            let wood_kg = kg(*grams)?;
            let (method, primary_reagent_kg, limestone_kg, water_kg, offgas_to) =
                match method.as_str() {
                    "sulfite" => {
                        // The sulfite acid is made of burnt sulfur and the
                        // limestone: the sulfur follows the limestone (two
                        // of sulfur to a calcium, with the bench's excess).
                        let tables = Tables::builtin().map_err(reason)?;
                        let limestone_kg = kg(*limestone_grams)?;
                        let ca_mol = limestone_kg
                            / tables
                                .molar_kg("CaCO3")
                                .map_err(|e| Fail::Other(e.to_string()))?;
                        let sulfur_kg = 2.0
                            * ca_mol
                            * tables
                                .atomic_kg("S")
                                .map_err(|e| Fail::Other(e.to_string()))?
                            * tables.settings.pulp.sulfite_ca_hso3_excess_factor;
                        (
                            PulpMethod::Sulfite,
                            sulfur_kg,
                            limestone_kg,
                            if liquor_kg.is_finite() && *liquor_kg > 0.0 {
                                *liquor_kg
                            } else {
                                return Err(Fail::Code("input"));
                            },
                            Some(new_id(file, "offgas")),
                        )
                    }
                    "soda" => {
                        let water_kg = wood_kg * SODA_LIQUOR_RATIO;
                        (
                            PulpMethod::Soda,
                            water_kg * percent(*naoh_percent)?,
                            0.0,
                            water_kg,
                            None,
                        )
                    }
                    _ => return Err(Fail::Code("input")),
                };
            vec![Operation::CookPulpCellulose {
                wood: target(lab, wood)?,
                wood_kg,
                method,
                primary_reagent_kg,
                limestone_kg,
                water_kg,
                temperature_k: celsius(*temperature_c)?,
                hours: hours(*cook_hours)?,
                pulp_to: new_id(file, "pulp"),
                liquor_to: new_id(file, "liquor"),
                offgas_to,
            }]
        }
        Step::Purify { pulp, grams } => {
            let pulp_kg = kg(*grams)?;
            vec![Operation::PurifyPulpCellulose {
                pulp: target(lab, pulp)?,
                pulp_kg,
                bleach_powder_kg: pulp_kg * BLEACH_PER_PULP,
                naoh_kg: pulp_kg * NAOH_PER_PULP,
                water_kg: pulp_kg * WASH_PER_PULP,
                purified_to: new_id(file, "dissolving"),
                effluent_to: new_id(file, "effluent"),
            }]
        }
        Step::Steep {
            pulp,
            grams,
            naoh_percent,
            temperature_c,
            hours: aging_hours,
        } => {
            let pulp_kg = kg(*grams)?;
            vec![Operation::SteepAgeCellulose {
                pulp: target(lab, pulp)?,
                pulp_kg,
                naoh_wt_pct: percent(*naoh_percent)?,
                steep_liquor_kg: pulp_kg * STEEP_LIQUOR_RATIO,
                aging_temp_k: celsius(*temperature_c)?,
                aging_hours: hours(*aging_hours)?,
                alkali_to: new_id(file, "alkali"),
                press_to: new_id(file, "press"),
            }]
        }
        Step::Xanthate {
            alkali,
            grams,
            cs2,
            cs2_percent,
        } => {
            let crumb_kg = kg(*grams)?;
            let tables = Tables::builtin().map_err(reason)?;
            // The charge is told on the cellulose in the crumb.
            let cellulose_kg = crumb_kg * tables.settings.viscose.pressed_cellulose_wt_pct;
            let cs2 = match cs2.as_deref().filter(|s| !s.is_empty()) {
                Some(c) => Some(target(lab, c)?),
                None => None,
            };
            vec![Operation::XanthateCellulose {
                alkali: target(lab, alkali)?,
                crumb_kg,
                cs2,
                cs2_kg: cellulose_kg * percent(*cs2_percent)?,
                temperature_k: XANTHATE_TEMPERATURE_K,
                xanthate_to: new_id(file, "xanthate"),
            }]
        }
        Step::Ripen {
            xanthate,
            grams,
            hours: ripening_hours,
        } => {
            let xanthate_kg = kg(*grams)?;
            vec![Operation::DissolveRipenCellulose {
                xanthate: target(lab, xanthate)?,
                xanthate_kg,
                naoh_kg: xanthate_kg * RIPEN_NAOH_PER_XANTHATE,
                water_kg: xanthate_kg * RIPEN_WATER_PER_XANTHATE,
                ripening_temp_k: RIPEN_TEMPERATURE_K,
                ripening_hours: hours(*ripening_hours)?,
                viscose_to: new_id(file, "viscose"),
            }]
        }
        Step::SpinViscose {
            viscose,
            grams,
            stretch_percent,
        } => {
            let viscose_kg = kg(*grams)?;
            vec![Operation::SpinViscoseRayonCellulose {
                viscose: target(lab, viscose)?,
                viscose_kg,
                bath: SpinningBathSpec {
                    bath_kg: viscose_kg * BATH_PER_DOPE,
                    ..BATH
                },
                stretch_pct: if stretch_percent.is_finite() {
                    *stretch_percent
                } else {
                    return Err(Fail::Code("input"));
                },
                desulfur_na2s_kg: viscose_kg * NA2S_PER_DOPE,
                rayon_to: new_id(file, "rayon"),
                offgas_to: new_id(file, "offgas"),
                spent_bath_to: new_id(file, "bath"),
            }]
        }
        Step::Cast {
            viscose,
            grams,
            glycerin,
        } => {
            let viscose_kg = kg(*grams)?;
            vec![Operation::CastCellophaneCellulose {
                viscose: target(lab, viscose)?,
                viscose_kg,
                bath: SpinningBathSpec {
                    bath_kg: viscose_kg * BATH_PER_DOPE,
                    ..BATH
                },
                glycerin_bath_wt_pct: if *glycerin { GLYCERIN_BATH } else { 0.0 },
                desulfur_na2s_kg: viscose_kg * NA2S_PER_DOPE,
                film_to: new_id(file, "film"),
                offgas_to: new_id(file, "offgas"),
                spent_bath_to: new_id(file, "bath"),
            }]
        }
        Step::Cupra { pulp, grams } => {
            let pulp_kg = kg(*grams)?;
            vec![Operation::PrepareCuprammoniumCellulose {
                pulp: target(lab, pulp)?,
                pulp_kg,
                cuoh2_kg: pulp_kg * CUOH2_PER_PULP,
                nh3_aq_kg: pulp_kg * AMMONIA_AQ_PER_PULP,
                nh3_wt_pct: AMMONIA_WT,
                dope_to: new_id(file, "cuoxam"),
            }]
        }
        Step::SpinCupra {
            cuoxam,
            grams,
            stretch_percent,
            extra_vats,
            wash_temperature_c,
        } => {
            let dope_kg = kg(*grams)?;
            vec![Operation::SpinCuprammoniumCellulose {
                cuoxam: target(lab, cuoxam)?,
                dope_kg,
                h2so4_bath_kg: dope_kg * CUPRA_BATH_PER_DOPE,
                wash_water_kg: dope_kg * CUPRA_WASH_PER_DOPE,
                stretch_factor: if stretch_percent.is_finite() {
                    *stretch_percent
                } else {
                    return Err(Fail::Code("input"));
                },
                extra_recovery_vats: *extra_vats,
                wash_temp_k: celsius(*wash_temperature_c)?,
                rayon_to: new_id(file, "rayon"),
                recovery_to: new_id(file, "recovery"),
                effluent_to: new_id(file, "effluent"),
            }]
        }
        Step::Test { lot, wet } => {
            let id = target(lab, lot)?;
            let l = lab
                .state()
                .organic_lots
                .get(&id)
                .ok_or(Fail::Code("short"))?;
            let fibre = matches!(
                l.material.as_str(),
                core::VISCOSE_RAYON_RECORD
                    | core::CUPRAMMONIUM_RAYON_RECORD
                    | core::CELLOPHANE_RECORD
            );
            let mut ops = vec![Operation::MeasureCellulose {
                lot: id.clone(),
                wet: *wet,
            }];
            // What the piece is, told by the acid, the thiocyanate and the
            // flame: with the dry test.
            if fibre && !*wet {
                for method in [
                    IdentificationMethod::ConcentratedSulfuricAcid,
                    IdentificationMethod::CalciumThiocyanate70C,
                    IdentificationMethod::FlameAndOdor,
                ] {
                    ops.push(Operation::TestCelluloseIdentification {
                        lot: id.clone(),
                        method,
                    });
                }
            }
            ops
        }
    })
}

/// The kind of a recorded operation and the containers it drew on.
fn kind_of(op: &Operation) -> (&'static str, Vec<&str>) {
    match op {
        Operation::PourCellulose { from, .. } => ("pour", vec![from]),
        Operation::WeighCellulose { lot } => ("weigh", vec![lot]),
        Operation::ObserveCellulose { lot } => ("observe", vec![lot]),
        Operation::MakeCs2Cellulose {
            charcoal, route, ..
        } => (
            match route {
                Cs2Route::Retort => "cs2_retort",
                Cs2Route::ElectricFurnace => "cs2_electric",
            },
            vec![charcoal],
        ),
        Operation::CookPulpCellulose { wood, method, .. } => (
            match method {
                PulpMethod::Sulfite => "cook_sulfite",
                PulpMethod::Soda => "cook_soda",
            },
            vec![wood],
        ),
        Operation::PurifyPulpCellulose { pulp, .. } => ("purify", vec![pulp]),
        Operation::SteepAgeCellulose { pulp, .. } => ("steep", vec![pulp]),
        Operation::XanthateCellulose { alkali, cs2, .. } => {
            let mut inputs = vec![alkali.as_str()];
            inputs.extend(cs2.as_deref());
            ("xanthate", inputs)
        }
        Operation::DissolveRipenCellulose { xanthate, .. } => ("ripen", vec![xanthate]),
        Operation::SpinViscoseRayonCellulose { viscose, .. } => ("spin_viscose", vec![viscose]),
        Operation::CastCellophaneCellulose { viscose, .. } => ("cast", vec![viscose]),
        Operation::PrepareCuprammoniumCellulose { pulp, .. } => ("cupra", vec![pulp]),
        Operation::SpinCuprammoniumCellulose { cuoxam, .. } => ("spin_cupra", vec![cuoxam]),
        Operation::MeasureCellulose { lot, .. }
        | Operation::TestCelluloseIdentification { lot, .. } => ("test", vec![lot]),
        _ => ("other", Vec::new()),
    }
}

/// A reading as the research notebook holds it, with the container it names.
fn reading(m: &Measurement) -> Value {
    json!({
        "at": m.vessel,
        "vessel": m.vessel,
        "container": named(&m.vessel),
        "instrument": m.instrument,
        "value": m.value,
        "unit": m.unit,
        "standard_uncertainty": m.standard_uncertainty,
        "maximum_error": m.maximum_error,
        "resolution": m.resolution,
        "calibrated": m.calibration == Calibration::Calibrated,
    })
}

fn named(id: &str) -> Value {
    json!({"id": id, "tag": tag_of(id), "number": number_of(id)})
}

/// The conditions a step was set to, as the screen shows them.
fn set_of(op: &Operation) -> Value {
    let c = |k: f64| ((k - CELSIUS_ZERO_K) * 1e9).round() / 1e9;
    match op {
        Operation::MakeCs2Cellulose { temperature_k, .. } => {
            json!({"temperature_c": c(*temperature_k)})
        }
        Operation::CookPulpCellulose {
            temperature_k,
            hours,
            ..
        } => json!({"temperature_c": c(*temperature_k), "hours": hours}),
        Operation::SteepAgeCellulose {
            naoh_wt_pct,
            aging_temp_k,
            aging_hours,
            ..
        } => json!({
            "naoh_percent": (naoh_wt_pct * 1e8).round() / 1e6,
            "temperature_c": c(*aging_temp_k),
            "hours": aging_hours,
        }),
        Operation::DissolveRipenCellulose { ripening_hours, .. } => {
            json!({"hours": ripening_hours})
        }
        Operation::SpinViscoseRayonCellulose { stretch_pct, .. } => {
            json!({"stretch_percent": stretch_pct})
        }
        Operation::CastCellophaneCellulose {
            glycerin_bath_wt_pct,
            ..
        } => json!({"glycerin": *glycerin_bath_wt_pct > 0.0}),
        Operation::SpinCuprammoniumCellulose {
            stretch_factor,
            wash_temp_k,
            extra_recovery_vats,
            ..
        } => json!({
            "stretch_percent": stretch_factor,
            "wash_temperature_c": c(*wash_temp_k),
            "extra_vats": extra_recovery_vats,
        }),
        Operation::MeasureCellulose { wet, .. } => json!({"wet": wet}),
        _ => Value::Null,
    }
}

/// One step as the screen shows it: what was done, from what, what was read
/// and seen, and the conditions as set.
fn step_view(at: usize, s: &RecordedStep) -> Value {
    let (kind, inputs) = kind_of(&s.operation);
    let seen: Vec<Value> = s
        .result
        .observations
        .iter()
        .filter_map(|o| match &o.kind {
            ObservationKind::Cellulose(x) => Some(json!({
                "vessel": named(&o.vessel),
                "trial": x.trial,
                "appearance": x.appearance_code,
                "code": x.verdict_code,
            })),
            _ => None,
        })
        .collect();
    json!({
        "at": at,
        "kind": kind,
        "inputs": inputs.iter().map(|id| named(id)).collect::<Vec<_>>(),
        "set": set_of(&s.operation),
        "readings": s.result.measurements.iter().map(reading).collect::<Vec<_>>(),
        "seen": seen,
        "elapsed_s": s.result.time_s,
    })
}

/// The newest works' steps, newest work first.
fn batches_view(file: &CelluloseFile) -> Vec<Value> {
    let all = steps(file);
    file.works
        .iter()
        .enumerate()
        .rev()
        .take(MAXIMUM_SHOWN_BATCHES)
        .map(|(index, w)| {
            let start = w.start.min(all.len());
            let end = w.end.clamp(start, all.len());
            json!({
                "batch_index": index,
                "batch_count": file.works.len(),
                "action": w.action,
                "steps": all[start..end]
                    .iter()
                    .enumerate()
                    .map(|(at, s)| step_view(at, s))
                    .collect::<Vec<_>>(),
            })
        })
        .collect()
}

/// The word a container is named by: what the lot is. Stocks and wastes the
/// design does not name get their material's own word, or none.
fn name_code(lot: &chemifacta_core::organic::OrganicLot) -> &'static str {
    match lot.material.as_str() {
        core::BROADLEAF_WOOD_RECORD => "wood_broadleaf",
        core::CONIFER_WOOD_RECORD => "wood_conifer",
        core::CHARCOAL_RECORD => "charcoal",
        core::CS2_RECORD => "carbon_disulfide",
        core::SULFITE_PULP_RECORD | core::SODA_PULP_RECORD => "unbleached_pulp",
        core::DISSOLVING_PULP_RECORD => "dissolving_pulp",
        core::ALKALI_CELLULOSE_RECORD => "alkali_cellulose",
        core::CELLULOSE_XANTHATE_RECORD => "xanthate",
        core::VISCOSE_RECORD => "viscose",
        core::CUPRAMMONIUM_CELLULOSE_RECORD => "cuprammonium_dope",
        core::VISCOSE_RAYON_RECORD | core::CUPRAMMONIUM_RAYON_RECORD => "rayon",
        core::CELLOPHANE_RECORD => "cellophane",
        _ => "",
    }
}

/// Containers with their ledger material and the mass in them.
fn lots_view(lab: &Lab) -> Vec<Value> {
    let tables = Tables::builtin().ok();
    lab.state()
        .organic_lots
        .iter()
        .map(|(id, lot)| {
            let mut v = named(id);
            v["material"] = json!(lot.material);
            v["name_code"] = json!(name_code(lot));
            v["kg"] = json!(tables.as_ref().and_then(|t| t.mass_kg(lot).ok()));
            v
        })
        .collect()
}

/// What the panel needs to set up a step: the choices the screen offers and
/// the ranges of the bench.
fn limits() -> Value {
    let Ok(s) = data::settings() else {
        return Value::Null;
    };
    json!({
        "charge_g": s.ranges.charge_kg.map(|kg| kg * 1e3),
        "sample_g": s.ranges.sample_kg.map(|kg| kg * 1e3),
        "cs2_temperatures_c": [750, 800, 850, 900, 950],
        "cook_temperatures_c": [120, 130, 140, 150, 160, 170, 180, 190],
        "cook_hours": [2, 4, 6, 8, 10, 12, 14],
        "liquor_kg": {"min": 0.02, "max": 140.0, "step": 0.1, "default": 8.0},
        "limestone_g": {"min": 1.0, "max": 10000.0, "step": 1.0, "default": 300.0},
        "soda_percent": {"min": 1.0, "max": 30.0, "step": 0.5, "default": 6.0},
        "steep_percent": {"min": 12.0, "max": 25.0, "step": 0.5, "default": 18.0},
        "steep_temperatures_c": [10, 15, 22, 30, 40],
        "aging_hours": [0, 12, 24, 36, 48, 72, 96],
        "cs2_percent": {"min": 10.0, "max": 50.0, "step": 1.0, "default": 33.0},
        "ripen_hours": {"min": 0, "max": 240, "step": 1, "default": 40},
        "stretch_percent": {"min": 0.0, "max": 120.0, "step": 5.0, "default": 55.0},
        "cupra_stretch_percent": {"min": 20.0, "max": 150.0, "step": 5.0, "default": 80.0},
        "wash_temperatures_c": [15, 25, 35, 45, 55, 65, 80],
        "sulfur_per_charcoal": SULFUR_PER_CHARCOAL,
    })
}

fn public_state(file: &CelluloseFile, lab: Option<&Lab>) -> Value {
    let bench = match lab {
        None => Value::Null,
        Some(lab) => json!({
            "elapsed_s": lab.state().elapsed_s,
            "lots": lots_view(lab),
            "batches": batches_view(file),
        }),
    };
    json!({"ok": true, "bench": bench, "limits": limits(), "claim": file.claim})
}

fn lab_of<'a>(file: &mut CelluloseFile, live: &'a mut Option<Lab>) -> Result<&'a mut Lab, Fail> {
    if live.is_none() {
        let lab = match &file.experiment {
            Some(r) => Lab::replay(r).map_err(reason)?,
            None => {
                let serial = file
                    .serial
                    .checked_add(1)
                    .ok_or_else(|| "experiment ID overflow".to_string())?;
                let lab = cellulose::cellulose_lab(serial).map_err(reason)?;
                file.serial = serial;
                file.experiment = Some(lab.record());
                lab
            }
        };
        *live = Some(lab);
    }
    live.as_mut()
        .ok_or_else(|| Fail::Other("no active laboratory".to_string()))
}

fn run_step(file: &mut CelluloseFile, live: &mut Option<Lab>, step: &Step) -> Result<(), Fail> {
    lab_of(file, live)?;
    let lab = live
        .as_ref()
        .ok_or_else(|| Fail::Other("no active laboratory".to_string()))?;
    let ops = operations(file, lab, step)?;
    for op in ops {
        let lab = lab_of(file, live)?;
        lab.execute(op).map_err(classify)?;
        file.experiment = Some(lab.record());
    }
    Ok(())
}

/// The name key of a work: its main step.
fn work_action(steps: &[Step]) -> &'static str {
    fn rank(step: &Step) -> (u8, &'static str) {
        match step {
            Step::SpinViscose { .. } => (0, "cellulose_spin_viscose"),
            Step::Cast { .. } => (1, "cellulose_cast"),
            Step::SpinCupra { .. } => (2, "cellulose_spin_cupra"),
            Step::Cupra { .. } => (3, "cellulose_cupra"),
            Step::Ripen { .. } => (4, "cellulose_ripen"),
            Step::Xanthate { .. } => (5, "cellulose_xanthate"),
            Step::Steep { .. } => (6, "cellulose_steep"),
            Step::Purify { .. } => (7, "cellulose_purify"),
            Step::Cook { method, .. } => (
                8,
                if method == "soda" {
                    "cellulose_cook_soda"
                } else {
                    "cellulose_cook_sulfite"
                },
            ),
            Step::Cs2 { route, .. } => (
                9,
                if route == "electric" {
                    "cellulose_cs2_electric"
                } else {
                    "cellulose_cs2_retort"
                },
            ),
            Step::Test { .. } => (10, "cellulose_test"),
            Step::Pour { .. } => (11, "cellulose_pour"),
            Step::Weigh { .. } => (12, "cellulose_weigh"),
            Step::Observe { .. } => (13, "cellulose_observe"),
        }
    }
    steps
        .iter()
        .map(rank)
        .min_by_key(|(r, _)| *r)
        .map_or("cellulose_observe", |(_, key)| key)
}

fn parse_steps(input: &str) -> Result<Vec<Step>, Fail> {
    let refused = || Fail::Code("input");
    if input.len() > 64 * 1024 {
        return Err(refused());
    }
    let steps: Vec<Step> = serde_json::from_str(input).map_err(|_| refused())?;
    if steps.is_empty() || steps.len() > 32 {
        return Err(refused());
    }
    Ok(steps)
}

fn work_on(mut file: CelluloseFile, steps: &[Step]) -> Result<(String, Vec<String>), Fail> {
    let before = serde_json::to_string(&file).map_err(reason)?;
    let mut live = None;
    lab_of(&mut file, &mut live)?;
    let start = self::steps(&file).len();
    let batch = file.works.len();
    let mut stages = Vec::with_capacity(steps.len());
    for step in steps {
        run_step(&mut file, &mut live, step)?;
        let end = self::steps(&file).len();
        match file.works.get_mut(batch) {
            Some(work) => work.end = end,
            None => file.works.push(WorkBatch {
                start,
                end,
                action: work_action(steps).to_owned(),
            }),
        }
        stages.push(serde_json::to_string(&file).map_err(reason)?);
    }
    Ok((before, stages))
}

impl CelluloseLabSession {
    fn ensure(&mut self) -> Result<(), Fail> {
        lab_of(&mut self.file, &mut self.live_lab)?;
        Ok(())
    }

    fn state_value(&self) -> Value {
        public_state(&self.file, self.live_lab.as_ref())
    }

    fn restore(&mut self, input: &str) -> Result<Value, Fail> {
        let (file, lab) = restore(input)?;
        self.live_lab = lab;
        self.file = file;
        Ok(self.state_value())
    }
}

#[godot_api]
impl CelluloseLabSession {
    #[func]
    fn get_state(&self) -> VarDictionary {
        dictionary(self.state_value())
    }

    /// Open (or create) the standard regenerated-cellulose bench.
    #[func]
    fn open_bench(&mut self) -> VarDictionary {
        respond(self.ensure().map(|()| self.state_value()))
    }

    /// Time a step needs on the bench as it is, s, without running it (the
    /// sum of its operations; `null` for a step the bench would refuse).
    #[func]
    fn step_seconds(&mut self, step_json: GString) -> VarDictionary {
        respond((|| {
            self.ensure()?;
            let step: Step =
                serde_json::from_str(&step_json.to_string()).map_err(|_| Fail::Code("input"))?;
            let lab = self
                .live_lab
                .as_ref()
                .ok_or_else(|| Fail::Other("no active laboratory".to_string()))?;
            let ops = operations(&self.file, lab, &step)?;
            let seconds: Option<f64> = ops
                .iter()
                .map(|op| operation_seconds(lab.state(), op))
                .sum();
            Ok(json!({"ok": true, "seconds": seconds}))
        })())
    }

    /// RT1: carry out `steps_json` on a replay copy of the bench.
    #[func]
    fn work_now(&mut self, steps_json: GString) -> VarDictionary {
        respond((|| {
            self.ensure()?;
            let steps = parse_steps(&steps_json.to_string())?;
            let (before, stages) = work_on(self.file.clone(), &steps)?;
            Ok(json!({"ok": true, "before": before, "stages": stages}))
        })())
    }

    /// UI3: `work_now` off the main thread (`action` is `steps`).
    #[func]
    fn start_work(&mut self, action: GString, args: VarArray, _days: i64) -> VarDictionary {
        if self.work.is_some() {
            return respond(Err(Fail::Other(
                crate::translation::source("RUST_PROCESS_ERROR_BUSY").into(),
            )));
        }
        let steps = (|| {
            if action != "steps" {
                return Err(Fail::Code("input"));
            }
            self.ensure()?;
            let args = crate::background::Arguments::read(&args)?;
            parse_steps(&args.text(0)?)
        })();
        let steps = match steps {
            Ok(steps) => steps,
            Err(e) => return respond(Err(e)),
        };
        let file = self.file.clone();
        match Work::spawn("panel", move || work_on(file, &steps)) {
            Ok(work) => {
                self.work = Some(work);
                dictionary(json!({"ok": true}))
            }
            Err(e) => respond(Err(Fail::Other(e))),
        }
    }

    #[func]
    fn poll_work(&mut self) -> VarDictionary {
        let Some(work) = self.work.as_mut() else {
            return respond(Err(Fail::Other(
                crate::translation::source("RUST_PROCESS_ERROR_WORKER_MISSING").into(),
            )));
        };
        match work.poll() {
            None => dictionary(json!({"ok": true, "pending": true})),
            Some(result) => {
                self.work = None;
                respond(result.map_err(Fail::Other).and_then(|r| r).map(
                    |(before, stages)| json!({"ok": true, "before": before, "stages": stages}),
                ))
            }
        }
    }

    /// UI3: `work_now` for an estimate, off the main thread.
    #[func]
    fn start_estimate(&mut self, steps_json: GString) -> VarDictionary {
        let steps = match self
            .ensure()
            .and_then(|()| parse_steps(&steps_json.to_string()))
        {
            Ok(steps) => steps,
            Err(e) => return respond(Err(e)),
        };
        let file = self.file.clone();
        match Work::spawn("estimate", move || work_on(file, &steps)) {
            Ok(work) => dictionary(json!({"ok": true, "ticket": self.estimates.insert(work)})),
            Err(e) => respond(Err(Fail::Other(e))),
        }
    }

    #[func]
    fn poll_estimate(&mut self, ticket: i64) -> VarDictionary {
        match self.estimates.poll(ticket) {
            None => dictionary(json!({"ok": true, "pending": true})),
            Some(result) => {
                respond(result.map_err(Fail::Other).and_then(|r| r).map(
                    |(before, stages)| json!({"ok": true, "before": before, "stages": stages}),
                ))
            }
        }
    }

    #[func]
    fn discard_estimate(&mut self, ticket: i64) {
        self.estimates.discard(ticket);
    }

    /// The notebook claim the 「研究ノート」 column works on (`0`: none).
    #[func]
    fn set_claim(&mut self, id: i64) -> VarDictionary {
        respond((|| {
            let id = u64::try_from(id).map_err(|_| Fail::Code("input"))?;
            self.file.claim = (id > 0).then_some(id);
            Ok(self.state_value())
        })())
    }

    #[func]
    fn export_json(&self) -> GString {
        GString::from(&serde_json::to_string(&self.file).unwrap_or_default())
    }

    #[func]
    fn restore_json(
        &mut self,
        input: GString,
        _notebook: Gd<crate::notebook_session::NotebookSession>,
    ) -> VarDictionary {
        respond(self.restore(&input.to_string()))
    }
}

/// Read an archive: the record is replayed step by step.
fn restore(input: &str) -> Result<(CelluloseFile, Option<Lab>), Fail> {
    if input.len() > 8 * 1024 * 1024 {
        return Err("cellulose archive too large".to_string().into());
    }
    let file: CelluloseFile = serde_json::from_str(input).map_err(reason)?;
    if file.serial > i64::MAX as u64 {
        return Err("invalid cellulose archive".to_string().into());
    }
    let lab = file
        .experiment
        .as_ref()
        .map(Lab::replay)
        .transpose()
        .map_err(reason)?;
    Ok((file, lab))
}

fn respond(value: Result<Value, Fail>) -> VarDictionary {
    match value {
        Ok(value) => dictionary(value),
        Err(Fail::Code(code)) => dictionary(json!({
            "ok": false,
            "error": {
                "kind": "cellulose_lab",
                "code": code,
                "message": crate::translation::source("RUST_COMMON_ERROR_INPUT"),
            }
        })),
        Err(Fail::Other(error)) => {
            godot_warn!("POLY1d diagnostic: {error}");
            dictionary(json!({
                "ok": false,
                "error": {
                    "kind": "CelluloseLab",
                    "message": crate::translation::source("RUST_COMMON_ERROR_INPUT"),
                }
            }))
        }
    }
}

fn dictionary(value: Value) -> VarDictionary {
    crate::lab_session::dictionary(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn steps_of(value: Value) -> Vec<Step> {
        parse_steps(&value.to_string()).unwrap()
    }

    fn worked(file: CelluloseFile, value: Value) -> CelluloseFile {
        let (_, stages) = work_on(file, &steps_of(value)).unwrap();
        serde_json::from_str(stages.last().unwrap()).unwrap()
    }

    fn live_of(file: &CelluloseFile) -> Lab {
        Lab::replay(file.experiment.as_ref().unwrap()).unwrap()
    }

    fn state(file: &CelluloseFile) -> Value {
        public_state(file, Some(&live_of(file)))
    }

    fn refused(file: &CelluloseFile, value: Value) -> &'static str {
        let before = serde_json::to_string(file).unwrap();
        match work_on(file.clone(), &steps_of(value.clone())) {
            Err(Fail::Code(code)) => {
                assert_eq!(serde_json::to_string(file).unwrap(), before);
                code
            }
            Err(Fail::Other(m)) => panic!("internal error: {m}"),
            Ok(_) => panic!("unexpectedly succeeded: {value}"),
        }
    }

    fn open_file() -> CelluloseFile {
        let mut file = CelluloseFile::default();
        let mut live = None;
        lab_of(&mut file, &mut live).unwrap();
        file
    }

    /// The viscose route from the bench's dissolving pulp to a rayon, with
    /// the carbon disulfide of the bench's charcoal.
    fn viscose_route(ripen_hours: f64) -> Value {
        json!([
            {"kind": "cs2", "charcoal": cellulose::CHARCOAL, "grams": 425.0,
                "route": "retort", "temperature_c": 850.0},
            {"kind": "steep", "pulp": cellulose::DISSOLVING_PULP, "grams": 350.0,
                "naoh_percent": 18.0, "temperature_c": 22.0, "hours": 48.0},
            {"kind": "xanthate", "alkali": "auto:alkali", "grams": 900.0,
                "cs2": "auto:cs2", "cs2_percent": 33.0},
            {"kind": "ripen", "xanthate": "auto:xanthate", "grams": 450.0,
                "hours": ripen_hours},
            {"kind": "spin_viscose", "viscose": "auto:viscose", "grams": 1000.0,
                "stretch_percent": 55.0}
        ])
    }

    #[test]
    fn viscose_route_spins_rayon_and_tests_wet_and_dry() {
        let file = worked(open_file(), viscose_route(40.0));
        let st = state(&file);
        let tags: Vec<String> = st["bench"]["lots"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|l| l["tag"].as_str().map(str::to_owned))
            .collect();
        for tag in ["cs2", "alkali", "xanthate", "viscose", "rayon"] {
            assert!(tags.iter().any(|t| t == tag), "{tag} in {tags:?}");
        }
        assert_eq!(
            st["bench"]["batches"][0]["action"],
            "cellulose_spin_viscose"
        );
        // Tested dry: strength, stretch and density, and what it is.
        let file = worked(
            file,
            json!([{"kind": "test", "lot": "auto:rayon", "wet": false}]),
        );
        let st = state(&file);
        let done = st["bench"]["batches"][0]["steps"].as_array().unwrap();
        let instruments: Vec<&str> = done
            .iter()
            .flat_map(|s| s["readings"].as_array().unwrap())
            .filter_map(|r| r["instrument"].as_str())
            .collect();
        for expected in [
            cellulose::TENSILE_METER,
            cellulose::ELONGATION_METER,
            cellulose::DENSITY_METER,
        ] {
            assert!(instruments.contains(&expected), "{instruments:?}");
        }
        let codes: Vec<&str> = done
            .iter()
            .flat_map(|s| s["seen"].as_array().unwrap())
            .filter_map(|s| s["code"].as_str())
            .collect();
        assert!(codes.contains(&"acid_reddish_brown"), "{codes:?}");
        // Tested wet: only the wet strength.
        let file = worked(
            file,
            json!([{"kind": "test", "lot": "auto:rayon", "wet": true}]),
        );
        let st = state(&file);
        let done = st["bench"]["batches"][0]["steps"].as_array().unwrap();
        let instruments: Vec<&str> = done
            .iter()
            .flat_map(|s| s["readings"].as_array().unwrap())
            .filter_map(|r| r["instrument"].as_str())
            .collect();
        assert_eq!(instruments, vec![cellulose::WET_TENSILE_METER]);
        // A dope's dope tests; the wet test of a dope is refused.
        let file = worked(
            file,
            json!([{"kind": "test", "lot": "auto:viscose", "wet": false}]),
        );
        let st = state(&file);
        let done = st["bench"]["batches"][0]["steps"].as_array().unwrap();
        let instruments: Vec<&str> = done
            .iter()
            .flat_map(|s| s["readings"].as_array().unwrap())
            .filter_map(|r| r["instrument"].as_str())
            .collect();
        assert!(
            instruments.contains(&cellulose::DS_METER),
            "{instruments:?}"
        );
        assert_eq!(
            refused(
                &file,
                json!([{"kind": "test", "lot": "auto:viscose", "wet": true}])
            ),
            "kind"
        );
        // No composition on the screen.
        let text = st.to_string();
        for hidden in ["polymer.", "unit.", "link.", "xanthic", "atmosphere"] {
            assert!(!text.contains(hidden), "{hidden} in {text}");
        }
        // Round trip.
        let exported = serde_json::to_string(&file).unwrap();
        let (back, restored) = restore(&exported).unwrap();
        assert_eq!(public_state(&back, Some(&restored.unwrap())), st);
    }

    #[test]
    fn overripened_dope_gels_and_refuses_spinning() {
        let file = worked(
            open_file(),
            json!([
                {"kind": "cs2", "charcoal": cellulose::CHARCOAL, "grams": 425.0,
                    "route": "retort", "temperature_c": 850.0},
                {"kind": "steep", "pulp": cellulose::DISSOLVING_PULP, "grams": 350.0,
                    "naoh_percent": 18.0, "temperature_c": 22.0, "hours": 48.0},
                {"kind": "xanthate", "alkali": "auto:alkali", "grams": 900.0,
                    "cs2": "auto:cs2", "cs2_percent": 33.0},
                {"kind": "ripen", "xanthate": "auto:xanthate", "grams": 450.0, "hours": 200.0}
            ]),
        );
        assert_eq!(
            refused(
                &file,
                json!([{"kind": "spin_viscose", "viscose": "auto:viscose", "grams": 1000.0,
                    "stretch_percent": 55.0}])
            ),
            "gel"
        );
    }

    #[test]
    fn pulp_cupra_and_cellophane_routes_work_and_refuse() {
        let file = open_file();
        // Pulps: sulfite and soda.
        let file = worked(
            file,
            json!([
                {"kind": "cook", "wood": cellulose::CONIFER_WOOD, "grams": 2000.0,
                    "method": "sulfite", "liquor_kg": 10.0, "limestone_grams": 300.0,
                    "temperature_c": 140.0, "hours": 8.0},
                {"kind": "cook", "wood": cellulose::BROADLEAF_WOOD, "grams": 2000.0,
                    "method": "soda", "naoh_percent": 6.0,
                    "temperature_c": 170.0, "hours": 6.0},
                {"kind": "purify", "pulp": "auto:pulp:1", "grams": 500.0}
            ]),
        );
        let st = state(&file);
        let tags: Vec<String> = st["bench"]["lots"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|l| l["tag"].as_str().map(str::to_owned))
            .collect();
        for tag in ["pulp", "liquor", "offgas", "dissolving", "effluent"] {
            assert!(tags.iter().any(|t| t == tag), "{tag} in {tags:?}");
        }
        // Cuprammonium: dissolve pulp and spin it.
        let file = worked(
            file,
            json!([
                {"kind": "cupra", "pulp": cellulose::DISSOLVING_PULP, "grams": 500.0},
                {"kind": "spin_cupra", "cuoxam": "auto:cuoxam", "grams": 1000.0,
                    "stretch_percent": 80.0, "extra_vats": true, "wash_temperature_c": 55.0}
            ]),
        );
        assert_eq!(
            state(&file)["bench"]["batches"][0]["action"],
            "cellulose_spin_cupra"
        );
        // The refusals.
        for (value, code) in [
            (
                json!([{"kind": "cook", "wood": cellulose::CONIFER_WOOD, "grams": 2000.0,
                    "method": "sulfite", "liquor_kg": 10.0, "limestone_grams": 300.0,
                    "temperature_c": 20.0, "hours": 8.0}]),
                "temperature",
            ),
            (
                json!([{"kind": "cook", "wood": cellulose::CHARCOAL, "grams": 2000.0,
                    "method": "soda", "naoh_percent": 6.0,
                    "temperature_c": 170.0, "hours": 6.0}]),
                "kind",
            ),
            (
                json!([{"kind": "cook", "wood": cellulose::CONIFER_WOOD, "grams": 9000.0,
                    "method": "soda", "naoh_percent": 6.0,
                    "temperature_c": 170.0, "hours": 6.0}]),
                "short",
            ),
            (
                json!([{"kind": "weigh", "lot": "auto:cellophane"}]),
                "short",
            ),
        ] {
            assert_eq!(refused(&file, value.clone()), code, "{value}");
        }
        // Cellophane with and without the glycerin bath.
        let file = worked(
            open_file(),
            json!([
                {"kind": "cs2", "charcoal": cellulose::CHARCOAL, "grams": 425.0,
                    "route": "retort", "temperature_c": 850.0},
                {"kind": "steep", "pulp": cellulose::DISSOLVING_PULP, "grams": 350.0,
                    "naoh_percent": 18.0, "temperature_c": 22.0, "hours": 48.0},
                {"kind": "xanthate", "alkali": "auto:alkali", "grams": 900.0,
                    "cs2": "auto:cs2", "cs2_percent": 33.0},
                {"kind": "ripen", "xanthate": "auto:xanthate", "grams": 450.0, "hours": 40.0},
                {"kind": "cast", "viscose": "auto:viscose", "grams": 700.0, "glycerin": true},
                {"kind": "cast", "viscose": "auto:viscose", "grams": 700.0, "glycerin": false}
            ]),
        );
        let st = state(&file);
        let seen: Vec<String> = st["bench"]["batches"][0]["steps"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|s| s["seen"].as_array().unwrap().clone())
            .filter_map(|s| s["appearance"].as_str().map(str::to_owned))
            .collect();
        assert!(
            seen.contains(&"flexible_cellophane_film".to_string()),
            "{seen:?}"
        );
        assert!(seen.contains(&"brittle_clear_film".to_string()), "{seen:?}");
    }
}
