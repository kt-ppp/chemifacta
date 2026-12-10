//! FAT1d (docs/design/fat1-soap.md decisions 1-4, 7-10, 12): a soap
//! works' 4-day batch cycle.
//!
//! At batch start (day 1 of a 4-day cycle), full batch raw materials are drawn:
//! tallow and coconut oil from `works_store` (`tallow`, `coconut_oil`), soda ash
//! from local soda works / depot, quicklime from `works_store` (`quicklime`),
//! salt from local saltworks / depot, and river water from the facility cell's
//! own water node (`water_node_at(works.position)`). Causticizing (3 m^3
//! vessels), saponification (with hard-water 1:2 soap precipitation), boiling
//! evaporation, salting out, and separation are solved by `chemifacta_core::soap::works::run_batch`.
//!
//! While the batch is in the kettle (days 1..3), its contents remain inside
//! `Works.soapworks.in_batch` so element/mass conservation (`works_audit`) holds
//! every day. Fuel is burned day by day (1/4 of batch heat net requirement per
//! running day); if fuel runs out mid-batch, the factory stops and resumes on the
//! day fuel returns. At completion (day 4), `soap` and `mud_scum` enter
//! `works_store`, boil off-gas (`CO2` + `H2O`) enters air, and aqueous effluent
//! (water + dissolved ions + conservative glycerol `C3H8O3`) enters the river at
//! the works cell's water node.
//!
//! ELEC2d (docs/design/elec2-chloralkali.md added decision 7): caustic soda
//! in the warehouse (the 50 % soda first, then the cell liquor) replaces as
//! much causticizing as its hydroxide covers: the soda ash, quicklime and
//! causticizing water shrink in proportion; the liquor's water counts as
//! kettle water (the kettle draws only what is still short of the full
//! batch's lye and kettle water); the salt in it is salted out with the
//! rest. Its sodium chlorate (not in the soap model) leaves with the spent
//! lye.

use super::*;
use chemifacta_core::{
    fertilizer::SO4_2MINUS_RECORD,
    kiln::{self, Fuel},
    metallurgy::lot::{Component, species_molar_mass, species_molar_mass_formula},
    soap::{
        self, Amounts, IONS, Ion, MATERIAL_SODA_ASH, MATERIAL_SPENT_LYE, MATERIAL_WATER,
        REAGENT_IMPURITY_RECORD, SALT_RECORD, SODA_RECORD,
        recovery::{self, RecoveryInput, RecoveryOutput},
        works::{SoapBatchInput, extra_salt_to_grain, full_charge_lye, run_batch, works_settings},
    },
};
use chemifacta_environment::Micrograms;

pub(super) const SALT_CARGO: &str = "salt";
const SALT_FORMULA: &str = "NaCl";

/// The share of `full` that `held` covers (all of it within rounding).
fn share_of(held: f64, full: f64) -> f64 {
    let share = (held / full).clamp(0.0, 1.0);
    if share > 1.0 - 1e-9 { 1.0 } else { share }
}

/// The reagents of one batch of `fat_kg` once `share` of the lye is bought
/// caustic soda, kg.
#[derive(Debug, Clone, Copy)]
pub(super) struct Recipe {
    soda_kg: f64,
    lime_kg: f64,
    causticize_water_kg: f64,
}
fn recipe(fat_kg: f64, share: f64) -> Result<Recipe> {
    let f = &works_settings().map_err(error)?.formulation;
    let own = (1.0 - share).max(0.0);
    Ok(Recipe {
        soda_kg: fat_kg * f.soda_ash_per_fat_kg * own,
        lime_kg: fat_kg * f.quicklime_per_fat_kg * own,
        causticize_water_kg: fat_kg * f.causticize_water_per_fat_kg * own,
    })
}

/// The hydroxide (mol) and water (kg) of the lye a batch of `fat_kg` would
/// causticize with pure reagents.
pub(super) fn full_lye(fat_kg: f64) -> Result<(f64, f64)> {
    let e = elements()?;
    let r = recipe(fat_kg, 0.0)?;
    let soda = soap::lots::soda_ash(r.soda_kg, "recipe", e).map_err(error)?;
    let lime = Lot::new(
        soap::MATERIAL_MIX,
        "recipe",
        vec![Component::Chemical {
            record: soap::QUICKLIME_RECORD.into(),
            formula: "CaO".into(),
            phase: "s".into(),
            mol: r.lime_kg / species_molar_mass_formula("CaO", e).map_err(error)?,
        }],
    );
    let water = soap::lots::water(r.causticize_water_kg, "recipe", e).map_err(error)?;
    full_charge_lye(&soda, &lime, &water, e).map_err(error)
}

/// Hydroxide in a warehouse caustic lot, mol per kg.
fn hydroxide_per_kg(lot: &Lot) -> Result<f64> {
    let oh: f64 = lot
        .components
        .iter()
        .map(|c| match c {
            Component::Chemical { formula, mol, .. } if formula == "OH-" => *mol,
            _ => 0.0,
        })
        .sum();
    Ok(oh / lot_kg(lot)?)
}

/// Bought caustic soda lots as the soap model reads them, with what it does
/// not read (sodium chlorate, for the spent lye).
pub(super) struct BoughtCaustic {
    lot: Lot,
    pub(super) chlorate: Stock,
    pub(super) water_kg: f64,
    pub(super) salt_kg: f64,
    pub(super) naoh_kg: f64,
}
pub(super) fn bought_caustic(lots: &[Lot]) -> Result<BoughtCaustic> {
    let e = elements()?;
    let mut components = Vec::new();
    let (mut chlorate_mol, mut sodium_back) = (0.0, 0.0);
    let (mut water_mol, mut salt_mol, mut oh_mol) = (0.0, 0.0, 0.0);
    for lot in lots {
        let mut chlorate_here = 0.0;
        for c in &lot.components {
            match c {
                Component::Chemical { formula, mol, .. } if formula == "ClO3-" => {
                    chlorate_here += mol;
                }
                other => components.push(other.clone()),
            }
        }
        chlorate_mol += chlorate_here;
        sodium_back += chlorate_here;
    }
    // The chlorate's sodium leaves with it.
    for c in &mut components {
        if let Component::Chemical { formula, mol, .. } = c
            && formula == "Na+"
            && sodium_back > 0.0
        {
            let take = sodium_back.min(*mol);
            *mol -= take;
            sodium_back -= take;
        }
    }
    for c in &components {
        if let Component::Chemical { formula, mol, .. } = c {
            match formula.as_str() {
                "H2O" => water_mol += mol,
                "Cl-" | "NaCl" => salt_mol += mol,
                "OH-" => oh_mol += mol,
                _ => {}
            }
        }
    }
    components.retain(|c| !matches!(c, Component::Chemical { mol, .. } if *mol <= 0.0));
    let mm = |f: &str| species_molar_mass_formula(f, e).map_err(error);
    let chlorate = if chlorate_mol > 0.0 {
        kg_stock([(
            Chemical::new("NaClO3", Phase::Aqueous)?,
            chlorate_mol * mm("NaClO3")?,
        )])?
    } else {
        Stock::default()
    };
    Ok(BoughtCaustic {
        lot: Lot::new(soap::MATERIAL_MIX, "caustic", components),
        chlorate,
        water_kg: water_mol * mm("H2O")?,
        salt_kg: salt_mol * mm("NaCl")?,
        naoh_kg: oh_mol * mm("NaOH")?,
    })
}

/// Check batch size and blend input constraints.
pub(super) fn checked_soap(settings: &WorksSettings, input: SoapInput) -> Result<SoapInput> {
    let max_batch_g = settings.max_grams_per_day.saturating_mul(4);
    if input.tallow_percent > 100
        || input.batch_fat_grams < 100_000
        || input.batch_fat_grams > max_batch_g
    {
        return Err(refusal(WorksRefusal::InvalidSoap));
    }
    Ok(input)
}

