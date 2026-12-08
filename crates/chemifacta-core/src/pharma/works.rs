//! FERM2-3: the chemistry of the pharmaceutical works (製薬所) and the solvent
//! works (溶剤所) (docs/core/FERM2-3.md). The operations are those of the bench
//! (`process`), run in a fixed order at set conditions; a day's feed is taken
//! from the warehouse (`Lot`) and the products and wastes go back as lots.
//! The merchants' chemicals are the sodium hydroxide, acids, aniline,
//! anhydride and bleaching powder of the bench's own stock [provisional].

use serde::{Deserialize, Serialize};

use super::{
    ACETANILIDE, ACETIC, ANILINE, ASPIRIN, CHLOROFORM, CRYSTALS_MATERIAL, ETHANOL, ETHER,
    LIQUOR_MATERIAL, NAOH, PHENOL, Parts, PharmaError, Role, Run, SALICYLIC, Stock, Tables, WATER,
    process,
    process::{Acid, Route, Solvent},
    stock,
    view::Product,
};
use crate::{
    metallurgy::lot::Lot,
    organic::OrganicLot,
    works_bridge::{self, Batch, COOLING_RISE_K, CP_KJ_PER_KG_K, Output, START_K, WATER_CP, Waste},
};

/// A day's feed per vat at most, kg of the main chemical's lot.
pub const VAT_FEED_KG: f64 = 200.0;

/// FIX7: the acetanilide vat is smaller, so that its recrystallising water
/// stays within one operation's charge.
const ACETANILIDE_VAT_FEED_KG: f64 = 50.0;

/// How a works runs its vats (docs/process/FIX7.md). A works keeps the way it
/// was built with, so that an older save goes on as before.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Practice {
    /// FERM2-3: nothing is returned from one vat to the next.
    Ferm2,
    /// FIX7: enough water to recrystallise, and the second crop and the spirit
    /// go back into the next vat, as the works of the time did.
    Fix7,
}

/// Share of the spirit in a spent liquor that its still gets back [derived:
/// Molinari 1913, pp. 99-100: of 300 kg charged to a chloroform generator,
/// about 22 kg react (31 kg of chloroform a charge, at the bench's yield) and
/// 260-265 kg come back]. Used for the alcohol of the aspirin's
/// recrystallisation too [provisional].
const SPIRIT_RETURN: f64 = 0.945;
/// Latent heats of the still's distillate, J/kg (the pot still of FERM1,
/// data/ferm1/works.toml).
const ETHANOL_LATENT_J_PER_KG: f64 = 846_000.0;
const WATER_LATENT_J_PER_KG: f64 = 2_257_000.0;
/// Where the still's liquor boils, K [simplification: no vapour-liquid curve].
const STILL_K: f64 = 355.0;

/// A chloroform generator's charge, kg for a kg of ethanol in it [source:
/// Molinari 1913, p. 99: 300 kg of alcohol, 1300 l of water, 400 kg of
/// bleaching powder]. The alcohol is in great excess and comes back.
const CHLOROFORM_POWDER_PER_ETHANOL: f64 = 400.0 / 300.0;
const CHLOROFORM_WATER_PER_ETHANOL: f64 = 1300.0 / 300.0;
/// Water that distils with the recovered spirit, kg a kg of ethanol [derived:
/// Molinari's 500-600 l of distillate holding 260-265 kg of alcohol].
const CHLOROFORM_DISTILLATE_WATER: f64 = 1.15;

/// Ice water that the cooled acetylation mass is washed with, kg a kg of
/// salicylic acid charged [provisional; Ullmann washes with ice water].
const ASPIRIN_WASH_WATER: f64 = 3.0;
/// Cold water that throws the second crop out of the mother liquor, kg a kg of
/// the alcohol [provisional; Barrowcliff & Carr throw aspirin out of alcohol
/// with cold water].
const ASPIRIN_THROW_OUT_WATER: f64 = 2.0;
/// Share of the free salicylic and acetic acid in the liquor on the crystals
/// that a wash with a little cold solvent takes back into the mother liquor
/// [provisional; Barrowcliff & Carr wash the crystals with a little solvent].
const ASPIRIN_CAKE_WASHED: f64 = 0.5;
/// Most vats run to find what the returned second crop settles to.
const RETURN_PASSES: usize = 120;

