//! The wet steps: cutting a sample from the stock cloth, oiling cotton,
//! mordanting, dyeing and soaping. Each makes its bath from the bench's
//! stocks, moves the share the cloth takes up (docs/core/ORG1d-1.md 4),
//! lifts the cloth with the liquor it carries, rinses it, and audits the
//! balance. A mordant is fixed as its hydroxide, the acid it leaves staying
//! in the bath [simplification]; the lime and assistants stay in the bath.

use std::collections::BTreeMap;

use super::{
    ALIZARIN, BATH_POTASSIUM_BISULPHATE, BATH_SULPHURIC_ACID, ClothSample, DYE_LIQUOR_MATERIAL,
    DyeError, Dyeing, Dyestuff, FIXED_ALUMINIUM, FIXED_IRON, FIXED_OIL, Fibre,
    MORDANT_LIQUOR_MATERIAL, Mordant, Mordanting, OIL_EMULSION_MATERIAL, ROOT_MATTER, Reagent,
    Refusal, SOAP_LIQUOR_MATERIAL, WASTE_MATERIAL, WATER, audit,
    data::{self, LimeBase, LimeRule, Recipe},
};
use crate::{
    element::ElementTable,
    ledger::Ledger,
    organic::{OrganicComponent, OrganicLot, UnidentifiedComposition},
    species::Phase,
};

/// The bench's stocks, by container ID.
pub type Stores = BTreeMap<String, OrganicLot>;

/// What a wet step leaves besides the cloth.
#[derive(Debug, Clone, PartialEq)]
pub struct Liquors {
    /// What stays in the vessel when the cloth is lifted.
    pub spent: OrganicLot,
    /// The liquor the cloth carried and the rinse water.
    pub waste: OrganicLot,
}

const ORIGIN: &str = "dyeing-bench";

fn component(record: &str, phase: Phase, mol: f64) -> OrganicComponent {
    OrganicComponent {
        record: record.into(),
        phase,
        mol,
    }
}

/// `mass_kg` of a reagent as it stands on the shelf.
pub fn reagent_lot(
    reagent: Reagent,
    mass_kg: f64,
    ledger: &Ledger,
    elements: &ElementTable,
) -> Result<OrganicLot, DyeError> {
    let settings = data::settings()?;
    let mol_of = |formula: &str| super::molar_mass_of(formula, elements);
    let (components, unidentified) = match reagent {
        Reagent::Water => (
            vec![component(WATER, Phase::Liquid, mass_kg / mol_of("H2O")?)],
            Vec::new(),
        ),
        Reagent::AlizarinPaste => {
            let dry = mass_kg * settings.dyestuffs.paste_alizarin_fraction;
            (
                vec![
                    component(ALIZARIN, Phase::Solid, dry / mol_of("C14H8O4")?),
                    component(WATER, Phase::Liquid, (mass_kg - dry) / mol_of("H2O")?),
                ],
                Vec::new(),
            )
        }
        Reagent::Madder => {
            let dye = mass_kg * settings.dyestuffs.madder_alizarin_fraction;
            (
                vec![component(ALIZARIN, Phase::Solid, dye / mol_of("C14H8O4")?)],
                vec![UnidentifiedComposition::from_unresolved_mass(
                    ROOT_MATTER,
                    mass_kg - dye,
                )?],
            )
        }
        _ => {
            let (label, formula) = reagent
                .formula()
                .ok_or_else(|| DyeError::Data("reagent without a formula".into()))?;
            (
                Vec::new(),
                vec![formula_remainder(
                    label,
                    formula,
                    mass_kg / mol_of(formula)?,
                    elements,
                )?],
            )
        }
    };
    Ok(OrganicLot::new(
        reagent.material(),
        ORIGIN,
        components,
        unidentified,
        ledger,
        elements,
    )?)
}

/// `units` moles of a formula as a composition lot entry.
fn formula_remainder(
    label: &str,
    formula: &str,
    units: f64,
    elements: &ElementTable,
) -> Result<UnidentifiedComposition, DyeError> {
    let parsed = super::parse_formula(formula, elements)?;
    let element_mol = parsed
        .composition()
        .iter()
        .map(|(e, n)| (e.clone(), f64::from(*n) * units))
        .collect();
    Ok(UnidentifiedComposition::from_element_mol(
        label,
        None,
        Some(formula.to_owned()),
        element_mol,
        0.0,
        elements,
    )?)
}