fn push_ion_pair(
    components: &mut Vec<Component>,
    cation: Ion,
    anion: Ion,
    cation_stoich: f64,
    anion_stoich: f64,
    mol: f64,
) {
    components.push(Component::Chemical {
        record: cation.record().into(),
        formula: cation.formula().into(),
        phase: "aq".into(),
        mol: cation_stoich * mol,
    });
    components.push(Component::Chemical {
        record: anion.record().into(),
        formula: anion.formula().into(),
        phase: "aq".into(),
        mol: anion_stoich * mol,
    });
}

fn reagent_lot_from_stock(
    stock: &Stock,
    material: &str,
    origin: &str,
    map_soda: bool,
) -> Result<Lot> {
    let e = elements()?;
    let nacl_s = Chemical::new(SALT_FORMULA, Phase::Solid)?;
    let nacl_aq = Chemical::new(SALT_FORMULA, Phase::Aqueous)?;
    let h2o_l = Chemical::new("H2O", Phase::Liquid)?;
    let cacl2_s = Chemical::new("CaCl2", Phase::Solid)?;
    let cacl2_aq = Chemical::new("CaCl2", Phase::Aqueous)?;
    let mgcl2_s = Chemical::new("MgCl2", Phase::Solid)?;
    let mgcl2_aq = Chemical::new("MgCl2", Phase::Aqueous)?;
    let soda_s = Chemical::new(super::kilns::SODA_ASH, Phase::Solid)?;
    let caco3_s = Chemical::new("CaCO3", Phase::Solid)?;
    let naoh_s = Chemical::new("NaOH", Phase::Solid)?;
    let mut components = Vec::new();
    for (c, m) in stock.entries() {
        let kg = m.0 as f64 / 1e9;
        if kg <= 0.0 {
            continue;
        }
        if *c == nacl_s || *c == nacl_aq {
            components.push(Component::Chemical {
                record: SALT_RECORD.into(),
                formula: SALT_FORMULA.into(),
                phase: "s".into(),
                mol: kg / species_molar_mass_formula(SALT_FORMULA, e).map_err(error)?,
            });
        } else if *c == h2o_l {
            components.push(Component::Chemical {
                record: MATERIAL_WATER.into(),
                formula: "H2O".into(),
                phase: "l".into(),
                mol: kg / species_molar_mass_formula("H2O", e).map_err(error)?,
            });
        } else if *c == cacl2_s || *c == cacl2_aq {
            let mol = kg / species_molar_mass_formula("CaCl2", e).map_err(error)?;
            push_ion_pair(&mut components, Ion::Calcium, Ion::Chloride, 1.0, 2.0, mol);
        } else if *c == mgcl2_s || *c == mgcl2_aq {
            let mol = kg / species_molar_mass_formula("MgCl2", e).map_err(error)?;
            push_ion_pair(
                &mut components,
                Ion::Magnesium,
                Ion::Chloride,
                1.0,
                2.0,
                mol,
            );
        } else if map_soda && *c == soda_s {
            components.push(Component::Chemical {
                record: SODA_RECORD.into(),
                formula: super::kilns::SODA_ASH.into(),
                phase: "s".into(),
                mol: kg / species_molar_mass_formula(super::kilns::SODA_ASH, e).map_err(error)?,
            });
        } else if map_soda && *c == caco3_s {
            components.push(Component::Phase {
                species: Species::Calcite,
                mol: kg / species_molar_mass(Species::Calcite, e).map_err(error)?,
            });
        } else if map_soda && *c == naoh_s {
            let mol = kg / species_molar_mass_formula("NaOH", e).map_err(error)?;
            push_ion_pair(&mut components, Ion::Sodium, Ion::Hydroxide, 1.0, 1.0, mol);
        } else {
            components.push(Component::Unresolved {
                record: REAGENT_IMPURITY_RECORD.into(),
                mass_kg: kg,
            });
        }
    }
    Ok(Lot::new(material, origin, components))
}

pub(super) fn salt_lot(stock: &Stock) -> Result<Lot> {
    reagent_lot_from_stock(stock, "material.salt", "salt", false)
}

pub(super) fn soap_soda_lot(stock: &Stock) -> Result<Lot> {
    reagent_lot_from_stock(stock, MATERIAL_SODA_ASH, "soda-ash", true)
}

