use chemifacta_lab::{Indicator, Operation, Selection};
use serde::{Deserialize, Serialize};

use crate::ResearchError;

/// Explicit allowlist of player actions. Lab's backend configuration is not
/// stored here: enabled solid identities and solver settings are not observations.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum PlayerOperation {
    /// CH1c-1 bell jar (SI units, as the laboratory operation).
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
    TestSulfatePrecipitate {
        from: String,
        tube: String,
        barium: String,
        acid: String,
        aliquot_fraction: f64,
        barium_m3: f64,
        acid_m3: f64,
    },
    CalculateSulfateFraction {
        dish: String,
        titrant: String,
        titrant_mol_per_m3: f64,
        sulfur_basis_kg: f64,
        endpoint_tolerance_mol: f64,
        endpoint_volume_m3: f64,
    },
    RunLeadChamberPilot {
        conditions: chemifacta_lab::sulfuric_acid::LeadChamberPilotConditions,
    },
    TestNitrousAbsorber {
        conditions: chemifacta_lab::sulfuric_acid::NitrousTestConditions,
    },
    RunAmmoniaTestTower {
        vessel: String,
        lime_stock: String,
        steam_stock: String,
        absorber: String,
        conditions: chemifacta_lab::ammonia_recovery::RecoveryConditions,
    },
    /// CH1b: one actual day of a lead-chamber works imported by the host,
    /// never executable as LAB. `conditions` are the works' scale-free
    /// conditions at the pilot basis (chamber per 10 kg sulfur a day);
    /// `sulfur_kg_per_day` is the works' rating.
    RecordLeadChamberFactory {
        conditions: chemifacta_lab::sulfuric_acid::LeadChamberPilotConditions,
        sulfur_kg_per_day: f64,
    },
    /// R3c: actual production days of an ammonia-route works imported by
    /// the host (「工場の実績（石灰石）」: the limestone per t of product),
    /// never executable as LAB.
    RecordLimestoneFactory {
        conditions: chemifacta_lab::ammonia_recovery::RecoveryConditions,
    },
    /// Actual factory campaign imported by the host, never executable as LAB.
    RecordAmmoniaFactory {
        conditions: chemifacta_lab::ammonia_recovery::RecoveryConditions,
        feed_water_kg: f64,
        feed_ammonia_mol_per_kg_water: f64,
    },
    RecoverAmmoniaPilot {
        vessel: String,
        lime_stock: String,
        steam_stock: String,
        absorber: String,
        conditions: chemifacta_lab::ammonia_recovery::RecoveryConditions,
    },
    DistillAmmonia {
        vessel: String,
        lime_stock: String,
        steam_stock: String,
        absorber: String,
        conditions: chemifacta_lab::ammonia_recovery::RecoveryConditions,
    },
    CalculateAmmoniaRecovery {
        absorber: String,
        titrant: String,
        initial_ammonium_mol: f64,
        initial_acid_mol: f64,
        titrant_mol_per_m3: f64,
        endpoint_tolerance_mol: f64,
        endpoint_volume_m3: f64,
    },
    /// R3 「石灰を入れずに蒸留する」 (`gas_wash`: 「気体を水酸化バリウム水溶液に通す」).
    DistillWithoutLime {
        vessel: String,
        steam_stock: String,
        absorber: String,
        gas_wash: Option<String>,
        conditions: chemifacta_lab::ammonia_recovery::RecoveryConditions,
    },
    /// R3 「石灰を加えて蒸留を続ける」.
    DistillWithLime {
        vessel: String,
        lime_stock: String,
        steam_stock: String,
        absorber: String,
        gas_wash: Option<String>,
        lime_kg: f64,
        conditions: chemifacta_lab::ammonia_recovery::RecoveryConditions,
    },
    /// R3: ammonia of one acid bottle per sample volume, from readings.
    CalculateAmmoniaAmount {
        absorber: String,
        titrant: String,
        initial_acid_mol: f64,
        titrant_mol_per_m3: f64,
        endpoint_tolerance_mol: f64,
        endpoint_volume_m3: f64,
        sample_volume_m3: f64,
    },
    /// R3: one pilot batch through the still with its pre-heater.
    RunPreheaterPilot {
        vessel: String,
        lime_stock: String,
        steam_stock: String,
        absorber: String,
        conditions: chemifacta_lab::ammonia_recovery::RecoveryConditions,
    },
    Transfer {
        from: String,
        to: String,
        fraction: f64,
        selection: Selection,
    },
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
    Evaporate {
        vessel: String,
        water_kg: f64,
    },
    EvaporateFor {
        vessel: String,
        seconds: f64,
        power_w: f64,
    },
    Dry {
        vessel: String,
    },
    Filter {
        from: String,
        filtrate: String,
        paper: String,
    },
    /// Retained-liquid fraction is backend apparatus configuration, omitted.
    FilterWet {
        from: String,
        filtrate: String,
        paper: String,
    },
    /// Displacement efficiency is backend configuration, omitted.
    WashCrystals {
        paper: String,
        wash: String,
        waste: String,
        wash_water_kg: f64,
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
    FlameTest {
        vessel: String,
    },
    /// MET1c metallurgy bench (SI units, as the laboratory operations).
    SampleLot {
        from: String,
        to: String,
        mass_kg: f64,
    },
    /// The lot's composition is backend truth, never an observation: only
    /// the container it was put in.
    ReceiveLot {
        to: String,
    },
    FireCrucible {
        charge: String,
        pack: Option<String>,
        product: String,
        pack_residue: Option<String>,
        settings: chemifacta_lab::metallurgy::FurnaceSettings,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        flux: Option<String>,
    },
    WeighLot {
        lot: String,
        instrument: String,
    },
    WashGlassware {
        vessels: Vec<String>,
        water: String,
        water_kg: f64,
    },
    CarbonizeInRetort {
        charge: String,
        coke: String,
        tar: String,
        liquor: String,
        gas: String,
        settings: chemifacta_core::metallurgy::retort::RetortSettings,
    },
    DigestInAcid {
        sample: String,
        acid: String,
        beaker: String,
        acid_m3: f64,
        seconds: f64,
    },
    IgnitePrecipitate {
        paper: String,
        crucible: String,
        temperature_k: f64,
        seconds: f64,
    },
    CalculateIronFraction {
        balance: String,
        residue_kg: f64,
        sample_kg: f64,
    },
    /// CER1c ceramics benches, glass and lime (SI units, as the laboratory
    /// operations).
    AddToBatch {
        from: String,
        batch: String,
        mass_kg: f64,
    },
    MeltBatch {
        batch: String,
        melt: String,
        settings: chemifacta_core::glass::model::MeltSettings,
    },
    FormGlass {
        melt: String,
        piece: String,
        temperature_k: f64,
    },
    AnnealGlass {
        piece: String,
        cooling: chemifacta_core::glass::model::Cooling,
    },
    ObserveGlass {
        lot: String,
    },
    CalcineLot {
        charge: String,
        product: String,
        settings: chemifacta_core::lime::calcine::CalcineSettings,
    },
    SlakeLime {
        lime: String,
        water: String,
        water_kg: f64,
        product: String,
        settings: chemifacta_core::lime::slake::SlakeSettings,
    },
    AddToMortar {
        from: String,
        mortar: String,
        mass_kg: f64,
    },
    MouldSpecimens {
        mortar: String,
        shape: chemifacta_core::lime::mortar::Shape,
        count: u32,
        demould_s: f64,
        prefix: String,
    },
    CureSpecimens {
        specimens: Vec<String>,
        curing: chemifacta_core::lime::mortar::Curing,
        days: f64,
    },
    ObserveLime {
        lot: String,
    },
    TestStrength {
        specimen: String,
        mode: chemifacta_core::lime::strength::StrengthMode,
    },
    /// ACID2b/ACID2c acid and fertilizer bench (SI units, as the laboratory
    /// operations).
    GenerateHclGas {
        salt: String,
        salt_kg: f64,
        acid: String,
        acid_kg: f64,
        residue: String,
        off_gas: String,
        settings: chemifacta_core::fertilizer::hcl::HclGeneratorSettings,
    },
    AbsorbHclGas {
        gas: String,
        absorbent: String,
        absorbent_kg: f64,
        recovered_acid: String,
        residual_gas: String,
        settings: chemifacta_core::fertilizer::hcl::HclAbsorptionSettings,
    },
    MixSuperphosphate {
        phosphate: String,
        phosphate_kg: f64,
        acid: String,
        acid_kg: f64,
        product: String,
    },
    CureSuperphosphate {
        lot: String,
        days: f64,
    },
    CombineAmmoniaFeeds {
        from: String,
        into: String,
        mass_kg: f64,
    },
    CrystallizeAmmoniumSulfate {
        liquor: String,
        liquor_kg: f64,
        acid: String,
        acid_kg: f64,
        crystals: String,
        mother_liquor: String,
        settings: chemifacta_core::fertilizer::ammonium_sulfate::AmmoniumSulfateSettings,
    },
    ExtractPhosphorus {
        sample: String,
        sample_kg: f64,
        extract: String,
        mode: chemifacta_core::fertilizer::analysis::ExtractionMode,
    },
    PrecipitatePhosphorus {
        extract: String,
        precipitate: String,
        magnesia_mg_mol: f64,
        ammonia_nh3_mol: f64,
    },
    IgnitePyrophosphate {
        precipitate: String,
        ignited: String,
        temperature_k: f64,
    },
    CalculatePhosphorusFraction {
        pyrophosphate_kg: f64,
        sample_kg: f64,
        as_p2o5: bool,
    },
    TitrateFertilizerAcid {
        lot: String,
        sample_kg: f64,
    },
    AssayAmmonia {
        lot: String,
        sample_kg: f64,
    },
    ObserveFertilizer {
        lot: String,
    },
    /// FAT1b soap bench: weigh into pot/kettle/bottle, causticize, saponify,
    /// salt out, take out soap, Clark's hardness dose, titrate, observe.
    AddToSoapPot {
        from: String,
        pot: String,
        mass_kg: f64,
    },
    CausticizeLye {
        pot: String,
        lye: String,
        mud: String,
        settings: chemifacta_core::soap::causticize::CausticizeSettings,
    },
    SaponifyKettle {
        kettle: String,
        settings: chemifacta_core::soap::kettle::SaponifySettings,
    },
    SaltOutSoap {
        kettle: String,
        salt: String,
        salt_kg: f64,
        settings: chemifacta_core::soap::kettle::SaltSettings,
    },
    TakeOutSoap {
        kettle: String,
        soap: String,
        spent_lye: String,
    },
    DoseSoapSolution {
        bottle: String,
        solution: String,
        mass_kg: f64,
    },
    TitrateLot {
        lot: String,
        sample_kg: f64,
        method: chemifacta_core::soap::analysis::Method,
    },
    ObserveSoap {
        lot: String,
    },
    /// ELEC1b/ELEC1c electrochemistry bench (SI units, as the laboratory
    /// operations).
    PrepareElectroSolution {
        solvent: String,
        solvent_kg: f64,
        salt: String,
        salt_kg: f64,
        into: String,
    },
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
    MeasureOpenCircuitVoltage {
        strings: Vec<Vec<String>>,
        wiring_ohm: f64,
    },
    DischargeDaniellBattery {
        strings: Vec<Vec<String>>,
        wiring_ohm: f64,
        load_mode: chemifacta_core::electro::cell::BatteryLoadMode,
        duration_s: f64,
    },
    ElectrolyzeWithBattery {
        cell: String,
        strings: Vec<Vec<String>>,
        wiring_ohm: f64,
        duration_s: f64,
        h2_collector: Option<String>,
        o2_collector: Option<String>,
    },
    ElectrolyzeWithPowerSupply {
        cell: String,
        drive: chemifacta_core::electro::cell::ElectrolysisDriveMode,
        duration_s: f64,
        h2_collector: Option<String>,
        o2_collector: Option<String>,
    },
    WeighElectroElectrode {
        cell: String,
        side: chemifacta_lab::electro::ElectrodeSide,
    },
    MeasureElectroGasVolume {
        gas_lot: String,
        wet_over_water: bool,
    },
    DisassembleElectroCell {
        cell: String,
        anode_out: String,
        cathode_out: String,
        anolyte_out: String,
        catholyte_out: Option<String>,
    },
    ObserveElectro {
        target: String,
    },
    /// ORG1c/ORG1e organic bench (SI units, as the laboratory operations).
    PourOrganic {
        from: String,
        to: String,
        mass_kg: f64,
    },
    DistillCoalTar {
        source: String,
        charge_kg: f64,
        receivers: Vec<String>,
        residue: String,
        settings: chemifacta_core::organic_still::tar::TarStillSettings,
    },
    DistillSpirit {
        charge: String,
        receivers: Vec<String>,
        residue: String,
        settings: chemifacta_core::organic_still::binary::BinaryStillSettings,
    },
    SampleAtTotalReflux {
        charge: String,
        sample: String,
        settings: chemifacta_core::organic_still::binary::RefluxSettings,
    },
    MeasureSpiritStrength {
        lot: String,
    },
    CalculateStillStages {
        pot_fraction: f64,
        distillate_fraction: f64,
    },
    ObserveOrganic {
        lot: String,
    },
    /// ORG1d-2: the dyeing bench (SI units, as the laboratory operations).
    CutCloth {
        fibre: chemifacta_core::dyeing::Fibre,
        to: String,
        mass_kg: f64,
    },
    OilCloth {
        cloth: String,
        spent: String,
    },
    MordantCloth {
        cloth: String,
        mordant: chemifacta_core::dyeing::Mordant,
        mordant_owf: f64,
        tartar_owf: f64,
        spent: String,
    },
    DyeCloth {
        cloth: String,
        dyestuff: chemifacta_core::dyeing::Dyestuff,
        dye_owf: f64,
        lime_share: f64,
        low_temperature: bool,
        spent: String,
    },
    SoapCloth {
        cloth: String,
        spent: String,
    },
    TestLightFastness {
        cloth: String,
        piece: String,
        piece_kg: f64,
        weeks: u32,
    },
    TestWashingFastness {
        cloth: String,
        piece: String,
        piece_kg: f64,
    },
    TestRubbingFastness {
        cloth: String,
        piece: String,
        piece_kg: f64,
    },
    ObserveDye {
        target: String,
    },
    /// ELEC2c: the salt cell bench (SI units, as the laboratory operations).
    PrepareSaltBrine {
        solvent: String,
        solvent_kg: f64,
        salt: String,
        salt_kg: f64,
        into: String,
    },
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
    RunDiaphragmCell {
        cell: String,
        current_a: f64,
        duration_s: f64,
        temperature_k: f64,
        anode_gas: String,
        cathode_gas: Option<String>,
    },
    AnalyseCellGas {
        gas_lot: String,
    },
    TitrateCatholyte {
        lot: String,
        sample_kg: f64,
    },
    AbsorbChlorine {
        lime: String,
        lime_kg: f64,
        gas: String,
        temperature_k: f64,
        exposure_s: f64,
        into: String,
        off_gas: String,
    },
    AssayAvailableChlorine {
        lot: String,
        sample_kg: f64,
    },
    /// Redacted placeholder, preserving step indices without backend parameters.
    /// An application may hide it in the displayed action history.
    ModelConfiguration,
}