/// `mass_kg` taken from a stock (all of it when the request matches it).
pub fn draw(
    stores: &mut Stores,
    reagent: Reagent,
    mass_kg: f64,
    ledger: &Ledger,
    elements: &ElementTable,
) -> Result<OrganicLot, DyeError> {
    let id = reagent.stock_id();
    let stock = stores.get(id).ok_or(Refusal::Short)?;
    let available = stock.mass_kg(ledger, elements)?;
    if !(mass_kg.is_finite() && mass_kg > 0.0) {
        return Err(DyeError::Balance(format!("draw of {mass_kg} kg")));
    }
    if mass_kg > available * (1.0 + 1e-9) {
        return Err(Refusal::Short.into());
    }
    if mass_kg >= available * (1.0 - 1e-12) {
        return stores.remove(id).ok_or_else(|| Refusal::Short.into());
    }
    let (taken, rest) = stock.split(mass_kg / available, ledger, elements)?;
    stores.insert(id.into(), rest);
    Ok(taken)
}

/// Several portions poured together into one liquor.
pub(super) fn pour_together(
    material: &str,
    portions: Vec<OrganicLot>,
    ledger: &Ledger,
    elements: &ElementTable,
) -> Result<OrganicLot, DyeError> {
    let mut components = Vec::new();
    let mut unidentified = Vec::new();
    let mut polymers = Vec::new();
    for p in portions {
        components.extend(p.components);
        unidentified.extend(p.unidentified);
        polymers.extend(p.polymers);
    }
    Ok(
        OrganicLot::new(material, ORIGIN, components, unidentified, ledger, elements)?
            .with_polymers(polymers, ledger, elements)?,
    )
}

/// The cloth is lifted with the liquor it carries, then rinsed.
fn lift(
    cloth: &ClothSample,
    bath: OrganicLot,
    stores: &mut Stores,
    inputs: &mut Vec<OrganicLot>,
    ledger: &Ledger,
    elements: &ElementTable,
) -> Result<Liquors, DyeError> {
    let settings = data::settings()?;
    let bath_kg = bath.mass_kg(ledger, elements)?;
    let carried_kg = settings.baths.carryover_kg_per_kg_fibre * cloth.fibre_kg;
    if carried_kg >= bath_kg {
        return Err(DyeError::Balance(
            "the bath is smaller than the carry".into(),
        ));
    }
    let (carried, spent) = bath.split(carried_kg / bath_kg, ledger, elements)?;
    let rinse = draw(
        stores,
        Reagent::Water,
        settings.baths.rinse_kg_per_kg_fibre * cloth.fibre_kg,
        ledger,
        elements,
    )?;
    inputs.push(rinse.clone());
    let waste = pour_together(WASTE_MATERIAL, vec![carried, rinse], ledger, elements)?;
    Ok(Liquors { spent, waste })
}

/// Move `fraction` of a bath's composition entry `label` onto the cloth as
/// `onto`, unchanged.
fn move_remainder(
    bath: &mut OrganicLot,
    cloth: &mut OrganicLot,
    label: &str,
    onto: &str,
    fraction: f64,
    elements: &ElementTable,
) -> Result<(), DyeError> {
    let index = bath
        .unidentified
        .iter()
        .position(|u| u.label == label)
        .ok_or_else(|| DyeError::Balance(format!("no {label} in the bath")))?;
    let entry = bath.unidentified[index].clone();
    let part = |keep: f64| -> BTreeMap<String, f64> {
        entry
            .element_mol
            .iter()
            .map(|(e, n)| (e.clone(), n * keep))
            .collect()
    };
    let rebuilt = |name: &str, keep: f64| {
        UnidentifiedComposition::from_element_mol(
            name,
            None,
            entry.original_formula.clone(),
            part(keep),
            0.0,
            elements,
        )
    };
    bath.unidentified[index] = rebuilt(label, 1.0 - fraction)?;
    cloth.unidentified.push(rebuilt(onto, fraction)?);
    Ok(())
}

