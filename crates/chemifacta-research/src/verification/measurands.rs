//! NOTE2c: what each reading measures, how, and which check a validation of
//! it needs (docs/design/note2-verification.md 決定 1). A reading of an
//! instrument that is not in the table counts for nothing (it is never let
//! through): a test lists every instrument of every bench and every value
//! worked from readings.

/// How a quantity was measured.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Technique {
    Balance,
    Thermometer,
    PhMeter,
    VolumeGauge,
    GasMeter,
    EnergyMeter,
    Voltmeter,
    Ammeter,
    Hydrometry,
    /// FERM1: the rotation of polarised light in a sugar solution.
    Polarimetry,
    /// A count worked from a column's calibration readings.
    StageCalculation,
    ConcentrationMeter,
    NoxMeter,
    StrengthTester,
    /// A plant's or pilot's own meters.
    PlantReadout,
    Titrimetry,
    /// A titration whose procedure holds its own blank.
    TitrimetryWithBlank,
    Gravimetry,
    /// Absorbing and measuring the volumes left (Hempel).
    GasVolumetry,
    /// The absorber test's recovery of nitrous gas.
    NitrousAbsorption,
    /// Looking: colours, precipitates, feels.
    Sight,
    Indicator,
}

/// What a validation of a reading needs besides a prior prediction and an
/// independent sample (V3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Check {
    /// A calibrated instrument (which every validation needs).
    Calibration,
    /// A blank of the same run (a chemical analysis).
    SameRunBlank,
    /// The procedure's own blank.
    BuiltInBlank,
    /// A negative or positive control (an observation).
    Control,
}

impl Technique {
    pub fn check(self) -> Check {
        use Technique as T;
        match self {
            T::Balance
            | T::Thermometer
            | T::PhMeter
            | T::VolumeGauge
            | T::GasMeter
            | T::EnergyMeter
            | T::Voltmeter
            | T::Ammeter
            | T::Hydrometry
            | T::Polarimetry
            | T::StageCalculation
            | T::ConcentrationMeter
            | T::NoxMeter
            | T::StrengthTester
            | T::PlantReadout => Check::Calibration,
            T::Titrimetry | T::Gravimetry | T::GasVolumetry | T::NitrousAbsorption => {
                Check::SameRunBlank
            }
            T::TitrimetryWithBlank => Check::BuiltInBlank,
            T::Sight | T::Indicator => Check::Control,
        }
    }
}

/// One instrument ID of the readings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InstrumentFacts {
    /// The quantity read.
    pub quantity: &'static str,
    pub technique: Technique,
    /// A reading of a quantity taken by a physical instrument means what the
    /// operation that read it makes it mean (the mass of a poured piece is
    /// not the mass of a cured one).
    pub by_operation: bool,
    /// The bottle read is part of what is measured (free or fixed ammonia
    /// from the pre-heater's bottles).
    pub by_vessel: bool,
    /// Instruments whose reading of nothing is this reading's blank.
    pub blanks: &'static [&'static str],
}

const fn physical(quantity: &'static str, technique: Technique) -> InstrumentFacts {
    InstrumentFacts {
        quantity,
        technique,
        by_operation: true,
        by_vessel: false,
        blanks: &[],
    }
}

/// A named value (worked from readings, or a plant's), with its blanks.
const fn named(
    quantity: &'static str,
    technique: Technique,
    blanks: &'static [&'static str],
) -> InstrumentFacts {
    InstrumentFacts {
        quantity,
        technique,
        by_operation: false,
        by_vessel: false,
        blanks,
    }
}