impl From<&Operation> for PlayerOperation {
    fn from(op: &Operation) -> Self {
        match op {
            Operation::PurifyBrine { .. } => Self::ModelConfiguration,
            Operation::BurnInBellJar {
                sulfur_stock,
                nitre_stock,
                water_stock,
                jar,
                spoon,
                dish,
                sulfur_kg,
                nitre_kg,
                water_kg,
                seconds,
                temperature_k,
            } => Self::BurnInBellJar {
                sulfur_stock: sulfur_stock.clone(),
                nitre_stock: nitre_stock.clone(),
                water_stock: water_stock.clone(),
                jar: jar.clone(),
                spoon: spoon.clone(),
                dish: dish.clone(),
                sulfur_kg: *sulfur_kg,
                nitre_kg: *nitre_kg,
                water_kg: *water_kg,
                seconds: *seconds,
                temperature_k: *temperature_k,
            },
            Operation::TestSulfatePrecipitate {
                from,
                tube,
                barium,
                acid,
                aliquot_fraction,
                barium_m3,
                acid_m3,
            } => Self::TestSulfatePrecipitate {
                from: from.clone(),
                tube: tube.clone(),
                barium: barium.clone(),
                acid: acid.clone(),
                aliquot_fraction: *aliquot_fraction,
                barium_m3: *barium_m3,
                acid_m3: *acid_m3,
            },
            Operation::CalculateSulfateFraction {
                dish,
                titrant,
                titrant_mol_per_m3,
                sulfur_basis_kg,
                endpoint_tolerance_mol,
                endpoint_volume_m3,
            } => Self::CalculateSulfateFraction {
                dish: dish.clone(),
                titrant: titrant.clone(),
                titrant_mol_per_m3: *titrant_mol_per_m3,
                sulfur_basis_kg: *sulfur_basis_kg,
                endpoint_tolerance_mol: *endpoint_tolerance_mol,
                endpoint_volume_m3: *endpoint_volume_m3,
            },
            Operation::RunLeadChamberPilot { conditions } => Self::RunLeadChamberPilot {
                conditions: *conditions,
            },
            Operation::TestNitrousAbsorber { conditions } => Self::TestNitrousAbsorber {
                conditions: *conditions,
            },
            Operation::RunAmmoniaTestTower {
                vessel,
                lime_stock,
                steam_stock,
                absorber,
                conditions,
            } => Self::RunAmmoniaTestTower {
                vessel: vessel.clone(),
                lime_stock: lime_stock.clone(),
                steam_stock: steam_stock.clone(),
                absorber: absorber.clone(),
                conditions: *conditions,
            },
            Operation::RecoverAmmoniaPilot {
                vessel,
                lime_stock,
                steam_stock,
                absorber,
                conditions,
            } => Self::RecoverAmmoniaPilot {
                vessel: vessel.clone(),
                lime_stock: lime_stock.clone(),
                steam_stock: steam_stock.clone(),
                absorber: absorber.clone(),
                conditions: *conditions,
            },
            Operation::DistillAmmonia {
                vessel,
                lime_stock,
                steam_stock,
                absorber,
                conditions,
            } => Self::DistillAmmonia {
                vessel: vessel.clone(),
                lime_stock: lime_stock.clone(),
                steam_stock: steam_stock.clone(),
                absorber: absorber.clone(),
                conditions: *conditions,
            },
            Operation::CalculateAmmoniaRecovery {
                absorber,
                titrant,
                initial_ammonium_mol,
                initial_acid_mol,
                titrant_mol_per_m3,
                endpoint_tolerance_mol,
                endpoint_volume_m3,
            } => Self::CalculateAmmoniaRecovery {
                absorber: absorber.clone(),
                titrant: titrant.clone(),
                initial_ammonium_mol: *initial_ammonium_mol,
                initial_acid_mol: *initial_acid_mol,
                titrant_mol_per_m3: *titrant_mol_per_m3,
                endpoint_tolerance_mol: *endpoint_tolerance_mol,
                endpoint_volume_m3: *endpoint_volume_m3,
            },
            Operation::DistillWithoutLime {
                vessel,
                steam_stock,
                absorber,
                gas_wash,
                conditions,
            } => Self::DistillWithoutLime {
                vessel: vessel.clone(),
                steam_stock: steam_stock.clone(),
                absorber: absorber.clone(),
                gas_wash: gas_wash.clone(),
                conditions: *conditions,
            },
            Operation::DistillWithLime {
                vessel,
                lime_stock,
                steam_stock,
                absorber,
                gas_wash,
                lime_kg,
                conditions,
            } => Self::DistillWithLime {
                vessel: vessel.clone(),
                lime_stock: lime_stock.clone(),
                steam_stock: steam_stock.clone(),
                absorber: absorber.clone(),
                gas_wash: gas_wash.clone(),
                lime_kg: *lime_kg,
                conditions: *conditions,
            },
            Operation::CalculateAmmoniaAmount {
                absorber,
                titrant,
                initial_acid_mol,
                titrant_mol_per_m3,
                endpoint_tolerance_mol,
                endpoint_volume_m3,
                sample_volume_m3,
            } => Self::CalculateAmmoniaAmount {
                absorber: absorber.clone(),
                titrant: titrant.clone(),
                initial_acid_mol: *initial_acid_mol,
                titrant_mol_per_m3: *titrant_mol_per_m3,
                endpoint_tolerance_mol: *endpoint_tolerance_mol,
                endpoint_volume_m3: *endpoint_volume_m3,
                sample_volume_m3: *sample_volume_m3,
            },
            Operation::RunPreheaterPilot {
                vessel,
                lime_stock,
                steam_stock,
                absorber,
                conditions,
            } => Self::RunPreheaterPilot {
                vessel: vessel.clone(),
                lime_stock: lime_stock.clone(),
                steam_stock: steam_stock.clone(),
                absorber: absorber.clone(),
                conditions: *conditions,
            },
            Operation::Transfer {
                from,
                to,
                fraction,
                selection,
            } => Self::Transfer {
                from: from.clone(),
                to: to.clone(),
                fraction: *fraction,
                selection: *selection,
            },
            Operation::WeighAdd {
                from,
                to,
                mass_kg,
                selection,
            } => Self::WeighAdd {
                from: from.clone(),
                to: to.clone(),
                mass_kg: *mass_kg,
                selection: *selection,
            },
            Operation::Mix { vessel } => Self::Mix {
                vessel: vessel.clone(),
            },
            Operation::SetBath {
                vessel,
                temperature_k,
            } => Self::SetBath {
                vessel: vessel.clone(),
                temperature_k: *temperature_k,
            },
            Operation::SetHeater {
                heater,
                vessel,
                power_w,
                evaporation_fraction,
            } => Self::SetHeater {
                heater: heater.clone(),
                vessel: vessel.clone(),
                power_w: *power_w,
                evaporation_fraction: *evaporation_fraction,
            },
            Operation::Advance { seconds } => Self::Advance { seconds: *seconds },
            Operation::Evaporate { vessel, water_kg } => Self::Evaporate {
                vessel: vessel.clone(),
                water_kg: *water_kg,
            },
            Operation::EvaporateFor {
                vessel,
                seconds,
                power_w,
            } => Self::EvaporateFor {
                vessel: vessel.clone(),
                seconds: *seconds,
                power_w: *power_w,
            },
            Operation::FilterWet {
                from,
                filtrate,
                paper,
                ..
            } => Self::FilterWet {
                from: from.clone(),
                filtrate: filtrate.clone(),
                paper: paper.clone(),
            },
            Operation::WashCrystals {
                paper,
                wash,
                waste,
                wash_water_kg,
                ..
            } => Self::WashCrystals {
                paper: paper.clone(),
                wash: wash.clone(),
                waste: waste.clone(),
                wash_water_kg: *wash_water_kg,
            },
            Operation::FlameTest { vessel } => Self::FlameTest {
                vessel: vessel.clone(),
            },
            Operation::Dry { vessel } => Self::Dry {
                vessel: vessel.clone(),
            },
            Operation::Filter {
                from,
                filtrate,
                paper,
            } => Self::Filter {
                from: from.clone(),
                filtrate: filtrate.clone(),
                paper: paper.clone(),
            },
            Operation::Measure {
                vessel,
                instrument,
                tare_kg,
            } => Self::Measure {
                vessel: vessel.clone(),
                instrument: instrument.clone(),
                tare_kg: *tare_kg,
            },
            Operation::Calibrate {
                instrument,
                systematic_bias,
            } => Self::Calibrate {
                instrument: instrument.clone(),
                systematic_bias: *systematic_bias,
            },
            Operation::Indicate { vessel, indicator } => Self::Indicate {
                vessel: vessel.clone(),
                indicator: *indicator,
            },
            Operation::Observe { vessel } => Self::Observe {
                vessel: vessel.clone(),
            },
            Operation::SampleLot { from, to, mass_kg } => Self::SampleLot {
                from: from.clone(),
                to: to.clone(),
                mass_kg: *mass_kg,
            },
            Operation::ReceiveLot { to, .. } => Self::ReceiveLot { to: to.clone() },
            Operation::FireCrucible {
                charge,
                pack,
                product,
                pack_residue,
                settings,
                flux,
            } => Self::FireCrucible {
                charge: charge.clone(),
                pack: pack.clone(),
                product: product.clone(),
                pack_residue: pack_residue.clone(),
                settings: *settings,
                flux: flux.clone(),
            },
            Operation::WeighLot { lot, instrument } => Self::WeighLot {
                lot: lot.clone(),
                instrument: instrument.clone(),
            },
            Operation::WashGlassware {
                vessels,
                water,
                water_kg,
            } => Self::WashGlassware {
                vessels: vessels.clone(),
                water: water.clone(),
                water_kg: *water_kg,
            },
            Operation::CarbonizeInRetort {
                charge,
                coke,
                tar,
                liquor,
                gas,
                settings,
            } => Self::CarbonizeInRetort {
                charge: charge.clone(),
                coke: coke.clone(),
                tar: tar.clone(),
                liquor: liquor.clone(),
                gas: gas.clone(),
                settings: *settings,
            },
            Operation::DigestInAcid {
                sample,
                acid,
                beaker,
                acid_m3,
                seconds,
            } => Self::DigestInAcid {
                sample: sample.clone(),
                acid: acid.clone(),
                beaker: beaker.clone(),
                acid_m3: *acid_m3,
                seconds: *seconds,
            },
            Operation::IgnitePrecipitate {
                paper,
                crucible,
                temperature_k,
                seconds,
            } => Self::IgnitePrecipitate {
                paper: paper.clone(),
                crucible: crucible.clone(),
                temperature_k: *temperature_k,
                seconds: *seconds,
            },
            Operation::CalculateIronFraction {
                balance,
                residue_kg,
                sample_kg,
            } => Self::CalculateIronFraction {
                balance: balance.clone(),
                residue_kg: *residue_kg,
                sample_kg: *sample_kg,
            },
            Operation::AddToBatch {
                from,
                batch,
                mass_kg,
            } => Self::AddToBatch {
                from: from.clone(),
                batch: batch.clone(),
                mass_kg: *mass_kg,
            },
            Operation::MeltBatch {
                batch,
                melt,
                settings,
            } => Self::MeltBatch {
                batch: batch.clone(),
                melt: melt.clone(),
                settings: *settings,
            },
            Operation::FormGlass {
                melt,
                piece,
                temperature_k,
            } => Self::FormGlass {
                melt: melt.clone(),
                piece: piece.clone(),
                temperature_k: *temperature_k,
            },
            Operation::AnnealGlass { piece, cooling } => Self::AnnealGlass {
                piece: piece.clone(),
                cooling: *cooling,
            },
            Operation::ObserveGlass { lot } => Self::ObserveGlass { lot: lot.clone() },
            Operation::CalcineLot {
                charge,
                product,
                settings,
            } => Self::CalcineLot {
                charge: charge.clone(),
                product: product.clone(),
                settings: *settings,
            },
            Operation::SlakeLime {
                lime,
                water,
                product,
                water_kg,
                settings,
            } => Self::SlakeLime {
                lime: lime.clone(),
                water: water.clone(),
                product: product.clone(),
                water_kg: *water_kg,
                settings: *settings,
            },
            Operation::AddToMortar {
                from,
                mortar,
                mass_kg,
            } => Self::AddToMortar {
                from: from.clone(),
                mortar: mortar.clone(),
                mass_kg: *mass_kg,
            },
            Operation::MouldSpecimens {
                mortar,
                prefix,
                shape,
                count,
                demould_s,
            } => Self::MouldSpecimens {
                mortar: mortar.clone(),
                prefix: prefix.clone(),
                shape: *shape,
                count: *count,
                demould_s: *demould_s,
            },
            Operation::CureSpecimens {
                specimens,
                curing,
                days,
            } => Self::CureSpecimens {
                specimens: specimens.clone(),
                curing: *curing,
                days: *days,
            },
            Operation::ObserveLime { lot } => Self::ObserveLime { lot: lot.clone() },
            Operation::TestStrength { specimen, mode } => Self::TestStrength {
                specimen: specimen.clone(),
                mode: *mode,
            },
            Operation::GenerateHclGas {
                salt,
                salt_kg,
                acid,
                acid_kg,
                residue,
                off_gas,
                settings,
            } => Self::GenerateHclGas {
                salt: salt.clone(),
                salt_kg: *salt_kg,
                acid: acid.clone(),
                acid_kg: *acid_kg,
                residue: residue.clone(),
                off_gas: off_gas.clone(),
                settings: *settings,
            },
            Operation::AbsorbHclGas {
                gas,
                absorbent,
                absorbent_kg,
                recovered_acid,
                residual_gas,
                settings,
            } => Self::AbsorbHclGas {
                gas: gas.clone(),
                absorbent: absorbent.clone(),
                absorbent_kg: *absorbent_kg,
                recovered_acid: recovered_acid.clone(),
                residual_gas: residual_gas.clone(),
                settings: *settings,
            },
            Operation::MixSuperphosphate {
                phosphate,
                phosphate_kg,
                acid,
                acid_kg,
                product,
            } => Self::MixSuperphosphate {
                phosphate: phosphate.clone(),
                phosphate_kg: *phosphate_kg,
                acid: acid.clone(),
                acid_kg: *acid_kg,
                product: product.clone(),
            },
            Operation::CureSuperphosphate { lot, days } => Self::CureSuperphosphate {
                lot: lot.clone(),
                days: *days,
            },
            Operation::CombineAmmoniaFeeds {
                from,
                into,
                mass_kg,
            } => Self::CombineAmmoniaFeeds {
                from: from.clone(),
                into: into.clone(),
                mass_kg: *mass_kg,
            },
            Operation::CrystallizeAmmoniumSulfate {
                liquor,
                liquor_kg,
                acid,
                acid_kg,
                crystals,
                mother_liquor,
                settings,
            } => Self::CrystallizeAmmoniumSulfate {
                liquor: liquor.clone(),
                liquor_kg: *liquor_kg,
                acid: acid.clone(),
                acid_kg: *acid_kg,
                crystals: crystals.clone(),
                mother_liquor: mother_liquor.clone(),
                settings: *settings,
            },
            Operation::ExtractPhosphorus {
                sample,
                sample_kg,
                extract,
                mode,
            } => Self::ExtractPhosphorus {
                sample: sample.clone(),
                sample_kg: *sample_kg,
                extract: extract.clone(),
                mode: *mode,
            },
            Operation::PrecipitatePhosphorus {
                extract,
                precipitate,
                magnesia_mg_mol,
                ammonia_nh3_mol,
            } => Self::PrecipitatePhosphorus {
                extract: extract.clone(),
                precipitate: precipitate.clone(),
                magnesia_mg_mol: *magnesia_mg_mol,
                ammonia_nh3_mol: *ammonia_nh3_mol,
            },
            Operation::IgnitePyrophosphate {
                precipitate,
                ignited,
                temperature_k,
            } => Self::IgnitePyrophosphate {
                precipitate: precipitate.clone(),
                ignited: ignited.clone(),
                temperature_k: *temperature_k,
            },
            Operation::CalculatePhosphorusFraction {
                pyrophosphate_kg,
                sample_kg,
                as_p2o5,
            } => Self::CalculatePhosphorusFraction {
                pyrophosphate_kg: *pyrophosphate_kg,
                sample_kg: *sample_kg,
                as_p2o5: *as_p2o5,
            },
            Operation::TitrateFertilizerAcid { lot, sample_kg } => Self::TitrateFertilizerAcid {
                lot: lot.clone(),
                sample_kg: *sample_kg,
            },
            Operation::AssayAmmonia { lot, sample_kg } => Self::AssayAmmonia {
                lot: lot.clone(),
                sample_kg: *sample_kg,
            },
            Operation::ObserveFertilizer { lot } => Self::ObserveFertilizer { lot: lot.clone() },
            Operation::AddToSoapPot { from, pot, mass_kg } => Self::AddToSoapPot {
                from: from.clone(),
                pot: pot.clone(),
                mass_kg: *mass_kg,
            },
            Operation::CausticizeLye {
                pot,
                lye,
                mud,
                settings,
            } => Self::CausticizeLye {
                pot: pot.clone(),
                lye: lye.clone(),
                mud: mud.clone(),
                settings: *settings,
            },
            Operation::SaponifyKettle { kettle, settings } => Self::SaponifyKettle {
                kettle: kettle.clone(),
                settings: *settings,
            },
            Operation::SaltOutSoap {
                kettle,
                salt,
                salt_kg,
                settings,
            } => Self::SaltOutSoap {
                kettle: kettle.clone(),
                salt: salt.clone(),
                salt_kg: *salt_kg,
                settings: *settings,
            },
            Operation::TakeOutSoap {
                kettle,
                soap,
                spent_lye,
            } => Self::TakeOutSoap {
                kettle: kettle.clone(),
                soap: soap.clone(),
                spent_lye: spent_lye.clone(),
            },
            Operation::DoseSoapSolution {
                bottle,
                solution,
                mass_kg,
            } => Self::DoseSoapSolution {
                bottle: bottle.clone(),
                solution: solution.clone(),
                mass_kg: *mass_kg,
            },
            Operation::TitrateLot {
                lot,
                sample_kg,
                method,
            } => Self::TitrateLot {
                lot: lot.clone(),
                sample_kg: *sample_kg,
                method: *method,
            },
            Operation::ObserveSoap { lot } => Self::ObserveSoap { lot: lot.clone() },
            Operation::PrepareElectroSolution {
                solvent,
                solvent_kg,
                salt,
                salt_kg,
                into,
            } => Self::PrepareElectroSolution {
                solvent: solvent.clone(),
                solvent_kg: *solvent_kg,
                salt: salt.clone(),
                salt_kg: *salt_kg,
                into: into.clone(),
            },
            Operation::AssembleDaniellCell {
                id,
                zinc_stock,
                zinc_kg,
                copper_stock,
                copper_kg,
                anolyte_stock,
                anolyte_kg,
                catholyte_stock,
                catholyte_kg,
                area_m2,
                gap_m,
                diaphragm_ohm,
                thermal_mode,
            } => Self::AssembleDaniellCell {
                id: id.clone(),
                zinc_stock: zinc_stock.clone(),
                zinc_kg: *zinc_kg,
                copper_stock: copper_stock.clone(),
                copper_kg: *copper_kg,
                anolyte_stock: anolyte_stock.clone(),
                anolyte_kg: *anolyte_kg,
                catholyte_stock: catholyte_stock.clone(),
                catholyte_kg: *catholyte_kg,
                area_m2: *area_m2,
                gap_m: *gap_m,
                diaphragm_ohm: *diaphragm_ohm,
                thermal_mode: *thermal_mode,
            },
            Operation::AssembleElectrolysisCell {
                id,
                anode_stock,
                anode_kg,
                cathode_stock,
                cathode_kg,
                bath_stock,
                bath_kg,
                area_m2,
                gap_m,
                stirred,
                thermal_mode,
            } => Self::AssembleElectrolysisCell {
                id: id.clone(),
                anode_stock: anode_stock.clone(),
                anode_kg: *anode_kg,
                cathode_stock: cathode_stock.clone(),
                cathode_kg: *cathode_kg,
                bath_stock: bath_stock.clone(),
                bath_kg: *bath_kg,
                area_m2: *area_m2,
                gap_m: *gap_m,
                stirred: *stirred,
                thermal_mode: *thermal_mode,
            },
            Operation::MeasureOpenCircuitVoltage {
                strings,
                wiring_ohm,
            } => Self::MeasureOpenCircuitVoltage {
                strings: strings.clone(),
                wiring_ohm: *wiring_ohm,
            },
            Operation::DischargeDaniellBattery {
                strings,
                wiring_ohm,
                load_mode,
                duration_s,
            } => Self::DischargeDaniellBattery {
                strings: strings.clone(),
                wiring_ohm: *wiring_ohm,
                load_mode: *load_mode,
                duration_s: *duration_s,
            },
            Operation::ElectrolyzeWithBattery {
                cell,
                strings,
                wiring_ohm,
                duration_s,
                h2_collector,
                o2_collector,
            } => Self::ElectrolyzeWithBattery {
                cell: cell.clone(),
                strings: strings.clone(),
                wiring_ohm: *wiring_ohm,
                duration_s: *duration_s,
                h2_collector: h2_collector.clone(),
                o2_collector: o2_collector.clone(),
            },
            Operation::ElectrolyzeWithPowerSupply {
                cell,
                drive,
                duration_s,
                h2_collector,
                o2_collector,
            } => Self::ElectrolyzeWithPowerSupply {
                cell: cell.clone(),
                drive: *drive,
                duration_s: *duration_s,
                h2_collector: h2_collector.clone(),
                o2_collector: o2_collector.clone(),
            },
            Operation::WeighElectroElectrode { cell, side } => Self::WeighElectroElectrode {
                cell: cell.clone(),
                side: *side,
            },
            Operation::MeasureElectroGasVolume {
                gas_lot,
                wet_over_water,
            } => Self::MeasureElectroGasVolume {
                gas_lot: gas_lot.clone(),
                wet_over_water: *wet_over_water,
            },
            Operation::DisassembleElectroCell {
                cell,
                anode_out,
                cathode_out,
                anolyte_out,
                catholyte_out,
            } => Self::DisassembleElectroCell {
                cell: cell.clone(),
                anode_out: anode_out.clone(),
                cathode_out: cathode_out.clone(),
                anolyte_out: anolyte_out.clone(),
                catholyte_out: catholyte_out.clone(),
            },
            Operation::ObserveElectro { target } => Self::ObserveElectro {
                target: target.clone(),
            },
            Operation::PourOrganic { from, to, mass_kg } => Self::PourOrganic {
                from: from.clone(),
                to: to.clone(),
                mass_kg: *mass_kg,
            },
            Operation::DistillCoalTar {
                source,
                charge_kg,
                receivers,
                residue,
                settings,
            } => Self::DistillCoalTar {
                source: source.clone(),
                charge_kg: *charge_kg,
                receivers: receivers.clone(),
                residue: residue.clone(),
                settings: settings.clone(),
            },
            Operation::DistillSpirit {
                charge,
                receivers,
                residue,
                settings,
            } => Self::DistillSpirit {
                charge: charge.clone(),
                receivers: receivers.clone(),
                residue: residue.clone(),
                settings: settings.clone(),
            },
            Operation::SampleAtTotalReflux {
                charge,
                sample,
                settings,
            } => Self::SampleAtTotalReflux {
                charge: charge.clone(),
                sample: sample.clone(),
                settings: *settings,
            },
            Operation::MeasureSpiritStrength { lot } => {
                Self::MeasureSpiritStrength { lot: lot.clone() }
            }
            Operation::CalculateStillStages {
                pot_fraction,
                distillate_fraction,
            } => Self::CalculateStillStages {
                pot_fraction: *pot_fraction,
                distillate_fraction: *distillate_fraction,
            },
            Operation::ObserveOrganic { lot } => Self::ObserveOrganic { lot: lot.clone() },
            Operation::CutCloth { fibre, to, mass_kg } => Self::CutCloth {
                fibre: *fibre,
                to: to.clone(),
                mass_kg: *mass_kg,
            },
            Operation::OilCloth { cloth, spent } => Self::OilCloth {
                cloth: cloth.clone(),
                spent: spent.clone(),
            },
            Operation::MordantCloth {
                cloth,
                mordant,
                mordant_owf,
                tartar_owf,
                spent,
            } => Self::MordantCloth {
                cloth: cloth.clone(),
                mordant: *mordant,
                mordant_owf: *mordant_owf,
                tartar_owf: *tartar_owf,
                spent: spent.clone(),
            },
            Operation::DyeCloth {
                cloth,
                dyestuff,
                dye_owf,
                lime_share,
                low_temperature,
                spent,
            } => Self::DyeCloth {
                cloth: cloth.clone(),
                dyestuff: *dyestuff,
                dye_owf: *dye_owf,
                lime_share: *lime_share,
                low_temperature: *low_temperature,
                spent: spent.clone(),
            },
            Operation::SoapCloth { cloth, spent } => Self::SoapCloth {
                cloth: cloth.clone(),
                spent: spent.clone(),
            },
            Operation::TestLightFastness {
                cloth,
                piece,
                piece_kg,
                weeks,
            } => Self::TestLightFastness {
                cloth: cloth.clone(),
                piece: piece.clone(),
                piece_kg: *piece_kg,
                weeks: *weeks,
            },
            Operation::TestWashingFastness {
                cloth,
                piece,
                piece_kg,
            } => Self::TestWashingFastness {
                cloth: cloth.clone(),
                piece: piece.clone(),
                piece_kg: *piece_kg,
            },
            Operation::TestRubbingFastness {
                cloth,
                piece,
                piece_kg,
            } => Self::TestRubbingFastness {
                cloth: cloth.clone(),
                piece: piece.clone(),
                piece_kg: *piece_kg,
            },
            Operation::ObserveDye { target } => Self::ObserveDye {
                target: target.clone(),
            },
            Operation::PrepareSaltBrine {
                solvent,
                solvent_kg,
                salt,
                salt_kg,
                into,
            } => Self::PrepareSaltBrine {
                solvent: solvent.clone(),
                solvent_kg: *solvent_kg,
                salt: salt.clone(),
                salt_kg: *salt_kg,
                into: into.clone(),
            },
            Operation::AssembleDiaphragmCell {
                cell,
                anode,
                anode_kg,
                cathode,
                cathode_kg,
                catholyte,
                catholyte_kg,
                anolyte,
                anolyte_kg,
                box_salt,
                box_salt_kg,
            } => Self::AssembleDiaphragmCell {
                cell: cell.clone(),
                anode: anode.clone(),
                anode_kg: *anode_kg,
                cathode: cathode.clone(),
                cathode_kg: *cathode_kg,
                catholyte: catholyte.clone(),
                catholyte_kg: *catholyte_kg,
                anolyte: anolyte.clone(),
                anolyte_kg: *anolyte_kg,
                box_salt: box_salt.clone(),
                box_salt_kg: *box_salt_kg,
            },
            Operation::RunDiaphragmCell {
                cell,
                current_a,
                duration_s,
                temperature_k,
                anode_gas,
                cathode_gas,
            } => Self::RunDiaphragmCell {
                cell: cell.clone(),
                current_a: *current_a,
                duration_s: *duration_s,
                temperature_k: *temperature_k,
                anode_gas: anode_gas.clone(),
                cathode_gas: cathode_gas.clone(),
            },
            Operation::AnalyseCellGas { gas_lot } => Self::AnalyseCellGas {
                gas_lot: gas_lot.clone(),
            },
            Operation::TitrateCatholyte { lot, sample_kg } => Self::TitrateCatholyte {
                lot: lot.clone(),
                sample_kg: *sample_kg,
            },
            Operation::AbsorbChlorine {
                lime,
                lime_kg,
                gas,
                temperature_k,
                exposure_s,
                into,
                off_gas,
            } => Self::AbsorbChlorine {
                lime: lime.clone(),
                lime_kg: *lime_kg,
                gas: gas.clone(),
                temperature_k: *temperature_k,
                exposure_s: *exposure_s,
                into: into.clone(),
                off_gas: off_gas.clone(),
            },
            Operation::AssayAvailableChlorine { lot, sample_kg } => Self::AssayAvailableChlorine {
                lot: lot.clone(),
                sample_kg: *sample_kg,
            },
            // New backend operations are redacted until explicitly reviewed.
            _ => Self::ModelConfiguration,
        }
    }
}