/// What a pharmaceutical works makes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PharmaMake {
    /// Salicylic acid from phenol by the Kolbe route (atmospheric CO2).
    SalicylicKolbe,
    /// Salicylic acid from phenol by Schmitt's pressure route.
    SalicylicSchmitt,
    /// Acetylsalicylic acid from salicylic acid and acetic anhydride.
    Aspirin,
    /// Acetanilide from acetic acid and aniline.
    Acetanilide,
}

impl PharmaMake {
    pub const ALL: [Self; 4] = [
        Self::SalicylicKolbe,
        Self::SalicylicSchmitt,
        Self::Aspirin,
        Self::Acetanilide,
    ];
    pub fn code(self) -> &'static str {
        match self {
            Self::SalicylicKolbe => "salicylic_kolbe",
            Self::SalicylicSchmitt => "salicylic_schmitt",
            Self::Aspirin => "aspirin",
            Self::Acetanilide => "acetanilide",
        }
    }
    pub fn product(self) -> Product {
        match self {
            Self::SalicylicKolbe | Self::SalicylicSchmitt => Product::SalicylicAcid,
            Self::Aspirin => Product::Aspirin,
            Self::Acetanilide => Product::Acetanilide,
        }
    }
}

/// What a solvent works makes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SolventMake {
    Ether,
    Chloroform,
}

impl SolventMake {
    pub const ALL: [Self; 2] = [Self::Ether, Self::Chloroform];
    pub fn code(self) -> &'static str {
        match self {
            Self::Ether => "ether",
            Self::Chloroform => "chloroform",
        }
    }
    pub fn product(self) -> Product {
        match self {
            Self::Ether => Product::Ether,
            Self::Chloroform => Product::Chloroform,
        }
    }
}

/// The merchants' chemicals of this module (codes of the day's record).
pub const SODIUM_HYDROXIDE: &str = "sodium_hydroxide";
pub const HYDROCHLORIC_ACID: &str = "hydrochloric_acid";
pub const SULFURIC_ACID: &str = "sulfuric_acid";
pub const ANILINE_CODE: &str = "aniline";
pub const ACETIC_ANHYDRIDE: &str = "acetic_anhydride";
pub const ETHANOL_90: &str = "ethanol_90";
pub const BLEACHING_POWDER: &str = "bleaching_powder";

/// A lot of the warehouse as the bench's lot.
pub fn from_works(lot: &Lot, material: &str, t: &Tables) -> Result<OrganicLot, PharmaError> {
    let (comps, unid) = works_bridge::take_apart(lot, &t.elements).map_err(PharmaError::Data)?;
    let mut p = Parts::default();
    for (record, _, mol) in comps {
        p.add(&record, mol);
    }
    for u in unid {
        p.push_unid(u);
    }
    p.into_lot(material, &lot.origin, t)
}

/// A lot of the bench as a lot of the warehouse.
pub fn to_works(
    lot: &OrganicLot,
    material: &str,
    origin: &str,
    t: &Tables,
) -> Result<Lot, PharmaError> {
    works_bridge::to_lot(lot, material, origin, &t.ledger, &t.elements).map_err(PharmaError::Data)
}

/// Kilograms of one chemical of a bench lot.
pub fn chemical_kg(lot: &OrganicLot, record: &str, t: &Tables) -> Result<f64, PharmaError> {
    Ok(Parts::of(lot).mol(record) * t.molar(record)?)
}

/// The chemical a make takes from the warehouse (its main feed).
pub fn feed_record(make: PharmaMake) -> &'static str {
    match make {
        PharmaMake::SalicylicKolbe | PharmaMake::SalicylicSchmitt => PHENOL,
        PharmaMake::Aspirin => SALICYLIC,
        PharmaMake::Acetanilide => ACETIC,
    }
}

/// The chain of a day: collects the wastes, the heat and the merchants.
struct Chain<'a> {
    t: &'a Tables,
    wastes: Vec<Output>,
    merchants: Vec<(&'static str, f64)>,
    kept_water_kg: f64,
    cooling_water_kg: f64,
    heat_j: f64,
    origin: String,
}

impl<'a> Chain<'a> {
    fn new(t: &'a Tables, origin: &str) -> Self {
        Self {
            t,
            wastes: Vec::new(),
            merchants: Vec::new(),
            kept_water_kg: 0.0,
            cooling_water_kg: 0.0,
            heat_j: 0.0,
            origin: origin.to_owned(),
        }
    }

