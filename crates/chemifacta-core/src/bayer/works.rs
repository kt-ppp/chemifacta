//! A day of the alumina works: the Bayer circuit run steady (docs/process/ELEC4-4.md).
//!
//! The liquor and the seed stay in the plant, the same at the end of a day as at its start
//! [simplification]. So a day takes bauxite, the caustic soda that left with the mud, and
//! water, and gives alumina, washed red mud and the steam of the evaporators and the kiln.
//! The impurities of the bought or own caustic leave with the mud's liquor.

use serde::{Deserialize, Serialize};

use super::{
    ALUMINA, Error, HYDRATE, RED_MUD, ROOM_K, calcine, extent, held_share,
    params::params,
    saturation_ratio,
    species::{Inv, Sp},
};
use crate::{
    element::ElementTable,
    metallurgy::lot::{Lot, species_molar_mass_formula},
};

/// The warehouse item of the alumina.
pub const ALUMINA_ITEM: &str = "alumina";
/// The merchants' caustic soda (the code of `data/economy/fermentation-works.toml`).
pub const SODA_CODE: &str = "sodium_hydroxide";
pub const MUD_PORT: &str = "red-mud";
pub const VAPOUR_PORT: &str = "alumina-vapour";

const WATER_J_PER_KG_K: f64 = 4184.0;

/// What the player sets of the works.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Setting {
    pub digestion_k: f64,
    pub wash_stages: u8,
}

impl Setting {
    pub fn standard() -> Result<Self, Error> {
        let c = &params()?.works;
        Ok(Self {
            digestion_k: c.digestion_k,
            wash_stages: c.wash_stages,
        })
    }

    pub fn check(&self) -> Result<(), Error> {
        let p = params()?;
        if !(self.digestion_k >= p.works.digestion_min_k
            && self.digestion_k <= p.works.digestion_max_k)
        {
            return Err(Error::Range("digestion temperature of the works"));
        }
        if !(1..=p.validity.wash_stages_max).contains(&self.wash_stages) {
            return Err(Error::Range("number of washings"));
        }
        Ok(())
    }
}

