//! FERM2-3: the chemistry of the sugar refinery (精糖所) (docs/core/FERM2-3.md).
//! A day takes the warehouse's sugar syrup (the pre-treatment works' press of the
//! sugar root), limes it, saturates it, passes it through bone-black, boils and
//! crystallises it, spins and dries it. The bone-black is the refinery's
//! standing stock: what the warehouse holds is used first and the revivified
//! black goes back; the merchants' fresh black makes up the rest.

use super::{
    CAOH2, CHAR_MATERIAL, CO2, FoodError, LIQUOR_MATERIAL, Parts, Role, Run, SUCROSE, Stock,
    Tables, bed,
    sugar::{self, Gas},
    view::Product,
};
use crate::{
    metallurgy::lot::Lot,
    organic::OrganicLot,
    works_bridge::{self, Batch, COOLING_RISE_K, CP_KJ_PER_KG_K, Output, START_K, WATER_CP, Waste},
};

/// A day's feed per vat at most, kg.
pub const VAT_FEED_KG: f64 = 2000.0;

pub const LIME: &str = "lime";
pub const CARBON_DIOXIDE: &str = "carbon_dioxide";
pub const FRESH_BONE_CHAR: &str = "bone_char";

/// Bone-black per kg of sucrose [the bench's refinery ratio, provisional].
const CHAR_PER_SUCROSE: f64 = 0.8;
const LIME_PER_SUCROSE: f64 = 0.01;
const SWEETEN_WATER_PER_CHAR: f64 = 0.75;
const AIR_PER_CHAR: f64 = 0.4;
const WASH_PER_SUCROSE: f64 = 0.04;