/// The hydrolysis a mordant salt is booked as: per formula unit, the
/// hydroxides fixed on the fibre and what is left in the bath.
struct Fixation {
    metal: &'static str,
    metals_per_unit: f64,
    fixed_label: &'static str,
    /// (formula, units per mordant unit) fixed on the cloth.
    fixed: (&'static str, f64),
    /// Left in the bath besides water: (label, formula, units).
    acids: &'static [(&'static str, &'static str, f64)],
    water: f64,
}

fn fixation(reagent: Reagent) -> Result<Fixation, DyeError> {
    Ok(match reagent {
        // Al2(SO4)3.18H2O -> 2 Al(OH)3 + 3 H2SO4 + 12 H2O
        Reagent::AluminiumSulphate => Fixation {
            metal: "Al",
            metals_per_unit: 2.0,
            fixed_label: FIXED_ALUMINIUM,
            fixed: ("Al(OH)3", 2.0),
            acids: &[(BATH_SULPHURIC_ACID, "H2SO4", 3.0)],
            water: 12.0,
        },
        // KAl(SO4)2.12H2O -> Al(OH)3 + KHSO4 + H2SO4 + 9 H2O
        Reagent::PotashAlum => Fixation {
            metal: "Al",
            metals_per_unit: 1.0,
            fixed_label: FIXED_ALUMINIUM,
            fixed: ("Al(OH)3", 1.0),
            acids: &[
                (BATH_POTASSIUM_BISULPHATE, "KHSO4", 1.0),
                (BATH_SULPHURIC_ACID, "H2SO4", 1.0),
            ],
            water: 9.0,
        },
        // FeSO4.7H2O -> Fe(OH)2 + H2SO4 + 5 H2O (air oxidation not counted)
        Reagent::GreenVitriol => Fixation {
            metal: "Fe",
            metals_per_unit: 1.0,
            fixed_label: FIXED_IRON,
            fixed: ("Fe(OH)2", 1.0),
            acids: &[(BATH_SULPHURIC_ACID, "H2SO4", 1.0)],
            water: 5.0,
        },
        _ => return Err(DyeError::Data("not a mordant".into())),
    })
}

/// Fix `fraction` of the bath's mordant onto the cloth.
fn fix_mordant(
    bath: &mut OrganicLot,
    cloth: &mut OrganicLot,
    reagent: Reagent,
    fraction: f64,
    elements: &ElementTable,
) -> Result<(), DyeError> {
    let f = fixation(reagent)?;
    let (label, formula) = reagent
        .formula()
        .ok_or_else(|| DyeError::Data("mordant without a formula".into()))?;
    let index = bath
        .unidentified
        .iter()
        .position(|u| u.label == label)
        .ok_or_else(|| DyeError::Balance(format!("no {label} in the bath")))?;
    let units_in_bath = bath.unidentified[index]
        .element_mol
        .get(f.metal)
        .copied()
        .unwrap_or(0.0)
        / f.metals_per_unit;
    let moved = units_in_bath * fraction;
    bath.unidentified[index] = formula_remainder(label, formula, units_in_bath - moved, elements)?;
    cloth.unidentified.push(formula_remainder(
        f.fixed_label,
        f.fixed.0,
        f.fixed.1 * moved,
        elements,
    )?);
    for (name, acid, per_unit) in f.acids {
        bath.unidentified
            .push(formula_remainder(name, acid, per_unit * moved, elements)?);
    }
    bath.components
        .push(component(WATER, Phase::Liquid, f.water * moved));
    Ok(())
}

/// A cloth that is still to be worked (not a used test piece).
fn untested(cloth: &ClothSample) -> Result<(), DyeError> {
    if cloth.test.is_some() {
        return Err(Refusal::Tested.into());
    }
    Ok(())
}

/// A bath of `reagents` (mass on weight of fibre) and water at the liquor
/// ratio.
fn make_bath(
    cloth: &ClothSample,
    material: &str,
    reagents: &[(Reagent, f64)],
    stores: &mut Stores,
    inputs: &mut Vec<OrganicLot>,
    ledger: &Ledger,
    elements: &ElementTable,
) -> Result<OrganicLot, DyeError> {
    let settings = data::settings()?;
    let mut portions = Vec::new();
    for (reagent, owf) in reagents.iter().filter(|(_, owf)| *owf > 0.0) {
        portions.push(draw(
            stores,
            *reagent,
            owf * cloth.fibre_kg,
            ledger,
            elements,
        )?);
    }
    portions.push(draw(
        stores,
        Reagent::Water,
        settings.baths.liquor_ratio * cloth.fibre_kg,
        ledger,
        elements,
    )?);
    inputs.extend(portions.iter().cloned());
    pour_together(material, portions, ledger, elements)
}

/// Normalize the cloth after moves and check the whole step's balance.
fn settle(
    cloth: &mut ClothSample,
    mut liquors: Liquors,
    inputs: &[OrganicLot],
    ledger: &Ledger,
    elements: &ElementTable,
) -> Result<(ClothSample, Liquors), DyeError> {
    cloth.lot.normalize()?;
    liquors.spent.normalize()?;
    liquors.waste.normalize()?;
    audit(
        inputs,
        [&cloth.lot, &liquors.spent, &liquors.waste],
        ledger,
        elements,
    )?;
    cloth.validate(ledger, elements)?;
    Ok((cloth.clone(), liquors))
}

/// The stock cloth of a fibre.
pub fn stock_cloth(
    fibre: Fibre,
    fibre_kg: f64,
    ledger: &Ledger,
    elements: &ElementTable,
) -> Result<ClothSample, DyeError> {
    let recipes = data::recipes()?;
    let (material, entry) = match fibre {
        Fibre::Wool => {
            let mut element_mol = BTreeMap::new();
            for (symbol, percent) in recipes.fibres.wool.percent() {
                let mm = super::molar_mass_of(symbol, elements)?;
                element_mol.insert(symbol.to_owned(), fibre_kg * percent / 100.0 / mm);
            }
            (
                super::WOOL_MATERIAL,
                UnidentifiedComposition::from_element_mol(
                    "fibre:wool_keratin",
                    None,
                    None,
                    element_mol,
                    0.0,
                    elements,
                )?,
            )
        }
        Fibre::Cotton => {
            let formula = &recipes.fibres.cotton.formula;
            (
                super::COTTON_MATERIAL,
                formula_remainder(
                    "fibre:cellulose",
                    formula,
                    fibre_kg / super::molar_mass_of(formula, elements)?,
                    elements,
                )?,
            )
        }
    };
    let lot = OrganicLot::new(material, ORIGIN, Vec::new(), vec![entry], ledger, elements)?;
    Ok(ClothSample {
        fibre,
        fibre_kg,
        lot,
        oiled: false,
        mordanting: None,
        dyeing: None,
        soaped: false,
        test: None,
    })
}

/// A piece of `fibre_kg` of a cloth, with all that is on it.
pub fn split_cloth(
    cloth: &ClothSample,
    fibre_kg: f64,
    ledger: &Ledger,
    elements: &ElementTable,
) -> Result<(ClothSample, ClothSample), DyeError> {
    if !(fibre_kg.is_finite() && fibre_kg > 0.0) || fibre_kg >= cloth.fibre_kg {
        return Err(Refusal::Short.into());
    }
    let (taken, rest) = cloth
        .lot
        .split(fibre_kg / cloth.fibre_kg, ledger, elements)?;
    audit([&cloth.lot], [&taken, &rest], ledger, elements)?;
    Ok((
        ClothSample {
            fibre_kg,
            lot: taken,
            ..cloth.clone()
        },
        ClothSample {
            fibre_kg: cloth.fibre_kg - fibre_kg,
            lot: rest,
            ..cloth.clone()
        },
    ))
}

/// Cut a sample for dyeing from the stock cloth.
pub fn cut_sample(
    stock: &ClothSample,
    fibre_kg: f64,
    ledger: &Ledger,
    elements: &ElementTable,
) -> Result<(ClothSample, ClothSample), DyeError> {
    let limits = &data::settings()?.sample;
    if !(limits.minimum_kg..=limits.maximum_kg).contains(&fibre_kg) {
        return Err(Refusal::PieceSize.into());
    }
    split_cloth(stock, fibre_kg, ledger, elements)
}

/// Run a wet step on a copy of the stores, kept only when it succeeds.
fn on_a_copy<T>(
    stores: &mut Stores,
    step: impl FnOnce(&mut Stores) -> Result<T, DyeError>,
) -> Result<T, DyeError> {
    let mut work = stores.clone();
    let out = step(&mut work)?;
    *stores = work;
    Ok(out)
}

/// Oil cotton for Turkey red or iron (the repeated green-liquor treatments
/// as one step).
pub fn oil(
    cloth: &ClothSample,
    stores: &mut Stores,
    ledger: &Ledger,
    elements: &ElementTable,
) -> Result<(ClothSample, Liquors), DyeError> {
    on_a_copy(stores, |s| oil_on(cloth, s, ledger, elements))
}

fn oil_on(
    cloth: &ClothSample,
    stores: &mut Stores,
    ledger: &Ledger,
    elements: &ElementTable,
) -> Result<(ClothSample, Liquors), DyeError> {
    untested(cloth)?;
    if cloth.fibre != Fibre::Cotton {
        return Err(Refusal::OilOnlyCotton.into());
    }
    if cloth.oiled {
        return Err(Refusal::AlreadyOiled.into());
    }
    if cloth.dyeing.is_some() {
        return Err(Refusal::AlreadyDyed.into());
    }
    if cloth.mordanting.is_some() {
        return Err(Refusal::AlreadyMordanted.into());
    }
    let oiling = &data::recipes()?.oiling;
    let mut inputs = vec![cloth.lot.clone()];
    let mut bath = make_bath(
        cloth,
        OIL_EMULSION_MATERIAL,
        &[
            (Reagent::OliveOil, oiling.olive_oil_owf),
            (Reagent::SodaAsh, oiling.soda_ash_owf),
        ],
        stores,
        &mut inputs,
        ledger,
        elements,
    )?;
    let mut next = cloth.clone();
    let (oil_label, _) = Reagent::OliveOil
        .formula()
        .ok_or_else(|| DyeError::Data("olive oil without a formula".into()))?;
    move_remainder(
        &mut bath,
        &mut next.lot,
        oil_label,
        FIXED_OIL,
        data::settings()?.baths.oil_fixed_fraction,
        elements,
    )?;
    next.oiled = true;
    let liquors = lift(&next, bath, stores, &mut inputs, ledger, elements)?;
    settle(&mut next, liquors, &inputs, ledger, elements)
}

/// The mordant salt a fibre takes.
pub fn mordant_reagent(fibre: Fibre, mordant: Mordant) -> Option<Reagent> {
    match (fibre, mordant) {
        (_, Mordant::None) => None,
        (Fibre::Wool, Mordant::Alum) => Some(Reagent::AluminiumSulphate),
        (Fibre::Cotton, Mordant::Alum) => Some(Reagent::PotashAlum),
        (_, Mordant::Iron) => Some(Reagent::GreenVitriol),
    }
}

/// Soda crystals per mass of potash alum in the basic alum for cotton
/// (Hummel pp. 432-433).
pub const BASIC_ALUM_SODA_SHARE: f64 = 0.25;

fn within(value: f64, range: [f64; 2]) -> bool {
    let slack = 1e-9 * range[1].max(1.0);
    value.is_finite() && value >= range[0] - slack && value <= range[1] + slack
}

/// The widest mordant and tartar ranges of the recipes a mordanting leads
/// to.
pub fn mordant_ranges(recipes: &[&Recipe]) -> Option<([f64; 2], [f64; 2])> {
    let span = |pick: fn(&Recipe) -> [f64; 2]| {
        recipes
            .iter()
            .map(|r| pick(r))
            .reduce(|a, b| [a[0].min(b[0]), a[1].max(b[1])])
    };
    Some((span(|r| r.mordant_owf)?, span(|r| r.tartar_owf)?))
}

/// Mordant a cloth: aluminium sulphate and tartar on wool, basic potash alum
/// on oiled cotton, ferrous sulphate for iron.
pub fn mordant(
    cloth: &ClothSample,
    mordant: Mordant,
    mordant_owf: f64,
    tartar_owf: f64,
    stores: &mut Stores,
    ledger: &Ledger,
    elements: &ElementTable,
) -> Result<(ClothSample, Liquors), DyeError> {
    on_a_copy(stores, |s| {
        mordant_on(cloth, mordant, mordant_owf, tartar_owf, s, ledger, elements)
    })
}

fn mordant_on(
    cloth: &ClothSample,
    mordant: Mordant,
    mordant_owf: f64,
    tartar_owf: f64,
    stores: &mut Stores,
    ledger: &Ledger,
    elements: &ElementTable,
) -> Result<(ClothSample, Liquors), DyeError> {
    untested(cloth)?;
    if cloth.dyeing.is_some() {
        return Err(Refusal::AlreadyDyed.into());
    }
    if cloth.mordanting.is_some() {
        return Err(Refusal::AlreadyMordanted.into());
    }
    let reagent = mordant_reagent(cloth.fibre, mordant).ok_or(Refusal::NotARecipe)?;
    let recipes = data::recipes()?.for_mordant(cloth.fibre, cloth.oiled, mordant);
    let (metal_range, tartar_range) = mordant_ranges(&recipes).ok_or(Refusal::NotARecipe)?;
    if !within(mordant_owf, metal_range) || !within(tartar_owf, tartar_range) {
        return Err(Refusal::MordantRange.into());
    }
    let soda = if reagent == Reagent::PotashAlum {
        mordant_owf * BASIC_ALUM_SODA_SHARE
    } else {
        0.0
    };
    let mut inputs = vec![cloth.lot.clone()];
    let mut bath = make_bath(
        cloth,
        MORDANT_LIQUOR_MATERIAL,
        &[
            (reagent, mordant_owf),
            (Reagent::Tartar, tartar_owf),
            (Reagent::SodaCrystals, soda),
        ],
        stores,
        &mut inputs,
        ledger,
        elements,
    )?;
    let mut next = cloth.clone();
    fix_mordant(
        &mut bath,
        &mut next.lot,
        reagent,
        data::settings()?.baths.mordant_uptake,
        elements,
    )?;
    next.mordanting = Some(Mordanting {
        mordant,
        mordant_owf,
        tartar_owf,
    });
    let liquors = lift(&next, bath, stores, &mut inputs, ledger, elements)?;
    settle(&mut next, liquors, &inputs, ledger, elements)
}

/// The recipe a dyeing of this cloth would follow, with every range
/// checked.
pub fn check_dyeing(
    cloth: &ClothSample,
    dyestuff: Dyestuff,
    dye_owf: f64,
    lime_share: f64,
    low_temperature: bool,
) -> Result<&'static Recipe, DyeError> {
    untested(cloth)?;
    if cloth.dyeing.is_some() {
        return Err(Refusal::AlreadyDyed.into());
    }
    let recipe = data::recipes()?
        .find(cloth.fibre, cloth.oiled, cloth.mordant(), dyestuff)
        .ok_or(Refusal::NotARecipe)?;
    if let Some(m) = cloth.mordanting
        && !(within(m.mordant_owf, recipe.mordant_owf) && within(m.tartar_owf, recipe.tartar_owf))
    {
        return Err(Refusal::MordantNotForThisDye.into());
    }
    if !within(dye_owf, recipe.dye_owf) {
        return Err(Refusal::DyeRange.into());
    }
    if !lime_share.is_finite() || lime_share < 0.0 {
        return Err(Refusal::LimeRange.into());
    }
    match recipe.lime {
        LimeRule::Required if lime_share == 0.0 => return Err(Refusal::LimeRequired.into()),
        LimeRule::None if lime_share != 0.0 => return Err(Refusal::LimeRange.into()),
        _ if lime_share != 0.0 && !recipe.lime_owf.is_some_and(|r| within(lime_share, r)) => {
            return Err(Refusal::LimeRange.into());
        }
        _ => {}
    }
    if low_temperature && recipe.low_temperature.is_none() {
        return Err(Refusal::TemperatureVariant.into());
    }
    Ok(recipe)
}

