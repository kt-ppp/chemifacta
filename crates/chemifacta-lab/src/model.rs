//! Serializable boundary types. Quantities use SI except explicitly named pH.
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Stable within this model version; core's composition identity is not an
/// eventual isomer/polymorph ID. Inventories are backend data, not UI disclosure.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Phase {
    Solid,
    Liquid,
    Gas,
    Aqueous,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChemicalAmount {
    pub formula: String,
    pub phase: Phase,
    pub mol: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum VesselKind {
    DistillationFlask,
    AbsorptionBottle,
    Beaker,
    Flask,
    TestTube,
    EvaporatingDish,
    FilterPaper,
    GraduatedCylinder,
    ReagentBottle,
    /// MET1b-1: porcelain crucible for igniting precipitates.
    Crucible,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Material {
    Borosilicate,
    Porcelain,
    Paper,
    Polymer,
}

/// Apparatus parameters are explicit scenario assumptions, not certified specs.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VesselSpec {
    pub kind: VesselKind,
    pub material: Material,
    pub capacity_m3: f64,
    pub maximum_temperature_k: f64,
    pub tare_kg: f64,
    pub heat_capacity_j_per_k: f64,
    /// Lumped UA (W/K), not the area-normalized heat-transfer coefficient.
    pub ambient_conductance_w_per_k: f64,
}

impl VesselSpec {
    pub fn beaker(capacity_m3: f64) -> Self {
        Self {
            kind: VesselKind::Beaker,
            material: Material::Borosilicate,
            capacity_m3,
            maximum_temperature_k: 308.15,
            tare_kg: 0.05,
            heat_capacity_j_per_k: 40.0,
            ambient_conductance_w_per_k: 0.2,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Vessel {
    pub spec: VesselSpec,
    pub inventory: Vec<ChemicalAmount>,
    pub temperature_k: f64,
    /// Ideal external bath; supplied/removed heat is recorded. None = free.
    pub bath_k: Option<f64>,
    pub mixed: bool,
    /// Invalidated by any physical change; never reuse at another temperature.
    pub equilibrium_ph: Option<f64>,
}

impl Vessel {
    pub fn empty(spec: VesselSpec) -> Self {
        Self {
            spec,
            inventory: Vec::new(),
            temperature_k: 298.15,
            bath_k: None,
            mixed: false,
            equilibrium_ph: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum InstrumentKind {
    AmmoniaConcentration,
    Balance,
    Thermometer,
    PhMeter,
    Volume,
    /// ELEC1b voltage and current meters.
    Voltmeter,
    Ammeter,
    /// ORG1c: the strength of a spirit from its specific gravity (ethanol
    /// mass fraction).
    Hydrometer,
    /// HP1c: an integrating electricity meter on a motor.
    ElectricityMeter,
    /// HP1c: a steam flow meter on a steam engine's supply.
    SteamMeter,
    /// ADV1c: a densitometer or reflectometer on the photographic bench.
    Photometer,
    /// ADV1d: the energy meter of the furnace, the gas burette, the chloride titrator and the head thermometer of the
    /// silicon bench.
    ProcessMeter,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Calibration {
    Calibrated,
    Uncalibrated,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Instrument {
    pub kind: InstrumentKind,
    pub resolution: f64,
    /// Uniform random error in [-half_width, +half_width]. Not Gaussian.
    pub random_half_width: f64,
    pub systematic_bias: f64,
    pub calibration: Calibration,
    /// Additional pH offset when uncalibrated; no hidden random drift.
    pub uncalibrated_bias: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Heater {
    pub maximum_power_w: f64,
    pub vessel: Option<String>,
    pub power_w: f64,
    /// Prescribed share of power spent on evaporation, not a boiling model.
    pub evaporation_fraction: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Bench {
    pub vessels: BTreeMap<String, Vessel>,
    pub instruments: BTreeMap<String, Instrument>,
    pub heaters: BTreeMap<String, Heater>,
    pub ambient_temperature_k: f64,
    pub elapsed_s: f64,
    pub escaped: Vec<ChemicalAmount>,
    /// Enthalpy of escaped steam at each emission temperature, not ambient T.
    pub escaped_enthalpy_j: f64,
    /// MET1b-1 composition-preserving lots (ore, coal, coke, products) held
    /// on the bench at room temperature, by container ID. Absent in older
    /// benches; never serialized when empty, so their records are unchanged.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub lots: BTreeMap<String, chemifacta_core::metallurgy::lot::Lot>,
    /// ELEC1b assembled galvanic and electrolytic cells keyed by container ID.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub electro_cells: BTreeMap<String, crate::electro::ElectroCellSlot>,
    /// ORG1c structure-ID organic lots (spirits, tar cuts, pitch) by
    /// container ID. Never serialized when empty, so older records keep
    /// their bytes.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub organic_lots: BTreeMap<String, chemifacta_core::organic::OrganicLot>,
    /// ORG1d cloth samples with their dyeing history by container ID. Never
    /// serialized when empty, so older records keep their bytes.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub dye_samples: BTreeMap<String, chemifacta_core::dyeing::ClothSample>,
    /// HP1b gas holders and cylinders (gas at a pressure and temperature) by
    /// container ID. Never serialized when empty, so older records keep
    /// their bytes.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub pressure_gases: BTreeMap<String, chemifacta_core::high_pressure::GasCharge>,
    /// PET1c oil lots (crude, retort oil, distillates, washes) by container
    /// ID. Never serialized when empty, so older records keep their bytes.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub petroleum_lots: BTreeMap<String, chemifacta_core::petroleum_refining::PetroleumLot>,
    /// PET1c oil shale and cannel coal, with what a retort can win of them.
    /// Never serialized when empty.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub petroleum_rocks: BTreeMap<String, chemifacta_core::petroleum_refining::RockSample>,
    /// HP1e nitric acid gas jars (about 1 atm) by container ID. Never
    /// serialized when empty, so older records keep their bytes.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub nitric_gases: BTreeMap<String, chemifacta_core::nitric::GasLot>,
    /// NUC1b.1 radioactive samples, installed detectors and the log of the
    /// counts. Never serialized when absent, so older records keep their bytes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nuclear: Option<chemifacta_core::nuclear::NuclearBench>,
}

impl Default for Bench {
    fn default() -> Self {
        Self {
            vessels: BTreeMap::new(),
            instruments: BTreeMap::new(),
            heaters: BTreeMap::new(),
            ambient_temperature_k: 298.15,
            elapsed_s: 0.0,
            escaped: Vec::new(),
            escaped_enthalpy_j: 0.0,
            lots: BTreeMap::new(),
            electro_cells: BTreeMap::new(),
            organic_lots: BTreeMap::new(),
            dye_samples: BTreeMap::new(),
            pressure_gases: BTreeMap::new(),
            petroleum_lots: BTreeMap::new(),
            petroleum_rocks: BTreeMap::new(),
            nitric_gases: BTreeMap::new(),
            nuclear: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Selection {
    Liquid,
    Solid,
    Suspension,
}

// `ReceiveLot` carries a whole `Lot` (GEO1d added the porcelain state to it and crossed the
// lint's 200-byte gap to the next variant); boxing it would change every caller for no gain.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Operation {
    /// NOTE2d: the blank test of a chemical analysis: the same operation run
    /// with no sample (see [`crate::blank`]).
    Blank {
        of: Box<Operation>,
    },
    /// PROC5 finite stocks, shared 25 C chemistry and physical separation.
    PurifyBrine {
        vessel: String,
        lime_stock: String,
        soda_stock: String,
        water_stock: String,
        sludge_vessel: String,
        settings: chemifacta_core::brine_purification::PurificationSettings,
    },
    /// CH1c-1: sulfur (and optionally nitre) weighed from finite stocks onto
    /// the spoon and burnt under a closed bell jar standing over water drawn
    /// from a finite stock; the jar is then left at its temperature. SI units.
    BurnInBellJar {
        sulfur_stock: String,
        nitre_stock: String,
        water_stock: String,
        jar: String,
        spoon: String,
        dish: String,
        sulfur_kg: f64,
        nitre_kg: f64,
        water_kg: f64,
        seconds: f64,
        temperature_k: f64,
    },
    /// An aliquot of the jar water with barium chloride, then dilute
    /// hydrochloric acid, both dosed from finite stocks.
    TestSulfatePrecipitate {
        from: String,
        tube: String,
        barium: String,
        acid: String,
        aliquot_fraction: f64,
        barium_m3: f64,
        acid_m3: f64,
    },
    /// Analytical calculation from recorded burette and pH readings and the
    /// weighed sulfur, never from the inventory.
    CalculateSulfateFraction {
        dish: String,
        titrant: String,
        titrant_mol_per_m3: f64,
        sulfur_basis_kg: f64,
        endpoint_tolerance_mol: f64,
        endpoint_volume_m3: f64,
    },
    /// One day of the pilot roaster and lead chamber (shared CH1a process).
    RunLeadChamberPilot {
        conditions: crate::sulfuric_acid::LeadChamberPilotConditions,
    },
    /// Known test gas through a small nitrous absorber with strong acid.
    TestNitrousAbsorber {
        conditions: crate::sulfuric_acid::NitrousTestConditions,
    },
    /// Finite stripping test with measured inlet/outlet and inverse performance.
    RunAmmoniaTestTower {
        vessel: String,
        lime_stock: String,
        steam_stock: String,
        absorber: String,
        conditions: crate::ammonia_recovery::RecoveryConditions,
    },
    RecoverAmmoniaPilot {
        vessel: String,
        lime_stock: String,
        steam_stock: String,
        absorber: String,
        conditions: crate::ammonia_recovery::RecoveryConditions,
    },
    /// Finite lime and boiler-water stocks feed the shared recovery model.
    DistillAmmonia {
        vessel: String,
        lime_stock: String,
        steam_stock: String,
        absorber: String,
        conditions: crate::ammonia_recovery::RecoveryConditions,
    },
    /// R3 「石灰を入れずに蒸留する」: one lime-free stage of the flask with
    /// steam from the finite boiler stock; the NH3 goes to the acid
    /// `absorber`, the CO2 through `gas_wash` (the barium hydroxide bottle,
    /// 「気体を水酸化バリウム水溶液に通す」) or to the room.
    DistillWithoutLime {
        vessel: String,
        steam_stock: String,
        absorber: String,
        gas_wash: Option<String>,
        conditions: crate::ammonia_recovery::RecoveryConditions,
    },
    /// R3 「石灰を加えて蒸留を続ける」: `lime_kg` slaked lime weighed from the
    /// finite stock into the flask, then one stage with lime.
    DistillWithLime {
        vessel: String,
        lime_stock: String,
        steam_stock: String,
        absorber: String,
        gas_wash: Option<String>,
        lime_kg: f64,
        conditions: crate::ammonia_recovery::RecoveryConditions,
    },
    /// R3: ammonia caught in one acid bottle, per volume of the sample
    /// (g/L = kg/m3), from that bottle's burette and pH readings only.
    CalculateAmmoniaAmount {
        absorber: String,
        titrant: String,
        initial_acid_mol: f64,
        titrant_mol_per_m3: f64,
        endpoint_tolerance_mol: f64,
        endpoint_volume_m3: f64,
        sample_volume_m3: f64,
    },
    /// R3: one pilot batch of the mother liquor through the still with its
    /// pre-heater (shared core model; lime metered on the pre-heated liquor).
    RunPreheaterPilot {
        vessel: String,
        lime_stock: String,
        steam_stock: String,
        absorber: String,
        conditions: crate::ammonia_recovery::RecoveryConditions,
    },
    /// Analytical calculation from recorded burette readings, never inventory.
    CalculateAmmoniaRecovery {
        absorber: String,
        titrant: String,
        initial_ammonium_mol: f64,
        initial_acid_mol: f64,
        titrant_mol_per_m3: f64,
        endpoint_tolerance_mol: f64,
        endpoint_volume_m3: f64,
    },
    /// MET1b-1: weigh part of a lot into another lot container (ideal,
    /// proportional sample). Use Measure-like readings from the operation's
    /// own balance reading.
    SampleLot {
        from: String,
        to: String,
        mass_kg: f64,
    },
    /// MET1b-2: a lot brought to the bench from outside (a survey's land
    /// sample, a mine lot), recorded with its composition so the record
    /// replays. The container must be empty.
    ReceiveLot {
        to: String,
        lot: chemifacta_core::metallurgy::lot::Lot,
    },
    /// FIX5: the whole lot leaves for another bench of the laboratory, where
    /// `ReceiveLot` takes it in with the same composition.
    HandOverLot {
        from: String,
    },
    /// MET1b-1 crucible furnace test: equilibrium upper bound of the charge
    /// (and packing carbon) with the air reaching it, at a set temperature
    /// or self-heated by the charge's own carbon.
    FireCrucible {
        charge: String,
        pack: Option<String>,
        product: String,
        pack_residue: Option<String>,
        settings: crate::metallurgy::FurnaceSettings,
        /// MET1c: a flux lot (e.g. limestone) mixed into the charge before
        /// firing. Omitted when none (older records keep their bytes).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        flux: Option<String>,
    },
    /// MET3a-1: roast a lead charge in air and let the reaction run with the
    /// air shut (the roast-reaction method of a reverberatory furnace);
    /// the bullion, the residue and the dust go to the containers named
    /// (a product that is empty is not made).
    FireLeadFurnace {
        charge: String,
        bullion: String,
        residue: String,
        dust: String,
        settings: chemifacta_core::metallurgy::lead::ReverbSettings,
    },
    /// MET2b-2: roast a chalcopyrite ore charge in air (a partial roast: the
    /// iron of the sulfides burns before the copper); the roasted ore goes to
    /// `calcine`.
    FireCopperRoast {
        charge: String,
        calcine: String,
        settings: chemifacta_core::metallurgy::copper_sulfide::RoastSettings,
    },
    /// MET2b-2: smelt the roasted ore with its fluxes in the reverberatory
    /// furnace to a matte and a slag. Refused when the matte or the slag is
    /// outside the model's validity range.
    FireCopperMatteFurnace {
        calcine: String,
        fluxes: Vec<String>,
        matte: String,
        slag: String,
        settings: chemifacta_core::metallurgy::copper_sulfide::MatteSettings,
    },
    /// MET2b-2: blow a matte with its silica flux in the converter to blister
    /// copper and a first-stage slag.
    BlowCopperConverter {
        matte: String,
        fluxes: Vec<String>,
        blister: String,
        slag: String,
    },
    /// MET3a-1: dissolve a sample, precipitate its lead as PbSO4 and weigh
    /// the precipitate on a balance. The sample is used up.
    AssayLead {
        sample: String,
        instrument: String,
    },
    /// MET3S.1: the lead mass fraction of an assayed sample from the
    /// player's weighings only (the lead sulfate and the sample), never from
    /// the inventory, as `CalculateIronFraction` does for iron.
    CalculateLeadFraction {
        balance: String,
        pbso4_kg: f64,
        sample_kg: f64,
    },
    /// MET3S.1: the silver mass fraction of a bullion sample from the
    /// player's weighings only (the weighed bead and the sample).
    CalculateSilverFraction {
        balance: String,
        bead_kg: f64,
        sample_kg: f64,
    },
    /// MET3b-1: cupel a lead bullion on a hearth (灰吹き): the lead goes to
    /// litharge, the litharge runs off or is taken up by the hearth, the
    /// silver stays. The doré, the litharge and the hearth's lead go to the
    /// containers named (a product that is empty is not made). A fire assay
    /// of silver is this on a small sample, the bead weighed.
    Cupel {
        charge: String,
        dore: String,
        litharge: String,
        hearth: String,
        settings: chemifacta_core::metallurgy::silver::CupelSettings,
    },
    /// MET3b-1: reduce litharge with the carbon of a fuel; the lead (with its
    /// silver) and the residue go to the containers named.
    ReduceLitharge {
        litharge: String,
        fuel: String,
        lead: String,
        residue: String,
        settings: chemifacta_core::metallurgy::silver::ReduceSettings,
    },
    /// MET3b-1: one Pattinson treatment: the molten bullion is cooled to the
    /// pot's temperature, the crystals of lead are ladled out and the
    /// enriched lead is left (the skimmings are lifted off).
    PattinsonStep {
        melt: String,
        crystals: String,
        enriched: String,
        skimmings: String,
        settings: chemifacta_core::metallurgy::silver::PattinsonSettings,
    },
    /// MET5: calcine a tin concentrate to drive off its arsenic.
    CalcineTinOre {
        charge: String,
        product: String,
        settings: chemifacta_core::metallurgy::tin::TinCalcineSettings,
    },
    /// MET5: smelt tin ore (or returned dross) with a reducing fuel.
    SmeltTin {
        charge: String,
        fuel: String,
        metal: String,
        slag: String,
        settings: chemifacta_core::metallurgy::tin::TinSmeltSettings,
    },
    /// MET5: smelt the rich slag again with scrap iron, lime (if given) and fuel.
    SmeltTinSlag {
        slag: String,
        scrap: String,
        lime: Option<String>,
        fuel: String,
        metal: String,
        residue: String,
        settings: chemifacta_core::metallurgy::tin::TinSmeltSettings,
    },
    /// MET5: liquate and pole crude tin.
    RefineTin {
        crude: String,
        refined: String,
        dross: String,
        settings: chemifacta_core::metallurgy::tin::TinRefineSettings,
    },
    /// MET5: melt copper and stir tin into it.
    CastBronze {
        copper: String,
        tin: String,
        bronze: String,
        skimmings: String,
        settings: chemifacta_core::metallurgy::tin::BronzeSettings,
    },
    /// MET5: pickle black plate and dip it in molten tin; the tin left stays in `tin`.
    DipTinplate {
        plate: String,
        pickle: String,
        tin: String,
        tinplate: String,
        liquor: String,
        settings: chemifacta_core::metallurgy::tin::TinplateSettings,
    },
    /// MET5: bring the tin of a sample down as its oxide, ignite it and weigh the SnO2.
    AssayTin {
        sample: String,
        instrument: String,
    },
    /// MET5: the tin mass fraction from the player's weighings only.
    CalculateTinFraction {
        balance: String,
        sno2_kg: f64,
        sample_kg: f64,
    },
    /// MET5: roast cinnabar ore and condense the mercury.
    RoastCinnabar {
        charge: String,
        quicksilver: String,
        soot: String,
        residue: String,
        settings: chemifacta_core::metallurgy::mercury::MercuryRoastSettings,
    },
    /// MET5: distil a sample with lime and weigh the mercury.
    AssayMercury {
        sample: String,
        instrument: String,
    },
    /// MET5: the mercury mass fraction from the player's weighings only.
    CalculateMercuryFraction {
        balance: String,
        hg_kg: f64,
        sample_kg: f64,
    },
    /// MET5: turn mercury and sulfur together until they are black.
    GrindEthiops {
        mercury: String,
        sulfur: String,
        ethiops: String,
    },
    /// MET5: sublime the black mass into red vermilion.
    SublimeVermilion {
        ethiops: String,
        vermilion: String,
        quicksilver: String,
        residue: String,
        settings: chemifacta_core::metallurgy::mercury::SublimeSettings,
    },
    /// MET6: work a heap of silver ore with salt, blue vitriol and quicksilver (drawn from the stock
    /// containers by the shares in the settings) for days, then wash it.
    PatioHeap {
        ore: String,
        salt: String,
        vitriol: String,
        mercury: String,
        amalgam: String,
        quicksilver: String,
        tailings: String,
        settings: chemifacta_core::metallurgy::amalgam::BenchHeapSettings,
    },
    /// MET6: distil the drained silver amalgam in an iron retort.
    DistilAmalgam {
        amalgam: String,
        quicksilver: String,
        silver: String,
        settings: chemifacta_core::metallurgy::amalgam::DistilSettings,
    },
    /// MET4: roast zinc blende in air, or calcine calamine; the roasted ore goes to `product`.
    RoastZincOre {
        charge: String,
        product: String,
        settings: chemifacta_core::metallurgy::zinc::ZincRoastSettings,
    },
    /// MET4: heat roasted zinc ore (or blue powder) with a reducing fuel in the retort; the
    /// zinc distils into the condenser. A product that is empty is not made.
    DistilZinc {
        charge: String,
        fuel: String,
        spelter: String,
        blue_powder: String,
        residue: String,
        settings: chemifacta_core::metallurgy::zinc::ZincRetortSettings,
    },
    /// MET4: dissolve a sample, precipitate its zinc, ignite it and weigh the ZnO on a
    /// balance. The sample is used up.
    AssayZinc {
        sample: String,
        instrument: String,
    },
    /// MET4: the zinc mass fraction of an assayed sample from the player's weighings only
    /// (the zinc oxide and the sample).
    CalculateZincFraction {
        balance: String,
        zno_kg: f64,
        sample_kg: f64,
    },
    /// MET4: stir a lot of zinc metal into a molten lead bullion and skim the crust (the
    /// Parkes process). The zinc is weighed out first (`SampleLot`).
    ParkesDesilver {
        bullion: String,
        zinc: String,
        crust: String,
        lead: String,
    },
    /// MET4: distil the zinc out of a Parkes crust.
    DistilZincCrust {
        crust: String,
        zinc: String,
        blue_powder: String,
        bullion: String,
        dross: String,
    },
    /// MET4: burn the zinc out of desilvered lead and skim it off.
    DezincLead {
        lead: String,
        refined: String,
        skimmings: String,
    },
    /// MET1c: weigh a whole lot on a balance (a product after a furnace or
    /// retort run). Only the reading is produced; the lot is unchanged.
    WeighLot {
        lot: String,
        instrument: String,
    },
    /// MET1c-2: wash used glassware with water from a stock: the vessels'
    /// contents and the water go to the drain (they leave the bench, as an
    /// exchange recorded with the step); used filter papers are replaced.
    WashGlassware {
        vessels: Vec<String>,
        water: String,
        water_kg: f64,
    },
    /// CER1b-1: weigh part of a stock lot (sand, soda ash, limestone,
    /// cullet) into the glass batch; the batch is made when empty.
    AddToBatch {
        from: String,
        batch: String,
        mass_kg: f64,
    },
    /// CER1b-1: melt the batch (or remelt a glass) in a crucible at a set
    /// furnace temperature for a hold; CO2 and steam leave to the room.
    MeltBatch {
        batch: String,
        melt: String,
        settings: chemifacta_core::glass::model::MeltSettings,
    },
    /// CER1b-1: work the hot melt at a temperature (after cooling it from
    /// the furnace); the piece goes to `piece`.
    FormGlass {
        melt: String,
        piece: String,
        temperature_k: f64,
    },
    /// CER1b-1: cool a hot melt or piece, annealed or in the open air.
    AnnealGlass {
        piece: String,
        cooling: chemifacta_core::glass::model::Cooling,
    },
    /// CER1b-1: look at a melt or glass (state, colour, grains, bubbles,
    /// shape, cracks); no composition.
    ObserveGlass {
        lot: String,
    },
    /// GEO1d: weigh part of a stock lot (kaolin, flint, feldspar, mica, whiting, water) into
    /// the porcelain body; the body is made when empty.
    AddToBody {
        from: String,
        body: String,
        mass_kg: f64,
    },
    /// GEO1d: weigh part of a stock lot into the glaze; the glaze is made when empty.
    AddToGlaze {
        from: String,
        glaze: String,
        mass_kg: f64,
    },
    /// GEO1d: fire the body in the kiln at a set temperature for a hold; steam and carbon
    /// dioxide leave to the room. The fired piece goes to `piece`.
    FireBody {
        body: String,
        piece: String,
        settings: chemifacta_core::porcelain::FireSettings,
    },
    /// GEO1d: fire a glaze on a fired piece.
    GlazePiece {
        piece: String,
        glaze: String,
        settings: chemifacta_core::porcelain::FireSettings,
    },
    /// GEO1d: look at and tap a fired piece (state, ring, light through it, gloss); no
    /// composition and no pore numbers.
    ObservePorcelain {
        lot: String,
    },
    /// GEO1d: boil and soak a fired piece and weigh it dry and wet (two balance readings).
    TestAbsorption {
        lot: String,
    },
    /// CER1b-2: burn a charge (limestone, clayey limestone, a survey
    /// sample, a lime) in a crucible at a set temperature for a hold, open
    /// to the furnace air or lidded; CO2 and steam leave to the room.
    CalcineLot {
        charge: String,
        product: String,
        settings: chemifacta_core::lime::calcine::CalcineSettings,
    },
    /// CER1b-2: slake a burnt lime with `water_kg` from a water stock and
    /// wait.
    SlakeLime {
        lime: String,
        water: String,
        water_kg: f64,
        product: String,
        settings: chemifacta_core::lime::slake::SlakeSettings,
    },
    /// CER1b-2: weigh part of a lot (slaked lime, sand, water) into the
    /// mortar; the mortar is made when empty.
    AddToMortar {
        from: String,
        mortar: String,
        mass_kg: f64,
    },
    /// CER1b-2: mould `count` specimens (`<prefix>-1`, ...) from the
    /// mortar, demoulded after `demould_s`; what is left stays.
    MouldSpecimens {
        mortar: String,
        shape: chemifacta_core::lime::mortar::Shape,
        count: u32,
        demould_s: f64,
        prefix: String,
    },
    /// CER1b-2: keep the specimens in room air, a moist cabinet, sealed or
    /// under water, and let `days` pass (every specimen cures where it is).
    CureSpecimens {
        specimens: Vec<String>,
        curing: chemifacta_core::lime::mortar::Curing,
        days: f64,
    },
    /// CER1b-2: look at a burnt lot, a slaked lime or a specimen.
    ObserveLime {
        lot: String,
    },
    /// CER1b-2: break a specimen in tension or compression; the indicator
    /// shows the front on the broken face.
    TestStrength {
        specimen: String,
        mode: chemifacta_core::lime::strength::StrengthMode,
    },
    /// FAT1b: weigh part of a lot (fat, soda ash, slaked lime, salt, water,
    /// lye, soap, a soap solution) into a pot, kettle, bottle or flask; mixed
    /// with what is there.
    AddToSoapPot {
        from: String,
        pot: String,
        mass_kg: f64,
    },
    /// FAT1b: stir a pot of soda ash, slaked lime and water at a temperature,
    /// let the mud settle and draw off the lye (`mud` stays empty when
    /// nothing settles).
    CausticizeLye {
        pot: String,
        lye: String,
        mud: String,
        settings: chemifacta_core::soap::causticize::CausticizeSettings,
    },
    /// FAT1b: boil the kettle (fat and lye) at a temperature for a hold.
    SaponifyKettle {
        kettle: String,
        settings: chemifacta_core::soap::kettle::SaponifySettings,
    },
    /// FAT1b: boil the kettle with `salt_kg` of salt from a stock, then rest.
    SaltOutSoap {
        kettle: String,
        salt: String,
        salt_kg: f64,
        settings: chemifacta_core::soap::kettle::SaltSettings,
    },
    /// FAT1b: take the soap out of the kettle (and the lye under a grained
    /// curd into `spent_lye`).
    TakeOutSoap {
        kettle: String,
        soap: String,
        spent_lye: String,
    },
    /// FAT1b: add `mass_kg` of a soap solution to a test bottle and shake.
    DoseSoapSolution {
        bottle: String,
        solution: String,
        mass_kg: f64,
    },
    /// FAT1b: titrate `sample_kg` of a lot (used up).
    TitrateLot {
        lot: String,
        sample_kg: f64,
        method: chemifacta_core::soap::analysis::Method,
    },
    /// FAT1b: look at a soap-bench lot.
    ObserveSoap {
        lot: String,
    },
    /// MET1b-1 laboratory retort: coal carbonized by a tabulated program;
    /// products caught as separate lots.
    CarbonizeInRetort {
        charge: String,
        coke: String,
        tar: String,
        liquor: String,
        gas: String,
        settings: chemifacta_core::metallurgy::retort::RetortSettings,
    },
    /// MET1b-1: digest a sample lot in hydrochloric acid from a finite stock.
    DigestInAcid {
        sample: String,
        acid: String,
        beaker: String,
        acid_m3: f64,
        seconds: f64,
    },
    /// MET1b-1: ignite the solids on a filter paper in a crucible (paper
    /// burnt off; iron(III) hydroxide to Fe2O3, water to the room). The
    /// crucible is cooled before weighing.
    IgnitePrecipitate {
        paper: String,
        crucible: String,
        temperature_k: f64,
        seconds: f64,
    },
    /// MET1b-1: iron mass fraction from the player's weighings only (ignited
    /// Fe2O3 and sample masses), never from the inventory.
    CalculateIronFraction {
        balance: String,
        residue_kg: f64,
        sample_kg: f64,
    },
    /// ACID2b: heat common salt with sulfuric acid to generate HCl off-gas
    /// and a salt-cake residue.
    GenerateHclGas {
        salt: String,
        salt_kg: f64,
        acid: String,
        acid_kg: f64,
        residue: String,
        off_gas: String,
        settings: chemifacta_core::fertilizer::hcl::HclGeneratorSettings,
    },
    /// ACID2b: pass an HCl gas stream through an absorbent lot (water or
    /// dilute hydrochloric acid) in a cooled absorption tower.
    AbsorbHclGas {
        gas: String,
        absorbent: String,
        absorbent_kg: f64,
        recovered_acid: String,
        residual_gas: String,
        settings: chemifacta_core::fertilizer::hcl::HclAbsorptionSettings,
    },
    /// ACID2b: mix bone ash or phosphate rock with sulfuric acid and let the
    /// mass solidify in the den into superphosphate.
    MixSuperphosphate {
        phosphate: String,
        phosphate_kg: f64,
        acid: String,
        acid_kg: f64,
        product: String,
    },
    /// ACID2b: cure a superphosphate lot for `days`.
    CureSuperphosphate {
        lot: String,
        days: f64,
    },
    /// ACID2b: weigh part of an ammonia liquor or mother liquor lot into
    /// another ammonia feed container to recycle mother liquor.
    CombineAmmoniaFeeds {
        from: String,
        into: String,
        mass_kg: f64,
    },
    /// ACID2b: neutralize ammonia liquor (or mother liquor) with sulfuric
    /// acid, evaporate water and crystallize ammonium sulfate, separating the
    /// crystals from the mother liquor.
    CrystallizeAmmoniumSulfate {
        liquor: String,
        liquor_kg: f64,
        acid: String,
        acid_kg: f64,
        crystals: String,
        mother_liquor: String,
        settings: chemifacta_core::fertilizer::ammonium_sulfate::AmmoniumSulfateSettings,
    },
    /// ACID2b: extract or digest a phosphate/fertilizer sample for
    /// gravimetric phosphorus determination (water-soluble, citrate-soluble
    /// or total acid digestion).
    ExtractPhosphorus {
        sample: String,
        sample_kg: f64,
        extract: String,
        mode: chemifacta_core::fertilizer::analysis::ExtractionMode,
    },
    /// ACID2b: precipitate dissolved phosphate from an analytical extract
    /// with magnesia mixture as `MgNH4PO4·6H2O`.
    PrecipitatePhosphorus {
        extract: String,
        precipitate: String,
        magnesia_mg_mol: f64,
        ammonia_nh3_mol: f64,
    },
    /// ACID2b: ignite a `MgNH4PO4·6H2O` precipitate in a crucible above
    /// 873.15 K to anhydrous `Mg2P2O7`.
    IgnitePyrophosphate {
        precipitate: String,
        ignited: String,
        temperature_k: f64,
    },
    /// ACID2b: calculate P2O5 (or elemental P) mass fraction solely from the
    /// weighed `Mg2P2O7` and sample masses read on the balance.
    CalculatePhosphorusFraction {
        pyrophosphate_kg: f64,
        sample_kg: f64,
        as_p2o5: bool,
    },
    /// ACID2b: titrate an acid, superphosphate (free acid) or mother-liquor
    /// sample with standardized NaOH.
    TitrateFertilizerAcid {
        lot: String,
        sample_kg: f64,
    },
    /// ACID2d-2: quantitative lime distillation of ammonia/ammonium into
    /// standardized sulfuric acid followed by NaOH back-titration.
    AssayAmmonia {
        lot: String,
        sample_kg: f64,
    },
    /// ACID2b: observe the physical state, fuming or odour of a lot on the
    /// acid and fertilizer bench (no composition).
    ObserveFertilizer {
        lot: String,
    },
    /// ELEC1b: dissolve crystalline sulfate salt in water/electrolyte lot.
    PrepareElectroSolution {
        solvent: String,
        solvent_kg: f64,
        salt: String,
        salt_kg: f64,
        into: String,
    },
    /// ELEC1b: assemble a Daniell cell (`Zn | ZnSO4 || CuSO4 | Cu`).
    AssembleDaniellCell {
        id: String,
        zinc_stock: String,
        zinc_kg: f64,
        copper_stock: String,
        copper_kg: f64,
        anolyte_stock: String,
        anolyte_kg: f64,
        catholyte_stock: String,
        catholyte_kg: f64,
        area_m2: f64,
        gap_m: f64,
        diaphragm_ohm: f64,
        thermal_mode: chemifacta_core::electro::cell::ThermalMode,
    },
    /// ELEC1b: assemble an aqueous electrolysis or copper deposition cell.
    AssembleElectrolysisCell {
        id: String,
        anode_stock: String,
        anode_kg: f64,
        cathode_stock: String,
        cathode_kg: f64,
        bath_stock: String,
        bath_kg: f64,
        area_m2: f64,
        gap_m: f64,
        stirred: bool,
        thermal_mode: chemifacta_core::electro::cell::ThermalMode,
    },
    /// ELEC1b: measure open-circuit voltage of one Daniell cell or series/parallel bank.
    MeasureOpenCircuitVoltage {
        strings: Vec<Vec<String>>,
        wiring_ohm: f64,
    },
    /// ELEC1b: discharge a Daniell battery bank across a resistor or constant current.
    DischargeDaniellBattery {
        strings: Vec<Vec<String>>,
        wiring_ohm: f64,
        load_mode: chemifacta_core::electro::cell::BatteryLoadMode,
        duration_s: f64,
    },
    /// ELEC1b: drive an electrolysis cell from a series/parallel Daniell bank.
    ElectrolyzeWithBattery {
        cell: String,
        strings: Vec<Vec<String>>,
        wiring_ohm: f64,
        duration_s: f64,
        h2_collector: Option<String>,
        o2_collector: Option<String>,
    },
    /// ELEC1b: drive an electrolysis cell with constant current or voltage supply.
    ElectrolyzeWithPowerSupply {
        cell: String,
        drive: chemifacta_core::electro::cell::ElectrolysisDriveMode,
        duration_s: f64,
        h2_collector: Option<String>,
        o2_collector: Option<String>,
    },
    /// ELEC1b: weigh the anode or cathode plate inside an assembled cell.
    WeighElectroElectrode {
        cell: String,
        side: crate::electro::ElectrodeSide,
    },
    /// ELEC1b: measure dry or wet gas volume of a collected electrolytic gas lot.
    MeasureElectroGasVolume {
        gas_lot: String,
        wet_over_water: bool,
    },
    /// ELEC1b: disassemble an electrochemical cell back into bench lots.
    DisassembleElectroCell {
        cell: String,
        anode_out: String,
        cathode_out: String,
        anolyte_out: String,
        catholyte_out: Option<String>,
    },
    /// ELEC1b: qualitatively observe an electrochemistry lot or live cell.
    ObserveElectro {
        target: String,
    },
    /// ORG1c: weigh part of an organic lot (a spirit, a distillate) into a
    /// flask; only spirits are mixed.
    PourOrganic {
        from: String,
        to: String,
        mass_kg: f64,
    },
    /// ORG1c 「分留する」: take `charge_kg` of the coal tar of a retort tar
    /// vessel and distil it into the measured works cuts; one receiver for
    /// each cut temperature, the rest to `residue`.
    DistillCoalTar {
        source: String,
        charge_kg: f64,
        receivers: Vec<String>,
        residue: String,
        settings: chemifacta_core::organic_still::tar::TarStillSettings,
    },
    /// ORG1c 「分留する」: distil a flask of ethanol and water by
    /// still-head temperature.
    DistillSpirit {
        charge: String,
        receivers: Vec<String>,
        residue: String,
        settings: chemifacta_core::organic_still::binary::BinaryStillSettings,
    },
    /// ORG1c: boil a spirit at total reflux and draw a head sample; the
    /// pot stays in `charge`.
    SampleAtTotalReflux {
        charge: String,
        sample: String,
        settings: chemifacta_core::organic_still::binary::RefluxSettings,
    },
    /// ORG1c: strength of a spirit by specific gravity (a hydrometer).
    MeasureSpiritStrength {
        lot: String,
    },
    /// ORG1c: theoretical stages from the player's pot and head-sample
    /// strength readings, never from the inventory.
    CalculateStillStages {
        pot_fraction: f64,
        distillate_fraction: f64,
    },
    /// ORG1c: look at a lot on the organic bench.
    ObserveOrganic {
        lot: String,
    },
    /// PET1c: bring crude oil, oil shale or cannel coal, or sulphuric acid
    /// into an empty container.
    ReceivePetroleum {
        to: String,
        sample: Box<chemifacta_core::petroleum_refining::PetroleumSample>,
    },
    /// PET1c: pour oil, or a chemical onto the same chemical.
    PourPetroleum {
        from: String,
        to: String,
        mass_kg: f64,
    },
    /// PET1c: weigh an oil lot, rock or spent shale.
    WeighPetroleum {
        lot: String,
    },
    /// PET1c 「乾留する」: retort `charge_kg` of rock, blowing in steam from
    /// the water container.
    RetortShale {
        rock: String,
        charge_kg: f64,
        water: String,
        oil_to: String,
        liquor_to: String,
        spent_to: String,
    },
    /// PET1c 「分留する」: distil `charge_kg` of an oil; `cuts` are the upper
    /// rows of the yield table for each receiver, the rest stays as
    /// `residue`.
    DistillPetroleum {
        source: String,
        charge_kg: f64,
        cuts: Vec<chemifacta_core::petroleum_refining::Cut>,
        receivers: Vec<String>,
        residue: String,
        /// PET1e 「ゆっくり蒸留する（分解）」. Omitted when not.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        slow: bool,
    },
    /// PET1c: treat a distillate with sulphuric acid; the sludge goes to
    /// `sludge_to`.
    WashOilAcid {
        oil: String,
        acid: String,
        acid_kg: f64,
        sludge_to: String,
    },
    /// PET1c: neutralize an acid-treated oil with caustic soda wash; the
    /// spent wash goes to `spent_to`.
    WashOilSoda {
        oil: String,
        soda: String,
        soda_kg: f64,
        spent_to: String,
    },
    /// PET1c: chill heavy oil a week and press out its paraffin.
    PressParaffin {
        oil: String,
        temperature_k: f64,
        wax_to: String,
        oil_to: String,
    },
    /// PET1c: burning point of a lamp oil on the fire tester (a sample is
    /// burnt).
    FireTestOil {
        oil: String,
    },
    /// PET1c: specific gravity of an oil by the hydrometer.
    MeasureOilGravity {
        lot: String,
    },
    /// PET1c: look at an oil, a chemical or rock.
    ObservePetroleum {
        lot: String,
    },
    /// POLY1b: pour a liquid or powder onto more of itself or into an empty
    /// container, or cut a piece of rubber into an empty one.
    PourRubber {
        from: String,
        to: String,
        mass_kg: f64,
    },
    /// POLY1b: weigh a lot on the rubber bench.
    WeighRubber {
        lot: String,
    },
    /// POLY1b: coagulate latex with acetic acid; wash and dry the rubber.
    CoagulateLatex {
        latex: String,
        latex_kg: f64,
        acid: String,
        acid_kg: f64,
        rubber_to: String,
        serum_to: String,
    },
    /// POLY1b: mill sulphur into raw rubber.
    MillSulphur {
        rubber: String,
        rubber_kg: f64,
        sulphur: String,
        sulphur_kg: f64,
        to: String,
    },
    /// POLY1b 「加硫する」: cure a whole mix in the digester.
    CureRubber {
        mix: String,
        temperature_k: f64,
        minutes: f64,
    },
    /// POLY1b: determine the combined sulphur (acetone extraction, Carius);
    /// the extract goes to `extract_to`, the sample is destroyed.
    AssayCombinedSulphur {
        lot: String,
        sample_kg: f64,
        extract_to: String,
    },
    /// POLY1b: how a piece swells in benzene.
    SwellRubber {
        lot: String,
    },
    /// POLY1b: how a piece stretches in the hand.
    StretchRubber {
        lot: String,
    },
    /// POLY1b: look at a lot on the rubber bench.
    ObserveRubber {
        lot: String,
    },
    /// POLY1c: resin & wood-distillation bench operations.
    PourResin {
        from: String,
        to: String,
        mass_kg: f64,
    },
    WeighResin {
        lot: String,
    },
    DistillWoodResin {
        wood: String,
        wood_kg: f64,
        temperature_k: f64,
        charcoal_to: String,
        pyroligneous_to: String,
        tar_to: String,
        gas_to: String,
    },
    OxidizeMethanolResin {
        methanol: String,
        methanol_kg: f64,
        oxygen: String,
        oxygen_kg: f64,
        water: String,
        water_kg: f64,
        copper_catalyst: bool,
        temperature_k: f64,
        formalin_to: String,
        offgas_to: String,
    },
    MakeHexaResin {
        formalin: String,
        formalin_kg: f64,
        ammonia: String,
        ammonia_kg: f64,
        hexa_to: String,
        liquor_to: String,
    },
    ExtractTarPhenolResin {
        oil: String,
        oil_kg: f64,
        naoh: String,
        naoh_kg: f64,
        phenoxide_to: String,
        raffinate_to: String,
    },
    AcidifyPhenoxideResin {
        phenoxide: String,
        phenoxide_kg: f64,
        acid: String,
        acid_kg: f64,
        phenol_to: String,
        liquor_to: String,
    },
    SynthesizePhenolResin {
        benzene: String,
        benzene_kg: f64,
        fusion_temperature_k: f64,
        fusion_pressure_pa: f64,
        phenol_to: String,
        byproduct_to: String,
    },
    CondensePhenolicResin {
        phenol: String,
        phenol_kg: f64,
        formalin: String,
        formalin_kg: f64,
        catalyst: chemifacta_core::resin::PfCatalyst,
        temperature_k: f64,
        resin_to: String,
        liquor_to: String,
    },
    CompoundPhenolicResin {
        resin: String,
        resin_kg: f64,
        filler: Option<String>,
        filler_kg: f64,
        hexa: Option<String>,
        hexa_kg: f64,
        to: String,
    },
    CurePhenolicResin {
        mix: String,
        temperature_k: f64,
        pressure_pa: f64,
        minutes: f64,
        offgas_to: String,
    },
    CoagulateMilkResin {
        milk: String,
        milk_kg: f64,
        coagulant: chemifacta_core::resin::MilkCoagulant,
        acid: Option<String>,
        acid_kg: f64,
        temperature_k: f64,
        casein_to: String,
        whey_to: String,
    },
    HardenCaseinResin {
        casein: String,
        casein_kg: f64,
        formalin: String,
        formalin_kg: f64,
        days: f64,
        temperature_k: f64,
        plastic_to: String,
        bath_to: String,
    },
    TestResinSolvent {
        lot: String,
        solvent: chemifacta_core::resin::view::ResinSolvent,
    },
    TestResinHeat {
        lot: String,
        temperature_k: f64,
    },
    MeasureResinPiece {
        lot: String,
    },
    ObserveResin {
        lot: String,
    },
    /// FERM1: sugar, starch and fermentation bench operations.
    PourFerm {
        from: String,
        to: String,
        mass_kg: f64,
    },
    WeighFerm {
        lot: String,
    },
    PressJuiceFerm {
        roots: String,
        root_kg: f64,
        water_kg: f64,
        juice_to: String,
        pulp_to: String,
    },
    MashMaltFerm {
        base: String,
        base_kg: f64,
        malt: String,
        malt_kg: f64,
        water_kg: f64,
        liquefy_k: f64,
        rest_k: f64,
        rest_hours: f64,
        mash_to: String,
    },
    CookAcidFerm {
        source: String,
        kg: f64,
        h2so4_kg: f64,
        water_kg: f64,
        temperature_k: f64,
        hours: f64,
        caco3_kg: f64,
        mash_to: String,
        sludge_to: Option<String>,
        gas_to: Option<String>,
    },
    FermentAlcoholFerm {
        must: String,
        kg: f64,
        strain: chemifacta_core::fermentation::Strain,
        temperature_k: f64,
        hours: f64,
        beer_to: String,
        gas_to: String,
    },
    FermentAceticFerm {
        liquor: String,
        kg: f64,
        strain: chemifacta_core::fermentation::AceticStrain,
        method: chemifacta_core::fermentation::AceticMethod,
        temperature_k: f64,
        hours: f64,
        vinegar_to: String,
        gas_to: String,
    },
    StripBeerFerm {
        beer: String,
        kg: f64,
        spirit_to: String,
        stillage_to: String,
    },
    TestFerm {
        lot: String,
        test: chemifacta_core::fermentation::view::Test,
    },
    ObserveFerm {
        lot: String,
    },
    /// FERM2: medicinal-chemicals bench operations.
    PourPharma {
        from: String,
        to: String,
        mass_kg: f64,
    },
    WeighPharma {
        lot: String,
    },
    CarboxylatePharma {
        phenol: String,
        phenol_kg: f64,
        naoh_kg: f64,
        route: chemifacta_core::pharma::process::Route,
        temperature_k: f64,
        pressure_pa: f64,
        hours: f64,
        cake_to: String,
        distillate_to: String,
    },
    AcidifyPharma {
        cake: String,
        cake_kg: f64,
        acid: chemifacta_core::pharma::process::Acid,
        acid_kg: f64,
        water_kg: f64,
        temperature_k: f64,
        crystals_to: String,
        liquor_to: String,
    },
    RecrystallisePharma {
        crude: String,
        crude_kg: f64,
        solvent: chemifacta_core::pharma::process::Solvent,
        solvent_kg: f64,
        hot_k: f64,
        cool_k: f64,
        hours: f64,
        crystals_to: String,
        liquor_to: String,
        residue_to: Option<String>,
    },
    DryPharma {
        wet: String,
        temperature_k: f64,
        hours: f64,
        dried_to: String,
        vapour_to: Option<String>,
    },
    AcetylateAnilinePharma {
        aniline: String,
        aniline_kg: f64,
        acetic: String,
        acetic_kg: f64,
        temperature_k: f64,
        hours: f64,
        open: bool,
        crude_to: String,
        vapour_to: Option<String>,
    },
    AcetylateSalicylicPharma {
        acid: String,
        acid_kg: f64,
        anhydride: String,
        anhydride_kg: f64,
        catalyst_kg: f64,
        iron_vessel: bool,
        temperature_k: f64,
        hours: f64,
        mix_to: String,
        vapour_to: Option<String>,
    },
    DrownPharma {
        mix: String,
        mix_kg: f64,
        water_kg: f64,
        temperature_k: f64,
        crystals_to: String,
        liquor_to: String,
    },
    EsterifyPharma {
        acid: String,
        acid_kg: f64,
        methanol: String,
        methanol_kg: f64,
        catalyst_kg: f64,
        temperature_k: f64,
        hours: f64,
        mix_to: String,
    },
    EtherPharma {
        alcohol: String,
        alcohol_kg: f64,
        acid_kg: f64,
        temperature_k: f64,
        hours: f64,
        crude_to: String,
        pot_to: String,
        vapour_to: Option<String>,
    },
    ChloroformPharma {
        substrate: String,
        substrate_kg: f64,
        powder: String,
        powder_kg: f64,
        water_kg: f64,
        temperature_k: f64,
        hours: f64,
        crude_to: String,
        residue_to: String,
        vapour_to: Option<String>,
    },
    RectifyPharma {
        crude: String,
        crude_kg: f64,
        low_k: f64,
        high_k: f64,
        main_to: String,
        forerun_to: Option<String>,
        pot_to: Option<String>,
        vapour_to: Option<String>,
    },
    TestPharma {
        lot: String,
        test: chemifacta_core::pharma::view::Test,
    },
    ObservePharma {
        lot: String,
    },
    /// FERM2-2: sugar refinery and bicarbonate bench operations.
    PourFood {
        from: String,
        to: String,
        mass_kg: f64,
    },
    WeighFood {
        lot: String,
    },
    MeltFood {
        sugar: String,
        sugar_kg: f64,
        water_kg: f64,
        temperature_k: f64,
        liquor_to: String,
    },
    DefecateFood {
        juice: String,
        juice_kg: f64,
        lime: String,
        lime_kg: f64,
        temperature_k: f64,
        hours: f64,
        limed_to: String,
    },
    CarbonateFood {
        limed: String,
        limed_kg: f64,
        gas: chemifacta_core::food::sugar::Gas,
        gas_kg: f64,
        temperature_k: f64,
        hours: f64,
        liquor_to: String,
        scum_to: String,
        gas_to: Option<String>,
    },
    EvaporateFood {
        liquor: String,
        liquor_kg: f64,
        target_brix: f64,
        temperature_k: f64,
        hours: f64,
        syrup_to: String,
        scale_to: Option<String>,
        vapour_to: Option<String>,
    },
    FilterCharFood {
        liquor: String,
        liquor_kg: f64,
        bed: String,
        bed_kg: f64,
        liquor_k: f64,
        bed_k: f64,
        hours: f64,
        filtrate_to: String,
        spent_to: String,
        gas_to: Option<String>,
    },
    SweetenOffFood {
        bed: String,
        bed_kg: f64,
        water_kg: f64,
        temperature_k: f64,
        bed_to: String,
        sweet_to: String,
    },
    RevivifyFood {
        bed: String,
        bed_kg: f64,
        kiln_k: f64,
        hours: f64,
        air_kg: f64,
        revived_to: String,
        gas_to: Option<String>,
    },
    CrystalliseFood {
        liquor: String,
        liquor_kg: f64,
        water_fraction: f64,
        pan_k: f64,
        cool_k: f64,
        hours: f64,
        wash_kg: f64,
        crystals_to: String,
        syrup_to: String,
        vapour_to: Option<String>,
    },
    DryFood {
        wet: String,
        wet_kg: f64,
        temperature_k: f64,
        hours: f64,
        dried_to: String,
        vapour_to: Option<String>,
    },
    TestFood {
        lot: String,
        test: chemifacta_core::food::view::Test,
    },
    ObserveFood {
        lot: String,
    },
    /// POLY1d: regenerated-cellulose, pulping & CS2 bench operations.
    PourCellulose {
        from: String,
        to: String,
        mass_kg: f64,
    },
    WeighCellulose {
        lot: String,
    },
    MakeCs2Cellulose {
        charcoal: String,
        charcoal_kg: f64,
        sulfur_kg: f64,
        route: chemifacta_core::cellulose::Cs2Route,
        temperature_k: f64,
        cs2_to: String,
        residue_to: String,
    },
    CookPulpCellulose {
        wood: String,
        wood_kg: f64,
        method: chemifacta_core::cellulose::PulpMethod,
        primary_reagent_kg: f64,
        limestone_kg: f64,
        water_kg: f64,
        temperature_k: f64,
        hours: f64,
        pulp_to: String,
        liquor_to: String,
        offgas_to: Option<String>,
    },
    PurifyPulpCellulose {
        pulp: String,
        pulp_kg: f64,
        bleach_powder_kg: f64,
        naoh_kg: f64,
        water_kg: f64,
        purified_to: String,
        effluent_to: String,
    },
    SteepAgeCellulose {
        pulp: String,
        pulp_kg: f64,
        naoh_wt_pct: f64,
        steep_liquor_kg: f64,
        aging_temp_k: f64,
        aging_hours: f64,
        alkali_to: String,
        press_to: String,
    },
    XanthateCellulose {
        alkali: String,
        crumb_kg: f64,
        cs2: Option<String>,
        cs2_kg: f64,
        temperature_k: f64,
        xanthate_to: String,
    },
    DissolveRipenCellulose {
        xanthate: String,
        xanthate_kg: f64,
        naoh_kg: f64,
        water_kg: f64,
        ripening_temp_k: f64,
        ripening_hours: f64,
        viscose_to: String,
    },
    SpinViscoseRayonCellulose {
        viscose: String,
        viscose_kg: f64,
        bath: chemifacta_core::cellulose::SpinningBathSpec,
        stretch_pct: f64,
        desulfur_na2s_kg: f64,
        rayon_to: String,
        offgas_to: String,
        spent_bath_to: String,
    },
    CastCellophaneCellulose {
        viscose: String,
        viscose_kg: f64,
        bath: chemifacta_core::cellulose::SpinningBathSpec,
        glycerin_bath_wt_pct: f64,
        desulfur_na2s_kg: f64,
        film_to: String,
        offgas_to: String,
        spent_bath_to: String,
    },
    PrepareCuprammoniumCellulose {
        pulp: String,
        pulp_kg: f64,
        cuoh2_kg: f64,
        nh3_aq_kg: f64,
        nh3_wt_pct: f64,
        dope_to: String,
    },
    SpinCuprammoniumCellulose {
        cuoxam: String,
        dope_kg: f64,
        h2so4_bath_kg: f64,
        wash_water_kg: f64,
        stretch_factor: f64,
        extra_recovery_vats: bool,
        wash_temp_k: f64,
        rayon_to: String,
        recovery_to: String,
        effluent_to: String,
    },
    MeasureCellulose {
        lot: String,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        wet: bool,
    },
    TestCelluloseIdentification {
        lot: String,
        method: chemifacta_core::cellulose::view::IdentificationMethod,
    },
    ObserveCellulose {
        lot: String,
    },
    /// ORG1d: cut a sample of `mass_kg` from the bench's stock cloth.
    CutCloth {
        fibre: chemifacta_core::dyeing::Fibre,
        to: String,
        mass_kg: f64,
    },
    /// ORG1d: oil a cotton sample (Turkey red's repeated oil emulsions).
    OilCloth {
        cloth: String,
        spent: String,
    },
    /// ORG1d: mordant a cloth; shares on weight of fibre. The spent bath
    /// stays in `spent`, the rinse goes to the waste.
    MordantCloth {
        cloth: String,
        mordant: chemifacta_core::dyeing::Mordant,
        mordant_owf: f64,
        tartar_owf: f64,
        spent: String,
    },
    /// ORG1d: dye a cloth by its recipe; `dye_owf` is the dyestuff as bought
    /// and `lime_share` is on the recipe's base (cloth or dyestuff).
    DyeCloth {
        cloth: String,
        dyestuff: chemifacta_core::dyeing::Dyestuff,
        dye_owf: f64,
        lime_share: f64,
        low_temperature: bool,
        spent: String,
    },
    /// ORG1d: brighten, soap or clear a dyed cloth as its recipe says.
    SoapCloth {
        cloth: String,
        spent: String,
    },
    /// ORG1d: a test piece behind a south window for 1, 2 or 4 weeks.
    TestLightFastness {
        cloth: String,
        piece: String,
        piece_kg: f64,
        weeks: u32,
    },
    /// ORG1d: a test piece scoured with white wool and cotton.
    TestWashingFastness {
        cloth: String,
        piece: String,
        piece_kg: f64,
    },
    /// ORG1d: a test piece rubbed on white calico.
    TestRubbingFastness {
        cloth: String,
        piece: String,
        piece_kg: f64,
    },
    /// ORG1d: look at a cloth or a bath of the dyeing bench.
    ObserveDye {
        target: String,
    },
    /// ORG1f: 20 % alizarin paste from an alizarin works joins the dyeing
    /// bench's paste stock.
    ReceiveDyePaste {
        alizarin_mol: f64,
        water_mol: f64,
    },
    /// ELEC2b: make brine from water (or brine) and solid salt.
    PrepareSaltBrine {
        solvent: String,
        solvent_kg: f64,
        salt: String,
        salt_kg: f64,
        into: String,
    },
    /// ELEC2b: charge the diaphragm salt cell. `box_salt_kg` of solid salt
    /// from `box_salt` goes into the anode box (none when 0).
    AssembleDiaphragmCell {
        cell: String,
        anode: String,
        anode_kg: f64,
        cathode: String,
        cathode_kg: f64,
        catholyte: String,
        catholyte_kg: f64,
        anolyte: String,
        anolyte_kg: f64,
        box_salt: String,
        box_salt_kg: f64,
    },
    /// ELEC2b: pass current from the bench supply through the salt cell held
    /// at a temperature; the anode gas is always collected.
    RunDiaphragmCell {
        cell: String,
        current_a: f64,
        duration_s: f64,
        temperature_k: f64,
        anode_gas: String,
        cathode_gas: Option<String>,
    },
    /// ELEC2b: absorb a sample of a cell gas in a burette.
    AnalyseCellGas {
        gas_lot: String,
    },
    /// ELEC2b: titrate a catholyte sample for caustic soda and salt.
    TitrateCatholyte {
        lot: String,
        sample_kg: f64,
    },
    /// ELEC2b: pass the gas of a holder over `lime_kg` of slaked lime or
    /// bleaching powder.
    AbsorbChlorine {
        lime: String,
        lime_kg: f64,
        gas: String,
        temperature_k: f64,
        exposure_s: f64,
        into: String,
        off_gas: String,
    },
    /// ELEC2b: available chlorine of a bleaching powder sample.
    AssayAvailableChlorine {
        lot: String,
        sample_kg: f64,
    },
    /// ELEC3b: make a refining bath from stocks (water, copper sulphate
    /// crystals, oil of vitriol, dilute hydrochloric acid), each as
    /// `(stock, kg)`.
    PrepareRefiningBath {
        parts: Vec<(String, f64)>,
        into: String,
    },
    /// ELEC3b: charge a copper refining cell with a crude copper anode, a
    /// starter sheet and a bath; `gap_m` is the distance between the plates.
    AssembleRefiningCell {
        cell: String,
        anode: String,
        anode_kg: f64,
        cathode: String,
        cathode_kg: f64,
        bath: String,
        bath_kg: f64,
        gap_m: f64,
    },
    /// ELEC3b: pass current from the bench supply through the refining cell
    /// held at a temperature.
    RunRefiningCell {
        cell: String,
        current_a: f64,
        duration_s: f64,
        temperature_k: f64,
    },
    /// ELEC3b: analyse a bath sample for copper, free acid, arsenic, nickel,
    /// iron and chloride.
    AssayRefiningBath {
        lot: String,
        sample_kg: f64,
    },
    /// ELEC3b: analyse a solid sample (anode, cathode or slime).
    AssayRefiningSolid {
        lot: String,
        sample_kg: f64,
    },
    /// ADV1b: make the acid of a lead-acid cell from stocks (water, oil of
    /// vitriol), each as `(stock, kg)`.
    PrepareAccumulatorAcid {
        parts: Vec<(String, f64)>,
        into: String,
    },
    /// ADV1b: paste a lead grid with litharge into a plate for a Faure cell.
    PastePlate {
        grid: String,
        grid_kg: f64,
        litharge: String,
        litharge_kg: f64,
        into: String,
    },
    /// ADV1b: charge a lead-acid cell with a negative plate, a positive plate
    /// (lead sheets or pasted plates) and acid; `gap_m` is the distance between
    /// the plates.
    AssembleAccumulator {
        cell: String,
        negative: String,
        negative_kg: f64,
        positive: String,
        positive_kg: f64,
        acid: String,
        acid_kg: f64,
        gap_m: f64,
    },
    /// ADV1b: pass a set current through the lead-acid cell, charging or
    /// discharging, held at a temperature; the run ends early at `cutoff_v`
    /// (a floor on discharge, a ceiling on charge) if one is given.
    RunAccumulator {
        cell: String,
        direction: chemifacta_core::electro::lead_acid::Direction,
        current_a: f64,
        duration_s: f64,
        temperature_k: f64,
        cutoff_v: Option<f64>,
    },
    /// ADV1b: read the hydrometer in an acid (lot) or in a lead-acid cell.
    ReadAccumulatorHydrometer {
        target: String,
    },
    /// ADV1b: titrate a sample of acid for its sulphuric acid share.
    AssayAccumulatorAcid {
        lot: String,
        sample_kg: f64,
    },
    /// ADV1f: the liquid of a dry cell from water, sal ammoniac and zinc
    /// chloride, each as `(stock, kg)`.
    PrepareDryCellElectrolyte {
        parts: Vec<(String, f64)>,
        into: String,
    },
    /// ADV1f: pack a zinc can with manganese ore, carbon and the liquid.
    AssembleDryCell {
        id: String,
        zinc: (String, f64),
        ore: (String, f64),
        carbon: (String, f64),
        electrolyte: (String, f64),
    },
    /// ADV1f: close the cell on a resistance (`None`: leave it on open
    /// circuit) for a time, with an optional cut-off voltage.
    RunDryCell {
        cell: String,
        load_ohm: Option<f64>,
        duration_s: f64,
        temperature_k: f64,
        cutoff_v: Option<f64>,
    },
    /// ADV1f: the manganese dioxide and the iron of an ore or a mix.
    AssayManganeseOre {
        lot: String,
        sample_kg: f64,
    },
    /// ADV1f-2: roast a nickel sulfide ore; `air_ratio` is the oxygen over what burns its
    /// pyrite.
    RoastNickelOre {
        lot: String,
        mass_kg: f64,
        temperature_k: f64,
        air_ratio: f64,
        hold_s: f64,
        into: String,
    },
    /// ADV1f-2: smelt a roasted ore with fluxes and charcoal, each as `(stock, kg)`, to a
    /// coarse matte and a slag.
    SmeltNickelMatte {
        calcine: (String, f64),
        fluxes: Vec<(String, f64)>,
        hold_s: f64,
        matte_out: String,
        slag_out: String,
    },
    /// ADV1f-2: the oxidising fusion of a coarse matte with silica.
    RefineNickelMatte {
        matte: (String, f64),
        fluxes: Vec<(String, f64)>,
        into: String,
        slag_out: String,
    },
    /// ADV1f-2: dead roast the refined matte to the oxide; `air_ratio` is the oxygen over
    /// what burns all its sulfides.
    DeadRoastNickelMatte {
        lot: String,
        mass_kg: f64,
        temperature_k: f64,
        air_ratio: f64,
        hold_s: f64,
        into: String,
    },
    /// ADV1f-2: reduce nickel oxide with charcoal.
    ReduceNickelOxide {
        oxide: (String, f64),
        charcoal: (String, f64),
        temperature_k: f64,
        hold_s: f64,
        into: String,
    },
    /// ADV1f-2: dissolve nickel oxide in dilute sulfuric acid.
    DissolveNickelOxide {
        oxide: (String, f64),
        acid: (String, f64),
        into: String,
        residue_out: String,
    },
    /// ADV1f-2: throw the nickel down with caustic soda, filter and wash.
    PrecipitateNickelHydroxide {
        liquor: (String, f64),
        soda: (String, f64),
        into: String,
        filtrate_out: String,
    },
    /// ADV1f-2: fill a nickel-iron cell.
    AssembleNickelIronCell {
        id: String,
        hydroxide: (String, f64),
        conductor: (String, f64),
        iron: (String, f64),
        electrolyte: (String, f64),
    },
    /// ADV1f-2: charge or discharge the cell at a set current, with an optional voltage
    /// limit.
    RunNickelIronCell {
        cell: String,
        direction: chemifacta_core::electro::nickel_iron::NickelIronDirection,
        current_a: f64,
        duration_s: f64,
        temperature_k: f64,
        limit_v: Option<f64>,
    },
    /// ADV1f-2: the nickel, iron and sulfur of a sample.
    AssayNickelSample {
        lot: String,
        sample_kg: f64,
    },
    /// ELEC4b: mix the bath of an aluminium cell from stocks (cryolite, aluminium
    /// fluoride, fluorspar, alumina), each as `(stock, kg)`.
    PrepareSmelterBath {
        parts: Vec<(String, f64)>,
        into: String,
    },
    /// ELEC4b: set up an aluminium cell with a bath and a carbon anode; `gap_m` is
    /// the distance from the anode to the metal.
    AssembleSmelter {
        cell: String,
        bath: String,
        bath_kg: f64,
        anode: String,
        anode_kg: f64,
        gap_m: f64,
    },
    /// ELEC4b: heat the cell with the furnace (at full power) until it reaches `target_k`.
    HeatSmelter {
        cell: String,
        target_k: f64,
    },
    /// ELEC4b: pass a set current through the aluminium cell for `duration_s`, with
    /// the furnace giving `furnace_w` (0 A holds or lets the cell cool).
    RunSmelter {
        cell: String,
        current_a: f64,
        duration_s: f64,
        furnace_w: f64,
    },
    /// ELEC4b: feed a stock (or a bath) into the cell's bath.
    FeedSmelter {
        cell: String,
        lot: String,
        lot_kg: f64,
    },
    /// ELEC4b: tap the metal pad of the cell into a container.
    TapSmelterMetal {
        cell: String,
        into: String,
    },
    /// ELEC4b: take a sample of the bath out of the cell, cooled.
    SampleSmelterBath {
        cell: String,
        sample_kg: f64,
        into: String,
    },
    /// ELEC4b: assay a sample of bath for its alumina and its cryolite ratio.
    AssaySmelterBath {
        lot: String,
        sample_kg: f64,
    },
    /// ELEC4d: make up a caustic liquor from a caustic soda solution and water.
    PrepareBayerLiquor {
        caustic: String,
        caustic_kg: f64,
        water: String,
        water_kg: f64,
        into: String,
    },
    /// ELEC4d: digest bauxite in a liquor in the autoclave.
    DigestBauxite {
        ore: String,
        ore_kg: f64,
        liquor: String,
        liquor_kg: f64,
        temperature_k: f64,
        duration_s: f64,
        liquor_into: String,
        residue_into: String,
    },
    /// ELEC4d: separate the residue from its liquor and wash it `stages` times.
    WashRedMud {
        liquor: String,
        residue: String,
        stages: u8,
        liquor_into: String,
        mud_into: String,
    },
    /// ELEC4d: cool a liquor, with seed or without, and let the hydrate grow.
    PrecipitateHydrate {
        liquor: String,
        liquor_kg: f64,
        seed: Option<(String, f64)>,
        temperature_k: f64,
        duration_s: f64,
        liquor_into: String,
        hydrate_into: String,
    },
    /// ELEC4d: burn the hydrate.
    CalcineHydrate {
        lot: String,
        lot_kg: f64,
        temperature_k: f64,
        duration_s: f64,
        into: String,
    },
    /// ELEC4d: assay a solid for alumina, reactive silica and iron oxide.
    AssayBayerSolid {
        lot: String,
        sample_kg: f64,
    },
    /// ELEC4d: assay a liquor for its caustic and Al/Na.
    AssayBayerLiquor {
        lot: String,
        sample_kg: f64,
    },
    /// ELEC4e: calcine a raw coke.
    CalcineCoke {
        lot: String,
        lot_kg: f64,
        temperature_k: f64,
        duration_s: f64,
        into: String,
    },
    /// ELEC4e: knead calcined coke with pitch and press a block.
    MixAnodePaste {
        filler: String,
        filler_kg: f64,
        pitch: String,
        pitch_kg: f64,
        into: String,
    },
    /// ELEC4e: bake a block.
    BakeAnode {
        lot: String,
        temperature_k: f64,
        duration_s: f64,
        into: String,
    },
    /// ELEC4e: assay a coke or a block for ash, sulfur and volatiles.
    AssayAnodeCarbon {
        lot: String,
        sample_kg: f64,
    },
    /// ELEC4e: fluorspar and sulphuric acid in the lead retort, the vapour into water.
    MakeHydrofluoricAcid {
        spar: String,
        spar_kg: f64,
        acid: String,
        acid_kg: f64,
        water: String,
        water_kg: f64,
        temperature_k: f64,
        duration_s: f64,
        acid_into: String,
        residue_into: String,
    },
    /// ELEC4e: cryolite from alumina and soda ash in hydrofluoric acid.
    PrecipitateCryolite {
        acid: String,
        acid_kg: f64,
        alumina: String,
        alumina_kg: f64,
        soda: String,
        soda_kg: f64,
        cryolite_into: String,
        liquor_into: String,
    },
    /// ELEC4e: the retort's hydrogen fluoride over hot alumina (temperature and time of the tube).
    FluorinateAlumina {
        spar: String,
        spar_kg: f64,
        acid: String,
        acid_kg: f64,
        alumina: String,
        alumina_kg: f64,
        temperature_k: f64,
        duration_s: f64,
        solid_into: String,
        residue_into: String,
    },
    /// ELEC4e: assay a fluoride powder.
    AssayFluorideSolid {
        lot: String,
        sample_kg: f64,
    },
    /// ELEC4e: titrate a hydrofluoric acid.
    AssayHydrofluoricAcid {
        lot: String,
        sample_kg: f64,
    },
    /// NUC1b.1: set up a detector on the radiation bench (it was bought or built
    /// elsewhere; no research flag is involved).
    InstallNuclearDetector {
        instrument: String,
    },
    /// NUC1b.1: take `mol` of a stock (natural uranium or thorium, as an ore of
    /// the given age: the decay products have grown in) as a sample.
    ReceiveNuclearSample {
        into: String,
        stock: crate::nuclear::NuclearStock,
        mol: f64,
        age_years: f64,
    },
    /// NUC1b.1: precipitate and filter: `fractions[element]` of the sample goes to
    /// the precipitate, the rest to the liquid. The sample is used up.
    SeparateNuclearSample {
        sample: String,
        precipitate: String,
        liquid: String,
        fractions: Vec<(String, f64)>,
    },
    /// NUC1b.1: let the samples stand for `seconds`.
    WaitNuclear {
        seconds: f64,
    },
    /// NUC1b.1: count with nothing in front of the detector.
    MeasureNuclearBackground {
        instrument: String,
        setup: chemifacta_core::nuclear::measure::Setup,
        seconds: f64,
    },
    /// NUC1b.1: count a sample.
    MeasureNuclearSample {
        instrument: String,
        sample: String,
        setup: chemifacta_core::nuclear::measure::Setup,
        seconds: f64,
    },
    /// NUC1b.1: net reading from the player's own gross and background readings.
    CalculateNuclearNet {
        instrument: String,
        gross: f64,
        gross_sigma: f64,
        background: f64,
        background_sigma: f64,
    },
    /// NUC1b.1: half-life from the player's own readings `(time_s, rate, sigma)`;
    /// with a constant part when `with_floor`.
    FitNuclearHalfLife {
        instrument: String,
        points: Vec<(f64, f64, f64)>,
        with_floor: bool,
    },
    /// NUC1d: puts an ore (or another lot with nuclides) on the radiation bench.
    ReceiveNuclearLot {
        into: String,
        lot: Box<chemifacta_core::metallurgy::lot::Lot>,
    },
    /// NUC1d: one step of the uranium and thorium ore chemistry on a lot of the
    /// bench. The lot is used up; the liquid, the solid and the gas are new
    /// lots. The reagents are taken from the bench's supply [simplification:
    /// no stock is kept for them].
    RunOreStep {
        step: chemifacta_core::nuclear::radiochem::OreStep,
        from: String,
        liquid: String,
        solid: String,
        gas: String,
    },
    /// ADV1c: pour solutions together (stocks, each `(stock, kg)`); ammonia and silver settle
    /// into the silver-ammonia complex, silver chloride settles out.
    MixPhotoSolutions {
        parts: Vec<(String, f64)>,
        into: String,
    },
    /// ADV1c: dissolve silver in nitric acid (the oxides of nitrogen go to the hood).
    DissolveSilverInAcid {
        silver: String,
        silver_kg: f64,
        acid: String,
        acid_kg: f64,
        into: String,
    },
    /// ADV1c: coat a sheet of paper or a glass plate with a salt solution and silver nitrate.
    CoatPhotoSheet {
        sheet: String,
        substrate: chemifacta_core::photo::Substrate,
        salt: String,
        salt_kg: f64,
        silver: String,
        silver_kg: f64,
    },
    /// ADV1c: expose a coated sheet to a light, with or without the step wedge.
    ExposePhotoSheet {
        sheet: String,
        light: chemifacta_core::photo::LightSource,
        duration_s: f64,
        wedge: bool,
    },
    /// ADV1c: hold a sheet in a bath (developer, fixing bath, water) at a temperature.
    ImmersePhotoSheet {
        sheet: String,
        bath: String,
        duration_s: f64,
        temperature_k: f64,
    },
    /// ADV1c: read the density of one step of a sheet with the densitometer.
    ReadPhotoDensity {
        sheet: String,
        zone: usize,
    },
    /// ADV1c: weigh a sheet with the silver in it (less the paper or glass).
    WeighPhotoSheet {
        sheet: String,
    },
    /// ADV1c: stand a clean glass plate in an ammoniacal silver solution with a reducer.
    MakeSilverMirror {
        plate: String,
        liquid: String,
        reducer: chemifacta_core::photo::Reducer,
        duration_s: f64,
        temperature_k: f64,
    },
    /// ADV1c: read the light a silver film passes and returns.
    ReadMirror {
        plate: String,
    },
    /// ADV1c: stand iron in a used bath to take the silver out.
    RecoverSilverWithIron {
        bath: String,
        iron: String,
        iron_kg: f64,
        duration_s: f64,
        temperature_k: f64,
    },
    /// ADV1f-3: chlorine and steam against hot bittern in the tower, the vapour taken up on moist
    /// iron; the spent bittern goes to `{into}-spent`, the iron liquor to `{into}-liquor`.
    StripBromine {
        bittern: String,
        bittern_kg: f64,
        chlorine: String,
        chlorine_kg: f64,
        water: String,
        steam_kg: f64,
        iron: String,
        iron_kg: f64,
        into: String,
    },
    /// ADV1f-3: throw the iron down from the liquor with potash and boil the filtrate dry; the
    /// salt goes to `{into}-salt`, the iron carbonate to `{into}-residue`.
    MakePotassiumBromide {
        liquor: String,
        potash: String,
        into: String,
    },
    /// ADV1f-3: bromine and chlorine of a sample of the bromide salt.
    AssayBromideSalt {
        lot: String,
        sample_kg: f64,
    },
    /// ADV1f-3: silver bromide in warm gelatin.
    MakeEmulsion {
        gelatin: String,
        gelatin_kg: f64,
        bromide: String,
        bromide_kg: f64,
        silver: String,
        silver_kg: f64,
        water: String,
        water_kg: f64,
        temperature_k: f64,
        into: String,
    },
    /// ADV1f-3: keep an emulsion warm (it ripens).
    RipenEmulsion {
        emulsion: String,
        temperature_k: f64,
        duration_s: f64,
    },
    /// ADV1f-3: wash the set emulsion in cold water; the washings go to `into`.
    WashEmulsion {
        emulsion: String,
        water: String,
        water_kg: f64,
        duration_s: f64,
        into: String,
    },
    /// ADV1f-3: pour emulsion on a glass plate and dry it.
    CoatDryPlate {
        plate: String,
        emulsion: String,
        emulsion_kg: f64,
    },
    /// FERM3: a step of the provisions bench (glue and gelatin, starch, preserving).
    Provision(crate::provisions::ProvisionStep),
    /// ADV1f-4: weigh a lot of the cuprous oxide bench.
    WeighCopperSample {
        lot: String,
    },
    /// Hold a copper plate in the air of a furnace and cool it in water or in the air.
    OxidizeCopperPlate {
        plate: String,
        temperature_k: f64,
        duration_s: f64,
        water_quench: bool,
    },
    /// One polishing with emery cloth; what comes off goes to `into`.
    PolishCopperPlate {
        plate: String,
        into: String,
    },
    /// Copper vitriol, Rochelle salt, lye and sugar solutions held warm. A tartrate or sugar
    /// mass of zero leaves that solution out.
    ReduceCopperSolution {
        vitriol: String,
        vitriol_kg: f64,
        rochelle: String,
        rochelle_kg: f64,
        lye: String,
        lye_kg: f64,
        sugar: String,
        sugar_kg: f64,
        temperature_k: f64,
        duration_s: f64,
        into: String,
    },
    /// Filter, wash and dry: `{into}-solid` and `{into}-filtrate`.
    FilterCopperPrecipitate {
        slurry: String,
        water: String,
        water_kg: f64,
        into: String,
    },
    /// A pinch of powder in sulphuric acid, hydrochloric acid or ammonia, then diluted with
    /// `water_kg` of water (zero: not diluted).
    TestCopperPowder {
        sample: String,
        sample_kg: f64,
        reagent: String,
        reagent_kg: f64,
        water: String,
        water_kg: f64,
        into: String,
    },
    /// A weighed powder heated in hydrogen; the boat is weighed before and after.
    ReduceCopperInHydrogen {
        sample: String,
        sample_kg: f64,
        temperature_k: f64,
        into: String,
    },
    /// ADV1d: run the electric furnace on a lot of quartz (or sand) and a lot of coke (or charcoal); the products go to
    /// `{into}-metal`, `{into}-carbide`, `{into}-residue` and `{into}-fume` (those that are not empty).
    RunElectricFurnace {
        quartz: String,
        quartz_kg: f64,
        carbon: String,
        carbon_kg: f64,
        power_w: f64,
        duration_s: f64,
        operating_k: f64,
        into: String,
    },
    /// ADV1d: dissolve a sample of the metal in lye; the hydrogen is measured and the residue weighed.
    AssaySilicon {
        sample: String,
        sample_kg: f64,
        lye: String,
        lye_kg: f64,
        duration_s: f64,
        temperature_k: f64,
        into: String,
    },
    /// ADV1d: pass hydrogen chloride or chlorine over a sample of the metal; the liquid the trap took goes to `into`, what
    /// is left in the reactor to `{into}-residue`.
    ChlorinateSilicon {
        sample: String,
        sample_kg: f64,
        reagent: String,
        reagent_kg: f64,
        reactor_k: f64,
        duration_s: f64,
        trap_k: f64,
        into: String,
    },
    /// ADV1d: rectify a chlorosilane liquid in a batch column; the cuts go to `{into}-cut1`, `{into}-cut2` … and the pot to
    /// `{into}-pot`.
    RectifyChlorosilane {
        feed: String,
        stages: usize,
        reflux_ratio: f64,
        heater_w: f64,
        condenser_k: f64,
        equilibrate_s: f64,
        head_limits_k: Vec<f64>,
        max_duration_s: f64,
        into: String,
    },
    /// ADV1d: the chloride and the boiling point of a sample of a chlorosilane liquid.
    AnalyseChlorosilane {
        lot: String,
        sample_kg: f64,
    },
    /// MET2S-1.1: the change of an electrode's mass over a refining run from
    /// the player's two weighings of it (anode: before minus after; cathode:
    /// after minus before), never from the inventory.
    CalculateElectrodeMassChange {
        balance: String,
        side: crate::electro::ElectrodeSide,
        before_kg: f64,
        after_kg: f64,
    },
    /// MET2S-1.1: the cathode current efficiency of a refining run from the
    /// weighed cathode gain and the charge passed (ammeter reading times the
    /// run's time), as a fraction of the copper Faraday's law gives.
    CalculateCurrentEfficiency {
        balance: String,
        gain_kg: f64,
        charge_c: f64,
    },
    /// MET2a: charge a stirred wet copper tank with stocks of ore, scrap iron
    /// (`solids`) and water, oil of vitriol (`liquids`), each as `(stock, kg)`.
    ChargeWetCopperTank {
        tank: String,
        solids: Vec<(String, f64)>,
        liquids: Vec<(String, f64)>,
    },
    /// MET2a: add a stock to a wet copper tank.
    AddToWetCopperTank {
        tank: String,
        stock: String,
        kg: f64,
    },
    /// MET2a: hold the tank at a temperature for a time, open to the air or not.
    RunWetCopperTank {
        tank: String,
        duration_s: f64,
        temperature_k: f64,
        aerated: bool,
    },
    /// MET2a: pour off the liquor and take out the wet solids (and the iron
    /// pieces, if `iron_into` is given); the tank is emptied.
    SeparateWetCopperTank {
        tank: String,
        liquor_into: String,
        solids_into: String,
        iron_into: Option<String>,
    },
    /// MET2a: analyse a liquor sample for copper, free acid, iron(II),
    /// iron(III) and chloride.
    AssayWetCopperLiquor {
        lot: String,
        sample_kg: f64,
    },
    /// MET2a: analyse a solid sample for copper, iron, chlorine and silicon.
    AssayWetCopperSolid {
        lot: String,
        sample_kg: f64,
    },
    /// MET2b: charge a fire-refining hearth with stocks, each `(stock, kg)`, and
    /// bring it to `temperature_k`.
    ChargeCopperHearth {
        hearth: String,
        stocks: Vec<(String, f64)>,
        temperature_k: f64,
    },
    /// MET2b: add a stock to a hearth (sand, more copper).
    AddToCopperHearth {
        hearth: String,
        stock: String,
        kg: f64,
    },
    /// MET2b: blow air through the bath (`air`) or hold it, for a time.
    BlowCopperHearth {
        hearth: String,
        duration_s: f64,
        air: bool,
    },
    /// MET2b: push a reductant (charcoal, a wood pole) into the bath.
    PoleCopperHearth {
        hearth: String,
        stock: String,
        kg: f64,
    },
    /// MET2b: skim the slag off into a lot.
    SkimCopperHearth {
        hearth: String,
        slag_into: String,
    },
    /// MET2b: dip a sample of the metal into a lot.
    SampleCopperHearth {
        hearth: String,
        into: String,
        kg: f64,
    },
    /// MET2b: cast the metal into a lot of anodes; the hearth is emptied.
    CastCopperAnode {
        hearth: String,
        anode_into: String,
    },
    /// MET2b: analyse a sample of metal, slag or charge.
    AssayCopperSample {
        lot: String,
        sample_kg: f64,
    },
    /// HP1b: wash (cool) gas with water from a water stock.
    HpWashGas {
        gas: String,
        gas_mol: f64,
        water: String,
        water_kg: f64,
        water_temperature_k: f64,
        into: String,
        water_into: String,
    },
    /// HP1b: pass gas over heated copper to burn its oxygen; water above
    /// saturation after cooling to the room goes into `water_into`.
    HpDeoxidizeGas {
        gas: String,
        gas_mol: f64,
        bed_temperature_k: f64,
        into: String,
        water_into: String,
    },
    /// HP1b: burn hydrogen with air (hydrogen in excess) and cool the gas;
    /// the water condensed goes into `water_into`.
    HpBurnHydrogen {
        hydrogen: String,
        hydrogen_mol: f64,
        air: String,
        air_mol: f64,
        cooling_temperature_k: f64,
        into: String,
        water_into: String,
    },
    /// HP1b: mix two gases held at one pressure.
    HpMixGases {
        first: String,
        first_mol: f64,
        second: String,
        second_mol: f64,
        into: String,
    },
    /// HP1b: pass gas over fresh quicklime or caustic soda from a stock.
    HpDryGas {
        gas: String,
        gas_mol: f64,
        agent: chemifacta_core::high_pressure::purification::DryingAgent,
        stock: String,
        agent_kg: f64,
        into: String,
        spent_into: String,
    },
    /// HP1b: compress gas in stages with cooling, driven by motor or steam.
    HpCompressGas {
        gas: String,
        gas_mol: f64,
        outlet_pressure_pa: f64,
        stages: u32,
        cooling_temperature_k: f64,
        drive: chemifacta_core::high_pressure::compression::Drive,
        into: String,
        water_into: String,
    },
    /// HP1b: pass gas from a cylinder through the synthesis tube at a
    /// space velocity for a time, condense ammonia in the cold receiver
    /// and let the rest down into a holder.
    HpRunSynthesisTube {
        gas: String,
        catalyst: String,
        catalyst_kg: f64,
        bed_temperature_k: f64,
        space_velocity_per_h: f64,
        duration_s: f64,
        condenser_temperature_k: f64,
        liquid_into: String,
        off_gas_into: String,
    },
    /// HP1b: absorb a gas sample's ammonia in standard sulfuric acid,
    /// back-titrate and meter the rest.
    HpTitrateAmmonia {
        gas: String,
        sample_m3: f64,
        acid_m3: f64,
    },
    /// HP1b: dry a gas sample through a weighed tube (no ammonia).
    HpMeasureGasWater {
        gas: String,
        sample_m3: f64,
    },
    /// HP1b: Hempel burette analysis of CO2, O2 and H2 (no ammonia).
    HpAnalyseGas {
        gas: String,
    },
    /// HP1f: run the water gas generator or the producer on coke from a
    /// stock; the washed gas goes into a holder, the condensed steam into
    /// `water_into` and the ash into `ash_into`.
    CoalRunGenerator {
        generator: chemifacta_core::high_pressure::coal_gas::Generator,
        coke: String,
        coke_kg: f64,
        water: String,
        into: String,
        water_into: String,
        ash_into: String,
    },
    /// HP1f: pass gas with steam over the shift catalyst.
    CoalShiftGas {
        gas: String,
        gas_mol: f64,
        water: String,
        steam_per_dry_gas: f64,
        inlet_temperature_k: f64,
        into: String,
        water_into: String,
    },
    /// HP1f: compress gas and wash it with water for carbon dioxide.
    CoalScrubGas {
        gas: String,
        gas_mol: f64,
        pressure_pa: f64,
        water: String,
        water_kg: f64,
        water_temperature_k: f64,
        into: String,
        water_into: String,
    },
    /// HP1f: wash gas under its pressure with copper liquor.
    CoalCopperWash {
        gas: String,
        gas_mol: f64,
        liquor: String,
        liquor_l: f64,
        temperature_k: f64,
        into: String,
        spent_into: String,
    },
    /// HP1f: warm spent copper liquor at 1 atm.
    CoalRegenerateLiquor {
        liquor: String,
        temperature_k: f64,
        gas_into: String,
        liquor_into: String,
    },
    /// HP1f: Hempel analysis with a cuprous chloride pipette for CO.
    CoalAnalyseGas {
        gas: String,
    },
    /// HP1f-1.2: a little carbon monoxide: the dry gas over iodine
    /// pentoxide, its CO2 taken up in standard baryta and titrated back.
    CoalMeasureCarbonMonoxide {
        gas: String,
        sample_m3: f64,
    },
    /// HP1f-2a: compress, purify and liquefy room air; the liquid goes into
    /// the Dewar `liquid_into`, the gas that went back into `gas_into`, the
    /// sodium carbonate of the caustic tower into `carbonate_into`.
    AirLiquefy {
        machine: chemifacta_core::high_pressure::air_separation::Machine,
        air_mol: f64,
        high_pressure_pa: f64,
        flow_mol_s: f64,
        engine_fraction: f64,
        engine_inlet_k: f64,
        precool: bool,
        liquid_into: String,
        gas_into: String,
        carbonate_into: String,
    },
    /// HP1f-2a: boil part of the liquid in a Dewar off at a pressure.
    AirBoilOff {
        liquid: String,
        fraction: f64,
        pressure_pa: f64,
        vapour_into: String,
        liquid_into: String,
    },
    /// HP1f-2a: run a separation plant on room air.
    AirRunPlant {
        machine: chemifacta_core::high_pressure::air_separation::Machine,
        columns: chemifacta_core::high_pressure::air_separation::Columns,
        air_mol: f64,
        high_pressure_pa: f64,
        flow_mol_s: f64,
        stages_first: usize,
        stages_second: usize,
        engine_fraction: f64,
        engine_inlet_k: f64,
        precool: bool,
        single_boil_up: f64,
        nitrogen_into: String,
        oxygen_into: String,
        waste_into: String,
        carbonate_into: String,
    },
    /// HP1f-2b: compress coke-oven gas (if below pressure) and wash with water.
    CokeWaterWash {
        gas: String,
        gas_mol: f64,
        pressure_pa: f64,
        water: String,
        water_kg: f64,
        water_temperature_k: f64,
        into: String,
        water_into: String,
    },
    /// HP1f-2b: wash compressed coke-oven gas with 3 % ammonia water.
    CokeAmmoniaWash {
        gas: String,
        gas_mol: f64,
        liquor: String,
        liquor_kg: f64,
        temperature_k: f64,
        into: String,
        spent_into: String,
    },
    /// HP1f-2b: cryogenic separation of purified coke-oven gas (-110 C
    /// ethylene condenser, -180 C methane condenser, liquid-nitrogen CO wash).
    CokeSeparate {
        gas: String,
        gas_mol: f64,
        flow_mol_s: f64,
        ethylene_k: f64,
        methane_k: f64,
        liquid_nitrogen: String,
        liquid_nitrogen_mol: f64,
        wash_k: f64,
        wash_stages: usize,
        expand_hydrogen: bool,
        precool: bool,
        hydrogen_into: String,
        ethylene_into: String,
        methane_into: String,
        tail_into: String,
    },
    /// HP1b: weigh a lot on the high-pressure bench.
    HpWeighLot {
        lot: String,
    },
    /// HP1b: look at a holder or lot on the high-pressure bench.
    HpObserve {
        target: String,
    },
    /// HP1e: distil dried soda nitre with sulfuric acid in the glass retort;
    /// the acid is condensed, the residue kept and the gas collected.
    NitricRetort {
        nitre: String,
        nitre_kg: f64,
        acid: String,
        acid_kg: f64,
        pot_temperature_k: f64,
        condenser_temperature_k: f64,
        distillate_into: String,
        cake_into: String,
        gas_into: String,
    },
    /// HP1e: pass ammonia and room air over platinum gauze and cool the gas.
    NitricOxidizeAmmonia {
        ammonia: String,
        ammonia_mol: f64,
        air_mol: f64,
        heating: chemifacta_core::nitric::oxidation::Heating,
        cooled_temperature_k: f64,
        gas_into: String,
        water_into: String,
    },
    /// HP1e: pass a jar of gas through wash bottles of water or weak acid,
    /// with room air if wanted.
    NitricAbsorbGas {
        gas: String,
        air_mol: f64,
        bottles: u32,
        absorbent: String,
        absorbent_kg: f64,
        water_temperature_k: f64,
        acid_into: String,
        tail_into: String,
    },
    /// HP1e: pass a jar of gas through a bottle of soda solution made from
    /// soda ash and water.
    NitricSodaBottle {
        gas: String,
        soda: String,
        soda_kg: f64,
        water: String,
        water_kg: f64,
        temperature_k: f64,
        liquor_into: String,
        gas_into: String,
    },
    /// HP1e: titrate a weighed sample of nitric or sulfuric acid or of nitre
    /// cake with standard caustic soda.
    NitricTitrate {
        lot: String,
        sample_kg: f64,
    },
    /// HP1e: float a hydrometer in nitric acid held at a temperature.
    NitricHydrometer {
        lot: String,
        temperature_k: f64,
    },
    /// HP1e: let a jar of gas out into the hood.
    NitricVentGas {
        gas: String,
    },
    /// HP1e: weigh a lot on the nitric acid bench.
    NitricWeighLot {
        lot: String,
    },
    /// HP1e: look at a jar or lot on the nitric acid bench.
    NitricObserve {
        target: String,
    },
    /// HP1e-3: pour a nitric acid lot into another, collecting acid in one
    /// receiver (the hydrometer needs 100 mL).
    NitricPour {
        from: String,
        into: String,
    },
    /// Per-vessel selection for the opt-in M3c adapter. Recorded and replayed.
    ConfigureEquilibrium {
        vessel: String,
        settings: crate::EquilibriumSettings,
    },
    Transfer {
        from: String,
        to: String,
        fraction: f64,
        selection: Selection,
    },
    /// Ideal mass dispensing from a finite stock; use Measure to read a balance.
    WeighAdd {
        from: String,
        to: String,
        mass_kg: f64,
        selection: Selection,
    },
    Mix {
        vessel: String,
    },
    SetBath {
        vessel: String,
        temperature_k: Option<f64>,
    },
    SetHeater {
        heater: String,
        vessel: String,
        power_w: f64,
        evaporation_fraction: f64,
    },
    Advance {
        seconds: f64,
    },
    /// Ideal externally heated evaporation, with explicit latent heat input.
    Evaporate {
        vessel: String,
        water_kg: f64,
    },
    /// Timed, prescribed-power evaporation, stopped automatically at seconds.
    /// A temporary heater advances all vessels; no boiling/rate prediction.
    /// Surplus power becomes sensible heat after solvent exhaustion.
    EvaporateFor {
        vessel: String,
        seconds: f64,
        power_w: f64,
    },
    Dry {
        vessel: String,
    },
    /// Perfect phase separation: all solids on paper, all liquid in filtrate.
    Filter {
        from: String,
        filtrate: String,
        paper: String,
    },
    /// Game simplification: retain this fraction of the feed's homogeneous
    /// liquid on the cake, together with all solids. Filter remains ideal.
    FilterWet {
        from: String,
        filtrate: String,
        paper: String,
        retained_liquid_fraction: f64,
    },
    /// Replace part of the cake's retained liquid with a finite wash solution.
    /// wash_water_kg is solvent water in the dose, not total solution mass.
    WashCrystals {
        paper: String,
        wash: String,
        waste: String,
        wash_water_kg: f64,
        displacement_fraction: f64,
    },
    Measure {
        vessel: String,
        instrument: String,
        tare_kg: f64,
    },
    Calibrate {
        instrument: String,
        systematic_bias: f64,
    },
    Indicate {
        vessel: String,
        indicator: Indicator,
    },
    Observe {
        vessel: String,
    },
    /// Non-consuming flame-color probe; thresholds are scenario assumptions.
    FlameTest {
        vessel: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Indicator {
    Phenolphthalein,
    MethylOrange,
    BromothymolBlue,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Color {
    White,
    Unspecified,
    Colorless,
    Red,
    Orange,
    YellowOrange,
    Yellow,
    Green,
    Blue,
    RedViolet,
    Violet,
    OrangeRed,
    /// MET1c-2 metallurgy lots (hematite, iron oxides, carbon, iron).
    RedBrown,
    Black,
    Grey,
    SilverGrey,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IndicatorReading {
    pub vessel: String,
    pub indicator: Indicator,
    pub color: Color,
    /// Qualitative interpolation in the published transition interval.
    pub transition_fraction: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Observation {
    pub vessel: String,
    pub kind: ObservationKind,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ObservationKind {
    PungentGasEvolving,
    GasEvolutionStopped,
    PrecipitateAppeared {
        color: Color,
    },
    SolidDisappeared,
    Turbid {
        color: Color,
    },
    SolidPresent {
        color: Color,
    },
    SolventLevelFell,
    NoVisibleChange,
    FlameColor {
        color: Color,
    },
    /// Bright emission prevents resolving weaker colors; no hidden identities.
    FlameMasked,
    /// CH1c-1 bell jar (texts: docs/design/phase4-sulfuric-acid.md).
    BlueFlame,
    PungentGasFilled,
    ReddishBrownGas,
    LiquidDropsOnGlass,
    WhiteCrystalsOnGlass,
    /// Barium precipitate after dilute hydrochloric acid.
    PrecipitateDissolvedInAcid,
    PrecipitateRemainedInAcid,
    /// Pilot chamber: crystals collect when the steam is short.
    ChamberCrystals,
    /// R3 gas wash (texts: docs/design/r3-preheater.md): 「白い沈殿ができた」
    /// / 「沈殿はできなかった」.
    WhitePrecipitateFormed,
    NoPrecipitateFormed,
    /// MET1c-2: a solid lot seen and tried with a magnet when it is weighed
    /// (from its phases: only what can be seen).
    LotAppearance {
        color: Color,
        magnetic: bool,
    },
    /// CER1b-1: what is seen of a melt or glass (no composition).
    Glass(chemifacta_core::glass::model::Appearance),
    /// GEO1d: what is seen and heard of a fired porcelain piece.
    Porcelain(chemifacta_core::porcelain::Appearance),
    /// CER1b-2: what is seen of a lime lot or a broken specimen.
    Lime(crate::lime::LimeObservation),
    /// FAT1b: what is seen at the soap bench.
    Soap(crate::soap::SoapObservation),
    /// ACID2b: what is seen of an acid or fertilizer lot (no composition).
    Fertilizer(crate::fertilizer::FertilizerObservation),
    /// ELEC1b: qualitative visual observation of a lot or cell (no composition).
    Electro(crate::electro::ElectroObservation),
    /// ORG1c: what is seen of a lot on the organic bench (no composition).
    Organic(chemifacta_core::organic_still::view::OrganicView),
    /// ORG1d: what is seen of a cloth or bath, or what the old books say of
    /// a tested piece (no composition).
    Dye(chemifacta_core::dyeing::view::DyeView),
    /// HP1b: what is seen at the high-pressure bench (no composition).
    HighPressure(crate::high_pressure::HighPressureObservation),
    /// HP1e: what is seen at the nitric acid bench (no composition).
    Nitric(crate::nitric::NitricObservation),
    /// PET1c: what is seen at the petroleum bench (no composition).
    Petroleum(crate::petroleum::PetroleumObservation),
    /// POLY1b: what a rubber trial or look shows (no composition).
    Rubber(crate::rubber::RubberObservation),
    /// POLY1c: what a resin or casein trial/look shows (no composition).
    Resin(crate::resin::ResinObservation),
    /// POLY1d: what a regenerated-cellulose, pulp or CS2 trial/look shows (no composition).
    Cellulose(crate::cellulose::CelluloseObservation),
    /// FERM1: what a sugar, starch or fermentation trial/look shows (no composition).
    Ferm(crate::fermentation::FermObservation),
    /// FERM2: what a medicinal-chemicals trial or look shows (no composition).
    Pharma(crate::pharma::PharmaObservation),
    /// FERM2-2: what a sugar-house or bicarbonate trial or look shows (no composition).
    Food(crate::food::FoodObservation),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Warning {
    QuantitativeAcidTrapStrippingRecovery,
    /// Backend model result; this is an estimate, not an instrument reading.
    AmmoniaRecovery(crate::ammonia_recovery::RecoveryEvaluation),
    /// Backend-only solver diagnostics, redacted by player_view.
    EquilibriumEvaluation(crate::EquilibriumEvaluation),
    /// CH1c-1 backend truth (bell jar, pilot, absorber test); redacted.
    SulfuricAcid(Box<crate::sulfuric_acid::SulfuricEvaluation>),
    /// MET1b-1 backend truth (furnace, retort, digestion, ignition); redacted.
    Metallurgy(Box<crate::metallurgy::MetallurgyEvaluation>),
    /// CER1b-1 backend truth (batch, melt, forming, annealing); redacted.
    Glass(Box<crate::glass::GlassEvaluation>),
    /// GEO1d backend truth (body, firing, glaze, absorption); redacted.
    Porcelain(Box<crate::porcelain::PorcelainEvaluation>),
    /// CER1b-2 backend truth (burn, slaking, mortar, curing, tests);
    /// redacted.
    Lime(Box<crate::lime::LimeEvaluation>),
    /// FAT1b backend truth (causticizing, kettle, soap test, titrations);
    /// redacted.
    Soap(Box<crate::soap::SoapEvaluation>),
    /// ACID2b backend truth (HCl absorption, superphosphate, ammonium
    /// sulfate, phosphorus gravimetric assay, acid titration); redacted.
    Fertilizer(Box<crate::fertilizer::FertilizerEvaluation>),
    /// ELEC1b backend truth (voltages, currents, efficiencies, heat balance); redacted.
    Electro(Box<crate::electro::ElectroEvaluation>),
    /// ORG1c backend truth (distillation runs and compositions); redacted.
    Organic(Box<crate::organic::OrganicEvaluation>),
    /// HP1b backend truth (gas compositions, work, heat, conversion);
    /// redacted.
    HighPressure(Box<crate::high_pressure::HighPressureEvaluation>),
    /// HP1e backend truth (retort, oxidation, absorption and analyses);
    /// redacted.
    Nitric(Box<crate::nitric::NitricEvaluation>),
    /// PET1c backend truth (retort, still and treatment runs); redacted.
    Petroleum(Box<crate::petroleum::PetroleumEvaluation>),
    /// POLY1b backend truth (cures and determinations); redacted.
    Rubber(Box<crate::rubber::RubberEvaluation>),
    /// POLY1c backend truth (distillations, resins and casein); redacted.
    Resin(Box<crate::resin::ResinEvaluation>),
    /// POLY1d backend truth (pulping, CS2, viscose and cuprammonium); redacted.
    Cellulose(Box<crate::cellulose::CelluloseEvaluation>),
    /// FERM1 backend truth (juice, mash, fermentation, vinegar, still); redacted.
    Ferm(Box<crate::fermentation::FermEvaluation>),
    /// FERM2 backend truth (carboxylation, acetylation, ether, chloroform); redacted.
    Pharma(Box<crate::pharma::PharmaEvaluation>),
    /// FERM2-2: redacted backend truth of a sugar-house or bicarbonate step.
    Food(Box<crate::food::FoodEvaluation>),
    /// M3c opt-in caloric proxy; physical reaction/solute heat is unevaluated.
    UncalibratedBrineCaloricProxy {
        missing_species: Vec<String>,
    },
    /// Dissolution/crystallization/reaction heat is not evaluated.
    ReactionHeatUnevaluated,
    GasReactionsNotModeled,
    InstantEquilibriumNoKinetics,
    DiluteSolventApproximation,
    IdealActivity,
    ConstantCpLocalApproximation,
    ApparatusParametersAssumed,
    AdditiveVolumeAndSolidDensityApproximation,
    IdealDispensing,
    IdealFilterNoEntrainedLiquid,
    RetainedMotherLiquorApproximation,
    WashDisplacementApproximation,
    FlameProbeApproximation,
    /// Backend diagnostic, with safe, nonnumeric player notice below.
    M2DaviesFallback {
        ionic_strength_mol_per_kg: f64,
    },
    ConcentratedSolutionExtrapolation,
    PrescribedEvaporationNoGasEquilibrium,
    DryResidueSpeciationUnavailable,
    DryResidueCaloricProxy,
    EquilibriumOutsideRange {
        vessel: String,
        temperature_k: f64,
    },
    EquilibriumUnavailable {
        vessel: String,
        reason: String,
    },
    PhUnavailable {
        vessel: String,
    },
    UncalibratedInstrument,
    IndicatorIsNonPerturbingProbe,
    IndicatorOutsideColorModel,
    /// ELEC4e: hydrogen fluoride is being made or handled; the player is warned.
    HydrofluoricAcidHazard,
    /// MET4: zinc vapour or fume escapes (metal fume fever).
    ZincVapourHazard,
    /// MET4: the gas of a retort holds carbon monoxide.
    CarbonMonoxideHazard,
    /// MET4: molten or oxidising lead gives fume and dust.
    LeadFumeHazard,
    /// MET4: a roast gives off sulfur dioxide.
    SulfurDioxideHazard,
    /// MET5: fume holding arsenic(III) oxide.
    ArsenicFumeHazard,
    /// MET5: mercury vapour, which harms the nerves.
    MercuryVapourHazard,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Unit {
    /// R3: g/L (sample ammonia, liquor carbonate as CO2).
    KilogramPerCubicMetre,
    /// R3: kg per t of product (pilot limestone).
    KilogramPerTonne,
    KilogramPerDay,
    MolPerKilogramWater,
    Metre,
    Fraction,
    Kilogram,
    Kelvin,
    CubicMetre,
    Ph,
    /// CER1c-2: a testing machine's breaking load.
    Newton,
    /// CER1c-2: a testing machine's breaking stress.
    Pascal,
    /// FAT1c: saponification or acid value, mg KOH per g.
    MilligramKohPerGram,
    /// ELEC1b electrochemical meter units.
    Volt,
    Ampere,
    Coulomb,
    Joule,
    Ohm,
    /// ORG1c: theoretical stages of a still (a count).
    TheoreticalStages,
    /// ORG1e: specific gravity at 15 C, water at 15 C.
    SpecificGravity,
    /// ELEC2c: mol per litre of liquor.
    MolPerLitre,
    /// HP1c: an electricity meter's reading, kWh.
    KilowattHour,
    /// FERM1: the angle of a polarimeter, degrees.
    Degree,
    /// ADV1c: optical density, log10 of incident over transmitted (or reflected) light.
    OpticalDensity,
    /// ELEC4b: a ratio of two amounts (the molar ratio NaF/AlF3 of a bath).
    Ratio,
    /// NUC1b.1: counts per second of a counter.
    PerSecond,
    /// NUC1b.1: the fall of an electroscope leaf's voltage, V/s.
    VoltPerSecond,
    /// NUC1b.1: a time worked from readings (a half-life).
    Second,
}

/// No true value or species identity is included in a measurement.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Measurement {
    pub vessel: String,
    pub instrument: String,
    pub time_s: f64,
    pub value: f64,
    pub unit: Unit,
    pub resolution: f64,
    /// Combined standard uncertainty sqrt(a²/3 + r²/12 + b²).
    pub standard_uncertainty: f64,
    /// Conservative error bound a + r/2 + |b| for acceptance comparisons.
    pub maximum_error: f64,
    pub calibration: Calibration,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct HeatLedger {
    pub before_j: f64,
    pub after_j: f64,
    pub heater_j: f64,
    /// Positive into the bench; negative = heat lost to the surroundings.
    pub ambient_j: f64,
    pub bath_j: f64,
    pub external_evaporation_j: f64,
    /// Informational terms, already included in enthalpy, never added twice.
    pub latent_j: f64,
    pub reaction_release_j: f64,
    pub residual_j: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConservedTotals {
    pub elements_mol: BTreeMap<String, f64>,
    pub charge_c: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StepResult {
    pub time_s: f64,
    pub measurements: Vec<Measurement>,
    pub indicator: Option<IndicatorReading>,
    pub observations: Vec<Observation>,
    pub warnings: Vec<Warning>,
    pub heat: HeatLedger,
    pub before: ConservedTotals,
    pub after: ConservedTotals,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelManifest {
    pub model_version: String,
    pub core_data_fingerprint: String,
    pub models: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RecordedStep {
    pub operation: Operation,
    pub result: StepResult,
}

/// Backend replay artifact: identities in this structure must be access-controlled
/// by M4. Only StepResult is intended for direct presentation to the player.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExperimentRecord {
    pub initial: Bench,
    pub seed: u64,
    pub manifest: ModelManifest,
    pub steps: Vec<RecordedStep>,
    pub final_state: Bench,
}

/// Safe M4/M5 presentation boundary. No formulas, elemental totals, true pH,
/// solver error strings, inventories, or replay inputs are exposed here.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlayerReport {
    pub time_s: f64,
    pub measurements: Vec<Measurement>,
    pub indicator: Option<PlayerIndicatorReading>,
    pub observations: Vec<Observation>,
    pub notices: Vec<PlayerNotice>,
}

/// The internal linear fraction is omitted: inverting it would disclose the
/// true pH more precisely than this qualitative color probe can measure.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlayerIndicatorReading {
    pub vessel: String,
    pub indicator: Indicator,
    pub color: Color,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum PlayerNotice {
    /// 酸で全量を捕集して測った、追い出し側の回収率です。
    QuantitativeAcidTrapStrippingRecovery,
    /// Game simplification: dissolution, crystallization and reaction heat unevaluated.
    ReactionHeatUnevaluated,
    ApproximateModel,
    NoKinetics,
    GasReactionsNotModeled,
    DryResidueUnidentified,
    IdealFilter,
    RetainedMotherLiquorApproximation,
    WashDisplacementApproximation,
    FlameProbeApproximation,
    /// Concentrated-solution extrapolation: quantitative values unreliable.
    ConcentratedSolutionExtrapolation,
    EvaporationApproximation,
    IndicatorProbeApproximation,
    EquilibriumUnavailable {
        vessel: String,
    },
    PhUnavailable {
        vessel: String,
    },
    UncalibratedInstrument,
    ColorModelUnavailable,
    /// ELEC4e: a safety warning for work with hydrogen fluoride.
    HydrofluoricAcidHazard,
    /// MET4 safety warnings.
    ZincVapourHazard,
    CarbonMonoxideHazard,
    LeadFumeHazard,
    SulfurDioxideHazard,
    /// MET5 safety warnings.
    ArsenicFumeHazard,
    MercuryVapourHazard,
}

impl StepResult {
    pub fn player_view(&self) -> PlayerReport {
        let mut notices = Vec::new();
        for warning in &self.warnings {
            let notice = match warning {
                Warning::QuantitativeAcidTrapStrippingRecovery => {
                    PlayerNotice::QuantitativeAcidTrapStrippingRecovery
                }
                Warning::ReactionHeatUnevaluated => PlayerNotice::ReactionHeatUnevaluated,
                Warning::InstantEquilibriumNoKinetics => PlayerNotice::NoKinetics,
                Warning::GasReactionsNotModeled => PlayerNotice::GasReactionsNotModeled,
                Warning::DryResidueSpeciationUnavailable => PlayerNotice::DryResidueUnidentified,
                Warning::IdealFilterNoEntrainedLiquid => PlayerNotice::IdealFilter,
                Warning::RetainedMotherLiquorApproximation => {
                    PlayerNotice::RetainedMotherLiquorApproximation
                }
                Warning::WashDisplacementApproximation => {
                    PlayerNotice::WashDisplacementApproximation
                }
                Warning::FlameProbeApproximation => PlayerNotice::FlameProbeApproximation,
                Warning::ConcentratedSolutionExtrapolation => {
                    PlayerNotice::ConcentratedSolutionExtrapolation
                }
                Warning::PrescribedEvaporationNoGasEquilibrium => {
                    PlayerNotice::EvaporationApproximation
                }
                Warning::IndicatorIsNonPerturbingProbe => PlayerNotice::IndicatorProbeApproximation,
                Warning::EquilibriumUnavailable { vessel, .. }
                | Warning::EquilibriumOutsideRange { vessel, .. } => {
                    PlayerNotice::EquilibriumUnavailable {
                        vessel: vessel.clone(),
                    }
                }
                Warning::PhUnavailable { vessel } => PlayerNotice::PhUnavailable {
                    vessel: vessel.clone(),
                },
                Warning::UncalibratedInstrument => PlayerNotice::UncalibratedInstrument,
                Warning::IndicatorOutsideColorModel => PlayerNotice::ColorModelUnavailable,
                Warning::HydrofluoricAcidHazard => PlayerNotice::HydrofluoricAcidHazard,
                Warning::ZincVapourHazard => PlayerNotice::ZincVapourHazard,
                Warning::CarbonMonoxideHazard => PlayerNotice::CarbonMonoxideHazard,
                Warning::LeadFumeHazard => PlayerNotice::LeadFumeHazard,
                Warning::SulfurDioxideHazard => PlayerNotice::SulfurDioxideHazard,
                Warning::ArsenicFumeHazard => PlayerNotice::ArsenicFumeHazard,
                Warning::MercuryVapourHazard => PlayerNotice::MercuryVapourHazard,
                _ => PlayerNotice::ApproximateModel,
            };
            if !notices.contains(&notice) {
                notices.push(notice);
            }
        }
        PlayerReport {
            time_s: self.time_s,
            measurements: self.measurements.clone(),
            indicator: self
                .indicator
                .as_ref()
                .map(|reading| PlayerIndicatorReading {
                    vessel: reading.vessel.clone(),
                    indicator: reading.indicator,
                    color: reading.color,
                }),
            observations: self.observations.clone(),
            notices,
        }
    }
}