impl From<Operation> for PlayerOperation {
    fn from(op: Operation) -> Self {
        Self::from(&op)
    }
}

impl PlayerOperation {
    /// Backend adapter: apparatus calibration is supplied by the application,
    /// never recovered from or serialized into the public notebook.
    pub fn to_lab_with_separation_model(
        &self,
        retained_liquid_fraction: f64,
        displacement_fraction: f64,
    ) -> Result<Operation, ResearchError> {
        if !(0.0..=1.0).contains(&retained_liquid_fraction)
            || !(0.0..=1.0).contains(&displacement_fraction)
        {
            return Err(ResearchError::Invalid(
                "invalid separation apparatus fractions".into(),
            ));
        }
        match self {
            Self::FilterWet {
                from,
                filtrate,
                paper,
            } => Ok(Operation::FilterWet {
                from: from.clone(),
                filtrate: filtrate.clone(),
                paper: paper.clone(),
                retained_liquid_fraction,
            }),
            Self::WashCrystals {
                paper,
                wash,
                waste,
                wash_water_kg,
            } => Ok(Operation::WashCrystals {
                paper: paper.clone(),
                wash: wash.clone(),
                waste: waste.clone(),
                wash_water_kg: *wash_water_kg,
                displacement_fraction,
            }),
            _ => self.to_lab(),
        }
    }

