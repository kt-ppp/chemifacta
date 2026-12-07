//! ADV1f-4 cuprous oxide, by the methods of the old literature (docs/process/ADV1f.md section 10):
//! - a copper plate oxidised in the air of a furnace (Grondahl's patent, near 1000 C), with a thin
//!   black skin of cupric oxide that emery cloth takes off;
//! - an alkaline copper solution with Rochelle salt (Fehling) reduced by sugar: yellow-red cold,
//!   red hot (Encyclopaedia Britannica 11th ed.);
//! - identification by colour, by the behaviour in sulphuric acid, hydrochloric acid and ammonia,
//!   and by the loss of weight in hydrogen.
//!
//! Which oxide the air gives follows USGS Bulletin 2131. The rates, what the eye tells apart and
//! the products of the sugar are provisional or simplified (`data/cuprous/cuprous.toml`).
//! Electrical properties are not modelled (no sources yet).

pub mod species;
pub mod view;

use std::{collections::BTreeMap, sync::OnceLock};

use serde::{Deserialize, Serialize};

use crate::{
    electro::Error,
    ledger::Ledger,
    metallurgy::thermo::{R, Species, Thermochemistry},
};

pub use species::{Amounts, Cs, PLATE, POWDER, SLURRY, SOLUTION};

pub const CUPROUS_SOURCE: &str = include_str!("../../../../data/cuprous/cuprous.toml");

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CuprousParams {
    pub schema_version: u32,
    pub classification: String,
    pub oxidation: Oxidation,
    pub plate: PlateParams,
    pub reduction: Reduction,
    pub test: TestParams,
    pub hydrogen: HydrogenParams,
    pub bench: CuprousBench,
    pub timing: CuprousTiming,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Oxidation {
    pub minimum_k: f64,
    pub maximum_k: f64,
    pub maximum_s: f64,
    pub oxygen_bar: f64,
    pub scale_k_ref_m2_per_s: f64,
    pub scale_activation_j_per_mol: f64,
    pub black_k_ref_m2_per_s: f64,
    pub black_activation_j_per_mol: f64,
    pub reference_k: f64,
    pub cooling_k: f64,
    pub quench_s: f64,
    pub air_cool_s: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlateParams {
    pub mass_kg: f64,
    pub thickness_m: f64,
    pub copper_m3_per_mol: f64,
    pub cuprite_m3_per_mol: f64,
    pub tenorite_m3_per_mol: f64,
    pub polish_depth_m: f64,
    pub black_seen_m: f64,
    pub red_seen_m: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Reduction {
    pub minimum_k: f64,
    pub maximum_k: f64,
    pub maximum_s: f64,
    pub copper_per_hexose: f64,
    pub gluconate_share: f64,
    pub rate_298_per_s: f64,
    pub activation_j_per_mol: f64,
    pub dehydration_298_per_s: f64,
    pub dehydration_activation_j_per_mol: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TestParams {
    pub maximum_sample_kg: f64,
    pub dilution_ratio: f64,
    pub seen_share: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HydrogenParams {
    pub minimum_k: f64,
    pub maximum_k: f64,
    pub maximum_sample_kg: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CuprousBench {
    pub vitriol_mol_per_kg: f64,
    pub vitriol_kg: f64,
    pub rochelle_mol_per_kg: f64,
    pub rochelle_kg: f64,
    pub lye_mol_per_kg: f64,
    pub lye_kg: f64,
    pub sugar_mol_per_kg: f64,
    pub sugar_kg: f64,
    pub sulfuric_mol_per_kg: f64,
    pub sulfuric_kg: f64,
    pub hydrochloric_mol_per_kg: f64,
    pub hydrochloric_kg: f64,
    pub ammonia_mol_per_kg: f64,
    pub ammonia_kg: f64,
    pub water_kg: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CuprousTiming {
    pub weigh_s: f64,
    pub furnace_overhead_s: f64,
    pub polish_s: f64,
    pub reduction_overhead_s: f64,
    pub filter_s: f64,
    pub test_s: f64,
    pub hydrogen_s: f64,
}

pub fn cuprous_params() -> Result<&'static CuprousParams, Error> {
    static P: OnceLock<Result<CuprousParams, Error>> = OnceLock::new();
    P.get_or_init(|| {
        let p: CuprousParams = toml::from_str(CUPROUS_SOURCE)
            .map_err(|e| Error::Data(format!("cuprous.toml: {e}")))?;
        if p.schema_version != 1 || p.classification != "provisional" {
            return Err(Error::Data(
                "cuprous.toml: unsupported schema or classification".into(),
            ));
        }
        Ok(p)
    })
    .as_ref()
    .map_err(Clone::clone)
}

/// USGS B2131 of one copper oxide: formation enthalpy at 298 K, and the printed rows.
#[derive(Debug, Clone)]
struct OxideRows {
    formation_j: f64,
    entropy: Vec<[f64; 2]>,
    increment: Vec<[f64; 2]>,
}

/// The sourced thermochemistry this bench uses.
#[derive(Debug, Clone)]
pub struct OxideThermo {
    cuprite: OxideRows,
    tenorite: OxideRows,
    gases: Thermochemistry,
}

fn between(rows: &[[f64; 2]], kelvin: f64) -> Result<f64, Error> {
    rows.windows(2)
        .find(|w| kelvin >= w[0][0] && kelvin <= w[1][0])
        .map(|w| w[0][1] + (w[1][1] - w[0][1]) * (kelvin - w[0][0]) / (w[1][0] - w[0][0]))
        .ok_or(Error::Range("temperature outside the printed rows"))
}

fn rows(ledger: &Ledger, key: &str) -> Result<OxideRows, Error> {
    let get = |q: &str| {
        ledger
            .property(&format!("usgs.{key}.{q}"))
            .ok_or_else(|| Error::Data(format!("missing {key}/{q}")))
    };
    Ok(OxideRows {
        formation_j: get("formation_enthalpy")?.values[0],
        entropy: get("entropy")?.values.as_chunks::<2>().0.to_vec(),
        increment: get("enthalpy_increment")?
            .values
            .as_chunks::<2>()
            .0
            .to_vec(),
    })
}

impl OxideThermo {
    pub fn builtin() -> Result<&'static OxideThermo, Error> {
        static T: OnceLock<Result<OxideThermo, Error>> = OnceLock::new();
        T.get_or_init(|| {
            let ledger = Ledger::builtin().map_err(|e| Error::Data(e.to_string()))?;
            Ok(OxideThermo {
                cuprite: rows(&ledger, "cuprite")?,
                tenorite: rows(&ledger, "tenorite")?,
                gases: Thermochemistry::from_ledger(&ledger)
                    .map_err(|e| Error::Data(e.to_string()))?,
            })
        })
        .as_ref()
        .map_err(Clone::clone)
    }

    /// Standard Gibbs energy of `2 Cu2O + O2 -> 4 CuO`, J, from the printed rows (linear between
    /// them) [estimate].
    pub fn blackening_gibbs_j(&self, kelvin: f64) -> Result<f64, Error> {
        let g = |o: &OxideRows| -> Result<f64, Error> {
            Ok(o.formation_j + between(&o.increment, kelvin)?
                - kelvin * between(&o.entropy, kelvin)?)
        };
        let oxygen = self
            .gases
            .at(Species::Oxygen, kelvin)
            .map_err(|e| Error::Data(e.to_string()))?
            .gibbs_j_per_mol(kelvin);
        Ok(4.0 * g(&self.tenorite)? - 2.0 * g(&self.cuprite)? - oxygen)
    }

    /// Whether cupric oxide stands in air at this temperature.
    pub fn black_is_stable(&self, kelvin: f64, oxygen_bar: f64) -> Result<bool, Error> {
        Ok(self.blackening_gibbs_j(kelvin)? < R * kelvin * oxygen_bar.ln())
    }

    fn water_gas_j(&self) -> Result<f64, Error> {
        Ok(self
            .gases
            .at(Species::Steam, 298.15)
            .map_err(|e| Error::Data(e.to_string()))?
            .enthalpy_j_per_mol)
    }
}

fn arrhenius(k_ref: f64, activation: f64, t_ref: f64, t: f64) -> f64 {
    k_ref * (-activation / R * (1.0 / t - 1.0 / t_ref)).exp()
}

fn within(x: f64, low: f64, high: f64, what: &'static str) -> Result<(), Error> {
    if x.is_finite() && x >= low && x <= high {
        Ok(())
    } else {
        Err(Error::Range(what))
    }
}

fn only(a: &Amounts, allowed: &[Cs], what: &'static str) -> Result<(), Error> {
    if a.0.iter().any(|(s, n)| *n > 0.0 && !allowed.contains(s)) {
        return Err(Error::Input(what));
    }
    Ok(())
}

const PLATE_SPECIES: [Cs; 3] = [Cs::Copper, Cs::CuprousOxide, Cs::CupricOxide];
const POWDER_SPECIES: [Cs; 5] = [
    Cs::Copper,
    Cs::CuprousOxide,
    Cs::CupricOxide,
    Cs::CuprousHydrate,
    Cs::CupricHydroxide,
];

/// Area of both faces of a plate, m2 [simplification: from the copper still in it].
pub fn plate_area_m2(plate: &Amounts, p: &PlateParams) -> f64 {
    2.0 * plate.copper() * p.copper_m3_per_mol / p.thickness_m
}

/// Mean thickness of the whole scale and of its black skin on one face, m.
pub fn scale_thickness_m(plate: &Amounts, p: &PlateParams) -> (f64, f64) {
    let area = plate_area_m2(plate, p);
    if area <= 0.0 {
        return (0.0, 0.0);
    }
    let black = plate.get(Cs::CupricOxide) * p.tenorite_m3_per_mol;
    let red = plate.get(Cs::CuprousOxide) * p.cuprite_m3_per_mol;
    ((black + red) / area, black / area)
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OxidationReport {
    /// Oxygen taken from the room (negative: given back), mol of O2.
    pub oxygen_mol: f64,
    /// Heat given off by what reacted, J, with the 298 K values [simplification].
    pub heat_release_j: f64,
    pub scale_m: f64,
    pub black_m: f64,
}

/// The black skin grows at the outer face of the red scale: `2 CuO` from `Cu2O + 1/2 O2`.
fn blacken(plate: &mut Amounts, p: &CuprousParams, kelvin: f64, seconds: f64) {
    let area = plate_area_m2(plate, &p.plate);
    let o = &p.oxidation;
    let k = arrhenius(
        o.black_k_ref_m2_per_s,
        o.black_activation_j_per_mol,
        o.reference_k,
        kelvin,
    );
    let (_, black) = scale_thickness_m(plate, &p.plate);
    let grown = (black * black + k * seconds).sqrt() - black;
    let mol = (grown * area / p.plate.tenorite_m3_per_mol).min(2.0 * plate.get(Cs::CuprousOxide));
    plate.add(Cs::CuprousOxide, -mol / 2.0);
    plate.add(Cs::CupricOxide, mol);
}

/// A copper plate held in the air of a furnace and then cooled, in water or in the air.
pub fn oxidize(
    plate: &Amounts,
    kelvin: f64,
    duration_s: f64,
    water_quench: bool,
) -> Result<(Amounts, OxidationReport), Error> {
    let p = cuprous_params()?;
    let o = p.oxidation;
    within(
        kelvin,
        o.minimum_k,
        o.maximum_k,
        "furnace temperature outside the copper oxidation model",
    )?;
    within(
        duration_s,
        1.0,
        o.maximum_s,
        "furnace time outside the copper oxidation model",
    )?;
    only(plate, &PLATE_SPECIES, "not an oxidising copper plate")?;
    if plate.get(Cs::Copper) <= 0.0 {
        return Err(Error::Input("no copper is left in the plate"));
    }
    let thermo = OxideThermo::builtin()?;
    let mut next = plate.clone();
    // The whole scale thickens by the parabolic law; the new part is cuprous oxide.
    let area = plate_area_m2(&next, &p.plate);
    let (scale, _) = scale_thickness_m(&next, &p.plate);
    let k = arrhenius(
        o.scale_k_ref_m2_per_s,
        o.scale_activation_j_per_mol,
        o.reference_k,
        kelvin,
    );
    let grown = (scale * scale + k * duration_s).sqrt() - scale;
    let formed = (grown * area / p.plate.cuprite_m3_per_mol).min(next.get(Cs::Copper) / 2.0);
    next.add(Cs::Copper, -2.0 * formed);
    next.add(Cs::CuprousOxide, formed);
    if thermo.black_is_stable(kelvin, o.oxygen_bar)? {
        blacken(&mut next, p, kelvin, duration_s);
    } else {
        // Hotter than the black oxide can stand in air.
        let black = next.get(Cs::CupricOxide);
        next.add(Cs::CupricOxide, -black);
        next.add(Cs::CuprousOxide, black / 2.0);
    }
    let cooling_s = if water_quench {
        o.quench_s
    } else {
        o.air_cool_s
    };
    blacken(&mut next, p, kelvin.min(o.cooling_k), cooling_s);
    let cuprous = next.get(Cs::CuprousOxide) - plate.get(Cs::CuprousOxide);
    let cupric = next.get(Cs::CupricOxide) - plate.get(Cs::CupricOxide);
    let heat = -(cuprous * thermo.cuprite.formation_j + cupric * thermo.tenorite.formation_j);
    let (scale, black) = scale_thickness_m(&next, &p.plate);
    Ok((
        next,
        OxidationReport {
            oxygen_mol: (cuprous + cupric) / 2.0,
            heat_release_j: heat,
            scale_m: scale,
            black_m: black,
        },
    ))
}

/// One polishing with emery cloth: the outer skin of both faces comes off as powder, the black
/// first and then the red under it. Returns the plate and the powder.
pub fn polish(plate: &Amounts) -> Result<(Amounts, Amounts), Error> {
    let p = cuprous_params()?;
    only(plate, &PLATE_SPECIES, "not an oxidising copper plate")?;
    let mut room = p.plate.polish_depth_m * plate_area_m2(plate, &p.plate);
    let mut next = plate.clone();
    let mut powder = Amounts::default();
    for (s, volume) in [
        (Cs::CupricOxide, p.plate.tenorite_m3_per_mol),
        (Cs::CuprousOxide, p.plate.cuprite_m3_per_mol),
    ] {
        let mol = (room / volume).min(next.get(s));
        next.add(s, -mol);
        powder.add(s, mol);
        room = (room - mol * volume).max(0.0);
    }
    if powder.is_empty() {
        return Err(Error::Input("there is no oxide to polish off"));
    }
    Ok((next, powder))
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReductionReport {
    /// Copper(II) reduced, mol.
    pub reduced_mol: f64,
}

fn dehydrate_share(p: &Reduction, kelvin: f64, seconds: f64) -> f64 {
    let k = arrhenius(
        p.dehydration_298_per_s,
        p.dehydration_activation_j_per_mol,
        298.15,
        kelvin,
    );
    1.0 - (-k * seconds).exp()
}

/// An alkaline copper solution with (or without) tartrate and sugar, held warm.
///
/// `4 C6H12O6 + 20 Cu^2+ + 47 OH- -> C6H11O7- + 3 C6H8O8^2- + 20 CuOH + 20 H2O`
pub fn reduce(
    mix: &Amounts,
    kelvin: f64,
    duration_s: f64,
) -> Result<(Amounts, ReductionReport), Error> {
    let p = cuprous_params()?.reduction;
    within(
        kelvin,
        p.minimum_k,
        p.maximum_k,
        "temperature outside the sugar reduction model",
    )?;
    within(
        duration_s,
        0.0,
        p.maximum_s,
        "time outside the sugar reduction model",
    )?;
    only(
        mix,
        &[
            Cs::CopperTwo,
            Cs::Sulfate,
            Cs::SodiumIon,
            Cs::PotassiumIon,
            Cs::Hydroxide,
            Cs::Tartrate,
            Cs::Sugar,
            Cs::Water,
        ],
        "not an alkaline copper solution with sugar",
    )?;
    if mix.get(Cs::CopperTwo) <= 0.0 {
        return Err(Error::Input("there is no copper in the solution"));
    }
    if mix.get(Cs::Hydroxide) <= 0.0 {
        return Err(Error::Input("the solution has no lye"));
    }
    let mut next = mix.clone();
    let n = p.copper_per_hexose;
    // Hydroxide per copper: one with the precipitate and the rest with the sugar acids.
    let gluconate = p.gluconate_share / n;
    let glucarate = (1.0 - p.gluconate_share) / n;
    let lye_per_copper = 1.0 + 3.0 * gluconate + 8.0 * glucarate;
    let water_per_copper = 2.0 * gluconate + 6.0 * glucarate;
    let most = next
        .get(Cs::CopperTwo)
        .min(n * next.get(Cs::Sugar))
        .min(next.get(Cs::Hydroxide) / lye_per_copper);
    let k = arrhenius(p.rate_298_per_s, p.activation_j_per_mol, 298.15, kelvin);
    let x = most * (1.0 - (-k * duration_s).exp());
    next.add(Cs::CopperTwo, -x);
    next.add(Cs::Sugar, -x / n);
    next.add(Cs::Hydroxide, -x * lye_per_copper);
    next.add(Cs::Gluconate, x * gluconate);
    next.add(Cs::Glucarate, x * glucarate);
    next.add(Cs::CuprousHydrate, x);
    next.add(Cs::Water, x * water_per_copper);
    let share = dehydrate_share(&p, kelvin, duration_s);
    let hydrate = next.get(Cs::CuprousHydrate) * share;
    next.add(Cs::CuprousHydrate, -hydrate);
    next.add(Cs::CuprousOxide, hydrate / 2.0);
    next.add(Cs::Water, hydrate / 2.0);
    // Copper the tartrate cannot hold falls as the hydroxide, which blackens when warm.
    let loose = (next.get(Cs::CopperTwo) - next.get(Cs::Tartrate))
        .max(0.0)
        .min(next.get(Cs::Hydroxide) / 2.0);
    let black = loose * share;
    next.add(Cs::CopperTwo, -loose);
    next.add(Cs::Hydroxide, -2.0 * loose);
    next.add(Cs::CupricHydroxide, loose - black);
    next.add(Cs::CupricOxide, black);
    next.add(Cs::Water, black);
    Ok((next, ReductionReport { reduced_mol: x }))
}

/// Filtered, washed and dried [simplification: no liquor stays on the solid]. Returns the solid
/// and the filtrate with the washings.
pub fn filter(slurry: &Amounts, wash: &Amounts) -> Result<(Amounts, Amounts), Error> {
    only(wash, &[Cs::Water], "washing takes water")?;
    let solid = slurry.solids();
    if solid.is_empty() {
        return Err(Error::Input("there is nothing on the filter"));
    }
    only(&solid, &POWDER_SPECIES, "not a precipitate of this bench")?;
    let mut filtrate = slurry.liquid();
    filtrate.merge(wash);
    Ok((solid, filtrate))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TestReagent {
    SulfuricAcid,
    HydrochloricAcid,
    Ammonia,
}

/// What the eye sees in a test tube. Nothing here names a composition.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TestSign {
    NothingDissolves,
    ColourlessSolution,
    BlueSolution,
    GreenSolution,
    BlueInAir,
    WhiteOnDilution,
    RedMetalLeft,
    SolidLeft,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TestReport {
    pub reagent: TestReagent,
    pub signs: Vec<TestSign>,
    /// Oxygen taken from the room, mol of O2.
    pub oxygen_mol: f64,
}

/// Which of the three test reagents a lot is.
pub fn test_reagent(reagent: &Amounts) -> Result<TestReagent, Error> {
    only(
        reagent,
        &[
            Cs::HydrogenIon,
            Cs::Sulfate,
            Cs::Chloride,
            Cs::Ammonia,
            Cs::Water,
        ],
        "not a test reagent",
    )?;
    let has = |s| reagent.get(s) > 0.0;
    match (
        has(Cs::Ammonia),
        has(Cs::HydrogenIon),
        has(Cs::Sulfate),
        has(Cs::Chloride),
    ) {
        (true, false, false, false) => Ok(TestReagent::Ammonia),
        (false, true, true, false) => Ok(TestReagent::SulfuricAcid),
        (false, true, false, true) => Ok(TestReagent::HydrochloricAcid),
        _ => Err(Error::Input("not a test reagent")),
    }
}

/// A pinch of powder in one of the three reagents; hydrochloric solutions may then be diluted.
/// Returns what is in the tube afterwards and what was seen.
pub fn dissolution_test(
    sample: &Amounts,
    reagent: &Amounts,
    water: &Amounts,
    elements: &crate::element::ElementTable,
) -> Result<(Amounts, TestReport), Error> {
    let p = cuprous_params()?.test;
    only(sample, &POWDER_SPECIES, "the test takes a copper powder")?;
    only(water, &[Cs::Water], "dilution takes water")?;
    let mass = sample.mass_kg(elements)?;
    within(
        mass,
        1e-6,
        p.maximum_sample_kg * (1.0 + 1e-9),
        "sample outside the test tube's range",
    )?;
    let which = test_reagent(reagent)?;
    let seen = p.seen_share * sample.copper();
    let mut tube = reagent.clone();
    tube.merge(sample);
    let mut signs = Vec::new();
    let mut oxygen = 0.0;
    // Each solid reacts as far as what it needs lasts: `uses` per formula unit.
    let react = |tube: &mut Amounts, solid: Cs, uses: &[(Cs, f64)], gives: &[(Cs, f64)]| {
        let mut x = tube.get(solid);
        for (s, n) in uses {
            x = x.min(tube.get(*s) / n);
        }
        if x > 0.0 {
            tube.add(solid, -x);
            for (s, n) in uses {
                tube.add(*s, -x * n);
            }
            for (s, n) in gives {
                tube.add(*s, x * n);
            }
        }
    };
    use Cs::*;
    match which {
        TestReagent::SulfuricAcid => {
            react(
                &mut tube,
                CuprousOxide,
                &[(HydrogenIon, 2.0)],
                &[(Copper, 1.0), (CopperTwo, 1.0), (Water, 1.0)],
            );
            react(
                &mut tube,
                CuprousHydrate,
                &[(HydrogenIon, 1.0)],
                &[(Copper, 0.5), (CopperTwo, 0.5), (Water, 1.0)],
            );
            react(
                &mut tube,
                CupricOxide,
                &[(HydrogenIon, 2.0)],
                &[(CopperTwo, 1.0), (Water, 1.0)],
            );
            react(
                &mut tube,
                CupricHydroxide,
                &[(HydrogenIon, 2.0)],
                &[(CopperTwo, 1.0), (Water, 2.0)],
            );
            tube.merge(water);
            if tube.get(CopperTwo) >= seen {
                signs.push(TestSign::BlueSolution);
            }
        }
        TestReagent::HydrochloricAcid => {
            react(
                &mut tube,
                CuprousOxide,
                &[(HydrogenIon, 2.0), (Chloride, 4.0)],
                &[(CuprousChlorideIon, 2.0), (Water, 1.0)],
            );
            react(
                &mut tube,
                CuprousHydrate,
                &[(HydrogenIon, 1.0), (Chloride, 2.0)],
                &[(CuprousChlorideIon, 1.0), (Water, 1.0)],
            );
            react(
                &mut tube,
                CupricOxide,
                &[(HydrogenIon, 2.0)],
                &[(CopperTwo, 1.0), (Water, 1.0)],
            );
            react(
                &mut tube,
                CupricHydroxide,
                &[(HydrogenIon, 2.0)],
                &[(CopperTwo, 1.0), (Water, 2.0)],
            );
            let diluted =
                water.mass_kg(elements)? >= p.dilution_ratio * reagent.mass_kg(elements)?;
            tube.merge(water);
            let cuprous = tube.get(CuprousChlorideIon);
            if tube.get(CopperTwo) >= seen {
                signs.push(if diluted {
                    TestSign::BlueSolution
                } else {
                    TestSign::GreenSolution
                });
            } else if cuprous >= seen {
                signs.push(TestSign::ColourlessSolution);
            }
            if diluted && cuprous > 0.0 {
                tube.add(CuprousChlorideIon, -cuprous);
                tube.add(CuprousChloride, cuprous);
                tube.add(Chloride, cuprous);
                if cuprous >= seen {
                    signs.push(TestSign::WhiteOnDilution);
                }
            }
        }
        TestReagent::Ammonia => {
            react(
                &mut tube,
                CuprousOxide,
                &[(Ammonia, 4.0), (Water, 1.0)],
                &[(CuprousAmmine, 2.0), (Hydroxide, 2.0)],
            );
            react(
                &mut tube,
                CuprousHydrate,
                &[(Ammonia, 2.0)],
                &[(CuprousAmmine, 1.0), (Hydroxide, 1.0)],
            );
            react(
                &mut tube,
                CupricOxide,
                &[(Ammonia, 4.0), (Water, 1.0)],
                &[(CupricAmmine, 1.0), (Hydroxide, 2.0)],
            );
            react(
                &mut tube,
                CupricHydroxide,
                &[(Ammonia, 4.0)],
                &[(CupricAmmine, 1.0), (Hydroxide, 2.0)],
            );
            tube.merge(water);
            let cuprous = tube.get(CuprousAmmine);
            if tube.get(CupricAmmine) >= seen {
                signs.push(TestSign::BlueSolution);
            } else if cuprous >= seen {
                signs.push(TestSign::ColourlessSolution);
                signs.push(TestSign::BlueInAir);
            }
            // The air takes the copper(I) ammine to the blue copper(II) ammine.
            let x = (cuprous / 4.0).min(tube.get(Ammonia) / 8.0);
            tube.add(CuprousAmmine, -4.0 * x);
            tube.add(Ammonia, -8.0 * x);
            tube.add(Water, -2.0 * x);
            tube.add(CupricAmmine, 4.0 * x);
            tube.add(Hydroxide, 4.0 * x);
            oxygen = x;
        }
    }
    let dissolved = signs.iter().any(|s| {
        matches!(
            s,
            TestSign::ColourlessSolution | TestSign::BlueSolution | TestSign::GreenSolution
        )
    });
    if !dissolved {
        signs.insert(0, TestSign::NothingDissolves);
    }
    if tube.get(Copper) >= seen {
        signs.push(TestSign::RedMetalLeft);
    }
    let left = [CuprousOxide, CupricOxide, CuprousHydrate, CupricHydroxide]
        .iter()
        .map(|s| s.copper() * tube.get(*s))
        .sum::<f64>();
    if left >= seen {
        signs.push(TestSign::SolidLeft);
    }
    Ok((
        tube,
        TestReport {
            reagent: which,
            signs,
            oxygen_mol: oxygen,
        },
    ))
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HydrogenReport {
    /// Element amounts that crossed into the sample (hydrogen in, water out), mol.
    pub exchange_mol: BTreeMap<String, f64>,
    pub water_mol: f64,
    /// Heat given off, J, with the 298 K values and water as gas [simplification]; the hydrates
    /// have no sourced values, so it is `None` when they are in the sample.
    pub heat_release_j: Option<f64>,
}

/// A weighed powder heated in a stream of hydrogen until it is copper [simplification: complete].
pub fn hydrogen_reduce(sample: &Amounts, kelvin: f64) -> Result<(Amounts, HydrogenReport), Error> {
    let p = cuprous_params()?.hydrogen;
    within(
        kelvin,
        p.minimum_k,
        p.maximum_k,
        "temperature outside the hydrogen reduction model",
    )?;
    only(
        sample,
        &POWDER_SPECIES,
        "hydrogen reduction takes a copper powder",
    )?;
    if sample.is_empty() {
        return Err(Error::Input("the boat is empty"));
    }
    let cu2o = sample.get(Cs::CuprousOxide);
    let cuo = sample.get(Cs::CupricOxide);
    let hydrate = sample.get(Cs::CuprousHydrate);
    let hydroxide = sample.get(Cs::CupricHydroxide);
    let mut residue = Amounts::default();
    residue.add(Cs::Copper, sample.copper());
    let water = cu2o + cuo + hydrate + 2.0 * hydroxide;
    let oxygen = cu2o + cuo + hydrate + 2.0 * hydroxide;
    let hydrogen_gas = cu2o + cuo + hydrate / 2.0 + hydroxide;
    // Hydrogen of the water that was not in the sample came with the stream.
    let exchange_mol = BTreeMap::from([
        ("H".to_owned(), 2.0 * hydrogen_gas - 2.0 * water),
        ("O".to_owned(), -oxygen),
    ]);
    let thermo = OxideThermo::builtin()?;
    let heat_release_j = if hydrate > 0.0 || hydroxide > 0.0 {
        None
    } else {
        Some(
            -((cu2o + cuo) * thermo.water_gas_j()?
                - cu2o * thermo.cuprite.formation_j
                - cuo * thermo.tenorite.formation_j),
        )
    };
    Ok((
        residue,
        HydrogenReport {
            exchange_mol,
            water_mol: water,
            heat_release_j,
        },
    ))
}