    fn buy(&mut self, code: &'static str, kg: f64) {
        if kg > 0.0 {
            self.merchants.push((code, kg));
        }
    }

    /// Heat of bringing `kg` to `temperature_k`.
    fn heat(&mut self, kg: f64, temperature_k: f64) {
        if temperature_k > START_K {
            self.heat_j += kg * CP_KJ_PER_KG_K * (temperature_k - START_K) * 1000.0;
        }
    }

    /// Take a run: its main lot goes on, everything else is a waste of the
    /// op's name; the reaction heat is taken or cooled away.
    fn take(&mut self, op: &str, run: Run) -> Result<OrganicLot, PharmaError> {
        if run.heat_kj < 0.0 {
            self.heat_j += -run.heat_kj * 1000.0;
        } else {
            self.cooling_water_kg += run.heat_kj / (WATER_CP * COOLING_RISE_K);
        }
        let mut main = None;
        for (role, lot) in run.outputs {
            let to = match role {
                Role::Main => {
                    main = Some(lot);
                    continue;
                }
                Role::Residue => Waste::Land,
                Role::Vapour => Waste::Air,
                _ => Waste::River,
            };
            let w = to_works(&lot, &lot.material, &self.origin, self.t)?;
            if !w.components.is_empty() {
                self.wastes.push(Output {
                    port: format!("{op}-{role:?}").to_lowercase(),
                    to,
                    lot: w,
                });
            }
        }
        main.ok_or(PharmaError::Refused("empty_lot"))
    }

    fn water(&mut self, kg: f64) {
        self.kept_water_kg += kg;
    }

    /// `take`, but the output of `role` is not wasted: it is handed back for
    /// the vat to treat.
    fn take_keeping(
        &mut self,
        op: &str,
        mut run: Run,
        role: Role,
    ) -> Result<(OrganicLot, OrganicLot), PharmaError> {
        let at = run
            .outputs
            .iter()
            .position(|(r, _)| *r == role)
            .ok_or(PharmaError::Refused("empty_lot"))?;
        let (_, kept) = run.outputs.remove(at);
        Ok((self.take(op, run)?, kept))
    }

    /// A port's `material` is the same in every practice: the region adds up
    /// what its works release by port.
    fn waste(
        &mut self,
        port: &str,
        to: Waste,
        material: &str,
        parts: Parts,
    ) -> Result<(), PharmaError> {
        let lot = parts.into_lot(material, &self.origin, self.t)?;
        let lot = to_works(&lot, &lot.material, &self.origin, self.t)?;
        if !lot.components.is_empty() {
            self.wastes.push(Output {
                port: port.to_owned(),
                to,
                lot,
            });
        }
        Ok(())
    }

    /// The heat of distilling a spirit off a liquor of `liquor_kg`.
    fn still(&mut self, liquor_kg: f64, ethanol_kg: f64, water_kg: f64) {
        self.heat(liquor_kg, STILL_K);
        self.heat_j += ethanol_kg * ETHANOL_LATENT_J_PER_KG + water_kg * WATER_LATENT_J_PER_KG;
    }

    fn finish(self, product: &OrganicLot) -> Result<Batch, PharmaError> {
        let product = to_works(product, &product.material, &self.origin, self.t)?;
        Ok(Batch {
            product,
            wastes: self.wastes,
            merchants: self.merchants,
            kept_water_kg: self.kept_water_kg,
            cooling_water_kg: self.cooling_water_kg,
            heat_j: self.heat_j,
        })
    }
}

fn purify_and_dry(
    chain: &mut Chain,
    crude: &OrganicLot,
    solvent_kg: f64,
    hot_k: f64,
    t: &Tables,
) -> Result<OrganicLot, PharmaError> {
    chain.heat(solvent_kg, hot_k);
    chain.water(solvent_kg);
    let run = process::recrystallise(crude, Solvent::Water, solvent_kg, hot_k, 278.15, 0.5, t)?;
    let wet = chain.take("recrystallise", run)?;
    let dried = process::dry(&wet, 333.15, 12.0, t)?;
    let mass = t.mass_kg(&wet)?;
    chain.heat(mass, 333.15);
    chain.take("dry", dried)
}