/// A lot of the warehouse as the bench's lot.
pub fn from_works(lot: &Lot, material: &str, t: &Tables) -> Result<OrganicLot, FoodError> {
    let (comps, unid) = works_bridge::take_apart(lot, &t.elements).map_err(FoodError::Data)?;
    let mut p = Parts::default();
    for (record, phase, mol) in comps {
        p.add_in(&record, phase, mol);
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
) -> Result<Lot, FoodError> {
    works_bridge::to_lot(lot, material, origin, &t.ledger, &t.elements).map_err(FoodError::Data)
}

/// Kilograms of sucrose in a lot of the warehouse.
pub fn sucrose_kg(lot: &Lot, t: &Tables) -> Result<f64, FoodError> {
    let bench = from_works(lot, LIQUOR_MATERIAL, t)?;
    Ok(Parts::of(&bench).mol(SUCROSE) * t.molar(SUCROSE)?)
}

/// What a day of the refinery made.
#[derive(Debug, Clone)]
pub struct RefineryBatch {
    /// The sugar, the wastes and the day's draws.
    pub batch: Batch,
    /// The revivified bone-black, back to the warehouse.
    pub char_back: Lot,
    /// Black taken from the warehouse's stock, kg.
    pub char_taken_kg: f64,
    /// The sucrose of the feed and of the sugar, kg.
    pub sucrose_in_kg: f64,
    pub sucrose_out_kg: f64,
}

struct Chain<'a> {
    t: &'a Tables,
    wastes: Vec<Output>,
    merchants: Vec<(&'static str, f64)>,
    kept_water_kg: f64,
    cooling_water_kg: f64,
    heat_j: f64,
    origin: String,
}

impl Chain<'_> {
    fn heat(&mut self, kg: f64, temperature_k: f64) {
        if temperature_k > START_K {
            self.heat_j += kg * CP_KJ_PER_KG_K * (temperature_k - START_K) * 1000.0;
        }
    }

    fn take(&mut self, op: &str, run: Run) -> Result<OrganicLot, FoodError> {
        Ok(self.take_keep(op, run, None)?.0)
    }

    /// As `take`, but the lot of role `keep` is returned instead of wasted.
    fn take_keep(
        &mut self,
        op: &str,
        run: Run,
        keep: Option<Role>,
    ) -> Result<(OrganicLot, Option<OrganicLot>), FoodError> {
        if run.heat_kj < 0.0 {
            self.heat_j += -run.heat_kj * 1000.0;
        } else {
            self.cooling_water_kg += run.heat_kj / (WATER_CP * COOLING_RISE_K);
        }
        let mut main = None;
        let mut kept = None;
        for (role, lot) in run.outputs {
            if Some(role) == keep {
                kept = Some(lot);
                continue;
            }
            let to = match role {
                Role::Main => {
                    main = Some(lot);
                    continue;
                }
                Role::Residue => Waste::Land,
                Role::Vapour => Waste::Air,
                Role::Liquor => Waste::River,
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
        Ok((main.ok_or(FoodError::Refused("empty_lot"))?, kept))
    }
}

fn mol_of(lot: &OrganicLot, record: &str) -> f64 {
    Parts::of(lot).mol(record)
}

/// A day of the refinery on `syrup` (a lot of the warehouse) and the stock's
/// `char_stock`.
pub fn run_refinery(
    syrup: &Lot,
    char_stock: Option<&Lot>,
    t: &Tables,
) -> Result<RefineryBatch, FoodError> {
    let mass = syrup
        .mass_kg(&t.elements)
        .map_err(|e| FoodError::Data(e.to_string()))?;
    let n = (mass / VAT_FEED_KG).ceil().max(1.0);
    let feed = from_works(&syrup.scaled(1.0 / n), LIQUOR_MATERIAL, t)?;
    let s_kg = mol_of(&feed, SUCROSE) * t.molar(SUCROSE)?;
    let sucrose_in = s_kg * n;
    let char_need = CHAR_PER_SUCROSE * s_kg;
    // The black on hand (per vat) and the fresh black for the rest.
    let (mut black, taken_kg) = match char_stock {
        Some(lot) => {
            let have_kg = lot
                .mass_kg(&t.elements)
                .map_err(|e| FoodError::Data(e.to_string()))?;
            let take = (char_need * n).min(have_kg);
            let share = if have_kg > 0.0 { take / have_kg } else { 0.0 };
            let (taken, _) = lot
                .split(share)
                .map_err(|e| FoodError::Data(e.to_string()))?;
            (
                Some(from_works(&taken.scaled(1.0 / n), CHAR_MATERIAL, t)?),
                take,
            )
        }
        None => (None, 0.0),
    };
    let on_hand_kg = black.as_ref().map_or(0.0, |b| t.mass_kg(b).unwrap_or(0.0));
    let fresh_kg = (char_need - on_hand_kg).max(0.0);
    if fresh_kg > 1e-9 {
        let fresh = super::stock(Stock::BoneChar, fresh_kg, t)?;
        black = Some(match black {
            Some(b) => {
                let mut p = Parts::of(&b);
                p.merge(Parts::of(&fresh));
                p.into_lot(CHAR_MATERIAL, &syrup.origin, t)?
            }
            None => fresh,
        });
    }
    let black = black.ok_or(FoodError::Refused("empty_lot"))?;
    let mut chain = Chain {
        t,
        wastes: Vec::new(),
        merchants: Vec::new(),
        kept_water_kg: 0.0,
        cooling_water_kg: 0.0,
        heat_j: 0.0,
        origin: syrup.origin.clone(),
    };
    if fresh_kg > 0.0 {
        chain.merchants.push((FRESH_BONE_CHAR, fresh_kg));
    }
    // 1. Defecation with lime.
    let lime_kg = LIME_PER_SUCROSE * s_kg;
    chain.merchants.push((LIME, lime_kg));
    let lime = super::stock(Stock::Lime, lime_kg, t)?;
    chain.heat(t.mass_kg(&feed)? + lime_kg, 358.15);
    let run = sugar::defecate(&feed, &lime, 358.15, 0.3, t)?;
    let limed = chain.take("defecate", run)?;
    // 2. Carbonation to the end point.
    let free = mol_of(&limed, CAOH2) * t.molar(CO2)?;
    let gas_kg = free / 0.92 * 0.94;
    chain.merchants.push((CARBON_DIOXIDE, gas_kg));
    let run = sugar::carbonate(&limed, Gas::CarbonDioxide, gas_kg, 358.15, 0.3, t)?;
    let clear = chain.take("carbonate", run)?;
    // 3. Bone-black.
    let run = bed::char_filter(&clear, &black, 353.15, 353.15, 6.0, t)?;
    let (fine, spent) = chain.take_keep("filter", run, Some(Role::Residue))?;
    let spent = spent.ok_or(FoodError::Refused("empty_lot"))?;
    // 4. Boil and crystallise.
    let run = sugar::evaporate(&fine, 0.72, 343.15, 1.0, t)?;
    let syrup_out = chain.take("evaporate", run)?;
    let wash = WASH_PER_SUCROSE * s_kg;
    chain.kept_water_kg += wash;
    let run = sugar::crystallise(&syrup_out, 0.10, 343.15, 313.15, 6.0, wash, t)?;
    let wet = chain.take("crystallise", run)?;
    let run = sugar::dry(&wet, 333.15, 2.0, t)?;
    chain.heat(t.mass_kg(&wet)?, 333.15);
    let dried = chain.take("dry", run)?;
    // 5. The spent black: washed, revivified, back to the stock.
    chain.kept_water_kg += SWEETEN_WATER_PER_CHAR * char_need;
    let run = bed::sweeten_off(&spent, SWEETEN_WATER_PER_CHAR * char_need, 363.15, t)?;
    let washed = chain.take("sweeten-off", run)?;
    let run = bed::revivify(&washed, 800.0, 3.0, AIR_PER_CHAR * char_need, t)?;
    chain.heat(t.mass_kg(&washed)?, 800.0);
    let revived = chain.take("revivify", run)?;
    let sucrose_out = mol_of(&dried, SUCROSE) * t.molar(SUCROSE)? * n;
    let batch = Batch {
        product: to_works(&dried, &dried.material, &chain.origin, t)?,
        wastes: std::mem::take(&mut chain.wastes),
        merchants: std::mem::take(&mut chain.merchants),
        kept_water_kg: chain.kept_water_kg,
        cooling_water_kg: chain.cooling_water_kg,
        heat_j: chain.heat_j,
    };
    let char_back = to_works(&revived, &revived.material, &chain.origin, t)?;
    Ok(RefineryBatch {
        batch: batch.scaled(n),
        char_back: char_back.scaled(n),
        char_taken_kg: taken_kg,
        sucrose_in_kg: sucrose_in,
        sucrose_out_kg: sucrose_out,
    })
}

/// Whether a lot of the warehouse meets the standard of `product`.
pub fn meets_spec(product: Product, lot: &Lot, t: &Tables) -> Result<bool, FoodError> {
    let bench = from_works(lot, super::CRYSTALS_MATERIAL, t)?;
    Ok(super::view::spec_check(product, &bench, t)?.meets())
}