    /// Reuse a public procedure on an app-provided backend bench. Redacted model
    /// settings require the app's separate replay/configuration store.
    pub fn to_lab(&self) -> Result<Operation, ResearchError> {
        Ok(match self {
            Self::BurnInBellJar {
                sulfur_stock,
                nitre_stock,
                water_stock,
                jar,
                spoon,
                dish,
                sulfur_kg,
                nitre_kg,
                water_kg,
                seconds,
                temperature_k,
            } => Operation::BurnInBellJar {
                sulfur_stock: sulfur_stock.clone(),
                nitre_stock: nitre_stock.clone(),
                water_stock: water_stock.clone(),
                jar: jar.clone(),
                spoon: spoon.clone(),
                dish: dish.clone(),
                sulfur_kg: *sulfur_kg,
                nitre_kg: *nitre_kg,
                water_kg: *water_kg,
                seconds: *seconds,
                temperature_k: *temperature_k,
            },
            Self::TestSulfatePrecipitate {
                from,
                tube,
                barium,
                acid,
                aliquot_fraction,
                barium_m3,
                acid_m3,
            } => Operation::TestSulfatePrecipitate {
                from: from.clone(),
                tube: tube.clone(),
                barium: barium.clone(),
                acid: acid.clone(),
                aliquot_fraction: *aliquot_fraction,
                barium_m3: *barium_m3,
                acid_m3: *acid_m3,
            },
            Self::CalculateSulfateFraction {
                dish,
                titrant,
                titrant_mol_per_m3,
                sulfur_basis_kg,
                endpoint_tolerance_mol,
                endpoint_volume_m3,
            } => Operation::CalculateSulfateFraction {
                dish: dish.clone(),
                titrant: titrant.clone(),
                titrant_mol_per_m3: *titrant_mol_per_m3,
                sulfur_basis_kg: *sulfur_basis_kg,
                endpoint_tolerance_mol: *endpoint_tolerance_mol,
                endpoint_volume_m3: *endpoint_volume_m3,
            },
            Self::RunLeadChamberPilot { conditions } => Operation::RunLeadChamberPilot {
                conditions: *conditions,
            },
            Self::TestNitrousAbsorber { conditions } => Operation::TestNitrousAbsorber {
                conditions: *conditions,
            },
            Self::RunAmmoniaTestTower {
                vessel,
                lime_stock,
                steam_stock,
                absorber,
                conditions,
            } => Operation::RunAmmoniaTestTower {
                vessel: vessel.clone(),
                lime_stock: lime_stock.clone(),
                steam_stock: steam_stock.clone(),
                absorber: absorber.clone(),
                conditions: *conditions,
            },
            Self::RecordAmmoniaFactory { .. }
            | Self::RecordLimestoneFactory { .. }
            | Self::RecordLeadChamberFactory { .. } => {
                return Err(ResearchError::Invalid(
                    "factory observations cannot execute in the laboratory".into(),
                ));
            }
            Self::RecoverAmmoniaPilot {
                vessel,
                lime_stock,
                steam_stock,
                absorber,
                conditions,
            } => Operation::RecoverAmmoniaPilot {
                vessel: vessel.clone(),
                lime_stock: lime_stock.clone(),
                steam_stock: steam_stock.clone(),
                absorber: absorber.clone(),
                conditions: *conditions,
            },
            Self::DistillAmmonia {
                vessel,
                lime_stock,
                steam_stock,
                absorber,
                conditions,
            } => Operation::DistillAmmonia {
                vessel: vessel.clone(),
                lime_stock: lime_stock.clone(),
                steam_stock: steam_stock.clone(),
                absorber: absorber.clone(),
                conditions: *conditions,
            },
            Self::CalculateAmmoniaRecovery {
                absorber,
                titrant,
                initial_ammonium_mol,
                initial_acid_mol,
                titrant_mol_per_m3,
                endpoint_tolerance_mol,
                endpoint_volume_m3,
            } => Operation::CalculateAmmoniaRecovery {
                absorber: absorber.clone(),
                titrant: titrant.clone(),
                initial_ammonium_mol: *initial_ammonium_mol,
                initial_acid_mol: *initial_acid_mol,
                titrant_mol_per_m3: *titrant_mol_per_m3,
                endpoint_tolerance_mol: *endpoint_tolerance_mol,
                endpoint_volume_m3: *endpoint_volume_m3,
            },
            Self::DistillWithoutLime {
                vessel,
                steam_stock,
                absorber,
                gas_wash,
                conditions,
            } => Operation::DistillWithoutLime {
                vessel: vessel.clone(),
                steam_stock: steam_stock.clone(),
                absorber: absorber.clone(),
                gas_wash: gas_wash.clone(),
                conditions: *conditions,
            },
            Self::DistillWithLime {
                vessel,
                lime_stock,
                steam_stock,
                absorber,
                gas_wash,
                lime_kg,
                conditions,
            } => Operation::DistillWithLime {
                vessel: vessel.clone(),
                lime_stock: lime_stock.clone(),
                steam_stock: steam_stock.clone(),
                absorber: absorber.clone(),
                gas_wash: gas_wash.clone(),
                lime_kg: *lime_kg,
                conditions: *conditions,
            },
            Self::CalculateAmmoniaAmount {
                absorber,
                titrant,
                initial_acid_mol,
                titrant_mol_per_m3,
                endpoint_tolerance_mol,
                endpoint_volume_m3,
                sample_volume_m3,
            } => Operation::CalculateAmmoniaAmount {
                absorber: absorber.clone(),
                titrant: titrant.clone(),
                initial_acid_mol: *initial_acid_mol,
                titrant_mol_per_m3: *titrant_mol_per_m3,
                endpoint_tolerance_mol: *endpoint_tolerance_mol,
                endpoint_volume_m3: *endpoint_volume_m3,
                sample_volume_m3: *sample_volume_m3,
            },
            Self::RunPreheaterPilot {
                vessel,
                lime_stock,
                steam_stock,
                absorber,
                conditions,
            } => Operation::RunPreheaterPilot {
                vessel: vessel.clone(),
                lime_stock: lime_stock.clone(),
                steam_stock: steam_stock.clone(),
                absorber: absorber.clone(),
                conditions: *conditions,
            },
            Self::Transfer {
                from,
                to,
                fraction,
                selection,
            } => Operation::Transfer {
                from: from.clone(),
                to: to.clone(),
                fraction: *fraction,
                selection: *selection,
            },
            Self::WeighAdd {
                from,
                to,
                mass_kg,
                selection,
            } => Operation::WeighAdd {
                from: from.clone(),
                to: to.clone(),
                mass_kg: *mass_kg,
                selection: *selection,
            },
            Self::Mix { vessel } => Operation::Mix {
                vessel: vessel.clone(),
            },
            Self::SetBath {
                vessel,
                temperature_k,
            } => Operation::SetBath {
                vessel: vessel.clone(),
                temperature_k: *temperature_k,
            },
            Self::SetHeater {
                heater,
                vessel,
                power_w,
                evaporation_fraction,
            } => Operation::SetHeater {
                heater: heater.clone(),
                vessel: vessel.clone(),
                power_w: *power_w,
                evaporation_fraction: *evaporation_fraction,
            },
            Self::Advance { seconds } => Operation::Advance { seconds: *seconds },
            Self::Evaporate { vessel, water_kg } => Operation::Evaporate {
                vessel: vessel.clone(),
                water_kg: *water_kg,
            },
            Self::EvaporateFor {
                vessel,
                seconds,
                power_w,
            } => Operation::EvaporateFor {
                vessel: vessel.clone(),
                seconds: *seconds,
                power_w: *power_w,
            },
            Self::FlameTest { vessel } => Operation::FlameTest {
                vessel: vessel.clone(),
            },
            Self::FilterWet { .. } | Self::WashCrystals { .. } => {
                return Err(ResearchError::Invalid(
                    "wet separation requires backend apparatus configuration".into(),
                ));
            }
            Self::Dry { vessel } => Operation::Dry {
                vessel: vessel.clone(),
            },
            Self::Filter {
                from,
                filtrate,
                paper,
            } => Operation::Filter {
                from: from.clone(),
                filtrate: filtrate.clone(),
                paper: paper.clone(),
            },
            Self::Measure {
                vessel,
                instrument,
                tare_kg,
            } => Operation::Measure {
                vessel: vessel.clone(),
                instrument: instrument.clone(),
                tare_kg: *tare_kg,
            },
            Self::Calibrate {
                instrument,
                systematic_bias,
            } => Operation::Calibrate {
                instrument: instrument.clone(),
                systematic_bias: *systematic_bias,
            },
            Self::Indicate { vessel, indicator } => Operation::Indicate {
                vessel: vessel.clone(),
                indicator: *indicator,
            },
            Self::Observe { vessel } => Operation::Observe {
                vessel: vessel.clone(),
            },
            Self::SampleLot { from, to, mass_kg } => Operation::SampleLot {
                from: from.clone(),
                to: to.clone(),
                mass_kg: *mass_kg,
            },
            Self::FireCrucible {
                charge,
                pack,
                product,
                pack_residue,
                settings,
                flux,
            } => Operation::FireCrucible {
                charge: charge.clone(),
                pack: pack.clone(),
                product: product.clone(),
                pack_residue: pack_residue.clone(),
                settings: *settings,
                flux: flux.clone(),
            },
            Self::WeighLot { lot, instrument } => Operation::WeighLot {
                lot: lot.clone(),
                instrument: instrument.clone(),
            },
            Self::WashGlassware {
                vessels,
                water,
                water_kg,
            } => Operation::WashGlassware {
                vessels: vessels.clone(),
                water: water.clone(),
                water_kg: *water_kg,
            },
            Self::CarbonizeInRetort {
                charge,
                coke,
                tar,
                liquor,
                gas,
                settings,
            } => Operation::CarbonizeInRetort {
                charge: charge.clone(),
                coke: coke.clone(),
                tar: tar.clone(),
                liquor: liquor.clone(),
                gas: gas.clone(),
                settings: *settings,
            },
            Self::DigestInAcid {
                sample,
                acid,
                beaker,
                acid_m3,
                seconds,
            } => Operation::DigestInAcid {
                sample: sample.clone(),
                acid: acid.clone(),
                beaker: beaker.clone(),
                acid_m3: *acid_m3,
                seconds: *seconds,
            },
            Self::IgnitePrecipitate {
                paper,
                crucible,
                temperature_k,
                seconds,
            } => Operation::IgnitePrecipitate {
                paper: paper.clone(),
                crucible: crucible.clone(),
                temperature_k: *temperature_k,
                seconds: *seconds,
            },
            Self::CalculateIronFraction {
                balance,
                residue_kg,
                sample_kg,
            } => Operation::CalculateIronFraction {
                balance: balance.clone(),
                residue_kg: *residue_kg,
                sample_kg: *sample_kg,
            },
            Self::AddToBatch {
                from,
                batch,
                mass_kg,
            } => Operation::AddToBatch {
                from: from.clone(),
                batch: batch.clone(),
                mass_kg: *mass_kg,
            },
            Self::MeltBatch {
                batch,
                melt,
                settings,
            } => Operation::MeltBatch {
                batch: batch.clone(),
                melt: melt.clone(),
                settings: *settings,
            },
            Self::FormGlass {
                melt,
                piece,
                temperature_k,
            } => Operation::FormGlass {
                melt: melt.clone(),
                piece: piece.clone(),
                temperature_k: *temperature_k,
            },
            Self::AnnealGlass { piece, cooling } => Operation::AnnealGlass {
                piece: piece.clone(),
                cooling: *cooling,
            },
            Self::ObserveGlass { lot } => Operation::ObserveGlass { lot: lot.clone() },
            Self::CalcineLot {
                charge,
                product,
                settings,
            } => Operation::CalcineLot {
                charge: charge.clone(),
                product: product.clone(),
                settings: *settings,
            },
            Self::SlakeLime {
                lime,
                water,
                product,
                water_kg,
                settings,
            } => Operation::SlakeLime {
                lime: lime.clone(),
                water: water.clone(),
                product: product.clone(),
                water_kg: *water_kg,
                settings: *settings,
            },
            Self::AddToMortar {
                from,
                mortar,
                mass_kg,
            } => Operation::AddToMortar {
                from: from.clone(),
                mortar: mortar.clone(),
                mass_kg: *mass_kg,
            },
            Self::MouldSpecimens {
                mortar,
                prefix,
                shape,
                count,
                demould_s,
            } => Operation::MouldSpecimens {
                mortar: mortar.clone(),
                prefix: prefix.clone(),
                shape: *shape,
                count: *count,
                demould_s: *demould_s,
            },
            Self::CureSpecimens {
                specimens,
                curing,
                days,
            } => Operation::CureSpecimens {
                specimens: specimens.clone(),
                curing: *curing,
                days: *days,
            },
            Self::ObserveLime { lot } => Operation::ObserveLime { lot: lot.clone() },
            Self::TestStrength { specimen, mode } => Operation::TestStrength {
                specimen: specimen.clone(),
                mode: *mode,
            },
            Self::GenerateHclGas {
                salt,
                salt_kg,
                acid,
                acid_kg,
                residue,
                off_gas,
                settings,
            } => Operation::GenerateHclGas {
                salt: salt.clone(),
                salt_kg: *salt_kg,
                acid: acid.clone(),
                acid_kg: *acid_kg,
                residue: residue.clone(),
                off_gas: off_gas.clone(),
                settings: *settings,
            },
            Self::AbsorbHclGas {
                gas,
                absorbent,
                absorbent_kg,
                recovered_acid,
                residual_gas,
                settings,
            } => Operation::AbsorbHclGas {
                gas: gas.clone(),
                absorbent: absorbent.clone(),
                absorbent_kg: *absorbent_kg,
                recovered_acid: recovered_acid.clone(),
                residual_gas: residual_gas.clone(),
                settings: *settings,
            },
            Self::MixSuperphosphate {
                phosphate,
                phosphate_kg,
                acid,
                acid_kg,
                product,
            } => Operation::MixSuperphosphate {
                phosphate: phosphate.clone(),
                phosphate_kg: *phosphate_kg,
                acid: acid.clone(),
                acid_kg: *acid_kg,
                product: product.clone(),
            },
            Self::CureSuperphosphate { lot, days } => Operation::CureSuperphosphate {
                lot: lot.clone(),
                days: *days,
            },
            Self::CombineAmmoniaFeeds {
                from,
                into,
                mass_kg,
            } => Operation::CombineAmmoniaFeeds {
                from: from.clone(),
                into: into.clone(),
                mass_kg: *mass_kg,
            },
            Self::CrystallizeAmmoniumSulfate {
                liquor,
                liquor_kg,
                acid,
                acid_kg,
                crystals,
                mother_liquor,
                settings,
            } => Operation::CrystallizeAmmoniumSulfate {
                liquor: liquor.clone(),
                liquor_kg: *liquor_kg,
                acid: acid.clone(),
                acid_kg: *acid_kg,
                crystals: crystals.clone(),
                mother_liquor: mother_liquor.clone(),
                settings: *settings,
            },
            Self::ExtractPhosphorus {
                sample,
                sample_kg,
                extract,
                mode,
            } => Operation::ExtractPhosphorus {
                sample: sample.clone(),
                sample_kg: *sample_kg,
                extract: extract.clone(),
                mode: *mode,
            },
            Self::PrecipitatePhosphorus {
                extract,
                precipitate,
                magnesia_mg_mol,
                ammonia_nh3_mol,
            } => Operation::PrecipitatePhosphorus {
                extract: extract.clone(),
                precipitate: precipitate.clone(),
                magnesia_mg_mol: *magnesia_mg_mol,
                ammonia_nh3_mol: *ammonia_nh3_mol,
            },
            Self::IgnitePyrophosphate {
                precipitate,
                ignited,
                temperature_k,
            } => Operation::IgnitePyrophosphate {
                precipitate: precipitate.clone(),
                ignited: ignited.clone(),
                temperature_k: *temperature_k,
            },
            Self::CalculatePhosphorusFraction {
                pyrophosphate_kg,
                sample_kg,
                as_p2o5,
            } => Operation::CalculatePhosphorusFraction {
                pyrophosphate_kg: *pyrophosphate_kg,
                sample_kg: *sample_kg,
                as_p2o5: *as_p2o5,
            },
            Self::TitrateFertilizerAcid { lot, sample_kg } => Operation::TitrateFertilizerAcid {
                lot: lot.clone(),
                sample_kg: *sample_kg,
            },
            Self::AssayAmmonia { lot, sample_kg } => Operation::AssayAmmonia {
                lot: lot.clone(),
                sample_kg: *sample_kg,
            },
            Self::ObserveFertilizer { lot } => Operation::ObserveFertilizer { lot: lot.clone() },
            Self::AddToSoapPot { from, pot, mass_kg } => Operation::AddToSoapPot {
                from: from.clone(),
                pot: pot.clone(),
                mass_kg: *mass_kg,
            },
            Self::CausticizeLye {
                pot,
                lye,
                mud,
                settings,
            } => Operation::CausticizeLye {
                pot: pot.clone(),
                lye: lye.clone(),
                mud: mud.clone(),
                settings: *settings,
            },
            Self::SaponifyKettle { kettle, settings } => Operation::SaponifyKettle {
                kettle: kettle.clone(),
                settings: *settings,
            },
            Self::SaltOutSoap {
                kettle,
                salt,
                salt_kg,
                settings,
            } => Operation::SaltOutSoap {
                kettle: kettle.clone(),
                salt: salt.clone(),
                salt_kg: *salt_kg,
                settings: *settings,
            },
            Self::TakeOutSoap {
                kettle,
                soap,
                spent_lye,
            } => Operation::TakeOutSoap {
                kettle: kettle.clone(),
                soap: soap.clone(),
                spent_lye: spent_lye.clone(),
            },
            Self::DoseSoapSolution {
                bottle,
                solution,
                mass_kg,
            } => Operation::DoseSoapSolution {
                bottle: bottle.clone(),
                solution: solution.clone(),
                mass_kg: *mass_kg,
            },
            Self::TitrateLot {
                lot,
                sample_kg,
                method,
            } => Operation::TitrateLot {
                lot: lot.clone(),
                sample_kg: *sample_kg,
                method: *method,
            },
            Self::ObserveSoap { lot } => Operation::ObserveSoap { lot: lot.clone() },
            Self::PrepareElectroSolution {
                solvent,
                solvent_kg,
                salt,
                salt_kg,
                into,
            } => Operation::PrepareElectroSolution {
                solvent: solvent.clone(),
                solvent_kg: *solvent_kg,
                salt: salt.clone(),
                salt_kg: *salt_kg,
                into: into.clone(),
            },
            Self::AssembleDaniellCell {
                id,
                zinc_stock,
                zinc_kg,
                copper_stock,
                copper_kg,
                anolyte_stock,
                anolyte_kg,
                catholyte_stock,
                catholyte_kg,
                area_m2,
                gap_m,
                diaphragm_ohm,
                thermal_mode,
            } => Operation::AssembleDaniellCell {
                id: id.clone(),
                zinc_stock: zinc_stock.clone(),
                zinc_kg: *zinc_kg,
                copper_stock: copper_stock.clone(),
                copper_kg: *copper_kg,
                anolyte_stock: anolyte_stock.clone(),
                anolyte_kg: *anolyte_kg,
                catholyte_stock: catholyte_stock.clone(),
                catholyte_kg: *catholyte_kg,
                area_m2: *area_m2,
                gap_m: *gap_m,
                diaphragm_ohm: *diaphragm_ohm,
                thermal_mode: *thermal_mode,
            },
            Self::AssembleElectrolysisCell {
                id,
                anode_stock,
                anode_kg,
                cathode_stock,
                cathode_kg,
                bath_stock,
                bath_kg,
                area_m2,
                gap_m,
                stirred,
                thermal_mode,
            } => Operation::AssembleElectrolysisCell {
                id: id.clone(),
                anode_stock: anode_stock.clone(),
                anode_kg: *anode_kg,
                cathode_stock: cathode_stock.clone(),
                cathode_kg: *cathode_kg,
                bath_stock: bath_stock.clone(),
                bath_kg: *bath_kg,
                area_m2: *area_m2,
                gap_m: *gap_m,
                stirred: *stirred,
                thermal_mode: *thermal_mode,
            },
            Self::MeasureOpenCircuitVoltage {
                strings,
                wiring_ohm,
            } => Operation::MeasureOpenCircuitVoltage {
                strings: strings.clone(),
                wiring_ohm: *wiring_ohm,
            },
            Self::DischargeDaniellBattery {
                strings,
                wiring_ohm,
                load_mode,
                duration_s,
            } => Operation::DischargeDaniellBattery {
                strings: strings.clone(),
                wiring_ohm: *wiring_ohm,
                load_mode: *load_mode,
                duration_s: *duration_s,
            },
            Self::ElectrolyzeWithBattery {
                cell,
                strings,
                wiring_ohm,
                duration_s,
                h2_collector,
                o2_collector,
            } => Operation::ElectrolyzeWithBattery {
                cell: cell.clone(),
                strings: strings.clone(),
                wiring_ohm: *wiring_ohm,
                duration_s: *duration_s,
                h2_collector: h2_collector.clone(),
                o2_collector: o2_collector.clone(),
            },
            Self::ElectrolyzeWithPowerSupply {
                cell,
                drive,
                duration_s,
                h2_collector,
                o2_collector,
            } => Operation::ElectrolyzeWithPowerSupply {
                cell: cell.clone(),
                drive: *drive,
                duration_s: *duration_s,
                h2_collector: h2_collector.clone(),
                o2_collector: o2_collector.clone(),
            },
            Self::WeighElectroElectrode { cell, side } => Operation::WeighElectroElectrode {
                cell: cell.clone(),
                side: *side,
            },
            Self::MeasureElectroGasVolume {
                gas_lot,
                wet_over_water,
            } => Operation::MeasureElectroGasVolume {
                gas_lot: gas_lot.clone(),
                wet_over_water: *wet_over_water,
            },
            Self::DisassembleElectroCell {
                cell,
                anode_out,
                cathode_out,
                anolyte_out,
                catholyte_out,
            } => Operation::DisassembleElectroCell {
                cell: cell.clone(),
                anode_out: anode_out.clone(),
                cathode_out: cathode_out.clone(),
                anolyte_out: anolyte_out.clone(),
                catholyte_out: catholyte_out.clone(),
            },
            Self::ObserveElectro { target } => Operation::ObserveElectro {
                target: target.clone(),
            },
            Self::PourOrganic { from, to, mass_kg } => Operation::PourOrganic {
                from: from.clone(),
                to: to.clone(),
                mass_kg: *mass_kg,
            },
            Self::DistillCoalTar {
                source,
                charge_kg,
                receivers,
                residue,
                settings,
            } => Operation::DistillCoalTar {
                source: source.clone(),
                charge_kg: *charge_kg,
                receivers: receivers.clone(),
                residue: residue.clone(),
                settings: settings.clone(),
            },
            Self::DistillSpirit {
                charge,
                receivers,
                residue,
                settings,
            } => Operation::DistillSpirit {
                charge: charge.clone(),
                receivers: receivers.clone(),
                residue: residue.clone(),
                settings: settings.clone(),
            },
            Self::SampleAtTotalReflux {
                charge,
                sample,
                settings,
            } => Operation::SampleAtTotalReflux {
                charge: charge.clone(),
                sample: sample.clone(),
                settings: *settings,
            },
            Self::MeasureSpiritStrength { lot } => {
                Operation::MeasureSpiritStrength { lot: lot.clone() }
            }
            Self::CalculateStillStages {
                pot_fraction,
                distillate_fraction,
            } => Operation::CalculateStillStages {
                pot_fraction: *pot_fraction,
                distillate_fraction: *distillate_fraction,
            },
            Self::ObserveOrganic { lot } => Operation::ObserveOrganic { lot: lot.clone() },
            Self::CutCloth { fibre, to, mass_kg } => Operation::CutCloth {
                fibre: *fibre,
                to: to.clone(),
                mass_kg: *mass_kg,
            },
            Self::OilCloth { cloth, spent } => Operation::OilCloth {
                cloth: cloth.clone(),
                spent: spent.clone(),
            },
            Self::MordantCloth {
                cloth,
                mordant,
                mordant_owf,
                tartar_owf,
                spent,
            } => Operation::MordantCloth {
                cloth: cloth.clone(),
                mordant: *mordant,
                mordant_owf: *mordant_owf,
                tartar_owf: *tartar_owf,
                spent: spent.clone(),
            },
            Self::DyeCloth {
                cloth,
                dyestuff,
                dye_owf,
                lime_share,
                low_temperature,
                spent,
            } => Operation::DyeCloth {
                cloth: cloth.clone(),
                dyestuff: *dyestuff,
                dye_owf: *dye_owf,
                lime_share: *lime_share,
                low_temperature: *low_temperature,
                spent: spent.clone(),
            },
            Self::SoapCloth { cloth, spent } => Operation::SoapCloth {
                cloth: cloth.clone(),
                spent: spent.clone(),
            },
            Self::TestLightFastness {
                cloth,
                piece,
                piece_kg,
                weeks,
            } => Operation::TestLightFastness {
                cloth: cloth.clone(),
                piece: piece.clone(),
                piece_kg: *piece_kg,
                weeks: *weeks,
            },
            Self::TestWashingFastness {
                cloth,
                piece,
                piece_kg,
            } => Operation::TestWashingFastness {
                cloth: cloth.clone(),
                piece: piece.clone(),
                piece_kg: *piece_kg,
            },
            Self::TestRubbingFastness {
                cloth,
                piece,
                piece_kg,
            } => Operation::TestRubbingFastness {
                cloth: cloth.clone(),
                piece: piece.clone(),
                piece_kg: *piece_kg,
            },
            Self::ObserveDye { target } => Operation::ObserveDye {
                target: target.clone(),
            },
            Self::PrepareSaltBrine {
                solvent,
                solvent_kg,
                salt,
                salt_kg,
                into,
            } => Operation::PrepareSaltBrine {
                solvent: solvent.clone(),
                solvent_kg: *solvent_kg,
                salt: salt.clone(),
                salt_kg: *salt_kg,
                into: into.clone(),
            },
            Self::AssembleDiaphragmCell {
                cell,
                anode,
                anode_kg,
                cathode,
                cathode_kg,
                catholyte,
                catholyte_kg,
                anolyte,
                anolyte_kg,
                box_salt,
                box_salt_kg,
            } => Operation::AssembleDiaphragmCell {
                cell: cell.clone(),
                anode: anode.clone(),
                anode_kg: *anode_kg,
                cathode: cathode.clone(),
                cathode_kg: *cathode_kg,
                catholyte: catholyte.clone(),
                catholyte_kg: *catholyte_kg,
                anolyte: anolyte.clone(),
                anolyte_kg: *anolyte_kg,
                box_salt: box_salt.clone(),
                box_salt_kg: *box_salt_kg,
            },
            Self::RunDiaphragmCell {
                cell,
                current_a,
                duration_s,
                temperature_k,
                anode_gas,
                cathode_gas,
            } => Operation::RunDiaphragmCell {
                cell: cell.clone(),
                current_a: *current_a,
                duration_s: *duration_s,
                temperature_k: *temperature_k,
                anode_gas: anode_gas.clone(),
                cathode_gas: cathode_gas.clone(),
            },
            Self::AnalyseCellGas { gas_lot } => Operation::AnalyseCellGas {
                gas_lot: gas_lot.clone(),
            },
            Self::TitrateCatholyte { lot, sample_kg } => Operation::TitrateCatholyte {
                lot: lot.clone(),
                sample_kg: *sample_kg,
            },
            Self::AbsorbChlorine {
                lime,
                lime_kg,
                gas,
                temperature_k,
                exposure_s,
                into,
                off_gas,
            } => Operation::AbsorbChlorine {
                lime: lime.clone(),
                lime_kg: *lime_kg,
                gas: gas.clone(),
                temperature_k: *temperature_k,
                exposure_s: *exposure_s,
                into: into.clone(),
                off_gas: off_gas.clone(),
            },
            Self::AssayAvailableChlorine { lot, sample_kg } => Operation::AssayAvailableChlorine {
                lot: lot.clone(),
                sample_kg: *sample_kg,
            },
            Self::ReceiveLot { .. } => {
                return Err(ResearchError::Invalid(
                    "a received lot comes from outside the bench".into(),
                ));
            }
            Self::ModelConfiguration => {
                return Err(ResearchError::Invalid(
                    "redacted model configuration requires backend settings".into(),
                ));
            }
        })
    }
}
