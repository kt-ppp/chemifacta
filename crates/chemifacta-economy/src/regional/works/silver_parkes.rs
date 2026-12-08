//! MET4 (docs/process/MET4.md): the silver refinery's Parkes route, chosen in place of the
//! Pattinson chain. The day's lead bullion is stirred with zinc (the warehouse's own first, the
//! rest bought from the merchants), the crust is distilled in retorts heated with coke, and the
//! desilvered lead is freed of its zinc by air (`chemifacta_core::metallurgy::parkes`). The
//! retort bullion goes on to the cupel as the Pattinson route's rich lead does; the recovered
//! zinc and the blue powder go back to the warehouse.
//!
//! [simplification] The merchants sell zinc at the zinc market's reference price (the day's city
//! price is not read, and buying does not move the market); softening and the charcoal laid over
//! the crust are not modelled.

use super::*;
use chemifacta_core::metallurgy::{
    Error as CoreError,
    parkes::{self, ParkesAmounts, ParkesValues},
    zinc::{SPELTER_RECORD, ZincThermo},
};
use std::sync::OnceLock;

/// The most zinc the player may stir in, per lead by weight (inside the core's 5 %).
pub const PARKES_ZINC_MAX: f64 = 0.045;

/// The Parkes route's setting.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ParkesState {
    /// Zinc stirred in per lead by weight (the printed practice: 1.3 to 2.5 %).
    pub zinc_per_lead: f64,
}

impl ParkesState {
    pub(super) fn validate(&self) -> Result<()> {
        ensure(
            self.zinc_per_lead.is_finite()
                && self.zinc_per_lead > 0.0
                && self.zinc_per_lead <= PARKES_ZINC_MAX,
            "invalid silver refinery zinc",
        )
    }
}

/// What the Parkes route did on a day.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ParkesRecord {
    /// Zinc stirred in from the warehouse and from the merchants, kg, and its price.
    pub zinc_own_kg: f64,
    pub zinc_bought_kg: f64,
    pub zinc_silver: u64,
    /// Zinc per lead used, and what the table asks for this bullion.
    pub zinc_per_lead: f64,
    pub zinc_needed: f64,
    pub silver_to_crust: f64,
    pub crust_kg: f64,
    /// Zinc and blue powder back to the warehouse, kg.
    pub zinc_recovered_kg: f64,
    pub blue_powder_kg: f64,
    pub coke_kg: f64,
}

/// The kettle, the retorts and the dezincing of one charge (pure).
pub(super) struct ParkesRun {
    pub poor: Lot,
    /// Dezincing skimmings and retort dross.
    pub skim: Option<Lot>,
    /// Retort bullion (lead, silver and some zinc); empty when no crust formed.
    pub rich: Lot,
    pub zinc_back: Lot,
    pub powder: Lot,
    pub crust_kg: f64,
    pub zinc_per_lead: f64,
    pub zinc_needed: f64,
    pub silver_to_crust: f64,
    pub air_o_mol: f64,
    pub unmodelled: Vec<String>,
}

/// The zinc of a day's charge.
pub(super) struct ZincSupply {
    pub own: ItemPlan,
    pub bought: Option<Lot>,
    pub bought_kg: f64,
    /// The merchants' price and the haul from the city, silver.
    pub price: u64,
    pub freight: f64,
}

fn values() -> Result<&'static ParkesValues> {
    static V: OnceLock<std::result::Result<ParkesValues, String>> = OnceLock::new();
    V.get_or_init(|| ParkesValues::bundled().map_err(|e| e.to_string()))
        .as_ref()
        .map_err(|e| error(e.clone()))
}

fn thermo() -> Result<&'static ZincThermo> {
    static T: OnceLock<std::result::Result<ZincThermo, String>> = OnceLock::new();
    T.get_or_init(|| ZincThermo::builtin().map_err(|e| e.to_string()))
        .as_ref()
        .map_err(|e| error(e.clone()))
}