/// One vat of a pharmaceutical make; `feed` holds at most `VAT_FEED_KG`.
/// What the next aspirin vat gets back from this one's mother liquor.
const SECOND_CROP: [&str; 2] = [ASPIRIN, SALICYLIC];

/// One FIX7 aspirin vat of `feed` with `back`, the second crop of the vat
/// before. Returns the product and this vat's second crop.
fn aspirin_pass(
    chain: &mut Chain,
    feed: &OrganicLot,
    back: &Parts,
    t: &Tables,
) -> Result<(OrganicLot, Parts), PharmaError> {
    let mut charge = Parts::of(feed);
    charge.merge(back.clone());
    let s_kg = charge.mol(SALICYLIC) * t.molar(SALICYLIC)?;
    let charge = charge.into_lot(&feed.material, &feed.origin, t)?;
    // Ullmann's charge: 120 kg of anhydride to 138 kg of the acid.
    let ullmann = &t.sourced.aspirin.charge;
    let anh_kg = s_kg * ullmann[1] / ullmann[0];
    let cat = 0.003 * s_kg;
    chain.buy(ACETIC_ANHYDRIDE, anh_kg);
    chain.buy(SULFURIC_ACID, cat);
    let anh = stock(Stock::AceticAnhydride, anh_kg, t)?;
    chain.heat(t.mass_kg(&charge)? + anh_kg, 323.15);
    let run = process::acetylate_salicylic(&charge, &anh, cat, false, 323.15, 8.0, t)?;
    let mix = chain.take("acetylate", run)?;
    let wash_kg = ASPIRIN_WASH_WATER * s_kg;
    chain.water(wash_kg);
    let run = process::drown(&mix, wash_kg, 278.15, t)?;
    let crude = chain.take("drown", run)?;
    let alcohol_kg = 3.0 * t.mass_kg(&crude)?;
    chain.heat(alcohol_kg, 323.15);
    let run = process::recrystallise(
        &crude,
        Solvent::Ethanol90,
        alcohol_kg,
        323.15,
        273.15,
        1.0,
        t,
    )?;
    let (wet, mother) = chain.take_keeping("recrystallise", run, Role::Liquor)?;
    let mut cake = Parts::of(&wet);
    let mut liquor = Parts::of(&mother);
    for record in [SALICYLIC, ACETIC] {
        let mol = cake.take(record, ASPIRIN_CAKE_WASHED * cake.mol(record));
        liquor.add(record, mol);
    }
    let wet = cake.into_lot(&wet.material, &wet.origin, t)?;
    let mother = liquor.into_lot(&mother.material, &mother.origin, t)?;
    // Cold water throws the second crop out of the mother liquor.
    let throw_kg = ASPIRIN_THROW_OUT_WATER * alcohol_kg;
    chain.water(throw_kg);
    let (crop, thinned) = {
        let mut run = process::drown(&mother, throw_kg, 278.15, t)?;
        let thinned = run
            .outputs
            .iter()
            .position(|(r, _)| *r == Role::Liquor)
            .map(|i| run.outputs.remove(i).1);
        (run.outputs.pop().map(|(_, l)| l), thinned)
    };
    let mut liquor = thinned.map(|l| Parts::of(&l)).unwrap_or_default();
    let mut crop = crop.map(|l| Parts::of(&l)).unwrap_or_default();
    let mut next = Parts::default();
    for record in SECOND_CROP {
        let mol = crop.take(record, f64::MAX);
        next.add(record, mol);
    }
    // The liquor that wetted the crop goes to the still with the rest.
    liquor.merge(crop);
    // The still gets the alcohol back for the next recrystallisation.
    let liquor_kg = liquor.mass_kg(t)?;
    let ethanol = t.molar(ETHANOL)?;
    let mut back_kg = (SPIRIT_RETURN * liquor.mol(ETHANOL) * ethanol).min(0.9 * alcohol_kg);
    back_kg = liquor.take(ETHANOL, back_kg / ethanol) * ethanol;
    let spirit_water_kg = back_kg / 0.9 * 0.1;
    liquor.take(WATER, spirit_water_kg / t.molar(WATER)?);
    chain.still(liquor_kg, back_kg, spirit_water_kg);
    chain.buy(ETHANOL_90, alcohol_kg - back_kg / 0.9);
    // The still's bottoms leave by the mother liquor's drain.
    chain.waste(
        "recrystallise-liquor",
        Waste::River,
        LIQUOR_MATERIAL,
        liquor,
    )?;
    // Dried cool and long: warm and damp it hydrolyses back to salicylic acid.
    let dried = process::dry(&wet, 303.15, 16.0, t)?;
    chain.heat(t.mass_kg(&wet)?, 303.15);
    Ok((chain.take("dry", dried)?, next))
}

