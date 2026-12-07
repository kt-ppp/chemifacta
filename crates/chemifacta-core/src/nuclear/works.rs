//! NUC1d-2: the flowsheets of the uranium works, the monazite works and the
//! radium room: one day's feed through the steps of [`super::radiochem`] with
//! the reagents the works buys from the merchants.
//!
//! The works makes colourant, gas-mantle and luminous-paint raw materials only:
//! uranium yellow (sodium diuranate), thorium nitrate solution, a rare-earth
//! oxalate and a radium-barium chloride concentrate. No enrichment, no
//! reprocessing and no fission is modelled (the nuclide table stops at the
//! natural series).
//!
//! The batch is a pure function of the feed, so a caller can price it before
//! it takes anything. The elements of the feed and of the reagents equal the
//! elements of the lots that leave (the steps' own rule); decay is a separate
//! term (the caller's account of transmutation).

use super::NuclideTable;
use super::radiochem::{
    OreStep, RadioSettings, RadiochemError, Routed, convert_to_chloride, coprecipitate_radium,
    crystallise_chloride, digest_monazite, dissolve_residue, leach_uranium, liquor_ph, mol_of,
    precipitate_diuranate, precipitate_rare_earths, precipitate_thorium, thorium_nitrate,
};
use crate::element::ElementTable;
use crate::metallurgy::lot::{Component, Lot, species_molar_mass_formula};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};

type Result<T> = std::result::Result<T, RadiochemError>;

/// The materials of the stores' lots.
pub const RESIDUE_MATERIAL: &str = "material.radioactive_residue";
pub const LIQUOR_MATERIAL: &str = "material.radioactive_liquor";
pub const GAS_MATERIAL: &str = "material.radioactive_off_gas";