/// `None` when the bullion's silver is outside the printed table.
pub(super) fn parkes_run(raw: &Lot, zinc: &Lot) -> Result<Option<ParkesRun>> {
    let e = elements()?;
    let v = values()?;
    let origin = "silver-refinery";
    let kettle = match parkes::desilver(raw, zinc, v, e) {
        Ok(r) => r,
        Err(CoreError::Range(_)) => return Ok(None),
        Err(other) => return Err(error(other)),
    };
    let crust = kettle.crust_lot(origin);
    let crust_kg = lot_kg(&crust)?;
    let lead = kettle.lead_lot(origin);
    let soft = parkes::dezinc(&lead, v, e).map_err(error)?;
    let mut air_o_mol = soft
        .atmosphere_exchange_mol
        .get("O")
        .copied()
        .unwrap_or(0.0);
    let mut unmodelled = kettle.unmodelled.clone();
    unmodelled.extend(soft.unmodelled.clone());
    // The warehouse keeps one kind of skimmings and of rich lead for both routes.
    let mut skim = soft.skimmings_lot(origin);
    skim.material = chemifacta_core::metallurgy::silver::SKIMMINGS_RECORD.into();
    let empty = |record: &str| ParkesAmounts::default().lot(record, origin);
    let (mut rich, mut zinc_back, mut powder) = (
        empty(chemifacta_core::metallurgy::lead::BULLION_RECORD),
        empty(SPELTER_RECORD),
        empty(chemifacta_core::metallurgy::zinc::BLUE_POWDER_RECORD),
    );
    if kettle.crust.zn > 0.0 {
        let retort = parkes::retort_crust(&crust, v, thermo()?, e).map_err(error)?;
        air_o_mol += retort
            .atmosphere_exchange_mol
            .get("O")
            .copied()
            .unwrap_or(0.0);
        rich = retort.bullion_lot(origin);
        rich.material = chemifacta_core::metallurgy::lead::BULLION_RECORD.into();
        zinc_back = retort.zinc_lot(origin);
        powder = retort.blue_powder_lot(origin);
        let mut dross = retort.dross_lot(origin);
        dross.material.clone_from(&skim.material);
        skim = skim.merged(&dross).map_err(error)?;
        unmodelled.extend(retort.unmodelled.clone());
    }
    Ok(Some(ParkesRun {
        poor: soft.lead_lot(origin),
        skim: (!skim.components.is_empty()).then_some(skim),
        rich,
        zinc_back,
        powder,
        crust_kg,
        zinc_per_lead: kettle.zinc_per_lead,
        zinc_needed: kettle.zinc_needed,
        silver_to_crust: kettle.silver_to_crust,
        air_o_mol,
        unmodelled,
    }))
}

/// Zinc bought from the merchants (pure zinc).
fn merchants_zinc(kg: f64) -> Result<Lot> {
    let e = elements()?;
    let zinc = ParkesAmounts {
        zn: kg
            / chemifacta_core::metallurgy::lot::species_molar_mass_formula("Zn", e)
                .map_err(error)?,
        ..ParkesAmounts::default()
    };
    Ok(zinc.lot(SPELTER_RECORD, "merchant"))
}

impl RegionalIndustry {
    /// The zinc for `lead_kg` of lead: the warehouse's, then the merchants' (delivered from the
    /// city when a road reaches the works).
    pub(super) fn plan_parkes_zinc(
        &self,
        lead_kg: f64,
        zinc_per_lead: f64,
        road: &mut Haul,
        region: &Region,
        pos: Position,
    ) -> Result<ZincSupply> {
        let need = lead_kg * zinc_per_lead;
        let own = self.plan_item(road, region, ZINC, need, pos)?;
        let short = (need - own.kg).max(0.0);
        let rate = if short > need * 1e-9 {
            road.per_kg(region, road.city, pos)?
        } else {
            None
        };
        let (bought, bought_kg, price, freight) = match rate {
            Some(rate) => {
                let per_kg = crate::WareSettings::bundled(crate::Ware::Zinc)
                    .map_err(error)?
                    .reference_price_per_kg;
                (
                    Some(merchants_zinc(short)?),
                    short,
                    charge_value(short * per_kg)?,
                    short * rate,
                )
            }
            None => (None, 0.0, 0, 0.0),
        };
        Ok(ZincSupply {
            own,
            bought,
            bought_kg,
            price,
            freight,
        })
    }

    /// The supply's zinc as one lot, `own` being what the warehouse gives.
    pub(super) fn parkes_zinc_lot(own: Option<Lot>, bought: Option<&Lot>) -> Result<Option<Lot>> {
        Ok(match (own, bought) {
            (Some(mut a), Some(b)) => {
                a.material.clone_from(&b.material);
                Some(a.merged(b).map_err(error)?)
            }
            (Some(a), None) => Some(a),
            (None, b) => b.cloned(),
        })
    }
}