/// The FIX7 aspirin vat at its steady state: the second crop it gets is the
/// one it gives, so neither is counted.
fn aspirin_vat<'a>(
    chain: &mut Chain<'a>,
    feed: &OrganicLot,
    t: &'a Tables,
) -> Result<OrganicLot, PharmaError> {
    let close = 1e-13 * Parts::of(feed).mol(SALICYLIC);
    let mut back = Parts::default();
    for _ in 0..RETURN_PASSES {
        let mut pass = Chain::new(t, &chain.origin);
        let (product, next) = aspirin_pass(&mut pass, feed, &back, t)?;
        if SECOND_CROP
            .iter()
            .all(|r| (next.mol(r) - back.mol(r)).abs() <= close)
        {
            *chain = pass;
            return Ok(product);
        }
        back = next;
    }
    Err(PharmaError::Data(
        "the aspirin vat's second crop does not settle".into(),
    ))
}

fn pharma_vat(
    make: PharmaMake,
    feed: &OrganicLot,
    origin: &str,
    practice: Practice,
    t: &Tables,
) -> Result<(Batch, f64), PharmaError> {
    let mut chain = Chain::new(t, origin);
    let product = match make {
        PharmaMake::SalicylicKolbe | PharmaMake::SalicylicSchmitt => {
            let n = Parts::of(feed).mol(PHENOL);
            let naoh = n * t.molar(NAOH)?;
            let acid = n * 0.036_46;
            let water = n * 0.6;
            chain.buy(SODIUM_HYDROXIDE, naoh);
            chain.buy(HYDROCHLORIC_ACID, acid);
            let (route, k, pa, h) = if make == PharmaMake::SalicylicSchmitt {
                (Route::Schmitt, 403.15, 500_000.0, 6.0)
            } else {
                (Route::Kolbe, 453.15, 101_325.0, 8.0)
            };
            chain.heat(t.mass_kg(feed)? + naoh, k);
            let run = process::carboxylate(feed, naoh, route, k, pa, h, t)?;
            let cake = chain.take("carboxylate", run)?;
            chain.water(water);
            let run = process::acidify(&cake, Acid::Hydrochloric, acid, water, 288.15, t)?;
            let crude = chain.take("acidify", run)?;
            // 250 kg of water for the crude of 9.41 kg of phenol (the bench's).
            purify_and_dry(&mut chain, &crude, n * 2.5, 368.15, t)?
        }
        PharmaMake::Aspirin if practice == Practice::Fix7 => aspirin_vat(&mut chain, feed, t)?,
        PharmaMake::Aspirin => {
            let s_kg = Parts::of(feed).mol(SALICYLIC) * t.molar(SALICYLIC)?;
            let anh_kg = s_kg * 120.0 / 138.12 * 1.5;
            let cat = 0.003 * s_kg;
            chain.buy(ACETIC_ANHYDRIDE, anh_kg);
            chain.buy(SULFURIC_ACID, cat);
            let anh = stock(Stock::AceticAnhydride, anh_kg, t)?;
            chain.heat(s_kg + anh_kg, 323.15);
            let run = process::acetylate_salicylic(feed, &anh, cat, false, 323.15, 8.0, t)?;
            let mix = chain.take("acetylate", run)?;
            let drown_kg = 25.0 * s_kg;
            chain.water(drown_kg);
            let run = process::drown(&mix, drown_kg, 278.15, t)?;
            let crude = chain.take("drown", run)?;
            // Out of alcohol, which leaves the free salicylic acid in the liquor.
            let crude_kg = t.mass_kg(&crude)?;
            let alcohol_kg = 3.0 * crude_kg;
            chain.buy(ETHANOL_90, alcohol_kg);
            chain.heat(alcohol_kg, 323.15);
            let run = process::recrystallise(
                &crude,
                Solvent::Ethanol90,
                alcohol_kg,
                323.15,
                273.15,
                1.0,
                t,
            )?;
            let wet = chain.take("recrystallise", run)?;
            // Dried cool and long: warm and damp it hydrolyses back to salicylic acid.
            let dried = process::dry(&wet, 303.15, 16.0, t)?;
            chain.heat(t.mass_kg(&wet)?, 303.15);
            chain.take("dry", dried)?
        }
        PharmaMake::Acetanilide => {
            let acetic = Parts::of(feed).mol(ACETIC);
            let aniline_kg = acetic / 1.1 * t.molar(ANILINE)?;
            chain.buy(ANILINE_CODE, aniline_kg);
            let aniline = stock(Stock::Aniline, aniline_kg, t)?;
            chain.heat(aniline_kg + t.mass_kg(feed)?, 433.15);
            let run = process::acetylate_aniline(&aniline, feed, 433.15, 12.0, true, t)?;
            let crude = chain.take("acetylate", run)?;
            let (water_kg, hot_k) = match practice {
                Practice::Ferm2 => (3.22 * aniline_kg, 368.15),
                // The pharmacopoeia's boiling water for the acetanilide in
                // the crude (20 ml a gram).
                Practice::Fix7 => (
                    t.sourced.acetanilide.spec[4]
                        * Parts::of(&crude).mol(ACETANILIDE)
                        * t.molar(ACETANILIDE)?,
                    373.15,
                ),
            };
            purify_and_dry(&mut chain, &crude, water_kg, hot_k, t)?
        }
    };
    let mass_in = t.mass_kg(feed)?;
    let batch = chain.finish(&product)?;
    Ok((batch, mass_in))
}

