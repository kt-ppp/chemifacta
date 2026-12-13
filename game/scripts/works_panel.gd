extends VBoxContainer
## MET1d-1 「施設を建てる」 (docs/design/met1d-iron-industry.md 「画面（MET1d-1）」
## and the coordinator's decision Q3): the right-hand section of the 資源の調査
## map mode under the mines' section. The player chooses 「伐採所」「炭焼き窯」
## 「コークス炉」, its daily amount (and a kiln's final temperature) and builds it
## at the selected point; the estimate uses the mines' sentences. A built works
## is shown in the 「工場」 list of the regional inventory (`add_works_rows`).
## The native session keeps the rules and returns numbers and codes; this
## panel builds the sentences from the catalog.
const View = preload("res://scripts/research_notebook.gd")
const Bar = preload("res://scripts/sandbox_bar.gd")
const MinePanel = preload("res://scripts/mine_panel.gd")
const NucAl = preload("res://scripts/nuc_al_works.gd")
## Daily amount bounds of the inputs (t/day; the native session holds the rule).
const RATE_MIN := 0.1
const RATE_MAX := 500.0
const RATE_DEFAULT := 1.0
const KINDS := ["logging_camp", "charcoal_kiln", "coke_ovens", "blast_furnace", "glassworks", "lime_kiln", "porcelain_kiln", "soap_works", "superphosphate_works", "ammonium_sulfate_works", "power_house", "chlor_alkali_works", "ammonia_works", "nitric_works", "shale_retort_works", "refinery", "tar_distillery", "alizarin_works", "rubber_works", "powder_magazine", "wood_distillery", "formalin_works", "tar_phenol_works", "synthetic_phenol_works", "phenolic_resin_works", "casein_plastic_works", "starch_sugar_works", "alcohol_distillery", "vinegar_works", "pulp_mill", "carbon_disulfide_works", "viscose_works", "cuprammonium_works", "lead_reverberatory_works", "lead_blast_furnace_works", "wet_copper_works", "fire_refinery", "electrolytic_refinery", "copper_smelter_works", "silver_refinery", "zinc_smelter_works", "tin_smelter_works", "bronze_foundry", "tinplate_works", "mercury_works", "pharma_works", "solvent_works", "sugar_refinery", "accumulator_works", "photo_works", "silicon_furnace_works", "chlorosilane_works", "uranium_works", "monazite_works", "radium_room", "aluminium_works", "alumina_works", "anode_works", "fluoride_works", "glue_works", "preserving_works", "silver_patio_works"]
const NAME_KEYS := {"logging_camp": "works.name.logging_camp", "charcoal_kiln": "works.name.charcoal_kiln", "coke_ovens": "works.name.coke_ovens", "blast_furnace": "works.name.blast_furnace", "glassworks": "works.name.glassworks", "lime_kiln": "works.name.lime_kiln", "porcelain_kiln": "works.name.porcelain_kiln", "soap_works": "works.name.soap_works", "superphosphate_works": "works.name.superphosphate_works", "ammonium_sulfate_works": "works.name.ammonium_sulfate_works", "power_house": "works.name.power_house", "chlor_alkali_works": "works.name.chlor_alkali_works", "ammonia_works": "works.name.ammonia_works", "nitric_works": "works.name.nitric_works", "shale_retort_works": "works.name.shale_retort_works", "refinery": "works.name.refinery", "tar_distillery": "works.name.tar_distillery", "alizarin_works": "works.name.alizarin_works", "rubber_works": "works.name.rubber_works", "powder_magazine": "works.name.powder_magazine", "wood_distillery": "works.name.wood_distillery", "formalin_works": "works.name.formalin_works", "tar_phenol_works": "works.name.tar_phenol_works", "synthetic_phenol_works": "works.name.synthetic_phenol_works", "phenolic_resin_works": "works.name.phenolic_resin_works", "casein_plastic_works": "works.name.casein_plastic_works", "starch_sugar_works": "works.name.starch_sugar_works", "alcohol_distillery": "works.name.alcohol_distillery", "vinegar_works": "works.name.vinegar_works", "pulp_mill": "works.name.pulp_mill", "carbon_disulfide_works": "works.name.carbon_disulfide_works", "viscose_works": "works.name.viscose_works", "cuprammonium_works": "works.name.cuprammonium_works", "lead_reverberatory_works": "works.name.lead_reverberatory_works", "lead_blast_furnace_works": "works.name.lead_blast_furnace_works", "wet_copper_works": "works.name.wet_copper_works", "fire_refinery": "works.name.fire_refinery", "electrolytic_refinery": "works.name.electrolytic_refinery", "copper_smelter_works": "works.name.copper_smelter_works", "silver_refinery": "works.name.silver_refinery", "zinc_smelter_works": "works.name.zinc_smelter_works", "tin_smelter_works": "works.name.tin_smelter_works", "bronze_foundry": "works.name.bronze_foundry", "tinplate_works": "works.name.tinplate_works", "mercury_works": "works.name.mercury_works", "pharma_works": "works.name.pharma_works", "solvent_works": "works.name.solvent_works", "sugar_refinery": "works.name.sugar_refinery", "accumulator_works": "works.name.accumulator_works", "photo_works": "works.name.photo_works", "silicon_furnace_works": "works.name.silicon_furnace_works", "chlorosilane_works": "works.name.chlorosilane_works", "uranium_works": "works.name.uranium_works", "monazite_works": "works.name.monazite_works", "radium_room": "works.name.radium_room", "aluminium_works": "works.name.aluminium_works", "alumina_works": "works.name.alumina_works", "anode_works": "works.name.anode_works", "fluoride_works": "works.name.fluoride_works", "glue_works": "works.name.glue_works", "preserving_works": "works.name.preserving_works", "silver_patio_works": "works.name.silver_patio_works"}
## The daily amount of each works: 「伐る量 %s t/日（乾いた木の量）」, 「1 日に焼く木の量
## %s t」, 「1 日に乾留する原炭の量 %s t」 (the input's label and unit around %s).
const RATE_KEYS := {"logging_camp": "works.camp.rate", "charcoal_kiln": "works.kiln.rate", "coke_ovens": "works.ovens.rate", "blast_furnace": "works.furnace.rate", "glassworks": "works.glass.rate", "lime_kiln": "works.lime.rate", "porcelain_kiln": "works.porcelain.rate", "soap_works": "works.soap.rate", "superphosphate_works": "works.superphosphate.rate", "ammonium_sulfate_works": "works.ammonium_sulfate.rate", "tar_distillery": "works.tar_distillery.rate", "alizarin_works": "works.alizarin.rate", "wood_distillery": "works.resin.rate.wood_distillery", "formalin_works": "works.resin.rate.formalin_works", "tar_phenol_works": "works.resin.rate.tar_phenol_works", "synthetic_phenol_works": "works.resin.rate.synthetic_phenol_works", "phenolic_resin_works": "works.resin.rate.phenolic_resin_works", "casein_plastic_works": "works.resin.rate.casein_plastic_works", "starch_sugar_works": "works.ferm.rate.starch_sugar_works", "alcohol_distillery": "works.ferm.rate.alcohol_distillery", "vinegar_works": "works.ferm.rate.vinegar_works", "pulp_mill": "works.cellulose.rate.pulp_mill", "carbon_disulfide_works": "works.cellulose.rate.carbon_disulfide_works", "viscose_works": "works.cellulose.rate.viscose_works", "cuprammonium_works": "works.cellulose.rate.cuprammonium_works", "lead_reverberatory_works": "works.lead.rate", "lead_blast_furnace_works": "works.lead.rate", "wet_copper_works": "works.copper.rate.wet", "fire_refinery": "works.copper.rate.refine", "electrolytic_refinery": "works.copper.rate.refine", "copper_smelter_works": "works.copper.rate.smelter", "silver_refinery": "works.silver.rate", "zinc_smelter_works": "works.lead.rate", "tin_smelter_works": "works.lead.rate", "bronze_foundry": "works.bronze.rate", "tinplate_works": "works.tinplate.rate", "mercury_works": "works.lead.rate", "pharma_works": "works.ferm2.rate.pharma_works", "solvent_works": "works.ferm2.rate.solvent_works", "sugar_refinery": "works.ferm2.rate.sugar_refinery", "accumulator_works": "works.ferm2.rate.pharma_works", "photo_works": "works.ferm2.rate.pharma_works", "silicon_furnace_works": "works.ferm2.rate.pharma_works", "chlorosilane_works": "works.ferm2.rate.pharma_works", "uranium_works": "works.nuc.rate", "monazite_works": "works.nuc.rate", "radium_room": "works.nuc.rate", "aluminium_works": "works.al.rate", "alumina_works": "works.al.alumina.rate", "anode_works": "works.ferm2.rate.pharma_works", "fluoride_works": "works.ferm2.rate.pharma_works", "glue_works": "works.ferm2.rate.pharma_works", "preserving_works": "works.ferm2.rate.pharma_works", "silver_patio_works": "works.lead.rate"}
## CER1d/FAT1d/ACID2d-1/ACID2d-2: default rates for works build forms.
const RATE_DEFAULTS := {"glassworks": 0.5, "lime_kiln": 4.0, "porcelain_kiln": 0.5, "soap_works": 1.36, "superphosphate_works": 3.6, "ammonium_sulfate_works": 1.0, "tar_distillery": 10.0, "alizarin_works": 5.0, "wood_distillery": 1.0, "formalin_works": 200.0, "tar_phenol_works": 1200.0, "synthetic_phenol_works": 1000.0, "phenolic_resin_works": 100.0, "casein_plastic_works": 1000.0, "starch_sugar_works": 1000.0, "alcohol_distillery": 1000.0, "vinegar_works": 1000.0, "pulp_mill": 500.0, "carbon_disulfide_works": 250.0, "viscose_works": 200.0, "cuprammonium_works": 200.0, "lead_reverberatory_works": 10.0, "lead_blast_furnace_works": 10.0, "wet_copper_works": 10.0, "fire_refinery": 1.0, "electrolytic_refinery": 10.0, "copper_smelter_works": 10.0, "silver_refinery": 10.0, "zinc_smelter_works": 10.0, "tin_smelter_works": 5.0, "bronze_foundry": 2.0, "tinplate_works": 2.0, "mercury_works": 2.0, "pharma_works": 100.0, "solvent_works": 100.0, "sugar_refinery": 1000.0, "accumulator_works": 300.0, "photo_works": 50.0, "silicon_furnace_works": 2000.0, "chlorosilane_works": 300.0, "uranium_works": 1000.0, "monazite_works": 1000.0, "radium_room": 100.0, "glue_works": 2000.0, "preserving_works": 2000.0, "silver_patio_works": 5.0}
## The works' warehouse items (`works_in` store) -> catalog names.
const ITEM_KEYS := {"salicylic_acid": "works.item.salicylic_acid", "aspirin": "works.item.aspirin", "acetanilide": "works.item.acetanilide", "ether": "works.item.ether", "chloroform": "works.item.chloroform", "granulated_sugar": "works.item.granulated_sugar", "bone_char": "works.item.bone_char", "lead_bullion": "works.item.lead_bullion", "wood": "works.item.wood", "wood_broadleaf": "works.item.wood_broadleaf", "wood_conifer": "works.item.wood_conifer", "charcoal": "works.item.charcoal", "coke": "works.item.coke", "tar": "works.item.tar", "ammonia_liquor": "works.item.liquor", "pig_iron": "works.item.pig_iron", "slag": "works.item.slag", "glass": "works.item.glass", "quicklime": "works.item.quicklime", "porcelain": "works.item.porcelain", "soap": "works.item.soap", "tallow": "works.item.tallow", "coconut_oil": "works.item.coconut_oil", "mud_scum": "works.item.mud_scum", "phosphate_rock": "works.item.phosphate_rock", "bone_ash": "works.item.bone_ash", "superphosphate": "works.item.superphosphate", "hydrochloric_acid": "works.item.hydrochloric_acid", "ammonium_sulfate": "works.item.ammonium_sulfate", "caustic_liquor": "works.item.caustic_liquor", "caustic_soda": "works.item.caustic_soda", "bleaching_powder": "works.item.bleaching_powder", "slaked_lime": "works.item.slaked_lime", "crude_glycerin": "works.item.crude_glycerin", "liquid_ammonia": "works.item.liquid_ammonia", "nitre": "works.item.nitre", "nitric_acid": "works.item.nitric_acid", "nitre_cake": "works.item.nitre_cake", "nitrite_liquor": "works.item.nitrite_liquor", "lamp_oil": "works.item.lamp_oil", "paraffin_wax": "works.item.paraffin_wax", "naphtha": "works.item.naphtha", "heavy_oil": "works.item.heavy_oil", "petroleum_coke": "works.item.petroleum_coke", "retort_crude_oil": "works.item.retort_crude_oil", "sludge_acid": "works.item.sludge_acid", "off_spec_lamp_oil": "works.item.off_spec_lamp_oil", "crude_anthracene": "works.item.crude_anthracene", "anthracene_mother_liquor": "works.item.anthracene_mother_liquor", "tar_light_oil": "works.item.tar_light_oil", "tar_middle_oil": "works.item.tar_middle_oil", "tar_heavy_oil": "works.item.tar_heavy_oil", "pitch": "works.item.pitch", "alizarin_paste": "works.item.alizarin_paste", "crude_rubber": "works.item.crude_rubber", "rubber_goods": "works.item.rubber_goods", "ebonite": "works.item.ebonite", "off_standard_rubber": "works.item.off_standard_rubber", "black_powder": "works.item.black_powder", "dynamite": "works.item.dynamite", "oxygen": "works.item.oxygen", "ethylene_fraction": "works.item.ethylene_fraction", "methanol": "works.item.methanol", "acetic_acid": "works.item.acetic_acid", "wood_tar": "works.item.wood_tar", "formalin": "works.item.formalin", "phenol": "works.item.phenol", "phenolic_resin": "works.item.phenolic_resin", "skim_milk": "works.item.skim_milk", "casein_plastic": "works.item.casein_plastic", "ferm_grain": "works.item.ferm_grain", "ferm_sugar_root": "works.item.ferm_sugar_root", "ferm_tuber": "works.item.ferm_tuber", "malt": "works.item.malt", "dried_starch": "works.item.dried_starch", "sugar_syrup": "works.item.sugar_syrup", "ethanol": "works.item.ethanol", "pressed_yeast": "works.item.pressed_yeast", "chalk": "works.item.chalk", "unbleached_pulp": "works.item.unbleached_pulp", "dissolving_pulp": "works.item.dissolving_pulp", "carbon_disulfide": "works.item.carbon_disulfide", "rayon_fiber": "works.item.rayon_fiber", "cellophane": "works.item.cellophane", "blister_copper": "works.item.blister_copper", "cement_copper": "works.item.cement_copper", "anode_copper": "works.item.anode_copper", "refined_copper": "works.item.refined_copper", "anode_slime": "works.item.anode_slime", "bluestone": "works.item.bluestone", "nickel_vitriol": "works.item.nickel_vitriol", "silver_bullion": "works.item.silver_bullion", "litharge": "works.item.litharge", "poor_lead": "works.item.poor_lead", "rich_lead": "works.item.rich_lead", "cupel_hearth_lead": "works.item.cupel_hearth_lead", "lead_skimmings": "works.item.lead_skimmings", "accumulator": "works.item.accumulator", "photo_paper": "works.item.photo_paper", "silicon_metal": "works.item.silicon_metal", "silicon_carbide": "works.item.silicon_carbide", "chlorosilane": "works.item.chlorosilane", "uranium_yellow": "works.item.uranium_yellow", "thorium_nitrate": "works.item.thorium_nitrate", "rare_earth_oxalate": "works.item.rare_earth_oxalate", "radium_chloride": "works.item.radium_chloride", "radioactive_residue": "works.item.radioactive_residue", "radioactive_liquor": "works.item.radioactive_liquor", "aluminium": "works.item.aluminium", "alumina": "works.item.alumina", "cryolite": "works.item.cryolite", "aluminium_fluoride": "works.item.aluminium_fluoride", "carbon_anode": "works.item.carbon_anode", "hide_pieces": "works.item.hide_pieces", "animal_bone": "works.item.animal_bone", "animal_meat": "works.item.animal_meat", "animal_glue": "works.item.animal_glue", "edible_gelatin": "works.item.edible_gelatin", "preserved_food": "works.item.preserved_food", "precipitated_phosphate": "works.item.precipitated_phosphate", "zinc": "works.item.zinc", "zinc_blue_powder": "works.item.zinc_blue_powder", "tin": "works.item.tin", "tin_dross": "works.item.tin_dross", "bronze": "works.item.bronze", "tinplate": "works.item.tinplate", "mercury": "works.item.mercury", "vermilion": "works.item.vermilion"}
## PET1d-2.1: the names the data gives brought crude (see `item_name`).
static var crude_names: Dictionary = {}
## CER1d (design 「CER1d の設計」画面): the kilns' 「燃料」 (「石炭」「木炭」「木材」),
## the glassworks' batch parts per tonne (label key, form default) and the
## glass's colour names (TODO: a name for dark green; the green's name for now).
const KILN_FUELS := ["coal", "charcoal", "wood"]
const KILN_FUEL_KEYS := {"coal": "works.kiln_fuel.coal", "charcoal": "works.item.charcoal", "wood": "works.item.wood"}
const BATCH_PARTS := [["sand", "works.glass.sand", 0.62], ["soda_ash", "works.glass.soda_ash", 0.19], ["limestone", "works.glass.limestone", 0.19], ["cullet", "works.glass.cullet", 0.0]]
const GLASS_COLOR_KEYS := {"colorless": "lab_bench.color_names.colorless", "pale_green": "lab_bench.color_names.pale_green", "green": "lab_bench.color_names.green", "dark_green": "ceramics_panel.glass.color.dark_green"}
## CER1d: the glassworks' reasons (MutedLabel; 「溶けきりません」 a WarningLabel).
const KILN_REASON_KEYS := {"no_sand": "works.reason.no_sand", "no_soda_ash": "works.reason.no_soda_ash", "no_feldspar_ore": "works.reason.no_feldspar_ore", "no_kaolin": "works.reason.no_kaolin"}
## GEO1d-5: the porcelain kiln's body parts per tonne (name, label key, form default), the grades of the ware.
const PORCELAIN_PARTS := [["kaolin", "works.porcelain.kaolin", 0.45], ["sand", "works.porcelain.sand", 0.15], ["feldspar_ore", "works.porcelain.feldspar_ore", 0.4]]
const PORCELAIN_GRADE_KEYS := {"impervious": "works.porcelain.grade_name.impervious", "vitreous": "works.porcelain.grade_name.vitreous", "semivitreous": "works.porcelain.grade_name.semivitreous", "nonvitreous": "works.porcelain.grade_name.nonvitreous", "bloated": "works.porcelain.grade_name.bloated"}
## ACID2d-1: the superphosphate works' feeds and reasons.
const SUPERPHOSPHATE_FEEDS := ["phosphate_rock", "bone_ash"]
const SUPERPHOSPHATE_REASON_KEYS := {"no_phosphate_rock": "works.reason.no_phosphate_rock", "no_bone_ash": "works.reason.no_bone_ash", "no_sulfuric_acid": "works.reason.no_sulfuric_acid"}
## ACID2d-2: ammonium sulfate works reasons.
const AMMONIUM_SULFATE_REASON_KEYS := {"no_ammonia_liquor": "works.reason.no_ammonia_liquor", "no_liquid_ammonia": "works.reason.no_liquid_ammonia"}
## HP1d 「原料」 of the ammonium sulfate works (feed code -> warehouse item).
const AMMONIA_FEEDS := {"liquor": "ammonia_liquor", "liquid_ammonia": "liquid_ammonia"}
## FAT1d: soap works stoppage reasons (MutedLabel).
const SOAP_REASON_KEYS := {"no_fat": "works.reason.no_fat", "no_tallow": "works.reason.no_tallow", "no_coconut_oil": "works.reason.no_coconut_oil", "no_soda_ash": "works.reason.no_soda_ash", "no_quicklime": "works.reason.no_quicklime", "no_salt": "works.reason.no_salt", "no_fuel": "works.reason.no_fuel", "no_water": "works.reason.no_water"}
## MET1d-2: the furnace's fuels (their warehouse item names) and form defaults.
const FUELS := ["charcoal", "coke"]
const LIMESTONE_DEFAULT := 1.0
## A furnace's reasons (design 「画面（MET1d-2）」 and the coordinator's T3).
const FURNACE_REASON_KEYS := {"no_ore": "works.reason.no_ore", "no_fuel": "works.reason.no_fuel", "no_limestone": "works.reason.no_limestone", "ore_out_of_range": "works.reason.ore_out_of_range", "furnace_out_of_range": "works.reason.furnace_out_of_range"}
## Seam lots of region 3's coal in the warehouse (decision Q1 A).
const SEAM_KEYS := {"main": "works.seam.main", "pyritic_bench": "works.seam.pyritic_bench"}
const KILN_DEFAULT_C := 400
## ELEC2d (design 「ELEC2d の設計」画面): the facilities built from their own
## forms instead of a daily amount, the engines and the cell house's choices.
const FORM_KINDS := ["power_house", "chlor_alkali_works", "ammonia_works", "nitric_works", "shale_retort_works", "refinery", "rubber_works", "powder_magazine"]
const ENGINES := ["single_exhaust", "corliss", "compound", "water_wheel"]
const ENGINE_KEYS := {"single_exhaust": "works.power.engine.single_exhaust", "corliss": "works.power.engine.corliss", "compound": "works.power.engine.compound", "water_wheel": "works.power.engine.water_wheel"}
const ANODES := ["magnetite", "carbon"]
const ANODE_KEYS := {"magnetite": "works.elec.anode.magnetite", "carbon": "works.elec.anode.carbon"}
const FINISHES := ["liquor", "open_pan"]
const FINISH_KEYS := {"liquor": "works.elec.finish.liquor", "open_pan": "works.elec.finish.open_pan"}
## The salt electrolysis works' stoppages (and what cut a day's hours short).
const CELL_REASON_KEYS := {"no_power": "works.elec.reason.power", "no_chamber": "works.elec.reason.no_chamber", "no_quicklime": "works.elec.reason.no_quicklime", "no_salt": "works.elec.reason.no_salt", "anode_spent": "works.elec.reason.anode_spent", "no_fuel": "works.reason.no_fuel", "no_water": "works.reason.water_short", "operating_funds": "factory_operation.reason.operating_funds"}
const CELL_LIMIT_KEYS := {"power": "works.elec.reason.power", "chamber": "works.elec.reason.chamber_full", "quicklime": "works.elec.reason.no_quicklime", "salt": "works.elec.reason.no_salt", "anode": "works.elec.reason.anode_spent", "fuel": "works.reason.no_fuel", "water": "works.reduced.water", "funds": "works.reduced.funds"}
## HP1d (design 「HP1d の設計」画面): the ammonia synthesis works' 「圧縮の動力」,
## its stoppages and what cut a day's output.
const DRIVES := ["steam", "electric"]
## HP1f-1.1 「水素の出どころ」 of the ammonia works.
const SOURCES := ["electrolysis", "coal", "coke_oven_gas"]
const SOURCE_KEYS := {"electrolysis": "works.ammonia.source.electrolysis", "coal": "works.ammonia.source.coal", "coke_oven_gas": "works.ammonia.source.coke_oven_gas"}
## HP1f-2.1 「窒素の出どころ」 of the ammonia works.
const NITROGEN_SOURCES := ["hydrogen_combustion", "air_separation"]
const NITROGEN_KEYS := {"hydrogen_combustion": "works.ammonia.nitrogen.hydrogen_combustion", "air_separation": "works.ammonia.nitrogen.air_separation"}
const DRIVE_KEYS := {"steam": "works.ammonia.drive.steam", "electric": "works.ammonia.drive.electric"}
## HP1d.1: stopped for want of all hydrogen or current (a day cut short keeps
## the 「減っています」 sentences below).
const SILVER_REASON_KEYS := {"no_raw_lead": "works.silver.reason.no_raw_lead", "no_coke": "works.reason.no_coke", "no_zinc": "works.silver.reason.no_zinc", "parkes_silver_range": "works.silver.reason.parkes_silver_range"}
const AMMONIA_REASON_KEYS := {"no_coke": "works.reason.no_coke", "no_soda_ash": "works.reason.no_soda_ash", "no_quicklime": "works.reason.no_quicklime", "no_electrolysis": "works.ammonia.reason.no_electrolysis", "no_hydrogen": "works.ammonia.reason.no_hydrogen", "no_coke_ovens": "works.ammonia.reason.no_coke_ovens", "no_coke_oven_gas": "works.ammonia.reason.no_coke_oven_gas", "no_power": "works.ammonia.reason.no_power", "no_fuel": "works.reason.no_fuel", "no_water": "works.reason.water_short", "catalyst_spent": "works.ammonia.reason.catalyst", "operating_funds": "factory_operation.reason.operating_funds"}
## HP1e-2 (docs/design/hp1e-nitric.md 「HP1e-2」画面): the nitric acid works'
## 「製法」 and its stoppages. HP1e-2.1: the sentence of a day cut short, by
## what cut it (a day cut by the river or the funds reads alike for the
## electrolysis, ammonia and nitric works; HP1e-3.1).
const NITRIC_LIMIT_KEYS := {"nitre": "works.nitric.reduced", "sulfuric_acid": "works.nitric.reduced", "ammonia": "works.nitric.reduced", "fuel": "works.nitric.reduced", "water": "works.reduced.water", "funds": "works.reduced.funds"}
const NITRIC_METHODS := ["retort", "oxidation"]
const NITRIC_METHOD_KEYS := {"retort": "works.nitric.method.retort", "oxidation": "works.nitric.method.oxidation"}
const NITRIC_REASON_KEYS := {"no_nitre": "works.reason.no_nitre", "no_sulfuric_acid": "works.reason.no_sulfuric_acid", "no_liquid_ammonia": "works.reason.no_liquid_ammonia", "no_fuel": "works.reason.no_fuel", "gauze_spent": "works.nitric.reason.gauze", "no_water": "works.reason.water_short", "operating_funds": "factory_operation.reason.operating_funds"}
## PET1d (docs/design/pet1d-refinery.md 「画面」, 「PET1d.1」): the refinery's and
## the shale retort works' descriptions, stoppages and days cut short.
## MET3S 「鉛の工場」: the iron fluxes and the flux ratios' modes, the reasons.
const LEAD_KINDS := ["lead_reverberatory_works", "lead_blast_furnace_works"]

## MET2S-2 「銅の工場」: the dry smelter's iron fluxes and roast air modes, the reasons.
const COPPER_KINDS := ["wet_copper_works", "fire_refinery", "electrolytic_refinery", "copper_smelter_works"]
## MET3S-2 「銀の精錬所」: the refinery's stop reason (the other stops are the works' own).
const SILVER_KIND := "silver_refinery"
## MET5S: the tin, bronze, tinplate and mercury works and their stop reasons (the other stops are
## the works' own).
const TIN_KINDS := ["tin_smelter_works", "bronze_foundry", "tinplate_works", "mercury_works", "silver_patio_works"]
const TIN_REASON_KEYS := {"no_ore": "works.reason.no_ore", "no_fuel": "works.reason.no_fuel", "no_tin": "works.reason.no_tin", "no_reagent_road": "works.al.reason.no_road", "no_sulfur_road": "works.rubber.reason.no_sulfur_road", "operating_funds": "factory_operation.reason.operating_funds", "merchant_cap": "works.al.reason.merchant_cap"}
## The vermilion share a mercury works starts at, percent.
const VERMILION_SHARE_DEFAULT := 0
## MET4S 「銀の集め方」 and the zinc per tonne of lead a new Parkes setting starts at, kg.
const SILVER_ROUTES := ["pattinson", "parkes"]
const SILVER_ROUTE_KEYS := {"pattinson": "works.silver.route.pattinson", "parkes": "works.silver.route.parkes"}
const PARKES_ZINC_DEFAULT_KG := 18.0
## The Parkes route's lines of a day: node, sentence, the record's field (kg).
const PARKES_ROWS := [["ZincOwn", "works.silver.parkes.zinc_own", "zinc_own_kg"], ["ZincBought", "works.silver.parkes.zinc_bought", "zinc_bought_kg"], ["Crust", "works.silver.parkes.crust", "crust_kg"], ["ZincBack", "works.silver.parkes.zinc_recovered", "zinc_recovered_kg"], ["Powder", "works.silver.parkes.blue_powder", "blue_powder_kg"], ["Coke", "works.silver.parkes.coke", "coke_kg"]]
const COPPER_FLUXES := ["iron_ore", "cinder"]
const COPPER_FLUX_KEYS := {"iron_ore": "works.copper.flux.iron_ore", "cinder": "works.copper.flux.cinder"}
const COPPER_AIR_MODES := ["calculated", "fixed"]
const COPPER_AIR_KEYS := {"calculated": "works.copper.air.calculated", "fixed": "works.copper.air.fixed"}
const COPPER_REASON_KEYS := {"no_ore": "works.reason.no_ore", "no_pig_iron": "works.copper.reason.no_pig_iron", "no_sulfuric_acid": "works.reason.no_sulfuric_acid", "no_anode_copper": "works.copper.reason.no_anode_copper", "no_copper_charge": "works.copper.reason.no_copper_charge", "no_charcoal": "works.cellulose.reason.no_charcoal", "no_fuel": "works.reason.no_fuel", "no_power": "works.copper.reason.power_short", "operating_funds": "factory_operation.reason.operating_funds", "no_iron_flux": "works.reason.no_iron_flux", "flux_not_analysed": "works.reason.flux_not_analysed", "flux_out_of_reach": "works.copper.reason.flux_out_of_reach", "furnace_out_of_range": "works.copper.reason.furnace_out_of_range", "slag_out_of_range": "works.copper.reason.slag_out_of_range", "no_sand": "works.copper.reason.no_sand", "no_limestone": "works.reason.no_limestone"}
const COPPER_GAS_KEYS := {"sent": "works.copper.gas.sent", "no_chamber": "works.copper.gas.no_chamber"}
const LEAD_FLUXES := ["iron_ore", "cinder"]
const LEAD_FLUX_KEYS := {"iron_ore": "works.lead.flux.iron_ore", "cinder": "works.lead.flux.cinder"}
const LEAD_MODES := ["calculated", "fixed"]
const LEAD_MODE_KEYS := {"calculated": "works.lead.mode.calculated", "fixed": "works.lead.mode.fixed"}
const LEAD_REASON_KEYS := {"no_iron_flux": "works.reason.no_iron_flux", "flux_not_analysed": "works.reason.flux_not_analysed", "flux_out_of_reach": "works.reason.flux_out_of_reach", "slag_out_of_range": "works.reason.slag_out_of_range"}
const KIND_DESCRIPTION_KEYS := {"lead_reverberatory_works": "works.lead.description_reverberatory", "lead_blast_furnace_works": "works.lead.description_blast", "refinery": "works.petroleum.description_refinery", "shale_retort_works": "works.petroleum.description_retort", "tar_distillery": "works.dyestuff.description_tar", "alizarin_works": "works.dyestuff.description_alizarin", "rubber_works": "works.rubber.description", "powder_magazine": "works.powder_magazine.description", "wood_distillery": "works.resin.description.wood_distillery", "formalin_works": "works.resin.description.formalin_works", "tar_phenol_works": "works.resin.description.tar_phenol_works", "synthetic_phenol_works": "works.resin.description.synthetic_phenol_works", "phenolic_resin_works": "works.resin.description.phenolic_resin_works", "casein_plastic_works": "works.resin.description.casein_plastic_works", "starch_sugar_works": "works.ferm.description.starch_sugar_works", "alcohol_distillery": "works.ferm.description.alcohol_distillery", "vinegar_works": "works.ferm.description.vinegar_works", "pulp_mill": "works.cellulose.description.pulp_mill", "carbon_disulfide_works": "works.cellulose.description.carbon_disulfide_works", "viscose_works": "works.cellulose.description.viscose_works", "cuprammonium_works": "works.cellulose.description.cuprammonium_works", "wet_copper_works": "works.copper.description.wet_copper_works", "fire_refinery": "works.copper.description.fire_refinery", "electrolytic_refinery": "works.copper.description.electrolytic_refinery", "copper_smelter_works": "works.copper.description.copper_smelter_works", "silver_refinery": "works.silver.description", "zinc_smelter_works": "works.zinc.description", "tin_smelter_works": "works.tin.description", "bronze_foundry": "works.bronze.description", "tinplate_works": "works.tinplate.description", "mercury_works": "works.mercury.description", "pharma_works": "works.ferm2.description.pharma_works", "solvent_works": "works.ferm2.description.solvent_works", "sugar_refinery": "works.ferm2.description.sugar_refinery", "accumulator_works": "works.adv.description.accumulator_works", "photo_works": "works.adv.description.photo_works", "silicon_furnace_works": "works.adv.description.silicon_furnace_works", "chlorosilane_works": "works.adv.description.chlorosilane_works", "uranium_works": "works.nuc.description.uranium", "monazite_works": "works.nuc.description.monazite", "radium_room": "works.nuc.description.radium", "aluminium_works": "works.al.description", "alumina_works": "works.al.alumina.description", "anode_works": "works.pot.description.anode_works", "fluoride_works": "works.pot.description.fluoride_works", "glue_works": "works.ferm3.description.glue_works", "preserving_works": "works.ferm3.description.preserving_works", "silver_patio_works": "works.silver_patio.description"}
const MAGAZINE_SIZES := ["small", "standard", "large"]
const MAGAZINE_SIZE_KEYS := {"small": "works.powder_magazine.size_small", "standard": "works.powder_magazine.size_standard", "large": "works.powder_magazine.size_large"}
const MAGAZINE_STRUCTURES := ["masonry", "wooden"]
const MAGAZINE_STRUCTURE_KEYS := {"masonry": "works.powder_magazine.masonry", "wooden": "works.powder_magazine.wooden"}
## ORG1f-2 (docs/design/org1-organic.md 「ORG1f の質問への答えと文言」,
## 「ORG1f-1 7.4・7.5 への答え」): the tar distillery's and the synthetic
## alizarin works' stoppages, days cut short (with the existing sentences) and
## notes. The alizarin works' size is entered in kg of dye a day.
const DYESTUFF_KINDS := ["tar_distillery", "alizarin_works"]
## POLY1c-3 (docs/design/pet1-petroleum-polymers.md 「POLY1c-3 の文言」): the six
## resin works, their stoppages and days cut short, and the phenolic resin
## works' two methods.
const RESIN_KINDS := ["wood_distillery", "formalin_works", "tar_phenol_works", "synthetic_phenol_works", "phenolic_resin_works", "casein_plastic_works"]
const RESIN_REASON_KEYS := {"no_methanol": "works.resin.reason.no_methanol", "no_middle_oil": "works.resin.reason.no_middle_oil", "no_light_oil": "works.resin.reason.no_light_oil", "no_phenol": "works.resin.reason.no_phenol", "no_formalin": "works.resin.reason.no_formalin", "no_skim_milk": "works.resin.reason.no_skim_milk", "no_liquid_ammonia": "works.reason.no_liquid_ammonia", "no_fuel": "works.reason.no_fuel", "no_water": "works.reason.water_short", "no_reagent_funds": "works.alizarin.reason.no_reagent_funds", "no_reagent_road": "works.alizarin.reason.no_reagent_road", "operating_funds": "factory_operation.reason.operating_funds"}
const RESIN_LIMIT_KEYS := {"wood": "works.nitric.reduced", "methanol": "works.nitric.reduced", "middle_oil": "works.nitric.reduced", "light_oil": "works.nitric.reduced", "phenol": "works.nitric.reduced", "formalin": "works.nitric.reduced", "liquid_ammonia": "works.nitric.reduced", "skim_milk": "works.nitric.reduced", "fuel": "works.nitric.reduced", "water": "works.reduced.water", "reagent_road": "works.resin.reduced_reagent_road", "reagent_funds": "works.reduced.funds", "funds": "works.reduced.funds"}
const RESIN_FEED_KEYS := {"wood_distillery": "works.resin.row.wood", "formalin_works": "works.resin.row.methanol", "tar_phenol_works": "works.resin.row.middle_oil", "synthetic_phenol_works": "works.resin.row.benzene", "phenolic_resin_works": "works.resin.row.phenol", "casein_plastic_works": "works.resin.row.skim_milk"}
## POLY1d-3 (docs/design/pet1-petroleum-polymers.md 「POLY1d-3 の文言」): the four
## regenerated-cellulose works, their settings, stoppages and days cut short.
const CELLULOSE_KINDS := ["pulp_mill", "carbon_disulfide_works", "viscose_works", "cuprammonium_works"]
const PULP_METHODS := ["sulfite", "soda"]
const PULP_METHOD_KEYS := {"sulfite": "works.cellulose.method.sulfite", "soda": "works.cellulose.method.soda"}
const PULP_GRADES := ["dissolving", "unbleached"]
const PULP_GRADE_KEYS := {"dissolving": "works.cellulose.pulp.dissolving", "unbleached": "works.cellulose.pulp.unbleached"}
const CS2_ROUTES := ["retort", "electric"]
const CS2_ROUTE_KEYS := {"retort": "works.cellulose.route.retort", "electric": "works.cellulose.route.electric"}
const VISCOSE_PRODUCTS := ["rayon", "cellophane"]
const VISCOSE_PRODUCT_KEYS := {"rayon": "works.cellulose.product.rayon", "cellophane": "works.cellulose.product.cellophane"}
## The carbon disulfide works' safeguards: [state key, name key, price key (the works' state), button key, action key, result key, node name].
const CS2_SAFEGUARDS := [
	["water_seal_tank", "works.cellulose.safety.water_seal_tank", "water_seal_silver", "works.cellulose.safety.water_seal_button", "works.cellulose.safety.water_seal_action", "works.cellulose.safety.water_seal_result", "WorksCs2WaterSeal"],
	["ventilation_isolation", "works.cellulose.safety.ventilation_isolation", "ventilation_silver", "works.cellulose.safety.ventilation_button", "works.cellulose.safety.ventilation_action", "works.cellulose.safety.ventilation_result", "WorksCs2Ventilation"],
	["lightning_conductor", "works.cellulose.safety.lightning_conductor", "lightning_silver", "works.cellulose.safety.lightning_button", "works.cellulose.safety.lightning_action", "works.cellulose.safety.lightning_result", "WorksCs2Lightning"],
]
const CELLULOSE_REASON_KEYS := {"no_material": "works.reason.no_wood", "no_charcoal": "works.cellulose.reason.no_charcoal", "no_dissolving_pulp": "works.cellulose.reason.no_dissolving_pulp", "no_carbon_disulfide": "works.cellulose.reason.no_carbon_disulfide", "wood_kind_unknown": "works.cellulose.reason.wood_kind_unknown", "no_power": "works.cellulose.reason.no_power", "no_fuel": "works.reason.no_fuel", "no_water": "works.reason.water_short", "no_reagent_funds": "works.alizarin.reason.no_reagent_funds", "no_reagent_road": "works.alizarin.reason.no_reagent_road", "operating_funds": "factory_operation.reason.operating_funds"}
const CELLULOSE_LIMIT_KEYS := {"wood": "works.nitric.reduced", "wood_kind": "works.nitric.reduced", "charcoal": "works.nitric.reduced", "dissolving_pulp": "works.nitric.reduced", "carbon_disulfide": "works.nitric.reduced", "power": "works.nitric.reduced", "fuel": "works.nitric.reduced", "water": "works.reduced.water", "reagent_road": "works.resin.reduced_reagent_road", "reagent_funds": "works.reduced.funds", "funds": "works.reduced.funds"}
const CELLULOSE_FEED_KEYS := {"pulp_mill": "works.cellulose.row.wood", "carbon_disulfide_works": "works.resin.row.charcoal", "viscose_works": "works.cellulose.row.dissolving_pulp", "cuprammonium_works": "works.cellulose.row.dissolving_pulp"}
const CELLULOSE_OUT_ROWS := [["unbleached_pulp", "works.cellulose.row.unbleached_pulp"], ["dissolving_pulp", "works.cellulose.row.dissolving_pulp_out"], ["carbon_disulfide", "works.cellulose.row.carbon_disulfide"], ["rayon_fiber", "works.cellulose.row.rayon_fiber"], ["cellophane", "works.cellulose.row.cellophane"]]
const CELLULOSE_NOTES := {"pulp_mill": ["works.cellulose.note_provisional"], "carbon_disulfide_works": ["works.cellulose.note_cs2", "works.cellulose.note_provisional"], "viscose_works": ["works.cellulose.note_cs2", "works.cellulose.note_provisional"], "cuprammonium_works": ["works.cellulose.note_cupra", "works.cellulose.note_provisional"]}
const PHENOLIC_METHODS := ["resol", "novolak_hexa"]
const PHENOLIC_METHOD_KEYS := {"resol": "works.resin.method.resol", "novolak_hexa": "works.resin.method.novolak_hexa"}
## FERM1-3 (docs/design/ferm1-fermentation.md 「FERM1-3 の文言」): the three fermentation works.
const FERM_KINDS := ["starch_sugar_works", "alcohol_distillery", "vinegar_works", "pharma_works", "solvent_works", "sugar_refinery", "accumulator_works", "photo_works", "silicon_furnace_works", "chlorosilane_works", "glue_works", "preserving_works"]
## FERM2-4: the pharmaceutical works' and the solvent works' makes.
const FERM2_PHARMA_MAKES := ["salicylic_kolbe", "salicylic_schmitt", "aspirin", "acetanilide"]
const FERM2_SOLVENT_MAKES := ["ether", "chloroform"]
const FERM2_MAKE_KEYS := {"salicylic_kolbe": "works.ferm2.make.salicylic_kolbe", "salicylic_schmitt": "works.ferm2.make.salicylic_schmitt", "aspirin": "works.ferm2.make.aspirin", "acetanilide": "works.ferm2.make.acetanilide", "ether": "works.ferm2.make.ether", "chloroform": "works.ferm2.make.chloroform"}
## FERM3S: the glue works' feed and product, the preserving works' food and method.
const FERM3_GLUE_RAW_KEYS := {"hide": "works.ferm3.raw.hide", "bone": "works.ferm3.raw.bone"}
const FERM3_GLUE_TARGET_KEYS := {"gelatin": "works.ferm3.target.gelatin", "glue": "works.ferm3.target.glue"}
const FERM3_FOOD_KEYS := {"meat": "works.ferm3.food.meat", "tuber": "works.ferm3.food.tuber", "sweet_root": "works.ferm3.food.sweet_root"}
const FERM3_METHOD_KEYS := {"salt": "works.ferm3.method.salt", "vinegar": "works.ferm3.method.vinegar"}
const FERM3_REFUSAL_KEYS := {"no_animal_glue": "works.ferm3.error.no_animal_glue", "no_edible_gelatin": "works.ferm3.error.no_edible_gelatin", "no_starch_stock": "works.ferm3.error.no_starch", "no_preserved_food": "works.ferm3.error.no_preserved_food"}
const FERM3_WARES := ["animal_glue", "edible_gelatin", "starch", "preserved_food"]
const FERM_PRE_METHODS := ["malting", "sugar_press", "starch_extraction"]
const FERM_PRE_KEYS := {"malting": "works.ferm.pre.malting", "sugar_press": "works.ferm.pre.sugar_press", "starch_extraction": "works.ferm.pre.starch_extraction"}
const FERM_DISTILL_BASES := ["grain", "dried_starch", "syrup"]
const FERM_DISTILL_BASE_KEYS := {"grain": "works.ferm.base.grain", "dried_starch": "works.ferm.base.dried_starch", "syrup": "works.ferm.base.syrup"}
const FERM_SACCHARIFY_METHODS := ["malt", "acid"]
const FERM_SACCHARIFY_KEYS := {"malt": "works.ferm.saccharify.malt", "acid": "works.ferm.saccharify.acid"}
const FERM_YEAST_STRAINS := ["brewing_1", "brewing_2_cold", "wild_monosaccharide"]
const FERM_ACETIC_METHODS := ["cask", "tower"]
const FERM_ACETIC_METHOD_KEYS := {"cask": "works.ferm.acetic.cask", "tower": "works.ferm.acetic.tower"}
const FERM_ACETIC_STRAINS := ["slow_cask", "fast_tower"]
const FERM_STRAIN_KEYS := {"brewing_1": "ferm_panel.strain.brewing_1", "brewing_2_cold": "ferm_panel.strain.brewing_2_cold", "wild_monosaccharide": "ferm_panel.strain.wild_monosaccharide", "slow_cask": "ferm_panel.strain.slow_cask", "fast_tower": "ferm_panel.strain.fast_tower"}
const FERM_REASON_KEYS := {"no_phenol": "works.resin.reason.no_phenol", "no_salicylic_acid": "works.ferm2.reason.no_salicylic_acid", "no_acetic_acid_feed": "works.ferm2.reason.no_acetic_acid_feed", "no_grain": "works.ferm.reason.no_grain", "no_sugar_root": "works.ferm.reason.no_sugar_root", "no_tuber": "works.ferm.reason.no_tuber", "no_malt": "works.ferm.reason.no_malt", "no_dried_starch": "works.ferm.reason.no_dried_starch", "no_sugar_syrup": "works.ferm.reason.no_sugar_syrup", "no_spirit": "works.ferm.reason.no_spirit", "methanol_in_spirit": "works.ferm.reason.methanol_in_spirit", "no_fuel": "works.reason.no_fuel", "no_water": "works.reason.water_short", "no_reagent_funds": "works.alizarin.reason.no_reagent_funds", "no_reagent_road": "works.alizarin.reason.no_reagent_road", "operating_funds": "factory_operation.reason.operating_funds", "no_lead_feed": "works.adv.reason.no_lead_feed", "no_litharge_feed": "works.adv.reason.no_litharge_feed", "no_silver_feed": "works.adv.reason.no_silver_feed", "no_nitric_acid_feed": "works.adv.reason.no_nitric_acid_feed", "no_carbon_feed": "works.adv.reason.no_carbon_feed", "no_silicon_metal_feed": "works.adv.reason.no_silicon_metal_feed", "no_hydrochloric_acid_feed": "works.adv.reason.no_hydrochloric_acid_feed", "no_sand": "works.reason.no_sand", "no_power": "works.cellulose.reason.no_power", "no_hide_pieces": "works.ferm3.reason.no_hide_pieces", "no_animal_bone": "works.ferm3.reason.no_animal_bone", "no_animal_meat": "works.ferm3.reason.no_animal_meat"}
const FERM_LIMIT_KEYS := {"phenol": "works.ferm2.limit.phenol", "salicylic_acid": "works.ferm2.limit.salicylic_acid", "acetic_acid": "works.ferm2.limit.acetic_acid", "grain": "works.nitric.reduced", "sugar_root": "works.nitric.reduced", "tuber": "works.nitric.reduced", "malt": "works.nitric.reduced", "dried_starch": "works.nitric.reduced", "sugar_syrup": "works.nitric.reduced", "spirit": "works.nitric.reduced", "methanol_in_spirit": "works.ferm.reason.methanol_in_spirit", "fuel": "works.nitric.reduced", "water": "works.reduced.water", "reagent_road": "works.ferm.reduced_reagent_road", "reagent_funds": "works.reduced.funds", "funds": "works.reduced.funds", "hide_pieces": "works.nitric.reduced", "animal_bone": "works.nitric.reduced", "animal_meat": "works.nitric.reduced"}
const FERM_RELEASED_KEYS := {
	# FERM3S: the glue and preserving works' outlets.
	"glue-liquor": "works.ferm3.released.glue_liquor",
	"glue-spent-stock": "works.ferm3.released.glue_spent_stock",
	"glue-filter-cake": "works.ferm3.released.glue_filter_cake",
	"glue-phosphate": "works.ferm3.released.glue_phosphate",
	"glue-spoiled": "works.ferm3.released.glue_spoiled",
	"glue-vapour": "works.ferm3.released.glue_vapour",
	"curing-liquor": "works.ferm3.released.curing_liquor",
	"kiln-gas": "works.ferm.released.kiln_gas", "kiln_gas": "works.ferm.released.kiln_gas",
	"evaporator-vapour": "works.ferm.released.evaporator_vapour", "evaporator_vapour": "works.ferm.released.evaporator_vapour",
	"press-pulp": "works.ferm.released.press_pulp", "press_pulp": "works.ferm.released.press_pulp",
	"dryer-vapour": "works.ferm.released.dryer_vapour", "dryer_vapour": "works.ferm.released.dryer_vapour",
	"starch-pulp": "works.ferm.released.starch_pulp", "starch_pulp": "works.ferm.released.starch_pulp",
	"starch-effluent": "works.ferm.released.starch_effluent", "starch_effluent": "works.ferm.released.starch_effluent",
	"vat-gas": "works.ferm.released.vat_gas", "vat_gas": "works.ferm.released.vat_gas",
	"stillage": "works.ferm.released.stillage",
	"saccharification-sludge": "works.ferm.released.saccharification_sludge", "saccharification_sludge": "works.ferm.released.saccharification_sludge",
	"acetic-gas": "works.ferm.released.acetic_gas", "acetic_gas": "works.ferm.released.acetic_gas",
	# ADV1S: the field-j works' outlets.
	"accumulator-gas": "works.adv.released.accumulator_gas",
	"lead-dross": "works.adv.released.lead_dross",
	"litharge-dross": "works.adv.released.litharge_dross",
	"photo-drying": "works.adv.released.photo_drying",
	"photo-nitrous-fumes": "works.adv.released.photo_nitrous_fumes",
	"silver-dross": "works.adv.released.silver_dross",
	"furnace-gas": "works.adv.released.furnace_gas",
	"silica-fume": "works.adv.released.silica_fume",
	"furnace-residue": "works.adv.released.furnace_residue",
	"furnace-volatiles": "works.adv.released.furnace_volatiles",
	"feed-ash": "works.adv.released.feed_ash",
	"chlorosilane-forerun": "works.adv.released.chlorosilane_forerun",
	"chlorosilane-pot": "works.adv.released.chlorosilane_pot",
	"chlorination-residue": "works.adv.released.chlorination_residue",
	"chlorosilane-vent": "works.adv.released.chlorosilane_vent",
	"acid-water": "works.adv.released.acid_water",
}
## ADV1S (docs/design/adv1-advanced-materials.md 「工場（ADV1e）」): the four
## field-j works are set and read as the fermentation works are.
const ADV_KINDS := ["accumulator_works", "photo_works", "silicon_furnace_works", "chlorosilane_works"]
const ADV_MAKES := {"accumulator_works": ["accumulator"], "photo_works": ["photo_paper"], "silicon_furnace_works": ["silicon_metal", "silicon_carbide"], "chlorosilane_works": ["chlorosilane_hcl", "chlorosilane_chlorine"]}
const ADV_MAKE_KEYS := {"accumulator": "works.adv.make.accumulator", "photo_paper": "works.adv.make.photo_paper", "silicon_metal": "works.adv.make.silicon_metal", "silicon_carbide": "works.adv.make.silicon_carbide", "chlorosilane_hcl": "works.adv.make.chlorosilane_hcl", "chlorosilane_chlorine": "works.adv.make.chlorosilane_chlorine"}
## What the merchants sold them (the warehouse's feeds are ITEM_KEYS').
const ADV_USED_KEYS := {"salt": "works.adv.merchant.salt", "blank_paper": "works.adv.merchant.blank_paper", "graphite_electrode": "works.adv.merchant.graphite_electrode", "chlorine": "works.adv.merchant.chlorine", "sulfuric_acid": "location_study.material_name.sulfuric_acid"}
## What a short day lacked: 「%s が足りないため、減らして動かしています。」.
const ADV_LIMIT_KEYS := {"lead": "works.adv.limit.lead", "litharge": "works.adv.limit.litharge", "silver": "works.adv.limit.silver", "nitric_acid": "works.adv.limit.nitric_acid", "sand": "works.adv.limit.sand", "carbon": "works.adv.limit.carbon", "silicon_metal": "works.adv.limit.silicon_metal", "hydrochloric_acid": "works.adv.limit.hydrochloric_acid", "power": "works.adv.limit.power"}
## The sales' refusals, by code.
const ADV_REFUSAL_KEYS := {"no_accumulator": "works.adv.error.no_accumulator", "no_photo_paper": "works.adv.error.no_photo_paper", "no_silicon_metal_stock": "works.adv.error.no_silicon_metal", "no_silicon_carbide_stock": "works.adv.error.no_silicon_carbide", "no_chlorosilane": "works.adv.error.no_chlorosilane"}
const ADV_WARES := ["accumulator", "photo_paper", "silicon_metal", "silicon_carbide", "chlorosilane"]
const DYESTUFF_REASON_KEYS := {"no_tar": "works.tar_distillery.reason.no_tar", "no_crude_anthracene": "works.alizarin.reason.no_crude_anthracene", "no_sulfuric_acid": "works.reason.no_sulfuric_acid", "no_soda_ash": "works.reason.no_soda_ash", "no_quicklime": "works.reason.no_quicklime", "no_limestone": "works.reason.no_limestone", "no_fuel": "works.reason.no_fuel", "no_water": "works.reason.water_short", "no_reagent_funds": "works.alizarin.reason.no_reagent_funds", "no_reagent_road": "works.alizarin.reason.no_reagent_road", "operating_funds": "factory_operation.reason.operating_funds"}
const DYESTUFF_LIMIT_KEYS := {"tar": "works.nitric.reduced", "crude_anthracene": "works.nitric.reduced", "acid": "works.nitric.reduced", "soda_ash": "works.refinery.reduced_causticize", "quicklime": "works.refinery.reduced_causticize", "limestone": "works.nitric.reduced", "fuel": "works.nitric.reduced", "reagent_road": "works.nitric.reduced", "water": "works.reduced.water", "reagent_funds": "works.reduced.funds", "funds": "works.reduced.funds"}
const DYESTUFF_NOTES := {"tar_distillery": ["works.tar_distillery.note_aggregate", "works.dyestuff.note_provisional"], "alizarin_works": ["works.alizarin.note_recipe", "works.alizarin.note_prices", "works.alizarin.note_toxic", "works.dyestuff.note_provisional"]}
## POLY1e (docs/design/pet1-petroleum-polymers.md 「POLY1e の質問への答えと
## 文言」): the rubber works' reasons, short days and notes.
const RUBBER_REASON_KEYS := {"no_crude_rubber": "works.rubber.reason.no_crude_rubber", "no_sulfur_road": "works.rubber.reason.no_sulfur_road", "no_fuel": "works.reason.no_fuel", "no_water": "works.reason.water_short", "operating_funds": "factory_operation.reason.operating_funds"}
const RUBBER_LIMIT_KEYS := {"crude_rubber": "works.nitric.reduced", "fuel": "works.nitric.reduced", "sulfur_road": "works.nitric.reduced", "water": "works.reduced.water", "funds": "works.reduced.funds"}
const RUBBER_NOTES := ["works.rubber.note_fuel", "works.rubber.note_materials", "works.rubber.note_provisional"]
const REFINERY_REASON_KEYS := {"no_crude": "works.refinery.reason.no_crude", "no_wash_acid": "works.refinery.reason.no_wash_acid", "no_soda_ash": "works.reason.no_soda_ash", "no_quicklime": "works.reason.no_quicklime", "no_fuel": "works.reason.no_fuel", "no_water": "works.reason.water_short", "operating_funds": "factory_operation.reason.operating_funds"}
const RETORT_REASON_KEYS := {"no_rock": "works.retort.reason.no_rock", "no_fuel": "works.reason.no_fuel", "no_water": "works.reason.water_short", "operating_funds": "factory_operation.reason.operating_funds"}
const REFINERY_LIMIT_KEYS := {"crude": "works.nitric.reduced", "wash_acid": "works.nitric.reduced", "fuel": "works.nitric.reduced", "soda_ash": "works.refinery.reduced_causticize", "quicklime": "works.refinery.reduced_causticize", "water": "works.reduced.water", "funds": "works.reduced.funds"}
const RETORT_LIMIT_KEYS := {"rock": "works.nitric.reduced", "fuel": "works.nitric.reduced", "water": "works.reduced.water", "funds": "works.reduced.funds"}
## The still's rows, as the petroleum bench names them, in the order they come
## over; the refinery's cuts always end a receiver at the kerosene.
const REFINERY_CUTS := ["naphtha", "kerosene", "middle", "heavy"]
const REFINERY_CUT_KEYS := {"naphtha": "petroleum_lab.cut.naphtha", "kerosene": "petroleum_lab.cut.kerosene", "middle": "petroleum_lab.cut.middle", "heavy": "petroleum_lab.cut.heavy"}
const REFINERY_DEFAULT_CUTS := ["naphtha", "kerosene", "heavy"]
const SLUDGE_CHOICES := ["discard", "recover"]
const SLUDGE_KEYS := {"discard": "works.refinery.sludge_discard", "recover": "works.refinery.sludge_recover"}
## PET1e 「蒸留のしかた」: cracking holds the record's rows and presses no wax.
const REFINERY_METHODS := ["straight", "cracking"]
const REFINERY_METHOD_KEYS := {"straight": "works.refinery.method_straight", "cracking": "works.refinery.method_cracking"}
const REFINERY_CRACKING_CUTS := ["naphtha", "kerosene", "heavy"]
const ROCKS := ["oil_shale", "cannel_coal"]
const ROCK_KEYS := {"oil_shale": "pet.bed.oil_shale", "cannel_coal": "pet.bed.cannel_coal"}
const AMMONIA_LIMIT_KEYS := {"coke": "works.ammonia.reason.coke_short", "soda_ash": "works.ammonia.reason.causticize_short", "quicklime": "works.ammonia.reason.causticize_short", "hydrogen": "works.ammonia.reason.hydrogen", "coke_oven_gas": "works.ammonia.reason.coke_oven_gas_short", "power": "works.ammonia.reason.power", "fuel": "works.reason.no_fuel", "water": "works.reduced.water", "funds": "works.reduced.funds"}

signal changed

var heading: Label
var description: Label
var kind_choice: OptionButton
var no_forest: Label
var form: VBoxContainer
var rate_spin: SpinBox
var temperature_choice: OptionButton
## MET1d-2: the blast furnace's inputs (fuel, limestone, stove, blast).
var furnace_box: VBoxContainer
var furnace: Dictionary = {}
## CER1d: the glassworks' batch and fuel, the lime kiln's fuel.
var glass_box: VBoxContainer
var glass: Dictionary = {}
var lime_box: VBoxContainer
var lime: Dictionary = {}
## GEO1d-5: the porcelain kiln's body, firing and fuel.
var porcelain_box: VBoxContainer
var porcelain: Dictionary = {}
## ACID2d-1: the superphosphate works' feed and curing days.
var superphosphate_box: VBoxContainer
var superphosphate: Dictionary = {}
## FAT1d: the soap works' tallow percentage and fuel.
var soap_box: VBoxContainer
var soap: Dictionary = {}
## ACID2d-2: the ammonium sulfate works' boiler fuel.
var ammonium_sulfate_box: VBoxContainer
var ammonium_sulfate: Dictionary = {}
## ELEC2d: the power house's and the salt electrolysis works' forms.
var power_box: VBoxContainer
var power: Dictionary = {}
var cells_box: VBoxContainer
var cells: Dictionary = {}
## HP1d: the ammonia synthesis works' form.
var ammonia_box: VBoxContainer
var ammonia: Dictionary = {}
var quote_lines: Array[Label] = []
var quote_error: Label
var build_button: Button
## MET1d-1.1: 「%sを建てました（%s）。」 after 「建設する」 (cleared at another point).
var result: Label
var _shown_at := Vector2.INF
## MET1d-1.1: the last command's sentence in a works' details (「次の日から新しい量で
## 動かします。」, 「副産物を処分しました（%s 銀）。」): {"id": works id, "text": …}.
static var notice := {}
## The forest and land at the selected point (`works_site_in`) and the estimate.
var site: Dictionary = {}
var quote: Dictionary = {}
var _rate_rows: Dictionary = {}
## HP1e-2: the nitric acid works' form.
var nitric_box: VBoxContainer
var nitric: Dictionary = {}
## PET1d: the chosen kind's description, and the refinery's and the shale
## retort works' forms.
var kind_note: Label
var refinery_box: VBoxContainer
var refinery: Dictionary = {}
var retort_box: VBoxContainer
## POLY1e: the rubber works' form.
var rubber_box: VBoxContainer
var rubber: Dictionary = {}
## POLY1c-3: the phenolic resin works' method and filling.
var resin_box: VBoxContainer
var resin: Dictionary = {}
## FERM1-3: the three fermentation works' forms.
var alumina_box: VBoxContainer
var alumina_form := {}
## ELEC4-5S: the anode and fluoride works' inputs, by kind.
var pot_boxes := {}
var pot_forms := {}
var ferm_box: VBoxContainer
var ferm: Dictionary = {}
## POLY1d-3: the four regenerated-cellulose works' settings (kind -> box, inputs).
var cellulose_boxes := {}
var cellulose := {}
## ACID2e: the powder magazine's form.
var magazine_box: VBoxContainer
var magazine: Dictionary = {}
var retort: Dictionary = {}
## HP1d.1: an ammonium sulfate works on liquid ammonia is sized in its kg.
var _liquid_rate: SpinBox


func _init() -> void:
	name = "WorksPanel"
	add_theme_constant_override("separation", 8)
	heading = View.label(tr("works.panel.heading"), "SectionTitle")
	heading.name = "WorksHeading"
	add_child(heading)
	description = View.label(tr("works.panel.description"), "MutedLabel", true)
	description.name = "WorksDescription"
	add_child(description)
	kind_choice = OptionButton.new()
	kind_choice.name = "WorksKind"
	kind_choice.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	kind_choice.custom_minimum_size = Vector2(100, 28)
	for kind in KINDS: View.add_option(kind_choice, tr(NAME_KEYS[kind]), kind)
	kind_choice.item_selected.connect(func(_index: int):
		_render()
		requote())
	add_child(kind_choice)
	kind_note = View.label("", "MutedLabel", true)
	kind_note.name = "WorksKindNote"
	add_child(kind_note)
	no_forest = View.label(tr("works.error.no_forest"), "WarningLabel", true)
	no_forest.name = "WorksNoForest"
	add_child(no_forest)
	form = VBoxContainer.new()
	form.name = "WorksForm"
	form.add_theme_constant_override("separation", 6)
	add_child(form)
	# One amount input per kind (each with its own label and unit), shown for the chosen kind.
	for kind in KINDS:
		if kind in FORM_KINDS: continue
		var spin := rate_row(form, str(RATE_KEYS[kind]), "WorksFormRate_" + kind)
		if kind == "superphosphate_works": spin.max_value = 36.0
		if kind == "ammonium_sulfate_works": spin.max_value = 50.0
		if kind == "soap_works":
			spin.step = 0.01
			spin.max_value = 2000.0
		if RATE_DEFAULTS.has(kind): spin.value = float(RATE_DEFAULTS[kind])
		spin.value_changed.connect(func(_value: float): requote())
		_rate_rows[kind] = spin
	for kind: String in NucAl.NUC_KINDS:
		var feed: SpinBox = _rate_rows[kind]
		feed.min_value = 1.0
		feed.max_value = 100000.0
		feed.step = 1.0
		feed.set_value_no_signal(float(NucAl.NUC_DEFAULT_KG[kind]))
	alumina_box = VBoxContainer.new()
	alumina_box.name = "WorksFormAlumina"
	form.add_child(alumina_box)
	for kind: String in NucAl.POT_KINDS:
		var box := VBoxContainer.new()
		box.name = "WorksFormPot_" + kind
		form.add_child(box)
		pot_boxes[kind] = box
	_liquid_rate = rate_row(form, "works.ammonium_sulfate.rate_liquid", "WorksFormRate_ammonium_sulfate_liquid")
	_liquid_rate.max_value = 1250.0
	_liquid_rate.value = 25.0
	_liquid_rate.value_changed.connect(func(_value: float): requote())
	resin_box = VBoxContainer.new()
	resin_box.name = "WorksFormResin"
	resin_box.add_theme_constant_override("separation", 6)
	form.add_child(resin_box)
	resin = resin_inputs(resin_box, "WorksFormResin", true)
	(resin.method as OptionButton).item_selected.connect(func(_index: int): requote())
	(resin.filled as CheckBox).toggled.connect(func(_on: bool): requote())
	ferm_box = VBoxContainer.new()
	ferm_box.name = "WorksFormFerm"
	ferm_box.add_theme_constant_override("separation", 6)
	form.add_child(ferm_box)
	ferm = ferm_inputs(ferm_box, "WorksFormFerm", true, func(): requote())
	for kind: String in CELLULOSE_KINDS:
		var cellulose_box := VBoxContainer.new()
		cellulose_box.name = "WorksFormCellulose_" + kind
		cellulose_box.add_theme_constant_override("separation", 6)
		form.add_child(cellulose_box)
		cellulose_boxes[kind] = cellulose_box
		cellulose[kind] = cellulose_inputs(cellulose_box, "WorksFormCellulose_" + kind, kind, true)
		for control: Variant in (cellulose[kind] as Dictionary).values():
			if control is OptionButton: (control as OptionButton).item_selected.connect(func(_index: int): requote())
			elif control is CheckBox: (control as CheckBox).toggled.connect(func(_on: bool): requote())
			elif control is SpinBox: (control as SpinBox).value_changed.connect(func(_value: float): requote())
	temperature_choice = OptionButton.new()
	temperature_choice.name = "WorksFormTemperature"
	temperature_choice.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	temperature_choice.custom_minimum_size = Vector2(100, 28)
	temperature_choice.item_selected.connect(func(_index: int): requote())
	form.add_child(temperature_choice)
	furnace_box = VBoxContainer.new()
	furnace_box.name = "WorksFormFurnace"
	furnace_box.add_theme_constant_override("separation", 6)
	form.add_child(furnace_box)
	furnace = furnace_inputs(furnace_box, "WorksFormFurnace", {}, 0.0, true)
	(furnace.fuel as OptionButton).item_selected.connect(func(_index: int): requote())
	(furnace.limestone as SpinBox).value_changed.connect(func(_value: float): requote())
	(furnace.stove as CheckBox).toggled.connect(func(_on: bool):
		_render()
		requote())
	(furnace.blast as SpinBox).value_changed.connect(func(_value: float): requote())
	glass_box = VBoxContainer.new()
	glass_box.name = "WorksFormGlass"
	glass_box.add_theme_constant_override("separation", 6)
	form.add_child(glass_box)
	glass = kiln_inputs(glass_box, "WorksFormGlass", true, 2.0)
	lime_box = VBoxContainer.new()
	lime_box.name = "WorksFormLime"
	lime_box.add_theme_constant_override("separation", 6)
	form.add_child(lime_box)
	lime = kiln_inputs(lime_box, "WorksFormLime", false, 2.0)
	(lime.fuel as OptionButton).item_selected.connect(func(_i: int): (lime.fuel as OptionButton).set_meta("chosen", true))
	porcelain_box = VBoxContainer.new()
	porcelain_box.name = "WorksFormPorcelain"
	porcelain_box.add_theme_constant_override("separation", 6)
	form.add_child(porcelain_box)
	porcelain = porcelain_inputs(porcelain_box, "WorksFormPorcelain", {})
	(porcelain.kiln_c as SpinBox).value_changed.connect(func(_value: float): requote())
	(porcelain.hold as SpinBox).value_changed.connect(func(_value: float): requote())
	for inputs: Dictionary in [glass, lime, porcelain]:
		(inputs.fuel as OptionButton).item_selected.connect(func(_index: int): requote())
		for part: SpinBox in (inputs.parts as Dictionary).values():
			part.value_changed.connect(func(_value: float): requote())
	superphosphate_box = VBoxContainer.new()
	superphosphate_box.name = "WorksFormSuperphosphate"
	superphosphate_box.add_theme_constant_override("separation", 6)
	form.add_child(superphosphate_box)
	superphosphate = superphosphate_inputs(superphosphate_box, "WorksFormSuperphosphate", {})
	(superphosphate.feed as OptionButton).item_selected.connect(func(_index: int): requote())
	(superphosphate.days as SpinBox).value_changed.connect(func(_value: float): requote())
	soap_box = VBoxContainer.new()
	soap_box.name = "WorksFormSoap"
	soap_box.add_theme_constant_override("separation", 6)
	form.add_child(soap_box)
	soap = soap_inputs(soap_box, "WorksFormSoap")
	(soap.tallow as SpinBox).value_changed.connect(func(_value: float): requote())
	(soap.fuel as OptionButton).item_selected.connect(func(_index: int): requote())
	ammonium_sulfate_box = VBoxContainer.new()
	ammonium_sulfate_box.name = "WorksFormAmmoniumSulfate"
	ammonium_sulfate_box.add_theme_constant_override("separation", 6)
	form.add_child(ammonium_sulfate_box)
	ammonium_sulfate = ammonium_sulfate_inputs(ammonium_sulfate_box, "WorksFormAs")
	(ammonium_sulfate.fuel as OptionButton).item_selected.connect(func(_index: int): requote())
	(ammonium_sulfate.feed as OptionButton).item_selected.connect(func(_index: int):
		_render()
		requote())
	power_box = VBoxContainer.new()
	power_box.name = "WorksFormPower"
	power_box.add_theme_constant_override("separation", 6)
	form.add_child(power_box)
	power = power_inputs(power_box, "WorksFormPower")
	(power.engine as OptionButton).item_selected.connect(func(_index: int):
		_fit_power_range(true)
		_render()
		requote())
	(power.rating as SpinBox).value_changed.connect(func(_value: float): requote())
	(power.fuel as OptionButton).item_selected.connect(func(_index: int): requote())
	cells_box = VBoxContainer.new()
	cells_box.name = "WorksFormCells"
	cells_box.add_theme_constant_override("separation", 6)
	form.add_child(cells_box)
	cells = cell_inputs(cells_box, "WorksFormCells")
	(cells.count as SpinBox).value_changed.connect(func(_value: float): requote())
	(cells.draw as SpinBox).value_changed.connect(func(_value: float): requote())
	for choice: OptionButton in [cells.anode, cells.finish]:
		choice.item_selected.connect(func(_index: int): requote())
	ammonia_box = VBoxContainer.new()
	ammonia_box.name = "WorksFormAmmonia"
	ammonia_box.add_theme_constant_override("separation", 6)
	form.add_child(ammonia_box)
	ammonia = ammonia_inputs(ammonia_box, "WorksFormAmmonia", {})
	fit_nitrogen(ammonia)
	for spin: SpinBox in [ammonia.kg, ammonia.pressure, ammonia.temperature]:
		spin.value_changed.connect(func(_value: float): requote())
	(ammonia.drive as OptionButton).item_selected.connect(func(_index: int): requote())
	(ammonia.source as OptionButton).item_selected.connect(func(_index: int):
		fit_nitrogen(ammonia)
		requote())
	(ammonia.nitrogen as OptionButton).item_selected.connect(func(_index: int): requote())
	nitric_box = VBoxContainer.new()
	nitric_box.name = "WorksFormNitric"
	nitric_box.add_theme_constant_override("separation", 6)
	form.add_child(nitric_box)
	nitric = nitric_inputs(nitric_box, "WorksFormNitric", {})
	for spin: SpinBox in [nitric.kg, nitric.towers, nitric.water]:
		spin.value_changed.connect(func(_value: float): requote())
	(nitric.method as OptionButton).item_selected.connect(func(_index: int): requote())
	(nitric.soda as CheckBox).toggled.connect(func(_on: bool): requote())
	refinery_box = VBoxContainer.new()
	refinery_box.name = "WorksFormRefinery"
	refinery_box.add_theme_constant_override("separation", 6)
	form.add_child(refinery_box)
	refinery = refinery_inputs(refinery_box, "WorksFormRefinery", true, requote)
	retort_box = VBoxContainer.new()
	retort_box.name = "WorksFormRetort"
	retort_box.add_theme_constant_override("separation", 6)
	form.add_child(retort_box)
	retort = retort_inputs(retort_box, "WorksFormRetort", true)
	(retort.rock as OptionButton).item_selected.connect(func(_index: int): requote())
	(retort.rate as SpinBox).value_changed.connect(func(_value: float): requote())
	rubber_box = VBoxContainer.new()
	rubber_box.name = "WorksFormRubber"
	rubber_box.add_theme_constant_override("separation", 6)
	form.add_child(rubber_box)
	rubber = rubber_inputs(rubber_box, "WorksFormRubber", true)
	(rubber.cure as OptionButton).item_selected.connect(func(_index: int):
		show_cure_warning(rubber)
		requote())
	(rubber.rate as SpinBox).value_changed.connect(func(_value: float): requote())
	magazine_box = VBoxContainer.new()
	magazine_box.name = "WorksFormMagazine"
	magazine_box.add_theme_constant_override("separation", 6)
	form.add_child(magazine_box)
	magazine = magazine_inputs(magazine_box, "WorksFormMagazine", requote)
	for index in range(3):
		var line := View.label("", "", true)
		line.name = "WorksQuoteLine%d" % index
		form.add_child(line)
		quote_lines.append(line)
	quote_error = View.label("", "DangerLabel", true)
	quote_error.name = "WorksQuoteError"
	form.add_child(quote_error)
	build_button = View.button(form, tr("mine.panel.build"), build)
	build_button.name = "WorksBuild"
	build_button.theme_type_variation = "AccentButton"
	result = View.label("", "MutedLabel", true)
	result.name = "WorksResult"
	add_child(result)


## An amount input from a catalog text with one %s: the text before %s is the
## label, the text after it the unit of the field (「伐る量」 [ 2.0 t/日（乾いた木の量）]).
## The label stands on its own line, the field (and a built works' 「変更する」)
## under it, so the long units fit the 300 px column.
static func rate_row(parent: Control, key: String, node_name: String) -> SpinBox:
	var text := str(TranslationServer.translate(key))
	var parts := text.split("%s", true, 1)
	var box := VBoxContainer.new()
	box.name = node_name + "Box"
	box.add_theme_constant_override("separation", 2)
	parent.add_child(box)
	box.add_child(View.label(parts[0].strip_edges(), "", true))
	var row := View.row(box)
	row.name = node_name + "Row"
	row.add_theme_constant_override("separation", 8)
	var spin := SpinBox.new()
	spin.name = node_name
	spin.min_value = RATE_MIN
	spin.max_value = RATE_MAX
	spin.step = 0.1
	spin.value = RATE_DEFAULT
	spin.suffix = parts[1].strip_edges() if parts.size() > 1 else ""
	spin.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	spin.custom_minimum_size = Vector2(120, 28)
	row.add_child(spin)
	return spin


## A kiln's 「最終の温度 %d ℃」 choice from the region's wood temperatures.
static func fill_temperatures(choice: OptionButton, temperatures: Array, chosen: int) -> void:
	choice.clear()
	for t: Variant in temperatures:
		View.add_option(choice, str(TranslationServer.translate("works.kiln.temperature")) % int(t), int(t))
	View.choose(choice, chosen)


## MET1d-2: an input whose catalog text holds `placeholder` (「送風の温度 %d ℃」):
## the label before it, the field with the unit after it (as `rate_row`).
static func value_row(parent: Control, key: String, node_name: String, placeholder: String, low: float, high: float, step: float) -> SpinBox:
	var text := str(TranslationServer.translate(key))
	var parts := text.split(placeholder, true, 1)
	var box := VBoxContainer.new()
	box.name = node_name + "Box"
	box.add_theme_constant_override("separation", 2)
	parent.add_child(box)
	box.add_child(View.label(parts[0].strip_edges(), "", true))
	var row := View.row(box)
	row.name = node_name + "Row"
	row.add_theme_constant_override("separation", 8)
	var spin := SpinBox.new()
	spin.name = node_name
	spin.min_value = low
	spin.max_value = high
	spin.step = step
	spin.suffix = parts[1].strip_edges().replace("%%", "%") if parts.size() > 1 else ""
	spin.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	spin.custom_minimum_size = Vector2(120, 28)
	row.add_child(spin)
	return spin


## MET1d-2: the furnace inputs (design 「画面（MET1d-2）」): 「燃料」 (「木炭」
## 「コークス」), 「石灰石（鉱石 1 t あたり）%s t」, 「熱風炉をつける（建設費 %s 銀）」
## (the build form only) and 「送風の温度 %d ℃」, which without a stove shows the
## outside air and cannot be changed (with the MutedLabel under it).
static func furnace_inputs(parent: Control, prefix: String, limits: Dictionary, ambient_c: float, with_stove_check: bool) -> Dictionary:
	var fuel := View.option(parent, str(TranslationServer.translate("works.furnace.fuel")))
	fuel.name = prefix + "Fuel"
	for item in FUELS: View.add_option(fuel, item_name(item), item)
	View.choose(fuel, "coke")
	var limestone := value_row(parent, "works.furnace.limestone", prefix + "Limestone", "%s", 0.0, float(limits.get("max_limestone_t_per_t", 2.0)), 0.05)
	limestone.value = LIMESTONE_DEFAULT
	var stove: CheckBox = null
	if with_stove_check:
		stove = CheckBox.new()
		stove.name = prefix + "Stove"
		stove.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		stove.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		parent.add_child(stove)
	var blast := value_row(parent, "works.furnace.blast", prefix + "Blast", "%d", -50.0, float(limits.get("max_blast_c", 800)), 1.0)
	blast.rounded = true
	blast.value = roundf(ambient_c)
	var cold := View.label(str(TranslationServer.translate("works.furnace.cold_blast")), "MutedLabel", true)
	cold.name = prefix + "ColdBlast"
	parent.add_child(cold)
	return {"fuel": fuel, "limestone": limestone, "stove": stove, "blast": blast, "cold": cold}


## CER1d: a kiln's inputs (design 「CER1d の設計」画面): the glassworks' batch
## parts per tonne (「砂（配合 1 t あたり）%s t」「ソーダ灰（同）%s t」…) and
## 「燃料」 (「石炭」「木炭」「木材」).
static func kiln_inputs(parent: Control, prefix: String, with_batch: bool, max_part: float) -> Dictionary:
	var parts := {}
	if with_batch:
		for entry: Array in BATCH_PARTS:
			var spin := value_row(parent, str(entry[1]), prefix + "Part_" + str(entry[0]), "%s", 0.0, max_part, 0.01)
			spin.value = float(entry[2])
			parts[str(entry[0])] = spin
	var fuel := View.option(parent, str(TranslationServer.translate("works.furnace.fuel")))
	fuel.name = prefix + "Fuel"
	for item in KILN_FUELS: View.add_option(fuel, kiln_fuel_name(item), item)
	View.choose(fuel, "coal")
	return {"parts": parts, "fuel": fuel}


## GEO1d-5: the porcelain kiln's inputs: the body parts per tonne, the kiln's
## temperature (℃) and hold (hours), and 「燃料」. `limits` is the kiln's range
## from the server (the first form uses the defaults).
static func porcelain_inputs(parent: Control, prefix: String, limits: Dictionary) -> Dictionary:
	var parts := {}
	for entry: Array in PORCELAIN_PARTS:
		var spin := value_row(parent, str(entry[1]), prefix + "Part_" + str(entry[0]), "%s", 0.0, 2.0, 0.01)
		spin.value = float(entry[2])
		parts[str(entry[0])] = spin
	var kiln_c := value_row(parent, "works.porcelain.kiln_c", prefix + "KilnC", "%d", float(limits.get("min_c", 1000)), float(limits.get("max_c", 1500)), 10.0)
	kiln_c.rounded = true
	kiln_c.value = 1300
	var hold := value_row(parent, "works.porcelain.hold", prefix + "Hold", "%d", float(limits.get("min_hold_hours", 1)), float(limits.get("max_hold_hours", 24)), 1.0)
	hold.rounded = true
	hold.value = 8
	var fuel := View.option(parent, str(TranslationServer.translate("works.furnace.fuel")))
	fuel.name = prefix + "Fuel"
	for item in KILN_FUELS: View.add_option(fuel, kiln_fuel_name(item), item)
	View.choose(fuel, "coal")
	return {"parts": parts, "kiln_c": kiln_c, "hold": hold, "fuel": fuel}


## GEO1d-5: the porcelain form's arguments (the three parts in order, the
## kiln's temperature and hold, the fuel).
static func porcelain_args(inputs: Dictionary) -> Array:
	var out := []
	var parts: Dictionary = inputs.parts
	for entry: Array in PORCELAIN_PARTS: out.append((parts[str(entry[0])] as SpinBox).value)
	out.append((inputs.kiln_c as SpinBox).value)
	out.append((inputs.hold as SpinBox).value)
	out.append(str(View.value(inputs.fuel)))
	return out


## CER1d: the kiln form's arguments (the batch parts in order, the fuel).
static func kiln_args(inputs: Dictionary) -> Array:
	var out := []
	var parts: Dictionary = inputs.parts
	for entry: Array in BATCH_PARTS:
		if parts.has(str(entry[0])): out.append((parts[str(entry[0])] as SpinBox).value)
	out.append(str(View.value(inputs.fuel)))
	return out


## ACID2d-1: the superphosphate works' inputs (feed: phosphate_rock | bone_ash,
## curing days 1..365 default 14).
static func superphosphate_inputs(parent: Control, prefix: String, limits: Dictionary) -> Dictionary:
	var feed := View.option(parent, str(TranslationServer.translate("works.superphosphate.feed")))
	feed.name = prefix + "Feed"
	for item in SUPERPHOSPHATE_FEEDS: View.add_option(feed, item_name(item), item)
	View.choose(feed, "phosphate_rock")
	var days := value_row(parent, "works.superphosphate.days", prefix + "Days", "%d", float(limits.get("min_curing_days", 1)), float(limits.get("max_curing_days", 365)), 1.0)
	days.rounded = true
	days.value = float(limits.get("default_curing_days", 14))
	return {"feed": feed, "days": days}


static func superphosphate_args(inputs: Dictionary) -> Array:
	return [str(View.value(inputs.feed)), roundi((inputs.days as SpinBox).value)]


## FAT1d: soap works inputs (tallow share %, remainder note, fuel).
static func soap_inputs(parent: Control, prefix: String) -> Dictionary:
	var tallow := value_row(parent, "works.soap.tallow_percent", prefix + "Tallow", "%d", 0.0, 100.0, 1.0)
	tallow.rounded = true
	tallow.value = 60
	var note := View.label(str(TranslationServer.translate("works.soap.tallow_note")), "MutedLabel", true)
	note.name = prefix + "TallowNote"
	parent.add_child(note)
	var fuel := View.option(parent, str(TranslationServer.translate("works.furnace.fuel")))
	fuel.name = prefix + "Fuel"
	for item in KILN_FUELS: View.add_option(fuel, kiln_fuel_name(item), item)
	View.choose(fuel, "wood")
	return {"tallow": tallow, "fuel": fuel}


static func soap_args(inputs: Dictionary) -> Array:
	return [roundi((inputs.tallow as SpinBox).value), str(View.value(inputs.fuel))]


## ACID2d-2: ammonium sulfate works fuel input (coal, charcoal, wood), and
## HP1d 「原料」; liquid ammonia needs no still, so no fuel.
static func ammonium_sulfate_inputs(parent: Control, prefix: String) -> Dictionary:
	var feed := View.option(parent, str(TranslationServer.translate("works.ammonium_sulfate.feed")))
	feed.name = prefix + "Feed"
	for item: String in AMMONIA_FEEDS: View.add_option(feed, item_name(str(AMMONIA_FEEDS[item])), item)
	View.choose(feed, "liquor")
	var fuel_box := VBoxContainer.new()
	fuel_box.name = prefix + "FuelBox"
	parent.add_child(fuel_box)
	var fuel := fuel_option(fuel_box, prefix + "Fuel", "coal")
	feed.item_selected.connect(func(_index: int): fuel_box.visible = str(View.value(feed)) == "liquor")
	return {"fuel": fuel, "feed": feed, "fuel_box": fuel_box}


static func ammonium_sulfate_args(inputs: Dictionary) -> Array:
	return [str(View.value(inputs.fuel)), str(View.value(inputs.feed))]


## HP1d: 「水素の出どころ」 (HP1f-1.1), 「1 日につくるアンモニア %s kg」,
## 「圧力 %s atm」, 「温度 %d ℃」 and 「圧縮の動力」.
static func ammonia_inputs(parent: Control, prefix: String, limits: Dictionary) -> Dictionary:
	var source := labelled_option(parent, "works.ammonia.source", prefix + "Source", SOURCES, SOURCE_KEYS)
	var nitrogen := labelled_option(parent, "works.ammonia.nitrogen", prefix + "Nitrogen", NITROGEN_SOURCES, NITROGEN_KEYS)
	var kg := value_row(parent, "works.ammonia.rate", prefix + "Rate", "%s", float(limits.get("min_kg", 20.0)), float(limits.get("max_kg", 2000.0)), 1.0)
	kg.value = float(limits.get("default_kg", 20.0))
	var rest := ammonia_condition_inputs(parent, prefix, limits)
	rest["kg"] = kg
	rest["source"] = source
	rest["nitrogen"] = nitrogen
	return rest


## HP1f-2.1: the nitrogen's source follows the hydrogen's: coke-oven gas is
## always separated from air, coal takes the producer gas's nitrogen; only a
## salt electrolysis works chooses.
static func fit_nitrogen(inputs: Dictionary) -> void:
	var source := str(View.value(inputs.source))
	var nitrogen := inputs.nitrogen as OptionButton
	if source == "coke_oven_gas": View.choose(nitrogen, "air_separation")
	elif source == "coal": View.choose(nitrogen, "hydrogen_combustion")
	nitrogen.disabled = source != "electrolysis"


## HP1d: the conditions a built works can change.
static func ammonia_condition_inputs(parent: Control, prefix: String, limits: Dictionary) -> Dictionary:
	var pressure := value_row(parent, "works.ammonia.pressure", prefix + "Pressure", "%s", float(limits.get("min_atm", 100)), float(limits.get("max_atm", 300)), 1.0)
	pressure.rounded = true
	pressure.value = float(limits.get("default_atm", 200))
	var temperature := value_row(parent, "works.ammonia.temperature", prefix + "Temperature", "%d", float(limits.get("min_c", 450)), float(limits.get("max_c", 550)), 1.0)
	temperature.rounded = true
	temperature.value = float(limits.get("default_c", 500))
	var drive := labelled_option(parent, "works.ammonia.drive", prefix + "Drive", DRIVES, DRIVE_KEYS)
	return {"pressure": pressure, "temperature": temperature, "drive": drive}


## The conditions' arguments; `source` is a built works' (it cannot change),
## else the form's choice.
static func ammonia_condition_args(inputs: Dictionary, source := "", nitrogen := "") -> Array:
	var from := source if not source.is_empty() else str(View.value(inputs.source))
	var nitrogen_from := nitrogen if not nitrogen.is_empty() else (str(View.value(inputs.nitrogen)) if inputs.has("nitrogen") else "hydrogen_combustion")
	return [roundi((inputs.pressure as SpinBox).value), roundi((inputs.temperature as SpinBox).value), str(View.value(inputs.drive)), from, nitrogen_from]


static func ammonia_args(inputs: Dictionary) -> Array:
	return [(inputs.kg as SpinBox).value] + ammonia_condition_args(inputs)


## HP1e-2: 「製法」, 「1 日につくる硝酸 %s kg（純分）」 and the settings a built
## works can change.
static func nitric_inputs(parent: Control, prefix: String, limits: Dictionary) -> Dictionary:
	var method := labelled_option(parent, "works.nitric.method", prefix + "Method", NITRIC_METHODS, NITRIC_METHOD_KEYS)
	var kg := value_row(parent, "works.nitric.rate", prefix + "Rate", "%s", float(limits.get("min_kg", 20.0)), float(limits.get("max_kg", 2000.0)), 1.0)
	kg.value = float(limits.get("default_kg", 200.0))
	var rest := nitric_condition_inputs(parent, prefix, limits)
	rest["method"] = method
	rest["kg"] = kg
	return rest


## HP1e-2: 「吸収の塔の数 %d」, 「塔の水の温度 %d ℃」 and the soda tower.
static func nitric_condition_inputs(parent: Control, prefix: String, limits: Dictionary) -> Dictionary:
	var towers := value_row(parent, "works.nitric.towers", prefix + "Towers", "%d", float(limits.get("min_towers", 1)), float(limits.get("max_towers", 8)), 1.0)
	towers.rounded = true
	towers.value = float(limits.get("default_towers", 4))
	var water := value_row(parent, "works.nitric.water", prefix + "Water", "%d", float(limits.get("min_water_c", 1)), float(limits.get("max_water_c", 40)), 1.0)
	water.rounded = true
	water.value = float(limits.get("default_water_c", 15))
	var soda := CheckBox.new()
	soda.name = prefix + "Soda"
	soda.text = str(TranslationServer.translate("works.nitric.soda_check"))
	soda.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	soda.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	parent.add_child(soda)
	return {"towers": towers, "water": water, "soda": soda}


static func nitric_condition_args(inputs: Dictionary, method: String) -> Array:
	return [method, roundi((inputs.towers as SpinBox).value), roundi((inputs.water as SpinBox).value), (inputs.soda as CheckBox).button_pressed]


static func nitric_args(inputs: Dictionary) -> Array:
	return [(inputs.kg as SpinBox).value] + nitric_condition_args(inputs, str(View.value(inputs.method)))


## PET1d: 「原油の出どころ」, 「1 日に処理する原油 %s t」, 「蒸留のしかた」
## (PET1e), the still's rows, 「灯油に混ぜるナフサの割合 %d %%」, the checks and
## 「酸の泥」. `on_change` is called after any input changes.
static func refinery_inputs(parent: Control, prefix: String, with_rate: bool, on_change: Callable = Callable()) -> Dictionary:
	var source := View.option(parent, str(TranslationServer.translate("works.refinery.source")))
	source.name = prefix + "Source"
	var inputs := {"source": source}
	if with_rate:
		var rate := value_row(parent, "works.refinery.rate", prefix + "Rate", "%s", 1.0, 200.0, 0.1)
		rate.value = 10.0
		inputs["rate"] = rate
	var method := labelled_option(parent, "works.refinery.method", prefix + "Method", REFINERY_METHODS, REFINERY_METHOD_KEYS)
	inputs["method"] = method
	# A built refinery's settings change from the next day.
	if not with_rate:
		var next_day := View.label(str(TranslationServer.translate("works.refinery.method_next_day")), "MutedLabel", true)
		next_day.name = prefix + "MethodNextDay"
		parent.add_child(next_day)
	var rows := VBoxContainer.new()
	rows.name = prefix + "Cuts"
	rows.add_theme_constant_override("separation", 4)
	parent.add_child(rows)
	var buttons := View.row(parent)
	buttons.add_theme_constant_override("separation", 6)
	var add := View.button(buttons, str(TranslationServer.translate("petroleum_lab.button.add_cut")), func(): pass)
	add.name = prefix + "AddCut"
	var remove := View.button(buttons, str(TranslationServer.translate("petroleum_lab.button.remove_cut")), func(): pass)
	remove.name = prefix + "RemoveCut"
	inputs.merge({"cut_rows": rows, "add_cut": add, "remove_cut": remove, "cuts": REFINERY_DEFAULT_CUTS.duplicate()})
	var blend := value_row(parent, "works.refinery.blend", prefix + "Blend", "%d", 0.0, 100.0, 1.0)
	blend.rounded = true
	inputs["blend"] = blend
	var cracked_notes: Array = []
	for entry: Array in [["works.petroleum.note_cracked_standard", "NoteCrackedStandard"], ["works.petroleum.note_cracked_price", "NoteCrackedPrice"]]:
		var note := View.label(str(TranslationServer.translate(str(entry[0]))), "MutedLabel", true)
		note.name = prefix + str(entry[1])
		note.visible = false
		parent.add_child(note)
		cracked_notes.append(note)
	inputs["cracked_notes"] = cracked_notes
	for entry: Array in [["burn_naphtha", "works.refinery.burn_naphtha", "BurnNaphtha"], ["press_wax", "works.refinery.press_wax", "PressWax"]]:
		var check := CheckBox.new()
		check.name = prefix + str(entry[2])
		check.text = str(TranslationServer.translate(str(entry[1])))
		check.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		check.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		parent.add_child(check)
		inputs[str(entry[0])] = check
	(inputs.press_wax as CheckBox).set_pressed_no_signal(true)
	var sludge := labelled_option(parent, "works.refinery.sludge", prefix + "Sludge", SLUDGE_CHOICES, SLUDGE_KEYS)
	inputs["sludge"] = sludge
	var changed := func():
		if on_change.is_valid(): on_change.call()
	add.pressed.connect(func():
		var cuts: Array = inputs.cuts
		var next := REFINERY_CUTS.find(str(cuts.back())) + 1
		if next >= REFINERY_CUTS.size(): return
		set_cut_rows(inputs, cuts + [REFINERY_CUTS[next]], on_change)
		changed.call())
	remove.pressed.connect(func():
		var cuts: Array = (inputs.cuts as Array).duplicate()
		if cuts.size() <= 1 or str(cuts.back()) == "kerosene": return
		cuts.pop_back()
		set_cut_rows(inputs, cuts, on_change)
		changed.call())
	source.item_selected.connect(func(_index: int): changed.call())
	method.item_selected.connect(func(_index: int):
		apply_refinery_method(inputs, on_change)
		changed.call())
	sludge.item_selected.connect(func(_index: int): changed.call())
	blend.value_changed.connect(func(_value: float): changed.call())
	if with_rate: (inputs.rate as SpinBox).value_changed.connect(func(_value: float): changed.call())
	for check: CheckBox in [inputs.burn_naphtha, inputs.press_wax]:
		check.toggled.connect(func(_on: bool): changed.call())
	set_cut_rows(inputs, inputs.cuts, on_change)
	return inputs


## 「蒸留のしかた」: cracking holds the record's rows and presses no wax (the
## straight rows are kept for coming back to).
static func apply_refinery_method(inputs: Dictionary, on_change: Callable = Callable()) -> void:
	var cracking := str(View.value(inputs.method)) == "cracking"
	var cuts: Array = inputs.cuts
	if cracking:
		if not bool(inputs.get("cracking", false)): inputs["straight_cuts"] = cuts.duplicate()
		cuts = REFINERY_CRACKING_CUTS
	elif bool(inputs.get("cracking", false)):
		cuts = inputs.get("straight_cuts", cuts)
	inputs["cracking"] = cracking
	(inputs.press_wax as CheckBox).disabled = cracking
	for note: Label in inputs.cracked_notes: note.visible = cracking
	set_cut_rows(inputs, cuts, on_change)


## The rows 「区切り %d：%s」: each offers only what keeps the rows in order,
## and the kerosene's row cannot change.
static func set_cut_rows(inputs: Dictionary, cuts: Array, on_change: Callable) -> void:
	inputs.cuts = cuts.duplicate()
	var cracking := bool(inputs.get("cracking", false))
	var rows: VBoxContainer = inputs.cut_rows
	View.clear(rows)
	for index in cuts.size():
		var code := str(cuts[index])
		var control := OptionButton.new()
		control.name = "%sCut_%d" % [str(rows.name).trim_suffix("Cuts"), index + 1]
		control.fit_to_longest_item = false
		control.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		control.custom_minimum_size = Vector2(100, 28)
		var low := REFINERY_CUTS.find(str(cuts[index - 1])) if index > 0 else -1
		var high := REFINERY_CUTS.find(str(cuts[index + 1])) if index + 1 < cuts.size() else REFINERY_CUTS.size()
		for at in REFINERY_CUTS.size():
			var item: String = REFINERY_CUTS[at]
			View.add_option(control, str(TranslationServer.translate("petroleum_lab.input.cut")) % [index + 1, str(TranslationServer.translate(REFINERY_CUT_KEYS[item]))], item)
			control.set_item_disabled(at, at <= low or at >= high or (item == "kerosene" and code != "kerosene"))
		View.choose(control, code)
		control.disabled = cracking or code == "kerosene"
		control.item_selected.connect(func(_chosen: int):
			var next: Array = (inputs.cuts as Array).duplicate()
			next[index] = str(View.value(control))
			set_cut_rows.call_deferred(inputs, next, on_change)
			if on_change.is_valid(): on_change.call_deferred())
		rows.add_child(control)
	(inputs.add_cut as Button).disabled = cracking or str(cuts.back()) == REFINERY_CUTS.back()
	(inputs.remove_cut as Button).disabled = cracking or cuts.size() <= 1 or str(cuts.back()) == "kerosene"


## 「油井のタンク（%s）」 for each well or tank (named by the well's place),
## 「倉庫の乾留の粗油」 and the crude brought from other regions (PET1d-2, by its
## item); `chosen` is `tank:<id>`, `retort_oil`, a crude item or "" (the first
## tank holding oil, else the brought crude).
static func fill_sources(choice: OptionButton, sources: Dictionary, chosen: String) -> void:
	take_crude_names(sources)
	choice.clear()
	var first := ""
	var held := ""
	for tank: Dictionary in sources.get("tanks", []):
		var key := "tank:%d" % int(tank.tank)
		if first.is_empty(): first = key
		if held.is_empty() and float(tank.get("kg", 0.0)) > 0.0: held = key
		View.add_option(choice, str(TranslationServer.translate("works.refinery.source_tank")) % place_text(float(tank.x_m), float(tank.z_m)), key)
	View.add_option(choice, str(TranslationServer.translate("works.refinery.source_retort_oil")), "retort_oil")
	var brought := ""
	for stored: Dictionary in sources.get("stored_crude", []):
		if brought.is_empty(): brought = str(stored.item)
		View.add_option(choice, item_name(str(stored.item)), str(stored.item))
	var wanted := chosen
	if wanted.is_empty():
		for candidate: String in [held, brought, first, "retort_oil"]:
			if not candidate.is_empty():
				wanted = candidate
				break
	var found := false
	for index in range(choice.item_count):
		found = found or str(choice.get_item_metadata(index)) == wanted
	# A tank gone with its well, or a brought crude used up, keeps its place
	# in a built refinery's list.
	if not found: View.add_option(choice, item_name(wanted) if crude_origin(wanted) > 0 else str(TranslationServer.translate("works.refinery.source_tank")) % "—", wanted)
	View.choose(choice, wanted)


## The refinery form's arguments after the place (and the rate in the build
## form): source, tank, cuts, blend, the checks, the sludge and cracking.
static func refinery_args(inputs: Dictionary) -> Array:
	var source := str(View.value(inputs.source))
	var tank := int(source.trim_prefix("tank:")) if source.begins_with("tank:") else -1
	return ["tank" if tank >= 0 else source, tank, ",".join(PackedStringArray(inputs.cuts)), roundi((inputs.blend as SpinBox).value), (inputs.burn_naphtha as CheckBox).button_pressed, (inputs.press_wax as CheckBox).button_pressed, str(View.value(inputs.sludge)) == "recover", str(View.value(inputs.method)) == "cracking"]


## PET1d: 「岩」 and 「1 日に乾留する岩 %s t」.
static func retort_inputs(parent: Control, prefix: String, with_rate: bool) -> Dictionary:
	var rock := labelled_option(parent, "works.retort.rock", prefix + "Rock", ROCKS, ROCK_KEYS)
	var inputs := {"rock": rock}
	if with_rate:
		var rate := value_row(parent, "works.retort.rate", prefix + "Rate", "%s", 10.0, 500.0, 1.0)
		rate.value = 50.0
		inputs["rate"] = rate
	return inputs


## The petroleum forms' ranges (`petroleum_limits`) and crude sources, keeping
## the chosen values.
func _fit_petroleum_forms() -> void:
	var limits: Dictionary = site.get("petroleum_limits", {})
	for entry: Array in [[refinery, "refinery"], [retort, "shale_retort"]]:
		var size: Dictionary = limits.get(str(entry[1]), {})
		if size.is_empty(): continue
		var rate: SpinBox = (entry[0] as Dictionary).rate
		var wanted := rate.value
		rate.min_value = float(size.min_t)
		rate.max_value = float(size.max_t)
		rate.set_value_no_signal(clampf(wanted, rate.min_value, rate.max_value))
	var chosen := str(View.value(refinery.source)) if (refinery.source as OptionButton).item_count > 0 else ""
	fill_sources(refinery.source, site.get("crude_sources", {}), chosen)


## The tar distillery's and the alizarin works' sizes (`dyestuff_limits`),
## keeping the chosen values.
func _fit_dyestuff_ranges(limits: Variant) -> void:
	if not limits is Dictionary: return
	for kind: String in DYESTUFF_KINDS:
		_fit_dyestuff_spin(_rate_rows[kind], kind, limits)


static func _fit_dyestuff_spin(spin: SpinBox, kind: String, limits: Dictionary) -> void:
	var size: Dictionary = limits.get(kind, {})
	if size.is_empty(): return
	var unit := "t_per_day" if kind == "tar_distillery" else "kg_per_day"
	var wanted := spin.value
	spin.min_value = float(size.get("min_" + unit, RATE_MIN))
	spin.max_value = float(size.get("max_" + unit, RATE_MAX))
	spin.set_value_no_signal(clampf(wanted, spin.min_value, spin.max_value))


## POLY1c-3: the resin works' sizes (`resin_limits`, each in its own unit),
## keeping the chosen values.
func _fit_resin_ranges() -> void:
	var limits: Dictionary = site.get("resin_limits", {}).get("works", {})
	for kind: String in RESIN_KINDS:
		var size: Dictionary = limits.get(kind, {})
		if size.is_empty(): continue
		var spin: SpinBox = _rate_rows[kind]
		var wanted := spin.value
		spin.min_value = float(size.min)
		spin.max_value = float(size.max)
		spin.step = 0.1 if kind == "wood_distillery" else 1.0
		spin.set_value_no_signal(clampf(wanted, spin.min_value, spin.max_value))


## POLY1d-3: the four cellulose works' sizes (`cellulose_limits`, kg a day),
## keeping the chosen values.
func _fit_cellulose_ranges() -> void:
	var limits: Dictionary = site.get("cellulose_limits", {}).get("works", {})
	for kind: String in CELLULOSE_KINDS:
		var size: Dictionary = limits.get(kind, {})
		if size.is_empty(): continue
		var spin: SpinBox = _rate_rows[kind]
		var wanted := spin.value
		spin.min_value = float(size.min)
		spin.max_value = float(size.max)
		spin.step = 1.0
		spin.set_value_no_signal(clampf(wanted, spin.min_value, spin.max_value))


## POLY1d-3: one cellulose works' settings: the pulp mill's 「蒸解の方法」 and
## 「パルプ」, the carbon disulfide works' 「つくり方」 (and, in the build form,
## the safeguards built with it), the viscose works' 「製品」, the cuprammonium
## works' 「回収の槽を足す」 and 「洗いの温度」.
static func cellulose_inputs(parent: Control, prefix: String, kind: String, in_form: bool) -> Dictionary:
	var inputs := {}
	match kind:
		"pulp_mill":
			inputs["method"] = labelled_option(parent, "works.cellulose.method", prefix + "Method", PULP_METHODS, PULP_METHOD_KEYS)
			inputs["pulp"] = labelled_option(parent, "works.cellulose.pulp", prefix + "Pulp", PULP_GRADES, PULP_GRADE_KEYS)
		"carbon_disulfide_works":
			inputs["route"] = labelled_option(parent, "works.cellulose.route", prefix + "Route", CS2_ROUTES, CS2_ROUTE_KEYS)
			if in_form:
				for entry: Array in CS2_SAFEGUARDS:
					var box := CheckBox.new()
					box.name = prefix + str(entry[6]).trim_prefix("WorksCs2")
					box.text = str(TranslationServer.translate(str(entry[1])))
					parent.add_child(box)
					inputs[str(entry[0])] = box
		"viscose_works":
			inputs["product"] = labelled_option(parent, "works.cellulose.product", prefix + "Product", VISCOSE_PRODUCTS, VISCOSE_PRODUCT_KEYS)
		"cuprammonium_works":
			if in_form:
				var vats := CheckBox.new()
				vats.name = prefix + "Vats"
				vats.text = str(TranslationServer.translate("works.cellulose.vats"))
				parent.add_child(vats)
				inputs["vats"] = vats
			var wash := value_row(parent, "works.cellulose.wash_temp", prefix + "Wash", "%d", 15.0, 90.0, 1.0)
			wash.value = 45.0
			inputs["wash"] = wash
	if in_form and kind in ["carbon_disulfide_works", "viscose_works"]:
		# The warning stands where the works is chosen, not only after it is built.
		var warning := View.label(str(TranslationServer.translate("works.cellulose.note_cs2")), "MutedLabel", true)
		warning.name = prefix + "Warning"
		parent.add_child(warning)
	if not in_form:
		var note := View.label(str(TranslationServer.translate("works.refinery.method_next_day")), "MutedLabel", true)
		note.name = prefix + "NextDay"
		parent.add_child(note)
	return inputs


## The setting a form asks, as the economy session reads it (JSON).
static func cellulose_setting(kind: String, inputs: Dictionary) -> String:
	var setting := {}
	match kind:
		"pulp_mill":
			setting = {"method": str(View.value(inputs.method)), "dissolving": str(View.value(inputs.pulp)) == "dissolving"}
		"carbon_disulfide_works":
			setting = {"method": str(View.value(inputs.route))}
			for entry: Array in CS2_SAFEGUARDS:
				if inputs.has(str(entry[0])): setting[str(entry[0])] = (inputs[str(entry[0])] as CheckBox).button_pressed
		"viscose_works":
			setting = {"method": str(View.value(inputs.product))}
		"cuprammonium_works":
			setting = {"wash_temp_c": roundi((inputs.wash as SpinBox).value)}
			if inputs.has("vats"):
				setting["extra_recovery_vats"] = (inputs.vats as CheckBox).button_pressed
	return JSON.stringify(setting)


## A built cellulose works: its size (fixed), its setting (changeable from the
## next day) and, for the carbon disulfide works and the cuprammonium works,
## the safeguards it lacks (ACID2e's button and confirmation).
static func add_cellulose_settings(details: VBoxContainer, works: Dictionary, region: int) -> void:
	var id := int(works.works_id)
	var kind := str(works.kind)
	var size_line := View.label(str(TranslationServer.translate(RATE_KEYS[kind])) % Bar.mass_number(float(works.get("kg_per_day", 0.0))), "MonoLabel", true)
	size_line.name = "WorksCelluloseSize_%d" % id
	details.add_child(size_line)
	if kind == "carbon_disulfide_works":
		var cs2: Dictionary = works.get("cs2_works", {})
		var route_line := View.label(str(TranslationServer.translate("works.safety.line")) % [str(TranslationServer.translate("works.cellulose.route")), str(TranslationServer.translate(CS2_ROUTE_KEYS.get(str(cs2.get("route", "retort")), "works.cellulose.route.retort")))], "MonoLabel", true)
		route_line.name = "WorksCs2Route_%d" % id
		details.add_child(route_line)
		for entry: Array in CS2_SAFEGUARDS:
			var has_it := bool(cs2.get(str(entry[0]), false))
			var status_line := View.label(str(TranslationServer.translate("works.safety.line")) % [str(TranslationServer.translate(str(entry[1]))), str(TranslationServer.translate("works.safety.yes" if has_it else "works.safety.no"))], "MonoLabel", true)
			status_line.name = "%sStatus_%d" % [str(entry[6]), id]
			details.add_child(status_line)
			if not has_it:
				var silver := int(cs2.get(str(entry[2]), 0))
				var btn := View.button(details, str(TranslationServer.translate(str(entry[3]))) % Bar.grouped(str(silver)), func(): confirm_safeguard(details, id, "carbon_disulfide_works", str(entry[4]), str(entry[5]), "add_cellulose_safeguard_in", silver, region, [str(entry[0])]))
				btn.name = "%sBtn_%d" % [str(entry[6]), id]
		return
	var inputs := cellulose_inputs(details, "WorksCellulose_%d" % id, kind, false)
	match kind:
		"pulp_mill":
			var pulp: Dictionary = works.get("pulp_mill", {})
			View.choose(inputs.method, str(pulp.get("method", "sulfite")))
			View.choose(inputs.pulp, "dissolving" if bool(pulp.get("dissolving", true)) else "unbleached")
		"viscose_works":
			View.choose(inputs.product, str((works.get("viscose", {}) as Dictionary).get("product", "rayon")))
		"cuprammonium_works":
			var cupra: Dictionary = works.get("cuprammonium", {})
			(inputs.wash as SpinBox).set_value_no_signal(float(cupra.get("wash_temp_c", 45)))
			var vats_line := View.label(str(TranslationServer.translate("works.safety.line")) % [str(TranslationServer.translate("works.cellulose.vats")), str(TranslationServer.translate("works.safety.yes" if bool(cupra.get("extra_recovery_vats", false)) else "works.safety.no"))], "MonoLabel", true)
			vats_line.name = "WorksCuprammoniumVatsStatus_%d" % id
			details.add_child(vats_line)
			if not bool(cupra.get("extra_recovery_vats", false)):
				var silver := int(cupra.get("recovery_vats_silver", 0))
				var btn := View.button(details, str(TranslationServer.translate("works.cellulose.vats_button")) % Bar.grouped(str(silver)), func(): confirm_safeguard(details, id, "cuprammonium_works", "works.cellulose.vats_action", "works.cellulose.vats_result", "add_cellulose_safeguard_in", silver, region, ["recovery_vats"]))
				btn.name = "WorksCuprammoniumVatsBtn_%d" % id
	var apply := View.button(details, str(TranslationServer.translate("mine.rate.apply")), func():
		_command("set_cellulose_works_in", [id, cellulose_setting(kind, inputs)], region, func(_done: Dictionary): return str(TranslationServer.translate("works.result.rate_changed"))))
	apply.name = "WorksCelluloseApply_%d" % id


## The phenolic resin works' method (「一段（レゾール）」「二段（ノボラックとヘキサ）」)
## and the choice 「木粉を混ぜる」; a built works' change from the next day.
static func resin_inputs(parent: Control, prefix: String, with_rate: bool) -> Dictionary:
	var inputs := {}
	var method := View.option(parent, str(TranslationServer.translate("works.resin.method")))
	method.name = prefix + "Method"
	for code: String in PHENOLIC_METHODS:
		View.add_option(method, str(TranslationServer.translate(PHENOLIC_METHOD_KEYS[code])), code)
	inputs["method"] = method
	var filled := CheckBox.new()
	filled.name = prefix + "Filled"
	filled.text = str(TranslationServer.translate("works.resin.filled"))
	parent.add_child(filled)
	inputs["filled"] = filled
	if not with_rate:
		var note := View.label(str(TranslationServer.translate("works.refinery.method_next_day")), "MutedLabel", true)
		note.name = prefix + "NextDay"
		parent.add_child(note)
	return inputs


## The method and filling the form asks (the other works have none).
static func resin_args(kind: String, inputs: Dictionary) -> Array:
	if kind != "phenolic_resin_works": return ["", false]
	return [str(View.value(inputs.method)), (inputs.filled as CheckBox).button_pressed]


## POLY1c-3: a built works' size (fixed) and, for the phenolic resin works, its
## method and filling (from the next day).
static func add_resin_settings(details: VBoxContainer, works: Dictionary, region: int) -> void:
	var id := int(works.works_id)
	var kind := str(works.kind)
	var kg := float(works.get("t_per_day", 0.0)) * 1000.0
	var amount := tonnes(kg / 1000.0) if kind == "wood_distillery" else Bar.mass_number(kg)
	var size_line := View.label(str(TranslationServer.translate(RATE_KEYS[kind])) % amount, "MonoLabel", true)
	size_line.name = "WorksResinSize_%d" % id
	details.add_child(size_line)
	if kind != "phenolic_resin_works": return
	var state: Dictionary = works.get("resin_works", {})
	var inputs := resin_inputs(details, "WorksResin_%d" % id, false)
	View.choose(inputs.method, str(state.get("method", "resol")))
	(inputs.filled as CheckBox).set_pressed_no_signal(bool(state.get("filled", false)))
	var apply := View.button(details, str(TranslationServer.translate("mine.rate.apply")), func():
		_command("set_resin_works_in", [id, str(View.value(inputs.method)), (inputs.filled as CheckBox).button_pressed], region, func(_done: Dictionary): return str(TranslationServer.translate("works.result.rate_changed"))))
	apply.name = "WorksResinApply_%d" % id


## POLY1e: the rubber form's sizes and measured cures (`rubber_limits`),
## keeping the chosen values.
func _fit_rubber_form() -> void:
	var limits: Dictionary = site.get("rubber_limits", {})
	if limits.is_empty(): return
	var rate: SpinBox = rubber.rate
	var wanted := rate.value
	rate.min_value = float(limits.min_kg_per_day)
	rate.max_value = float(limits.max_kg_per_day)
	rate.set_value_no_signal(clampf(wanted, rate.min_value, rate.max_value))
	var chosen: Dictionary = chosen_cure(rubber)
	fill_cures(rubber, limits, chosen)


## POLY1e: 「1 日に使う生ゴム %s kg（洗う前）」 (the build form), 「加硫の条件」
## with its note, and the warning of an off-standard cure. A built works'
## settings change from the next day.
static func rubber_inputs(parent: Control, prefix: String, with_rate: bool) -> Dictionary:
	var inputs := {"cures": {}}
	if with_rate:
		var rate := value_row(parent, "works.rubber.rate", prefix + "Rate", "%s", 10.0, 1000.0, 1.0)
		rate.value = 50.0
		inputs["rate"] = rate
	var cure := View.option(parent, str(TranslationServer.translate("works.rubber.cure")))
	cure.name = prefix + "Cure"
	inputs["cure"] = cure
	var lines: Array = [["CureNote", "works.rubber.note_cures", "MutedLabel"]]
	if not with_rate: lines.append(["NextDay", "works.refinery.method_next_day", "MutedLabel"])
	lines.append(["OffStandard", "works.rubber.off_standard_cure", "WarningLabel"])
	for entry: Array in lines:
		var line := View.label(str(TranslationServer.translate(str(entry[1]))), str(entry[2]), true)
		line.name = prefix + str(entry[0])
		parent.add_child(line)
		if str(entry[0]) == "OffStandard":
			line.visible = false
			inputs["warning"] = line
	return inputs


static func cure_key(cure: Dictionary) -> String:
	return "%d,%d,%d" % [int(cure.sulphur_parts), int(cure.temperature_c), int(cure.minutes)]


## The measured cures as 「硫黄 %s 部・%d ℃・%d 分」; `chosen` or the default
## cure selected.
static func fill_cures(inputs: Dictionary, limits: Dictionary, chosen: Dictionary) -> void:
	var choice: OptionButton = inputs.cure
	var by_key := {}
	choice.clear()
	for cure: Dictionary in limits.get("cures", []):
		var key := cure_key(cure)
		by_key[key] = cure
		View.add_option(choice, str(TranslationServer.translate("works.rubber.cure_item")) % [str(int(cure.sulphur_parts)), int(cure.temperature_c), int(cure.minutes)], key)
	inputs["cures"] = by_key
	var wanted: Variant = chosen if chosen.has("minutes") else limits.get("default_cure")
	if wanted is Dictionary and by_key.has(cure_key(wanted)): View.choose(choice, cure_key(wanted))
	show_cure_warning(inputs)


## The chosen cure ({} before the list is filled).
static func chosen_cure(inputs: Dictionary) -> Dictionary:
	var choice: OptionButton = inputs.cure
	if choice.item_count == 0 or choice.selected < 0: return {}
	return (inputs.cures as Dictionary).get(str(View.value(choice)), {})


static func show_cure_warning(inputs: Dictionary) -> void:
	(inputs.warning as Label).visible = str(chosen_cure(inputs).get("grade", "")) == "off_standard"


## The rubber form's cure: sulphur parts, temperature and minutes.
static func cure_args(inputs: Dictionary) -> Array:
	var cure := chosen_cure(inputs)
	return [int(cure.get("sulphur_parts", 0)), int(cure.get("temperature_c", 0)), int(cure.get("minutes", 0))]


## The ranges of the nitric form (`nitric_limits`), keeping the chosen values.
func _fit_nitric_ranges() -> void:
	var limits: Dictionary = site.get("nitric_limits", {})
	if limits.is_empty(): return
	for entry: Array in [[nitric.kg, "min_kg", "max_kg"], [nitric.towers, "min_towers", "max_towers"], [nitric.water, "min_water_c", "max_water_c"]]:
		var spin: SpinBox = entry[0]
		var wanted := spin.value
		spin.min_value = float(limits.get(entry[1], spin.min_value))
		spin.max_value = float(limits.get(entry[2], spin.max_value))
		spin.set_value_no_signal(clampf(wanted, spin.min_value, spin.max_value))


## The ranges of the ammonia form (`ammonia_limits`), keeping the chosen values.
func _fit_ammonia_ranges() -> void:
	var limits: Dictionary = site.get("ammonia_limits", {})
	if limits.is_empty(): return
	for entry: Array in [[ammonia.kg, "min_kg", "max_kg"], [ammonia.pressure, "min_atm", "max_atm"], [ammonia.temperature, "min_c", "max_c"]]:
		var spin: SpinBox = entry[0]
		spin.min_value = float(limits[entry[1]])
		spin.max_value = float(limits[entry[2]])


## ELEC2d: 「種類」, 「定格 %s kW」, 「燃料」 and 「直流は同じ地点の工場にだけ
## 送れます。」.
static func power_inputs(parent: Control, prefix: String) -> Dictionary:
	var engine := View.option(parent, str(TranslationServer.translate("works.power.engine")))
	engine.name = prefix + "Engine"
	for item in ENGINES: View.add_option(engine, engine_name(item), item)
	var rating := value_row(parent, "works.power.rating", prefix + "Rating", "%s", 10.0, 200.0, 1.0)
	rating.rounded = true
	rating.value = 15.0
	var fuel_box := VBoxContainer.new()
	fuel_box.name = prefix + "FuelBox"
	parent.add_child(fuel_box)
	var fuel := fuel_option(fuel_box, prefix + "Fuel", "coal")
	var note := View.label(str(TranslationServer.translate("works.power.note")), "MutedLabel", true)
	note.name = prefix + "Note"
	parent.add_child(note)
	return {"engine": engine, "rating": rating, "fuel": fuel, "fuel_box": fuel_box}


static func fuel_option(parent: Control, node_name: String, chosen: String) -> OptionButton:
	var fuel := View.option(parent, str(TranslationServer.translate("works.furnace.fuel")))
	fuel.name = node_name
	for item in KILN_FUELS: View.add_option(fuel, kiln_fuel_name(item), item)
	View.choose(fuel, chosen)
	return fuel


static func labelled_option(parent: Control, key: String, node_name: String, items: Array, names: Dictionary) -> OptionButton:
	var choice := View.option(parent, str(TranslationServer.translate(key)))
	choice.name = node_name
	for item: String in items: View.add_option(choice, str(TranslationServer.translate(names[item])), item)
	return choice


## ELEC2d: 「槽の数 %d」, 「陽極」, 「抜き出す苛性の濃さ %s mol/L」, 「仕上げ」.
static func cell_inputs(parent: Control, prefix: String) -> Dictionary:
	var count := value_row(parent, "works.elec.cells", prefix + "Count", "%d", 1.0, 1000.0, 1.0)
	count.rounded = true
	count.value = 27
	var anode := labelled_option(parent, "works.elec.anode", prefix + "Anode", ANODES, ANODE_KEYS)
	var draw := value_row(parent, "works.elec.draw", prefix + "Draw", "%s", 1.0, 2.0, 0.05)
	draw.value = 1.5
	var finish := labelled_option(parent, "works.elec.finish", prefix + "Finish", FINISHES, FINISH_KEYS)
	return {"count": count, "anode": anode, "draw": draw, "finish": finish}


static func cell_args(inputs: Dictionary) -> Array:
	return [roundi((inputs.count as SpinBox).value), str(View.value(inputs.anode)), (inputs.draw as SpinBox).value, str(View.value(inputs.finish))]


static func engine_name(engine: String) -> String:
	return str(TranslationServer.translate(ENGINE_KEYS[engine])) if ENGINE_KEYS.has(engine) else engine


func _power_args() -> Array:
	return [str(View.value(power.engine)), roundi((power.rating as SpinBox).value), str(View.value(power.fuel))]


## The rating's range of the chosen engine; `reset` also takes its default.
func _fit_power_range(reset: bool) -> void:
	var engines: Dictionary = (site.get("elec_limits", {}) as Dictionary).get("engines", {})
	var limits: Dictionary = engines.get(str(View.value(power.engine)), {})
	if limits.is_empty(): return
	var rating := power.rating as SpinBox
	var wanted := float(limits.default_kw) if reset else rating.value
	rating.min_value = float(limits.min_kw)
	rating.max_value = float(limits.max_kw)
	rating.set_value_no_signal(clampf(wanted, rating.min_value, rating.max_value))


static func kiln_fuel_name(fuel: String) -> String:
	return str(TranslationServer.translate(KILN_FUEL_KEYS[fuel])) if KILN_FUEL_KEYS.has(fuel) else fuel


static func glass_color_name(color: String) -> String:
	return str(TranslationServer.translate(GLASS_COLOR_KEYS[color])) if GLASS_COLOR_KEYS.has(color) else "—"


## Show the blast input for a furnace with or without a stove.
static func show_blast(inputs: Dictionary, stove: bool, ambient_c: float, limits: Dictionary, blast_c: Variant) -> void:
	var blast: SpinBox = inputs.blast
	blast.editable = stove
	(inputs.cold as Label).visible = not stove
	if stove:
		blast.min_value = float(limits.get("min_blast_c", 100))
		blast.max_value = float(limits.get("max_blast_c", 800))
		blast.set_value_no_signal(float(blast_c) if blast_c != null else float(limits.get("default_blast_c", 200)))
	else:
		blast.min_value = -50.0
		blast.set_value_no_signal(roundf(ambient_c))


## Tonnes in a works row: whole tonnes from 100 t, then 3 significant figures
## down to 0.001 t (a day's tar of a small battery is tens of kilograms).
static func tonnes(t: float) -> String:
	# Rounded first, so 0.9999 t reads 1.00 (not 1.000).
	t = snappedf(t, 0.001)
	if t >= 100.0: return Bar.grouped("%d" % roundi(t))
	if t >= 10.0: return "%.1f" % t
	if t >= 1.0: return "%.2f" % t
	return "%.3f" % t


## FOR1 「伐採所が、%s 先の森へ移りました（%d 日で伐り始めます）。」
static func camp_moved_text(distance_m: float, days: int) -> String:
	var far := str(TranslationServer.translate("works.camp.distance_m")) % roundi(distance_m)
	if distance_m >= 1000.0:
		far = str(TranslationServer.translate("works.camp.distance_km")) % ("%.1f" % (distance_m / 1000.0))
	return str(TranslationServer.translate("works.camp.moved")) % [far, days]


static func kind_name(kind: String) -> String:
	return str(TranslationServer.translate(NAME_KEYS[kind])) if NAME_KEYS.has(kind) else kind


static func item_name(item: String) -> String:
	if crude_names.has(item): return str(crude_names[item])
	var origin := crude_origin(item)
	if origin > 0: return str(TranslationServer.translate("works.item.crude_from")) % RegionWorkspace.region_name(origin)
	return str(TranslationServer.translate(ITEM_KEYS[item])) if ITEM_KEYS.has(item) else item


## PET1d-2.1: the region a brought crude's item (`crude_<region>_<family>`)
## came from, or 0 for another item.
static func crude_origin(item: String) -> int:
	var parts := item.split("_")
	return int(parts[1]) if parts.size() >= 3 and parts[0] == "crude" and parts[1].is_valid_int() else 0


## PET1d-2.1: the planet's crude names (「原油（%s・%d）」 when a region has two
## kinds), from the screens' data.
static func take_crude_names(sources: Dictionary) -> void:
	if sources.has("crude_names"): crude_names = sources.crude_names


## The warehouse name of a coal seam lot, or "" for another lot.
static func seam_name(seam: String) -> String:
	return str(TranslationServer.translate(SEAM_KEYS[seam])) if SEAM_KEYS.has(seam) else ""


## The catalog sentence of a refusal `{"error": {"kind": "works", "code": …}}`
## (`temperatures`: the region's kiln temperatures, for the range of the
## temperature refusal).
static func error_text(refused: Dictionary, temperatures: Array = []) -> String:
	var own := NucAl.error_text(refused)
	if not own.is_empty(): return own
	var error: Dictionary = refused.get("error", {})
	match str(error.get("code", "")) if str(error.get("kind", "")) == "works" else "":
		"no_forest": return str(TranslationServer.translate("works.error.no_forest"))
		# ECON5: the raw goods the merchant buys.
		"no_raw_goods": return str(TranslationServer.translate("works.error.no_raw_goods"))
		"raw_sold_out": return str(TranslationServer.translate("works.error.raw_sold_out"))
		"raw_no_value": return str(TranslationServer.translate("works.error.raw_no_value"))
		"raw_freight": return str(TranslationServer.translate("works.error.raw_freight"))
		"not_land": return str(TranslationServer.translate("works.error.not_land"))
		"not_river": return str(TranslationServer.translate("works.power.error.not_river"))
		# ELEC2d.1: a flat reach and the forms' ranges.
		"no_head": return str(TranslationServer.translate("works.power.error.no_head"))
		"invalid_power": return str(TranslationServer.translate("works.error.power_range")) % [str(int(error.get("min", 0))), Bar.grouped(str(int(error.get("max", 0))))]
		"invalid_cells": return str(TranslationServer.translate("works.error.cells_range")) % [int(error.get("min", 0)), int(error.get("max", 0))]
		"invalid_draw": return str(TranslationServer.translate("works.error.draw_range"))
		# PET1d: the market buys only lamp oil that meets the standard.
		"invalid_chamber": return str(TranslationServer.translate("works.error.floor_range")) % [str(int(error.get("min", 0))), Bar.grouped(str(int(error.get("max", 0))))]
		"invalid_temperature":
			var low := int(temperatures.min()) if not temperatures.is_empty() else 0
			var high := int(temperatures.max()) if not temperatures.is_empty() else 0
			return str(TranslationServer.translate("works.error.temperature")) % [low, high]
		# ORG1f-2: the dyestuff works' sizes and the paste to send.
		"invalid_tar_distillery": return str(TranslationServer.translate("works.error.tar_distillery_range"))
		"invalid_alizarin_works": return str(TranslationServer.translate("works.error.alizarin_range"))
		"no_alizarin_paste": return str(TranslationServer.translate("works.error.no_alizarin_paste"))
		# POLY1c-3: the resin works' sizes and methods, and the goods to send.
		"invalid_resin_rate": return str(TranslationServer.translate("works.resin.error.rate"))
		"invalid_resin_works": return str(TranslationServer.translate("works.resin.error.method"))
		"no_phenolic_resin": return str(TranslationServer.translate("works.resin.error.no_phenolic_resin"))
		"no_casein_plastic": return str(TranslationServer.translate("works.resin.error.no_casein_plastic"))
		# FERM1-3: the fermentation works, safeguards, markets, and methanol inspection refusal.
		"invalid_ferm_rate": return str(TranslationServer.translate("works.ferm.error.rate"))
		"invalid_ferm_works": return str(TranslationServer.translate("works.ferm.error.method"))
		"invalid_ferm_safeguard": return str(TranslationServer.translate("works.ferm.error.safeguard"))
		"no_ethanol": return str(TranslationServer.translate("works.ferm.error.no_ethanol"))
		# FERM2-4: the pharmaceutical, solvent and sugar wares' sales.
		"no_salicylic_acid", "no_aspirin", "no_acetanilide", "no_ether", "no_chloroform", "no_granulated_sugar", "no_precipitated_phosphate":
			return str(TranslationServer.translate("works.error.no_ware")) % str(TranslationServer.translate(ITEM_KEYS[str(error.get("code", "")).trim_prefix("no_")]))
		# FERM3S: the glue, gelatin, starch and preserved food sales.
		"no_animal_glue", "no_edible_gelatin", "no_starch_stock", "no_preserved_food":
			return str(TranslationServer.translate(FERM3_REFUSAL_KEYS[str(error.get("code", ""))]))
		"off_specification": return str(TranslationServer.translate("works.adv.error.off_specification" if str(error.get("ware", "")) in ADV_WARES else ("works.ferm3.error.off_specification" if str(error.get("ware", "")) in FERM3_WARES else "works.ferm2.error.off_specification")))
		"no_accumulator", "no_photo_paper", "no_silicon_metal_stock", "no_silicon_carbide_stock", "no_chlorosilane":
			return str(TranslationServer.translate(ADV_REFUSAL_KEYS[str(error.get("code", ""))]))
		"no_acetic_acid": return str(TranslationServer.translate("works.ferm.error.no_acetic_acid"))
		"no_pressed_yeast": return str(TranslationServer.translate("works.ferm.error.no_pressed_yeast"))
		"methanol_in_spirit": return str(TranslationServer.translate("works.ferm.error.methanol_in_spirit"))
		# POLY1d-3: the cellulose works' sizes, methods, conditions and safeguards, and the goods to send.
		"invalid_cellulose_rate": return str(TranslationServer.translate("works.cellulose.error.rate"))
		"invalid_cellulose_works": return str(TranslationServer.translate("works.cellulose.error.method"))
		"invalid_cellulose_conditions": return str(TranslationServer.translate("works.cellulose.error.conditions"))
		"invalid_cellulose_safeguard": return str(TranslationServer.translate("works.cellulose.error.safeguard"))
		"no_rayon_fiber": return str(TranslationServer.translate("works.cellulose.error.no_rayon_fiber"))
		"no_cellophane": return str(TranslationServer.translate("works.cellulose.error.no_cellophane"))
		"invalid_blast":
			var limits: Dictionary = refused.get("limits", {})
			return str(TranslationServer.translate("works.error.temperature")) % [int(limits.get("min_blast_c", 0)), int(limits.get("max_blast_c", 0))]
		"magazine_too_close_to_city": return str(TranslationServer.translate("works.powder_magazine.error.city"))
		"magazine_too_close_to_facility":
			var ex: Dictionary = refused.get("explosive_limits", {})
			return str(TranslationServer.translate("works.powder_magazine.error.facility")) % [int(ex.get("min_facility_distance_m", 250)), int(ex.get("min_facility_distance_mounded_m", 125))]
		"magazine_too_close_to_magazine":
			var ex: Dictionary = refused.get("explosive_limits", {})
			return str(TranslationServer.translate("works.powder_magazine.error.magazine")) % [int(ex.get("min_magazine_distance_m", 100)), int(ex.get("min_magazine_distance_mounded_m", 50))]
		"magazine_needs_masonry_or_lightning": return str(TranslationServer.translate("works.powder_magazine.error.safeguard"))
		"invalid_magazine": return str(TranslationServer.translate("works.powder_magazine.error.size"))
		"invalid_flux": return str(TranslationServer.translate("works.lead.error.flux"))
		"invalid_silver_refinery": return str(TranslationServer.translate("works.silver.error.settings"))
		"no_silver_bullion": return str(TranslationServer.translate("works.silver.error.no_silver_bullion"))
		"no_litharge": return str(TranslationServer.translate("works.silver.error.no_litharge"))
		"no_poor_lead": return str(TranslationServer.translate("works.silver.error.no_poor_lead"))
		"no_lead_bullion": return str(TranslationServer.translate("works.lead.error.no_bullion"))
		"no_zinc": return str(TranslationServer.translate("works.zinc.error.no_zinc"))
		"no_tin": return str(TranslationServer.translate("works.tin.error.no_tin"))
		"no_bronze": return str(TranslationServer.translate("works.tin.error.no_bronze"))
		"no_tinplate": return str(TranslationServer.translate("works.tin.error.no_tinplate"))
		"no_mercury": return str(TranslationServer.translate("works.tin.error.no_mercury"))
		"no_vermilion": return str(TranslationServer.translate("works.tin.error.no_vermilion"))
		"invalid_mercury_works": return str(TranslationServer.translate("works.tin.error.invalid_mercury_works"))
		"invalid_silver_patio": return str(TranslationServer.translate("works.silver_patio.error.settings"))
		"no_cement_copper": return str(TranslationServer.translate("works.copper.error.no_cement_copper"))
		"no_blister_copper": return str(TranslationServer.translate("works.copper.error.no_blister_copper"))
		"no_refined_copper": return str(TranslationServer.translate("works.copper.error.no_refined_copper"))
		"no_bluestone": return str(TranslationServer.translate("works.copper.error.no_bluestone"))
		"no_anode_slime": return str(TranslationServer.translate("works.copper.error.no_anode_slime"))
		"no_acid_works_here": return str(TranslationServer.translate("works.copper.error.no_acid_works_here"))
		"invalid_gas_route": return str(TranslationServer.translate("works.copper.error.invalid_gas_route"))
		"funds": return str(TranslationServer.translate("mine.error.funds")) % Bar.grouped(str(int(error.get("required", 0))))
		"factory_site": return str(TranslationServer.translate("mine.error.factory_site"))
		"invalid_rate", "unknown_works", "no_byproducts", "invalid_limestone", "invalid_furnace", "no_pig_iron", "invalid_batch", "invalid_kiln", "no_glass", "no_quicklime", "no_porcelain", "invalid_superphosphate", "no_fertilizer", "invalid_soap", "no_soap", "no_mud_scum", "invalid_ammonium_sulfate", "no_ammonium_sulfate", "invalid_scrubber", "invalid_hcl_absorber", "no_tar", "no_liquor", "invalid_chlor_alkali", "anodes_new", "no_caustic", "no_bleaching_powder", "invalid_glycerin_recovery", "no_glycerin", "invalid_ammonia_rate", "invalid_ammonia_conditions", "catalyst_new", "no_liquid_ammonia", "invalid_nitric_rate", "invalid_nitric_conditions", "gauze_new", "no_nitric_acid", "invalid_nitre_order", "invalid_refinery_rate", "invalid_refinery", "no_lamp_oil", "no_paraffin_wax", "no_naphtha", "invalid_retort_rate", "invalid_retort_works", "invalid_rubber_rate", "invalid_rubber_works", "no_rubber_goods", "no_ebonite", "not_damaged", "invalid_refinery_safeguard", "invalid_explosive_order": return str(TranslationServer.translate("RUST_COMMON_ERROR_DATA"))
	return str(error.get("message", TranslationServer.translate("region.result.text")))


## 「東 %s km・南 %s km」 of a point (m).
static func place_text(x_m: float, z_m: float) -> String:
	return str(TranslationServer.translate("works.result.place")) % ["%.2f" % (x_m / 1000.0), "%.2f" % (z_m / 1000.0)]


func session() -> RefCounted:
	return SandboxWorkspace.session


## The ammonium sulfate form's feed is liquid ammonia.
func _liquid_feed() -> bool:
	return str(View.value(ammonium_sulfate.feed)) == "liquid_ammonia"


## The form's daily amount of `kind`, t (the liquid ammonia's row is in kg).
func _form_rate(kind: String) -> float:
	if kind in NucAl.NUC_KINDS:
		return (_rate_rows[kind] as SpinBox).value / 1000.0
	if kind == "ammonium_sulfate_works" and _liquid_feed():
		return _liquid_rate.value / 1000.0
	return (_rate_rows[kind] as SpinBox).value


func current_kind() -> String:
	return str(View.value(kind_choice))


## Reload the forest at the selected point; redraw the section and the estimate.
func refresh() -> void:
	if session() == null or not SandboxWorkspace.active: return
	var at: Vector2 = RegionWorkspace.selected
	if at != _shown_at:
		_shown_at = at
		result.text = ""
	site = session().call("works_site_in", RegionWorkspace.session, RegionWorkspace.region, roundi(at.x), roundi(at.y))
	if not site.get("ok", false): site = {}
	# PH1g: without coal at hand the lime kiln starts on wood, until chosen.
	if not (lime.fuel as OptionButton).has_meta("chosen"):
		View.choose(lime.fuel, "coal" if bool(site.get("has_coal", true)) else "wood")
	var chosen := int(View.value(temperature_choice)) if temperature_choice.item_count > 0 else KILN_DEFAULT_C
	fill_temperatures(temperature_choice, site.get("temperatures", []), chosen)
	var limits: Dictionary = site.get("furnace_limits", {})
	(furnace.limestone as SpinBox).max_value = float(limits.get("max_limestone_t_per_t", 2.0))
	var sp_limits: Dictionary = site.get("superphosphate_limits", {})
	var sp_rate := _rate_rows["superphosphate_works"] as SpinBox
	sp_rate.min_value = float(sp_limits.get("min_t_per_day", RATE_MIN))
	sp_rate.max_value = float(sp_limits.get("max_t_per_day", 36.0))
	(superphosphate.days as SpinBox).min_value = float(sp_limits.get("min_curing_days", 1))
	(superphosphate.days as SpinBox).max_value = float(sp_limits.get("max_curing_days", 365))
	var as_limits: Dictionary = site.get("ammonium_sulfate_limits", {})
	var as_rate := _rate_rows["ammonium_sulfate_works"] as SpinBox
	as_rate.min_value = float(as_limits.get("min_t_per_day", RATE_MIN))
	as_rate.max_value = float(as_limits.get("max_t_per_day", 50.0))
	_liquid_rate.max_value = float(as_limits.get("max_kg", 1250.0))
	_liquid_rate.min_value = float(as_limits.get("min_kg", 2.5))
	_fit_power_range(false)
	_fit_ammonia_ranges()
	_fit_nitric_ranges()
	_fit_petroleum_forms()
	_fit_dyestuff_ranges(site.get("dyestuff_limits"))
	_fit_rubber_form()
	_fit_resin_ranges()
	_fit_ferm_ranges()
	_fit_cellulose_ranges()
	_fit_aluminium_ranges()
	_render()
	requote()


func _render() -> void:
	var kind := current_kind()
	var camp_without_forest := kind == "logging_camp" and not bool(site.get("forest", false))
	no_forest.visible = camp_without_forest
	form.visible = not camp_without_forest
	var liquid := _liquid_feed()
	for item in _rate_rows:
		(_rate_rows[item] as SpinBox).get_parent().get_parent().visible = item == kind and not (item == "ammonium_sulfate_works" and liquid)
	_liquid_rate.get_parent().get_parent().visible = kind == "ammonium_sulfate_works" and liquid
	temperature_choice.visible = kind == "charcoal_kiln"
	furnace_box.visible = kind == "blast_furnace"
	glass_box.visible = kind == "glassworks"
	lime_box.visible = kind == "lime_kiln"
	porcelain_box.visible = kind == "porcelain_kiln"
	superphosphate_box.visible = kind == "superphosphate_works"
	soap_box.visible = kind == "soap_works"
	ammonium_sulfate_box.visible = kind == "ammonium_sulfate_works"
	power_box.visible = kind == "power_house"
	(power.fuel_box as Control).visible = str(View.value(power.engine)) != "water_wheel"
	cells_box.visible = kind == "chlor_alkali_works"
	ammonia_box.visible = kind == "ammonia_works"
	nitric_box.visible = kind == "nitric_works"
	refinery_box.visible = kind == "refinery"
	retort_box.visible = kind == "shale_retort_works"
	rubber_box.visible = kind == "rubber_works"
	resin_box.visible = kind == "phenolic_resin_works"
	ferm_box.visible = kind in FERM_KINDS
	if kind in FERM_KINDS: sync_ferm_inputs(ferm, kind)
	for cellulose_kind: String in CELLULOSE_KINDS:
		(cellulose_boxes[cellulose_kind] as Control).visible = kind == cellulose_kind
	magazine_box.visible = kind == "powder_magazine"
	alumina_box.visible = kind == "alumina_works"
	for pot_kind: String in NucAl.POT_KINDS:
		(pot_boxes[pot_kind] as Control).visible = kind == pot_kind
	kind_note.text = tr(KIND_DESCRIPTION_KEYS[kind]) if KIND_DESCRIPTION_KEYS.has(kind) else ""
	kind_note.visible = not kind_note.text.is_empty()
	(ammonium_sulfate.fuel_box as Control).visible = str(View.value(ammonium_sulfate.feed)) == "liquor"
	if kind == "soap_works":
		(_rate_rows[kind] as SpinBox).max_value = 2000.0
	var stove := (furnace.stove as CheckBox).button_pressed
	var blast: SpinBox = furnace.blast
	if stove != blast.editable or (not stove and blast.value != roundf(float(site.get("ambient_c", 0.0)))):
		show_blast(furnace, stove, float(site.get("ambient_c", 0.0)), site.get("furnace_limits", {}), null)
	result.visible = not result.text.is_empty()


func requote() -> void:
	quote = {}
	quote_error.text = ""
	if session() == null or site.is_empty() or not form.visible:
		_render_quote()
		return
	var kind := current_kind()
	var at: Vector2 = RegionWorkspace.selected
	var read: Dictionary
	if kind == "power_house":
		read = session().callv("quote_power_house_in", [RegionWorkspace.session, RegionWorkspace.region, roundi(at.x), roundi(at.y)] + _power_args())
	elif kind == "chlor_alkali_works":
		read = session().callv("quote_chlor_alkali_in", [RegionWorkspace.session, RegionWorkspace.region, roundi(at.x), roundi(at.y)] + cell_args(cells))
	elif kind == "ammonia_works":
		read = session().callv("quote_ammonia_works_in", [RegionWorkspace.session, RegionWorkspace.region, roundi(at.x), roundi(at.y)] + ammonia_args(ammonia))
	elif kind == "nitric_works":
		read = session().callv("quote_nitric_works_in", [RegionWorkspace.session, RegionWorkspace.region, roundi(at.x), roundi(at.y)] + nitric_args(nitric))
	elif kind == "refinery":
		read = session().callv("quote_refinery_in", [RegionWorkspace.session, RegionWorkspace.region, roundi(at.x), roundi(at.y), (refinery.rate as SpinBox).value] + refinery_args(refinery))
	elif kind == "shale_retort_works":
		read = session().call("quote_shale_retort_in", RegionWorkspace.session, RegionWorkspace.region, roundi(at.x), roundi(at.y), (retort.rate as SpinBox).value, str(View.value(retort.rock)))
	elif kind in DYESTUFF_KINDS:
		read = session().call("quote_tar_distillery_in" if kind == "tar_distillery" else "quote_alizarin_works_in", RegionWorkspace.session, RegionWorkspace.region, roundi(at.x), roundi(at.y), (_rate_rows[kind] as SpinBox).value)
	elif kind in RESIN_KINDS:
		read = session().callv("quote_resin_works_in", [RegionWorkspace.session, RegionWorkspace.region, roundi(at.x), roundi(at.y), kind, (_rate_rows[kind] as SpinBox).value] + resin_args(kind, resin))
	elif kind in FERM_KINDS:
		read = session().callv("quote_ferm_works_in", [RegionWorkspace.session, RegionWorkspace.region, roundi(at.x), roundi(at.y), kind, (_rate_rows[kind] as SpinBox).value] + ferm_args(kind, ferm))
	elif kind in NucAl.AL_KINDS:
		read = session().callv("quote_pot_works_in", _pot_args(kind, at)) if kind in NucAl.POT_KINDS else session().callv("quote_aluminium_works_in", _aluminium_args(kind, at))
	elif kind in NucAl.NUC_KINDS:
		read = session().call("quote_works_in", RegionWorkspace.session, RegionWorkspace.region, kind, roundi(at.x), roundi(at.y), _form_rate(kind), _temperature(kind))
	elif kind in CELLULOSE_KINDS:
		read = session().callv("quote_cellulose_works_in", [RegionWorkspace.session, RegionWorkspace.region, roundi(at.x), roundi(at.y), kind, (_rate_rows[kind] as SpinBox).value, cellulose_setting(kind, cellulose[kind])])
	elif kind == "rubber_works":
		read = session().callv("quote_rubber_works_in", [RegionWorkspace.session, RegionWorkspace.region, roundi(at.x), roundi(at.y), (rubber.rate as SpinBox).value] + cure_args(rubber))
	elif kind == "powder_magazine":
		read = session().callv("quote_powder_magazine_in", [RegionWorkspace.session, RegionWorkspace.region, roundi(at.x), roundi(at.y)] + magazine_args(magazine))
	elif kind == "blast_furnace":
		read = session().callv("quote_furnace_in", [RegionWorkspace.session, RegionWorkspace.region, roundi(at.x), roundi(at.y), (_rate_rows[kind] as SpinBox).value] + _furnace_args())
	elif kind == "glassworks":
		read = session().callv("quote_glassworks_in", [RegionWorkspace.session, RegionWorkspace.region, roundi(at.x), roundi(at.y), (_rate_rows[kind] as SpinBox).value] + kiln_args(glass))
	elif kind == "porcelain_kiln":
		read = session().callv("quote_porcelain_kiln_in", [RegionWorkspace.session, RegionWorkspace.region, roundi(at.x), roundi(at.y), (_rate_rows[kind] as SpinBox).value] + porcelain_args(porcelain))
	elif kind == "lime_kiln":
		read = session().callv("quote_lime_kiln_in", [RegionWorkspace.session, RegionWorkspace.region, roundi(at.x), roundi(at.y), (_rate_rows[kind] as SpinBox).value] + kiln_args(lime))
	elif kind == "superphosphate_works":
		read = session().callv("quote_superphosphate_works_in", [RegionWorkspace.session, RegionWorkspace.region, roundi(at.x), roundi(at.y), (_rate_rows[kind] as SpinBox).value] + superphosphate_args(superphosphate))
	elif kind == "ammonium_sulfate_works":
		read = session().callv("quote_ammonium_sulfate_works_in", [RegionWorkspace.session, RegionWorkspace.region, roundi(at.x), roundi(at.y), _form_rate(kind)] + ammonium_sulfate_args(ammonium_sulfate))
	elif kind == "soap_works":
		read = session().callv("quote_soap_works_in", [RegionWorkspace.session, RegionWorkspace.region, roundi(at.x), roundi(at.y), (_rate_rows[kind] as SpinBox).value] + soap_args(soap))
	else:
		read = session().call("quote_works_in", RegionWorkspace.session, RegionWorkspace.region, kind, roundi(at.x), roundi(at.y), (_rate_rows[kind] as SpinBox).value, _temperature(kind))
	if read.get("ok", false):
		quote = read
		if read.get("stove_silver") != null:
			(furnace.stove as CheckBox).text = tr("works.furnace.stove_check") % Bar.grouped(str(int(read.stove_silver)))
	else:
		read["limits"] = site.get("furnace_limits", {})
		read["explosive_limits"] = site.get("explosive_limits", {})
		var own := NucAl.error_text(read, kind)
		quote_error.text = own if not own.is_empty() else error_text(read, site.get("temperatures", []))
	_render_quote()


## MET1d-3.1 (design 「MET1d-3 の文言とデザイン」2): choose 「高炉」 with the
## location comparison's fuel, limestone and blast (a hot blast with its
## stove), then estimate.
func apply_request(request: Dictionary) -> void:
	var kind := str(request.get("kind", "blast_furnace"))
	# PH1d [地図で示す]: only the place (no kind), or a works with its defaults.
	if kind.is_empty():
		requote()
		return
	if kind in ["logging_camp", "charcoal_kiln", "starch_sugar_works", "glue_works", "preserving_works"]:
		View.choose(kind_choice, kind)
		# PH1g: the card asks for the works that makes the great work's good.
		if request.has("method"): View.choose(ferm.pre_method, str(request.method))
		if request.has("target"): View.choose(ferm.glue_target, str(request.target))
		_render()
		requote()
		return
	# CER1d.1 (design 「CER1d の文言」4): 「ガラス工房」 or 「石灰窯」 with the
	# comparison's fuel; the batch and the size keep the form's defaults.
	if kind in ["glassworks", "lime_kiln"]:
		View.choose(kind_choice, kind)
		var inputs: Dictionary = glass if kind == "glassworks" else lime
		if request.has("fuel") and str(request.fuel) in KILN_FUELS:
			View.choose(inputs.fuel, str(request.fuel))
			(inputs.fuel as OptionButton).set_meta("chosen", true)
		_render()
		requote()
		return
	# MET3S: a lead works of the location comparison (the form's defaults).
	if kind in LEAD_KINDS or kind in COPPER_KINDS or kind == SILVER_KIND:
		View.choose(kind_choice, kind)
		_render()
		requote()
		return
	if kind == "superphosphate_works":
		View.choose(kind_choice, kind)
		if request.has("feed") and str(request.feed) in SUPERPHOSPHATE_FEEDS:
			View.choose(superphosphate.feed, str(request.feed))
		_render()
		requote()
		return
	if kind == "ammonium_sulfate_works":
		View.choose(kind_choice, kind)
		if request.has("fuel") and str(request.fuel) in KILN_FUELS:
			View.choose(ammonium_sulfate.fuel, str(request.fuel))
		if AMMONIA_FEEDS.has(str(request.get("feed", ""))): View.choose(ammonium_sulfate.feed, str(request.feed))
		_render()
		requote()
		return
	# ELEC2d: the cell house of the location comparison.
	if kind == "chlor_alkali_works":
		View.choose(kind_choice, kind)
		if request.has("cells"): (cells.count as SpinBox).set_value_no_signal(float(request.cells))
		if request.has("draw_mol_per_l"): (cells.draw as SpinBox).set_value_no_signal(float(request.draw_mol_per_l))
		if str(request.get("anode", "")) in ANODES: View.choose(cells.anode, str(request.anode))
		if str(request.get("finish", "")) in FINISHES: View.choose(cells.finish, str(request.finish))
		_render()
		requote()
		return
	# HP1d: the ammonia works of the location comparison.
	if kind == "ammonia_works":
		View.choose(kind_choice, kind)
		for entry: Array in [[ammonia.kg, "kg_per_day"], [ammonia.pressure, "pressure_atm"], [ammonia.temperature, "bed_c"]]:
			if request.has(entry[1]): (entry[0] as SpinBox).set_value_no_signal(float(request[entry[1]]))
		if str(request.get("drive", "")) in DRIVES: View.choose(ammonia.drive, str(request.drive))
		View.choose(ammonia.source, str(request.get("source", "electrolysis")))
		View.choose(ammonia.nitrogen, str(request.get("nitrogen_source", "hydrogen_combustion")))
		fit_nitrogen(ammonia)
		_render()
		requote()
		return
	# HP1e-2: the nitric acid works of the location comparison.
	if kind == "nitric_works":
		View.choose(kind_choice, kind)
		if str(request.get("method", "")) in NITRIC_METHODS: View.choose(nitric.method, str(request.method))
		for entry: Array in [[nitric.kg, "kg_per_day"], [nitric.towers, "towers"], [nitric.water, "water_c"]]:
			if request.has(entry[1]): (entry[0] as SpinBox).set_value_no_signal(float(request[entry[1]]))
		(nitric.soda as CheckBox).set_pressed_no_signal(bool(request.get("soda_tower", false)))
		_render()
		requote()
		return
	# PET1d: the refinery or retort works of the location comparison.
	if kind == "refinery":
		View.choose(kind_choice, kind)
		if request.has("tank"): fill_sources(refinery.source, site.get("crude_sources", {}), "tank:%d" % int(request.tank))
		elif request.has("stored"): fill_sources(refinery.source, site.get("crude_sources", {}), str(request.stored))
		View.choose(refinery.method, "cracking" if bool(request.get("cracking", false)) else "straight")
		apply_refinery_method(refinery, requote)
		_render()
		requote()
		return
	# POLY1e: the compared works' size and cure are the form's defaults.
	if kind == "rubber_works":
		View.choose(kind_choice, kind)
		var limits: Dictionary = site.get("rubber_limits", {})
		if not limits.is_empty():
			(rubber.rate as SpinBox).set_value_no_signal(float(limits.default_kg_per_day))
			fill_cures(rubber, limits, {})
		_render()
		requote()
		return
	if kind == "shale_retort_works":
		View.choose(kind_choice, kind)
		View.choose(retort.rock, "oil_shale")
		_render()
		requote()
		return
	# POLY1c-3: a resin works of the location comparison (the compared size).
	if kind in RESIN_KINDS:
		View.choose(kind_choice, kind)
		var resin_size: Dictionary = site.get("resin_limits", {}).get("works", {}).get(kind, {})
		if not resin_size.is_empty(): (_rate_rows[kind] as SpinBox).set_value_no_signal(float(resin_size.default))
		_render()
		requote()
		return
	# ELEC4S: the aluminium works of the location comparison.
	if kind in NucAl.AL_KINDS:
		View.choose(kind_choice, kind)
		_render()
		requote()
		return
	# FERM1-3: a fermentation works of the location comparison.
	if kind in FERM_KINDS:
		View.choose(kind_choice, kind)
		var ferm_size: Dictionary = site.get("ferm_limits", {}).get("works", {}).get(kind, {})
		if not ferm_size.is_empty(): (_rate_rows[kind] as SpinBox).set_value_no_signal(float(ferm_size.default))
		_render()
		requote()
		return
	# POLY1d-3: a cellulose works of the location comparison (the compared size
	# and setting).
	if kind in CELLULOSE_KINDS:
		View.choose(kind_choice, kind)
		var cellulose_size: Dictionary = site.get("cellulose_limits", {}).get("works", {}).get(str(request.get("size", kind)), {})
		if not cellulose_size.is_empty(): (_rate_rows[kind] as SpinBox).set_value_no_signal(float(cellulose_size.default))
		var chosen: Dictionary = cellulose[kind]
		if kind == "pulp_mill":
			View.choose(chosen.method, str(request.get("method", "sulfite")))
			View.choose(chosen.pulp, "dissolving")
		elif kind == "viscose_works":
			View.choose(chosen.product, "rayon")
		elif kind == "cuprammonium_works":
			(chosen.vats as CheckBox).set_pressed_no_signal(bool(request.get("extra_recovery_vats", false)))
		_render()
		requote()
		return
	# ORG1f-2: the alizarin works of the location comparison (the form's size).
	if kind in DYESTUFF_KINDS:
		View.choose(kind_choice, kind)
		_render()
		requote()
		return
	if kind == "soap_works":
		View.choose(kind_choice, kind)
		if request.has("tallow_percent"):
			(soap.tallow as SpinBox).set_value_no_signal(clampf(float(request.tallow_percent), 0.0, 100.0))
		if request.has("fuel") and str(request.fuel) in KILN_FUELS:
			View.choose(soap.fuel, str(request.fuel))
		_render()
		requote()
		return
	View.choose(kind_choice, kind)
	View.choose(furnace.fuel, str(request.get("fuel", "coke")))
	(furnace.limestone as SpinBox).set_value_no_signal(float(request.get("limestone_t_per_t", LIMESTONE_DEFAULT)))
	var stove := bool(request.get("stove", false))
	(furnace.stove as CheckBox).set_pressed_no_signal(stove)
	show_blast(furnace, stove, float(site.get("ambient_c", 0.0)), site.get("furnace_limits", {}), request.get("blast_c") if stove else null)
	_render()
	requote()

## The furnace form's arguments: fuel, limestone (t per t of ore), stove,
## blast temperature (-1 without a stove).
func _furnace_args() -> Array:
	var stove := (furnace.stove as CheckBox).button_pressed
	return [str(View.value(furnace.fuel)), (furnace.limestone as SpinBox).value, stove, roundi((furnace.blast as SpinBox).value) if stove else -1]


func _temperature(kind: String) -> int:
	return int(View.value(temperature_choice)) if kind == "charcoal_kiln" and temperature_choice.item_count > 0 else -1


func _render_quote() -> void:
	var shown := not quote.is_empty()
	for line in quote_lines: line.visible = shown
	build_button.disabled = not shown
	quote_error.visible = not quote_error.text.is_empty()
	if not shown: return
	quote_lines[0].text = tr("mine.quote.construction") % Bar.grouped(str(int(quote.construction_silver)))
	quote_lines[1].text = tr("mine.quote.crew") % int(quote.crew)
	quote_lines[2].text = tr("mine.quote.daily") % Bar.grouped(str(int(quote.daily_silver)))


## 「建設する」: build the estimated works (paid from the funds now).
func build() -> Dictionary:
	if quote.is_empty(): return {"ok": false}
	var kind := current_kind()
	var at: Vector2 = RegionWorkspace.selected
	var built: Dictionary
	if kind == "power_house":
		built = session().callv("build_power_house_in", [RegionWorkspace.session, RegionWorkspace.region, roundi(at.x), roundi(at.y)] + _power_args())
	elif kind == "chlor_alkali_works":
		built = session().callv("build_chlor_alkali_in", [RegionWorkspace.session, RegionWorkspace.region, roundi(at.x), roundi(at.y)] + cell_args(cells))
	elif kind == "ammonia_works":
		built = session().callv("build_ammonia_works_in", [RegionWorkspace.session, RegionWorkspace.region, roundi(at.x), roundi(at.y)] + ammonia_args(ammonia))
	elif kind == "nitric_works":
		built = session().callv("build_nitric_works_in", [RegionWorkspace.session, RegionWorkspace.region, roundi(at.x), roundi(at.y)] + nitric_args(nitric))
	elif kind == "refinery":
		built = session().callv("build_refinery_in", [RegionWorkspace.session, RegionWorkspace.region, roundi(at.x), roundi(at.y), (refinery.rate as SpinBox).value] + refinery_args(refinery))
	elif kind == "shale_retort_works":
		built = session().call("build_shale_retort_in", RegionWorkspace.session, RegionWorkspace.region, roundi(at.x), roundi(at.y), (retort.rate as SpinBox).value, str(View.value(retort.rock)))
	elif kind in DYESTUFF_KINDS:
		built = session().call("build_tar_distillery_in" if kind == "tar_distillery" else "build_alizarin_works_in", RegionWorkspace.session, RegionWorkspace.region, roundi(at.x), roundi(at.y), (_rate_rows[kind] as SpinBox).value)
	elif kind in RESIN_KINDS:
		built = session().callv("build_resin_works_in", [RegionWorkspace.session, RegionWorkspace.region, roundi(at.x), roundi(at.y), kind, (_rate_rows[kind] as SpinBox).value] + resin_args(kind, resin))
	elif kind in FERM_KINDS:
		built = session().callv("build_ferm_works_in", [RegionWorkspace.session, RegionWorkspace.region, roundi(at.x), roundi(at.y), kind, (_rate_rows[kind] as SpinBox).value] + ferm_args(kind, ferm))
	elif kind in NucAl.AL_KINDS:
		built = session().callv("build_pot_works_in", _pot_args(kind, at)) if kind in NucAl.POT_KINDS else session().callv("build_aluminium_works_in", _aluminium_args(kind, at))
	elif kind in NucAl.NUC_KINDS:
		built = session().call("build_works_in", RegionWorkspace.session, RegionWorkspace.region, kind, roundi(at.x), roundi(at.y), _form_rate(kind), _temperature(kind))
	elif kind in CELLULOSE_KINDS:
		built = session().callv("build_cellulose_works_in", [RegionWorkspace.session, RegionWorkspace.region, roundi(at.x), roundi(at.y), kind, (_rate_rows[kind] as SpinBox).value, cellulose_setting(kind, cellulose[kind])])
	elif kind == "rubber_works":
		built = session().callv("build_rubber_works_in", [RegionWorkspace.session, RegionWorkspace.region, roundi(at.x), roundi(at.y), (rubber.rate as SpinBox).value] + cure_args(rubber))
	elif kind == "powder_magazine":
		built = session().callv("build_powder_magazine_in", [RegionWorkspace.session, RegionWorkspace.region, roundi(at.x), roundi(at.y)] + magazine_args(magazine))
	elif kind == "blast_furnace":
		built = session().callv("build_furnace_in", [RegionWorkspace.session, RegionWorkspace.region, roundi(at.x), roundi(at.y), (_rate_rows[kind] as SpinBox).value] + _furnace_args())
	elif kind == "glassworks":
		built = session().callv("build_glassworks_in", [RegionWorkspace.session, RegionWorkspace.region, roundi(at.x), roundi(at.y), (_rate_rows[kind] as SpinBox).value] + kiln_args(glass))
	elif kind == "porcelain_kiln":
		built = session().callv("build_porcelain_kiln_in", [RegionWorkspace.session, RegionWorkspace.region, roundi(at.x), roundi(at.y), (_rate_rows[kind] as SpinBox).value] + porcelain_args(porcelain))
	elif kind == "lime_kiln":
		built = session().callv("build_lime_kiln_in", [RegionWorkspace.session, RegionWorkspace.region, roundi(at.x), roundi(at.y), (_rate_rows[kind] as SpinBox).value] + kiln_args(lime))
	elif kind == "superphosphate_works":
		built = session().callv("build_superphosphate_works_in", [RegionWorkspace.session, RegionWorkspace.region, roundi(at.x), roundi(at.y), (_rate_rows[kind] as SpinBox).value] + superphosphate_args(superphosphate))
	elif kind == "ammonium_sulfate_works":
		built = session().callv("build_ammonium_sulfate_works_in", [RegionWorkspace.session, RegionWorkspace.region, roundi(at.x), roundi(at.y), _form_rate(kind)] + ammonium_sulfate_args(ammonium_sulfate))
	elif kind == "soap_works":
		built = session().callv("build_soap_works_in", [RegionWorkspace.session, RegionWorkspace.region, roundi(at.x), roundi(at.y), (_rate_rows[kind] as SpinBox).value] + soap_args(soap))
	else:
		built = session().call("build_works_in", RegionWorkspace.session, RegionWorkspace.region, kind, roundi(at.x), roundi(at.y), (_rate_rows[kind] as SpinBox).value, _temperature(kind))
	if not built.get("ok", false):
		var own := NucAl.error_text(built, kind)
		quote_error.text = own if not own.is_empty() else error_text(built, site.get("temperatures", []))
		_render_quote()
		return built
	# 「%sを建てました（%s）。」 (the name and 「東 %s km・南 %s km」).
	result.text = tr("works.result.built") % [kind_name(kind), place_text(float(built.works.x_m), float(built.works.z_m))]
	RegionWorkspace.refresh_view()
	SandboxWorkspace.changed.emit()
	changed.emit()
	refresh()
	return built


# ------------------------------------------------- the 「工場」 list (inventory)

## MET1d-1: the works of the shown region in the regional inventory's 「工場」
## list, each a row 「{名前} · {状態}」 with 「休止」/「再開」 and its reason lines;
## the selected one's details (`add_details`) under the list.
static func add_works_rows(rows: VBoxContainer, details: VBoxContainer, read: Dictionary, selected: int, select: Callable, region: int) -> void:
	for works: Dictionary in read.get("works", []):
		var id := int(works.works_id)
		var status := str(works.get("status", ""))
		var row := HBoxContainer.new()
		row.name = "WorksRow_%d" % id
		rows.add_child(row)
		# FOR1: a camp on the move is not re-forming its crew after a pause.
		var status_key: String = "works.camp.status_moving" if works.get("moving") != null else MinePanel.STATUS_KEYS.get(status, "mine.status.stopped")
		var button := View.button(row, "%s · %s" % [kind_name(str(works.kind)), str(TranslationServer.translate(status_key))], select.bind(id))
		button.name = "RegionalWorks_%d" % id
		button.toggle_mode = true
		button.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		button.set_pressed_no_signal(id == selected)
		var paused := status == "paused"
		var command := "resume_works_in" if paused else "pause_works_in"
		var action := View.button(row, str(TranslationServer.translate("factory_operation.button.resume" if paused else "factory_operation.button.pause")), func(): _command(command, [id], region))
		action.name = ("WorksResume_%d" if paused else "WorksPause_%d") % id
		var lines := reason_lines(works, int(read.get("reassembly_days", 0)))
		if not lines.is_empty():
			var reasons := VBoxContainer.new()
			reasons.name = "WorksReasons_%d" % id
			reasons.add_theme_constant_override("separation", 2)
			var indent := MarginContainer.new()
			indent.add_theme_constant_override("margin_left", 12)
			indent.add_child(reasons)
			rows.add_child(indent)
			for line: Array in lines:
				reasons.add_child(View.label(str(line[0]), str(line[1]), true))
		if id == selected:
			add_details(details, works, read, region)


## OPS1's lines under a works' state, [text, theme variation] each; a kiln or
## ovens without material in the warehouse (MutedLabel, design 「追加 2」3).
static func reason_lines(item: Dictionary, days: int) -> Array:
	var code := str(item.get("status", ""))
	if code == "paused":
		return [[str(TranslationServer.translate("factory_operation.reason.paused")) % days, "NoteLabel"]]
	# FOR1: 「伐採所が、%s 先の森へ移りました…」 while the days of moving last.
	if item.get("moving") is Dictionary:
		var moving: Dictionary = item.moving
		return [[camp_moved_text(float(moving.distance_m), int(moving.days)), "NoteLabel"]]
	if code == "reassembling":
		return [[str(TranslationServer.translate("factory_operation.reason.reassembling")) % int(item.get("reassembly_until", 0)), "NoteLabel"]]
	var kind := str(item.get("kind", ""))
	# PH1g: a soap works without tallow because the river turned hard.
	if item.get("hard_water_mg_l") != null:
		return [[load("res://scripts/great_works_text.gd").hard_water_text(float(item.hard_water_mg_l)), "WarningLabel"]]
	var own: Variant = NucAl.reason_lines(item)
	if own != null: return own
	if kind == "chlor_alkali_works" and CELL_REASON_KEYS.has(str(item.get("reason", ""))):
		return [[str(TranslationServer.translate(CELL_REASON_KEYS[str(item.reason)])), "WarningLabel" if str(item.reason) == "operating_funds" else "MutedLabel"]]
	if kind == "ammonia_works" and AMMONIA_REASON_KEYS.has(str(item.get("reason", ""))):
		return [[str(TranslationServer.translate(AMMONIA_REASON_KEYS[str(item.reason)])), "WarningLabel" if str(item.reason) in ["operating_funds", "catalyst_spent"] else "MutedLabel"]]
	if kind == "nitric_works" and NITRIC_REASON_KEYS.has(str(item.get("reason", ""))):
		return [[str(TranslationServer.translate(NITRIC_REASON_KEYS[str(item.reason)])), "WarningLabel" if str(item.reason) in ["operating_funds", "gauze_spent"] else "MutedLabel"]]
	if kind == "refinery" and REFINERY_REASON_KEYS.has(str(item.get("reason", ""))):
		return [[str(TranslationServer.translate(REFINERY_REASON_KEYS[str(item.reason)])), "WarningLabel" if str(item.reason) == "operating_funds" else "MutedLabel"]]
	if kind == "rubber_works" and RUBBER_REASON_KEYS.has(str(item.get("reason", ""))):
		return [[str(TranslationServer.translate(RUBBER_REASON_KEYS[str(item.reason)])), "WarningLabel" if str(item.reason) == "operating_funds" else "MutedLabel"]]
	if kind == "shale_retort_works" and RETORT_REASON_KEYS.has(str(item.get("reason", ""))):
		return [[str(TranslationServer.translate(RETORT_REASON_KEYS[str(item.reason)])), "WarningLabel" if str(item.reason) == "operating_funds" else "MutedLabel"]]
	if kind in CELLULOSE_KINDS and CELLULOSE_REASON_KEYS.has(str(item.get("reason", ""))):
		return [[str(TranslationServer.translate(CELLULOSE_REASON_KEYS[str(item.reason)])), "WarningLabel" if str(item.reason) in ["operating_funds", "no_reagent_funds"] else "MutedLabel"]]
	if kind in RESIN_KINDS and RESIN_REASON_KEYS.has(str(item.get("reason", ""))):
		return [[str(TranslationServer.translate(RESIN_REASON_KEYS[str(item.reason)])), "WarningLabel" if str(item.reason) in ["operating_funds", "no_reagent_funds"] else "MutedLabel"]]
	if kind in FERM_KINDS and FERM_REASON_KEYS.has(str(item.get("reason", ""))):
		return [[str(TranslationServer.translate(FERM_REASON_KEYS[str(item.reason)])), "WarningLabel" if str(item.reason) in ["operating_funds", "no_reagent_funds", "methanol_in_spirit"] else "MutedLabel"]]
	if kind in DYESTUFF_KINDS and DYESTUFF_REASON_KEYS.has(str(item.get("reason", ""))):
		return [[str(TranslationServer.translate(DYESTUFF_REASON_KEYS[str(item.reason)])), "WarningLabel" if str(item.reason) in ["operating_funds", "no_reagent_funds"] else "MutedLabel"]]
	if kind in COPPER_KINDS and COPPER_REASON_KEYS.has(str(item.get("reason", ""))):
		if str(item.reason) == "slag_out_of_range":
			return [[copper_slag_reason(item), "WarningLabel"]]
		return [[str(TranslationServer.translate(COPPER_REASON_KEYS[str(item.reason)])), "WarningLabel" if str(item.reason) in ["operating_funds", "furnace_out_of_range"] else "MutedLabel"]]
	if kind in TIN_KINDS and TIN_REASON_KEYS.has(str(item.get("reason", ""))):
		return [[str(TranslationServer.translate(TIN_REASON_KEYS[str(item.reason)])), "WarningLabel" if str(item.reason) in ["operating_funds", "merchant_cap"] else "MutedLabel"]]
	if kind == SILVER_KIND and SILVER_REASON_KEYS.has(str(item.get("reason", ""))):
		return [[str(TranslationServer.translate(SILVER_REASON_KEYS[str(item.reason)])), "MutedLabel"]]
	if kind in LEAD_KINDS and LEAD_REASON_KEYS.has(str(item.get("reason", ""))):
		if str(item.reason) == "slag_out_of_range":
			return [[lead_slag_reason(item), "WarningLabel"]]
		return [[str(TranslationServer.translate(LEAD_REASON_KEYS[str(item.reason)])), "MutedLabel"]]
	if kind == "power_house" and str(item.get("reason", "")) == "no_river_water":
		return [[str(TranslationServer.translate("works.power.reason.water")), "MutedLabel"]]
	match str(item.get("reason", "")):
		"damaged": return [[str(TranslationServer.translate("works.reason.damaged")), "WarningLabel"]]
		"exhausted": return [[str(TranslationServer.translate("works.reason.exhausted")), "WarningLabel"]]
		"no_forest_nearby": return [[str(TranslationServer.translate("works.reason.no_forest_nearby")), "WarningLabel"]]
		"coal_out_of_range": return [[str(TranslationServer.translate("works.reason.coal_out_of_range")), "WarningLabel"]]
		"operating_funds": return [[str(TranslationServer.translate("factory_operation.reason.operating_funds")), "WarningLabel"]]
		"no_material":
			var key := "works.reason.no_coal" if str(item.get("kind", "")) == "coke_ovens" else "works.reason.no_wood"
			return [[str(TranslationServer.translate(key)), "MutedLabel"]]
		"no_ore", "no_fuel", "no_limestone":
			return [[str(TranslationServer.translate(FURNACE_REASON_KEYS[str(item.reason)])), "MutedLabel"]]
		"no_sand", "no_soda_ash", "no_feldspar_ore", "no_kaolin":
			return [[str(TranslationServer.translate(KILN_REASON_KEYS[str(item.reason)])), "MutedLabel"]]
		"no_phosphate_rock", "no_bone_ash", "no_sulfuric_acid":
			return [[str(TranslationServer.translate(SUPERPHOSPHATE_REASON_KEYS[str(item.reason)])), "MutedLabel"]]
		"no_ammonia_liquor", "no_liquid_ammonia":
			return [[str(TranslationServer.translate(AMMONIUM_SULFATE_REASON_KEYS[str(item.reason)])), "MutedLabel"]]
		"no_fat", "no_tallow", "no_coconut_oil", "no_quicklime", "no_salt", "no_water":
			return [[str(TranslationServer.translate(SOAP_REASON_KEYS[str(item.reason)])), "MutedLabel"]]
		"not_melting":
			return [[str(TranslationServer.translate("works.reason.not_melting")), "WarningLabel"]]
		"not_firing":
			return [[str(TranslationServer.translate("works.reason.not_firing")), "WarningLabel"]]
		"ore_out_of_range", "furnace_out_of_range":
			return [[str(TranslationServer.translate(FURNACE_REASON_KEYS[str(item.reason)])), "WarningLabel"]]
	# MET1d-2: a working furnace's states (MutedLabel).
	var lines: Array = []
	var last: Variant = item.get("last")
	var f: Variant = (last as Dictionary).get("furnace") if last is Dictionary else null
	if code == "running" and f is Dictionary:
		if bool(f.get("slag_stiff", false)):
			lines.append([str(TranslationServer.translate("works.furnace.slag_stiff")), "MutedLabel"])
		# MET1d-2b: the slag outside the measured liquidus (held in the hearth).
		if bool(f.get("slag_out_of_range", false)):
			lines.append([str(TranslationServer.translate("works.furnace.slag_out_of_range")), "MutedLabel"])
		if bool(f.get("heat_short", false)):
			lines.append([str(TranslationServer.translate("works.furnace.heat_short")), "MutedLabel"])
	# CER1d.1: a kiln whose fuel heated only part of its charge (no fuel at
	# all keeps 「倉庫に燃料がないため…」).
	var k: Variant = (last as Dictionary).get("kiln") if last is Dictionary else null
	if code == "running" and k is Dictionary and bool(k.get("heat_short", false)):
		lines.append([str(TranslationServer.translate("works.kiln.heat_short")), "MutedLabel"])
	# ELEC2d: what cut the cells' hours short, or a power house's water.
	var c: Variant = (last as Dictionary).get("chlor_alkali") if last is Dictionary else null
	if code == "running" and c is Dictionary and CELL_LIMIT_KEYS.has(str(c.get("limit", ""))):
		lines.append([str(TranslationServer.translate(CELL_LIMIT_KEYS[str(c.limit)])), "MutedLabel"])
	# HP1d: what cut the ammonia works' day short.
	var a: Variant = (last as Dictionary).get("ammonia") if last is Dictionary else null
	if code == "running" and a is Dictionary and AMMONIA_LIMIT_KEYS.has(str(a.get("limit", ""))):
		lines.append([str(TranslationServer.translate(AMMONIA_LIMIT_KEYS[str(a.limit)])), "MutedLabel"])
	# HP1e-2.1: a nitric works' day cut short, and (HP1e-2) a soda tower short
	# of soda.
	var n: Variant = (last as Dictionary).get("nitric") if last is Dictionary else null
	if code == "running" and n is Dictionary and NITRIC_LIMIT_KEYS.has(str(n.get("limit", ""))):
		lines.append([str(TranslationServer.translate(NITRIC_LIMIT_KEYS[str(n.limit)])), "MutedLabel"])
	if code == "running" and n is Dictionary and bool(n.get("soda_short", false)):
		lines.append([str(TranslationServer.translate("works.nitric.soda_short")), "MutedLabel"])
	# PET1d: a refinery's lamp oil below the standard, and a day cut short.
	var rf: Variant = (last as Dictionary).get("refinery") if last is Dictionary else null
	if code == "running" and rf is Dictionary:
		if bool(rf.get("no_cracking_record", false)):
			lines.append([str(TranslationServer.translate("works.refinery.reason.no_cracking_record")), "WarningLabel"])
		if float(rf.get("lamp_oil_kg", 0.0)) > 0.0 and not bool(rf.get("lamp_passes", true)):
			lines.append([str(TranslationServer.translate("works.refinery.reason.off_spec")), "WarningLabel"])
		if REFINERY_LIMIT_KEYS.has(str(rf.get("limit", ""))):
			lines.append([str(TranslationServer.translate(REFINERY_LIMIT_KEYS[str(rf.limit)])), "MutedLabel"])
	# POLY1e: a rubber works' off-standard day, and a day cut short.
	var rb: Variant = (last as Dictionary).get("rubber") if last is Dictionary else null
	if code == "running" and rb is Dictionary:
		if float(rb.get("off_standard_kg", 0.0)) > 0.0:
			lines.append([str(TranslationServer.translate("works.rubber.off_standard_cure")), "WarningLabel"])
		if RUBBER_LIMIT_KEYS.has(str(rb.get("limit", ""))):
			lines.append([str(TranslationServer.translate(RUBBER_LIMIT_KEYS[str(rb.limit)])), "MutedLabel"])
	var sr: Variant = (last as Dictionary).get("shale_retort") if last is Dictionary else null
	if code == "running" and sr is Dictionary and RETORT_LIMIT_KEYS.has(str(sr.get("limit", ""))):
		lines.append([str(TranslationServer.translate(RETORT_LIMIT_KEYS[str(sr.limit)])), "MutedLabel"])
	# POLY1c-3: a resin works' day cut short.
	var resin_day: Variant = (last as Dictionary).get("resin") if last is Dictionary else null
	if code == "running" and resin_day is Dictionary and RESIN_LIMIT_KEYS.has(str(resin_day.get("limit", ""))):
		lines.append([str(TranslationServer.translate(RESIN_LIMIT_KEYS[str(resin_day.limit)])), "MutedLabel"])
	# FERM1-3: a fermentation works' day cut short.
	var ferm_day: Variant = (last as Dictionary).get("ferm") if last is Dictionary else null
	var adv_short := str(ferm_day.get("limit", "")) if ferm_day is Dictionary and str(item.get("kind", "")) in ADV_KINDS else ""
	if code == "running" and ADV_LIMIT_KEYS.has(adv_short):
		lines.append([str(TranslationServer.translate("works.adv.limit")) % str(TranslationServer.translate(ADV_LIMIT_KEYS[adv_short])), "MutedLabel"])
	elif code == "running" and ferm_day is Dictionary and FERM_LIMIT_KEYS.has(str(ferm_day.get("limit", ""))):
		lines.append([str(TranslationServer.translate(FERM_LIMIT_KEYS[str(ferm_day.limit)])), "MutedLabel"])
	# POLY1d-3: a cellulose works' day cut short.
	var cellulose_day: Variant = (last as Dictionary).get("cellulose") if last is Dictionary else null
	if code == "running" and cellulose_day is Dictionary and CELLULOSE_LIMIT_KEYS.has(str(cellulose_day.get("limit", ""))):
		lines.append([str(TranslationServer.translate(CELLULOSE_LIMIT_KEYS[str(cellulose_day.limit)])), "MutedLabel"])
	# ORG1f-2: a dyestuff works' day cut short.
	for record: String in ["tar_distillery", "alizarin"]:
		var d: Variant = (last as Dictionary).get(record) if last is Dictionary else null
		if code == "running" and d is Dictionary and DYESTUFF_LIMIT_KEYS.has(str(d.get("limit", ""))):
			lines.append([str(TranslationServer.translate(DYESTUFF_LIMIT_KEYS[str(d.limit)])), "MutedLabel"])
	var p: Variant = (last as Dictionary).get("power") if last is Dictionary else null
	if code == "running" and p is Dictionary and str(p.get("limit", "")) == "water":
		lines.append([str(TranslationServer.translate("works.power.reason.water")), "MutedLabel"])
	# FAT1f: salt fell short of graining the soap kettle.
	var sp: Variant = (last as Dictionary).get("soap") if last is Dictionary else null
	if code == "running" and sp is Dictionary and bool(sp.get("salt_short", false)):
		lines.append([str(TranslationServer.translate("works.soap.reason.salt_short")), "WarningLabel"])
	return lines


## The details of a works (design 「画面（MET1d-1）」): its place, its daily
## amount (changeable, as the mines'), a kiln's temperature, the rows of its
## last working day, the ovens' note and 「副産物を処分する（%s 銀）」.
static func add_details(details: VBoxContainer, works: Dictionary, read: Dictionary, region: int) -> void:
	var id := int(works.works_id)
	var kind := str(works.kind)
	details.add_child(View.label(str(TranslationServer.translate("regional_inventory.refresh.label")) % [float(works.get("x_m", 0)) / 1000.0, float(works.get("z_m", 0)) / 1000.0], "MonoLabel"))
	if kind in RESIN_KINDS:
		add_resin_settings(details, works, region)
	if kind in FERM_KINDS:
		add_ferm_settings(details, works, region)
	if kind in CELLULOSE_KINDS:
		add_cellulose_settings(details, works, region)
	if kind != "soap_works" and not kind in FORM_KINDS and not kind in RESIN_KINDS and not kind in FERM_KINDS and not kind in CELLULOSE_KINDS and not kind in NucAl.AL_KINDS:
		# HP1d.1: on liquid ammonia the amount is its own, in kg.
		var liquid := kind == "ammonium_sulfate_works" and str((works.get("ammonium_sulfate", {}) as Dictionary).get("feed", "liquor")) == "liquid_ammonia"
		var per_t := 1000.0 if liquid or kind == "alizarin_works" or kind in NucAl.NUC_KINDS else 1.0
		var spin := rate_row(details, "works.ammonium_sulfate.rate_liquid" if liquid else str(RATE_KEYS.get(kind, "")), "WorksRate_%d" % id)
		if kind == "superphosphate_works":
			var sp_limits: Dictionary = read.get("superphosphate_limits", {})
			spin.min_value = float(sp_limits.get("min_t_per_day", RATE_MIN))
			spin.max_value = float(sp_limits.get("max_t_per_day", 36.0))
		if liquid:
			var as_limits: Dictionary = read.get("ammonium_sulfate_limits", {})
			spin.max_value = float(as_limits.get("max_kg", 1250.0))
			spin.min_value = float(as_limits.get("min_kg", 2.5))
		if kind in DYESTUFF_KINDS: _fit_dyestuff_spin(spin, kind, read.get("dyestuff_limits", {}))
		if kind in NucAl.NUC_KINDS:
			spin.min_value = 1.0
			spin.max_value = 100000.0
			spin.step = 1.0
		var change: Variant = works.get("rate_change")
		spin.set_value_no_signal((float((change as Dictionary).t_per_day) if change is Dictionary else float(works.get("t_per_day", RATE_DEFAULT))) * per_t)
		var apply := View.button(spin.get_parent(), str(TranslationServer.translate("mine.rate.apply")), func(): _command("set_works_rate_in", [id, spin.value / per_t], region, func(_done: Dictionary): return str(TranslationServer.translate("works.result.rate_changed"))))
		apply.name = "WorksRateApply_%d" % id
	var last: Variant = works.get("last")
	var outputs: Dictionary = (last as Dictionary).get("outputs_t", {}) if last is Dictionary else {}
	var input_t := float((last as Dictionary).get("input_t", 0.0)) if last is Dictionary else 0.0
	var lines: Array = []
	match kind:
		"logging_camp":
			var move_on := CheckBox.new()
			move_on.name = "WorksAutoMove_%d" % id
			move_on.text = str(TranslationServer.translate("works.camp.auto_move"))
			move_on.set_pressed_no_signal(bool(works.get("auto_move", false)))
			move_on.toggled.connect(func(on: bool): _command("set_camp_auto_move_in", [id, on], region))
			details.add_child(move_on)
			lines = [["WorksForestDays_%d", "works.camp.days_left", [int(works.get("forest_days_left", 0))]],
				["WorksForestStock_%d", "works.camp.stock", [tonnes(float(works.get("forest_stock_t", 0.0)))]],
				["WorksForestGrowth_%d", "works.camp.growth", [tonnes(float(works.get("forest_growth_t_per_year", 0.0)))]]]
		"charcoal_kiln":
			var temperature := OptionButton.new()
			temperature.name = "WorksTemperature_%d" % id
			temperature.size_flags_horizontal = Control.SIZE_EXPAND_FILL
			temperature.custom_minimum_size = Vector2(100, 28)
			fill_temperatures(temperature, works.get("temperatures", []), int(works.get("temperature_c", KILN_DEFAULT_C)))
			temperature.item_selected.connect(func(_index: int): _command("set_kiln_temperature_in", [id, int(View.value(temperature))], region))
			details.add_child(temperature)
			if last is Dictionary:
				lines = [["WorksCharcoal_%d", "works.kiln.charcoal", [tonnes(float(outputs.get("charcoal", 0.0)))]],
					["WorksWood_%d", "works.kiln.wood", [tonnes(input_t)]],
					["WorksYield_%d", "works.kiln.yield", [float((last as Dictionary).get("yield_percent", 0.0))]]]
		"blast_furnace":
			add_furnace_settings(details, works, read, region)
			var f: Variant = (last as Dictionary).get("furnace") if last is Dictionary else null
			if f is Dictionary:
				var per_t: Variant = f.get("fuel_t_per_t_pig")
				lines = [["WorksPigIron_%d", "works.furnace.pig_iron", [tonnes(float(outputs.get("pig_iron", 0.0)))]],
					["WorksSlag_%d", "works.furnace.slag", [tonnes(float(outputs.get("slag", 0.0)))]],
					["WorksFuel_%d", "works.furnace.fuel_line", [tonnes(float(f.get("fuel_t", 0.0))), "%.2f" % float(per_t) if per_t != null else "—"]],
					["WorksLimestone_%d", "works.furnace.limestone_line", [tonnes(float(f.get("limestone_t", 0.0)))]],
					["WorksTopGas_%d", "works.furnace.top_gas", [Bar.grouped("%d" % roundi(float(f.get("top_gas_m3", 0.0)))), Bar.grouped("%d" % roundi(float(f.get("stove_gas_m3", 0.0))))]]]
		"glassworks", "lime_kiln":
			add_kiln_settings(details, works, read, region)
			var k: Variant = (last as Dictionary).get("kiln") if last is Dictionary else null
			if k is Dictionary:
				var per_t: Variant = k.get("fuel_t_per_t")
				var per := "%.2f" % float(per_t) if per_t != null else "—"
				if kind == "glassworks":
					lines = [["WorksGlass_%d", "works.glass.glass", [tonnes(float(outputs.get("glass", 0.0)))]],
						["WorksKilnFuel_%d", "works.glass.fuel_line", [tonnes(float(k.get("fuel_t", 0.0))), per]],
						["WorksGlassColor_%d", "works.glass.color", [glass_color_name(str(k.get("color", "")))]]]
				else:
					lines = [["WorksQuicklime_%d", "works.lime.quicklime", [tonnes(float(outputs.get("quicklime", 0.0)))]],
						["WorksKilnFuel_%d", "works.lime.fuel_line", [tonnes(float(k.get("fuel_t", 0.0))), per]]]
		"porcelain_kiln":
			add_porcelain_settings(details, works, read, region)
			var pk: Variant = (last as Dictionary).get("kiln") if last is Dictionary else null
			if pk is Dictionary:
				var pper_t: Variant = pk.get("fuel_t_per_t")
				var pper := "%.2f" % float(pper_t) if pper_t != null else "—"
				lines = [["WorksPorcelain_%d", "works.porcelain.ware", [tonnes(float(outputs.get("porcelain", 0.0)))]],
					["WorksKilnFuel_%d", "works.porcelain.fuel_line", [tonnes(float(pk.get("fuel_t", 0.0))), pper]],
					["WorksPorcelainGrade_%d", "works.porcelain.grade_line", ["%.2f" % float(pk.get("absorption_percent", 0.0)), porcelain_grade_name(str(pk.get("porcelain_grade", "")))]],
					["WorksPorcelainKaolin_%d", "works.porcelain.kaolin_cost", [Bar.grouped(str(int(pk.get("merchant_silver", 0))))]]]
		"power_house":
			add_power_settings(details, works, region)
			lines = power_lines(works)
		"chlor_alkali_works":
			add_cell_settings(details, works, read, region)
			lines = cell_lines(works)
		"ammonia_works":
			add_ammonia_settings(details, works, read, region)
			lines = ammonia_lines(works)
		"nitric_works":
			add_nitric_settings(details, works, read, region)
			lines = nitric_lines(works)
		"refinery":
			add_refinery_settings(details, works, read, region)
			lines = refinery_lines(works)
		"shale_retort_works":
			add_retort_settings(details, works, region)
			lines = retort_lines(works)
		"tar_distillery":
			lines = tar_distillery_lines(works)
		"alizarin_works":
			lines = alizarin_lines(works)
		"rubber_works":
			add_rubber_settings(details, works, read, region)
			lines = rubber_lines(works)
		"wood_distillery", "formalin_works", "tar_phenol_works", "synthetic_phenol_works", "phenolic_resin_works", "casein_plastic_works":
			lines = resin_lines(works)
		"starch_sugar_works", "alcohol_distillery", "vinegar_works", "pharma_works", "solvent_works", "sugar_refinery", "accumulator_works", "photo_works", "silicon_furnace_works", "chlorosilane_works", "glue_works", "preserving_works":
			lines = ferm_lines(works)
		"pulp_mill", "carbon_disulfide_works", "viscose_works", "cuprammonium_works":
			lines = cellulose_lines(works)
		"powder_magazine":
			add_magazine_settings(details, works, region)
			lines = magazine_lines(works)
		"soap_works":
			add_soap_settings(details, works, read, region)
			var st: Dictionary = works.get("soapworks", {})
			var batch: Variant = st.get("in_batch")
			if batch is Dictionary:
				lines.append(["WorksSoapInBatch_%d", "works.soap.in_batch", []])
				lines.append(["WorksSoapNextEnd_%d", "works.soap.next_end", [int((batch as Dictionary).get("next_end_day", 0))]])
			var sp: Variant = (last as Dictionary).get("soap") if last is Dictionary else null
			if sp is Dictionary:
				var sd: Dictionary = sp
				if bool(sd.get("batch_complete", false)):
					lines.append(["WorksSoap_%d", "works.soap.soap_line", [tonnes(float(sd.get("soap_t", 0.0))), roundi(float(sd.get("active_fraction", 0.0)) * 100.0), int(sd.get("causticizers", 0))]])
					lines.append(["WorksSoapMud_%d", "works.soap.mud_line", [tonnes(float(sd.get("mud_scum_t", 0.0)))]])
					lines.append(["WorksSoapHardnessLoss_%d", "works.soap.hardness_loss", ["%.1f" % float(sd.get("hardness_loss_soap_kg", 0.0))]])
				var per_t: Variant = sd.get("fuel_t_per_t")
				var per := "%.2f" % float(per_t) if per_t != null else "—"
				lines.append(["WorksSoapFuel_%d", "works.soap.fuel_line", [tonnes(float(sd.get("fuel_t", 0.0))), per]])
				# ELEC2d: bought caustic soda in the batch (its pure NaOH).
				if float(sd.get("caustic_naoh_t", 0.0)) > 0.0:
					lines.append(["WorksSoapCaustic_%d", "works.soap.caustic_line", [tonnes(float(sd.caustic_naoh_t))]])
				if bool(sd.get("salt_short", false)):
					lines.append(["WorksSoapSaltShort_%d", "works.soap.reason.salt_short", [], "WarningLabel"])
			lines.append_array(glycerin_lines(st, sp))
		"lead_reverberatory_works":
			var lr: Variant = (last as Dictionary).get("lead_reverberatory") if last is Dictionary else null
			if lr is Dictionary:
				lines = [["WorksLeadBullion_%d", "works.lead.bullion", [tonnes(float(lr.get("bullion_t", 0.0)))]],
					["WorksLeadDust_%d", "works.lead.dust", [Bar.mass_number(float(lr.get("dust_kg", 0.0)))]],
					["WorksLeadSo2_%d", "works.lead.so2", [Bar.mass_number(float(lr.get("so2_kg", 0.0)))]],
					["WorksLeadCoal_%d", "works.lead.coal", [tonnes(float(lr.get("coal_t", 0.0)))]]]
		"lead_blast_furnace_works":
			add_lead_blast_settings(details, works, region)
			var lb: Variant = (last as Dictionary).get("lead_blast") if last is Dictionary else null
			if lb is Dictionary:
				lines = [["WorksLeadBullion_%d", "works.lead.bullion", [tonnes(float(lb.get("bullion_t", 0.0)))]],
					["WorksLeadSlag_%d", "works.lead.slag", [tonnes(float(lb.get("slag_t", 0.0))), lead_slag_numbers(lb.get("slag", []), "SiO2"), lead_slag_numbers(lb.get("slag", []), "FeO"), lead_slag_numbers(lb.get("slag", []), "CaO")]],
					["WorksLeadDust_%d", "works.lead.dust", [Bar.mass_number(float(lb.get("dust_kg", 0.0)))]],
					["WorksLeadSo2_%d", "works.lead.so2", [Bar.mass_number(float(lb.get("so2_kg", 0.0)))]],
					["WorksLeadCoke_%d", "works.lead.coke", [tonnes(float(lb.get("coke_t", 0.0)))]]]
		"wet_copper_works", "fire_refinery", "electrolytic_refinery", "copper_smelter_works":
			lines = copper_lines(kind, works, details, region)
		"silver_refinery":
			lines = silver_lines(works, read, details, region)
		"zinc_smelter_works":
			lines = zinc_lines(last)
		"tin_smelter_works", "bronze_foundry", "tinplate_works", "mercury_works", "silver_patio_works":
			lines = tin_lines(kind, works, last, details, region)
		"coke_ovens":
			if last is Dictionary:
				lines = [["WorksCoke_%d", "works.ovens.coke", [tonnes(float(outputs.get("coke", 0.0)))]],
					["WorksCoal_%d", "works.ovens.coal", [tonnes(input_t)]],
					["WorksTar_%d", "works.ovens.tar", [tonnes(float(outputs.get("tar", 0.0)))]],
					["WorksLiquor_%d", "works.ovens.liquor", [tonnes(float(outputs.get("ammonia_liquor", 0.0)))]],
					["WorksGas_%d", "works.ovens.gas", [Bar.grouped("%d" % roundi(float((last as Dictionary).get("gas_m3", 0.0)))), Bar.grouped("%d" % roundi(float((last as Dictionary).get("heating_gas_m3", 0.0))))]]]
				if bool(works.get("has_scrubber", false)) and (last as Dictionary).get("coke_scrubber_nh3_kg") != null:
					lines.append(["WorksScrubberNh3_%d", "works.ovens.scrubber_nh3", ["%.1f" % float((last as Dictionary).get("coke_scrubber_nh3_kg", 0.0))]])
		"ammonium_sulfate_works":
			add_ammonium_sulfate_settings(details, works, region)
			var as_rec: Variant = (last as Dictionary).get("ammonium_sulfate") if last is Dictionary else null
			var as_state: Dictionary = works.get("ammonium_sulfate", {})
			if as_rec is Dictionary:
				var ml_t := float(as_state.get("mother_liquor_t", as_rec.get("mother_liquor_t", 0.0)))
				lines = [
					["WorksAsOutput_%d", "works.ammonium_sulfate.output", [tonnes(float(as_rec.get("crystallized_t", 0.0)))]],
					["WorksAsAcid_%d", "works.ammonium_sulfate.acid", [tonnes(float(as_rec.get("acid_t", 0.0)))]],
					["WorksAsFuel_%d", "works.ammonium_sulfate.fuel_consumed", [tonnes(float(as_rec.get("fuel_t", 0.0))), tonnes(float(as_rec.get("fuel_t_per_t", 0.0))) if as_rec.get("fuel_t_per_t") != null else "—"]],
					["WorksAsNh3_%d", "works.ammonium_sulfate.volatilized_nh3", ["%.2f" % float(as_rec.get("volatilized_nh3_kg", 0.0))]],
					["WorksAsMother_%d", "works.ammonium_sulfate.mother_liquor", [tonnes(ml_t)]],
					["WorksAsEffluent_%d", "works.ammonium_sulfate.effluent", [tonnes(float(as_rec.get("effluent_t", 0.0)))]],
				]
				if float(as_rec.get("quicklime_t", 0.0)) > 0.0:
					lines.append(["WorksAsLime_%d", "works.ammonium_sulfate.quicklime", [tonnes(float(as_rec.get("quicklime_t", 0.0)))]])
				# HP1d: liquid ammonia is not distilled.
				if str(as_state.get("feed", "liquor")) == "liquid_ammonia":
					lines = lines.filter(func(entry: Array): return str(entry[0]) != "WorksAsFuel_%d")
		"superphosphate_works":
			add_superphosphate_settings(details, works, read, region)
			var sp: Variant = (last as Dictionary).get("superphosphate") if last is Dictionary else null
			var sp_state: Dictionary = works.get("superphosphate", {})
			if sp is Dictionary:
				var den_t := float(sp_state.get("den_t", sp.get("den_t", 0.0)))
				var next_days: Variant = sp_state.get("next_release_days")
				var days_out := int(next_days) if next_days != null else int(sp_state.get("curing_days", sp.get("curing_days", 14)))
				lines = [
					["WorksSuperphosphate_%d", "works.superphosphate.output", [tonnes(float(sp.get("released_t", 0.0)))]],
					["WorksAcid_%d", "works.superphosphate.acid", [tonnes(float(sp.get("acid_t", 0.0)))]],
					["WorksDen_%d", "works.superphosphate.den", [tonnes(den_t), days_out]],
					["WorksFluorine_%d", "works.superphosphate.fluorine_gas", [Bar.mass_number(float(sp.get("fluorine_gas_kg", 0.0)))]],
				]
	if kind in NucAl.NUC_KINDS:
		NucAl.add_nuclear_details(details, works, read, _own_command.bind(region, id), RegionWorkspace.selected)
	if kind in NucAl.AL_KINDS:
		NucAl.add_aluminium_details(details, works, read, _own_command.bind(region, id))
	# ENV2S: only a works built with leak safeguards has the section (an old works has none).
	if works.get("leak_safety") is Dictionary:
		add_leak_safety(details, works, region)
	for entry: Array in lines:
		var text := str(TranslationServer.translate(str(entry[1])))
		var formatted := text if (entry[2] as Array).is_empty() else (text % entry[2])
		var style := str(entry[3]) if entry.size() > 3 else "MonoLabel"
		var line := View.label(formatted, style, true)
		line.name = str(entry[0]) % id
		details.add_child(line)
	# MET1d-3: the last working day's cost, the haul of its materials included.
	if last is Dictionary:
		var daily := int((last as Dictionary).get("wages_silver", 0)) + int(works.get("upkeep_per_day", 0)) + int((last as Dictionary).get("haul_silver", 0))
		var cost := View.label(str(TranslationServer.translate("works.detail.daily")) % Bar.grouped(str(daily)), "MonoLabel", true)
		cost.name = "WorksDaily_%d" % id
		details.add_child(cost)
	if kind == "coke_ovens":
		var note := View.label(str(TranslationServer.translate("works.ovens.note")), "MutedLabel", true)
		note.name = "WorksByproductNote_%d" % id
		details.add_child(note)
		if not bool(works.get("has_scrubber", false)):
			var scrubber_silver := int(works.get("scrubber_silver", 0))
			var scrubber_btn := View.button(details, str(TranslationServer.translate("works.ovens.scrubber_button")) % Bar.grouped(str(scrubber_silver)), func(): confirm_scrubber(details, id, scrubber_silver, region))
			scrubber_btn.name = "WorksAddScrubber_%d" % id
		var tar_silver := int(read.get("tar_disposal_silver", 0))
		var dispose_tar := View.button(details, str(TranslationServer.translate("works.ovens.dispose_tar")) % Bar.grouped(str(tar_silver)), func(): _command("dispose_tar_in", [], region, func(done: Dictionary): return str(TranslationServer.translate("works.result.disposed_tar")) % Bar.grouped(str(int(done.get("silver", 0)))), id))
		dispose_tar.name = "WorksDisposeTar_%d" % id
		dispose_tar.disabled = _store_item_kg(read, "tar") <= 0.0
		var liquor_silver := int(read.get("liquor_disposal_silver", 0))
		var dispose_liquor := View.button(details, str(TranslationServer.translate("works.ovens.dispose_liquor")) % Bar.grouped(str(liquor_silver)), func(): _command("dispose_liquor_in", [], region, func(done: Dictionary): return str(TranslationServer.translate("works.result.disposed_liquor")) % Bar.grouped(str(int(done.get("silver", 0)))), id))
		dispose_liquor.name = "WorksDisposeLiquor_%d" % id
		dispose_liquor.disabled = _store_item_kg(read, "ammonia_liquor") <= 0.0
	if works.get("damaged") != null and works.get("repair_silver") != null:
		var r_silver := int(works.repair_silver)
		var r_btn := View.button(details, str(TranslationServer.translate("works.repair.button")) % Bar.grouped(str(r_silver)), func(): confirm_repair_works(details, id, kind, r_silver, region))
		r_btn.name = "WorksRepair_%d" % id
	# 「撤去する」 with its confirmation (move = remove and build elsewhere).
	var remove := View.button(details, str(TranslationServer.translate("works.button.remove")), func(): confirm_remove(details, id, kind, region))
	remove.name = "WorksRemove_%d" % id
	# The simplifications of the works (design 「追加 2」7; MET1d-2 the furnace's;
	# MET1d-2b.1: the model note and the liquidus note only).
	var notes: Array = ["works.furnace.note_model", "works.furnace.note_liquidus"] if kind == "blast_furnace" else ["works.note.simplified"]
	# CER1d: the kilns' heat balance note (the lime kiln's whole burn too).
	if kind == "glassworks": notes = ["works.kiln.note_heat"]
	elif kind == "lime_kiln": notes = ["works.kiln.note_heat", "works.lime.note_burn"]
	elif kind == "porcelain_kiln": notes = ["works.kiln.note_heat", "works.porcelain.note_firing"]
	elif kind == "superphosphate_works": notes = ["works.superphosphate.note_power", "works.superphosphate.note_fluorine"]
	elif kind == "ammonium_sulfate_works": notes = [] if str(works.get("ammonium_sulfate", {}).get("feed", "liquor")) == "liquid_ammonia" else ["works.ammonium_sulfate.note_heat"]
	elif kind == "ammonia_works":
		notes = ["works.ammonia.note_nitrogen", "works.ammonia.note_vessel"]
		# HP1f-1.1: coal gas takes its nitrogen from the producer gas.
		if str((works.get("ammonia_works", {}) as Dictionary).get("source", "")) == "coal": notes = ["works.ammonia.note_vessel"]
		# HP1f-2.1: nitrogen from the air separation is not burnt hydrogen.
		if str((works.get("ammonia_works", {}) as Dictionary).get("nitrogen_source", "")) == "air_separation": notes = ["works.ammonia.note_vessel"]
	elif kind == "refinery": notes = ["works.refinery.note_stock_fire", "works.petroleum.note_fire", "works.petroleum.note_provisional"]
	elif kind == "powder_magazine": notes = ["works.powder_magazine.note_trade", "works.powder_magazine.note_probability"]
	elif kind == "shale_retort_works": notes = ["works.petroleum.note_provisional"]
	elif kind in DYESTUFF_KINDS: notes = DYESTUFF_NOTES[kind]
	elif kind in CELLULOSE_KINDS: notes = CELLULOSE_NOTES[kind]
	elif kind == "rubber_works": notes = RUBBER_NOTES.duplicate()
	elif kind == "nitric_works":
		notes = ["works.nitric.note_toxic"]
		if str((works.get("nitric_works", {}) as Dictionary).get("method", "")) == "retort": notes.append("works.nitric.note_leak")
	elif kind == "coke_ovens" and bool(works.get("has_scrubber", false)): notes = ["works.note.simplified", "works.ovens.scrubber_note"]
	elif kind == "soap_works":
		# FAT1e: where the spent lye's glycerin goes.
		var recovered: bool = works.get("soapworks", {}).get("recovery") is Dictionary
		notes = ["works.soap.note_heat", "works.glycerin.note_recovered" if recovered else "works.soap.note_glycerin", "works.soap.note_caustic"]
	elif kind == "lead_reverberatory_works": notes = ["works.lead.note_silver", "works.lead.note_heat_reverberatory"]
	elif kind == "lead_blast_furnace_works": notes = ["works.lead.note_silver", "works.lead.note_heat_blast", "works.lead.note_slag"]
	elif kind == "copper_smelter_works": notes = ["works.copper.note_smelter_gas", "works.copper.note_heat"]
	elif kind == "electrolytic_refinery": notes = ["works.copper.note_slime"]
	elif kind == SILVER_KIND:
		notes = ["works.silver.note_poor_lead", "works.silver.note_litharge_price", "works.silver.note_slime"]
		if float(works.get("silver_refinery", {}).get("settings", {}).get("parkes_zinc_per_lead", 0.0)) > 0.0:
			notes[0] = "works.silver.note_parkes_zinc"
	elif kind == "power_house": notes = ["works.power.note"]
	elif kind == "chlor_alkali_works": notes = ["works.elec.note_hydrogen", "works.elec.note_voltage"]
	for index in notes.size():
		var simplified := View.label(str(TranslationServer.translate(str(notes[index]))), "MutedLabel", true)
		simplified.name = ("WorksNote_%d" % id) + ("" if index == 0 else "_%d" % index)
		details.add_child(simplified)
	if int(notice.get("id", -1)) == id and not str(notice.get("text", "")).is_empty():
		var said := View.label(str(notice.text), "MutedLabel", true)
		said.name = "WorksNotice_%d" % id
		details.add_child(said)


## MET1d-2: a furnace's fuel, limestone and blast (「変更する」 from the next
## day), and 「熱風炉をつける」 while it has none.
static func add_furnace_settings(details: VBoxContainer, works: Dictionary, read: Dictionary, region: int) -> void:
	var id := int(works.works_id)
	var state: Dictionary = works.get("furnace", {})
	var limits: Dictionary = read.get("furnace_limits", {})
	var ambient := float(state.get("ambient_c", read.get("ambient_c", 0.0)))
	var inputs := furnace_inputs(details, "WorksFurnace_%d" % id, limits, ambient, false)
	View.choose(inputs.fuel, str(state.get("fuel", "coke")))
	(inputs.limestone as SpinBox).set_value_no_signal(float(state.get("limestone_t_per_t", LIMESTONE_DEFAULT)))
	var stove := bool(state.get("stove", false))
	show_blast(inputs, stove, ambient, limits, state.get("blast_c"))
	var apply := View.button(details, str(TranslationServer.translate("mine.rate.apply")), func():
		_command("set_furnace_in", [id, str(View.value(inputs.fuel)), (inputs.limestone as SpinBox).value, roundi((inputs.blast as SpinBox).value) if stove else -1], region, func(_done: Dictionary): return str(TranslationServer.translate("works.result.rate_changed"))))
	apply.name = "WorksFurnaceApply_%d" % id
	if not stove:
		var silver := int(state.get("stove_silver", 0))
		var add := View.button(details, str(TranslationServer.translate("works.furnace.stove_button")), func(): confirm_stove(details, id, silver, region))
		add.name = "WorksStove_%d" % id


## MET2S-2: a copper works' readings of its last day (and its settings, for the dry smelter and
## the electrolytic refinery).
static func copper_lines(kind: String, works: Dictionary, details: VBoxContainer, region: int) -> Array:
	var lines := []
	var last: Variant = works.get("last")
	var record_key: String = {"wet_copper_works": "wet_copper", "fire_refinery": "fire_refinery", "electrolytic_refinery": "electrolytic", "copper_smelter_works": "copper_smelter"}[kind]
	var record: Variant = (last as Dictionary).get(record_key) if last is Dictionary else null
	match kind:
		"wet_copper_works":
			if record is Dictionary:
				lines = [["WorksCuCement_%d", "works.copper.wet.cement", [tonnes(float(record.get("cement_t", 0.0))), "%.1f" % float(record.get("cement_copper_percent", 0.0))]],
					["WorksCuAcid_%d", "works.copper.wet.acid", [tonnes(float(record.get("acid_t", 0.0)))]],
					["WorksCuIron_%d", "works.copper.wet.iron", [tonnes(float(record.get("iron_t", 0.0)))]],
					["WorksCuRiver_%d", "works.copper.wet.river", [Bar.mass_number(float(record.get("copper_to_river_kg", 0.0)))]]]
		"fire_refinery":
			if record is Dictionary:
				lines = [["WorksCuAnode_%d", "works.copper.fire.anode", [tonnes(float(record.get("anode_t", 0.0)))]],
					["WorksCuSlag_%d", "works.copper.fire.slag", [tonnes(float(record.get("slag_t", 0.0))), Bar.mass_number(float(record.get("copper_in_slag_kg", 0.0)))]],
					["WorksCuCoal_%d", "works.copper.fire.coal", [tonnes(float(record.get("coal_t", 0.0)))]]]
		"electrolytic_refinery":
			add_copper_refinery_settings(details, works, region)
			if record is Dictionary:
				lines = [["WorksCuRefined_%d", "works.copper.elec.refined", [tonnes(float(record.get("refined_t", 0.0)))]],
					["WorksCuSlime_%d", "works.copper.elec.slime", [Bar.mass_number(float(record.get("slime_kg", 0.0)))]],
					["WorksCuBluestone_%d", "works.copper.elec.bluestone", [Bar.mass_number(float(record.get("bluestone_kg", 0.0)))]],
					["WorksCuKwh_%d", "works.copper.elec.kwh", [Bar.mass_number(float(record.get("kwh", 0.0)))]],
					["WorksCuVolts_%d", "works.copper.elec.volts", ["%.2f" % float(record.get("voltage_v", 0.0))]]]
				if float(record.get("blister_t", 0.0)) > 0.0:
					lines.append(["WorksCuBlister_%d", "works.copper.elec.blister", [tonnes(float(record.get("blister_t", 0.0)))]])
				if str(record.get("limit", "")) == "power":
					lines.append(["WorksCuPowerShort_%d", "works.copper.reason.power_short", [], "WarningLabel"])
		"copper_smelter_works":
			add_copper_smelter_settings(details, works, region)
			if record is Dictionary:
				lines = [["WorksCuBlisterOut_%d", "works.copper.smelter.blister", [tonnes(float(record.get("blister_t", 0.0)))]],
					["WorksCuMatte_%d", "works.copper.smelter.matte", [tonnes(float(record.get("matte_t", 0.0))), "%.1f" % float(record.get("matte_grade_percent", 0.0))]],
					["WorksCuSmelterSlag_%d", "works.copper.smelter.slag", [tonnes(float(record.get("slag_t", 0.0)))]],
					["WorksCuSmelterCoal_%d", "works.copper.smelter.coal", [tonnes(float(record.get("coal_t", 0.0)))]],
					["WorksCuSo2_%d", "works.copper.smelter.so2", ["%.3f" % float(record.get("so2_t", 0.0)), "%.3f" % float(record.get("so2_sent_t", 0.0)), "%.3f" % float(record.get("so2_air_t", 0.0))]],
					["WorksCuReverbGas_%d", "works.copper.gas.reverberatory", []]]
	return lines


## MET2S-2: 「陽極銅が足りないときは粗銅を買い入れる」 (from the next day).
static func add_copper_refinery_settings(details: VBoxContainer, works: Dictionary, region: int) -> void:
	var id := int(works.works_id)
	var state: Dictionary = works.get("electrolytic", {})
	var buy := CheckBox.new()
	buy.name = "WorksCuBuy_%d" % id
	buy.text = str(TranslationServer.translate("works.copper.buy_blister"))
	buy.set_pressed_no_signal(bool(state.get("buy_blister", false)))
	details.add_child(buy)
	var apply := View.button(details, str(TranslationServer.translate("mine.rate.apply")), func():
		_command("set_electrolytic_blister_purchase_in", [id, buy.button_pressed], region, func(_done: Dictionary): return str(TranslationServer.translate("works.result.rate_changed"))))
	apply.name = "WorksCuBuyApply_%d" % id


## MET2S-2: the dry smelter's 「鉄の融剤」, 「焙焼の空気」 and which gases go to the acid works
## (「変更する」 from the next day). The record's gas sentence stands under its switch.
static func add_copper_smelter_settings(details: VBoxContainer, works: Dictionary, region: int) -> void:
	var id := int(works.works_id)
	var state: Dictionary = works.get("copper_smelter", {})
	var prefix := "WorksCu_%d" % id
	var flux := labelled_option(details, "works.copper.iron_flux", prefix + "Flux", COPPER_FLUXES, COPPER_FLUX_KEYS)
	View.choose(flux, str(state.get("iron_flux", "iron_ore")))
	var mode := labelled_option(details, "works.copper.roast_air", prefix + "Air", COPPER_AIR_MODES, COPPER_AIR_KEYS)
	var air: Dictionary = state.get("roast_air", {"mode": "calculated"})
	View.choose(mode, str(air.get("mode", "calculated")))
	var ratio := value_row(details, "works.copper.air_ratio", prefix + "AirRatio", "%s", 0.0, 10.0, 0.01)
	ratio.set_value_no_signal(float(air.get("ratio", 0.5)))
	var show := func(): ratio.get_parent().get_parent().visible = str(View.value(mode)) == "fixed"
	mode.item_selected.connect(func(_index: int): show.call())
	show.call()
	var route: Dictionary = state.get("gas_route", {})
	var last: Variant = works.get("last")
	var record: Variant = (last as Dictionary).get("copper_smelter") if last is Dictionary else null
	var roaster := CheckBox.new()
	roaster.name = prefix + "Roaster"
	roaster.text = str(TranslationServer.translate("works.copper.gas_roaster"))
	roaster.set_pressed_no_signal(bool(route.get("roaster", false)))
	details.add_child(roaster)
	if record is Dictionary: copper_gas_line(details, prefix + "RoasterGas", str(record.get("roaster_gas", "")), float(record.get("roaster_so2_percent", 0.0)))
	var converter := CheckBox.new()
	converter.name = prefix + "Converter"
	converter.text = str(TranslationServer.translate("works.copper.gas_converter"))
	converter.set_pressed_no_signal(bool(route.get("converter", false)))
	details.add_child(converter)
	if record is Dictionary: copper_gas_line(details, prefix + "ConverterGas", str(record.get("converter_gas", "")), float(record.get("converter_so2_percent", 0.0)))
	var apply := View.button(details, str(TranslationServer.translate("mine.rate.apply")), func():
		_command("set_copper_smelter_in", [id, str(View.value(flux)), str(View.value(mode)), ratio.value, roaster.button_pressed, converter.button_pressed], region, func(_done: Dictionary): return str(TranslationServer.translate("works.result.rate_changed"))))
	apply.name = prefix + "Apply"


## The sentence of what became of a gas of the last day (nothing for a gas not sent that was
## not lean either).
static func copper_gas_line(details: VBoxContainer, node_name: String, fate: String, so2_percent: float) -> void:
	var text := ""
	if fate == "too_lean": text = str(TranslationServer.translate("works.copper.gas.too_lean")) % ("%.1f" % so2_percent)
	elif COPPER_GAS_KEYS.has(fate): text = str(TranslationServer.translate(COPPER_GAS_KEYS[fate]))
	if text.is_empty(): return
	var line := View.label(text, "MutedLabel", true)
	line.name = node_name
	details.add_child(line)


## MET2S-2 「範囲の外」: the slag that would have been made.
static func copper_slag_reason(item: Dictionary) -> String:
	var state: Variant = item.get("copper_smelter")
	var checks: Variant = (state as Dictionary).get("last_slag", []) if state is Dictionary else []
	return str(TranslationServer.translate("works.copper.reason.slag_out_of_range")) % [lead_slag_numbers(checks, "SiO2"), lead_slag_numbers(checks, "FeO"), lead_slag_numbers(checks, "CaO")]


## MET3S-2: the silver refinery's settings (「変更する」 from the next day) and the readings of
## its last day: the silver bullion, the litharge, the poor lead, the coal and the acid. The raw
## lead's silver is not told before the player's own assay.
static func silver_lines(works: Dictionary, read: Dictionary, details: VBoxContainer, region: int) -> Array:
	var id := int(works.works_id)
	var state: Dictionary = works.get("silver_refinery", {}).get("settings", {})
	var prefix := "WorksSilver_%d" % id
	var set_zinc := float(state.get("parkes_zinc_per_lead", 0.0))
	details.add_child(View.label(str(TranslationServer.translate("works.silver.route")), "NoteLabel"))
	var route := OptionButton.new()
	route.name = prefix + "Route"
	for code: String in SILVER_ROUTES: View.add_option(route, str(TranslationServer.translate(SILVER_ROUTE_KEYS[code])), code)
	View.choose(route, "parkes" if set_zinc > 0.0 else "pattinson")
	details.add_child(route)
	var zinc := value_row(details, "works.silver.zinc_per_lead", prefix + "Zinc", "%s", 1.0, 45.0, 1.0)
	zinc.set_value_no_signal(set_zinc * 1000.0 if set_zinc > 0.0 else PARKES_ZINC_DEFAULT_KG)
	var steps := value_row(details, "works.silver.steps", prefix + "Steps", "%d", 0.0, 15.0, 1.0)
	steps.rounded = true
	steps.set_value_no_signal(float(state.get("pattinson_steps", 8)))
	var share := value_row(details, "works.silver.crystal_share", prefix + "Share", "%d", 30.0, 80.0, 1.0)
	share.set_value_no_signal(roundf(float(state.get("crystal_share", 2.0 / 3.0)) * 100.0))
	# MET4S: each route shows its own inputs.
	var route_rows := func(_index: int = 0):
		var parkes := str(View.value(route)) == "parkes"
		(zinc.get_parent().get_parent() as Control).visible = parkes
		(steps.get_parent().get_parent() as Control).visible = not parkes
		(share.get_parent().get_parent() as Control).visible = not parkes
	route.item_selected.connect(route_rows)
	route_rows.call()
	var cupel := CheckBox.new()
	cupel.name = prefix + "Cupel"
	cupel.text = str(TranslationServer.translate("works.silver.cupel"))
	cupel.set_pressed_no_signal(bool(state.get("cupel", true)))
	details.add_child(cupel)
	var reduce := CheckBox.new()
	reduce.name = prefix + "Reduce"
	reduce.text = str(TranslationServer.translate("works.silver.reduce_litharge"))
	reduce.set_pressed_no_signal(bool(state.get("reduce_litharge", false)))
	details.add_child(reduce)
	var slime := value_row(details, "works.silver.slime_share", prefix + "Slime", "%d", 0.0, 1000.0, 1.0)
	slime.set_value_no_signal(roundf(float(state.get("slime_per_kg_rich_lead", 0.0)) * 100.0))
	details.add_child(View.label(str(TranslationServer.translate("works.silver.boil_slime")), "MutedLabel", true))
	var apply := View.button(details, str(TranslationServer.translate("mine.rate.apply")), func():
		var per_lead := zinc.value / 1000.0 if str(View.value(route)) == "parkes" else 0.0
		var changed := func(_done: Dictionary): return str(TranslationServer.translate("works.result.rate_changed"))
		# The other settings keep the route, so the route is set last.
		if _command("set_silver_refinery_in", [id, int(steps.value), share.value / 100.0, cupel.button_pressed, reduce.button_pressed, slime.value / 100.0], region, changed).get("ok", false):
			_command("set_silver_desilvering_in", [id, per_lead], region, changed))
	apply.name = prefix + "Apply"
	var last: Variant = works.get("last")
	var record: Variant = (last as Dictionary).get("silver_refinery") if last is Dictionary else null
	var lines := []
	if not record is Dictionary: return lines
	lines = [["WorksSilverRaw_%d", "works.silver.raw_silver", []],
		["WorksSilverBullion_%d", "works.silver.bullion", [Bar.mass_number(float(record.get("bullion_kg", 0.0)))]],
		["WorksSilverLitharge_%d", "works.silver.litharge", [tonnes(float(record.get("litharge_t", 0.0)))]],
		["WorksSilverPoor_%d", "works.silver.poor_lead", [tonnes(float(record.get("poor_lead_t", 0.0)))]],
		["WorksSilverCoal_%d", "works.silver.coal", [tonnes(float(record.get("coal_t", 0.0)))]]]
	# MET4S: the Parkes route's day.
	if record.get("parkes") is Dictionary:
		var parkes: Dictionary = record.parkes
		for row: Array in PARKES_ROWS:
			lines.append(["WorksParkes" + str(row[0]) + "_%d", str(row[1]), [Bar.mass_number(float(parkes.get(str(row[2]), 0.0)))]])
	if float(record.get("acid_kg", 0.0)) > 0.0:
		lines.append(["WorksSilverAcid_%d", "works.silver.acid", [Bar.mass_number(float(record.get("acid_kg", 0.0)))]])
	if record.get("limit_step") != null:
		lines.append(["WorksSilverLimit_%d", "works.silver.reason.limit", [], "WarningLabel"])
	if float(state.get("slime_per_kg_rich_lead", 0.0)) > 0.0 and float(record.get("slime_kg", 0.0)) <= 0.0:
		var slime_held := 0.0
		for entry: Variant in read.get("store", []):
			if str((entry as Dictionary).get("item", "")) == "anode_slime": slime_held += float((entry as Dictionary).get("kg", 0.0))
		lines.append(["WorksSilverNoAcid_%d", "works.silver.reason.no_acid" if slime_held > 0.0 else "works.silver.reason.no_slime", [], "MutedLabel"])
	return lines


## MET4S: the readings of a zinc smelter's last day.
static func zinc_lines(last: Variant) -> Array:
	var record: Variant = (last as Dictionary).get("zinc_smelter") if last is Dictionary else null
	if not record is Dictionary: return []
	var kg := func(field: String) -> String: return Bar.mass_number(float((record as Dictionary).get(field, 0.0)))
	return [["WorksZincOre_%d", "works.zinc.ore", [kg.call("ore_kg")]],
		["WorksZincSpelter_%d", "works.zinc.spelter", [kg.call("spelter_kg")]],
		["WorksZincPowder_%d", "works.zinc.blue_powder", [kg.call("blue_powder_kg")]],
		["WorksZincResidue_%d", "works.zinc.residue", [kg.call("residue_kg"), kg.call("residue_zinc_kg")]],
		["WorksZincRoastCoal_%d", "works.zinc.roasting_coal", [kg.call("roasting_coal_kg")]],
		["WorksZincReduceCoal_%d", "works.zinc.reducing_coal", [kg.call("reducing_coal_kg")]],
		["WorksZincHeatCoal_%d", "works.zinc.heating_coal", [kg.call("heating_coal_kg")]],
		["WorksZincSo2_%d", "works.zinc.so2", [kg.call("so2_kg")]],
		["WorksZincCo_%d", "works.zinc.co", [kg.call("co_kg")]],
		["WorksZincFume_%d", "works.zinc.fume", [kg.call("fume_kg")]],
		["WorksZincRecovery_%d", "works.zinc.recovery", ["%.1f" % (float(record.get("recovery", 0.0)) * 100.0)]]]


## MET5S: the readings of the last day of a tin smelter, a bronze foundry, a tinplate works or a
## mercury works (and the mercury works' vermilion share, 「変更する」 from the next day). A
## product's composition is not told here; the player's own assay tells it.
static func tin_lines(kind: String, works: Dictionary, last: Variant, details: VBoxContainer, region: int) -> Array:
	if kind == "mercury_works": add_mercury_settings(details, works, region)
	if kind == "silver_patio_works": add_silver_patio_settings(details, works, region)
	var id := "tin_smelter" if kind == "tin_smelter_works" else ("bronze_foundry" if kind == "bronze_foundry" else ("tinplate" if kind == "tinplate_works" else ("silver_patio" if kind == "silver_patio_works" else "mercury")))
	var record: Variant = (last as Dictionary).get(id) if last is Dictionary else null
	if not record is Dictionary: return []
	var kg := func(field: String) -> String: return Bar.mass_number(float((record as Dictionary).get(field, 0.0)))
	match kind:
		"tin_smelter_works":
			return [["WorksTinOre_%d", "works.zinc.ore", [kg.call("ore_kg")]],
				["WorksTinConcentrate_%d", "works.tin.concentrate", [kg.call("concentrate_kg")]],
				["WorksTinTailings_%d", "works.tin.tailings", [kg.call("tailings_kg")]],
				["WorksTinTin_%d", "works.tin.tin", [kg.call("tin_kg")]],
				["WorksTinDross_%d", "works.tin.dross", [kg.call("dross_kg")]],
				["WorksTinSlag_%d", "works.tin.slag", [kg.call("slag_kg")]],
				["WorksTinScrap_%d", "works.tin.scrap", [kg.call("scrap_iron_kg")]],
				["WorksTinLime_%d", "works.tin.lime", [kg.call("lime_kg")]],
				["WorksTinReduceCoal_%d", "works.zinc.reducing_coal", [kg.call("reducing_coal_kg")]],
				["WorksTinHeatCoal_%d", "works.zinc.heating_coal", [kg.call("heating_coal_kg")]],
				["WorksTinArsenic_%d", "works.tin.arsenic_fume", [kg.call("arsenic_fume_kg")]],
				["WorksTinSo2_%d", "works.zinc.so2", [kg.call("so2_kg")]],
				["WorksTinCo_%d", "works.zinc.co", [kg.call("co_kg")]]]
		"bronze_foundry":
			var copper := float((record as Dictionary).get("copper_own_kg", 0.0)) + float((record as Dictionary).get("copper_bought_kg", 0.0))
			return [["WorksBronzeTin_%d", "works.tin.tin", [kg.call("tin_kg")]],
				["WorksBronzeCopper_%d", "works.tin.copper", [Bar.mass_number(copper)]],
				["WorksBronzeBronze_%d", "works.tin.bronze", [kg.call("bronze_kg")]],
				["WorksBronzeSkimmings_%d", "works.tin.skimmings", [kg.call("skimmings_kg")]],
				["WorksBronzeCoal_%d", "works.tin.coal", [kg.call("coal_kg")]]]
		"tinplate_works":
			return [["WorksPlateBlack_%d", "works.tin.black_plate", [kg.call("plate_kg")]],
				["WorksPlateTin_%d", "works.tin.tin", [kg.call("tin_kg")]],
				["WorksPlateTinplate_%d", "works.tin.tinplate", [kg.call("tinplate_kg")]],
				["WorksPlateLiquor_%d", "works.tin.liquor", [kg.call("liquor_kg")]],
				["WorksPlateCoal_%d", "works.tin.coal", [kg.call("coal_kg")]]]
	if kind == "silver_patio_works":
		var heaps := int((record as Dictionary).get("tortas_working", 0))
		return [["WorksPatioOre_%d", "works.zinc.ore", [kg.call("ore_kg")]],
			["WorksPatioHeaps_%d", "works.silver_patio.heaps", ["%d" % heaps]],
			["WorksPatioSilver_%d", "works.silver_patio.silver", [kg.call("silver_kg")]],
			["WorksPatioMercury_%d", "works.tin.mercury", [kg.call("quicksilver_kg")]],
			["WorksPatioVapour_%d", "works.tin.mercury_vapour", [kg.call("mercury_to_air_kg")]],
			["WorksPatioLand_%d", "works.tin.mercury_land", [kg.call("mercury_to_land_kg")]],
			["WorksPatioTailings_%d", "works.tin.tailings", [kg.call("tailings_kg")]],
			["WorksPatioCoal_%d", "works.tin.coal", [kg.call("coal_kg")]],
			["WorksPatioRecovery_%d", "works.zinc.recovery", ["%.1f" % (float((record as Dictionary).get("recovery", 0.0)) * 100.0)]]]
	var sulfur := float((record as Dictionary).get("sulfur_own_kg", 0.0)) + float((record as Dictionary).get("sulfur_bought_kg", 0.0))
	return [["WorksHgOre_%d", "works.zinc.ore", [kg.call("ore_kg")]],
		["WorksHgMercury_%d", "works.tin.mercury", [kg.call("quicksilver_kg")]],
		["WorksHgVermilion_%d", "works.tin.vermilion", [kg.call("vermilion_kg")]],
		["WorksHgVapour_%d", "works.tin.mercury_vapour", [kg.call("mercury_to_air_kg")]],
		["WorksHgLand_%d", "works.tin.mercury_land", [kg.call("mercury_to_land_kg")]],
		["WorksHgResidue_%d", "works.tin.burnt_ore", [kg.call("residue_kg")]],
		["WorksHgSulfur_%d", "works.tin.sulfur", [Bar.mass_number(sulfur)]],
		["WorksHgCoal_%d", "works.tin.coal", [kg.call("coal_kg")]],
		["WorksHgSo2_%d", "works.zinc.so2", [kg.call("so2_kg")]]]


## MET5S: a mercury works' share of its mercury made into vermilion (percent, 「変更する」 from
## the next day).
static func add_mercury_settings(details: VBoxContainer, works: Dictionary, region: int) -> void:
	var id := int(works.works_id)
	var share := value_row(details, "works.mercury.vermilion_share", "WorksMercury_%dShare" % id, "%d", 0.0, 100.0, 1.0)
	share.rounded = true
	var state: Dictionary = works.get("mercury", {})
	share.set_value_no_signal(roundf(float(state.get("vermilion_share", 0.0)) * 100.0))
	var apply := View.button(details, str(TranslationServer.translate("mine.rate.apply")), func():
		var changed := func(_done: Dictionary): return str(TranslationServer.translate("works.result.rate_changed"))
		_command("set_mercury_works_in", [id, share.value / 100.0], region, changed))
	apply.name = "WorksMercury_%dApply" % id


## MET6S: a silver patio works' days a heap is worked, its salt, blue vitriol and quicksilver
## (「変更する」 from the next heap).
static func add_silver_patio_settings(details: VBoxContainer, works: Dictionary, region: int) -> void:
	var id := int(works.works_id)
	var state: Dictionary = works.get("silver_patio", {})
	var days := value_row(details, "works.silver_patio.days", "WorksPatio_%dDays" % id, "%d", 1.0, 90.0, 1.0)
	days.rounded = true
	days.set_value_no_signal(float(state.get("days", 28)))
	var salt := value_row(details, "works.silver_patio.salt", "WorksPatio_%dSalt" % id, "%s", 0.5, 10.0, 0.1)
	salt.set_value_no_signal(snappedf(float(state.get("salt_percent", 4.0)), 0.1))
	var vitriol := value_row(details, "works.silver_patio.vitriol", "WorksPatio_%dVitriol" % id, "%s", 0.0, 1.0, 0.01)
	vitriol.set_value_no_signal(snappedf(float(state.get("vitriol_percent", 0.2)), 0.01))
	var mercury := value_row(details, "works.silver_patio.mercury", "WorksPatio_%dMercury" % id, "%s", 1.0, 20.0, 0.5)
	mercury.set_value_no_signal(snappedf(float(state.get("mercury_per_silver", 7.0)), 0.5))
	var apply := View.button(details, str(TranslationServer.translate("mine.rate.apply")), func():
		var changed := func(_done: Dictionary): return str(TranslationServer.translate("works.result.rate_changed"))
		_command("set_silver_patio_in", [id, int(days.value), salt.value, vitriol.value, mercury.value], region, changed))
	apply.name = "WorksPatio_%dApply" % id


## MET3S: a slag oxide's percent of the last slag examined ("SiO2", "FeO",
## "CaO"), as the text shows it.
static func lead_slag_numbers(checks: Variant, oxide: String) -> String:
	if checks is Array:
		for check: Variant in checks:
			if check is Dictionary and str(check.get("oxide", "")) == oxide:
				return "%.1f" % float(check.get("percent", 0.0))
	return "—"


## MET3S 「範囲の外」: the slag that would have been made.
static func lead_slag_reason(item: Dictionary) -> String:
	var state: Variant = item.get("lead_blast")
	var checks: Variant = (state as Dictionary).get("last_slag", []) if state is Dictionary else []
	return str(TranslationServer.translate("works.reason.slag_out_of_range")) % [lead_slag_numbers(checks, "SiO2"), lead_slag_numbers(checks, "FeO"), lead_slag_numbers(checks, "CaO")]


## MET3S: a lead blast furnace's 「鉄の融剤」 and 「融剤の比」 (「変更する」 from
## the next day); the ratios are the player's only in the 「自分で決める」 mode.
static func add_lead_blast_settings(details: VBoxContainer, works: Dictionary, region: int) -> void:
	var id := int(works.works_id)
	var state: Dictionary = works.get("lead_blast", {})
	var prefix := "WorksLead_%d" % id
	var flux := labelled_option(details, "works.lead.iron_flux", prefix + "Flux", LEAD_FLUXES, LEAD_FLUX_KEYS)
	View.choose(flux, str(state.get("iron_flux", "iron_ore")))
	var mode := labelled_option(details, "works.lead.ratios", prefix + "Mode", LEAD_MODES, LEAD_MODE_KEYS)
	var ratios: Dictionary = state.get("ratios", {"mode": "calculated"})
	View.choose(mode, str(ratios.get("mode", "calculated")))
	var iron := value_row(details, "works.lead.ratio_iron", prefix + "RatioIron", "%s", 0.0, 10.0, 0.01)
	var lime := value_row(details, "works.lead.ratio_limestone", prefix + "RatioLimestone", "%s", 0.0, 10.0, 0.01)
	iron.set_value_no_signal(float(ratios.get("iron_flux", 0.3)))
	lime.set_value_no_signal(float(ratios.get("limestone", 0.2)))
	var show := func():
		var fixed := str(View.value(mode)) == "fixed"
		iron.get_parent().get_parent().visible = fixed
		lime.get_parent().get_parent().visible = fixed
	mode.item_selected.connect(func(_index: int): show.call())
	show.call()
	var apply := View.button(details, str(TranslationServer.translate("mine.rate.apply")), func():
		_command("set_lead_blast_flux_in", [id, str(View.value(flux)), str(View.value(mode)), iron.value, lime.value], region, func(_done: Dictionary): return str(TranslationServer.translate("works.result.rate_changed"))))
	apply.name = prefix + "Apply"


## CER1d: a glassworks' batch and fuel or a lime kiln's fuel (「変更する」
## from the next day), and 「蓄熱式の窯にする（建設費 %s 銀）」 while the
## glassworks melts in its crucible furnace.
static func add_kiln_settings(details: VBoxContainer, works: Dictionary, read: Dictionary, region: int) -> void:
	var id := int(works.works_id)
	var glass_works := str(works.kind) == "glassworks"
	var state: Dictionary = works.get("glassworks", {})
	var batch: Dictionary = state.get("batch", {})
	var inputs := kiln_inputs(details, "WorksKiln_%d" % id, glass_works, float(read.get("max_part_t_per_t", 2.0)))
	for entry: Array in BATCH_PARTS:
		var part: Variant = (inputs.parts as Dictionary).get(str(entry[0]))
		if part is SpinBox: (part as SpinBox).set_value_no_signal(float(batch.get(str(entry[0]) + "_t_per_t", entry[2])))
	View.choose(inputs.fuel, str(batch.get("fuel", "coal")) if glass_works else str(works.get("lime_fuel", "coal")))
	var apply := View.button(details, str(TranslationServer.translate("mine.rate.apply")), func():
		var method := "set_glassworks_in" if glass_works else "set_lime_kiln_fuel_in"
		_command(method, [id] + kiln_args(inputs), region, func(_done: Dictionary): return str(TranslationServer.translate("works.result.rate_changed"))))
	apply.name = "WorksKilnApply_%d" % id
	if glass_works and str(state.get("furnace", "")) == "crucible":
		var silver := int(state.get("regenerative_silver", 0))
		var rebuild := View.button(details, str(TranslationServer.translate("works.glass.regenerative_button")) % Bar.grouped(str(silver)), func(): confirm_regenerative(details, id, silver, region))
		rebuild.name = "WorksRegenerative_%d" % id


## GEO1d-5: a porcelain kiln's body, firing and fuel (「変更する」 from the next day).
static func add_porcelain_settings(details: VBoxContainer, works: Dictionary, read: Dictionary, region: int) -> void:
	var id := int(works.works_id)
	var state: Dictionary = works.get("porcelain", {})
	var body: Dictionary = state.get("body", {})
	var inputs := porcelain_inputs(details, "WorksPorcelain_%d" % id, state.get("range", {}))
	for entry: Array in PORCELAIN_PARTS:
		(inputs.parts[str(entry[0])] as SpinBox).set_value_no_signal(float(body.get(str(entry[0]) + "_t_per_t", entry[2])))
	(inputs.kiln_c as SpinBox).set_value_no_signal(float(body.get("kiln_c", 1300)))
	(inputs.hold as SpinBox).set_value_no_signal(float(body.get("hold_hours", 8)))
	View.choose(inputs.fuel, str(body.get("fuel", "coal")))
	var apply := View.button(details, str(TranslationServer.translate("mine.rate.apply")), func():
		_command("set_porcelain_kiln_in", [id] + porcelain_args(inputs), region, func(_done: Dictionary): return str(TranslationServer.translate("works.result.rate_changed"))))
	apply.name = "WorksPorcelainApply_%d" % id


## GEO1d-5: the name of a porcelain ware's grade (by its water absorption).
static func porcelain_grade_name(grade: String) -> String:
	return str(TranslationServer.translate(PORCELAIN_GRADE_KEYS[grade])) if PORCELAIN_GRADE_KEYS.has(grade) else "—"


## ACID2d-1: the superphosphate works' feed (phosphate_rock / bone_ash) and curing days.
static func add_superphosphate_settings(details: VBoxContainer, works: Dictionary, read: Dictionary, region: int) -> void:
	var id := int(works.works_id)
	var state: Dictionary = works.get("superphosphate", {})
	var limits: Dictionary = read.get("superphosphate_limits", {})
	var inputs := superphosphate_inputs(details, "WorksSuperphosphate_%d" % id, limits)
	View.choose(inputs.feed, str(state.get("feed", "phosphate_rock")))
	(inputs.days as SpinBox).set_value_no_signal(float(state.get("curing_days", limits.get("default_curing_days", 14))))
	var apply := View.button(details, str(TranslationServer.translate("mine.rate.apply")), func():
		_command("set_superphosphate_works_in", [id] + superphosphate_args(inputs), region, func(_done: Dictionary): return str(TranslationServer.translate("works.result.rate_changed"))))
	apply.name = "WorksSuperphosphateApply_%d" % id


## ELEC2d: a power house's fuel (steam engines; from the next day) and its
## engine's name.
static func add_power_settings(details: VBoxContainer, works: Dictionary, region: int) -> void:
	var id := int(works.works_id)
	var state: Dictionary = works.get("power_house", {})
	var engine := str(state.get("engine", ""))
	var name_line := View.label("%s · %s" % [engine_name(engine), str(TranslationServer.translate("works.power.rating")) % str(int(state.get("rated_kw", 0)))], "MonoLabel", true)
	name_line.name = "WorksPowerEngine_%d" % id
	details.add_child(name_line)
	if engine == "water_wheel": return
	var fuel := fuel_option(details, "WorksPowerFuel_%d" % id, str(state.get("fuel", "coal")))
	var apply := View.button(details, str(TranslationServer.translate("mine.rate.apply")), func():
		_command("set_power_house_fuel_in", [id, str(View.value(fuel))], region, func(_done: Dictionary): return str(TranslationServer.translate("works.result.rate_changed"))))
	apply.name = "WorksPowerApply_%d" % id


## The rows of a power house's last day.
static func power_lines(works: Dictionary) -> Array:
	var last: Variant = works.get("last")
	var p: Variant = (last as Dictionary).get("power") if last is Dictionary else null
	if not p is Dictionary: return []
	var state: Dictionary = works.get("power_house", {})
	var wheel := str(state.get("engine", "")) == "water_wheel"
	var lines: Array = [["WorksPowerDc_%d", "works.power.dc_line", ["%.1f" % float(p.kw), str(int(p.rated_kw))]]]
	if wheel:
		lines.append(["WorksPowerHead_%d", "works.power.head_line", ["%.1f" % float(p.head_m), "%.3f" % float(p.flow_m3_s)]])
		return lines
	var per: Variant = p.get("fuel_kg_per_kwh")
	lines.append(["WorksPowerFuelLine_%d", "works.power.fuel_line", [tonnes(float(p.fuel_t)), "%.2f" % float(per) if per != null else "—"]])
	lines.append(["WorksPowerWater_%d", "works.power.water_line", [tonnes(float(p.water_t))]])
	if p.get("exhaust_gj") != null:
		lines.append(["WorksPowerExhaust_%d", "works.power.exhaust_line", ["%.1f" % float(p.exhaust_gj)]])
	return lines


## ELEC2d: the cells' draw-off strength and finishing (from the next day),
## the chamber (fitted once, with its floor) and 「陽極を取り替える」.
static func add_cell_settings(details: VBoxContainer, works: Dictionary, read: Dictionary, region: int) -> void:
	var id := int(works.works_id)
	var state: Dictionary = works.get("chlor_alkali", {})
	var limits: Dictionary = read.get("elec_limits", {})
	var form_line := View.label("%s · %s %s" % [str(TranslationServer.translate("works.elec.cells")) % int(state.get("cells", 0)), str(TranslationServer.translate("works.elec.anode")), str(TranslationServer.translate(ANODE_KEYS.get(str(state.get("anode", "")), "works.elec.anode.magnetite")))], "MonoLabel", true)
	form_line.name = "WorksCellsForm_%d" % id
	details.add_child(form_line)
	var draw := value_row(details, "works.elec.draw", "WorksCellsDraw_%d" % id, "%s", float(limits.get("min_draw", 1.0)), float(limits.get("max_draw", 2.0)), 0.05)
	draw.set_value_no_signal(float(state.get("draw_mol_per_l", 1.5)))
	var finish := labelled_option(details, "works.elec.finish", "WorksCellsFinish_%d" % id, FINISHES, FINISH_KEYS)
	View.choose(finish, str(state.get("finish", "liquor")))
	var apply := View.button(details, str(TranslationServer.translate("mine.rate.apply")), func():
		_command("set_chlor_alkali_in", [id, draw.value, str(View.value(finish))], region, func(_done: Dictionary): return str(TranslationServer.translate("works.result.rate_changed"))))
	apply.name = "WorksCellsApply_%d" % id
	var floor_m2: Variant = state.get("chamber_floor_m2")
	if floor_m2 == null:
		var floor_input := value_row(details, "works.chamber.floor", "WorksChamberFloor_%d" % id, "%s", 1.0, float(state.get("max_floor_m2", 20000)), 1.0)
		floor_input.rounded = true
		floor_input.set_value_no_signal(float(state.get("suggested_floor_m2", 1)))
		var per_m2 := int(state.get("chamber_silver_per_m2", 0))
		var attach := View.button(details, str(TranslationServer.translate("works.chamber.attach_button")) % Bar.grouped(str(per_m2 * roundi(floor_input.value))), func(): confirm_chamber(details, id, roundi(floor_input.value), per_m2 * roundi(floor_input.value), region))
		attach.name = "WorksAddChamber_%d" % id
		floor_input.value_changed.connect(func(value: float): attach.text = str(TranslationServer.translate("works.chamber.attach_button")) % Bar.grouped(str(per_m2 * roundi(value))))
	else:
		var floor_line := View.label(str(TranslationServer.translate("works.chamber.floor")) % Bar.grouped(str(int(floor_m2))), "MonoLabel", true)
		floor_line.name = "WorksChamber_%d" % id
		details.add_child(floor_line)
	var silver := int(state.get("replace_silver", 0))
	var replace := View.button(details, str(TranslationServer.translate("works.elec.replace_button")) % Bar.grouped(str(silver)), func(): _command("replace_anodes_in", [id], region, func(done: Dictionary): return str(TranslationServer.translate("works.elec.replaced")) % Bar.grouped(str(int(done.get("silver", 0))))))
	replace.name = "WorksReplaceAnodes_%d" % id
	replace.disabled = bool(state.get("anodes_new", true))


## The rows of the cells' last day and the anodes left.
static func cell_lines(works: Dictionary) -> Array:
	var state: Dictionary = works.get("chlor_alkali", {})
	var last: Variant = works.get("last")
	var c: Variant = (last as Dictionary).get("chlor_alkali") if last is Dictionary else null
	var lines: Array = []
	if c is Dictionary:
		var per: Variant = c.get("dc_mwh_per_t")
		lines = [["WorksCellsNaoh_%d", "works.elec.naoh_line", [tonnes(float(c.naoh_t))]],
			["WorksCellsBleach_%d", "works.elec.bleach_line", [tonnes(float(c.bleach_t))]],
			["WorksCellsSalt_%d", "works.elec.salt_line", [tonnes(float(c.salt_t))]],
			["WorksCellsDc_%d", "works.elec.dc_line", [Bar.grouped("%d" % roundi(float(c.dc_kwh))), "%.2f" % float(per) if per != null else "—"]],
			["WorksCellsEfficiency_%d", "works.elec.efficiency_line", ["%.1f" % float(c.current_efficiency_percent)]],
			["WorksCellsHours_%d", "works.elec.hours_line", ["%.1f" % float(c.hours)]]]
	lines.append(["WorksCellsAnodeLeft_%d", "works.elec.anode_line", ["%d" % floori(float(state.get("anode_left_percent", 100.0)))]])
	if c is Dictionary:
		lines.append(["WorksChamberChlorine_%d", "works.chamber.chlorine_line", [tonnes(float(c.chlorine_t))]])
		lines.append(["WorksChamberLime_%d", "works.chamber.quicklime_line", [tonnes(float(c.quicklime_t))]])
	return lines


## 「さらし粉の室を付けます。建設費 %s 銀。よろしいですか？」, then
## 「さらし粉の室を付けました（%s 銀）。」.
static func confirm_chamber(parent: Node, id: int, floor_m2: int, silver: int, region: int) -> ConfirmationDialog:
	var dialog := ConfirmationDialog.new()
	dialog.name = "WorksChamberConfirmation"
	dialog.title = str(TranslationServer.translate("works.name.chlor_alkali_works"))
	dialog.dialog_autowrap = true
	dialog.max_size = Vector2i(760, 480)
	dialog.dialog_text = str(TranslationServer.translate("works.chamber.confirm")) % Bar.grouped(str(silver))
	dialog.get_ok_button().text = str(TranslationServer.translate("works.chamber.ok"))
	dialog.get_cancel_button().text = str(TranslationServer.translate("mine.panel.cancel"))
	View.style_dialog(dialog, preload("res://themes/instrument.tres"))
	dialog.confirmed.connect(func():
		dialog.queue_free()
		_command("add_bleach_chamber_in", [id, floor_m2], region, func(done: Dictionary): return str(TranslationServer.translate("works.chamber.attached")) % Bar.grouped(str(int(done.get("silver", silver))))))
	dialog.canceled.connect(dialog.queue_free)
	parent.add_child(dialog)
	dialog.popup_centered(Vector2i(520, 160))
	return dialog


## ACID2d-2: helper to read an item's kg from `works_in`'s store array.
static func _store_item_kg(read: Dictionary, item_code: String) -> float:
	for entry: Dictionary in read.get("store", []):
		if str(entry.get("item", "")) == item_code:
			return float(entry.get("kg", 0.0))
	return 0.0


## ACID2d-2: ammonium sulfate works fuel setting (`coal`/`charcoal`/`wood`)
## and HP1d feed.
static func add_ammonium_sulfate_settings(details: VBoxContainer, works: Dictionary, region: int) -> void:
	var id := int(works.works_id)
	var state: Dictionary = works.get("ammonium_sulfate", {})
	var inputs := ammonium_sulfate_inputs(details, "WorksAs_%d" % id)
	View.choose(inputs.fuel, str(state.get("fuel", "coal")))
	View.choose(inputs.feed, str(state.get("feed", "liquor")))
	(inputs.fuel_box as Control).visible = str(View.value(inputs.feed)) == "liquor"
	var apply := View.button(details, str(TranslationServer.translate("mine.rate.apply")), func():
		_command("set_ammonium_sulfate_works_in", [id] + ammonium_sulfate_args(inputs), region, func(_done: Dictionary): return str(TranslationServer.translate("works.result.rate_changed"))))
	apply.name = "WorksAsApply_%d" % id


## HP1d: the ammonia works' size (fixed once built), its conditions (from the
## next day) and 「触媒を入れ替える（%s 銀）」.
static func add_ammonia_settings(details: VBoxContainer, works: Dictionary, read: Dictionary, region: int) -> void:
	var id := int(works.works_id)
	var state: Dictionary = works.get("ammonia_works", {})
	var size_line := View.label(str(TranslationServer.translate("works.ammonia.rate")) % Bar.mass_number(float(state.get("kg_per_day", 0.0))), "MonoLabel", true)
	size_line.name = "WorksNh3Size_%d" % id
	details.add_child(size_line)
	var source := str(state.get("source", "electrolysis"))
	var source_line := View.label("%s　%s" % [str(TranslationServer.translate("works.ammonia.source")), str(TranslationServer.translate(str(SOURCE_KEYS.get(source, ""))))], "MonoLabel", true)
	source_line.name = "WorksNh3Source_%d" % id
	details.add_child(source_line)
	# HP1f-2.1: 「窒素の出どころ」 once it is the air separation.
	var nitrogen := str(state.get("nitrogen_source", "hydrogen_combustion"))
	if nitrogen == "air_separation":
		var nitrogen_line := View.label("%s　%s" % [str(TranslationServer.translate("works.ammonia.nitrogen")), str(TranslationServer.translate(str(NITROGEN_KEYS.get(nitrogen, ""))))], "MonoLabel", true)
		nitrogen_line.name = "WorksNh3Nitrogen_%d" % id
		details.add_child(nitrogen_line)
	var inputs := ammonia_condition_inputs(details, "WorksNh3_%d" % id, read.get("ammonia_limits", {}))
	(inputs.pressure as SpinBox).set_value_no_signal(float(state.get("pressure_atm", 200)))
	(inputs.temperature as SpinBox).set_value_no_signal(float(state.get("bed_c", 500)))
	View.choose(inputs.drive, str(state.get("drive", "steam")))
	var apply := View.button(details, str(TranslationServer.translate("mine.rate.apply")), func():
		_command("set_ammonia_works_in", [id] + ammonia_condition_args(inputs, source, nitrogen), region, func(_done: Dictionary): return str(TranslationServer.translate("works.result.rate_changed"))))
	apply.name = "WorksNh3Apply_%d" % id
	var silver := int(state.get("replace_silver", 0)) if state.get("replace_silver") != null else 0
	var replace := View.button(details, str(TranslationServer.translate("works.ammonia.replace_button")) % Bar.grouped(str(silver)), func(): _command("replace_ammonia_catalyst_in", [id], region, func(done: Dictionary): return str(TranslationServer.translate("works.ammonia.replaced")) % Bar.grouped(str(int(done.get("silver", 0))))))
	replace.name = "WorksNh3ReplaceCatalyst_%d" % id
	replace.disabled = bool(state.get("catalyst_new", true))


## The rows of the ammonia works' last day and its catalyst.
static func ammonia_lines(works: Dictionary) -> Array:
	var state: Dictionary = works.get("ammonia_works", {})
	var last: Variant = works.get("last")
	var a: Variant = (last as Dictionary).get("ammonia") if last is Dictionary else null
	var lines: Array = []
	if a is Dictionary:
		lines = [["WorksNh3Output_%d", "works.ammonia.output_line", [Bar.mass_number(float(a.ammonia_kg))]]]
		var coal: Variant = (a as Dictionary).get("coal_gas")
		if coal is Dictionary:
			# HP1f-1.1: coal synthesis gas works its own hydrogen.
			lines.append(["WorksNh3Coke_%d", "works.ammonia.coke_line", [tonnes(float(coal.coke_t))]])
			lines.append(["WorksNh3SteamCoal_%d", "works.ammonia.steam_coal_line", [tonnes(float(coal.steam_coal_t))]])
			lines.append(["WorksNh3WashWater_%d", "works.ammonia.wash_water_line", [tonnes(float(coal.wash_water_t))]])
			lines.append(["WorksNh3Copper_%d", "works.ammonia.copper_line", [Bar.mass_number(float(coal.copper_makeup_kg))]])
		elif (a as Dictionary).get("coke_oven_gas") is Dictionary:
			# HP1f-2.1: the coke-oven gas taken, and what goes back to the ovens.
			var oven: Dictionary = a.coke_oven_gas
			lines.append(["WorksNh3CokeGas_%d", "works.ammonia.coke_gas_line", [Bar.grouped("%d" % roundi(float(oven.gas_m3)))]])
			lines.append(["WorksNh3ReturnedGas_%d", "works.ammonia.returned_gas_line", [Bar.grouped("%d" % roundi(float(oven.returned_gas_m3)))]])
			lines.append(["WorksNh3Ethylene_%d", "works.ammonia.ethylene_line", [Bar.mass_number(float(oven.ethylene_kg))]])
		else:
			lines.append(["WorksNh3Hydrogen_%d", "works.ammonia.hydrogen_line", [Bar.mass_number(float(a.hydrogen_kg)), Bar.mass_number(float(a.burnt_hydrogen_kg))]])
		# HP1f-2.1: the cryogenic air separation's rows.
		var air: Variant = (a as Dictionary).get("air_separation")
		if air is Dictionary:
			lines.append(["WorksNh3Air_%d", "works.ammonia.air_line", [tonnes(float(air.air_t))]])
			lines.append(["WorksNh3LiquidOxygen_%d", "works.ammonia.liquid_oxygen_line", [Bar.mass_number(float(air.liquid_oxygen_kg))]])
			lines.append(["WorksNh3SeparationPower_%d", "works.ammonia.separation_power_line", ["%.1f" % float(air.separation_kw)]])
		if str(a.drive) == "electric":
			lines.append(["WorksNh3Power_%d", "works.ammonia.power_line", [Bar.grouped("%d" % roundi(float(a.electric_kwh)))]])
		else:
			lines.append(["WorksNh3Steam_%d", "works.ammonia.steam_line", [tonnes(float(a.steam_t))]])
		lines.append(["WorksNh3Outlet_%d", "works.ammonia.outlet_line", ["%.1f" % float(a.outlet_percent)]])
	lines.append(["WorksNh3Catalyst_%d", "works.ammonia.catalyst_line", [int(state.get("catalyst_days_left", 0))]])
	return lines


## HP1e-2: the nitric acid works' method and size (fixed once built), its
## towers (from the next day) and 「網を入れ替える（%s 銀）」.
static func add_nitric_settings(details: VBoxContainer, works: Dictionary, read: Dictionary, region: int) -> void:
	var id := int(works.works_id)
	var state: Dictionary = works.get("nitric_works", {})
	var method := str(state.get("method", "retort"))
	var method_line := View.label("%s　%s" % [str(TranslationServer.translate("works.nitric.method")), str(TranslationServer.translate(str(NITRIC_METHOD_KEYS.get(method, ""))))], "MonoLabel", true)
	method_line.name = "WorksNitricMethod_%d" % id
	details.add_child(method_line)
	var size_line := View.label(str(TranslationServer.translate("works.nitric.rate")) % Bar.mass_number(float(state.get("kg_per_day", 0.0))), "MonoLabel", true)
	size_line.name = "WorksNitricSize_%d" % id
	details.add_child(size_line)
	var inputs := nitric_condition_inputs(details, "WorksNitric_%d" % id, read.get("nitric_limits", {}))
	(inputs.towers as SpinBox).set_value_no_signal(float(state.get("towers", 4)))
	(inputs.water as SpinBox).set_value_no_signal(float(state.get("water_c", 15)))
	(inputs.soda as CheckBox).set_pressed_no_signal(bool(state.get("soda_tower", false)))
	var apply := View.button(details, str(TranslationServer.translate("mine.rate.apply")), func():
		_command("set_nitric_works_in", [id] + nitric_condition_args(inputs, method), region, func(_done: Dictionary): return str(TranslationServer.translate("works.result.rate_changed"))))
	apply.name = "WorksNitricApply_%d" % id
	if method != "oxidation": return
	var silver := int(state.get("replace_silver", 0)) if state.get("replace_silver") != null else 0
	var replace := View.button(details, str(TranslationServer.translate("works.nitric.replace_button")) % Bar.grouped(str(silver)), func(): _command("replace_nitric_gauze_in", [id], region, func(done: Dictionary): return str(TranslationServer.translate("works.nitric.replaced")) % Bar.grouped(str(int(done.get("silver", 0))))))
	replace.name = "WorksNitricReplaceGauze_%d" % id
	replace.disabled = bool(state.get("gauze_new", true))


## The rows of the nitric acid works' last day and its gauze.
static func nitric_lines(works: Dictionary) -> Array:
	var state: Dictionary = works.get("nitric_works", {})
	var oxidation := str(state.get("method", "")) == "oxidation"
	var last: Variant = works.get("last")
	var n: Variant = (last as Dictionary).get("nitric") if last is Dictionary else null
	var lines: Array = []
	if n is Dictionary:
		lines.append(["WorksNitricOutput_%d", "works.nitric.output_line", [Bar.mass_number(float(n.nitric_kg)), "%.1f" % float(n.strength_percent)]])
		if str(n.method) == "retort":
			lines.append(["WorksNitricNitre_%d", "works.nitric.nitre_line", [Bar.mass_number(float(n.nitre_kg))]])
			lines.append(["WorksNitricAcid_%d", "works.nitric.acid_line", [Bar.mass_number(float(n.sulfuric_acid_kg))]])
			lines.append(["WorksNitricCake_%d", "works.nitric.cake_line", [Bar.mass_number(float(n.cake_kg))]])
		else:
			lines.append(["WorksNitricAmmonia_%d", "works.nitric.ammonia_line", [Bar.mass_number(float(n.liquid_ammonia_kg))]])
		lines.append(["WorksNitricOxides_%d", "works.nitric.oxides_line", [Bar.mass_number(float(n.oxides_kg))]])
		if str(n.method) == "retort":
			lines.append(["WorksNitricFuel_%d", "works.nitric.fuel_line", [tonnes(float(n.furnace_coal_t))]])
			lines.append(["WorksNitricConcentration_%d", "works.nitric.concentration_line", [tonnes(float(n.concentration_coal_t))]])
		if float(n.chiller_coal_t) > 0.0:
			lines.append(["WorksNitricChiller_%d", "works.nitric.chiller_line", [tonnes(float(n.chiller_coal_t))]])
		if bool(state.get("soda_tower", false)):
			lines.append(["WorksNitricSodaAsh_%d", "works.nitric.soda_line", [Bar.mass_number(float(n.soda_ash_kg))]])
	if oxidation:
		lines.append(["WorksNitricGauze_%d", "works.nitric.gauze_line", [int(state.get("gauze_days_left", 0))]])
	return lines


## PET1d: a refinery's size (fixed once built) and its settings (from the
## next day).
static func add_refinery_settings(details: VBoxContainer, works: Dictionary, read: Dictionary, region: int) -> void:
	var id := int(works.works_id)
	var state: Dictionary = works.get("refinery_works", {})
	var size_line := View.label(str(TranslationServer.translate("works.refinery.rate")) % tonnes(float(works.get("t_per_day", 0.0))), "MonoLabel", true)
	size_line.name = "WorksRefinerySize_%d" % id
	details.add_child(size_line)
	var inputs := refinery_inputs(details, "WorksRefinery_%d" % id, false)
	var kind := str(state.get("source", ""))
	var source := "tank:%d" % int(state.get("tank", -1)) if kind == "tank" else kind
	fill_sources(inputs.source, read.get("crude_sources", {}), source)
	set_cut_rows(inputs, Array(state.get("cuts", REFINERY_DEFAULT_CUTS)), Callable())
	(inputs.blend as SpinBox).set_value_no_signal(float(state.get("naphtha_blend_percent", 0)))
	(inputs.burn_naphtha as CheckBox).set_pressed_no_signal(bool(state.get("burn_naphtha", false)))
	(inputs.press_wax as CheckBox).set_pressed_no_signal(bool(state.get("press_wax", true)))
	View.choose(inputs.sludge, "recover" if bool(state.get("recover_acid", false)) else "discard")
	View.choose(inputs.method, "cracking" if bool(state.get("cracking", false)) else "straight")
	apply_refinery_method(inputs)
	var apply := View.button(details, str(TranslationServer.translate("mine.rate.apply")), func():
		_command("set_refinery_in", [id] + refinery_args(inputs), region, func(_done: Dictionary): return str(TranslationServer.translate("works.result.rate_changed"))))
	apply.name = "WorksRefineryApply_%d" % id
	# ACID2e: refinery safeguards (bund & lightning conductor).
	for entry: Array in [
		["bund", "works.safety.bund", "works.safety.bund_button", "works.safety.action_bund", "works.safety.result_bund", "add_refinery_bund_in", "bund_silver", "WorksRefineryBund"],
		["lightning_conductor", "works.safety.lightning", "works.safety.lightning_button", "works.safety.action_lightning", "works.safety.result_lightning", "add_refinery_lightning_in", "lightning_silver", "WorksRefineryLightning"],
	]:
		var has_it := bool(state.get(str(entry[0]), false))
		var status_line := View.label(str(TranslationServer.translate("works.safety.line")) % [str(TranslationServer.translate(str(entry[1]))), str(TranslationServer.translate("works.safety.yes" if has_it else "works.safety.no"))], "MonoLabel", true)
		status_line.name = "%sStatus_%d" % [str(entry[7]), id]
		details.add_child(status_line)
		if not has_it:
			var silver := int(state.get(str(entry[6]), 0))
			var btn := View.button(details, str(TranslationServer.translate(str(entry[2]))) % Bar.grouped(str(silver)), func(): confirm_safeguard(details, id, "refinery", str(entry[3]), str(entry[4]), str(entry[5]), silver, region))
			btn.name = "%sBtn_%d" % [str(entry[7]), id]


## ACID2e: powder magazine form, detail lines, retrofit safeguards, and repairs.
static func magazine_inputs(parent: Control, prefix: String, on_change: Callable = Callable()) -> Dictionary:
	var size := labelled_option(parent, "works.powder_magazine.size", prefix + "Size", MAGAZINE_SIZES, MAGAZINE_SIZE_KEYS)
	var structure := labelled_option(parent, "works.powder_magazine.structure", prefix + "Structure", MAGAZINE_STRUCTURES, MAGAZINE_STRUCTURE_KEYS)
	var lightning := CheckBox.new()
	lightning.name = prefix + "Lightning"
	lightning.text = str(TranslationServer.translate("works.powder_magazine.lightning_check"))
	parent.add_child(lightning)
	var mound := CheckBox.new()
	mound.name = prefix + "Mound"
	mound.text = str(TranslationServer.translate("works.powder_magazine.mound_check"))
	parent.add_child(mound)
	var separate := CheckBox.new()
	separate.name = prefix + "Separate"
	separate.text = str(TranslationServer.translate("works.powder_magazine.separate_check"))
	parent.add_child(separate)
	if on_change.is_valid():
		size.item_selected.connect(func(_i: int): on_change.call())
		structure.item_selected.connect(func(_i: int): on_change.call())
		lightning.toggled.connect(func(_on: bool): on_change.call())
		mound.toggled.connect(func(_on: bool): on_change.call())
		separate.toggled.connect(func(_on: bool): on_change.call())
	return {"size": size, "structure": structure, "lightning": lightning, "mound": mound, "separate": separate}


static func magazine_args(inputs: Dictionary) -> Array:
	return [
		str(View.value(inputs.size)),
		str(View.value(inputs.structure)) == "masonry",
		(inputs.lightning as CheckBox).button_pressed,
		(inputs.mound as CheckBox).button_pressed,
		(inputs.separate as CheckBox).button_pressed,
	]


static func magazine_lines(works: Dictionary) -> Array:
	var mag: Variant = works.get("magazine")
	if not mag is Dictionary: return []
	var m: Dictionary = mag
	var id := int(works.works_id)
	var lines: Array = [
		["WorksMagBp_%d", "works.powder_magazine.black_powder", [Bar.mass_number(float(m.get("black_powder_kg", 0.0)))]],
		["WorksMagDy_%d", "works.powder_magazine.dynamite", [Bar.mass_number(float(m.get("dynamite_kg", 0.0)))]],
		["WorksMagFree_%d", "works.powder_magazine.free", [Bar.mass_number(float(m.get("free_kg", 0.0)))]],
		["WorksMagMasonry_%d", "works.safety.line", [str(TranslationServer.translate("works.safety.masonry")), str(TranslationServer.translate("works.safety.yes" if bool(m.get("masonry", false)) else "works.safety.no"))]],
		["WorksMagLightning_%d", "works.safety.line", [str(TranslationServer.translate("works.safety.lightning")), str(TranslationServer.translate("works.safety.yes" if bool(m.get("lightning_conductor", false)) else "works.safety.no"))]],
		["WorksMagMound_%d", "works.safety.line", [str(TranslationServer.translate("works.safety.mound")), str(TranslationServer.translate("works.safety.yes" if bool(m.get("earth_mound", false)) else "works.safety.no"))]],
		["WorksMagSeparate_%d", "works.safety.line", [str(TranslationServer.translate("works.safety.separate")), str(TranslationServer.translate("works.safety.yes" if bool(m.get("separate_storage", false)) else "works.safety.no"))]],
	]
	return lines


static func add_magazine_settings(details: VBoxContainer, works: Dictionary, region: int) -> void:
	var id := int(works.works_id)
	var m: Dictionary = works.get("magazine", {})
	var size_key := str(MAGAZINE_SIZE_KEYS.get(str(m.get("size", "small")), "works.powder_magazine.size_small"))
	var size_line := View.label(str(TranslationServer.translate("works.safety.line")) % [str(TranslationServer.translate("works.powder_magazine.size")), str(TranslationServer.translate(size_key))], "MonoLabel", true)
	size_line.name = "WorksMagSize_%d" % id
	details.add_child(size_line)
	for entry: Array in [
		["lightning_conductor", "works.safety.lightning_button", "works.safety.action_lightning", "works.safety.result_lightning", "add_magazine_lightning_in", "lightning_silver", "WorksMagLightningBtn"],
		["earth_mound", "works.safety.mound_button", "works.safety.action_mound", "works.safety.result_mound", "add_magazine_mound_in", "mound_silver", "WorksMagMoundBtn"],
	]:
		if not bool(m.get(str(entry[0]), false)):
			var silver := int(m.get(str(entry[5]), 0))
			var btn := View.button(details, str(TranslationServer.translate(str(entry[1]))) % Bar.grouped(str(silver)), func(): confirm_safeguard(details, id, "powder_magazine", str(entry[2]), str(entry[3]), str(entry[4]), silver, region))
			btn.name = "%s_%d" % [str(entry[6]), id]


## ENV2S 「漏れへの備え」: the chlorosilane and fluoride works' ventilation and sealing.
static func add_leak_safety(details: VBoxContainer, works: Dictionary, region: int) -> void:
	var id := int(works.works_id)
	var kind := str(works.kind)
	var safety: Dictionary = works.leak_safety
	details.add_child(View.label(str(TranslationServer.translate("works.leak.heading")), "HeadingLabel", true))
	for entry: Array in [
		["ventilation", "works.leak.ventilation_yes", "works.leak.ventilation_button", "works.leak.ventilation_action", "works.leak.ventilation_result", "ventilation_silver", "WorksLeakVentilation"],
		["sealing", "works.leak.sealing_yes", "works.leak.sealing_button", "works.leak.sealing_action", "works.leak.sealing_result", "sealing_silver", "WorksLeakSealing"],
	]:
		if bool(safety.get(str(entry[0]), false)):
			var status_line := View.label(str(TranslationServer.translate(str(entry[1]))), "MonoLabel", true)
			status_line.name = "%sStatus_%d" % [str(entry[6]), id]
			details.add_child(status_line)
			continue
		var silver := int(safety.get(str(entry[5]), 0))
		var code := str(entry[0])
		var btn := View.button(details, str(TranslationServer.translate(str(entry[2]))) % Bar.grouped(str(silver)), func(): confirm_safeguard(details, id, kind, str(entry[3]), str(entry[4]), "add_leak_safeguard_in", silver, region, [code]))
		btn.name = "%sBtn_%d" % [str(entry[6]), id]
	var note := View.label(str(TranslationServer.translate("works.leak.note")), "MutedLabel", true)
	note.name = "WorksLeakNote_%d" % id
	details.add_child(note)


static func confirm_safeguard(parent: Node, id: int, kind: String, action_key: String, result_key: String, command: String, silver: int, region: int, extra: Array = []) -> ConfirmationDialog:
	var dialog := ConfirmationDialog.new()
	dialog.name = "WorksSafeguardConfirmation"
	dialog.title = kind_name(kind)
	dialog.dialog_autowrap = true
	dialog.max_size = Vector2i(760, 480)
	dialog.dialog_text = str(TranslationServer.translate("works.safety.confirm")) % [str(TranslationServer.translate(action_key)), Bar.grouped(str(silver))]
	dialog.get_ok_button().text = str(TranslationServer.translate(action_key))
	dialog.get_cancel_button().text = str(TranslationServer.translate("mine.panel.cancel"))
	View.style_dialog(dialog, preload("res://themes/instrument.tres"))
	dialog.confirmed.connect(func():
		dialog.queue_free()
		_command(command, [id] + extra, region, func(done: Dictionary): return str(TranslationServer.translate(result_key)) % Bar.grouped(str(int(done.get("silver", silver))))))
	dialog.canceled.connect(dialog.queue_free)
	parent.add_child(dialog)
	dialog.popup_centered(Vector2i(520, 160))
	return dialog


static func confirm_repair_works(parent: Node, id: int, kind: String, silver: int, region: int) -> ConfirmationDialog:
	var dialog := ConfirmationDialog.new()
	dialog.name = "WorksRepairConfirmation"
	dialog.title = kind_name(kind)
	dialog.dialog_autowrap = true
	dialog.max_size = Vector2i(760, 480)
	dialog.dialog_text = str(TranslationServer.translate("works.repair.confirm")) % Bar.grouped(str(silver))
	dialog.get_ok_button().text = str(TranslationServer.translate("works.repair.button")) % Bar.grouped(str(silver))
	dialog.get_cancel_button().text = str(TranslationServer.translate("mine.panel.cancel"))
	View.style_dialog(dialog, preload("res://themes/instrument.tres"))
	dialog.confirmed.connect(func():
		dialog.queue_free()
		var done := _command("repair_works_in", [id], region, func(d: Dictionary): return str(TranslationServer.translate("works.repair.result")) % Bar.grouped(str(int(d.get("silver", silver)))))
		if not done.get("ok", false):
			var msg := str(TranslationServer.translate("works.repair.funds")) if str(done.get("error", {}).get("code", "")) == "funds" else error_text(done)
			notice = {"id": id, "text": msg}
			SandboxWorkspace.changed.emit())
	dialog.canceled.connect(dialog.queue_free)
	parent.add_child(dialog)
	dialog.popup_centered(Vector2i(520, 160))
	return dialog


## The rows of a refinery's last day, and the strength of the region's acid
## (shown while it waits too).
static func refinery_lines(works: Dictionary) -> Array:
	var strength: Array = []
	if works.get("wash_acid_percent") != null:
		strength = ["WorksRefineryDepotAcid_%d", "works.refinery.acid_strength", ["%.1f" % float(works.wash_acid_percent)]]
	var last: Variant = works.get("last")
	var r: Variant = (last as Dictionary).get("refinery") if last is Dictionary else null
	if not r is Dictionary: return [] if strength.is_empty() else [strength]
	var kg := func(key: String) -> String: return Bar.mass_number(float(r.get(key, 0.0)))
	var lines: Array = [["WorksRefineryCrude_%d", "works.refinery.crude_line", [tonnes(float(r.crude_t))]]]
	if not bool(r.get("lamp_passes", true)):
		lines.append(["WorksRefineryOffSpec_%d", "works.refinery.off_spec_line", [kg.call("lamp_oil_kg")]])
	elif r.get("burning_point_c") != null:
		lines.append(["WorksRefineryLamp_%d", "works.refinery.lamp_line", [kg.call("lamp_oil_kg"), "%.1f" % float(r.burning_point_c)]])
	else:
		lines.append(["WorksRefineryLamp_%d", "works.refinery.lamp_unmeasured_line", [kg.call("lamp_oil_kg")]])
	for entry: Array in [["WorksRefineryWax_%d", "works.refinery.wax_line", "wax_kg"], ["WorksRefineryNaphtha_%d", "works.refinery.naphtha_line", "naphtha_kg"], ["WorksRefineryHeavy_%d", "works.refinery.heavy_line", "heavy_kg"], ["WorksRefineryCoke_%d", "works.refinery.coke_line", "coke_kg"], ["WorksRefineryAcid_%d", "works.refinery.acid_line", "acid_kg"], ["WorksRefinerySoda_%d", "works.refinery.soda_line", "caustic_kg"], ["WorksRefinerySodaAsh_%d", "works.refinery.soda_ash_line", "soda_ash_kg"], ["WorksRefineryQuicklime_%d", "works.refinery.quicklime_line", "quicklime_kg"], ["WorksRefinerySludge_%d", "works.refinery.sludge_line", "sludge_kg"]]:
		if float(r.get(str(entry[2]), 0.0)) > 0.0:
			lines.append([entry[0], entry[1], [kg.call(str(entry[2]))]])
	if float(r.get("recovered_acid_kg", 0.0)) > 0.0:
		lines.append(["WorksRefineryRecovered_%d", "works.refinery.recovered_line", [kg.call("recovered_acid_kg"), "%.1f" % float(r.recovered_acid_percent)]])
	if float(r.get("spent_soda_kg", 0.0)) > 0.0:
		lines.append(["WorksRefinerySpentSoda_%d", "works.refinery.spent_soda_line", [kg.call("spent_soda_kg")]])
	for entry: Array in [["WorksRefineryCrackedGas_%d", "works.refinery.cracked_gas_line", "cracked_gas_burnt_kg"], ["WorksRefineryCrackedFlared_%d", "works.refinery.cracked_flared_line", "cracked_gas_flared_kg"]]:
		if float(r.get(str(entry[2]), 0.0)) > 0.0:
			lines.append([entry[0], entry[1], [kg.call(str(entry[2]))]])
	lines.append(["WorksRefineryOwnFuel_%d", "works.refinery.own_fuel_line", [tonnes(float(r.own_fuel_t))]])
	lines.append(["WorksRefineryCoal_%d", "works.refinery.coal_line", [tonnes(float(r.coal_t))]])
	if float(r.get("chiller_coal_t", 0.0)) > 0.0:
		lines.append(["WorksRefineryChiller_%d", "works.refinery.chiller_line", [tonnes(float(r.chiller_coal_t))]])
	if not strength.is_empty():
		var after := lines.map(func(l: Array): return l[0]).find("WorksRefineryAcid_%d")
		lines.insert(after + 1 if after >= 0 else lines.size(), strength)
	return lines


## PET1d: a shale retort works' size (fixed once built) and its rock.
static func add_retort_settings(details: VBoxContainer, works: Dictionary, region: int) -> void:
	var id := int(works.works_id)
	var state: Dictionary = works.get("shale_retort_works", {})
	var size_line := View.label(str(TranslationServer.translate("works.retort.rate")) % tonnes(float(works.get("t_per_day", 0.0))), "MonoLabel", true)
	size_line.name = "WorksRetortSize_%d" % id
	details.add_child(size_line)
	var inputs := retort_inputs(details, "WorksRetort_%d" % id, false)
	View.choose(inputs.rock, str(state.get("rock", "oil_shale")))
	var apply := View.button(details, str(TranslationServer.translate("mine.rate.apply")), func():
		_command("set_shale_retort_in", [id, str(View.value(inputs.rock))], region, func(_done: Dictionary): return str(TranslationServer.translate("works.result.rate_changed"))))
	apply.name = "WorksRetortApply_%d" % id


## The rows of a shale retort works' last day.
static func retort_lines(works: Dictionary) -> Array:
	var last: Variant = works.get("last")
	var r: Variant = (last as Dictionary).get("shale_retort") if last is Dictionary else null
	if not r is Dictionary: return []
	var lines: Array = [
		["WorksRetortRock_%d", "works.retort.rock_line", [tonnes(float(r.rock_t))]],
		["WorksRetortOil_%d", "works.retort.oil_line", [Bar.mass_number(float(r.oil_kg))]],
		["WorksRetortLiquor_%d", "works.retort.liquor_line", [Bar.mass_number(float(r.liquor_kg))]],
		["WorksRetortSpent_%d", "works.retort.spent_line", [tonnes(float(r.spent_t))]],
		["WorksRetortGas_%d", "works.retort.gas_line", [Bar.mass_number(float(r.gas_burnt_kg))]],
	]
	if float(r.get("gas_flared_kg", 0.0)) > 0.0:
		lines.append(["WorksRetortFlared_%d", "works.retort.flared_line", [Bar.mass_number(float(r.gas_flared_kg))]])
	lines.append(["WorksRetortCoal_%d", "works.retort.coal_line", [tonnes(float(r.coal_t))]])
	lines.append(["WorksRetortWater_%d", "works.retort.water_line", [tonnes(float(r.water_t))]])
	return lines


## ORG1f-2: the rows of a tar distillery's last day.
static func tar_distillery_lines(works: Dictionary) -> Array:
	var last: Variant = works.get("last")
	var r: Variant = (last as Dictionary).get("tar_distillery") if last is Dictionary else null
	if not r is Dictionary: return []
	var kg := func(key: String) -> String: return Bar.mass_number(float(r.get(key, 0.0)))
	var lines: Array = [["WorksTarCharged_%d", "works.tar_distillery.tar", [tonnes(float(r.tar_t))]]]
	for entry: Array in [["WorksCrudeAnthracene_%d", "works.tar_distillery.crude", "crude_anthracene_kg"], ["WorksMotherLiquor_%d", "works.tar_distillery.mother_liquor", "mother_liquor_kg"], ["WorksTarLightOil_%d", "works.tar_distillery.light_oil", "light_oil_kg"], ["WorksTarMiddleOil_%d", "works.tar_distillery.middle_oil", "middle_oil_kg"], ["WorksTarHeavyOil_%d", "works.tar_distillery.heavy_oil", "heavy_oil_kg"]]:
		lines.append([entry[0], entry[1], [kg.call(str(entry[2]))]])
	lines.append(["WorksPitch_%d", "works.tar_distillery.pitch", [tonnes(float(r.pitch_t))]])
	lines.append(["WorksTarOwnFuel_%d", "works.tar_distillery.own_fuel", [kg.call("own_fuel_kg")]])
	lines.append(["WorksTarCoal_%d", "works.tar_distillery.coal", [tonnes(float(r.coal_t))]])
	lines.append(["WorksTarWater_%d", "works.tar_distillery.water", [tonnes(float(r.water_t))]])
	return lines


## POLY1c-3: the rows of a resin works' last day: the feed taken, the items it
## made, the merchants' chemicals (kg and silver). Rows with nothing in them
## are left out.
static func resin_lines(works: Dictionary) -> Array:
	var last: Variant = works.get("last")
	var r: Variant = (last as Dictionary).get("resin") if last is Dictionary else null
	if not r is Dictionary: return []
	var kind := str(works.kind)
	var outputs: Dictionary = (last as Dictionary).get("outputs_t", {})
	var used: Dictionary = r.get("used_kg", {})
	var feed_kg := float(r.get("feed_kg", 0.0))
	var lines: Array = []
	lines.append(["WorksResinFeed_%d", RESIN_FEED_KEYS[kind], [tonnes(feed_kg / 1000.0) if kind == "wood_distillery" else Bar.mass_number(feed_kg)]])
	if used.has("formalin") and float(used.formalin) > 0.0 and kind in ["phenolic_resin_works", "casein_plastic_works"]:
		lines.append(["WorksResinFormalin_%d", "works.resin.row.formalin", [Bar.mass_number(float(used.formalin))]])
	for entry: Array in [["charcoal", "works.resin.row.charcoal"], ["methanol", "works.resin.row.methanol"], ["acetic_acid", "works.resin.row.acetic_acid"], ["wood_tar", "works.resin.row.wood_tar"], ["formalin", "works.resin.row.formalin"], ["phenol", "works.resin.row.phenol"], ["phenolic_resin", "works.resin.row.phenolic_resin"], ["casein_plastic", "works.resin.row.casein_plastic"]]:
		if kind == "formalin_works" and str(entry[0]) == "methanol": continue
		if float(outputs.get(str(entry[0]), 0.0)) > 0.0:
			lines.append(["WorksResinOut_%s_%%d" % str(entry[0]), entry[1], [Bar.mass_number(float(outputs[str(entry[0])]) * 1000.0)]])
	for entry: Array in [["sulfuric_acid", "works.resin.row.sulfuric_acid"], ["soda_ash", "works.resin.row.soda_ash"], ["caustic_soda", "works.resin.row.caustic_soda"], ["slaked_lime", "works.resin.row.slaked_lime"]]:
		if float(used.get(str(entry[0]), 0.0)) > 0.0:
			lines.append(["WorksResinReagent_%s_%%d" % str(entry[0]), entry[1], [Bar.mass_number(float(used[str(entry[0])]))]])
	lines.append(["WorksResinCoal_%d", "works.resin.row.coal", [tonnes(float(r.get("coal_t", 0.0)))]])
	lines.append(["WorksResinWater_%d", "works.resin.row.water", [tonnes(float(r.get("water_t", 0.0)))]])
	if int(r.get("reagent_silver", 0)) > 0:
		lines.append(["WorksResinSilver_%d", "works.resin.row.merchant_silver", [Bar.grouped(str(int(r.get("reagent_silver", 0))))]])
	return lines


## FERM1-3: size ranges (`ferm_limits`, in kg/day).
func _aluminium_args(kind: String, at: Vector2) -> Array:
	var digestion: Variant = alumina_form.get("digestion")
	var stages: Variant = alumina_form.get("stages")
	return [RegionWorkspace.session, RegionWorkspace.region, roundi(at.x), roundi(at.y), kind, (_rate_rows[kind] as SpinBox).value,
		roundi((digestion as SpinBox).value) if digestion != null else 0, roundi((stages as SpinBox).value) if stages != null else 0]


## The anode and fluoride works' amounts are entered in kg.
func _pot_args(kind: String, at: Vector2) -> Array:
	var inputs: Dictionary = pot_forms.get(kind, {})
	var values: Array = NucAl.pot_values(kind, inputs) if not inputs.is_empty() else ["", 0, 0]
	return [RegionWorkspace.session, RegionWorkspace.region, roundi(at.x), roundi(at.y), (_rate_rows[kind] as SpinBox).value / 1000.0] + values


func _fit_aluminium_ranges() -> void:
	var limits: Variant = site.get("aluminium_limits")
	if not limits is Dictionary: return
	for kind: String in NucAl.AL_KINDS:
		var size: Variant = (limits as Dictionary).get(kind)
		if not size is Dictionary: continue
		var spin: SpinBox = _rate_rows[kind]
		var wanted := spin.value if spin.has_meta("fitted") else float(size.default)
		var per_t := 1000.0 if kind in NucAl.POT_KINDS else 1.0
		if per_t != 1.0 and not spin.has_meta("fitted"): wanted = float(size.default) * per_t
		spin.set_meta("fitted", true)
		spin.max_value = float(size.max) * per_t
		spin.min_value = float(size.min) * per_t
		spin.step = 1.0 if kind in NucAl.POT_KINDS else 0.01
		spin.set_value_no_signal(clampf(wanted, spin.min_value, spin.max_value))
	for kind: String in NucAl.POT_KINDS:
		if pot_forms.has(kind): continue
		pot_forms[kind] = NucAl.pot_inputs(pot_boxes[kind], "WorksFormPot_" + kind, kind, limits, {})
		for input: Control in (pot_forms[kind] as Dictionary).values():
			if input is SpinBox: (input as SpinBox).value_changed.connect(func(_value: float): requote())
			else: (input as OptionButton).item_selected.connect(func(_index: int): requote())
	if alumina_form.is_empty():
		alumina_form = NucAl.alumina_inputs(alumina_box, "WorksFormAlumina", limits, {})
		for input: SpinBox in alumina_form.values():
			input.value_changed.connect(func(_value: float): requote())


func _fit_ferm_ranges() -> void:
	var limits: Dictionary = site.get("ferm_limits", {}).get("works", {})
	for kind: String in FERM_KINDS:
		var size: Dictionary = limits.get(kind, {})
		if size.is_empty(): continue
		var spin: SpinBox = _rate_rows[kind]
		var wanted := spin.value
		spin.min_value = float(size.min)
		spin.max_value = float(size.max)
		spin.step = 1.0
		spin.set_value_no_signal(clampf(wanted, spin.min_value, spin.max_value))


static func ferm_inputs(parent: Control, prefix: String, with_rate: bool, on_change: Callable = Callable()) -> Dictionary:
	var inputs := {}
	var pre_box := View.column(parent)
	pre_box.name = prefix + "PreBox"
	var pre_method := View.option(pre_box, str(TranslationServer.translate("works.resin.method")))
	pre_method.name = prefix + "PreMethod"
	for code: String in FERM_PRE_METHODS:
		View.add_option(pre_method, str(TranslationServer.translate(FERM_PRE_KEYS[code])), code)
	inputs["pre_box"] = pre_box
	inputs["pre_method"] = pre_method

	var dist_box := View.column(parent)
	dist_box.name = prefix + "DistBox"
	var base := View.option(dist_box, str(TranslationServer.translate("works.ferm.base")))
	base.name = prefix + "DistBase"
	for code: String in FERM_DISTILL_BASES:
		View.add_option(base, str(TranslationServer.translate(FERM_DISTILL_BASE_KEYS[code])), code)
	var saccharify := View.option(dist_box, str(TranslationServer.translate("works.ferm.saccharify")))
	saccharify.name = prefix + "Saccharify"
	for code: String in FERM_SACCHARIFY_METHODS:
		View.add_option(saccharify, str(TranslationServer.translate(FERM_SACCHARIFY_KEYS[code])), code)
	var yeast := View.option(dist_box, str(TranslationServer.translate("works.ferm.strain")))
	yeast.name = prefix + "YeastStrain"
	for code: String in FERM_YEAST_STRAINS:
		View.add_option(yeast, str(TranslationServer.translate(FERM_STRAIN_KEYS[code])), code)
	inputs["dist_box"] = dist_box
	inputs["base"] = base
	inputs["saccharify"] = saccharify
	inputs["yeast"] = yeast

	var vin_box := View.column(parent)
	vin_box.name = prefix + "VinBox"
	var vmethod := View.option(vin_box, str(TranslationServer.translate("works.resin.method")))
	vmethod.name = prefix + "VinMethod"
	for code: String in FERM_ACETIC_METHODS:
		View.add_option(vmethod, str(TranslationServer.translate(FERM_ACETIC_METHOD_KEYS[code])), code)
	var vstrain := View.option(vin_box, str(TranslationServer.translate("works.ferm.strain")))
	vstrain.name = prefix + "VinStrain"
	for code: String in FERM_ACETIC_STRAINS:
		View.add_option(vstrain, str(TranslationServer.translate(FERM_STRAIN_KEYS[code])), code)
	inputs["vin_box"] = vin_box
	inputs["vinegar_method"] = vmethod
	inputs["vinegar_strain"] = vstrain

	# FERM2-4: the pharmaceutical works' and the solvent works' makes.
	var pharma_box := View.column(parent)
	pharma_box.name = prefix + "PharmaBox"
	var pharma_make := View.option(pharma_box, str(TranslationServer.translate("works.ferm2.make")))
	pharma_make.name = prefix + "PharmaMake"
	for code: String in FERM2_PHARMA_MAKES:
		View.add_option(pharma_make, str(TranslationServer.translate(FERM2_MAKE_KEYS[code])), code)
	inputs["pharma_box"] = pharma_box
	inputs["pharma_make"] = pharma_make
	var solvent_box := View.column(parent)
	solvent_box.name = prefix + "SolventBox"
	var solvent_make := View.option(solvent_box, str(TranslationServer.translate("works.ferm2.make")))
	solvent_make.name = prefix + "SolventMake"
	for code: String in FERM2_SOLVENT_MAKES:
		View.add_option(solvent_make, str(TranslationServer.translate(FERM2_MAKE_KEYS[code])), code)
	inputs["solvent_box"] = solvent_box
	inputs["solvent_make"] = solvent_make
	var adv_box := View.column(parent)
	adv_box.name = prefix + "AdvBox"
	var adv_make := View.option(adv_box, str(TranslationServer.translate("works.resin.method")))
	adv_make.name = prefix + "AdvMake"
	inputs["adv_box"] = adv_box
	inputs["adv_make"] = adv_make

	var glue_box := View.column(parent)
	glue_box.name = prefix + "GlueBox"
	var glue_raw := View.option(glue_box, str(TranslationServer.translate("works.ferm3.raw")))
	glue_raw.name = prefix + "GlueRaw"
	for code: String in FERM3_GLUE_RAW_KEYS:
		View.add_option(glue_raw, str(TranslationServer.translate(FERM3_GLUE_RAW_KEYS[code])), code)
	var glue_target := View.option(glue_box, str(TranslationServer.translate("works.ferm3.target")))
	glue_target.name = prefix + "GlueTarget"
	for code: String in FERM3_GLUE_TARGET_KEYS:
		View.add_option(glue_target, str(TranslationServer.translate(FERM3_GLUE_TARGET_KEYS[code])), code)
	inputs["glue_box"] = glue_box
	inputs["glue_raw"] = glue_raw
	inputs["glue_target"] = glue_target
	var preserve_box := View.column(parent)
	preserve_box.name = prefix + "PreserveBox"
	var food := View.option(preserve_box, str(TranslationServer.translate("works.ferm3.food")))
	food.name = prefix + "PreserveFood"
	for code: String in FERM3_FOOD_KEYS:
		View.add_option(food, str(TranslationServer.translate(FERM3_FOOD_KEYS[code])), code)
	# PH1g: the great works' cards keep tubers.
	View.choose(food, "tuber")
	var cure := View.option(preserve_box, str(TranslationServer.translate("works.ferm3.method")))
	cure.name = prefix + "PreserveMethod"
	for code: String in FERM3_METHOD_KEYS:
		View.add_option(cure, str(TranslationServer.translate(FERM3_METHOD_KEYS[code])), code)
	var meat_note := View.label(str(TranslationServer.translate("works.ferm3.meat_salt_only")), "MutedLabel", true)
	meat_note.name = prefix + "MeatSaltOnly"
	preserve_box.add_child(meat_note)
	inputs["preserve_box"] = preserve_box
	inputs["food"] = food
	inputs["cure"] = cure
	inputs["meat_note"] = meat_note
	# Meat is only salted. Connected before the re-quote below.
	food.item_selected.connect(func(_i: int): _fit_preserve(inputs))

	if not with_rate:
		var note := View.label(str(TranslationServer.translate("works.refinery.method_next_day")), "MutedLabel", true)
		note.name = prefix + "NextDay"
		parent.add_child(note)
	if on_change.is_valid():
		for opt: OptionButton in [pre_method, base, saccharify, yeast, vmethod, vstrain, pharma_make, solvent_make, adv_make, glue_raw, glue_target, food, cure]:
			opt.item_selected.connect(func(_i: int):
				(saccharify as Control).visible = str(View.value(base)) != "syrup"
				on_change.call())
	else:
		base.item_selected.connect(func(_i: int):
			(saccharify as Control).visible = str(View.value(base)) != "syrup")
	return inputs


static func _fit_preserve(inputs: Dictionary) -> void:
	var meat := str(View.value(inputs.food)) == "meat"
	if meat: View.choose(inputs.cure, "salt")
	(inputs.cure as OptionButton).disabled = meat
	(inputs.meat_note as Control).visible = meat


static func sync_ferm_inputs(inputs: Dictionary, kind: String) -> void:
	(inputs.glue_box as Control).visible = kind == "glue_works"
	(inputs.preserve_box as Control).visible = kind == "preserving_works"
	_fit_preserve(inputs)
	(inputs.pre_box as Control).visible = kind == "starch_sugar_works"
	(inputs.dist_box as Control).visible = kind == "alcohol_distillery"
	(inputs.vin_box as Control).visible = kind == "vinegar_works"
	(inputs.pharma_box as Control).visible = kind == "pharma_works"
	(inputs.solvent_box as Control).visible = kind == "solvent_works"
	(inputs.adv_box as Control).visible = kind in ADV_KINDS
	var adv_make: OptionButton = inputs.adv_make
	if kind in ADV_KINDS and str(adv_make.get_meta("kind", "")) != kind:
		adv_make.set_meta("kind", kind)
		adv_make.clear()
		for code: String in ADV_MAKES[kind]:
			View.add_option(adv_make, str(TranslationServer.translate(ADV_MAKE_KEYS[code])), code)
		adv_make.select(0)
	if kind == "alcohol_distillery":
		(inputs.saccharify as Control).visible = str(View.value(inputs.base)) != "syrup"


static func ferm_args(kind: String, inputs: Dictionary) -> Array:
	match kind:
		"starch_sugar_works":
			return [str(View.value(inputs.pre_method)), "", ""]
		"alcohol_distillery":
			return [str(View.value(inputs.base)), str(View.value(inputs.saccharify)), str(View.value(inputs.yeast))]
		"vinegar_works":
			return [str(View.value(inputs.vinegar_method)), str(View.value(inputs.vinegar_strain)), ""]
		"pharma_works":
			return [str(View.value(inputs.pharma_make)), "", ""]
		"solvent_works":
			return [str(View.value(inputs.solvent_make)), "", ""]
		"glue_works":
			return [str(View.value(inputs.glue_raw)), str(View.value(inputs.glue_target)), ""]
		"preserving_works":
			return [str(View.value(inputs.food)), str(View.value(inputs.cure)), ""]
	if kind in ADV_KINDS:
		return [str(View.value(inputs.adv_make)), "", ""]
	return ["", "", ""]


static func add_ferm_settings(details: VBoxContainer, works: Dictionary, region: int) -> void:
	var id := int(works.works_id)
	var kind := str(works.kind)
	var kg := float(works.get("t_per_day", 0.0)) * 1000.0
	var size_line := View.label(str(TranslationServer.translate(RATE_KEYS[kind])) % Bar.mass_number(kg), "MonoLabel", true)
	size_line.name = "WorksFermSize_%d" % id
	details.add_child(size_line)
	var state: Dictionary = works.get("ferm_works", {})
	var inputs := ferm_inputs(details, "WorksFerm_%d" % id, false)
	if kind == "starch_sugar_works":
		View.choose(inputs.pre_method, str(state.get("method", "malting")))
	elif kind == "alcohol_distillery":
		View.choose(inputs.base, str(state.get("base", "grain")))
		View.choose(inputs.saccharify, str(state.get("saccharify", "acid")))
		View.choose(inputs.yeast, str(state.get("strain", "brewing_1")))
	elif kind == "vinegar_works":
		View.choose(inputs.vinegar_method, str(state.get("method", "tower")))
		View.choose(inputs.vinegar_strain, str(state.get("strain", "fast_tower")))
	elif kind == "pharma_works":
		View.choose(inputs.pharma_make, str(state.get("make", "salicylic_kolbe")))
	elif kind == "solvent_works":
		View.choose(inputs.solvent_make, str(state.get("make", "ether")))
	elif kind == "glue_works":
		View.choose(inputs.glue_raw, str(state.get("raw", "hide")))
		View.choose(inputs.glue_target, str(state.get("target", "gelatin")))
	elif kind == "preserving_works":
		View.choose(inputs.food, str(state.get("food", "meat")))
		View.choose(inputs.cure, str(state.get("method", "salt")))
	sync_ferm_inputs(inputs, kind)
	if kind in ADV_KINDS:
		View.choose(inputs.adv_make, str(state.get("make", ADV_MAKES[kind][0])))
	var apply := View.button(details, str(TranslationServer.translate("mine.rate.apply")), func():
		_command("set_ferm_works_in", [id, kind] + ferm_args(kind, inputs), region, func(_done: Dictionary): return str(TranslationServer.translate("works.result.rate_changed"))))
	apply.name = "WorksFermApply_%d" % id
	if kind == "alcohol_distillery" or kind == "solvent_works":
		for entry: Array in [
			["bund", "works.safety.bund", "works.safety.bund_button", "works.safety.action_bund", "works.safety.result_bund", "add_distillery_bund_in", "bund_silver", "WorksDistilleryBund"],
			["lightning_conductor", "works.safety.lightning", "works.safety.lightning_button", "works.safety.action_lightning", "works.safety.result_lightning", "add_distillery_lightning_in", "lightning_silver", "WorksDistilleryLightning"],
		]:
			var has_it := bool(state.get(str(entry[0]), false))
			var status_line := View.label(str(TranslationServer.translate("works.safety.line")) % [str(TranslationServer.translate(str(entry[1]))), str(TranslationServer.translate("works.safety.yes" if has_it else "works.safety.no"))], "MonoLabel", true)
			status_line.name = "%sStatus_%d" % [str(entry[7]), id]
			details.add_child(status_line)
			if not has_it:
				var silver := int(state.get(str(entry[6]), 0))
				var btn := View.button(details, str(TranslationServer.translate(str(entry[2]))) % Bar.grouped(str(silver)), func(): confirm_safeguard(details, id, kind, str(entry[3]), str(entry[4]), str(entry[5]), silver, region))
				btn.name = "%sBtn_%d" % [str(entry[7]), id]


static func ferm_lines(works: Dictionary) -> Array:
	var last: Variant = works.get("last")
	var r: Variant = (last as Dictionary).get("ferm") if last is Dictionary else null
	if not r is Dictionary: return []
	var used: Dictionary = r.get("used_kg", {})
	var released: Dictionary = r.get("released_kg", {})
	var outputs: Dictionary = (last as Dictionary).get("outputs_t", {})
	var feed_kg := float(r.get("feed_kg", 0.0))
	var lines: Array = []
	lines.append(["WorksFermFeed_%d", "works.ferm.row.used", [Bar.mass_number(feed_kg)]])
	for item_code: Variant in used:
		var k := str(item_code)
		var kg := float(used[k])
		var used_key := str(ITEM_KEYS.get(k, ""))
		if str(works.kind) in ADV_KINDS: used_key = str(ADV_USED_KEYS.get(k, used_key))
		if kg > 0.0 and not used_key.is_empty():
			lines.append(["WorksFermUsed_%s_%%d" % k, "works.ferm.row.item_used", [str(TranslationServer.translate(used_key)), Bar.mass_number(kg)]])
	for out_code: String in ADV_WARES + ["malt", "sugar_syrup", "dried_starch", "ethanol", "pressed_yeast", "acetic_acid", "salicylic_acid", "aspirin", "acetanilide", "ether", "chloroform", "granulated_sugar", "animal_glue", "edible_gelatin", "preserved_food", "precipitated_phosphate"]:
		if float(outputs.get(out_code, 0.0)) > 0.0:
			lines.append(["WorksFermOut_%s_%%d" % out_code, "works.ferm.row.item_out", [str(TranslationServer.translate(ITEM_KEYS[out_code])), Bar.mass_number(float(outputs[out_code]) * 1000.0)]])
	if str(works.kind) == "alcohol_distillery":
		lines.append(["WorksFermBeerStrength_%d", "works.ferm.row.beer_strength", ["%.2f" % (float(r.get("beer_ethanol_fraction", 0.0)) * 100.0)]])
		lines.append(["WorksFermStrength_%d", "works.ferm.row.strength", ["%.2f" % (float(r.get("strength", 0.0)) * 100.0)]])
	if str(works.kind) in ADV_KINDS and float(r.get("electric_kwh", 0.0)) > 0.0:
		lines.append(["WorksAdvPower_%d", "works.copper.elec.kwh", [Bar.mass_number(float(r.get("electric_kwh", 0.0)))]])
	lines.append(["WorksFermCoal_%d", "works.resin.row.coal", [tonnes(float(r.get("coal_t", 0.0)))]])
	lines.append(["WorksFermWater_%d", "works.resin.row.water", [tonnes(float(r.get("water_t", 0.0)))]])
	for port_code: Variant in released:
		var pk := str(port_code)
		var rkg := float(released[pk])
		if rkg > 0.0 and FERM_RELEASED_KEYS.has(pk):
			lines.append(["WorksFermRel_%s_%%d" % pk.replace("-", "_"), "works.ferm.row.released", [Bar.mass_number(rkg), str(TranslationServer.translate(FERM_RELEASED_KEYS[pk]))]])
	if int(r.get("reagent_silver", 0)) > 0:
		lines.append(["WorksFermSilver_%d", "works.resin.row.merchant_silver", [Bar.grouped(str(int(r.get("reagent_silver", 0))))]])
	return lines


## POLY1d-3: the rows of a cellulose works' last day: the feed taken, the items
## it made, the carbon disulfide used, the merchants' caustic soda and sulfuric
## acid, the coal and water, and the cuprammonium works' recoveries. Rows with
## nothing in them are left out.
static func cellulose_lines(works: Dictionary) -> Array:
	var last: Variant = works.get("last")
	var r: Variant = (last as Dictionary).get("cellulose") if last is Dictionary else null
	if not r is Dictionary: return []
	var kind := str(works.kind)
	var outputs: Dictionary = (last as Dictionary).get("outputs_t", {})
	var used: Dictionary = r.get("used_kg", {})
	var lines: Array = []
	var feed_kg := float(r.get("feed_kg", 0.0))
	lines.append(["WorksCelluloseFeed_%d", CELLULOSE_FEED_KEYS[kind], [Bar.mass_number(feed_kg)]])
	if float(used.get("carbon_disulfide", 0.0)) > 0.0:
		lines.append(["WorksCelluloseCs2Used_%d", "works.cellulose.row.carbon_disulfide", [Bar.mass_number(float(used.carbon_disulfide))]])
	for entry: Array in CELLULOSE_OUT_ROWS:
		if float(outputs.get(str(entry[0]), 0.0)) > 0.0:
			lines.append(["WorksCelluloseOut_%s_%%d" % str(entry[0]), entry[1], [Bar.mass_number(float(outputs[str(entry[0])]) * 1000.0)]])
	for entry: Array in [["sulfuric_acid", "works.resin.row.sulfuric_acid"], ["caustic_soda", "works.resin.row.caustic_soda"]]:
		if float(used.get(str(entry[0]), 0.0)) > 0.0:
			lines.append(["WorksCelluloseReagent_%s_%%d" % str(entry[0]), entry[1], [Bar.mass_number(float(used[str(entry[0])]))]])
	lines.append(["WorksCelluloseCoal_%d", "works.resin.row.coal", [tonnes(float(r.get("coal_t", 0.0)))]])
	if float(r.get("electric_kwh", 0.0)) > 0.0:
		lines.append(["WorksCelluloseElectric_%d", "works.cellulose.row.electric", [Bar.grouped("%.0f" % float(r.electric_kwh))]])
	lines.append(["WorksCelluloseWater_%d", "works.resin.row.water", [tonnes(float(r.get("water_t", 0.0)))]])
	if r.get("cu_recovery_percent") != null and r.get("nh3_recovery_percent") != null:
		lines.append(["WorksCelluloseRecovery_%d", "works.cellulose.row.recovery", ["%.0f" % float(r.cu_recovery_percent), "%.0f" % float(r.nh3_recovery_percent)]])
	if int(r.get("reagent_silver", 0)) > 0:
		lines.append(["WorksCelluloseSilver_%d", "works.resin.row.merchant_silver", [Bar.grouped(str(int(r.get("reagent_silver", 0))))]])
	return lines


## ORG1f-2: the rows of an alizarin works' last day. The caustic soda row is
## the warehouse's; the works' own causticizing has its soda ash and
## quicklime rows (as the refinery's).
static func alizarin_lines(works: Dictionary) -> Array:
	var last: Variant = works.get("last")
	var r: Variant = (last as Dictionary).get("alizarin") if last is Dictionary else null
	if not r is Dictionary: return []
	var kg := func(key: String) -> String: return Bar.mass_number(float(r.get(key, 0.0)))
	var lines: Array = []
	for entry: Array in [["WorksAlizarinCrude_%d", "works.alizarin.crude", "crude_anthracene_kg"], ["WorksDichromate_%d", "works.alizarin.dichromate", "dichromate_kg"], ["WorksChamberAcid_%d", "works.alizarin.acid", "acid_kg"], ["WorksOleum_%d", "works.alizarin.oleum", "oleum_kg"], ["WorksAlizarinCaustic_%d", "works.alizarin.caustic", "caustic_kg"], ["WorksCausticizingSoda_%d", "works.alizarin.soda_ash", "causticizing_soda_ash_kg"], ["WorksAlizarinQuicklime_%d", "works.alizarin.quicklime", "quicklime_kg"], ["WorksNeutralizingSoda_%d", "works.alizarin.neutralizing_soda", "neutralizing_soda_ash_kg"], ["WorksAlizarinLimestone_%d", "works.alizarin.limestone", "limestone_kg"], ["WorksChlorate_%d", "works.alizarin.chlorate", "chlorate_kg"]]:
		if str(entry[2]) not in ["caustic_kg", "causticizing_soda_ash_kg", "quicklime_kg"] or float(r.get(str(entry[2]), 0.0)) > 0.0:
			lines.append([entry[0], entry[1], [kg.call(str(entry[2]))]])
	lines.append(["WorksReagentSilver_%d", "works.alizarin.reagent_silver", [Bar.grouped(str(int(r.get("reagent_silver", 0))))]])
	lines.append(["WorksPaste_%d", "works.alizarin.paste", [kg.call("paste_kg")]])
	lines.append(["WorksChromeLiquor_%d", "works.alizarin.chrome_liquor", [kg.call("chrome_liquor_kg")]])
	lines.append(["WorksAlizarinCoal_%d", "works.alizarin.coal", [tonnes(float(r.coal_t))]])
	lines.append(["WorksAlizarinWater_%d", "works.alizarin.water", [tonnes(float(r.water_t))]])
	return lines


## POLY1e: a rubber works' size (fixed once built) and its cure (from the
## next day).
static func add_rubber_settings(details: VBoxContainer, works: Dictionary, read: Dictionary, region: int) -> void:
	var id := int(works.works_id)
	var size_line := View.label(str(TranslationServer.translate("works.rubber.rate")) % Bar.mass_number(float(works.get("t_per_day", 0.0)) * 1000.0), "MonoLabel", true)
	size_line.name = "WorksRubberSize_%d" % id
	details.add_child(size_line)
	var inputs := rubber_inputs(details, "WorksRubber_%d" % id, false)
	fill_cures(inputs, read.get("rubber_limits", {}), works.get("rubber_works", {}))
	(inputs.cure as OptionButton).item_selected.connect(func(_index: int): show_cure_warning(inputs))
	var apply := View.button(details, str(TranslationServer.translate("mine.rate.apply")), func():
		_command("set_rubber_works_in", [id] + cure_args(inputs), region, func(_done: Dictionary): return str(TranslationServer.translate("works.result.rate_changed"))))
	apply.name = "WorksRubberApply_%d" % id


## The rows of a rubber works' last day.
static func rubber_lines(works: Dictionary) -> Array:
	var last: Variant = works.get("last")
	var r: Variant = (last as Dictionary).get("rubber") if last is Dictionary else null
	if not r is Dictionary: return []
	var kg := func(key: String) -> String: return Bar.mass_number(float(r.get(key, 0.0)))
	var lines: Array = [
		["WorksRubberCrude_%d", "works.rubber.crude_line", [kg.call("crude_kg")]],
		["WorksRubberSulphur_%d", "works.rubber.sulphur_line", [kg.call("sulphur_kg")]],
		["WorksRubberCoal_%d", "works.rubber.coal_line", [tonnes(float(r.coal_t))]],
		["WorksRubberWater_%d", "works.rubber.water_line", [tonnes(float(r.water_t))]],
		["WorksRubberLoss_%d", "works.rubber.loss_line", [kg.call("loss_kg")]],
	]
	for entry: Array in [["WorksRubberGoods_%d", "works.rubber.goods_line", "goods_kg"], ["WorksRubberEbonite_%d", "works.rubber.ebonite_line", "ebonite_kg"], ["WorksRubberOffStandard_%d", "works.rubber.off_standard_line", "off_standard_kg"]]:
		if float(r.get(str(entry[2]), 0.0)) > 0.0:
			lines.append([entry[0], entry[1], [kg.call(str(entry[2]))]])
	lines.append(["WorksRubberCure_%d", "works.rubber.vulcanisation_line", ["%.2f" % float(r.combined_percent), "%.2f" % float(r.coefficient)]])
	lines.append(["WorksRubberMaterials_%d", "works.rubber.materials_line", [Bar.grouped(str(int(r.get("materials_silver", 0))))]])
	return lines


## ACID2d-2: confirm attaching gas scrubber to coke ovens.
static func confirm_scrubber(parent: Node, id: int, silver: int, region: int) -> ConfirmationDialog:
	var dialog := ConfirmationDialog.new()
	dialog.name = "WorksScrubberConfirmation"
	dialog.title = str(TranslationServer.translate("works.name.coke_ovens"))
	dialog.dialog_autowrap = true
	dialog.max_size = Vector2i(760, 480)
	dialog.dialog_text = str(TranslationServer.translate("works.ovens.scrubber_confirm")) % Bar.grouped(str(silver))
	dialog.get_ok_button().text = str(TranslationServer.translate("works.ovens.scrubber_ok"))
	dialog.get_cancel_button().text = str(TranslationServer.translate("mine.panel.cancel"))
	View.style_dialog(dialog, preload("res://themes/instrument.tres"))
	dialog.confirmed.connect(func():
		dialog.queue_free()
		_command("add_scrubber_in", [id], region, func(done: Dictionary): return str(TranslationServer.translate("works.result.scrubber")) % Bar.grouped(str(int(done.get("silver", silver))))))
	dialog.canceled.connect(dialog.queue_free)
	parent.add_child(dialog)
	dialog.popup_centered(Vector2i(520, 160))
	return dialog


## FAT1d: soap works' batch fat, tallow percent, and fuel (from next batch).
static func add_soap_settings(details: VBoxContainer, works: Dictionary, read: Dictionary, region: int) -> void:
	var id := int(works.works_id)
	var state: Dictionary = works.get("soapworks", {})
	var inp: Dictionary = state.get("input", {})
	var limits: Dictionary = read.get("soap_limits", {})
	var rate := rate_row(details, "works.soap.rate", "WorksRate_%d" % id)
	rate.step = 0.01
	rate.min_value = float(limits.get("min_batch_t", 0.1))
	rate.max_value = float(limits.get("max_batch_t", 2000.0))
	rate.set_value_no_signal(float(inp.get("batch_fat_t", float(limits.get("default_batch_t", 1.36)))))
	var inputs := soap_inputs(details, "WorksSoap_%d" % id)
	(inputs.tallow as SpinBox).set_value_no_signal(float(inp.get("tallow_percent", 60)))
	View.choose(inputs.fuel, str(inp.get("fuel", "wood")))
	var apply := View.button(details, str(TranslationServer.translate("mine.rate.apply")), func():
		_command("set_soapworks_in", [id, rate.value, roundi((inputs.tallow as SpinBox).value), str(View.value(inputs.fuel))], region, func(_done: Dictionary): return str(TranslationServer.translate("works.result.rate_changed"))))
	apply.name = "WorksSoapApply_%d" % id
	# FAT1e 「グリセリンの回収を付ける（建設費 %s 銀）」.
	if not state.get("recovery") is Dictionary:
		var silver := int(state.get("recovery_silver", 0))
		var attach := View.button(details, str(TranslationServer.translate("works.glycerin.attach_button")) % Bar.grouped(str(silver)), func(): confirm_glycerin_recovery(details, id, silver, region))
		attach.name = "WorksGlycerinAttach_%d" % id


## FAT1e: 「グリセリンの回収を付けます。建設費 %s 銀。よろしいですか？」, then
## 「グリセリンの回収を付けました（%s 銀）。」.
static func confirm_glycerin_recovery(parent: Node, id: int, silver: int, region: int) -> ConfirmationDialog:
	var dialog := ConfirmationDialog.new()
	dialog.name = "WorksGlycerinConfirmation"
	dialog.title = str(TranslationServer.translate("works.name.soap_works"))
	dialog.dialog_autowrap = true
	dialog.max_size = Vector2i(760, 480)
	dialog.dialog_text = str(TranslationServer.translate("works.glycerin.confirm")) % Bar.grouped(str(silver))
	dialog.get_ok_button().text = str(TranslationServer.translate("works.glycerin.ok"))
	dialog.get_cancel_button().text = str(TranslationServer.translate("mine.panel.cancel"))
	View.style_dialog(dialog, preload("res://themes/instrument.tres"))
	dialog.confirmed.connect(func():
		dialog.queue_free()
		_command("add_glycerin_recovery_in", [id], region, func(done: Dictionary): return str(TranslationServer.translate("works.glycerin.attached")) % Bar.grouped(str(int(done.get("silver", silver))))))
	dialog.canceled.connect(dialog.queue_free)
	parent.add_child(dialog)
	dialog.popup_centered(Vector2i(520, 160))
	return dialog


## FAT1e: whether the last batch went without recovery for want of acid, and
## what the recovery makes of the batch in the kettle (between batches, of the
## last one).
static func glycerin_lines(state: Dictionary, record: Variant) -> Array:
	var lines: Array = []
	var recovery: Variant = state.get("recovery")
	if not recovery is Dictionary: return lines
	if bool((recovery as Dictionary).get("acid_short", false)):
		lines.append(["WorksGlycerinNoAcid_%d", "works.glycerin.reason.no_acid", []])
	var batch: Variant = state.get("in_batch")
	var made: Variant = null
	if batch is Dictionary: made = (batch as Dictionary).get("glycerin")
	elif record is Dictionary: made = (record as Dictionary).get("glycerin")
	if made is Dictionary:
		var g: Dictionary = made
		lines.append(["WorksGlycerinCrude_%d", "works.glycerin.crude_line", ["%.1f" % float(g.get("crude_kg", 0.0)), "%.1f" % float(g.get("purity_percent", 0.0))]])
		lines.append(["WorksGlycerinAcid_%d", "works.glycerin.acid_line", ["%.1f" % float(g.get("acid_kg", 0.0))]])
		lines.append(["WorksGlycerinSalt_%d", "works.glycerin.salt_line", ["%.1f" % float(g.get("salt_kg", 0.0))]])
		lines.append(["WorksGlycerinFuel_%d", "works.glycerin.fuel_line", [tonnes(float(g.get("fuel_t", 0.0)))]])
	return lines


## 「蓄熱式の窯に改造します。建設費 %s 銀。よろしいですか？」, then
## 「蓄熱式の窯にしました（%s 銀）。」.
static func confirm_regenerative(parent: Node, id: int, silver: int, region: int) -> ConfirmationDialog:
	var dialog := ConfirmationDialog.new()
	dialog.name = "WorksRegenerativeConfirmation"
	dialog.title = str(TranslationServer.translate("works.name.glassworks"))
	dialog.dialog_autowrap = true
	dialog.max_size = Vector2i(760, 480)
	dialog.dialog_text = str(TranslationServer.translate("works.glass.regenerative_confirm")) % Bar.grouped(str(silver))
	dialog.get_ok_button().text = str(TranslationServer.translate("works.glass.regenerative_ok"))
	dialog.get_cancel_button().text = str(TranslationServer.translate("mine.panel.cancel"))
	View.style_dialog(dialog, preload("res://themes/instrument.tres"))
	dialog.confirmed.connect(func():
		dialog.queue_free()
		_command("make_regenerative_in", [id], region, func(done: Dictionary): return str(TranslationServer.translate("works.result.regenerative")) % Bar.grouped(str(int(done.get("silver", 0))))))
	dialog.canceled.connect(dialog.queue_free)
	parent.add_child(dialog)
	dialog.popup_centered(Vector2i(520, 160))
	return dialog


## 「熱風炉をつけます。建設費 %s 銀。よろしいですか？」, then
## 「熱風炉をつけました（%s 銀）。送風の温度は %d ℃ から始めます。」.
static func confirm_stove(parent: Node, id: int, silver: int, region: int) -> ConfirmationDialog:
	var dialog := ConfirmationDialog.new()
	dialog.name = "WorksStoveConfirmation"
	dialog.title = str(TranslationServer.translate("works.furnace.stove_button"))
	dialog.dialog_autowrap = true
	dialog.max_size = Vector2i(760, 480)
	dialog.dialog_text = str(TranslationServer.translate("works.furnace.stove_confirm")) % Bar.grouped(str(silver))
	dialog.get_ok_button().text = str(TranslationServer.translate("works.furnace.stove_button"))
	dialog.get_cancel_button().text = str(TranslationServer.translate("mine.panel.cancel"))
	View.style_dialog(dialog, preload("res://themes/instrument.tres"))
	dialog.confirmed.connect(func():
		dialog.queue_free()
		_command("add_stove_in", [id], region, func(done: Dictionary): return str(TranslationServer.translate("works.result.stove")) % [Bar.grouped(str(int(done.get("silver", 0)))), int(done.get("blast_c", 0))]))
	dialog.canceled.connect(dialog.queue_free)
	parent.add_child(dialog)
	dialog.popup_centered(Vector2i(520, 160))
	return dialog


## 「撤去する」: 「%sを撤去します。建設費は戻りません。よろしいですか？」.
static func confirm_remove(parent: Node, id: int, kind: String, region: int) -> ConfirmationDialog:
	var dialog := ConfirmationDialog.new()
	dialog.name = "WorksRemoveConfirmation"
	dialog.title = str(TranslationServer.translate("works.button.remove"))
	dialog.dialog_autowrap = true
	dialog.max_size = Vector2i(760, 480)
	dialog.dialog_text = str(TranslationServer.translate("works.confirm.remove")) % kind_name(kind)
	# TXT1: a soap works' kettle and the recovery's salt leave with it.
	if kind == "soap_works":
		dialog.dialog_text += "\n" + str(TranslationServer.translate("works.soap.confirm_remove_loss"))
	dialog.get_ok_button().text = str(TranslationServer.translate("works.button.remove"))
	dialog.get_cancel_button().text = str(TranslationServer.translate("mine.panel.cancel"))
	View.style_dialog(dialog, preload("res://themes/instrument.tres"))
	dialog.confirmed.connect(func():
		dialog.queue_free()
		_command("remove_works_in", [id], region))
	dialog.canceled.connect(dialog.queue_free)
	parent.add_child(dialog)
	dialog.popup_centered(Vector2i(520, 160))
	return dialog


## A works command of the shown region; the screens are redrawn after it. A
## `message` callable makes the sentence shown in the works' details.
## NUC1S / ELEC4S: a command of the works' own settings; a refusal is said
## under the works.
static func _own_command(method: String, args: Array, region: int, owner: int) -> Dictionary:
	var done := _command(method, args, region, Callable(), owner)
	if not done.get("ok", false):
		notice = {"id": owner, "text": error_text(done)}
		SandboxWorkspace.changed.emit()
	return done


static func _command(method: String, args: Array, region: int, message: Callable = Callable(), owner: int = -1) -> Dictionary:
	var done: Dictionary = SandboxWorkspace.session.callv(method, [RegionWorkspace.session, region] + args)
	if done.get("ok", false):
		var id := owner if owner >= 0 else (int(args[0]) if not args.is_empty() else -1)
		notice = {"id": id, "text": str(message.call(done)) if message.is_valid() else ""}
		# PH1g: the daily orders no running works takes any more.
		var stopped: Array = done.get("stopped_orders", [])
		if not stopped.is_empty():
			var words: Script = load("res://scripts/great_works_text.gd")
			var said := PackedStringArray()
			for code in stopped:
				said.append(words.order_stopped_text(str(code)))
			notice.text = "\n".join(said)
			SandboxWorkspace.research_notices.append_array(Array(said))
			SandboxWorkspace.notices_changed.emit()
		RegionWorkspace.refresh_view()
		SandboxWorkspace.changed.emit()
	return done