/// The share of the bath's alizarin the cloth takes up.
fn uptake(recipe: &Recipe, lime_share: f64) -> Result<f64, DyeError> {
    let shares = &data::settings()?.dye_uptake;
    Ok(match (recipe.mordant, recipe.fibre) {
        (Mordant::None, Fibre::Wool) => shares.wool_unmordanted,
        (Mordant::None, Fibre::Cotton) => shares.cotton_unmordanted,
        _ if recipe.lime == LimeRule::RequiredForShade && lime_share == 0.0 => shares.without_lime,
        _ => shares.mordanted,
    })
}

/// Dye a cloth by its recipe.
#[allow(clippy::too_many_arguments)]
pub fn dye(
    cloth: &ClothSample,
    dyestuff: Dyestuff,
    dye_owf: f64,
    lime_share: f64,
    low_temperature: bool,
    stores: &mut Stores,
    ledger: &Ledger,
    elements: &ElementTable,
) -> Result<(ClothSample, Liquors), DyeError> {
    on_a_copy(stores, |s| {
        dye_on(
            cloth,
            dyestuff,
            dye_owf,
            lime_share,
            low_temperature,
            s,
            ledger,
            elements,
        )
    })
}

#[allow(clippy::too_many_arguments)]
fn dye_on(
    cloth: &ClothSample,
    dyestuff: Dyestuff,
    dye_owf: f64,
    lime_share: f64,
    low_temperature: bool,
    stores: &mut Stores,
    ledger: &Ledger,
    elements: &ElementTable,
) -> Result<(ClothSample, Liquors), DyeError> {
    let recipe = check_dyeing(cloth, dyestuff, dye_owf, lime_share, low_temperature)?;
    let dye_reagent = match dyestuff {
        Dyestuff::Madder => Reagent::Madder,
        Dyestuff::AlizarinPaste => Reagent::AlizarinPaste,
    };
    let mut reagents = vec![(dye_reagent, dye_owf)];
    if lime_share > 0.0 {
        let (Some(lime), Some(base)) = (recipe.lime_reagent, recipe.lime_relative_to) else {
            return Err(DyeError::Data("lime without a reagent".into()));
        };
        let owf = match base {
            LimeBase::Fibre => lime_share,
            LimeBase::Dyestuff => lime_share * dye_owf,
        };
        reagents.push((lime, owf));
    }
    let mut inputs = vec![cloth.lot.clone()];
    let mut bath = make_bath(
        cloth,
        DYE_LIQUOR_MATERIAL,
        &reagents,
        stores,
        &mut inputs,
        ledger,
        elements,
    )?;
    let taken = bath.mol_of(ALIZARIN, Phase::Solid) * uptake(recipe, lime_share)?;
    for c in &mut bath.components {
        if c.record == ALIZARIN {
            c.mol -= taken;
        }
    }
    let mut next = cloth.clone();
    next.lot
        .components
        .push(component(ALIZARIN, Phase::Solid, taken));
    next.dyeing = Some(Dyeing {
        dyestuff,
        recipe: recipe.id.clone(),
        dye_owf,
        lime_share,
        low_temperature,
    });
    let liquors = lift(&next, bath, stores, &mut inputs, ledger, elements)?;
    settle(&mut next, liquors, &inputs, ledger, elements)
}