/// The FIX7 chloroform vat (Molinari's generator): the alcohol is in great
/// excess, so the bleaching powder is used up; what has not reacted is
/// distilled off for the next charge, and so are the rectification's other
/// cuts. Returns the batch of the fresh spirit it takes, which is less than
/// what it is charged with; the second value is that share.
fn chloroform_vat(
    chain: &mut Chain,
    charge: &OrganicLot,
    t: &Tables,
) -> Result<(OrganicLot, f64), PharmaError> {
    let ethanol = t.molar(ETHANOL)?;
    let fed = Parts::of(charge);
    let e_kg = fed.mol(ETHANOL) * ethanol;
    require_positive(e_kg)?;
    let powder_kg = CHLOROFORM_POWDER_PER_ETHANOL * e_kg;
    let water_kg = CHLOROFORM_WATER_PER_ETHANOL * e_kg;
    chain.buy(BLEACHING_POWDER, powder_kg);
    chain.water(water_kg);
    let powder = stock(Stock::BleachingPowder, powder_kg, t)?;
    let charge_kg = t.mass_kg(charge)? + powder_kg + water_kg;
    chain.heat(charge_kg, 313.15);
    let run = process::chloroform_run(charge, &powder, water_kg, 313.15, 8.0, t)?;
    let (crude, residue) = chain.take_keeping("chloroform", run, Role::Residue)?;
    // The unreacted alcohol leaves the crude and comes back from the still.
    let mut crude_parts = Parts::of(&crude);
    let unreacted = crude_parts.take(ETHANOL, f64::MAX);
    let back = SPIRIT_RETURN * unreacted;
    let share = back / fed.mol(ETHANOL);
    let mut lost = Parts::default();
    lost.add(ETHANOL, unreacted - back);
    chain.waste("wash-liquor", Waste::River, LIQUOR_MATERIAL, lost)?;
    // The returned spirit is of the charge's make: its water and what else it
    // holds leave the generator's residue with it.
    let material = residue.material.clone();
    let mut residue = Parts::of(&residue);
    for record in fed.records() {
        if record != ETHANOL {
            residue.take(&record, share * fed.mol(&record));
        }
    }
    chain.waste("chloroform-residue", Waste::Land, &material, residue)?;
    let back_kg = back * ethanol;
    chain.still(charge_kg, back_kg, CHLOROFORM_DISTILLATE_WATER * back_kg);

    let crude = crude_parts.into_lot(&crude.material, &crude.origin, t)?;
    chain.heat(t.mass_kg(&crude)?, 337.0);
    let mut run = process::rectify(&crude, 330.0, 337.0, t)?;
    // The chloroform of the forerun and of the pot is distilled again with the
    // next charge.
    let mut again = 0.0;
    for (role, lot) in &mut run.outputs {
        if matches!(role, Role::Forerun | Role::Residue) {
            let mut parts = Parts::of(lot);
            again += parts.take(CHLOROFORM, f64::MAX);
            *lot = parts.into_lot(&lot.material, &lot.origin, t)?;
        }
    }
    let rectified = chain.take("rectify", run)?;
    let mut pure = Parts::of(&rectified);
    pure.add(CHLOROFORM, again);
    Ok((
        pure.into_lot(&rectified.material, &rectified.origin, t)?,
        share,
    ))
}