/// What a works makes (the warehouse item it is stored as is the economy's).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Product {
    UraniumYellow,
    ThoriumNitrate,
    RareEarthOxalate,
    RadiumChloride,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NucMake {
    Uranium,
    Monazite,
    Radium,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UraniumFlow {
    pub acid_per_uo2: f64,
    pub oxidant_per_uo2: f64,
    pub water_kg_per_kg_ore: f64,
    pub naoh_excess: f64,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MonaziteFlow {
    pub acid_excess: f64,
    pub water_kg_per_kg_sand: f64,
    pub thorium_target_ph: f64,
    pub nitrate_excess: f64,
    pub nitrate_water_kg_per_mol_th: f64,
    pub oxalic_excess: f64,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RadiumFlow {
    pub hcl_excess: f64,
    pub water_kg_per_kg_residue: f64,
    pub bacl2_mol_per_kg_residue: f64,
    pub sulfuric_excess: f64,
    pub carbon_excess: f64,
    pub hcl_excess_conversion: f64,
    pub conversion_water_kg_per_mol: f64,
    pub crystallised: f64,
    pub evaporate_fraction: f64,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NucFlow {
    pub uranium: UraniumFlow,
    pub monazite: MonaziteFlow,
    pub radium: RadiumFlow,
}

impl NucFlow {
    pub fn builtin() -> Result<Arc<Self>> {
        static CELL: OnceLock<std::result::Result<Arc<NucFlow>, String>> = OnceLock::new();
        CELL.get_or_init(|| {
            let flow: NucFlow = toml::from_str(include_str!("../../../../data/nuclear/works.toml"))
                .map_err(|e| e.to_string())?;
            flow.validate().map_err(|e| e.to_string())?;
            Ok(Arc::new(flow))
        })
        .clone()
        .map_err(RadiochemError::Data)
    }

    pub fn validate(&self) -> Result<()> {
        let u = &self.uranium;
        let m = &self.monazite;
        let r = &self.radium;
        let positive = |x: f64| x.is_finite() && x > 0.0;
        let ok = positive(u.acid_per_uo2)
            && positive(u.oxidant_per_uo2)
            && positive(u.water_kg_per_kg_ore)
            && u.naoh_excess >= 1.0
            && m.acid_excess >= 1.0
            && positive(m.water_kg_per_kg_sand)
            && (0.0..=7.0).contains(&m.thorium_target_ph)
            && m.nitrate_excess >= 1.0
            && positive(m.nitrate_water_kg_per_mol_th)
            && m.oxalic_excess >= 1.0
            && r.hcl_excess >= 1.0
            && positive(r.water_kg_per_kg_residue)
            && positive(r.bacl2_mol_per_kg_residue)
            && r.sulfuric_excess >= 1.0
            && r.carbon_excess >= 1.0
            && r.hcl_excess_conversion >= 1.0
            && positive(r.conversion_water_kg_per_mol)
            && r.crystallised > 0.0
            && r.crystallised < 1.0
            && r.evaporate_fraction >= 0.0
            && r.evaporate_fraction < 1.0;
        if ok {
            Ok(())
        } else {
            Err(RadiochemError::Data("invalid works.toml".into()))
        }
    }
}

/// One day's result of a works.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct NucBatch {
    /// The products, by what they are.
    pub products: Vec<(Product, Lot)>,
    /// Solids that stay radioactive (leach and digestion residues, undissolved
    /// residue, sulfate left): they go to the works' residue store.
    pub residues: Vec<Lot>,
    /// Solutions (filtrates, mother liquors): the liquor store.
    pub liquors: Vec<Lot>,
    /// Gases (radon, helium, the conversion's carbon monoxide and hydrogen
    /// sulfide, the water vapour): they leave by the stack.
    pub gases: Vec<Lot>,
    /// The chemicals the works bought, as lots (their elements are inputs).
    pub charged: Vec<Lot>,
    /// The same chemicals by formula, kg.
    pub reagent_kg: BTreeMap<String, f64>,
    /// The steps' own working time, s (the sum of [`OreStep::seconds`]).
    pub seconds: f64,
}

impl NucBatch {
    fn take(&mut self, step: &OreStep, r: Routed, elements: &ElementTable) -> Result<Lot> {
        self.seconds += step.seconds();
        for c in &r.charged.components {
            if let Component::Chemical { formula, mol, .. } = c {
                let kg = mol
                    * species_molar_mass_formula(formula, elements)
                        .map_err(|e| RadiochemError::Data(e.to_string()))?;
                *self.reagent_kg.entry(formula.clone()).or_default() += kg;
            }
        }
        self.charged.push(r.charged);
        self.gases.push(r.gas);
        // The caller routes the liquid and the solid.
        let Routed { liquid, solid, .. } = r;
        self.residues.push(solid);
        Ok(liquid)
    }
}

fn nonempty(lot: &Lot) -> bool {
    lot.components.iter().any(|c| match c {
        Component::Chemical { mol, .. } => *mol > 0.0,
        _ => true,
    })
}

/// Runs the flowsheet of `make` on `feed`.
pub fn run(
    make: NucMake,
    feed: &Lot,
    flow: &NucFlow,
    radio: &RadioSettings,
    table: &NuclideTable,
    elements: &ElementTable,
) -> Result<NucBatch> {
    let mut b = match make {
        NucMake::Uranium => run_uranium(feed, flow, radio, table, elements)?,
        NucMake::Monazite => run_monazite(feed, flow, radio, table, elements)?,
        NucMake::Radium => run_radium(feed, flow, radio, table, elements)?,
    };
    // The stores hold one lot of each kind, so the steps' lots of different
    // materials are given the store's.
    for l in &mut b.residues {
        l.material = RESIDUE_MATERIAL.into();
    }
    for l in &mut b.liquors {
        l.material = LIQUOR_MATERIAL.into();
    }
    for l in &mut b.gases {
        l.material = GAS_MATERIAL.into();
    }
    // The empty lots of the steps are dropped.
    b.residues.retain(nonempty);
    b.liquors.retain(nonempty);
    b.gases.retain(nonempty);
    Ok(b)
}

fn kg_of(lot: &Lot, elements: &ElementTable) -> Result<f64> {
    lot.mass_kg(elements)
        .map_err(|e| RadiochemError::Data(e.to_string()))
}

fn run_uranium(
    feed: &Lot,
    flow: &NucFlow,
    s: &RadioSettings,
    table: &NuclideTable,
    elements: &ElementTable,
) -> Result<NucBatch> {
    let f = &flow.uranium;
    let mut b = NucBatch::default();
    let u = mol_of(feed, "UO2");
    if u <= 0.0 {
        return Err(RadiochemError::Missing("uraninite"));
    }
    let kg = kg_of(feed, elements)?;
    let leach = OreStep::LeachUranium {
        sulfuric_mol: f.acid_per_uo2 * u,
        oxidant_mol: f.oxidant_per_uo2 * u,
        water_kg: f.water_kg_per_kg_ore * kg,
    };
    let liquor = leach_uranium(
        feed,
        f.acid_per_uo2 * u,
        f.oxidant_per_uo2 * u,
        f.water_kg_per_kg_ore * kg,
        s,
        table,
        elements,
    )
    .and_then(|r| b.take(&leach, r, elements))?;
    let acid_left = mol_of(&liquor, "H2SO4");
    let dissolved = mol_of(&liquor, "UO2SO4");
    let naoh = (2.0 * acid_left + 3.0 * dissolved) * f.naoh_excess;
    let step = OreStep::PrecipitateDiuranate { naoh_mol: naoh };
    let routed = precipitate_diuranate(&liquor, naoh, s, table, elements)?;
    let filtrate = b.take(&step, routed, elements)?;
    // `take` put the solid with the residues; the diuranate is the product.
    let yellow = b
        .residues
        .pop()
        .ok_or(RadiochemError::Missing("diuranate"))?;
    b.products.push((Product::UraniumYellow, yellow));
    b.liquors.push(filtrate);
    Ok(b)
}

/// The base that brings the liquor to `target` pH (bisection; the pH rises with
/// the base).
fn naoh_for_ph(liquor: &Lot, target: f64, elements: &ElementTable) -> Result<f64> {
    let mut hi = 1e-6;
    for _ in 0..80 {
        if liquor_ph(liquor, hi, elements)? >= target {
            break;
        }
        hi *= 2.0;
    }
    let mut lo = 0.0;
    for _ in 0..80 {
        let mid = 0.5 * (lo + hi);
        if liquor_ph(liquor, mid, elements)? < target {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    Ok(0.5 * (lo + hi))
}

fn run_monazite(
    feed: &Lot,
    flow: &NucFlow,
    s: &RadioSettings,
    table: &NuclideTable,
    elements: &ElementTable,
) -> Result<NucBatch> {
    let f = &flow.monazite;
    let mut b = NucBatch::default();
    let th = mol_of(feed, "ThSiO4");
    let ree: f64 = ["CePO4", "LaPO4", "NdPO4"]
        .iter()
        .map(|p| mol_of(feed, p))
        .sum();
    if th + ree <= 0.0 {
        return Err(RadiochemError::Missing("monazite"));
    }
    let kg = kg_of(feed, elements)?;
    let ext = s.monazite.digest_extraction;
    let acid = f.acid_excess * ext * (1.5 * ree + 2.0 * th);
    let water = f.water_kg_per_kg_sand * kg;
    let step = OreStep::DigestMonazite {
        sulfuric_mol: acid,
        water_kg: water,
    };
    let routed = digest_monazite(feed, acid, water, s, table, elements)?;
    let liquor = b.take(&step, routed, elements)?;
    // Thorium comes out first, at the pH the settings choose.
    let naoh = naoh_for_ph(&liquor, f.thorium_target_ph, elements)?;
    let step = OreStep::PrecipitateThorium { naoh_mol: naoh };
    let (routed, _ph) = precipitate_thorium(&liquor, naoh, s, table, elements)?;
    let filtrate = b.take(&step, routed, elements)?;
    let phosphate = b
        .residues
        .pop()
        .ok_or(RadiochemError::Missing("thorium phosphate"))?;
    // The thorium phosphate becomes the nitrate solution.
    let th_mol = 3.0 * mol_of(&phosphate, "Th3(PO4)4");
    let base = 4.0 * th_mol * f.nitrate_excess;
    let step = OreStep::ThoriumNitrate {
        naoh_mol: base,
        hno3_mol: base,
        water_kg: f.nitrate_water_kg_per_mol_th * th_mol,
    };
    let routed = thorium_nitrate(
        &phosphate,
        base,
        base,
        f.nitrate_water_kg_per_mol_th * th_mol,
        s,
        table,
        elements,
    )?;
    let nitrate = b.take(&step, routed, elements)?;
    // `take` kept the solid left over from the nitrate step with the residues.
    b.products.push((Product::ThoriumNitrate, nitrate));
    // The rare earths from the filtrate.
    let need = 2.0 * mol_of(&filtrate, "Th(SO4)2")
        + 3.0
            * ["Ce2(SO4)3", "La2(SO4)3", "Nd2(SO4)3"]
                .iter()
                .map(|x| mol_of(&filtrate, x))
                .sum::<f64>();
    let oxalic = need * f.oxalic_excess;
    let step = OreStep::PrecipitateRareEarths { oxalic_mol: oxalic };
    let routed = precipitate_rare_earths(&filtrate, oxalic, s, table, elements)?;
    let liquor2 = b.take(&step, routed, elements)?;
    let oxalates = b
        .residues
        .pop()
        .ok_or(RadiochemError::Missing("rare-earth oxalate"))?;
    b.products.push((Product::RareEarthOxalate, oxalates));
    b.liquors.push(liquor2);
    Ok(b)
}

fn run_radium(
    feed: &Lot,
    flow: &NucFlow,
    s: &RadioSettings,
    table: &NuclideTable,
    elements: &ElementTable,
) -> Result<NucBatch> {
    let f = &flow.radium;
    let mut b = NucBatch::default();
    let kg = kg_of(feed, elements)?;
    // The acid the dissolution takes: charge a surplus and see what is left.
    const SURPLUS: f64 = 1e9;
    let probe = dissolve_residue(feed, SURPLUS, 0.0, s, table, elements)?;
    let left: f64 = [&probe.liquid, &probe.solid, &probe.gas]
        .iter()
        .map(|l| mol_of(l, "HCl"))
        .sum();
    let used = SURPLUS - left;
    if used <= 0.0 {
        return Err(RadiochemError::Missing("radium"));
    }
    let hcl = used * f.hcl_excess;
    let water = f.water_kg_per_kg_residue * kg;
    let step = OreStep::DissolveResidue {
        hcl_mol: hcl,
        water_kg: water,
    };
    let routed = dissolve_residue(feed, hcl, water, s, table, elements)?;
    let solution = b.take(&step, routed, elements)?;
    // The residue the acid left goes back to the store (already in `residues`).
    let carrier = f.bacl2_mol_per_kg_residue * kg;
    let sulfuric =
        (carrier + mol_of(&solution, "PbCl2") + mol_of(&solution, "RaCl2")) * f.sulfuric_excess;
    let step = OreStep::CoprecipitateRadium {
        bacl2_mol: carrier,
        sulfuric_mol: sulfuric,
    };
    let routed = coprecipitate_radium(&solution, carrier, sulfuric, s, table, elements)?;
    let filtrate = b.take(&step, routed, elements)?;
    b.liquors.push(filtrate);
    let sulfate = b
        .residues
        .pop()
        .ok_or(RadiochemError::Missing("barium sulfate"))?;
    let ba = mol_of(&sulfate, "BaSO4") + mol_of(&sulfate, "RaSO4");
    let step = OreStep::ConvertToChloride {
        carbon_mol: 4.0 * ba * f.carbon_excess,
        hcl_mol: 2.0 * ba * f.hcl_excess_conversion,
        water_kg: f.conversion_water_kg_per_mol * ba,
    };
    let routed = convert_to_chloride(
        &sulfate,
        4.0 * ba * f.carbon_excess,
        2.0 * ba * f.hcl_excess_conversion,
        f.conversion_water_kg_per_mol * ba,
        table,
        elements,
    )?;
    let chloride = b.take(&step, routed, elements)?;
    let water_in = mol_of(&chloride, "H2O")
        * species_molar_mass_formula("H2O", elements)
            .map_err(|e| RadiochemError::Data(e.to_string()))?;
    let evaporate = f.evaporate_fraction * water_in;
    let step = OreStep::CrystalliseChloride {
        crystallised: f.crystallised,
        water_kg: 0.0,
        evaporate_kg: evaporate,
    };
    let routed = crystallise_chloride(
        &chloride,
        f.crystallised,
        0.0,
        evaporate,
        s,
        table,
        elements,
    )?;
    let mother = b.take(&step, routed, elements)?;
    let crystals = b
        .residues
        .pop()
        .ok_or(RadiochemError::Missing("chloride crystals"))?;
    b.products.push((Product::RadiumChloride, crystals));
    b.liquors.push(mother);
    Ok(b)
}