/// The recipe a dyed cloth followed.
pub fn recipe_of(cloth: &ClothSample) -> Result<&'static Recipe, DyeError> {
    let dyeing = cloth.dyeing.as_ref().ok_or(Refusal::NotDyed)?;
    data::recipes()?
        .by_id(&dyeing.recipe)
        .ok_or_else(|| DyeError::Data(format!("unknown recipe {}", dyeing.recipe)))
}

/// Brighten, soap or clear a dyed cloth, as its recipe says. The soap takes
/// nothing off the fibre in this model [simplification].
pub fn soap(
    cloth: &ClothSample,
    stores: &mut Stores,
    ledger: &Ledger,
    elements: &ElementTable,
) -> Result<(ClothSample, Liquors), DyeError> {
    on_a_copy(stores, |s| soap_on(cloth, s, ledger, elements))
}

fn soap_on(
    cloth: &ClothSample,
    stores: &mut Stores,
    ledger: &Ledger,
    elements: &ElementTable,
) -> Result<(ClothSample, Liquors), DyeError> {
    untested(cloth)?;
    let recipe = recipe_of(cloth)?;
    let soaping = recipe.soaping.as_ref().ok_or(Refusal::SoapNotInRecipe)?;
    if cloth.soaped {
        return Err(Refusal::AlreadySoaped.into());
    }
    let mut inputs = vec![cloth.lot.clone()];
    let bath = make_bath(
        cloth,
        SOAP_LIQUOR_MATERIAL,
        &[
            (Reagent::Soap, soaping.soap_owf),
            (Reagent::SodaCrystals, soaping.soda_crystals_owf),
        ],
        stores,
        &mut inputs,
        ledger,
        elements,
    )?;
    let mut next = cloth.clone();
    next.soaped = true;
    let liquors = lift(&next, bath, stores, &mut inputs, ledger, elements)?;
    settle(&mut next, liquors, &inputs, ledger, elements)
}