fn require_positive(kg: f64) -> Result<(), PharmaError> {
    if kg > 0.0 {
        Ok(())
    } else {
        Err(PharmaError::Refused("no_ethanol"))
    }
}

/// Stabilised with alcohol (0.6-1.0 %), as the pharmacopoeia describes.
fn stabilise(chain: &mut Chain, pure: &OrganicLot, t: &Tables) -> Result<OrganicLot, PharmaError> {
    let have = chemical_kg(pure, ETHANOL, t)?;
    let blend_kg = ((0.0063 * t.mass_kg(pure)? - have) / (0.9 - 0.0063)).max(0.0);
    chain.buy(ETHANOL_90, blend_kg);
    blend(pure, blend_kg, t)
}

/// One vat of a solvent make.
fn solvent_vat(
    make: SolventMake,
    feed: &OrganicLot,
    origin: &str,
    practice: Practice,
    t: &Tables,
) -> Result<Batch, PharmaError> {
    let mut chain = Chain::new(t, origin);
    if make == SolventMake::Chloroform && practice == Practice::Fix7 {
        let (pure, returned) = chloroform_vat(&mut chain, feed, t)?;
        let product = stabilise(&mut chain, &pure, t)?;
        // So many charges take the fresh spirit of one.
        return Ok(chain.finish(&product)?.scaled(1.0 / (1.0 - returned)));
    }
    // The bench's strengths: 90 % ethanol by mass (ether: 20 kg of acid for 100 kg
    // of it; chloroform: 100 kg of powder and 300 kg of water for 5 kg).
    let e_kg = Parts::of(feed).mol(ETHANOL) * t.molar(ETHANOL)?;
    let alcohol_kg = e_kg / 0.9;
    let product = match make {
        SolventMake::Ether => {
            let acid = 0.2 * alcohol_kg;
            chain.buy(SULFURIC_ACID, acid);
            chain.heat(t.mass_kg(feed)? + acid, 413.15);
            let run = process::etherify(feed, acid, 413.15, 5.0, t)?;
            let crude = chain.take("etherify", run)?;
            chain.heat(t.mass_kg(&crude)?, 318.0);
            let run = process::rectify(&crude, 300.0, 318.0, t)?;
            let pure = chain.take("rectify", run)?;
            // The pharmacopoeial ether holds 95.5-97.5 % ether: made up with alcohol.
            let ether_kg = chemical_kg(&pure, ETHER, t)?;
            let blend_kg = (ether_kg / 0.958 - t.mass_kg(&pure)?).max(0.0);
            chain.buy(ETHANOL_90, blend_kg);
            blend(&pure, blend_kg, t)?
        }
        SolventMake::Chloroform => {
            let powder_kg = 20.0 * alcohol_kg;
            let water_kg = 60.0 * alcohol_kg;
            chain.buy(BLEACHING_POWDER, powder_kg);
            chain.water(water_kg);
            let powder = stock(Stock::BleachingPowder, powder_kg, t)?;
            chain.heat(t.mass_kg(feed)? + powder_kg + water_kg, 313.15);
            let run = process::chloroform_run(feed, &powder, water_kg, 313.15, 8.0, t)?;
            let crude = chain.take("chloroform", run)?;
            chain.heat(t.mass_kg(&crude)?, 337.0);
            let run = process::rectify(&crude, 330.0, 337.0, t)?;
            let rectified = chain.take("rectify", run)?;
            // The crude from alcohol carries too much alcohol over: it is washed out
            // (a wash of the pharmacopoeia's; not in the bench) [simplification: 90 %].
            let pure = wash_alcohol(&mut chain, &rectified, 0.9, t)?;
            stabilise(&mut chain, &pure, t)?
        }
    };
    chain.finish(&product)
}