/// Heat of a day, J.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Energy {
    /// Warming the slurry (what the flashed liquor does not give back).
    pub warming_j: f64,
    /// Dissolving the aluminium minerals.
    pub dissolving_j: f64,
    /// Boiling the washings off the liquor.
    pub evaporation_j: f64,
    /// The kiln, from the wet hydrate to alumina and steam.
    pub kiln_j: f64,
    /// Heat of the fuel, after the boiler's and the kiln's efficiencies.
    pub fuel_j: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Report {
    pub pregnant_ratio: f64,
    pub spent_ratio: f64,
    /// Share of the ore's aluminium that leaves as alumina.
    pub recovery: f64,
    /// Caustic soda lost into the silicate and with the mud's liquor, kg.
    pub soda_in_silicate_kg: f64,
    pub soda_with_mud_kg: f64,
    /// Liquor water going round, kg.
    pub circulating_water_kg: f64,
    pub energy: Energy,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Day {
    pub alumina: Lot,
    /// The washed red mud with its liquor.
    pub mud: Lot,
    pub vapour: Lot,
    /// Caustic soda the day needs, kg of NaOH, and what is left for the merchants after the
    /// works' own.
    pub need_naoh_kg: f64,
    pub merchant_naoh_kg: f64,
    /// Fresh water of the washings, kg (it leaves with the mud and as steam).
    pub wash_water_kg: f64,
    pub cooling_water_kg: f64,
    pub report: Report,
}

/// The day that digests `ore`, taking the caustic lots `own` from the warehouse.
pub fn run_day(ore: &Lot, own: &[&Lot], setting: Setting, e: &ElementTable) -> Result<Day, Error> {
    setting.check()?;
    let p = params()?;
    let c = &p.works;
    let mut solid = Inv::from_lot(ore)?;
    if solid.0.keys().any(|s| !s.is_solid()) || solid.0.is_empty() {
        return Err(Error::Input("the charge is a dry ore"));
    }
    let ore_kg = solid.mass_kg(e)?;
    let ore_al = ore.element_mol(e)?.get("Al").copied().unwrap_or_default();

    // The circuit's two ends: what the digestion reaches and what precipitation leaves.
    let pregnant = c
        .pregnant_ratio
        .min(c.saturation_approach * saturation_ratio(setting.digestion_k)?);
    let low = saturation_ratio(c.precipitation_k)?;
    let done = extent(
        p.kinetics.precipitation,
        c.precipitation_k,
        c.precipitation_s * c.seed_per_kg_water / p.kinetics.reference_seed,
    );
    let spent = pregnant - (pregnant - low).max(0.0) * done;
    if pregnant - spent < 0.01 {
        return Err(Error::Range("the liquor gives no hydrate back"));
    }

    // The digestion. The liquor going round is as much as ends at `pregnant`.
    let seconds = c.digestion_s;
    let t = setting.digestion_k;
    let silicate = extent(p.kinetics.kaolinite, t, seconds) * solid.get(Sp::Kaolinite) / 3.0;
    let g = extent(p.kinetics.gibbsite, t, seconds) * solid.get(Sp::Gibbsite);
    let b = extent(p.kinetics.boehmite, t, seconds) * solid.get(Sp::Boehmite);
    solid.add(Sp::Kaolinite, -3.0 * silicate);
    solid.add(Sp::Dsp, silicate);
    solid.add(Sp::Gibbsite, -g);
    solid.add(Sp::Boehmite, -b);

    // The mud and the liquor it takes away.
    let held_kg = p.mud.held_water_per_kg_solid * solid.mass_kg(e)?;
    let lost = c.caustic_molal * held_kg * held_share(setting.wash_stages)?;
    let lost_al = pregnant * lost;
    let product = g + b - lost_al;
    if product <= 0.0 {
        return Err(Error::Input("the ore gives no alumina"));
    }
    let need = 8.0 * silicate + lost;

    let mut caustic = Inv::default();
    for lot in own {
        for (sp, mol) in Inv::liquor(lot)?.0 {
            caustic.add(sp, mol);
        }
    }
    let given = caustic.get(Sp::Hydroxide);
    let merchant = (need - given).max(0.0);
    let excess = (given - need).max(0.0);
    let (chloride, chlorate) = (caustic.get(Sp::Chloride), caustic.get(Sp::Chlorate));

    let water_kg_per_mol = Sp::Water.kg_per_mol(e)?;
    let mut mud = solid;
    mud.add(Sp::Water, held_kg / water_kg_per_mol);
    mud.add(Sp::Na, lost + chloride + chlorate + excess);
    mud.add(Sp::Hydroxide, lost - lost_al + excess);
    mud.add(Sp::Aluminate, lost_al);
    mud.add(Sp::Chloride, chloride);
    mud.add(Sp::Chlorate, chlorate);
    let mud_lot = mud.lot(RED_MUD, &ore.origin);

    // The steam: what the hydrogen coming in does not leave in the mud.
    let wash_kg = f64::from(setting.wash_stages) * p.mud.wash_water_per_held * held_kg;
    let wash_mol = wash_kg / water_kg_per_mol;
    let mut h_in = 2.0 * wash_mol + merchant;
    let mut o_in = wash_mol + merchant;
    for lot in own.iter().copied().chain([ore]) {
        let m = lot.element_mol(e)?;
        h_in += m.get("H").copied().unwrap_or_default();
        o_in += m.get("O").copied().unwrap_or_default();
    }
    let mud_mol = mud_lot.element_mol(e)?;
    let vapour_mol = (h_in - mud_mol.get("H").copied().unwrap_or_default()) / 2.0;
    let o_out = mud_mol.get("O").copied().unwrap_or_default() + 1.5 * product + vapour_mol;
    if vapour_mol < 0.0 || (o_in - o_out).abs() > 1e-7 * o_in.max(1.0) {
        return Err(Error::Data(format!(
            "the day's oxygen does not close: in {o_in}, out {o_out}"
        )));
    }
    let mut vapour = Inv::default();
    vapour.add(Sp::Vapour, vapour_mol);

    // The kiln, on the wet cake.
    let hydrate_kg = product * Sp::Gibbsite.kg_per_mol(e)?;
    let cake_kg = c.cake_moisture * hydrate_kg;
    let mut cake = Inv::default();
    cake.add(Sp::Gibbsite, product);
    cake.add(Sp::Water, cake_kg / water_kg_per_mol);
    let burnt = calcine(&cake.lot(HYDRATE, ""), c.calcination_k, c.calcination_s, e)?;
    if burnt.converted < 1.0 {
        return Err(Error::Range("the works' kiln leaves hydrate unburnt"));
    }

    // The heat.
    let round = product / (pregnant - spent);
    let round_water_kg = round / c.caustic_molal;
    let naoh_kg_per_mol = species_molar_mass_formula("NaOH", e)?;
    let liquor_kg =
        round_water_kg + round * naoh_kg_per_mol + pregnant * round * Sp::Gibbsite.kg_per_mol(e)?;
    let swing = setting.digestion_k - c.precipitation_k;
    let warming = (1.0 - c.heat_recovery)
        * swing
        * (p.heat.liquor_j_per_kg_k * liquor_kg + p.heat.solid_j_per_kg_k * ore_kg);
    let h = &p.enthalpy;
    let heat_gibbsite = h.aluminate_j - h.gibbsite_j - h.hydroxide_j;
    let heat_boehmite = h.aluminate_j - h.boehmite_j - h.water_liquid_j - h.hydroxide_j;
    let dissolving = g * heat_gibbsite + b * heat_boehmite;
    let kiln_water_kg = 1.5 * product * water_kg_per_mol + cake_kg;
    let boiled_kg = (vapour_mol * water_kg_per_mol - kiln_water_kg).max(0.0);
    let evaporation = boiled_kg * p.heat.water_latent_j_per_kg / c.evaporation_economy;
    let fuel = (warming + dissolving + evaporation) / c.boiler_efficiency
        + burnt.heat_j / c.kiln_efficiency;
    // The precipitators give up the heat of precipitation and the liquor's unrecovered warmth.
    let cooled = product * heat_gibbsite
        + (1.0 - c.heat_recovery) * swing * p.heat.liquor_j_per_kg_k * liquor_kg;
    let cooling_water_kg = cooled / (WATER_J_PER_KG_K * c.cooling_rise_k);
    debug_assert!(c.precipitation_k >= ROOM_K);

    let mut alumina = Inv::from_lot(&burnt.alumina)?;
    alumina.0.retain(|_, mol| *mol > 0.0);
    Ok(Day {
        alumina: alumina.lot(ALUMINA, ""),
        mud: mud_lot,
        vapour: vapour.lot("material.steam", ""),
        need_naoh_kg: need * naoh_kg_per_mol,
        merchant_naoh_kg: merchant * naoh_kg_per_mol,
        wash_water_kg: wash_kg,
        cooling_water_kg,
        report: Report {
            pregnant_ratio: pregnant,
            spent_ratio: spent,
            recovery: if ore_al > 0.0 { product / ore_al } else { 0.0 },
            soda_in_silicate_kg: 8.0 * silicate * naoh_kg_per_mol,
            soda_with_mud_kg: lost * naoh_kg_per_mol,
            circulating_water_kg: round_water_kg,
            energy: Energy {
                warming_j: warming,
                dissolving_j: dissolving,
                evaporation_j: evaporation,
                kiln_j: burnt.heat_j,
                fuel_j: fuel,
            },
        },
    })
}

/// The reference bauxite of the location and cost studies: 1 000 kg with the mean grade of
/// the world's deposit (gibbsite 650, boehmite 100, hematite 180, kaolinite 50, anatase 20).
pub fn reference_ore(e: &ElementTable) -> Result<Lot, Error> {
    let mut ore = Inv::default();
    for (sp, kg) in [
        (Sp::Gibbsite, 650.0),
        (Sp::Boehmite, 100.0),
        (Sp::Hematite, 180.0),
        (Sp::Kaolinite, 50.0),
        (Sp::Anatase, 20.0),
    ] {
        ore.add(sp, kg / sp.kg_per_mol(e)?);
    }
    Ok(ore.lot(super::BAUXITE, ""))
}