/// Convert drawn river `water_stock` into causticizing water `Lot`, kettle
/// wash water `Lot` (`caust_share` / `1 - caust_share`), and any non-FAT1b
/// bystander solutes (passed straight through to river effluent).
pub fn river_water_parts(
    water_stock: &Stock,
    caust_share: f64,
    e: &chemifacta_core::element::ElementTable,
) -> Result<(Lot, Lot, Stock)> {
    let mut amt = Amounts::default();
    let mut bystander = Stock::default();
    let mm = |f: &str| species_molar_mass_formula(f, e).map_err(error);
    let canon =
        |f: &str, p: Phase| -> Result<String> { Ok(Chemical::new(f, p)?.formula().to_owned()) };
    let f_h2o = canon("H2O", Phase::Liquid)?;
    let f_nacl = canon("NaCl", Phase::Aqueous)?;
    let f_cacl2 = canon("CaCl2", Phase::Aqueous)?;
    let f_mgcl2 = canon("MgCl2", Phase::Aqueous)?;
    let f_hcl = canon("HCl", Phase::Aqueous)?;
    let f_naoh = canon("NaOH", Phase::Aqueous)?;
    let mut ion_map: BTreeMap<String, (Ion, &'static str)> = BTreeMap::new();
    for (ion, _, raw_formula) in IONS {
        ion_map.insert(canon(raw_formula, Phase::Aqueous)?, (ion, raw_formula));
    }

    for (c, m) in water_stock.entries() {
        let kg = m.0 as f64 / 1e9;
        if kg <= 0.0 {
            continue;
        }
        let formula = c.formula();
        if formula == f_h2o {
            amt.water += kg / mm("H2O")?;
        } else if formula == f_nacl {
            let mol = kg / mm("NaCl")?;
            *amt.ion_mut(Ion::Sodium) += mol;
            *amt.ion_mut(Ion::Chloride) += mol;
        } else if formula == f_cacl2 {
            let mol = kg / mm("CaCl2")?;
            *amt.ion_mut(Ion::Calcium) += mol;
            *amt.ion_mut(Ion::Chloride) += 2.0 * mol;
        } else if formula == f_mgcl2 {
            let mol = kg / mm("MgCl2")?;
            *amt.ion_mut(Ion::Magnesium) += mol;
            *amt.ion_mut(Ion::Chloride) += 2.0 * mol;
        } else if formula == f_hcl {
            let mol = kg / mm("HCl")?;
            *amt.ion_mut(Ion::Hydrogen) += mol;
            *amt.ion_mut(Ion::Chloride) += mol;
        } else if formula == f_naoh {
            let mol = kg / mm("NaOH")?;
            *amt.ion_mut(Ion::Sodium) += mol;
            *amt.ion_mut(Ion::Hydroxide) += mol;
        } else if let Some(&(ion, raw_f)) = ion_map.get(formula) {
            *amt.ion_mut(ion) += kg / mm(raw_f)?;
        } else {
            let s = Stock::new([(c.clone(), *m)])?;
            super::super::merge(&mut bystander, &s)?;
        }
    }
    // Keep `amt` and `bystander` mutually charge-balanced if bystander carried an
    // external ion (such as SO4^2- or K+) whose counter-ion sits in `amt`.
    let q_mol = amt.ion(Ion::Hydrogen)
        + amt.ion(Ion::Sodium)
        + 2.0 * amt.ion(Ion::Calcium)
        + 2.0 * amt.ion(Ion::Magnesium)
        + amt.ion(Ion::MagnesiumHydroxide)
        - amt.ion(Ion::Hydroxide)
        - amt.ion(Ion::Chloride)
        - 2.0 * amt.ion(Ion::Carbonate)
        - amt.ion(Ion::Bicarbonate);
    if q_mol > 1e-12 {
        let mut need = q_mol;
        for (ion, z) in [(Ion::Sodium, 1.0), (Ion::Hydrogen, 1.0)] {
            let have = amt.ion(ion);
            let mv = (need / z).min(have);
            if mv > 0.0 {
                *amt.ion_mut(ion) -= mv;
                let ug = (mv * mm(ion.formula())? * 1e9).round() as u128;
                if ug > 0 {
                    let s = Stock::new([(
                        Chemical::new(ion.formula(), Phase::Aqueous)?,
                        Micrograms(ug),
                    )])?;
                    super::super::merge(&mut bystander, &s)?;
                }
                need -= mv * z;
            }
        }
    } else if q_mol < -1e-12 {
        let mut need = -q_mol;
        for ion in [Ion::Chloride, Ion::Bicarbonate, Ion::Hydroxide] {
            let have = amt.ion(ion);
            let mv = need.min(have);
            if mv > 0.0 {
                *amt.ion_mut(ion) -= mv;
                let ug = (mv * mm(ion.formula())? * 1e9).round() as u128;
                if ug > 0 {
                    let s = Stock::new([(
                        Chemical::new(ion.formula(), Phase::Aqueous)?,
                        Micrograms(ug),
                    )])?;
                    super::super::merge(&mut bystander, &s)?;
                }
                need -= mv;
            }
        }
    }
    let s = caust_share.clamp(0.0, 1.0);
    let w_caust = amt.scaled(s).lot(MATERIAL_WATER, "river");
    let w_kettle = amt.scaled(1.0 - s).lot(MATERIAL_WATER, "river");
    Ok((w_caust, w_kettle, bystander))
}

pub(super) fn effluent_stock(
    eff_aq: &Amounts,
    bystander: &Stock,
    e: &chemifacta_core::element::ElementTable,
) -> Result<Stock> {
    let mm = |f: &str| species_molar_mass_formula(f, e).map_err(error);
    let mut pairs: Vec<(Chemical, Micrograms)> = Vec::new();
    let add_mol = |pairs: &mut Vec<(Chemical, Micrograms)>,
                   formula: &str,
                   phase: Phase,
                   mol: f64|
     -> Result<()> {
        if mol <= 0.0 {
            return Ok(());
        }
        let ug = (mol * mm(formula)? * 1e9).round() as u128;
        if ug > 0 {
            pairs.push((Chemical::new(formula, phase)?, Micrograms(ug)));
        }
        Ok(())
    };
    add_mol(&mut pairs, "H2O", Phase::Liquid, eff_aq.water)?;
    add_mol(&mut pairs, "C3H8O3", Phase::Aqueous, eff_aq.glycerol)?;
    for (ion, _, formula) in IONS {
        let mol = eff_aq.ion(ion);
        add_mol(&mut pairs, formula, Phase::Aqueous, mol)?;
    }
    let mut stock = Stock::new(pairs)?;
    super::super::merge(&mut stock, bystander)?;
    Ok(stock)
}

/// FAT1e: the lye's dissolved matter outside the soap model (from the works'
/// water and any bought caustic), as the components that stay in the crude.
fn solute_lot(stock: &Stock) -> Result<Lot> {
    let e = elements()?;
    let mut components = Vec::new();
    for (c, m) in stock.entries() {
        let formula = c.formula();
        let record = if let Some((_, record, _)) = IONS.iter().find(|(_, _, f)| *f == formula) {
            (*record).to_owned()
        } else if formula == "SO4^2-" {
            SO4_2MINUS_RECORD.to_owned()
        } else {
            format!("solute:{formula}")
        };
        let phase = match c.phase() {
            Phase::Solid => "s",
            Phase::Liquid => "l",
            Phase::Gas => "g",
            Phase::Aqueous => "aq",
        };
        let mol = m.0 as f64 / 1e9 / species_molar_mass_formula(formula, e).map_err(error)?;
        if mol > 0.0 {
            components.push(Component::Chemical {
                record,
                formula: formula.to_owned(),
                phase: phase.into(),
                mol,
            });
        }
    }
    Ok(Lot::new(soap::MATERIAL_MIX, "soap-lye", components))
}

/// FAT1e: the acid a batch's recovery draws and what it makes of the lye.
struct GlycerinPlan {
    hydrochloric: Option<ItemPlan>,
    sulfuric: Option<super::superphosphate::AcidDraw>,
    hydrochloric_expected: Option<Lot>,
    sulfuric_expected: Stock,
    out: RecoveryOutput,
}

impl GlycerinPlan {
    fn freight(&self) -> f64 {
        self.hydrochloric.as_ref().map_or(0.0, |p| p.freight)
            + self.sulfuric.as_ref().map_or(0.0, |d| d.freight)
    }
}

enum GlycerinChoice {
    /// The recovery runs on this batch.
    Run(Box<GlycerinPlan>),
    /// Not enough acid in the warehouse: the lye goes to the river.
    NoAcid,
    /// Nothing in the lye to recover.
    Nothing,
}

/// Two micrograms over the sulfuric acid needed, for the integer split of the
/// stocks it is drawn from.
const ACID_MARGIN_KG: f64 = 2e-9;

fn gas_lot_from_map(off_gas: &BTreeMap<String, f64>) -> Lot {
    let mut parts = Vec::new();
    for (formula, &mol) in off_gas {
        if mol > 0.0 {
            parts.push(Component::Chemical {
                record: format!("gas.{formula}"),
                formula: formula.clone(),
                phase: "g".into(),
                mol,
            });
        }
    }
    Lot::new(soap::MATERIAL_MIX, "soap-gas", parts)
}

/// FAT1e: the salt the recovery holds for the next salting-out, kg.
fn returned_salt_kg(state: &SoapWorksState) -> Result<f64> {
    state
        .recovery
        .as_ref()
        .and_then(|r| r.salt.as_ref())
        .map_or(Ok(0.0), lot_kg)
}

/// A reagent lot, or nothing when the recipe needs none.
pub(super) fn or_nothing(
    lot: Option<Lot>,
    need_kg: f64,
    material: &str,
    what: &str,
) -> Result<Lot> {
    match lot {
        Some(l) => Ok(l),
        None if need_kg <= 1e-9 => Ok(Lot::new(material, "none", Vec::new())),
        None => Err(error(what)),
    }
}

pub(super) fn batch_held_tally(batch: &SoapKettleBatch, tally: &mut Tally) -> Result<()> {
    tally.add_lot(&batch.soap)?;
    tally.add_lot(&batch.mud_scum)?;
    tally.add_stock(&batch.effluent_stock)?;
    tally.add_lot(&gas_lot_from_map(&batch.off_gas_mol))?;
    if let Some(g) = &batch.glycerin {
        tally.add_lot(&g.crude)?;
        tally.add_lot(&g.salt)?;
        tally.add_lot(&gas_lot_from_map(&g.off_gas_mol))?;
    }
    Ok(())
}

struct PlannedSoapSalt {
    returned: Option<(Lot, Option<Lot>)>,
    plan: super::kilns::SodaDraw,
    req_kg: f64,
    lots: Option<(Lot, Lot)>,
}

impl RegionalIndustry {
    pub(super) fn salt_stocks(
        &self,
    ) -> Result<Vec<(super::kilns::SodaSource, Option<Position>, &Stock)>> {
        self.product_depot_stocks(super::super::FactoryProduct::Salt, SALT_CARGO)
    }

    pub fn soapworks_salt_kg(&self) -> Result<f64> {
        let mut ug = 0u128;
        for (_, _, s) in self.salt_stocks()? {
            ug += mass(s)?;
        }
        Ok(ug as f64 / 1e9)
    }

    fn plan_soap_salt(
        &self,
        state: &SoapWorksState,
        wanted: f64,
        road: &mut Haul,
        region: &Region,
        pos: Position,
    ) -> Result<PlannedSoapSalt> {
        let held_salt = returned_salt_kg(state)?;
        let returned_kg = held_salt.min(wanted);
        let returned = match state.recovery.as_ref().and_then(|r| r.salt.as_ref()) {
            Some(lot) if returned_kg > 0.0 => Some(if returned_kg >= held_salt {
                (lot.clone(), None)
            } else {
                let (taken, rest) = lot.split(returned_kg / held_salt).map_err(error)?;
                (taken, Some(rest))
            }),
            _ => None,
        };
        let req_kg = wanted - returned_kg;
        let plan = self.salt_draw(req_kg, road, region, pos)?;
        if plan.kg < req_kg - 1e-6 {
            return Ok(PlannedSoapSalt {
                returned,
                plan,
                req_kg,
                lots: None,
            });
        }
        let salt_taken = or_nothing(
            self.dry_take_product_depot(SALT_CARGO, salt_lot, &plan, 1.0)?,
            req_kg,
            "material.salt",
            "soap salt",
        )?;
        let salted = match &returned {
            Some((back, _)) => {
                let mut parts = salt_taken.components.clone();
                parts.extend(back.components.iter().cloned());
                Lot::new(&salt_taken.material, &salt_taken.origin, parts)
            }
            None => salt_taken.clone(),
        };
        Ok(PlannedSoapSalt {
            returned,
            plan,
            req_kg,
            lots: Some((salt_taken, salted)),
        })
    }

    fn salt_draw(
        &self,
        kg: f64,
        road: &mut Haul,
        region: &Region,
        to: Position,
    ) -> Result<super::kilns::SodaDraw> {
        self.product_depot_draw(
            super::super::FactoryProduct::Salt,
            SALT_CARGO,
            salt_lot,
            kg,
            road,
            region,
            to,
        )
    }

    fn take_salt(&mut self, draw: &super::kilns::SodaDraw, share: f64) -> Result<Option<Lot>> {
        self.take_product_depot(SALT_CARGO, salt_lot, draw, share)
    }

    pub(super) fn take_soap_soda(
        &mut self,
        draw: &super::kilns::SodaDraw,
        share: f64,
    ) -> Result<Option<Lot>> {
        self.take_product_depot(super::kilns::SODA_ASH_CARGO, soap_soda_lot, draw, share)
    }

    fn mix_fats(tallow: Option<Lot>, coconut: Option<Lot>) -> Result<Lot> {
        let mut components = Vec::new();
        for lot in [tallow, coconut].into_iter().flatten() {
            components.extend(lot.components);
        }
        Ok(Lot::new(soap::MATERIAL_MIX, "soap-works", components))
    }

    /// The share of a batch's lye the warehouse's caustic soda covers.
    fn held_caustic_share(&self, fat_kg: f64) -> Result<f64> {
        if self.works_item_kg(CAUSTIC_SODA)? + self.works_item_kg(CAUSTIC_LIQUOR)? <= 0.0 {
            return Ok(0.0);
        }
        let mut held = 0.0;
        for item in [CAUSTIC_SODA, CAUSTIC_LIQUOR] {
            if let Some(lot) = self.works_store().get(item) {
                held += hydroxide_per_kg(lot)? * lot_kg(lot)?;
            }
        }
        let (full, _) = full_lye(fat_kg)?;
        Ok(share_of(held, full))
    }

    /// The caustic soda a batch draws (the 50 % soda first, then the cell
    /// liquor): the parts and the share of the lye they cover.
    fn caustic_plan(
        &self,
        fat_kg: f64,
        road: &mut Haul,
        region: &Region,
        to: Position,
    ) -> Result<(Vec<(&'static str, ItemPlan)>, f64)> {
        let mut parts = Vec::new();
        if self.works_item_kg(CAUSTIC_SODA)? + self.works_item_kg(CAUSTIC_LIQUOR)? <= 0.0 {
            return Ok((parts, 0.0));
        }
        let (full, _) = full_lye(fat_kg)?;
        let mut left = full;
        for item in [CAUSTIC_SODA, CAUSTIC_LIQUOR] {
            let Some(lot) = self.works_store().get(item) else {
                continue;
            };
            let per_kg = hydroxide_per_kg(lot)?;
            if left <= full * 1e-9 || per_kg <= 0.0 {
                continue;
            }
            let plan = self.plan_item(road, region, item, left / per_kg, to)?;
            if plan.kg > 0.0 {
                left -= plan.kg * per_kg;
                parts.push((item, plan));
            }
        }
        Ok((parts, share_of(full - left, full)))
    }

    /// FAT1e: plan the recovery of a batch's spent lye with the warehouse's
    /// hydrochloric acid first and sulfuric acid for the rest.
    fn plan_glycerin(
        &self,
        lye: &Lot,
        carried: &Lot,
        road: &mut Haul,
        region: &Region,
        to: Position,
    ) -> Result<GlycerinChoice> {
        let e = elements()?;
        if Amounts::of(lye, e).map_err(error)?.glycerol <= 0.0 {
            return Ok(GlycerinChoice::Nothing);
        }
        let demand = recovery::acid_demand_mol(lye, e).map_err(error)?;
        let mut left = demand;
        let mut hydrochloric = None;
        let mut hydrochloric_expected = None;
        if left > 0.0
            && let Some(held) = self.works_store().get(HYDROCHLORIC_ACID)
        {
            let per_kg = recovery::hydrochloric_h_mol(held).map_err(error)? / lot_kg(held)?;
            if per_kg > 0.0 {
                let plan = self.plan_item(road, region, HYDROCHLORIC_ACID, left / per_kg, to)?;
                if plan.kg > 0.0 {
                    let kg: f64 = plan.parts.iter().map(|x| x.1).sum();
                    let lot = self
                        .dry_store_take(HYDROCHLORIC_ACID, kg)?
                        .ok_or_else(|| error("glycerin hydrochloric acid"))?;
                    left -= recovery::hydrochloric_h_mol(&lot).map_err(error)?;
                    hydrochloric = Some(plan);
                    hydrochloric_expected = Some(lot);
                }
            }
        }
        let mut sulfuric = None;
        let mut sulfuric_expected = Stock::default();
        if left > demand * 1e-9 {
            let h2so4_kg = 0.5 * left * species_molar_mass_formula("H2SO4", e).map_err(error)?
                + ACID_MARGIN_KG;
            let draw = self.plan_acid_draw(h2so4_kg, road, region, to)?;
            if draw.h2so4_kg + ACID_MARGIN_KG < h2so4_kg {
                return Ok(GlycerinChoice::NoAcid);
            }
            sulfuric_expected = self.dry_acid_draw(&draw)?;
            sulfuric = Some(draw);
        }
        let sulfuric_lot = sulfuric
            .is_some()
            .then(|| super::superphosphate::acid_lot_from_stock(&sulfuric_expected))
            .transpose()?;
        let out = recovery::run_recovery(
            RecoveryInput {
                lye,
                carried,
                hydrochloric: hydrochloric_expected.as_ref(),
                sulfuric: sulfuric_lot.as_ref(),
            },
            e,
        )
        .map_err(error)?;
        Ok(GlycerinChoice::Run(Box::new(GlycerinPlan {
            hydrochloric,
            sulfuric,
            hydrochloric_expected,
            sulfuric_expected,
            out,
        })))
    }

    /// FAT1e: take a planned recovery's acid; the batch's recovery as held
    /// in the kettle.
    fn take_glycerin(&mut self, plan: GlycerinPlan, fuel_kg: f64) -> Result<GlycerinBatch> {
        let mut hydrochloric_kg = 0.0;
        if let Some(p) = &plan.hydrochloric {
            let lot = self
                .store_take_parts(HYDROCHLORIC_ACID, &p.parts)?
                .ok_or_else(|| error("glycerin hydrochloric acid"))?;
            debug_assert_eq!(Some(&lot), plan.hydrochloric_expected.as_ref());
            hydrochloric_kg = lot_kg(&lot)?;
        }
        let mut sulfuric_kg = 0.0;
        if let Some(d) = &plan.sulfuric {
            let stock = self.take_acid_draw(d)?;
            debug_assert_eq!(stock, plan.sulfuric_expected);
            let lot = super::superphosphate::acid_lot_from_stock(&stock)?;
            self.works_account.inputs.add_lot(&lot)?;
            sulfuric_kg = mass(&stock)? as f64 / 1e9;
        }
        let out = plan.out;
        Ok(GlycerinBatch {
            crude: out.crude,
            salt: out.salt,
            off_gas_mol: out.off_gas_mol,
            glycerol_kg: out.glycerol_kg,
            crude_kg: out.crude_kg,
            purity: out.purity,
            hydrochloric_kg,
            sulfuric_kg,
            salt_kg: out.recovered_salt_kg,
            heat: out.heat,
            fuel_kg,
        })
    }

    pub(super) fn water_node_at_works(&self, pos: Position) -> Result<u32> {
        self.environment
            .world_grid()
            .and_then(|g| g.water_node_at(pos))
            .ok_or_else(|| error("soap works cell has no water node"))
    }

    pub(super) fn soap_works_ready(
        &self,
        works: &Works,
        _region: &Region,
    ) -> Result<std::result::Result<(), WorksReason>> {
        let state = works
            .soapworks
            .as_ref()
            .ok_or_else(|| error("soap works without state"))?;
        if !self.kiln_fuel_held(state.input.fuel)? {
            return Ok(Err(WorksReason::NoFuel));
        }
        if state.in_batch.is_some() {
            return Ok(Ok(()));
        }
        let s = works_settings().map_err(error)?;
        let f = &s.formulation;
        let fat_kg = state.input.batch_fat_grams as f64 / 1000.0;
        let need_tallow = fat_kg * f64::from(state.input.tallow_percent) / 100.0;
        let need_coco = fat_kg - need_tallow;
        let have_tallow = self.works_item_kg(TALLOW)?;
        let have_coco = self.works_item_kg(COCONUT_OIL)?;
        let tallow_ok = need_tallow <= 1e-9 || have_tallow >= need_tallow - 1e-6;
        let coco_ok = need_coco <= 1e-9 || have_coco >= need_coco - 1e-6;
        if !tallow_ok || !coco_ok {
            if have_tallow <= 1e-9 && have_coco <= 1e-9 {
                return Ok(Err(WorksReason::NoFat));
            }
            if !tallow_ok && (!coco_ok && have_tallow <= 1e-9 && have_coco <= 1e-9) {
                return Ok(Err(WorksReason::NoFat));
            }
            if !tallow_ok {
                return Ok(Err(WorksReason::NoTallow));
            }
            return Ok(Err(WorksReason::NoCoconutOil));
        }
        let share = self.held_caustic_share(fat_kg)?;
        let r = recipe(fat_kg, share)?;
        // BUG2: the recipe's soda ash and quicklime are pure; the stocks are
        // counted by their Na2CO3 and free lime.
        if self.soda_na2co3_kg()? < r.soda_kg - 1e-6 {
            return Ok(Err(WorksReason::NoSodaAsh));
        }
        if self.works_item_kg(QUICKLIME)? * self.quicklime_free_lime_share()? < r.lime_kg - 1e-6 {
            return Ok(Err(WorksReason::NoQuicklime));
        }
        let need_salt = fat_kg * f.salt_per_fat_kg - returned_salt_kg(state)?;
        if self.soapworks_salt_kg()? < need_salt - 1e-6 {
            return Ok(Err(WorksReason::NoSalt));
        }
        let water_node = self.water_node_at_works(works.position)?;
        // With bought caustic the kettle needs at most this.
        let need_water_kg = if share > 0.0 {
            r.causticize_water_kg + fat_kg * f.kettle_water_per_fat_kg * (1.0 - share)
        } else {
            fat_kg * (f.causticize_water_per_fat_kg + f.kettle_water_per_fat_kg)
        };
        let need_liters = need_water_kg.ceil() as u64;
        let have_water_ug = self
            .environment
            .water_node_stock(water_node)
            .map_or(0, |s| s.water_mass().0);
        if have_water_ug < u128::from(need_liters) * 1_000_000_000 {
            return Ok(Err(WorksReason::NoWater));
        }
        Ok(Ok(()))
    }

    pub(super) fn step_soap_works(
        &mut self,
        works: &mut Works,
        day: u64,
        emissions: &mut Vec<chemifacta_environment::Emission>,
        at: Today<'_>,
    ) -> Result<std::result::Result<(WorksRecord, u64), WorksReason>> {
        let e = elements()?;
        let core_settings = works_settings().map_err(error)?;
        let f = &core_settings.formulation;
        let mut state = works
            .soapworks
            .clone()
            .ok_or_else(|| error("soap works without state"))?;
        let pos = works.position;
        let fuel_kind = state.input.fuel;

        let Some((fuel_lot, fuel_reach)) = self.fuel_reach(fuel_kind, at.road, at.region, pos)?
        else {
            return Ok(Err(WorksReason::NoFuel));
        };
        let fuel: Fuel = kiln::fuel(&fuel_lot, e).map_err(error)?;

        // Either continue an active kettle batch (days 2..=4) or begin a fresh one.
        let mut active = state.in_batch.take();
        let mut start_plans = None;

        if active.is_none() {
            let fat_kg = state.input.batch_fat_grams as f64 / 1000.0;
            let req_tallow = fat_kg * f64::from(state.input.tallow_percent) / 100.0;
            let req_coco = fat_kg - req_tallow;
            let tallow_plan = if req_tallow > 1e-9 {
                let p = self.plan_item(at.road, at.region, TALLOW, req_tallow, pos)?;
                if p.kg < req_tallow - 1e-6 {
                    return Ok(Err(WorksReason::NoTallow));
                }
                Some(p)
            } else {
                None
            };
            let coco_plan = if req_coco > 1e-9 {
                let p = self.plan_item(at.road, at.region, COCONUT_OIL, req_coco, pos)?;
                if p.kg < req_coco - 1e-6 {
                    return Ok(Err(WorksReason::NoCoconutOil));
                }
                Some(p)
            } else {
                None
            };
            let (caustic_parts, share) = self.caustic_plan(fat_kg, at.road, at.region, pos)?;
            let mut caustic_lots = Vec::new();
            for (item, p) in &caustic_parts {
                if let Some(lot) = self.dry_store_take(item, p.parts.iter().map(|x| x.1).sum())? {
                    caustic_lots.push(lot);
                }
            }
            let bought = (!caustic_lots.is_empty())
                .then(|| bought_caustic(&caustic_lots))
                .transpose()?;
            let r = recipe(fat_kg, share)?;
            // BUG2: the soda ash holding the recipe's Na2CO3 and the quicklime
            // holding its free lime.
            let (soda_plan, na2co3_kg) =
                self.soda_draw_by_na2co3(r.soda_kg, soap_soda_lot, at.road, at.region, pos)?;
            if na2co3_kg < r.soda_kg - 1e-6 {
                return Ok(Err(WorksReason::NoSodaAsh));
            }
            let req_soda = soda_plan.kg;
            let req_lime = if r.lime_kg > 0.0 {
                let lime_share = self.quicklime_free_lime_share()?;
                if lime_share <= 0.0 {
                    return Ok(Err(WorksReason::NoQuicklime));
                }
                r.lime_kg / lime_share
            } else {
                0.0
            };
            let lime_plan = self.plan_item(at.road, at.region, QUICKLIME, req_lime, pos)?;
            if lime_plan.kg < req_lime - 1e-6 {
                return Ok(Err(WorksReason::NoQuicklime));
            }
            let (kettle_water_kg, salt_in_caustic_kg) = match &bought {
                Some(b) => {
                    let (_, lye_water_kg) = full_lye(fat_kg)?;
                    (
                        (fat_kg * f.kettle_water_per_fat_kg + share * lye_water_kg - b.water_kg)
                            .max(0.0),
                        b.salt_kg,
                    )
                }
                None => (fat_kg * f.kettle_water_per_fat_kg, 0.0),
            };
            // FAT1e: the salt the recovery took out of the last lye first.
            let base_wanted = (fat_kg * f.salt_per_fat_kg - salt_in_caustic_kg).max(0.0);
            let base_planned = self.plan_soap_salt(&state, base_wanted, at.road, at.region, pos)?;
            let Some((base_salt_taken, base_salted)) = base_planned.lots else {
                return Ok(Err(WorksReason::NoSalt));
            };
            let base_returned = base_planned.returned;
            let base_salt_plan = base_planned.plan;
            let base_req = base_planned.req_kg;
            let water_node = self.water_node_at_works(pos)?;
            // Without bought caustic the water is the whole recipe's, by the
            // same arithmetic as before ELEC2d (a rounding apart would draw a
            // different litre in an old save).
            let (total_w, causticize_share) = if bought.is_some() {
                let total = r.causticize_water_kg + kettle_water_kg;
                let share = if total > 0.0 {
                    r.causticize_water_kg / total
                } else {
                    0.0
                };
                (total, share)
            } else {
                let per_fat = f.causticize_water_per_fat_kg + f.kettle_water_per_fat_kg;
                (fat_kg * per_fat, f.causticize_water_per_fat_kg / per_fat)
            };
            let water_liters = total_w.ceil() as u64;
            let have_w = self
                .environment
                .water_node_stock(water_node)
                .map_or(0, |s| s.water_mass().0);
            if have_w < u128::from(water_liters) * 1_000_000_000 {
                return Ok(Err(WorksReason::NoWater));
            }
            let t_dry = match &tallow_plan {
                Some(p) => self.dry_store_take(TALLOW, p.parts.iter().map(|x| x.1).sum())?,
                None => None,
            };
            let c_dry = match &coco_plan {
                Some(p) => self.dry_store_take(COCONUT_OIL, p.parts.iter().map(|x| x.1).sum())?,
                None => None,
            };
            let fat_taken = Self::mix_fats(t_dry, c_dry)?;
            let soda_taken = or_nothing(
                self.dry_take_product_depot(
                    super::kilns::SODA_ASH_CARGO,
                    soap_soda_lot,
                    &soda_plan,
                    1.0,
                )?,
                req_soda,
                MATERIAL_SODA_ASH,
                "soap soda ash",
            )?;
            let lime_taken = or_nothing(
                self.dry_store_take(QUICKLIME, lime_plan.parts.iter().map(|x| x.1).sum())?,
                req_lime,
                soap::MATERIAL_MIX,
                "soap quicklime",
            )?;
            let water_stock = match water_liters {
                0 => Stock::default(),
                liters => super::super::preview_water(&self.environment, water_node, liters)?,
            };
            let (w_c, w_k, mut bystander) = river_water_parts(&water_stock, causticize_share, e)?;
            if let Some(b) = &bought {
                super::super::merge(&mut bystander, &b.chlorate)?;
            }
            let base_input = SoapBatchInput {
                fat: &fat_taken,
                soda_ash: &soda_taken,
                quicklime: &lime_taken,
                salt: &base_salted,
                water_causticize: &w_c,
                water_kettle: &w_k,
                caustic: bought.as_ref().map(|b| &b.lot),
            };
            let base_out = run_batch(base_input, e).map_err(error)?;
            // FAT1f: if the base charge does not grain (e.g. pure coconut oil),
            // add salt from warehouse/depot until it grains; if salt is short,
            // run with the base charge only and flag `salt_short`.
            let (returned, salt_plan, req_salt, salt_taken, out) = if base_out.grained {
                (
                    base_returned,
                    base_salt_plan,
                    base_req,
                    base_salt_taken,
                    base_out,
                )
            } else {
                let mut total_wanted = base_wanted;
                let mut sample = soap::lots::salt(1.0, "estimate", e).map_err(error)?;
                let mut cur_salted = base_salted.clone();
                let mut chosen = None;
                for _ in 0..4 {
                    let cur_input = SoapBatchInput {
                        salt: &cur_salted,
                        ..base_input
                    };
                    let Some(extra_kg) =
                        extra_salt_to_grain(cur_input, &sample, e).map_err(error)?
                    else {
                        break;
                    };
                    if extra_kg <= 0.0 {
                        break;
                    }
                    total_wanted += extra_kg;
                    let planned =
                        self.plan_soap_salt(&state, total_wanted, at.road, at.region, pos)?;
                    let Some((taken, salted)) = planned.lots else {
                        break;
                    };
                    let trial_out = run_batch(
                        SoapBatchInput {
                            salt: &salted,
                            ..base_input
                        },
                        e,
                    )
                    .map_err(error)?;
                    if trial_out.grained {
                        chosen = Some((
                            planned.returned,
                            planned.plan,
                            planned.req_kg,
                            taken,
                            trial_out,
                        ));
                        break;
                    }
                    let taken_kg = lot_kg(&taken)?;
                    if taken_kg > 0.0 {
                        sample = taken.scaled(1.0 / taken_kg);
                    }
                    cur_salted = salted;
                }
                match chosen {
                    Some(found) => found,
                    None => (
                        base_returned,
                        base_salt_plan,
                        base_req,
                        base_salt_taken,
                        base_out,
                    ),
                }
            };
            let salt_short = !out.grained;
            let batch_fuel_kg = out.heat.fuel_kg(&fuel).map_err(error)?;
            // FAT1e: the recovery takes this batch's lye if the acid is held.
            let glycerin = if state.recovery.is_some() {
                let lye = out.effluent_aq.lot(MATERIAL_SPENT_LYE, "soap-works");
                let carried = solute_lot(&bystander)?;
                Some(self.plan_glycerin(&lye, &carried, at.road, at.region, pos)?)
            } else {
                None
            };
            let recovery_fuel_kg = match &glycerin {
                Some(GlycerinChoice::Run(g)) => g.out.heat.fuel_kg(&fuel).map_err(error)?,
                _ => 0.0,
            };
            let days = core_settings.works.batch_days as f64;
            let day1_fuel_kg = if recovery_fuel_kg > 0.0 {
                (batch_fuel_kg + recovery_fuel_kg) / days
            } else {
                batch_fuel_kg / days
            };
            if fuel_reach + 1e-6 < day1_fuel_kg {
                return Ok(Err(WorksReason::NoFuel));
            }
            let fuel_take = self.fuel_take(fuel_kind, day1_fuel_kg, at.road, at.region, pos)?;
            let caustic_freight: f64 = caustic_parts.iter().map(|(_, p)| p.freight).sum();
            let acid_freight = match &glycerin {
                Some(GlycerinChoice::Run(g)) => g.freight(),
                _ => 0.0,
            };
            let mat_freight = caustic_freight
                + acid_freight
                + tallow_plan.as_ref().map_or(0.0, |p| p.freight)
                + coco_plan.as_ref().map_or(0.0, |p| p.freight)
                + soda_plan.freight(1.0)
                + lime_plan.freight
                + salt_plan.freight(1.0)
                + fuel_take.freight();
            let freight = charge_value(mat_freight)?;
            if freight > at.available {
                return Ok(Err(WorksReason::OperatingFunds));
            }
            start_plans = Some((
                (
                    caustic_parts,
                    bought.map_or(0.0, |b| b.naoh_kg),
                    [req_soda, req_lime, req_salt],
                ),
                tallow_plan,
                coco_plan,
                soda_plan,
                lime_plan,
                salt_plan,
                fuel_take,
                freight,
                water_node,
                water_liters,
                out,
                bystander,
                batch_fuel_kg,
                fat_taken,
                soda_taken,
                lime_taken,
                salt_taken,
                water_stock,
                (returned.map(|(_, rest)| rest), glycerin, recovery_fuel_kg),
                salt_short,
            ));
        }

        let (batch, fuel_taken, freight_paid, is_day_one) = if let Some((
            (caustic_parts, caustic_naoh_kg, [req_soda, req_lime, req_salt]),
            tallow_plan,
            coco_plan,
            soda_plan,
            lime_plan,
            salt_plan,
            fuel_take,
            freight,
            water_node,
            water_liters,
            out,
            bystander,
            batch_fuel_kg,
            fat_expected,
            soda_expected,
            lime_expected,
            salt_expected,
            water_expected,
            (salt_left, glycerin, recovery_fuel_kg),
            salt_short,
        )) = start_plans
        {
            let t_lot = match &tallow_plan {
                Some(p) => self.store_take_parts(TALLOW, &p.parts)?,
                None => None,
            };
            let c_lot = match &coco_plan {
                Some(p) => self.store_take_parts(COCONUT_OIL, &p.parts)?,
                None => None,
            };
            let fat_taken = Self::mix_fats(t_lot, c_lot)?;
            for (item, p) in &caustic_parts {
                self.store_take_parts(item, &p.parts)?;
            }
            let soda_taken = or_nothing(
                self.take_soap_soda(&soda_plan, 1.0)?,
                req_soda,
                MATERIAL_SODA_ASH,
                "soap soda ash",
            )?;
            self.works_account.inputs.add_lot(&soda_taken)?;
            let lime_taken = or_nothing(
                self.store_take_parts(QUICKLIME, &lime_plan.parts)?,
                req_lime,
                soap::MATERIAL_MIX,
                "soap quicklime",
            )?;
            let salt_taken = or_nothing(
                self.take_salt(&salt_plan, 1.0)?,
                req_salt,
                "material.salt",
                "soap salt",
            )?;
            self.works_account.inputs.add_lot(&salt_taken)?;
            let water_stock = match water_liters {
                0 => Stock::default(),
                liters => self.environment.extract_water(water_node, liters)?,
            };
            self.works_account.inputs.add_stock(&water_stock)?;
            debug_assert_eq!(fat_taken, fat_expected);
            debug_assert_eq!(soda_taken, soda_expected);
            debug_assert_eq!(lime_taken, lime_expected);
            debug_assert_eq!(salt_taken, salt_expected);
            debug_assert_eq!(water_stock, water_expected);

            // FAT1e: the returned salt left, the acid drawn, and where the
            // lye goes.
            if let Some(r) = works.soapworks.as_mut().and_then(|s| s.recovery.as_mut()) {
                if let Some(rest) = salt_left {
                    r.salt = rest;
                }
                r.acid_short = matches!(glycerin, Some(GlycerinChoice::NoAcid));
            }
            // FAT1e.1: the sodium sulfate that crystallizes as the pans boil
            // goes to the works' mud and scum.
            let mut mud_scum = out.mud_scum;
            let glycerin = match glycerin {
                Some(GlycerinChoice::Run(plan)) => {
                    let sulfate = &plan.out.sulfate.components;
                    if !sulfate.is_empty() {
                        let crystals =
                            Lot::new(&mud_scum.material, &mud_scum.origin, sulfate.clone());
                        mud_scum = mud_scum.merged(&crystals).map_err(error)?;
                    }
                    Some(self.take_glycerin(*plan, recovery_fuel_kg)?)
                }
                _ => None,
            };
            let eff_stock = match glycerin {
                Some(_) => Stock::default(),
                None => effluent_stock(&out.effluent_aq, &bystander, e)?,
            };
            let fuel_taken = self
                .take_fuel(&fuel_take)?
                .ok_or_else(|| error("soap works fuel"))?;
            let batch = SoapKettleBatch {
                fat_kg: state.input.batch_fat_grams as f64 / 1000.0,
                tallow_percent: state.input.tallow_percent,
                days_done: 1,
                days_total: core_settings.works.batch_days,
                water_node,
                soap: out.soap,
                mud_scum,
                effluent_stock: eff_stock,
                off_gas_mol: out.off_gas_mol,
                heat: out.heat,
                causticizers: out.causticizers,
                active_fraction: out.active_fraction,
                mean_soap_molar_mass_kg_per_mol: out.mean_soap_molar_mass_kg_per_mol,
                free_alkali_oh_mol_per_kg: out.free_alkali_oh_mol_per_kg,
                hardness_loss_soap_kg: out.hardness_loss_soap_kg,
                fuel_burned_kg: lot_kg(&fuel_taken)?,
                batch_fuel_kg,
                caustic_naoh_kg,
                glycerin,
                salt_short,
            };
            (batch, fuel_taken, freight, true)
        } else {
            let mut batch = active.take().expect("checked");
            let mut day_fuel_kg =
                batch.heat.fuel_kg(&fuel).map_err(error)? / batch.days_total as f64;
            if let Some(g) = &batch.glycerin {
                day_fuel_kg += g.heat.fuel_kg(&fuel).map_err(error)? / batch.days_total as f64;
            }
            if fuel_reach + 1e-6 < day_fuel_kg {
                if let Some(st) = works.soapworks.as_mut() {
                    st.in_batch = Some(batch);
                }
                return Ok(Err(WorksReason::NoFuel));
            }
            let fuel_take = self.fuel_take(fuel_kind, day_fuel_kg, at.road, at.region, pos)?;
            let freight = charge_value(fuel_take.freight())?;
            if freight > at.available {
                if let Some(st) = works.soapworks.as_mut() {
                    st.in_batch = Some(batch);
                }
                return Ok(Err(WorksReason::OperatingFunds));
            }
            let fuel_taken = self
                .take_fuel(&fuel_take)?
                .ok_or_else(|| error("soap works day fuel"))?;
            batch.days_done += 1;
            batch.fuel_burned_kg += lot_kg(&fuel_taken)?;
            (batch, fuel_taken, freight, false)
        };

        // Burn today's fuel (flue gas to air, ash to land).
        let fuel_today_kg = lot_kg(&fuel_taken)?;
        self.burn_fuel(works, fuel_kind, &fuel_taken, day, emissions)?;

        let complete = batch.days_done >= batch.days_total;
        let soap_kg = lot_kg(&batch.soap)?;
        let mud_kg = lot_kg(&batch.mud_scum)?;
        let record_fat_kg = if is_day_one { batch.fat_kg } else { 0.0 };
        let mut outputs_kg = BTreeMap::new();
        let soap_rec = SoapRecord {
            fuel: fuel_kind,
            fuel_kg: fuel_today_kg,
            batch_fat_kg: batch.fat_kg,
            tallow_percent: batch.tallow_percent,
            days_done: batch.days_done,
            days_total: batch.days_total,
            batch_complete: complete,
            soap_kg,
            active_fraction: batch.active_fraction,
            mud_scum_kg: mud_kg,
            hardness_loss_soap_kg: batch.hardness_loss_soap_kg,
            causticizers: batch.causticizers,
            heat_total_j: batch.heat.total_j,
            exit_k: batch.heat.exit_k,
            caustic_naoh_kg: batch.caustic_naoh_kg,
            glycerin: batch.glycerin.as_ref().map(|g| GlycerinRecord {
                crude_kg: g.crude_kg,
                glycerol_kg: g.glycerol_kg,
                purity: g.purity,
                acid_kg: g.hydrochloric_kg + g.sulfuric_kg,
                salt_kg: g.salt_kg,
                fuel_kg: g.fuel_kg,
            }),
            salt_short: batch.salt_short,
        };

        if complete {
            let water_node = batch.water_node;
            self.emit_flue(
                works,
                "soap-boil-gas",
                super::kilns::gas_list(&batch.off_gas_mol)?,
                day,
                emissions,
            )?;
            self.emit_water(
                works,
                water_node,
                "soap-spent-lye",
                batch.effluent_stock,
                day,
                emissions,
            )?;
            self.store_add_at(SOAP, batch.soap, Some(pos))?;
            self.store_add_at(MUD_SCUM, batch.mud_scum, Some(pos))?;
            outputs_kg.insert(SOAP.to_owned(), soap_kg);
            outputs_kg.insert(MUD_SCUM.to_owned(), mud_kg);
            if let Some(g) = batch.glycerin {
                self.emit_flue(
                    works,
                    "glycerin-pan-vapour",
                    super::kilns::gas_list(&g.off_gas_mol)?,
                    day,
                    emissions,
                )?;
                outputs_kg.insert(GLYCERIN.to_owned(), g.crude_kg);
                self.store_add_at(GLYCERIN, g.crude, Some(pos))?;
                if !g.salt.components.is_empty()
                    && let Some(r) = works.soapworks.as_mut().and_then(|s| s.recovery.as_mut())
                {
                    r.salt = Some(match r.salt.take() {
                        Some(held) => held.merged(&g.salt).map_err(error)?,
                        None => g.salt,
                    });
                }
            }
            if let Some(st) = works.soapworks.as_mut() {
                st.in_batch = None;
            }
        } else if let Some(st) = works.soapworks.as_mut() {
            st.in_batch = Some(batch);
        }

        Ok(Ok((
            WorksRecord {
                day,
                input_kg: record_fat_kg,
                outputs_kg,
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
                soap: Some(soap_rec),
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
            },
            freight_paid,
        )))
    }

    /// FAT1d/FAT1e: a demolished soap works' kettle is emptied: its solids,
    /// the recovery's crude and salt onto the land, the lye to the river and
    /// the gases to the air (those on the next day).
    pub(super) fn empty_soap_works(
        &mut self,
        id: u64,
        position: Position,
        state: SoapWorksState,
    ) -> Result<()> {
        let mut solids = Vec::new();
        let mut gases = Vec::new();
        if let Some(salt) = state.recovery.and_then(|r| r.salt) {
            solids.push(("demolish-recovered-salt", salt));
        }
        if let Some(batch) = state.in_batch {
            solids.push(("demolish-kettle-soap", batch.soap));
            solids.push(("demolish-kettle-scum", batch.mud_scum));
            gases.push(("demolish-kettle-gas", batch.off_gas_mol));
            if let Some(g) = batch.glycerin {
                solids.push(("demolish-glycerin", g.crude));
                solids.push(("demolish-glycerin-salt", g.salt));
                gases.push(("demolish-glycerin-vapour", g.off_gas_mol));
            }
            if mass(&batch.effluent_stock)? > 0 {
                self.works_account
                    .emitted
                    .add_stock(&batch.effluent_stock)?;
                self.works_pending.push(PendingRelease {
                    works: id,
                    port: "demolish-kettle-lye".into(),
                    position,
                    stock: batch.effluent_stock,
                });
            }
        }
        let day = self.day;
        for (port, lot) in solids {
            self.release_lot(id, port, ReleaseTo::Land, position, lot, day)?;
        }
        for (port, gas) in gases {
            let stock = kg_stock(super::kilns::gas_list(&gas)?)?;
            if mass(&stock)? == 0 {
                continue;
            }
            self.works_account.emitted.add_stock(&stock)?;
            self.works_pending.push(PendingRelease {
                works: id,
                port: port.into(),
                position,
                stock,
            });
        }
        Ok(())
    }

    /// FAT1d: update a soap works' next batch size, tallow share, and fuel.
    /// Applies from the next batch; an in-progress batch finishes unchanged.
    pub fn set_soapworks(&mut self, id: u64, input: SoapInput) -> Result<()> {
        let settings = WorksSettings::bundled()?;
        let input = checked_soap(settings, input)?;
        let rate_g = input.batch_fat_grams.div_ceil(4);
        let crew = settings.crew(WorksKind::SoapWorks, rate_g)?;
        let from_day = self.day + 1;
        let works = self.works_mut(id)?;
        let st = works
            .soapworks
            .as_mut()
            .ok_or_else(|| refusal(WorksRefusal::InvalidSoap))?;
        st.input = input;
        if rate_g != works.grams_per_day {
            works.rate_change = Some(WorksRateChange {
                grams_per_day: rate_g,
                crew_count: crew,
                from_day,
            });
        } else {
            works.rate_change = None;
        }
        Ok(())
    }

    /// FAT1d: receive daily bought tallow or coconut oil into city warehouse (`None`).
    pub fn receive_feedstock(
        &mut self,
        feedstock: crate::soap_market::Feedstock,
        micrograms: u128,
        day: u64,
    ) -> Result<()> {
        if micrograms == 0 {
            return Ok(());
        }
        let e = elements()?;
        let kg = micrograms as f64 / 1e9;
        let (item, fat_id) = match feedstock {
            crate::soap_market::Feedstock::Tallow => (TALLOW, "tallow"),
            crate::soap_market::Feedstock::CoconutOil => (COCONUT_OIL, "coconut_oil"),
        };
        let (lot, _) =
            soap::lots::fat(fat_id, kg, 0.0, &format!("market-day-{day}"), e).map_err(error)?;
        self.works_account.inputs.add_lot(&lot)?;
        self.store_add_at(item, lot, None)
    }

    pub fn mud_scum_disposal_silver(&self) -> Result<u64> {
        charge_value(self.works_item_kg(MUD_SCUM)? * bundled_costs()?.solid_waste_per_kg)
    }

    pub fn dispose_works_mud_scum(
        &mut self,
        region: &Region,
        economy: &mut crate::Economy,
        ledger_region: crate::LedgerRegion,
    ) -> Result<u64> {
        self.dispose_works_solid_item(
            MUD_SCUM,
            WorksRefusal::NoMudScum,
            region,
            economy,
            ledger_region,
        )
    }

    /// Read-only weighted properties of all soap currently held in `works_store[SOAP]`:
    /// `(kg, active_fraction, mean_soap_kg_per_mol, free_alkali_oh_mol_per_kg)`.
    pub fn soap_sale_properties(&self) -> Result<(f64, f64, f64, f64)> {
        let Some(lot) = self.works_store.get(SOAP) else {
            return Ok((0.0, 0.0, 0.0, 0.0));
        };
        let e = elements()?;
        let kg = lot_kg(lot)?;
        if kg <= 0.0 {
            return Ok((0.0, 0.0, 0.0, 0.0));
        }
        let amt = Amounts::of(lot, e).map_err(error)?;
        let pure_kg = amt.soap_kg(e).map_err(error)?;
        let total_mol: f64 = amt.soap.values().sum();
        let active_fraction = (pure_kg / kg).clamp(0.0, 1.0);
        let mean_mm = if total_mol > 0.0 {
            pure_kg / total_mol
        } else {
            crate::soap_market::REFERENCE_SOAP_KG_PER_MOL
        };
        let free_alkali = amt.phenolphthalein_base() / kg;
        Ok((kg, active_fraction, mean_mm, free_alkali))
    }

    /// Take all warehouse soap for sale (`works_account.sold` + removes `SOAP`).
    pub fn take_soap_for_sale(&mut self) -> Result<(Lot, f64, f64, f64)> {
        let (kg, active, mean_mm, free_alkali) = self.soap_sale_properties()?;
        if kg <= 0.0 {
            return Err(refusal(WorksRefusal::NoSoap));
        }
        let lot = self
            .works_store
            .remove(SOAP)
            .ok_or_else(|| refusal(WorksRefusal::NoSoap))?;
        self.works_places.remove(SOAP);
        self.works_account.sold.add_lot(&lot)?;
        Ok((lot, active, mean_mm, free_alkali))
    }
}