/// The table.
pub fn instrument_facts(id: &str) -> Option<InstrumentFacts> {
    use Technique as T;
    use chemifacta_lab::{
        aluminium, ammonia_recovery as ammonia, bayer, cellulose, chlor_alkali as salt, coal_gas,
        copper_fire as fire, copper_refining as copper, copper_wet as wet, dry_plate,
        fermentation as ferm, fertilizer, food, high_pressure as hp, lead_acid as accumulator,
        leclanche as dry_cell, metallurgy, nickel, nitric, nuclear, organic, pharma, photo,
        potmaterials, preheater, provisions, resin, rubber, silicon, soap, sulfuric_acid as acid,
    };
    let mass = || physical("mass", T::Balance);
    let temperature = || physical("temperature", T::Thermometer);
    let volume = || physical("volume", T::VolumeGauge);
    let plant = |quantity| named(quantity, T::PlantReadout, &[]);
    let hp_fraction =
        |quantity, technique, blank: &'static [&'static str]| named(quantity, technique, blank);
    Some(match id {
        // Balances, thermometers, pH meters, volumes and meters.
        "balance"
        | "met-balance"
        | "cer-balance"
        | "lime-balance"
        | chemifacta_lab::lead::BALANCE
        | chemifacta_lab::zinc::BALANCE
        | chemifacta_lab::tin::BALANCE
        | chemifacta_lab::mercury::BALANCE
        | chemifacta_lab::copper::BALANCE
        | "dye-balance"
        | "elec-balance"
        | "fert-balance"
        | "hp-balance"
        | "hp-analytical-balance"
        | nitric::BALANCE
        | "organic-balance"
        | "petroleum-balance"
        | "recovery-balance"
        | "rubber-balance"
        | resin::BALANCE
        | resin::ABSORPTION_METER
        | cellulose::BALANCE
        | ferm::BALANCE
        | pharma::BALANCE
        | food::BALANCE
        | "soap-balance" => mass(),
        "client-inspection-mass" => physical("inspected_mass", T::Balance),
        "thermometer"
        | "elec-thermometer"
        | "fert-thermometer"
        | "hp-thermometer"
        | nitric::THERMOMETER
        | "organic-thermometer"
        | "petroleum-thermometer"
        | "rubber-thermometer"
        | resin::THERMOMETER
        | cellulose::THERMOMETER
        | ferm::THERMOMETER
        | pharma::THERMOMETER
        | food::THERMOMETER => temperature(),
        "petroleum-fire-tester" => physical("fire_point", T::Thermometer),
        "ph-meter" | "met-ph" | "recovery-ph" | "sulfuric-ph" => physical("ph", T::PhMeter),
        "volume-meter" | "recovery-volume" | "sulfuric-volume" | "elec-gas-burette" => volume(),
        salt::BURETTE
        | fertilizer::BURETTE
        | hp::BURETTE
        | nitric::BURETTE
        | soap::BURETTE
        | ferm::BURETTE
        | pharma::BURETTE
        | food::BURETTE => volume(),
        "hp-gas-meter" => physical("gas_volume", T::GasMeter),
        "hp-electricity-meter" | cellulose::ELECTRICITY_METER => {
            physical("electricity", T::EnergyMeter)
        }
        "hp-steam-meter" => physical("steam", T::EnergyMeter),
        "elec-voltmeter" => physical("voltage", T::Voltmeter),
        "elec-ammeter" => physical("current", T::Ammeter),
        organic::HYDROMETER | "petroleum-hydrometer" | ferm::HYDROMETER | pharma::HYDROMETER => {
            physical("specific_gravity", T::Hydrometry)
        }
        ferm::BALLING => physical("balling_fraction", T::Hydrometry),
        ferm::ETHANOL_FRACTION => named("ethanol_fraction", T::Hydrometry, &[]),
        ferm::ACETIC_FRACTION => named("acetic_fraction", T::TitrimetryWithBlank, &[]),
        ferm::REDUCING_SUGAR => named("reducing_sugar", T::TitrimetryWithBlank, &[]),
        ferm::POLARIMETER => physical("optical_rotation", T::Polarimetry),
        ferm::REFRACTOMETER => physical("refractometer_scale", T::ConcentrationMeter),
        ferm::CALORIMETER => physical("fermentation_heat", T::EnergyMeter),
        pharma::MELTING_APPARATUS => physical("melting_point", T::Thermometer),
        pharma::ASH_BALANCE => physical("ash_fraction", T::Balance),
        pharma::CALORIMETER | food::CALORIMETER => physical("reaction_heat", T::EnergyMeter),
        food::REFRACTOMETER => physical("refractometer_scale", T::ConcentrationMeter),
        food::POLARIMETER => physical("optical_rotation", T::Polarimetry),
        food::ALKALINITY => physical("alkalinity_fraction", T::ConcentrationMeter),
        food::REDUCING => physical("reducing_sugar_fraction", T::ConcentrationMeter),
        food::COLORIMETER => physical("colour_fraction", T::ConcentrationMeter),
        food::ASH_BALANCE => physical("ash_fraction", T::Balance),
        food::MOISTURE_BALANCE => physical("moisture_fraction", T::Balance),
        food::CHAR_TEST => physical("char_test_fraction", T::ConcentrationMeter),
        // HP1e: the nitric hydrometer reads a density; the strength worked
        // from it and the titrated strengths stay apart.
        nitric::HYDROMETER | resin::DENSITY_METER | cellulose::DENSITY_METER => {
            physical("density", T::Hydrometry)
        }
        nitric::DENSITY_FRACTION => named("nitric_density_fraction", T::Hydrometry, &[]),
        nitric::ACID_FRACTION => named(
            "nitric_acid_fraction",
            T::Titrimetry,
            &[nitric::ACID_FRACTION],
        ),
        nitric::FREE_ACID_FRACTION => named(
            "free_sulfuric_acid_fraction",
            T::Titrimetry,
            &[nitric::FREE_ACID_FRACTION],
        ),
        organic::STRENGTH => named("ethanol_fraction", T::Hydrometry, &[]),
        organic::STAGES => named("still_stages", T::StageCalculation, &[]),
        "lime-testing-machine" | resin::TENSILE_METER | cellulose::TENSILE_METER => {
            physical("strength", T::StrengthTester)
        }
        cellulose::WET_TENSILE_METER => physical("wet_strength", T::StrengthTester),
        cellulose::ELONGATION_METER => physical("elongation", T::StrengthTester),
        cellulose::SALT_METER => physical("salt_index", T::ConcentrationMeter),
        cellulose::DS_METER => physical("xanthate_ds", T::ConcentrationMeter),
        resin::ELECTROMETER => physical("surface_resistivity", T::Voltmeter),
        "recovery-concentration-meter" => physical("ammonia_concentration", T::ConcentrationMeter),
        ammonia::TOWER_INLET_CONCENTRATION => {
            named("tower_inlet_concentration", T::ConcentrationMeter, &[])
        }
        ammonia::TOWER_OUTLET_CONCENTRATION => {
            named("tower_outlet_concentration", T::ConcentrationMeter, &[])
        }
        // The study screen's tower blank runs without ammonia and reads its
        // inlet.
        ammonia::TOWER_EFFICIENCY => named(
            "tower_stage_efficiency",
            T::ConcentrationMeter,
            &[ammonia::TOWER_INLET_CONCENTRATION],
        ),
        ammonia::TOWER_HETP => named(
            "tower_hetp",
            T::ConcentrationMeter,
            &[ammonia::TOWER_INLET_CONCENTRATION],
        ),
        ammonia::TOWER_STRIPPING_RECOVERY => named(
            "tower_stripping_recovery",
            T::ConcentrationMeter,
            &[ammonia::TOWER_INLET_CONCENTRATION],
        ),
        "nitrous-gas-meter" => physical("nitrous_gas", T::NoxMeter),
        acid::ABSORBER_INLET => named("nitrous_inlet", T::NoxMeter, &[]),
        acid::ABSORBER_RECOVERY => named(
            "nitrous_absorber_recovery",
            T::NitrousAbsorption,
            &[acid::ABSORBER_INLET],
        ),
        // The pilot plants' meters.
        acid::PILOT_CONVERSION => plant("pilot_conversion"),
        acid::PILOT_ACID_STRENGTH => plant("pilot_acid_strength"),
        acid::PILOT_NITRE => plant("pilot_nitre"),
        acid::PILOT_EXIT_NOX => plant("pilot_exit_nox"),
        acid::PILOT_ABSORBER_INLET => plant("pilot_absorber_inlet_nox"),
        acid::PILOT_NOX_RECOVERY => plant("pilot_nox_recovery"),
        "lead-chamber-pilot-exit-so2" => plant("pilot_exit_so2"),
        preheater::PILOT_LIME_STAGE_CARBONATE => plant("pilot_lime_stage_carbonate"),
        preheater::PILOT_LIMESTONE => plant("pilot_limestone_per_tonne"),
        "pilot-preheater-co2" => plant("pilot_preheater_co2"),
        ammonia::PILOT_TOTAL_RECOVERY => plant("pilot_total_recovery"),
        ammonia::PILOT_RECOVERED_CONCENTRATION => plant("pilot_recovered_concentration"),
        // Chemical analyses.
        metallurgy::ANALYSIS => named("iron_fraction", T::Gravimetry, &[metallurgy::ANALYSIS]),
        metallurgy::LEAD_ANALYSIS => named("lead_fraction", T::Gravimetry, &[]),
        metallurgy::SILVER_ANALYSIS => named("silver_fraction", T::Gravimetry, &[]),
        metallurgy::ZINC_ANALYSIS => named("zinc_fraction", T::Gravimetry, &[]),
        metallurgy::TIN_ANALYSIS => named("tin_fraction", T::Gravimetry, &[]),
        metallurgy::MERCURY_ANALYSIS => named("mercury_fraction", T::Gravimetry, &[]),
        copper::ANODE_LOSS => named("anode_loss", T::Gravimetry, &[]),
        copper::CATHODE_GAIN => named("cathode_gain", T::Gravimetry, &[]),
        copper::CURRENT_EFFICIENCY => named("current_efficiency", T::Gravimetry, &[]),
        ammonia::ANALYSIS => named(
            "ammonia_recovered",
            T::Titrimetry,
            &[ammonia::ANALYSIS, ammonia::TOWER_INLET_CONCENTRATION],
        ),
        preheater::AMMONIA_ANALYSIS => InstrumentFacts {
            by_vessel: true,
            ..named(
                "ammonia_in_bottle",
                T::Titrimetry,
                &[preheater::AMMONIA_ANALYSIS],
            )
        },
        acid::ANALYSIS => named("sulfate_fraction", T::Titrimetry, &[acid::ANALYSIS]),
        rubber::SULPHUR_ASSAY => named("combined_sulphur", T::Gravimetry, &[rubber::SULPHUR_ASSAY]),
        fertilizer::PHOSPHORUS_ANALYSIS => named(
            "phosphorus",
            T::Gravimetry,
            &[fertilizer::PHOSPHORUS_ANALYSIS],
        ),
        soap::SAPONIFICATION_VALUE => named("saponification_value", T::TitrimetryWithBlank, &[]),
        soap::ACID_VALUE => named("acid_value", T::Titrimetry, &[soap::ACID_VALUE]),
        soap::FREE_ALKALI => named("free_alkali", T::Titrimetry, &[soap::FREE_ALKALI]),
        hp::AMMONIA_FRACTION => hp_fraction("gas_ammonia", T::Titrimetry, &[hp::AMMONIA_FRACTION]),
        hp::WATER_FRACTION => hp_fraction("gas_water", T::Gravimetry, &[hp::WATER_FRACTION]),
        hp::CARBON_DIOXIDE_FRACTION => hp_fraction(
            "gas_carbon_dioxide",
            T::GasVolumetry,
            &[hp::CARBON_DIOXIDE_FRACTION],
        ),
        hp::OXYGEN_FRACTION => hp_fraction("gas_oxygen", T::GasVolumetry, &[hp::OXYGEN_FRACTION]),
        hp::HYDROGEN_FRACTION => {
            hp_fraction("gas_hydrogen", T::GasVolumetry, &[hp::HYDROGEN_FRACTION])
        }
        hp::RESIDUE_FRACTION => {
            hp_fraction("gas_residue", T::GasVolumetry, &[hp::RESIDUE_FRACTION])
        }
        // HP1f: the coal gas bench's Hempel burette with a cuprous chloride
        // pipette.
        coal_gas::CARBON_MONOXIDE_FRACTION => hp_fraction(
            "gas_carbon_monoxide",
            T::GasVolumetry,
            &[coal_gas::CARBON_MONOXIDE_FRACTION],
        ),
        // HP1f-1.2: the same quantity by iodine pentoxide and a back
        // titration.
        coal_gas::TRACE_CARBON_MONOXIDE_FRACTION => hp_fraction(
            "gas_carbon_monoxide",
            T::Titrimetry,
            &[coal_gas::TRACE_CARBON_MONOXIDE_FRACTION],
        ),
        // ADV1b: the lead-acid bench's hydrometer reads a specific gravity at the liquid's own
        // temperature; the titration is read as a calibrated concentration instrument
        // [simplification: no blank test yet].
        accumulator::HYDROMETER => physical("specific_gravity", T::Hydrometry),
        accumulator::ACID_TITRATION => {
            named("accumulator_acid_fraction", T::ConcentrationMeter, &[])
        }
        // ADV1f: the two analyses of a manganese ore [simplification: no blank tests yet].
        dry_cell::MANGANESE_ASSAY => {
            named("ore_manganese_dioxide_fraction", T::ConcentrationMeter, &[])
        }
        dry_cell::IRON_ASSAY => named("ore_iron_fraction", T::ConcentrationMeter, &[]),
        // ADV1f-2: the analyses of a nickel sample [simplification: no blank tests yet].
        nickel::NICKEL_ASSAY => named("sample_nickel_fraction", T::ConcentrationMeter, &[]),
        nickel::IRON_ASSAY => named("sample_iron_fraction", T::ConcentrationMeter, &[]),
        nickel::SULFUR_ASSAY => named("sample_sulfur_fraction", T::ConcentrationMeter, &[]),
        // ELEC4b: the aluminium bench's two bath analyses are read as calibrated concentration
        // instruments [simplification: no blank tests yet].
        aluminium::ASSAY_ALUMINA => {
            named("smelter_bath_alumina_fraction", T::ConcentrationMeter, &[])
        }
        aluminium::ASSAY_RATIO => named("smelter_bath_cryolite_ratio", T::ConcentrationMeter, &[]),
        // ELEC4d: the wet analyses of the Bayer bench, read as calibrated concentration
        // instruments [simplification: no blank tests yet].
        bayer::ASSAY_SOLID_ALUMINA => named("bayer_alumina_fraction", T::ConcentrationMeter, &[]),
        bayer::ASSAY_SOLID_SILICA => {
            named("bayer_reactive_silica_fraction", T::ConcentrationMeter, &[])
        }
        bayer::ASSAY_SOLID_IRON => named("bayer_iron_oxide_fraction", T::ConcentrationMeter, &[]),
        bayer::ASSAY_LIQUOR_CAUSTIC => named("bayer_caustic_molality", T::ConcentrationMeter, &[]),
        bayer::ASSAY_LIQUOR_RATIO => named("bayer_alumina_soda_ratio", T::ConcentrationMeter, &[]),
        // ELEC4e: the analyses of the anode and fluoride bench, read the same way.
        potmaterials::ASSAY_ASH => named("anode_ash_fraction", T::ConcentrationMeter, &[]),
        potmaterials::ASSAY_SULFUR => named("anode_sulfur_fraction", T::ConcentrationMeter, &[]),
        potmaterials::ASSAY_VOLATILE => {
            named("anode_volatile_fraction", T::ConcentrationMeter, &[])
        }
        potmaterials::ASSAY_CRYOLITE => {
            named("fluoride_cryolite_fraction", T::ConcentrationMeter, &[])
        }
        potmaterials::ASSAY_ALUMINIUM_FLUORIDE => named(
            "fluoride_aluminium_fluoride_fraction",
            T::ConcentrationMeter,
            &[],
        ),
        potmaterials::ASSAY_ALUMINA => {
            named("fluoride_alumina_fraction", T::ConcentrationMeter, &[])
        }
        potmaterials::ASSAY_HYDROFLUORIC => {
            named("hydrofluoric_acid_fraction", T::ConcentrationMeter, &[])
        }
        // NUC1b.1: the three radiation detectors give a rate (or a current) with its
        // statistical uncertainty; background counts are their own runs [simplification:
        // read as concentration-type instruments, no blank test].
        nuclear::ELECTROSCOPE => named("electroscope_discharge_rate", T::ConcentrationMeter, &[]),
        nuclear::IONIZATION_CHAMBER => {
            named("ionization_chamber_current", T::ConcentrationMeter, &[])
        }
        nuclear::GEIGER_COUNTER => named("geiger_count_rate", T::ConcentrationMeter, &[]),
        // ADV1c: the densitometer reads an optical density, the reflectometer the light a film
        // passes and returns [simplification: no blank test yet].
        // ADV1f-3: the analyses of the bromide salt [simplification: no blank tests yet].
        // FERM3: the provisions bench [simplification: no blank tests].
        provisions::JELLY_TESTER => physical("jelly_strength", T::StrengthTester),
        provisions::ASH_ASSAY => physical("ash_fraction", T::Balance),
        provisions::MOISTURE_BALANCE => physical("moisture_fraction", T::Balance),
        provisions::SALT_ASSAY => physical("salt_in_water_fraction", T::ConcentrationMeter),
        provisions::ACID_ASSAY => physical("acid_in_water_fraction", T::ConcentrationMeter),
        provisions::HYGROMETER => physical("water_activity", T::ConcentrationMeter),
        dry_plate::BROMINE_ASSAY => named("sample_bromine_fraction", T::ConcentrationMeter, &[]),
        dry_plate::CHLORINE_ASSAY => named("sample_chlorine_fraction", T::ConcentrationMeter, &[]),
        photo::DENSITOMETER => named("optical_density", T::ConcentrationMeter, &[]),
        photo::REFLECTOMETER => named("film_light_fraction", T::ConcentrationMeter, &[]),
        // ADV1d: the silicon bench's meters [simplification: no blank tests yet].
        silicon::ENERGY_METER => named("furnace_electricity", T::EnergyMeter, &[]),
        silicon::GAS_BURETTE => named("hydrogen_volume", T::GasMeter, &[]),
        silicon::CHLORIDE_TITRATOR => named("chloride_fraction", T::ConcentrationMeter, &[]),
        silicon::HEAD_THERMOMETER => named("head_temperature", T::Thermometer, &[]),
        // ELEC3b: the refining bench's analyses are read as calibrated
        // concentration instruments [simplification: no blank tests yet].
        copper::BATH_COPPER => named("bath_copper_concentration", T::ConcentrationMeter, &[]),
        copper::BATH_ACID => named("bath_free_acid_concentration", T::ConcentrationMeter, &[]),
        copper::BATH_ARSENIC => named("bath_arsenic_concentration", T::ConcentrationMeter, &[]),
        copper::BATH_NICKEL => named("bath_nickel_concentration", T::ConcentrationMeter, &[]),
        copper::BATH_IRON => named("bath_iron_concentration", T::ConcentrationMeter, &[]),
        copper::BATH_CHLORIDE => named("bath_chloride_concentration", T::ConcentrationMeter, &[]),
        copper::SOLID_COPPER => named("solid_copper_fraction", T::ConcentrationMeter, &[]),
        copper::SOLID_SILVER => named("solid_silver_fraction", T::ConcentrationMeter, &[]),
        copper::SOLID_GOLD => named("solid_gold_fraction", T::ConcentrationMeter, &[]),
        copper::SOLID_ARSENIC => named("solid_arsenic_fraction", T::ConcentrationMeter, &[]),
        copper::SOLID_ANTIMONY => named("solid_antimony_fraction", T::ConcentrationMeter, &[]),
        copper::SOLID_NICKEL => named("solid_nickel_fraction", T::ConcentrationMeter, &[]),
        copper::SOLID_IRON => named("solid_iron_fraction", T::ConcentrationMeter, &[]),
        copper::SOLID_LEAD => named("solid_lead_fraction", T::ConcentrationMeter, &[]),
        // MET2a: the wet copper bench's analyses, read as calibrated
        // concentration instruments [simplification: no blank tests yet].
        wet::LIQUOR_COPPER => named("liquor_copper_concentration", T::ConcentrationMeter, &[]),
        wet::LIQUOR_ACID => named("liquor_free_acid_concentration", T::ConcentrationMeter, &[]),
        wet::LIQUOR_IRON_II => named("liquor_iron_ii_concentration", T::ConcentrationMeter, &[]),
        wet::LIQUOR_IRON_III => named("liquor_iron_iii_concentration", T::ConcentrationMeter, &[]),
        wet::LIQUOR_CHLORIDE => named("liquor_chloride_concentration", T::ConcentrationMeter, &[]),
        wet::SOLID_COPPER => named("wet_solid_copper_fraction", T::ConcentrationMeter, &[]),
        wet::SOLID_IRON => named("wet_solid_iron_fraction", T::ConcentrationMeter, &[]),
        wet::SOLID_CHLORINE => named("wet_solid_chlorine_fraction", T::ConcentrationMeter, &[]),
        wet::SOLID_SILICON => named("wet_solid_silicon_fraction", T::ConcentrationMeter, &[]),
        // MET2b: the fire-refining bench's analyses of a sample, read as calibrated
        // concentration instruments [simplification: no blank tests yet].
        fire::SAMPLE_COPPER => named("fire_sample_copper_fraction", T::ConcentrationMeter, &[]),
        fire::SAMPLE_IRON => named("fire_sample_iron_fraction", T::ConcentrationMeter, &[]),
        fire::SAMPLE_NICKEL => named("fire_sample_nickel_fraction", T::ConcentrationMeter, &[]),
        fire::SAMPLE_LEAD => named("fire_sample_lead_fraction", T::ConcentrationMeter, &[]),
        fire::SAMPLE_ARSENIC => named("fire_sample_arsenic_fraction", T::ConcentrationMeter, &[]),
        fire::SAMPLE_ANTIMONY => named("fire_sample_antimony_fraction", T::ConcentrationMeter, &[]),
        fire::SAMPLE_SILVER => named("fire_sample_silver_fraction", T::ConcentrationMeter, &[]),
        fire::SAMPLE_GOLD => named("fire_sample_gold_fraction", T::ConcentrationMeter, &[]),
        fire::SAMPLE_SILICON => named("fire_sample_silicon_fraction", T::ConcentrationMeter, &[]),
        fire::SAMPLE_OXYGEN => named("fire_sample_oxygen_fraction", T::ConcentrationMeter, &[]),
        salt::NAOH_FRACTION => named(
            "sodium_hydroxide_fraction",
            T::Titrimetry,
            &[salt::NAOH_FRACTION],
        ),
        salt::NAOH_CONCENTRATION => named(
            "sodium_hydroxide_concentration",
            T::Titrimetry,
            &[salt::NAOH_CONCENTRATION],
        ),
        salt::NACL_FRACTION => named(
            "sodium_chloride_fraction",
            T::Titrimetry,
            &[salt::NACL_FRACTION],
        ),
        salt::NACL_CONCENTRATION => named(
            "sodium_chloride_concentration",
            T::Titrimetry,
            &[salt::NACL_CONCENTRATION],
        ),
        // Worked from the catholyte titration: its blank is that titration's.
        salt::CURRENT_EFFICIENCY => {
            named("current_efficiency", T::Titrimetry, &[salt::NAOH_FRACTION])
        }
        salt::AVAILABLE_CHLORINE => named(
            "available_chlorine",
            T::Titrimetry,
            &[salt::AVAILABLE_CHLORINE],
        ),
        salt::GAS_CHLORINE_SHARE => named(
            "cell_gas_chlorine",
            T::GasVolumetry,
            &[salt::GAS_CHLORINE_SHARE],
        ),
        salt::GAS_CARBON_DIOXIDE_SHARE => named(
            "cell_gas_carbon_dioxide",
            T::GasVolumetry,
            &[salt::GAS_CARBON_DIOXIDE_SHARE],
        ),
        salt::GAS_OXYGEN_SHARE => named(
            "cell_gas_oxygen",
            T::GasVolumetry,
            &[salt::GAS_OXYGEN_SHARE],
        ),
        salt::GAS_RESIDUE_SHARE => named(
            "cell_gas_residue",
            T::GasVolumetry,
            &[salt::GAS_RESIDUE_SHARE],
        ),
        _ => return None,
    })
}