/// `lot` with `kg` of the merchants' 90 % ethanol stirred in.
fn blend(lot: &OrganicLot, kg: f64, t: &Tables) -> Result<OrganicLot, PharmaError> {
    if kg <= 0.0 {
        return Ok(lot.clone());
    }
    let add = stock(Stock::Ethanol90, kg, t)?;
    let mut p = Parts::of(lot);
    for c in &add.components {
        p.add(&c.record, c.mol);
    }
    p.into_lot(&lot.material, &lot.origin, t)
}

/// Wash `share` of the alcohol out of a lot: it goes to the river with the wash.
fn wash_alcohol(
    chain: &mut Chain,
    lot: &OrganicLot,
    share: f64,
    t: &Tables,
) -> Result<OrganicLot, PharmaError> {
    let mut p = Parts::of(lot);
    let mol = p.take(ETHANOL, share * p.mol(ETHANOL));
    if mol > 0.0 {
        let mut w = Parts::default();
        w.add(ETHANOL, mol);
        let out = w.into_lot(LIQUOR_MATERIAL, &chain.origin, t)?;
        chain.wastes.push(Output {
            port: "wash-liquor".to_owned(),
            to: Waste::River,
            lot: to_works(&out, &out.material, &chain.origin, t)?,
        });
    }
    p.into_lot(&lot.material, &lot.origin, t)
}

fn vats_of(kg: f64, vat_kg: f64) -> f64 {
    (kg / vat_kg).ceil().max(1.0)
}

/// A day of a pharmaceutical works on `feed` (a lot of the warehouse): as many
/// equal vats as the feed fills, the whole scaled from one.
pub fn run_pharma(make: PharmaMake, feed: &Lot, t: &Tables) -> Result<Batch, PharmaError> {
    run_pharma_as(make, feed, Practice::Fix7, t)
}

/// `run_pharma` of a works that runs its vats as `practice`.
pub fn run_pharma_as(
    make: PharmaMake,
    feed: &Lot,
    practice: Practice,
    t: &Tables,
) -> Result<Batch, PharmaError> {
    let mass = feed
        .mass_kg(&t.elements)
        .map_err(|e| PharmaError::Data(e.to_string()))?;
    let vat_kg = if make == PharmaMake::Acetanilide && practice == Practice::Fix7 {
        ACETANILIDE_VAT_FEED_KG
    } else {
        VAT_FEED_KG
    };
    let n = vats_of(mass, vat_kg);
    let material = if make == PharmaMake::Aspirin {
        CRYSTALS_MATERIAL
    } else {
        LIQUOR_MATERIAL
    };
    let one = from_works(&feed.scaled(1.0 / n), material, t)?;
    let (b, _) = pharma_vat(make, &one, &feed.origin, practice, t)?;
    Ok(b.scaled(n))
}

/// A day of a solvent works on `feed`.
pub fn run_solvent(make: SolventMake, feed: &Lot, t: &Tables) -> Result<Batch, PharmaError> {
    run_solvent_as(make, feed, Practice::Fix7, t)
}

/// `run_solvent` of a works that runs its vats as `practice`.
pub fn run_solvent_as(
    make: SolventMake,
    feed: &Lot,
    practice: Practice,
    t: &Tables,
) -> Result<Batch, PharmaError> {
    let mass = feed
        .mass_kg(&t.elements)
        .map_err(|e| PharmaError::Data(e.to_string()))?;
    let n = vats_of(mass, VAT_FEED_KG);
    let one = from_works(&feed.scaled(1.0 / n), LIQUOR_MATERIAL, t)?;
    Ok(solvent_vat(make, &one, &feed.origin, practice, t)?.scaled(n))
}

/// Whether a lot of the warehouse meets the pharmacopoeia of `product` (the
/// buyer's test, by its true composition).
pub fn meets_spec(product: Product, lot: &Lot, t: &Tables) -> Result<bool, PharmaError> {
    Ok(spec_failures(product, lot, t)?.is_empty())
}

/// The items of the pharmacopoeia a lot of the warehouse fails (empty: it meets it).
pub fn spec_failures(
    product: Product,
    lot: &Lot,
    t: &Tables,
) -> Result<Vec<super::view::SpecItem>, PharmaError> {
    let bench = from_works(lot, CRYSTALS_MATERIAL, t)?;
    Ok(super::view::spec_check(product, &bench, t)?.failed)
}
