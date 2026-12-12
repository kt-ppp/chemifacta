extends PanelContainer
## MET1c 「冶金の実験」 (docs/design/met1c-screens.md): samples and their
## conditions (left), the crucible furnace, the retort and the iron assay
## (centre), the research notebook (right). The native MetallurgySession owns
## the bench and its chemistry; experiments are requested as research work
## (RT1: the panel stays as it was until the result arrives). Receiving a
## sample and calculating the iron fraction from recorded weighings are
## immediate. This panel only words the codes and numbers it gets back.
## MET1c-2 (追加 2): every operation can go into one draft (the weighing
## always does; the furnace and the retort do when a draft is open) and is
## requested as one work; 「器具を洗う」; the samples' amounts; what is seen
## of the products; the notebook column's prediction and evidence; the
## estimates are worked out off the main thread (UI3).
const View = preload("res://scripts/research_notebook.gd")
const StudyColumn = preload("res://scripts/study_column.gd")
const Work = preload("res://scripts/research_panel_work.gd")
const Bar = preload("res://scripts/sandbox_bar.gd")
const Uncertainty = preload("res://scripts/uncertainty_text.gd")
const SavedText = preload("res://scripts/saved_text.gd")
const Remote = preload("res://scripts/remote_samples.gd")
const KEY := "metallurgy"
## The region whose warehouse the central laboratory draws from.
const HOME_REGION := 1
## Refusal codes of the bench -> catalog keys (met1c-screens.md 断るとき).
## Codes without a designed sentence show the common input sentence (TODO).
const REFUSALS := {
	"retort_range": "metallurgy_panel.refusal.retort_range",
	"temperature_range": "metallurgy_panel.refusal.temperature_range",
	"acid_short": "metallurgy_panel.refusal.acid_short",
	"ignition_cool": "metallurgy_panel.refusal.ignition_cool",
	"unwashed": "metallurgy_panel.refusal.unwashed",
	"sample_short": "metallurgy_panel.refusal.sample_short",
	"not_reported": "metallurgy_panel.refusal.not_reported",
	"already_received": "metallurgy_panel.refusal.already_received",
	"water": "metallurgy_panel.refusal.water",
	"unsupported": "metallurgy_panel.refusal.unsupported",
	"coal_outside": "metallurgy_panel.refusal.coal_outside",
	"prediction_outside": "metallurgy_panel.refusal.prediction_outside",
	"element_balance": "metallurgy_panel.refusal.element_balance",
	"no_pilot": "metallurgy_panel.refusal.no_pilot",
	"inconsistent": "metallurgy_panel.refusal.inconsistent",
	"wood": "metallurgy_panel.refusal.wood",
	# MET1c-2.
	"glassware": "metallurgy_panel.refusal.glassware",
	"order": "metallurgy_panel.refusal.order",
	"ammonia_short": "metallurgy_panel.refusal.ammonia_short",
	"input": "metallurgy_panel.refusal.input",
	# MET1d-1 (MET1c's leftover): the wash water ran out.
	"water_short": "metallurgy_panel.refusal.water_short",
	# MET3S: the lead and silver items.
	"equilibrium_range": "metallurgy_panel.refusal.equilibrium_range",
	"metal_only": "metallurgy_panel.refusal.metal_only",
	"litharge_only": "metallurgy_panel.refusal.litharge_only",
	"no_carbon": "metallurgy_panel.refusal.no_carbon",
	"pattinson_rich": "metallurgy_panel.refusal.pattinson_rich",
	"pot_cold": "metallurgy_panel.refusal.pot_cold",
	# MET2S-1: the copper sulfide route.
	"matte_grade": "metallurgy_panel.cu.refusal.matte_grade",
	"slag_range": "metallurgy_panel.cu.refusal.slag_range",
	"no_calcine": "metallurgy_panel.cu.refusal.no_calcine",
	"no_matte": "metallurgy_panel.cu.refusal.no_matte",
	# MET4S: the Parkes pot (no designed sentences yet: TODO).
	"parkes_silver_range": "metallurgy_panel.zn.refusal.parkes_silver_range",
	"parkes_zinc_much": "metallurgy_panel.zn.refusal.parkes_zinc_much",
	# MET5S: a bronze with more tin than the model holds (no designed sentence yet: TODO).
	"bronze_tin_much": "metallurgy_panel.tin.refusal.bronze_tin_much",
}
## Ledger material records -> lot names (met1c-screens.md ロットと材料の名前).
const MATERIALS := {
	"material.coal": "metallurgy_panel.name.coal",
	"material.hematite_ore": "metallurgy_panel.name.ore",
	"material.pyrite_ore": "metallurgy_panel.name.pyrite_ore",
	"material.limestone_ore": "metallurgy_panel.name.limestone_ore",
	# CER1d: the washed sand of a sand pit (the warehouse's 「砂」).
	"material.river_sand": "works.item.sand",
	"material.pyrite_cinder": "metallurgy_panel.name.cinder",
	"material.field_sample": "metallurgy_panel.name.field_sample",
	"material.wood": "works.item.wood",
	"material.charcoal": "metallurgy_panel.name.charcoal",
	"material.coke": "metallurgy_panel.name.coke",
	"material.char": "metallurgy_panel.name.char",
	"material.tar_and_loss": "metallurgy_panel.name.tar",
	"material.tar_and_light_oil": "metallurgy_panel.name.tar_and_light_oil",
	"material.carbonization_loss": "metallurgy_panel.name.loss",
	"material.wood_volatiles": "metallurgy_panel.name.wood_volatiles",
	"material.retort_liquor": "metallurgy_panel.name.liquor",
	"material.retort_gas": "metallurgy_panel.name.gas",
	"material.crucible_product": "metallurgy_panel.name.crucible",
	"material.phosphate_rock": "works.item.phosphate_rock",
	"material.bone_ash": "works.item.bone_ash",
	"material.superphosphate": "works.item.superphosphate",
	"material.hydrochloric_acid": "works.item.hydrochloric_acid",
	"material.ammonium_sulfate_crystal": "works.item.ammonium_sulfate",
	# MET3S: the galena ore of a mine, and the lead and silver lots.
	"material.galena_ore": "metallurgy_panel.name.galena",
	"material.lead_bullion": "metallurgy_panel.name.lbullion",
	"material.lead_furnace_residue": "metallurgy_panel.name.lresidue",
	"material.lead_furnace_dust": "metallurgy_panel.name.ldust",
	"material.silver_dore": "metallurgy_panel.name.ldore",
	"material.litharge": "metallurgy_panel.name.llitharge",
	"material.cupel_hearth_lead": "metallurgy_panel.name.lhearth",
	"material.lead_skimmings": "metallurgy_panel.name.lskim",
	"material.litharge_reduction_residue": "metallurgy_panel.name.lredresidue",
	# MET2S-1: the chalcopyrite ore of a mine.
	"material.chalcopyrite_ore": "metallurgy_panel.cu.name.ore",
	# MET4S: the zinc and Parkes lots (and the blende of a mine).
	"material.zinc_blende_ore": "metallurgy_panel.zn.name.blende",
	"material.calamine_ore": "metallurgy_panel.zn.name.calamine",
	"material.roasted_zinc_ore": "metallurgy_panel.zn.name.roasted",
	"material.spelter": "metallurgy_panel.zn.name.spelter",
	"material.zinc_blue_powder": "metallurgy_panel.zn.name.blue_powder",
	"material.zinc_retort_residue": "metallurgy_panel.zn.name.retort_residue",
	"material.parkes_zinc_crust": "metallurgy_panel.zn.name.crust",
	"material.desilvered_lead": "metallurgy_panel.zn.name.desilvered",
	"material.parkes_retort_bullion": "metallurgy_panel.zn.name.retort_bullion",
	"material.dezincing_skimmings": "metallurgy_panel.zn.name.skimmings",
	# GEO1d-4: the dug pegmatite (the ceramics panel's name).
	"material.pegmatite_ore": "ceramics_panel.name.pegmatite",
	# MET5S: the tin and mercury lots.
	"material.tin_ore": "metallurgy_panel.tin.name.lode",
	"material.stream_tin": "metallurgy_panel.tin.name.stream",
	"material.roasted_tin_ore": "metallurgy_panel.tin.name.roasted",
	"material.crude_tin": "metallurgy_panel.tin.name.crude",
	"material.refined_tin": "metallurgy_panel.tin.name.refined",
	"material.tin_slag": "metallurgy_panel.tin.name.slag",
	"material.tin_dross": "metallurgy_panel.tin.name.dross",
	"material.bronze": "metallurgy_panel.tin.name.bronze",
	"material.black_plate": "metallurgy_panel.tin.name.black_plate",
	"material.tinplate": "metallurgy_panel.tin.name.plate",
	"material.pickle_liquor": "metallurgy_panel.tin.name.pickle",
	"material.quicksilver": "metallurgy_panel.hg.name.quicksilver_stock",
	"material.mercury_soot": "metallurgy_panel.hg.name.soot",
	"material.mercury_roast_residue": "metallurgy_panel.hg.name.burnt_ore",
	"material.ethiops": "metallurgy_panel.hg.name.ethiops",
	"material.vermilion": "metallurgy_panel.hg.name.vermilion",
}
## MET1d-1 (decision Q1 A): region 3's coal seams kept apart in the warehouse.
const SEAMS := {"main": "works.seam.main", "pyritic_bench": "works.seam.pyritic_bench"}
## MET1d-1.1 (design 「追加 2」9): the works' items the bench may take.
const WORKS_ITEMS := {"wood": "works.item.wood", "wood_broadleaf": "works.item.wood_broadleaf", "wood_conifer": "works.item.wood_conifer", "charcoal": "works.item.charcoal", "coke": "works.item.coke", "ammonia_liquor": "works.item.liquor", "phosphate_rock": "works.item.phosphate_rock", "bone_ash": "works.item.bone_ash", "superphosphate": "works.item.superphosphate", "hydrochloric_acid": "works.item.hydrochloric_acid", "ammonium_sulfate": "works.item.ammonium_sulfate"}
## Containers named by their role, whatever their material.
const TAGS := {
	"field": "metallurgy_panel.name.field_sample",
	"sample": "metallurgy_panel.name.weighed",
	"product": "metallurgy_panel.name.crucible",
	"residue": "metallurgy_panel.name.pack_residue",
	# MET3S: the lead and silver benches' lots, named by their roles.
	"lbullion": "metallurgy_panel.name.lbullion",
	"lresidue": "metallurgy_panel.name.lresidue",
	"ldust": "metallurgy_panel.name.ldust",
	"ldore": "metallurgy_panel.name.ldore",
	"llitharge": "metallurgy_panel.name.llitharge",
	"lhearth": "metallurgy_panel.name.lhearth",
	"lreduced": "metallurgy_panel.name.lreduced",
	"lredresidue": "metallurgy_panel.name.lredresidue",
	"lcrystal": "metallurgy_panel.name.lcrystal",
	"lenriched": "metallurgy_panel.name.lenriched",
	"lskim": "metallurgy_panel.name.lskim",
	"poorlead": "metallurgy_panel.name.poorlead",
	"richlead": "metallurgy_panel.name.richlead",
	# MET2S-1: the copper sulfide route's lots, named by their roles.
	"calcine": "metallurgy_panel.cu.name.calcine",
	"matte": "metallurgy_panel.cu.name.matte",
	"mslag": "metallurgy_panel.cu.name.mslag",
	"blister": "metallurgy_panel.cu.name.blister",
	"cslag": "metallurgy_panel.cu.name.cslag",
	# MET4S: the zinc and Parkes lots, named by their roles.
	"zroasted": "metallurgy_panel.zn.name.roasted",
	"zspelter": "metallurgy_panel.zn.name.spelter",
	"zpowder": "metallurgy_panel.zn.name.blue_powder",
	"zresidue": "metallurgy_panel.zn.name.retort_residue",
	"zcharge": "metallurgy_panel.zn.name.charge",
	"zcrust": "metallurgy_panel.zn.name.crust",
	"zlead": "metallurgy_panel.zn.name.desilvered",
	"zrecovered": "metallurgy_panel.zn.name.recovered",
	"zrecpowder": "metallurgy_panel.zn.name.recovered_powder",
	"zbullion": "metallurgy_panel.zn.name.retort_bullion",
	"zdross": "metallurgy_panel.zn.name.dross",
	"zrefined": "metallurgy_panel.zn.name.refined",
	"zskim": "metallurgy_panel.zn.name.skimmings",
	# MET5S: the tin and mercury lots, named by their roles.
	"tinroasted": "metallurgy_panel.tin.name.roasted",
	"tincrude": "metallurgy_panel.tin.name.crude",
	"tinslag": "metallurgy_panel.tin.name.slag",
	"tinrough": "metallurgy_panel.tin.name.rough",
	"tinwaste": "metallurgy_panel.tin.name.waste_slag",
	"tinrefined": "metallurgy_panel.tin.name.refined",
	"tindross": "metallurgy_panel.tin.name.dross",
	"tinbronze": "metallurgy_panel.tin.name.bronze",
	"tinskim": "metallurgy_panel.tin.name.skimmings",
	"tinplate": "metallurgy_panel.tin.name.plate",
	"tinliquor": "metallurgy_panel.tin.name.pickle_spent",
	"tinfuel": "metallurgy_panel.name.charcoal",
	"tinscrap": "metallurgy_panel.tin.name.scrap",
	"tinlime": "metallurgy_panel.tin.name.lime",
	"tincopper": "metallurgy_panel.tin.name.copper",
	"tinblack": "metallurgy_panel.tin.name.black_plate",
	"tinpickle": "metallurgy_panel.tin.name.pickle",
	"hgquick": "metallurgy_panel.hg.name.quicksilver",
	"hgsoot": "metallurgy_panel.hg.name.soot",
	"hgburnt": "metallurgy_panel.hg.name.burnt_ore",
	"hgethiops": "metallurgy_panel.hg.name.ethiops",
	"hgvermilion": "metallurgy_panel.hg.name.vermilion",
	"hgresidue": "metallurgy_panel.hg.name.residue",
	"hgsulfur": "metallurgy_panel.hg.name.sulfur",
	# MET6S: the patio heap and the retort.
	"patioamalgam": "metallurgy_panel.patio.name.amalgam",
	"patioquick": "metallurgy_panel.patio.name.washed_quicksilver",
	"patiotailings": "metallurgy_panel.patio.name.tailings",
	"patiodistilled": "metallurgy_panel.patio.name.distilled_quicksilver",
	"patiosilver": "metallurgy_panel.patio.name.silver",
}
## MET5S: the tin and mercury benches' stocks, by ID.
const TIN_STOCK_NAMES := {
	"tin-stream": "metallurgy_panel.tin.name.stream",
	"tin-lode": "metallurgy_panel.tin.name.lode",
	"tin-charcoal": "metallurgy_panel.name.charcoal",
	"tin-scrap-iron": "metallurgy_panel.tin.name.scrap",
	"tin-lime": "metallurgy_panel.tin.name.lime",
	"tin-copper": "metallurgy_panel.tin.name.copper",
	"tin-black-plate": "metallurgy_panel.tin.name.black_plate",
	"tin-pickle": "metallurgy_panel.tin.name.pickle",
	"mercury-ore-rich": "metallurgy_panel.hg.name.ore_rich",
	"mercury-ore-poor": "metallurgy_panel.hg.name.ore_poor",
	"mercury-quicksilver-stock": "metallurgy_panel.hg.name.quicksilver_stock",
	"mercury-sulfur": "metallurgy_panel.hg.name.sulfur",
	# MET6S: the patio bench's stocks.
	"patio-ore-sulfide": "metallurgy_panel.patio.name.ore_sulfide",
	"patio-ore-horn": "metallurgy_panel.patio.name.ore_horn",
	"patio-ore-mixed": "metallurgy_panel.patio.name.ore_mixed",
	"patio-salt": "metallurgy_panel.patio.name.salt",
	"patio-vitriol": "metallurgy_panel.patio.name.vitriol",
	"patio-quicksilver-stock": "metallurgy_panel.hg.name.quicksilver_stock",
}
## MET4S: the zinc bench's stocks, by ID.
const ZINC_STOCK_NAMES := {
	"zinc-blende": "metallurgy_panel.zn.name.blende",
	"zinc-blende-poor": "metallurgy_panel.zn.name.blende_poor",
	"zinc-calamine": "metallurgy_panel.zn.name.calamine",
	"zinc-charcoal": "metallurgy_panel.name.charcoal",
	"zinc-spelter-stock": "metallurgy_panel.zn.name.spelter",
	"zinc-parkes-bullion": "metallurgy_panel.zn.name.parkes_bullion",
}
## MET2S-1: the copper bench's stocks (three ores and three fluxes), by ID.
const COPPER_STOCK_NAMES := {
	"copper-ore-deposit": "metallurgy_panel.cu.name.ore_deposit",
	"copper-ore-rich": "metallurgy_panel.cu.name.ore_rich",
	"copper-ore-pyritic": "metallurgy_panel.cu.name.ore_pyritic",
	"copper-flux-iron": "metallurgy_panel.cu.name.flux_iron",
	"copper-flux-silica": "metallurgy_panel.cu.name.flux_silica",
	"copper-flux-limestone": "metallurgy_panel.cu.name.flux_limestone",
}
## Steps of the draft: [action key (the work's name), button text key].
const STEPS := {
	"sample": ["sample", "metallurgy_panel.weigh"],
	"fire": ["fire_crucible", "metallurgy_panel.crucible.fire"],
	"carbonize": ["carbonize", "metallurgy_panel.retort.run"],
	"clean": ["clean_glassware", "metallurgy_panel.assay.clean"],
	"digest": ["digest", "metallurgy_panel.assay.digest"],
	"ammonia": ["add_ammonia", "metallurgy_panel.assay.ammonia"],
	"filter": ["filter", "metallurgy_panel.assay.filter"],
	"wash": ["wash", "metallurgy_panel.assay.wash"],
	"ignite": ["ignite", "metallurgy_panel.assay.ignite"],
	"weigh": ["weigh", "metallurgy_panel.assay.weigh"],
	"calculate": ["calculate_iron", "metallurgy_panel.assay.calculate"],
	# MET3S: the lead and silver items.
	"fire_lead": ["fire_lead_furnace", "metallurgy_panel.lead.fire"],
	"assay_lead": ["assay_lead", "metallurgy_panel.lead_assay.button"],
	"cupel": ["cupel", "metallurgy_panel.cupel.button"],
	"reduce_litharge": ["reduce_litharge", "metallurgy_panel.reduce.button"],
	"pattinson": ["pattinson", "metallurgy_panel.pattinson.button"],
	# MET2S-1: the copper sulfide items.
	"roast_copper": ["roast_copper", "metallurgy_panel.cu.roast.button"],
	"smelt_matte": ["smelt_matte", "metallurgy_panel.cu.matte.button"],
	"convert_matte": ["convert_matte", "metallurgy_panel.cu.converter.button"],
	# MET4S: the zinc tab.
	"roast_zinc": ["roast_zinc", "metallurgy_panel.zn.roast.button"],
	"distil_zinc": ["distil_zinc", "metallurgy_panel.zn.retort.button"],
	"assay_zinc": ["assay_zinc", "metallurgy_panel.zn.assay.button"],
	"parkes": ["parkes", "metallurgy_panel.zn.parkes.button"],
	"distil_crust": ["distil_crust", "metallurgy_panel.zn.crust.button"],
	"dezinc": ["dezinc", "metallurgy_panel.zn.dezinc.button"],
	# MET5S: the tin and mercury tabs.
	"calcine_tin": ["calcine_tin", "metallurgy_panel.tin.calcine.button"],
	"smelt_tin": ["smelt_tin", "metallurgy_panel.tin.smelt.button"],
	"smelt_tin_slag": ["smelt_tin_slag", "metallurgy_panel.tin.slag.button"],
	"refine_tin": ["refine_tin", "metallurgy_panel.tin.refine.button"],
	"cast_bronze": ["cast_bronze", "metallurgy_panel.tin.bronze.button"],
	"dip_tinplate": ["dip_tinplate", "metallurgy_panel.tin.plate.button"],
	"assay_tin": ["assay_tin", "metallurgy_panel.tin.assay.button"],
	"roast_cinnabar": ["roast_cinnabar", "metallurgy_panel.hg.roast.button"],
	"assay_mercury": ["assay_mercury", "metallurgy_panel.hg.assay.button"],
	"grind_ethiops": ["grind_ethiops", "metallurgy_panel.hg.grind.button"],
	"sublime_vermilion": ["sublime_vermilion", "metallurgy_panel.hg.sublime.button"],
	# MET6S: the patio items on the mercury tab.
	"patio_heap": ["patio_heap", "metallurgy_panel.patio.heap.button"],
	"distil_amalgam": ["distil_amalgam", "metallurgy_panel.patio.distil.button"],
}
## MET5S: a bronze's class (the keys of `BronzeClass`) and its name.
const BRONZE_CLASS_KEYS := {"bronze.gunmetal": "metallurgy_panel.tin.bronze_class.gunmetal", "bronze.bell_metal": "metallurgy_panel.tin.bronze_class.bell_metal", "bronze.speculum": "metallurgy_panel.tin.bronze_class.speculum", "bronze.other": "metallurgy_panel.tin.bronze_class.other"}
## MET5S: what each of the new items warns of (the hazard sentences by name).
const HAZARD_KEYS := {"sulfur_dioxide": "metallurgy_panel.zn.hazard.sulfur_dioxide", "carbon_monoxide": "metallurgy_panel.zn.hazard.carbon_monoxide", "arsenic_fume": "metallurgy_panel.tin.hazard.arsenic_fume", "mercury_vapour": "metallurgy_panel.hg.hazard.mercury_vapour"}
## The lead and silver operations (each one is a work of its own).
const LEAD_KINDS := ["fire_lead", "assay_lead", "cupel", "reduce_litharge", "pattinson", "roast_copper", "smelt_matte", "convert_matte", "roast_zinc", "distil_zinc", "assay_zinc", "parkes", "distil_crust", "dezinc", "calcine_tin", "smelt_tin", "smelt_tin_slag", "refine_tin", "cast_bronze", "dip_tinplate", "assay_tin", "roast_cinnabar", "assay_mercury", "grind_ethiops", "sublime_vermilion", "patio_heap", "distil_amalgam"]
## MET4S: those on the zinc tab (their estimates are worked out only there).
const ZINC_KINDS := ["roast_zinc", "distil_zinc", "assay_zinc", "parkes", "distil_crust", "dezinc"]
## MET5S: those on the tin tab (the third) and the mercury tab (the fourth).
const TIN_KINDS := ["calcine_tin", "smelt_tin", "smelt_tin_slag", "refine_tin", "cast_bronze", "dip_tinplate", "assay_tin"]
const MERCURY_KINDS := ["roast_cinnabar", "assay_mercury", "grind_ethiops", "sublime_vermilion", "patio_heap", "distil_amalgam"]
## The assay's steps (a draft of two or more is named 「鉄の分析」).
const ASSAY_KINDS := ["digest", "ammonia", "filter", "wash", "ignite", "weigh", "calculate"]
## Containers of the standard bench and of received samples (item forms).
const STOCK_TAGS := ["ore", "coal", "charcoal", "poorlead", "richlead", "copperore", "copperflux", "zincstock", "tinstock", "mercurystock"]
const RECEIVED_TAGS := ["field", "received"]
var mode := "lab"
var session: RefCounted
var status: Label
# 左：試料と条件
var sources: OptionButton
var no_samples: Label
var grams: SpinBox
var receive_button: Button
var ship_button: Button
var weigh_button: Button
# 中：操作
var weighed_line: Label
var temperature: SpinBox
var hold: SpinBox
var atmosphere: OptionButton
var pack: SpinBox
var flux: SpinBox
var fire_estimate: Label
var final_temperature: SpinBox
var rate: SpinBox
var retort_hold: SpinBox
var retort_estimate: Label
var acid: SpinBox
var ammonia: SpinBox
var ignite_temperature: SpinBox
var draft: Array = []
var draft_rows: VBoxContainer
var draft_estimate: Label
var iron_line: Label
## MET3S 「鉛の反射炉」「鉛の分析」「灰吹き」「リサージの還元」「Pattinson の鍋」.
var lead_roast_temperature: SpinBox
var lead_air: SpinBox
var lead_roast_hold: SpinBox
var lead_react_temperature: SpinBox
var lead_so2: SpinBox
var lead_react_hold: SpinBox
var cupel_temperature: SpinBox
var cupel_air: SpinBox
var reduce_temperature: SpinBox
var pattinson_start: SpinBox
var pattinson_pot: SpinBox
var copper_roast_temperature: SpinBox
var copper_air: SpinBox
var copper_roast_hold: SpinBox
var copper_matte_hold: SpinBox
var copper_flux_iron: SpinBox
var copper_flux_silica: SpinBox
var copper_flux_limestone: SpinBox
var copper_convert_silica: SpinBox
var lead_line: Label
## MET4S 「亜鉛」 tab.
var operation_tabs: TabBar
var zinc_roast_temperature: SpinBox
var zinc_air: SpinBox
var zinc_roast_hold: SpinBox
var zinc_retort_temperature: SpinBox
var zinc_condenser: SpinBox
var zinc_retort_hold: SpinBox
var parkes_zinc: SpinBox
var zinc_line: Label
## MET5S 「スズ」 and 「水銀」 tabs.
var tin_calcine_temperature: SpinBox
var tin_air: SpinBox
var tin_calcine_hold: SpinBox
var tin_smelt_temperature: SpinBox
var tin_smelt_hold: SpinBox
var tin_slag_temperature: SpinBox
var tin_slag_hold: SpinBox
var tin_refine_temperature: SpinBox
var tin_refine_hold: SpinBox
var tin_bronze_temperature: SpinBox
var tin_bronze_hold: SpinBox
var tin_copper: SpinBox
var tin_plate_temperature: SpinBox
var tin_plate_hold: SpinBox
var tin_line: Label
var tin_class_line: Label
var tin_class_note: Label
var hg_roast_temperature: SpinBox
var hg_condenser: SpinBox
var hg_air: SpinBox
var hg_roast_hold: SpinBox
var hg_sulfur: SpinBox
var hg_sublime_temperature: SpinBox
var hg_sublime_hold: SpinBox
var patio_days: SpinBox
var patio_temperature: SpinBox
var patio_salt: SpinBox
var patio_vitriol: SpinBox
var patio_mercury: SpinBox
var patio_retort: SpinBox
var hg_line: Label
## The estimate label of each of the lead and silver items (name -> label).
var _lead_estimates := {}
var results: VBoxContainer
var pending_line: Label
# 右：研究ノート
var claim: LineEdit
var predicted: SpinBox
var predicted_label: Label
var tolerance: SpinBox
var role: OptionButton
var records: VBoxContainer
var study_line: Label
var study_limits: Label
var study_column: RefCounted
## NOTE2d: 「空試験も行う」 of the iron fraction.
var iron_blank: CheckBox
var _working := false
var _preparing: Label
## The latest run shown (the operations column scrolls to a new result).
var _shown_run := ""
var _operations_scroll: ScrollContainer
var _estimated := {}
var _sources: Array = []
## The day the estimates were worked out on (their result day moves with it).
var _day := 0
var _pending_text := ""
## UI3 estimates being worked out: name -> {key, stage, ticket}.
var _estimating := {}

## Placed under the screen heading over a dimmed screen (overlay_panel.gd).
static func open(parent: Node, context: String = "lab") -> Control:
	var panel := new()
	panel.theme = preload("res://themes/instrument.tres")
	panel.mode = context
	panel.name = "MetallurgyPanel"
	preload("res://scripts/overlay_panel.gd").mount(parent, panel)
	return panel


## The name of a lot by its container's role (tag) or its ledger material.
static func lot_name(tag: String, material: Variant) -> String:
	if TAGS.has(tag): return str(TranslationServer.translate(TAGS[tag]))
	var key := str(MATERIALS.get(str(material), ""))
	return str(TranslationServer.translate(key)) if not key.is_empty() else ""


## MET1d-1: the name of a warehouse lot (`warehouse_lots_in`): a coal seam's
## lot by its seam (「石炭（主層）」), else by its material.
static func warehouse_lot_name(lot: Dictionary) -> String:
	var seam := str(lot.get("seam", ""))
	if SEAMS.has(seam): return str(TranslationServer.translate(SEAMS[seam]))
	# MET1d-1.1: the works' wood, charcoal and coke by their warehouse names.
	var item := str(lot.get("item", ""))
	if WORKS_ITEMS.has(item): return str(TranslationServer.translate(WORKS_ITEMS[item]))
	return lot_name("", lot.get("material"))


## The sentence of a refused metallurgy or research command.
static func refusal_text(response: Dictionary) -> String:
	var error: Dictionary = response.get("error", {})
	var code := str(error.get("code", ""))
	var remote := Remote.refusal_text(response)
	if not remote.is_empty(): return remote
	if str(error.get("kind", "")) == "metallurgy" and REFUSALS.has(code):
		var text := str(TranslationServer.translate(REFUSALS[code]))
		if code == "temperature_range" or code == "equilibrium_range":
			return text % [int(error.get("low_c", 25)), int(error.get("high_c", 0))]
		if code == "pot_cold": return text % int(error.get("above_c", 0))
		return text
	return Work.ResearchJobs.refusal_text(response)


func _ready() -> void:
	session = NotebookWorkspace.ensure_metallurgy()
	session.open_bench()
	var shell := View.column(self)
	shell.add_theme_constant_override("separation", 10)
	var header := View.row(shell)
	header.add_child(View.label(tr("metallurgy_panel.title"), "PanelTitle"))
	var spacer := Control.new()
	spacer.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	header.add_child(spacer)
	View.button(header, tr("recovery_panel.ready.button"), func():
		var owner_screen := get_parent().get_parent()
		if owner_screen.has_method("refresh"): owner_screen.refresh()
		get_parent().queue_free()).name = "CloseMetallurgyPanel"
	var body := View.row(shell)
	body.size_flags_vertical = Control.SIZE_EXPAND_FILL
	body.add_theme_constant_override("separation", 16)
	_build_samples(_column(body, 350, "MetallurgySamplesScroll"))
	_build_operations(_column(body, 440, "MetallurgyOperationsScroll"))
	_build_notebook(_column(body, 320, "MetallurgyNotebookScroll"))
	status = View.label("", "NoteLabel", true)
	status.name = "MetallurgyStatus"
	shell.add_child(status)
	# The panel follows the world: a result that arrives is shown at once.
	SandboxWorkspace.changed.connect(_world_changed)
	refresh()


func _world_changed() -> void:
	if is_inside_tree() and not _working: refresh()


func _column(parent: Node, width: int, node_name: String) -> VBoxContainer:
	var scroll := View.scrollbox(parent)
	scroll.name = node_name
	scroll.custom_minimum_size.x = width
	if node_name == "MetallurgyNotebookScroll": scroll.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	if node_name == "MetallurgyOperationsScroll": _operations_scroll = scroll
	var content := View.column(scroll)
	content.add_theme_constant_override("separation", 6)
	return content


## A number input under its label; the label shows the value through `key`
## (「温度 %d ℃」「量り取る量 %s g」...).
func _number(parent: Node, key: String, minimum: float, maximum: float, increment: float, initial: float, node_name: String, decimals: int = 2) -> SpinBox:
	var text := View.label("", "NoteLabel", true)
	parent.add_child(text)
	var control := SpinBox.new()
	control.name = node_name
	control.min_value = minimum
	control.max_value = maximum
	control.step = increment
	control.value = initial
	control.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	parent.add_child(control)
	var render := func(value: float):
		var template := tr(key)
		text.text = template % (int(round(value)) if template.contains("%d") else _number_text(value, decimals))
		# Only the estimate whose steps changed is worked out again (cached by
		# its steps and the bench's record).
		_refresh_estimates()
	control.value_changed.connect(render)
	text.text = tr(key) % (int(round(initial)) if tr(key).contains("%d") else _number_text(initial, decimals))
	return control


static func _number_text(value: float, decimals: int = 2) -> String:
	var shown := "%.*f" % [decimals, value]
	if shown.contains("."): shown = shown.rstrip("0").rstrip(".")
	return shown


func _build_samples(left: VBoxContainer) -> void:
	left.add_child(View.label(tr("metallurgy_panel.column.samples"), "SectionTitle"))
	left.add_child(View.label(tr("metallurgy_panel.samples"), "NoteLabel"))
	sources = OptionButton.new()
	sources.name = "MetallurgySources"
	sources.fit_to_longest_item = false
	sources.clip_text = true
	sources.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	sources.custom_minimum_size = Vector2(100, 28)
	sources.item_selected.connect(func(_index: int): _render_source())
	left.add_child(sources)
	no_samples = View.label(tr("metallurgy_panel.no_samples"), "MutedLabel", true)
	no_samples.name = "MetallurgyNoSamples"
	left.add_child(no_samples)
	receive_button = View.button(left, tr("metallurgy_panel.receive"), receive)
	receive_button.name = "ReceiveSurveySample"
	ship_button = View.button(left, tr("adv_panel.remote.ship"), ship)
	ship_button.name = "ShipRemoteSample"
	ship_button.visible = false
	grams = _number(left, "metallurgy_panel.weigh_amount", 0.01, 100, 0.01, 0.5, "WeighGrams")
	weigh_button = View.button(left, tr("metallurgy_panel.weigh"), func(): weigh())
	weigh_button.name = "WeighSample"
	# The draft: the weighing and any operation after it, requested as one.
	left.add_child(HSeparator.new())
	left.add_child(View.label(tr("research_work.draft.title"), "NoteLabel"))
	draft_rows = VBoxContainer.new()
	draft_rows.name = "MetallurgyDraft"
	draft_rows.add_theme_constant_override("separation", 2)
	left.add_child(draft_rows)
	draft_estimate = _estimate_label(left, "DraftEstimate")
	var actions := View.row(left)
	actions.name = "DraftActions"
	View.button(actions, tr("research_work.draft.request"), request_draft).name = "DraftRequest"
	View.button(actions, tr("research_work.draft.clear"), clear_draft).name = "DraftClear"


func _estimate_label(parent: Node, node_name: String) -> Label:
	var label := View.label("", "MutedLabel", true)
	label.name = node_name
	parent.add_child(label)
	return label


func _build_operations(center: VBoxContainer) -> void:
	center.add_child(View.label(tr("metallurgy_panel.column.operations"), "SectionTitle"))
	weighed_line = View.label("", "MonoLabel", true)
	weighed_line.name = "WeighedSample"
	center.add_child(weighed_line)
	center.add_child(HSeparator.new())
	# MET4S: the 「亜鉛」 tab beside the items there were before.
	operation_tabs = TabBar.new()
	operation_tabs.name = "MetallurgyTabs"
	operation_tabs.add_tab(tr("metallurgy_panel.zn.tab_other"))
	operation_tabs.add_tab(tr("metallurgy_panel.zn.tab"))
	operation_tabs.add_tab(tr("metallurgy_panel.tin.tab"))
	operation_tabs.add_tab(tr("metallurgy_panel.hg.tab"))
	center.add_child(operation_tabs)
	var general := View.column(center)
	general.name = "MetallurgyGeneralItems"
	general.add_theme_constant_override("separation", 6)
	var zinc := View.column(center)
	zinc.name = "MetallurgyZincItems"
	zinc.add_theme_constant_override("separation", 6)
	zinc.visible = false
	var tin := View.column(center)
	tin.name = "MetallurgyTinItems"
	tin.add_theme_constant_override("separation", 6)
	tin.visible = false
	var mercury := View.column(center)
	mercury.name = "MetallurgyMercuryItems"
	mercury.add_theme_constant_override("separation", 6)
	mercury.visible = false
	operation_tabs.tab_changed.connect(func(index: int):
		general.visible = index == 0
		zinc.visible = index == 1
		tin.visible = index == 2
		mercury.visible = index == 3
		_refresh_estimates())
	_build_general(general)
	_build_zinc(zinc)
	_build_tin(tin)
	_build_mercury(mercury)
	# 結果
	pending_line = View.label("", "NoteLabel", true)
	pending_line.name = "MetallurgyPending"
	center.add_child(pending_line)
	results = VBoxContainer.new()
	results.name = "MetallurgyResults"
	results.add_theme_constant_override("separation", 2)
	center.add_child(results)


## The items of the first tab: furnace, retort, assays, lead, silver, copper.
func _build_general(center: VBoxContainer) -> void:
	# るつぼ炉
	center.add_child(View.label(tr("metallurgy_panel.crucible.title"), "SectionTitle"))
	center.add_child(View.label(tr("metallurgy_panel.crucible.description"), "MutedLabel", true))
	temperature = _number(center, "metallurgy_panel.crucible.temperature", 25, 1500, 5, 1000, "FurnaceTemperature")
	hold = _number(center, "metallurgy_panel.crucible.hold", 0, 1440, 5, 60, "FurnaceHold")
	atmosphere = OptionButton.new()
	atmosphere.name = "FurnaceAtmosphere"
	atmosphere.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	View.add_option(atmosphere, tr("metallurgy_panel.crucible.air"), "air")
	View.add_option(atmosphere, tr("metallurgy_panel.crucible.charcoal"), "charcoal")
	atmosphere.item_selected.connect(func(_index: int):
		_estimated.clear()
		refresh())
	center.add_child(atmosphere)
	pack = _number(center, "metallurgy_panel.crucible.pack", 0.5, 50, 0.5, 10, "PackGrams")
	flux = _number(center, "metallurgy_panel.crucible.flux", 0, 50, 0.1, 0, "FluxGrams")
	fire_estimate = _estimate_label(center, "FireEstimate")
	View.button(center, tr("metallurgy_panel.crucible.fire"), fire).name = "FireCrucible"
	center.add_child(View.label(tr("metallurgy_panel.crucible.note"), "MutedLabel", true))
	center.add_child(View.label(tr("metallurgy_panel.fuel_note"), "MutedLabel", true))
	center.add_child(HSeparator.new())
	# 乾留
	center.add_child(View.label(tr("metallurgy_panel.retort.title"), "SectionTitle"))
	center.add_child(View.label(tr("metallurgy_panel.retort.description"), "MutedLabel", true))
	final_temperature = _number(center, "metallurgy_panel.retort.final", 300, 1100, 10, 500, "RetortFinal")
	rate = _number(center, "metallurgy_panel.retort.rate", 0.5, 30, 0.5, 10, "RetortRate")
	retort_hold = _number(center, "metallurgy_panel.retort.hold", 0, 600, 5, 60, "RetortHold")
	retort_estimate = _estimate_label(center, "RetortEstimate")
	View.button(center, tr("metallurgy_panel.retort.run"), carbonize).name = "Carbonize"
	center.add_child(View.label(tr("metallurgy_panel.retort.heat_note"), "MutedLabel", true))
	center.add_child(View.label(tr("metallurgy_panel.retort.tar_note"), "MutedLabel", true))
	center.add_child(View.label(tr("metallurgy_panel.fuel_note"), "MutedLabel", true))
	center.add_child(HSeparator.new())
	# 鉄の分析（下書きの手順にして続けて依頼する）
	center.add_child(View.label(tr("metallurgy_panel.assay.title"), "SectionTitle"))
	center.add_child(View.label(tr("metallurgy_panel.assay.description"), "MutedLabel", true))
	acid = _number(center, "metallurgy_panel.assay.acid", 1, 100, 1, 10, "AcidMl")
	View.button(center, tr("metallurgy_panel.assay.digest"), func(): add_step("digest")).name = "AssayDigest"
	ammonia = _number(center, "metallurgy_panel.assay.ammonia_ml", 0.5, 50, 0.5, 6, "AmmoniaMl")
	View.button(center, tr("metallurgy_panel.assay.ammonia"), func(): add_step("ammonia")).name = "AssayAmmonia"
	var row := View.row(center)
	View.button(row, tr("metallurgy_panel.assay.filter"), func(): add_step("filter")).name = "AssayFilter"
	View.button(row, tr("metallurgy_panel.assay.wash"), func(): add_step("wash")).name = "AssayWash"
	ignite_temperature = _number(center, "metallurgy_panel.crucible.temperature", 300, 1200, 10, 900, "IgniteTemperature")
	var row_2 := View.row(center)
	View.button(row_2, tr("metallurgy_panel.assay.ignite"), func(): add_step("ignite")).name = "AssayIgnite"
	View.button(row_2, tr("metallurgy_panel.assay.weigh"), func(): add_step("weigh")).name = "AssayWeigh"
	View.button(center, tr("metallurgy_panel.assay.calculate"), calculate).name = "AssayCalculate"
	iron_blank = StudyColumn.blank_check(center, "AssayBlank")
	View.button(center, tr("metallurgy_panel.assay.clean"), func(): add_step("clean")).name = "AssayClean"
	iron_line = View.label("", "MonoLabel", true)
	iron_line.name = "IronFraction"
	center.add_child(iron_line)
	center.add_child(HSeparator.new())
	_build_lead_and_silver(center)
	_build_copper_sulfide(center)


## MET3S: the lead and silver items, each laid out like the crucible furnace
## (title, description, inputs, the estimate, the button, the notes).
func _build_lead_and_silver(center: VBoxContainer) -> void:
	# 鉛の反射炉（焙焼と反応）
	center.add_child(View.label(tr("metallurgy_panel.lead.title"), "SectionTitle"))
	center.add_child(View.label(tr("metallurgy_panel.lead.description"), "MutedLabel", true))
	lead_roast_temperature = _number(center, "metallurgy_panel.lead.roast_temperature", 500, 626, 5, 580, "LeadRoastTemperature")
	lead_air = _number(center, "metallurgy_panel.lead.air", 0, 150, 5, 50, "LeadAir")
	lead_roast_hold = _number(center, "metallurgy_panel.lead.roast_hold", 0, 600, 5, 60, "LeadRoastHold")
	lead_react_temperature = _number(center, "metallurgy_panel.lead.react_temperature", 527, 926, 5, 800, "LeadReactTemperature")
	lead_so2 = _number(center, "metallurgy_panel.lead.so2", 0.001, 0.49, 0.001, 0.05, "LeadSo2", 3)
	lead_react_hold = _number(center, "metallurgy_panel.lead.react_hold", 0, 600, 5, 60, "LeadReactHold")
	_lead_estimates["fire_lead"] = _estimate_label(center, "LeadFireEstimate")
	View.button(center, tr("metallurgy_panel.lead.fire"), func(): lead_step("fire_lead")).name = "FireLead"
	center.add_child(View.label(tr("metallurgy_panel.lead.note_heat"), "MutedLabel", true))
	center.add_child(View.label(tr("metallurgy_panel.lead.note_source"), "MutedLabel", true))
	center.add_child(View.label(tr("metallurgy_panel.lead.safety"), "MutedLabel", true))
	center.add_child(HSeparator.new())
	# 鉛の分析
	center.add_child(View.label(tr("metallurgy_panel.lead_assay.title"), "SectionTitle"))
	center.add_child(View.label(tr("metallurgy_panel.lead_assay.description"), "MutedLabel", true))
	_lead_estimates["assay_lead"] = _estimate_label(center, "LeadAssayEstimate")
	View.button(center, tr("metallurgy_panel.lead_assay.button"), func(): lead_step("assay_lead")).name = "AssayLead"
	lead_line = View.label("", "MonoLabel", true)
	lead_line.name = "LeadFraction"
	center.add_child(lead_line)
	center.add_child(HSeparator.new())
	# 灰吹き（銀の試金）
	center.add_child(View.label(tr("metallurgy_panel.cupel.title"), "SectionTitle"))
	center.add_child(View.label(tr("metallurgy_panel.cupel.description"), "MutedLabel", true))
	cupel_temperature = _number(center, "metallurgy_panel.cupel.temperature", 850, 1000, 5, 950, "CupelTemperature")
	cupel_air = _number(center, "metallurgy_panel.cupel.air", 5, 150, 5, 120, "CupelAir")
	_lead_estimates["cupel"] = _estimate_label(center, "CupelEstimate")
	View.button(center, tr("metallurgy_panel.cupel.button"), func(): lead_step("cupel")).name = "Cupel"
	center.add_child(View.label(tr("metallurgy_panel.silver.note_heat"), "MutedLabel", true))
	center.add_child(View.label(tr("metallurgy_panel.silver.safety"), "MutedLabel", true))
	center.add_child(HSeparator.new())
	# リサージの還元
	center.add_child(View.label(tr("metallurgy_panel.reduce.title"), "SectionTitle"))
	center.add_child(View.label(tr("metallurgy_panel.reduce.description"), "MutedLabel", true))
	reduce_temperature = _number(center, "metallurgy_panel.reduce.temperature", 527, 726, 5, 650, "ReduceTemperature")
	_lead_estimates["reduce_litharge"] = _estimate_label(center, "ReduceEstimate")
	View.button(center, tr("metallurgy_panel.reduce.button"), func(): lead_step("reduce_litharge")).name = "ReduceLitharge"
	center.add_child(View.label(tr("metallurgy_panel.silver.note_heat"), "MutedLabel", true))
	center.add_child(HSeparator.new())
	# Pattinson の鍋（結晶で銀を寄せる）
	center.add_child(View.label(tr("metallurgy_panel.pattinson.title"), "SectionTitle"))
	center.add_child(View.label(tr("metallurgy_panel.pattinson.description"), "MutedLabel", true))
	pattinson_start = _number(center, "metallurgy_panel.pattinson.start", 328, 900, 5, 400, "PattinsonStart")
	pattinson_pot = _number(center, "metallurgy_panel.pattinson.pot", 250, 330, 1, 315, "PattinsonPot")
	_lead_estimates["pattinson"] = _estimate_label(center, "PattinsonEstimate")
	View.button(center, tr("metallurgy_panel.pattinson.button"), func(): lead_step("pattinson")).name = "Pattinson"
	center.add_child(View.label(tr("metallurgy_panel.pattinson.note_limit"), "MutedLabel", true))
	center.add_child(View.label(tr("metallurgy_panel.silver.note_heat"), "MutedLabel", true))
	center.add_child(View.label(tr("metallurgy_panel.silver.safety"), "MutedLabel", true))
	center.add_child(HSeparator.new())


## MET2S-1: the copper sulfide items (roast, matte furnace, converter), laid
## out as the lead items are; their notes stand here once, not under results.
func _build_copper_sulfide(center: VBoxContainer) -> void:
	center.add_child(HSeparator.new())
	center.add_child(View.label(tr("metallurgy_panel.cu.roast.title"), "SectionTitle"))
	center.add_child(View.label(tr("metallurgy_panel.cu.roast.description"), "MutedLabel", true))
	copper_roast_temperature = _number(center, "metallurgy_panel.cu.roast.temperature", 500, 726, 5, 517, "CopperRoastTemperature")
	copper_air = _number(center, "metallurgy_panel.cu.roast.air", 0, 150, 5, 50, "CopperAir")
	copper_roast_hold = _number(center, "metallurgy_panel.cu.roast.hold", 0, 1440, 5, 60, "CopperRoastHold")
	_lead_estimates["roast_copper"] = _estimate_label(center, "CopperRoastEstimate")
	View.button(center, tr("metallurgy_panel.cu.roast.button"), func(): lead_step("roast_copper")).name = "RoastCopper"
	center.add_child(View.label(tr("metallurgy_panel.cu.note_heat"), "MutedLabel", true))
	center.add_child(HSeparator.new())
	center.add_child(View.label(tr("metallurgy_panel.cu.matte.title"), "SectionTitle"))
	center.add_child(View.label(tr("metallurgy_panel.cu.matte.description"), "MutedLabel", true))
	copper_flux_iron = _number(center, "metallurgy_panel.cu.matte.flux_iron_input", 0, 2000, 1, 50, "CopperFluxIron", 1)
	copper_flux_silica = _number(center, "metallurgy_panel.cu.matte.flux_silica_input", 0, 2000, 1, 0, "CopperFluxSilica", 1)
	copper_flux_limestone = _number(center, "metallurgy_panel.cu.matte.flux_limestone_input", 0, 2000, 1, 20, "CopperFluxLimestone", 1)
	copper_matte_hold = _number(center, "metallurgy_panel.cu.matte.hold", 0, 1440, 5, 30, "CopperMatteHold")
	_lead_estimates["smelt_matte"] = _estimate_label(center, "CopperMatteEstimate")
	View.button(center, tr("metallurgy_panel.cu.matte.button"), func(): lead_step("smelt_matte")).name = "SmeltMatte"
	center.add_child(View.label(tr("metallurgy_panel.cu.note_heat"), "MutedLabel", true))
	center.add_child(HSeparator.new())
	center.add_child(View.label(tr("metallurgy_panel.cu.converter.title"), "SectionTitle"))
	center.add_child(View.label(tr("metallurgy_panel.cu.converter.description"), "MutedLabel", true))
	copper_convert_silica = _number(center, "metallurgy_panel.cu.converter.silica_input", 0, 2000, 1, 100, "CopperConvertSilica", 1)
	_lead_estimates["convert_matte"] = _estimate_label(center, "CopperConverterEstimate")
	View.button(center, tr("metallurgy_panel.cu.converter.button"), func(): lead_step("convert_matte")).name = "ConvertMatte"
	center.add_child(View.label(tr("metallurgy_panel.cu.note_converter"), "MutedLabel", true))
	center.add_child(View.label(tr("metallurgy_panel.cu.note_silver"), "MutedLabel", true))


## MET4S: the zinc items: roast, retort, assay, then the Parkes pots, each
## with its hazards beside the button.
func _build_zinc(center: VBoxContainer) -> void:
	center.add_child(View.label(tr("metallurgy_panel.zn.description"), "MutedLabel", true))
	zinc_roast_temperature = _number(center, "metallurgy_panel.zn.temperature", 400, 1000, 5, 900, "ZincRoastTemperature")
	zinc_air = _number(center, "metallurgy_panel.lead.air", 0, 150, 5, 130, "ZincAir")
	zinc_roast_hold = _number(center, "metallurgy_panel.zn.hold", 0, 24, 0.5, 4, "ZincRoastHold", 1)
	_zinc_item(center, "roast_zinc", "ZincRoastEstimate", ["sulfur_dioxide"])
	center.add_child(HSeparator.new())
	zinc_retort_temperature = _number(center, "metallurgy_panel.zn.temperature", 800, 1300, 5, 1100, "ZincRetortTemperature")
	zinc_condenser = _number(center, "metallurgy_panel.zn.condenser", 327, 827, 5, 500, "ZincCondenser")
	zinc_retort_hold = _number(center, "metallurgy_panel.zn.hold", 0, 24, 0.5, 6, "ZincRetortHold", 1)
	_zinc_item(center, "distil_zinc", "ZincRetortEstimate", ["carbon_monoxide", "zinc_vapour"])
	center.add_child(HSeparator.new())
	_zinc_item(center, "assay_zinc", "ZincAssayEstimate", [])
	zinc_line = View.label("", "MonoLabel", true)
	zinc_line.name = "ZincFraction"
	center.add_child(zinc_line)
	center.add_child(HSeparator.new())
	parkes_zinc = _number(center, "metallurgy_panel.zn.zinc", 0.001, 100, 0.001, 0.009, "ParkesZinc", 3)
	_zinc_item(center, "parkes", "ParkesEstimate", ["lead_fume"])
	center.add_child(HSeparator.new())
	_zinc_item(center, "distil_crust", "ZincCrustEstimate", ["zinc_vapour", "lead_fume"])
	center.add_child(HSeparator.new())
	_zinc_item(center, "dezinc", "DezincEstimate", ["lead_fume"])
	center.add_child(HSeparator.new())


## MET5S: the tin items: calcine, smelt, slag, refine, bronze, tinplate and assay, each with its
## hazards beside the button. Their charges are the weighed sample (and what each takes from the
## stocks by itself).
func _build_tin(center: VBoxContainer) -> void:
	center.add_child(View.label(tr("metallurgy_panel.tin.description"), "MutedLabel", true))
	tin_calcine_temperature = _number(center, "metallurgy_panel.zn.temperature", 500, 900, 5, 700, "TinCalcineTemperature")
	tin_air = _number(center, "metallurgy_panel.lead.air", 0, 150, 5, 130, "TinAir")
	tin_calcine_hold = _number(center, "metallurgy_panel.zn.hold", 0, 24, 0.5, 2, "TinCalcineHold", 1)
	_extra_item(center, "calcine_tin", "TinCalcineEstimate", ["arsenic_fume", "sulfur_dioxide"])
	center.add_child(HSeparator.new())
	tin_smelt_temperature = _number(center, "metallurgy_panel.zn.temperature", 1100, 1450, 5, 1250, "TinSmeltTemperature")
	tin_smelt_hold = _number(center, "metallurgy_panel.zn.hold", 0, 24, 0.5, 4, "TinSmeltHold", 1)
	_extra_item(center, "smelt_tin", "TinSmeltEstimate", ["carbon_monoxide"])
	center.add_child(HSeparator.new())
	tin_slag_temperature = _number(center, "metallurgy_panel.zn.temperature", 1100, 1450, 5, 1250, "TinSlagTemperature")
	tin_slag_hold = _number(center, "metallurgy_panel.zn.hold", 0, 24, 0.5, 4, "TinSlagHold", 1)
	_extra_item(center, "smelt_tin_slag", "TinSlagEstimate", ["carbon_monoxide"])
	center.add_child(HSeparator.new())
	tin_refine_temperature = _number(center, "metallurgy_panel.zn.temperature", 200, 450, 5, 300, "TinRefineTemperature")
	tin_refine_hold = _number(center, "metallurgy_panel.zn.hold", 0, 24, 0.5, 2, "TinRefineHold", 1)
	_extra_item(center, "refine_tin", "TinRefineEstimate", [])
	center.add_child(HSeparator.new())
	tin_bronze_temperature = _number(center, "metallurgy_panel.zn.temperature", 1000, 1300, 5, 1150, "TinBronzeTemperature")
	tin_bronze_hold = _number(center, "metallurgy_panel.zn.hold", 0, 24, 0.5, 1, "TinBronzeHold", 1)
	tin_copper = _number(center, "metallurgy_panel.tin.copper", 0.01, 2000, 0.01, 10, "TinBronzeCopper")
	_extra_item(center, "cast_bronze", "TinBronzeEstimate", [])
	center.add_child(HSeparator.new())
	tin_plate_temperature = _number(center, "metallurgy_panel.zn.temperature", 200, 350, 5, 280, "TinPlateTemperature")
	tin_plate_hold = _number(center, "metallurgy_panel.zn.hold", 0, 24, 0.5, 1, "TinPlateHold", 1)
	_extra_item(center, "dip_tinplate", "TinPlateEstimate", [])
	center.add_child(HSeparator.new())
	_extra_item(center, "assay_tin", "TinAssayEstimate", [])
	tin_line = View.label("", "MonoLabel", true)
	tin_line.name = "TinFraction"
	center.add_child(tin_line)
	tin_class_line = View.label("", "MonoLabel", true)
	tin_class_line.name = "BronzeClass"
	center.add_child(tin_class_line)
	tin_class_note = View.label(tr("metallurgy_panel.tin.bronze_class.note"), "MutedLabel", true)
	tin_class_note.name = "BronzeClassNote"
	center.add_child(tin_class_note)
	tin_class_note.visible = false
	center.add_child(HSeparator.new())


## MET5S: the mercury items: roast, assay, grind and sublime.
func _build_mercury(center: VBoxContainer) -> void:
	center.add_child(View.label(tr("metallurgy_panel.hg.description"), "MutedLabel", true))
	hg_roast_temperature = _number(center, "metallurgy_panel.zn.temperature", 450, 850, 5, 650, "MercuryRoastTemperature")
	hg_condenser = _number(center, "metallurgy_panel.zn.condenser", 25, 200, 5, 100, "MercuryCondenser")
	hg_air = _number(center, "metallurgy_panel.lead.air", 0, 150, 5, 130, "MercuryAir")
	hg_roast_hold = _number(center, "metallurgy_panel.zn.hold", 0, 24, 0.5, 2, "MercuryRoastHold", 1)
	_extra_item(center, "roast_cinnabar", "MercuryRoastEstimate", ["mercury_vapour", "sulfur_dioxide"])
	center.add_child(HSeparator.new())
	_extra_item(center, "assay_mercury", "MercuryAssayEstimate", ["mercury_vapour"])
	hg_line = View.label("", "MonoLabel", true)
	hg_line.name = "MercuryFraction"
	center.add_child(hg_line)
	center.add_child(HSeparator.new())
	hg_sulfur = _number(center, "metallurgy_panel.hg.sulfur", 0.01, 200, 0.01, 2, "MercurySulfur")
	_extra_item(center, "grind_ethiops", "MercuryGrindEstimate", ["mercury_vapour"])
	center.add_child(HSeparator.new())
	hg_sublime_temperature = _number(center, "metallurgy_panel.zn.temperature", 500, 750, 5, 600, "MercurySublimeTemperature")
	hg_sublime_hold = _number(center, "metallurgy_panel.zn.hold", 0, 24, 0.5, 3, "MercurySublimeHold", 1)
	_extra_item(center, "sublime_vermilion", "MercurySublimeEstimate", ["mercury_vapour", "sulfur_dioxide"])
	center.add_child(HSeparator.new())
	# MET6S: the silver patio heap and the retort of its amalgam.
	center.add_child(View.label(tr("metallurgy_panel.patio.description"), "MutedLabel", true))
	patio_days = _number(center, "metallurgy_panel.patio.days", 1, 90, 1, 28, "PatioDays")
	patio_temperature = _number(center, "metallurgy_panel.zn.temperature", -10, 45, 1, 20, "PatioTemperature")
	patio_salt = _number(center, "metallurgy_panel.patio.salt", 0.5, 10, 0.1, 4, "PatioSalt", 1)
	patio_vitriol = _number(center, "metallurgy_panel.patio.vitriol", 0, 1, 0.01, 0.2, "PatioVitriol", 2)
	patio_mercury = _number(center, "metallurgy_panel.patio.mercury", 1, 20, 0.5, 7, "PatioMercury", 1)
	_extra_item(center, "patio_heap", "PatioHeapEstimate", ["mercury_vapour"])
	center.add_child(HSeparator.new())
	patio_retort = _number(center, "metallurgy_panel.zn.temperature", 400, 800, 10, 600, "PatioRetortTemperature")
	_extra_item(center, "distil_amalgam", "PatioDistilEstimate", ["mercury_vapour"])
	center.add_child(HSeparator.new())


func _extra_item(center: VBoxContainer, kind: String, estimate_name: String, hazards: Array) -> void:
	_lead_estimates[kind] = _estimate_label(center, estimate_name)
	View.button(center, tr(str(STEPS[kind][1])), func(): lead_step(kind)).name = str(BUTTON_NAMES[kind])
	for hazard: String in hazards:
		var line := View.label(tr(str(HAZARD_KEYS[hazard])), "MutedLabel", true)
		line.name = "Hazard_%s_%s" % [kind, hazard]
		center.add_child(line)


func _zinc_item(center: VBoxContainer, kind: String, estimate_name: String, hazards: Array) -> void:
	_lead_estimates[kind] = _estimate_label(center, estimate_name)
	View.button(center, tr(str(STEPS[kind][1])), func(): lead_step(kind)).name = str(BUTTON_NAMES[kind])
	for hazard: String in hazards:
		var line := View.label(tr("metallurgy_panel.zn.hazard." + hazard), "MutedLabel", true)
		line.name = "ZincHazard_%s_%s" % [kind, hazard]
		center.add_child(line)


func _lead_step(kind: String) -> Dictionary:
	match kind:
		"fire_lead":
			return {"kind": "fire_lead", "roast_c": lead_roast_temperature.value, "air_percent": lead_air.value, "roast_minutes": lead_roast_hold.value,
				"react_c": lead_react_temperature.value, "so2_atm": lead_so2.value, "react_minutes": lead_react_hold.value}
		"cupel": return {"kind": "cupel", "hearth_c": cupel_temperature.value, "air_percent": cupel_air.value}
		"reduce_litharge": return {"kind": "reduce_litharge", "furnace_c": reduce_temperature.value}
		"pattinson": return {"kind": "pattinson", "start_c": pattinson_start.value, "pot_c": pattinson_pot.value}
		"roast_copper": return {"kind": "roast_copper", "roast_c": copper_roast_temperature.value, "air_percent": copper_air.value, "hold_minutes": copper_roast_hold.value}
		"smelt_matte": return {"kind": "smelt_matte", "iron_flux_grams": copper_flux_iron.value, "silica_grams": copper_flux_silica.value, "limestone_grams": copper_flux_limestone.value, "hold_minutes": copper_matte_hold.value}
		"convert_matte": return {"kind": "convert_matte", "silica_grams": copper_convert_silica.value}
		"roast_zinc": return {"kind": "roast_zinc", "furnace_c": zinc_roast_temperature.value, "air_percent": zinc_air.value, "hold_hours": zinc_roast_hold.value}
		"distil_zinc": return {"kind": "distil_zinc", "charge_c": zinc_retort_temperature.value, "condenser_c": zinc_condenser.value, "hold_hours": zinc_retort_hold.value}
		"parkes": return {"kind": "parkes", "zinc_grams": parkes_zinc.value}
		"calcine_tin": return {"kind": "calcine_tin", "furnace_c": tin_calcine_temperature.value, "air_percent": tin_air.value, "hold_hours": tin_calcine_hold.value}
		"smelt_tin": return {"kind": "smelt_tin", "furnace_c": tin_smelt_temperature.value, "hold_hours": tin_smelt_hold.value}
		"smelt_tin_slag": return {"kind": "smelt_tin_slag", "furnace_c": tin_slag_temperature.value, "hold_hours": tin_slag_hold.value}
		"refine_tin": return {"kind": "refine_tin", "bath_c": tin_refine_temperature.value, "hold_hours": tin_refine_hold.value}
		"cast_bronze": return {"kind": "cast_bronze", "melt_c": tin_bronze_temperature.value, "hold_hours": tin_bronze_hold.value, "copper_grams": tin_copper.value}
		"dip_tinplate": return {"kind": "dip_tinplate", "bath_c": tin_plate_temperature.value, "hold_hours": tin_plate_hold.value}
		"roast_cinnabar": return {"kind": "roast_cinnabar", "furnace_c": hg_roast_temperature.value, "condenser_c": hg_condenser.value, "air_percent": hg_air.value, "hold_hours": hg_roast_hold.value}
		"grind_ethiops": return {"kind": "grind_ethiops", "sulfur_grams": hg_sulfur.value}
		"sublime_vermilion": return {"kind": "sublime_vermilion", "retort_c": hg_sublime_temperature.value, "hold_hours": hg_sublime_hold.value}
		"patio_heap": return {"kind": "patio_heap", "days": patio_days.value, "temperature_c": patio_temperature.value, "salt_percent": patio_salt.value, "vitriol_percent": patio_vitriol.value, "mercury_ratio": patio_mercury.value}
		"distil_amalgam": return {"kind": "distil_amalgam", "retort_c": patio_retort.value}
	return {"kind": kind}


## A lead or silver operation: requested at once on the weighed sample, or
## added after the draft's steps when a draft is open (one work with them).
func lead_step(kind: String) -> Dictionary:
	if not draft.is_empty():
		_add(_lead_step(kind))
		return {"ok": true, "draft": true}
	return _request([_lead_step(kind)], str(STEPS[kind][0]), find_child(str(BUTTON_NAMES[kind]), true, false))


const BUTTON_NAMES := {"fire_lead": "FireLead", "assay_lead": "AssayLead", "cupel": "Cupel", "reduce_litharge": "ReduceLitharge", "pattinson": "Pattinson", "roast_copper": "RoastCopper", "smelt_matte": "SmeltMatte", "convert_matte": "ConvertMatte", "roast_zinc": "RoastZinc", "distil_zinc": "DistilZinc", "assay_zinc": "AssayZinc", "parkes": "ParkesDesilver", "distil_crust": "DistilZincCrust", "dezinc": "DezincLead", "calcine_tin": "CalcineTin", "smelt_tin": "SmeltTin", "smelt_tin_slag": "SmeltTinSlag", "refine_tin": "RefineTin", "cast_bronze": "CastBronze", "dip_tinplate": "DipTinplate", "assay_tin": "AssayTin", "roast_cinnabar": "RoastCinnabar", "assay_mercury": "AssayMercury", "grind_ethiops": "GrindEthiops", "sublime_vermilion": "SublimeVermilion", "patio_heap": "PatioHeap", "distil_amalgam": "DistilAmalgam"}


func _build_notebook(right: VBoxContainer) -> void:
	right.add_child(View.label(tr("recovery_panel.ready.label_10"), "SectionTitle"))
	study_column = StudyColumn.new(_study_spec())
	study_column.build(right)
	_alias_study_column()
	right.add_child(HSeparator.new())
	records = VBoxContainer.new()
	records.name = "MetallurgyRecords"
	records.add_theme_constant_override("separation", 6)
	right.add_child(records)


## What the shared research column needs of this screen (NOTE2d).
func _study_spec() -> Dictionary:
	return {
		"names": {"claim": "MetallurgyClaim", "add": "MetallurgyAddClaim", "predicted": "MetallurgyPredicted", "tolerance": "MetallurgyTolerance", "predict": "MetallurgyPredict", "role": "MetallurgyEvidenceRole", "link": "MetallurgyEvidence", "stage": "MetallurgyStage", "limits": "MetallurgyLimits"},
		"claim_id": _claim_id,
		"set_claim": func(id: int): session.set_claim(id),
		"result": _notebook_result,
		"own": func(record: Dictionary): return _metallurgy_method(str(record.metadata.get("method", ""))),
		"source": evidence_source,
		"number": {"spin": {"min": 0, "max": 100, "step": 0.1, "suffix": "%", "value": 30},
			"tolerance": {"min": 0.1, "max": 50, "step": 0.1, "suffix": "%", "value": 2},
			"label": func(v: float): return tr(PREDICT_KEYS[_fraction_target()]) % v,
			"statement": func(v: float): return SavedText.metallurgy_prediction(v, _fraction_target()),
			"unit": func(): return "Fraction", "scale": func(): return 0.01},
	}


const PREDICT_KEYS := {"iron": "metallurgy_panel.predict_iron", "lead": "metallurgy_panel.predict_lead", "silver": "metallurgy_panel.predict_silver", "zinc": "metallurgy_panel.zn.predict", "tin": "metallurgy_panel.tin.predict", "mercury": "metallurgy_panel.hg.predict"}


## MET3S.1: what the prediction is of: the fraction of the reading the claim
## is compared with (lead or silver fraction), else the iron fraction.
func _fraction_target() -> String:
	if study_column == null: return "iron"
	var found: Variant = StudyColumn.datum_of(study_column._baseline_source())
	if found is Dictionary and found.has("Measurement"):
		match str(found.Measurement.get("instrument", "")):
			"met-lead-analysis": return "lead"
			"met-silver-analysis": return "silver"
			"met-zinc-analysis": return "zinc"
			"met-tin-analysis": return "tin"
			"met-mercury-analysis": return "mercury"
	return "iron"


func _alias_study_column() -> void:
	claim = study_column.claim
	role = study_column.role
	study_line = study_column.study_line
	study_limits = study_column.study_limits
	predicted_label = study_column.predicted_label
	predicted = study_column.predicted
	tolerance = study_column.tolerance


# --- the samples ---------------------------------------------------------

## The sources of the list: survey samples, warehouse lots, bench lots.
func _source_items() -> Array:
	var items: Array = []
	var world: Variant = RegionWorkspace.session
	if SandboxWorkspace.active and world != null and world.has_method("metallurgy_samples"):
		var surveyed: Dictionary = world.metallurgy_samples()
		for sample: Dictionary in surveyed.get("samples", []):
			items.append({"kind": "survey", "id": int(sample.id),
				"text": tr("metallurgy_panel.sample_survey") % [tr("metallurgy_panel.name.field_sample"), RegionWorkspace.region_name(HOME_REGION), int(sample.day)]})
	items.append_array(Remote.items(tr("metallurgy_panel.name.field_sample"), RegionWorkspace.region_name))
	if SandboxWorkspace.active and SandboxWorkspace.session != null and world != null:
		var stored: Dictionary = SandboxWorkspace.session.warehouse_lots_in(world, HOME_REGION)
		for lot: Dictionary in stored.get("lots", []):
			items.append({"kind": "warehouse", "key": str(lot.key), "kg": float(lot.kg),
				"text": tr("metallurgy_panel.sample_warehouse") % [warehouse_lot_name(lot), _kg_text(float(lot.kg))]})
	var state: Dictionary = session.get_state()
	var bench: Variant = state.get("bench")
	var copper_items: Array = []
	var zinc_items: Array = []
	var extra_items: Array = []
	if bench is Dictionary:
		for lot: Dictionary in bench.get("lots", []):
			if str(lot.tag) == "copperflux": continue
			var name := tr(COPPER_STOCK_NAMES[str(lot.id)]) if COPPER_STOCK_NAMES.has(str(lot.id)) else lot_name(str(lot.tag), lot.get("material"))
			if ZINC_STOCK_NAMES.has(str(lot.id)): name = tr(ZINC_STOCK_NAMES[str(lot.id)])
			if TIN_STOCK_NAMES.has(str(lot.id)): name = tr(TIN_STOCK_NAMES[str(lot.id)])
			if name.is_empty(): continue
			var item := {"kind": "bench", "id": str(lot.id), "name": name, "text": bench_item(str(lot.tag), name, float(lot.get("kg", 0.0)))}
			# MET2S-1: the copper ores follow the older stocks (the first item is what the screen opens on).
			if COPPER_STOCK_NAMES.has(str(lot.id)): copper_items.append(item)
			elif ZINC_STOCK_NAMES.has(str(lot.id)): zinc_items.append(item)
			elif TIN_STOCK_NAMES.has(str(lot.id)): extra_items.append(item)
			else: items.append(item)
	items.append_array(copper_items)
	items.append_array(zinc_items)
	items.append_array(extra_items)
	return items


## MET1c-2 the bench's lots: 「%s（受け取った試料、%s g）」「%s（標準の試料、%s g）」
## 「%s（%s g）」.
static func bench_item(tag: String, name: String, kg: float) -> String:
	var shown := _mass_g(kg)
	if tag in RECEIVED_TAGS: return str(TranslationServer.translate("metallurgy_panel.item_received")) % [name, shown]
	if tag in STOCK_TAGS: return str(TranslationServer.translate("metallurgy_panel.item_standard")) % [name, shown]
	return str(TranslationServer.translate("metallurgy_panel.item_lot")) % [name, shown]


## Grams to the balance's 0.1 mg, without trailing zeros.
static func _mass_g(kg: float) -> String:
	var shown := "%.4f" % (kg * 1000.0)
	return Bar.grouped(shown.rstrip("0").rstrip("."))


static func _kg_text(kg: float) -> String:
	return Bar.grouped(_number_text(snappedf(kg, 0.001))) if kg < 1000.0 else Bar.grouped(str(int(round(kg))))


func _render_sources() -> void:
	var items := _source_items()
	var chosen: Variant = View.value(sources) if sources.item_count > 0 else null
	if JSON.stringify(items) == JSON.stringify(_sources): return
	_sources = items
	sources.clear()
	for index in items.size():
		View.add_option(sources, str(items[index].text), JSON.stringify([items[index].kind, items[index].get("id", items[index].get("key", ""))]))
	if chosen != null: View.choose(sources, chosen)
	_render_source()


func _source() -> Dictionary:
	if sources.selected < 0 or sources.selected >= _sources.size(): return {}
	return _sources[sources.selected]


func _render_source() -> void:
	var item := _source()
	sources.tooltip_text = str(item.get("text", ""))
	# A refusal about the sample chosen before no longer applies.
	if status != null and status.text != _pending_text: status.text = ""
	no_samples.visible = _sources.is_empty()
	sources.visible = not _sources.is_empty()
	receive_button.visible = str(item.get("kind", "")) == "survey" or Remote.is_remote(item)
	ship_button.visible = Remote.at_station(item)
	ship_button.text = Remote.ship_text(item)
	_refresh_estimates()


## 「調査の試料を受け取る」 (immediate: the sample is put on the bench).
func receive() -> Dictionary:
	var item := _source()
	var response: Dictionary
	if Remote.is_remote(item):
		response = session.receive_remote_sample(SandboxWorkspace.session, int(item.region), int(item.survey_id))
	elif str(item.get("kind", "")) == "survey":
		response = session.receive_survey_sample(RegionWorkspace.session, int(item.id))
	else:
		return {"ok": false}
	_after_immediate(response)
	if response.get("ok", false): _choose_bench(str(response.lot))
	return response


## RES2b 「送る」: a sample kept at a research station goes to the central laboratory.
func ship() -> Dictionary:
	var response := Remote.ship(_source())
	_after_immediate(response)
	return response


func _choose_bench(id: String) -> void:
	_render_sources()
	View.choose(sources, JSON.stringify(["bench", id]))
	_render_source()


## 「試料を量り取る」: the weighing goes into the draft (MET1c-2), from a
## bench lot. A survey sample is received first; warehouse grams move to the
## bench first (immediate).
func weigh() -> Dictionary:
	var item := _source()
	var from := ""
	match str(item.get("kind", "")):
		"survey", "remote":
			var received := receive()
			if not received.get("ok", false): return received
			from = str(received.lot)
		"warehouse":
			var moved: Dictionary = session.receive_warehouse_lot(SandboxWorkspace.session, RegionWorkspace.session, HOME_REGION, str(item.key), grams.value)
			_after_immediate(moved)
			if not moved.get("ok", false): return moved
			from = str(moved.lot)
			_choose_bench(from)
		"bench":
			from = str(item.id)
		_:
			return {"ok": false}
	var name := str(_source().get("name", ""))
	_add({"kind": "sample", "from": from, "grams": grams.value, "name": name})
	return {"ok": true, "draft": true}


# --- the operations -------------------------------------------------------

func _fire_steps() -> Array:
	return [{"kind": "fire", "temperature_c": temperature.value, "hold_minutes": hold.value,
		"packed": str(View.value(atmosphere)) == "charcoal", "pack_grams": pack.value, "flux_grams": flux.value}]


func _retort_steps() -> Array:
	return [{"kind": "carbonize", "final_c": final_temperature.value, "rate_c_per_min": rate.value, "hold_minutes": retort_hold.value}]


## 「るつぼ炉で焼く」: requested at once, or after the draft's steps when a
## draft is open (one work with the weighing before it).
func fire() -> Dictionary:
	if not draft.is_empty():
		_add(_fire_steps()[0])
		return {"ok": true, "draft": true}
	return _request(_fire_steps(), "fire_crucible", find_child("FireCrucible", true, false))


func carbonize() -> Dictionary:
	if not draft.is_empty():
		_add(_retort_steps()[0])
		return {"ok": true, "draft": true}
	return _request(_retort_steps(), "carbonize", find_child("Carbonize", true, false))


func _assay_step(kind: String) -> Dictionary:
	match kind:
		"digest": return {"kind": "digest", "acid_ml": acid.value}
		"ammonia": return {"kind": "ammonia", "ml": ammonia.value}
		"ignite": return {"kind": "ignite", "temperature_c": ignite_temperature.value}
	return {"kind": kind}


## An assay step goes into the draft (requested together, 「依頼する」).
func add_step(kind: String) -> void:
	_add(_assay_step(kind))


func _add(step: Dictionary) -> void:
	draft.append(step)
	_estimated.erase("draft")
	_render_draft()
	_refresh_estimates()


## The draft's steps for the bench (the display name of a weighing's lot is
## the screen's own).
func _draft_steps() -> Array:
	var steps: Array = []
	for step: Dictionary in draft:
		var copy := step.duplicate()
		copy.erase("name")
		steps.append(copy)
	return steps


## The work's name: the furnace or the retort when it has one, else an
## assay of two or more steps is 「鉄の分析」, else its one step.
static func draft_action(steps: Array) -> String:
	var assay_steps := 0
	for step: Dictionary in steps:
		var kind := StudyColumn.kind_of(step)
		if kind in ["fire", "carbonize"] or kind in LEAD_KINDS: return str(STEPS[kind][0])
		if kind in ASSAY_KINDS: assay_steps += 1
	if assay_steps >= 2: return "iron_assay"
	for step: Dictionary in steps:
		if StudyColumn.kind_of(step) != "sample": return str(STEPS[StudyColumn.kind_of(step)][0])
	return "sample"


func remove_step(index: int) -> void:
	if index < 0 or index >= draft.size(): return
	draft.remove_at(index)
	_estimated.erase("draft")
	_render_draft()
	_refresh_estimates()


func clear_draft() -> void:
	draft.clear()
	_estimated.erase("draft")
	_render_draft()
	_refresh_estimates()


func request_draft() -> Dictionary:
	if draft.is_empty(): return {"ok": false}
	var steps := _draft_steps()
	var response := _request(steps, draft_action(steps), find_child("DraftActions", true, false))
	if response.get("ok", false):
		draft.clear()
		_render_draft()
	return response


## 「鉄の割合を計算する」: with a draft, the last step of it (recorded with the
## weighing); else at once from the assay's recorded weighings.
func calculate() -> Dictionary:
	# NOTE2d: a blank takes bench time, so with one the calculation is part
	# of a work.
	if iron_blank.button_pressed:
		add_step("calculate")
		_add(StudyColumn.blank_step({"kind": "calculate"}))
		return {"ok": true, "draft": true}
	if not draft.is_empty():
		add_step("calculate")
		return {"ok": true, "draft": true}
	var response: Dictionary = session.calculate_iron()
	_after_immediate(response)
	return response


func _step_text(step: Dictionary) -> String:
	var kind := str(step.kind)
	if kind == "blank": return View.blank_text(_step_text(step.of))
	var name := tr(str(STEPS[kind][1]))
	match kind:
		"sample": return name + "　" + tr("metallurgy_panel.product") % [str(step.get("name", "")), _number_text(float(step.grams))]
		"fire": return name + "　" + tr("metallurgy_panel.crucible.temperature") % int(round(float(step.temperature_c))) + "　" + tr("metallurgy_panel.crucible.charcoal" if bool(step.packed) else "metallurgy_panel.crucible.air")
		"carbonize": return name + "　" + tr("metallurgy_panel.retort.final") % int(round(float(step.final_c)))
		"digest": return name + "　" + tr("metallurgy_panel.assay.acid") % _number_text(float(step.acid_ml))
		"ammonia": return name + "　" + tr("metallurgy_panel.assay.ammonia_ml") % _number_text(float(step.ml))
		"ignite": return name + "　" + tr("metallurgy_panel.crucible.temperature") % int(round(float(step.temperature_c)))
		"fire_lead": return name + "　" + tr("metallurgy_panel.lead.roast_temperature") % int(round(float(step.roast_c))) + "　" + tr("metallurgy_panel.lead.react_temperature") % int(round(float(step.react_c)))
		"cupel": return name + "　" + tr("metallurgy_panel.cupel.temperature") % int(round(float(step.hearth_c)))
		"reduce_litharge": return name + "　" + tr("metallurgy_panel.reduce.temperature") % int(round(float(step.furnace_c)))
		"pattinson": return name + "　" + tr("metallurgy_panel.pattinson.pot") % int(round(float(step.pot_c)))
		"roast_copper": return name + "　" + tr("metallurgy_panel.cu.roast.temperature") % int(round(float(step.roast_c))) + "　" + tr("metallurgy_panel.cu.roast.air") % int(round(float(step.air_percent)))
		"smelt_matte": return name + "　" + tr("metallurgy_panel.cu.matte.hold") % _number_text(float(step.hold_minutes))
		"roast_zinc": return name + "　" + tr("metallurgy_panel.zn.temperature") % int(round(float(step.furnace_c)))
		"distil_zinc": return name + "　" + tr("metallurgy_panel.zn.temperature") % int(round(float(step.charge_c))) + "　" + tr("metallurgy_panel.zn.condenser") % int(round(float(step.condenser_c)))
		"parkes": return name + "　" + tr("metallurgy_panel.zn.zinc") % _number_text(float(step.zinc_grams))
		"calcine_tin": return name + "　" + tr("metallurgy_panel.zn.temperature") % int(round(float(step.furnace_c)))
		"smelt_tin", "smelt_tin_slag": return name + "　" + tr("metallurgy_panel.zn.temperature") % int(round(float(step.furnace_c)))
		"refine_tin", "dip_tinplate": return name + "　" + tr("metallurgy_panel.zn.temperature") % int(round(float(step.bath_c)))
		"cast_bronze": return name + "　" + tr("metallurgy_panel.zn.temperature") % int(round(float(step.melt_c))) + "　" + tr("metallurgy_panel.tin.copper") % _number_text(float(step.copper_grams))
		"roast_cinnabar": return name + "　" + tr("metallurgy_panel.zn.temperature") % int(round(float(step.furnace_c))) + "　" + tr("metallurgy_panel.zn.condenser") % int(round(float(step.condenser_c)))
		"grind_ethiops": return name + "　" + tr("metallurgy_panel.hg.sulfur") % _number_text(float(step.sulfur_grams))
		"sublime_vermilion": return name + "　" + tr("metallurgy_panel.zn.temperature") % int(round(float(step.retort_c)))
		"patio_heap": return name + "　" + tr("metallurgy_panel.patio.days") % int(round(float(step.days)))
		"distil_amalgam": return name + "　" + tr("metallurgy_panel.zn.temperature") % int(round(float(step.retort_c)))
	return name


func _render_draft() -> void:
	for child in draft_rows.get_children():
		draft_rows.remove_child(child)
		child.queue_free()
	for index in draft.size():
		var line := View.row(draft_rows)
		line.name = "DraftStep_%d" % (index + 1)
		var text := View.label(tr("research_work.draft.number") % (index + 1) + " " + _step_text(draft[index]), "MonoLabel", true)
		line.add_child(text)
		var remove := View.button(line, tr("research_work.draft.remove"), remove_step.bind(index))
		remove.name = "DraftRemove_%d" % (index + 1)


# --- research work ------------------------------------------------------------

## Request `steps` as research work named by `action` (RT1). Outside the
## sandbox's research time the steps are carried out at once.
func _request(steps: Array, action: String, anchor: Control = null) -> Dictionary:
	var text := JSON.stringify(steps)
	if not Work.active():
		var worked: Dictionary = session.work_now(text)
		if worked.get("ok", false):
			worked = session.restore_json(str(worked.stages.back()), NotebookWorkspace.notebook)
		_worked(worked)
		return worked
	if SandboxWorkspace.background_compute:
		var begun := Work.start_request(session, KEY, "steps", [text], action, 1, func(response: Dictionary) -> void:
			_working = false
			if is_instance_valid(_preparing): _preparing.queue_free()
			_preparing = null
			if not is_inside_tree(): return
			Work.lock(self, false, ["CloseMetallurgyPanel"])
			_worked(response))
		if begun.get("ok", false):
			_working = true
			Work.lock(self, true, ["CloseMetallurgyPanel"])
			_preparing = Work.ResearchJobs.preparing_label(anchor if anchor != null else pending_line)
		else:
			status.text = refusal_text(begun)
		return begun
	var worked: Dictionary = session.work_now(text)
	if not worked.get("ok", false):
		_worked(worked)
		return worked
	var requested := SandboxWorkspace.research_request_panel(KEY, str(worked.before), worked.stages, action)
	if not requested.get("ok", false):
		requested["error"] = requested.get("error", {})
		requested.error["message"] = Work.ResearchJobs.refusal_text(requested)
	_worked(requested)
	return requested


func _worked(response: Dictionary) -> void:
	_estimated.clear()
	if response.get("ok", false):
		status.text = ""
		refresh()
	else:
		refresh()
		status.text = refusal_text(response)


func _after_immediate(response: Dictionary) -> void:
	_estimated.clear()
	_sources = []
	refresh()
	status.text = "" if response.get("ok", false) else refusal_text(response)


## 「見込み：%s（第 %d 日に結果）」 of `steps` (empty when they cannot run).
## UI3: with background compute the steps are carried out on a copy and the
## research estimate is worked out off the main thread (both replay the
## bench's record); the label is filled when they are done (`_process`).
func _estimate(name: String, steps: Array) -> String:
	if steps.is_empty():
		_discard_estimate(name)
		return ""
	var key := JSON.stringify(steps) + str(session.export_json().length()) + "@" + str(_day)
	if _estimated.has(name) and _estimated[name][0] == key: return _estimated[name][1]
	if SandboxWorkspace.background_compute and SandboxWorkspace.session != null:
		if str(_estimating.get(name, {}).get("key", "")) == key: return ""
		_discard_estimate(name)
		var begun: Dictionary = session.start_estimate(JSON.stringify(steps))
		if begun.get("ok", false):
			_estimating[name] = {"key": key, "stage": "steps", "ticket": int(begun.ticket)}
			set_process(true)
		return ""
	var text := ""
	var worked: Dictionary = session.work_now(JSON.stringify(steps))
	if worked.get("ok", false):
		text = Work.estimate_text(SandboxWorkspace.research_estimate_panel(KEY, str(worked.before), worked.stages))
	_estimated[name] = [key, text]
	return text


func _process(_delta: float) -> void:
	if _estimating.is_empty():
		set_process(false)
		return
	for name: String in _estimating.keys():
		var running: Dictionary = _estimating[name]
		if str(running.stage) == "steps":
			var worked: Dictionary = session.poll_estimate(int(running.ticket))
			if worked.get("pending", false): continue
			var begun: Dictionary = SandboxWorkspace.session.start_research_estimate_panel(KEY, 1, str(worked.get("before", "")), JSON.stringify(worked.get("stages", []))) if worked.get("ok", false) else {}
			if not begun.get("ok", false):
				_estimated_done(name, str(running.key), "")
				continue
			running["stage"] = "research"
			running["ticket"] = int(begun.ticket)
		else:
			var estimate: Dictionary = SandboxWorkspace.session.poll_research_estimate_panel(int(running.ticket))
			if estimate.get("pending", false): continue
			_estimated_done(name, str(running.key), Work.estimate_text(estimate))


func _estimated_done(name: String, key: String, text: String) -> void:
	_estimating.erase(name)
	_estimated[name] = [key, text]
	var label: Label = _estimate_labels().get(name)
	if label != null and Work.pending(KEY).is_empty() and not _working:
		label.text = text
		label.visible = not text.is_empty()


func _discard_estimate(name: String) -> void:
	var running: Dictionary = _estimating.get(name, {})
	if running.is_empty(): return
	_estimating.erase(name)
	if str(running.stage) == "steps":
		session.discard_estimate(int(running.ticket))
	elif SandboxWorkspace.session != null:
		SandboxWorkspace.session.discard_research_estimate_panel(int(running.ticket))


func _exit_tree() -> void:
	for name: String in _estimating.keys().duplicate(): _discard_estimate(name)


func _estimate_labels() -> Dictionary:
	var labels := {"fire": fire_estimate, "retort": retort_estimate, "draft": draft_estimate}
	labels.merge(_lead_estimates)
	return labels


## The estimates of the furnace and the retort alone (no draft open) and of
## the draft.
func _refresh_estimates() -> void:
	if draft_estimate == null or fire_estimate == null or retort_estimate == null: return
	var shown := Work.active() and Work.pending(KEY).is_empty() and not _working
	var steps := {"fire": _fire_steps() if draft.is_empty() else [], "retort": _retort_steps() if draft.is_empty() else [], "draft": _draft_steps()}
	for kind: String in _lead_estimates:
		var on_show: bool = (not kind in ZINC_KINDS or operation_tabs.current_tab == 1) and (not kind in TIN_KINDS or operation_tabs.current_tab == 2) and (not kind in MERCURY_KINDS or operation_tabs.current_tab == 3)
		steps[kind] = [_lead_step(kind)] if draft.is_empty() and on_show else []
	var labels := _estimate_labels()
	for name: String in labels:
		var label: Label = labels[name]
		label.text = _estimate(name, steps[name]) if shown else ""
		label.visible = shown and not label.text.is_empty()


# --- the notebook -------------------------------------------------------------

func create_claim() -> Dictionary:
	return study_column.create_claim()


func predict() -> Dictionary:
	return study_column.predict()


func link_evidence() -> Dictionary:
	return study_column.link_evidence()


## The claim this panel works on (0: none yet).
func _claim_id() -> int:
	var id: Variant = session.get_state().get("claim")
	return int(id) if id != null else 0


func _claim() -> Dictionary:
	return study_column.claim_item()


func _notebook_result(response: Dictionary) -> Dictionary:
	status.text = "" if response.get("ok", false) else str(response.get("error", {}).get("message", ""))
	refresh()
	return response


## The newest metallurgy record's reading the evidence links, and its
## rationale original: the iron fraction of an assay, else the first
## product weighed in a furnace or retort run.
func evidence_source() -> Dictionary:
	if NotebookWorkspace.notebook == null: return {}
	var listed: Array = NotebookWorkspace.notebook.get_state().get("records", [])
	for index in range(listed.size() - 1, -1, -1):
		var record: Dictionary = listed[index]
		var method := str(record.metadata.get("method", ""))
		if not _metallurgy_method(method): continue
		var rationale := ""
		var found: Dictionary = {}
		for step_index in record.steps.size():
			var step: Dictionary = record.steps[step_index]
			var measured: Array = step.report.get("measurements", [])
			for datum in measured.size():
				var instrument := str(measured[datum].get("instrument", ""))
				if instrument == "met-iron-analysis":
					return {"source": {"record": record.metadata.id, "step": step_index, "datum": {"Measurement": datum}}, "rationale": SavedText.METALLURGY_ASSAY}
				if instrument == "met-lead-analysis":
					return {"source": {"record": record.metadata.id, "step": step_index, "datum": {"Measurement": datum}}, "rationale": SavedText.METALLURGY_LEAD_ASSAY}
				if instrument == "met-zinc-analysis":
					return {"source": {"record": record.metadata.id, "step": step_index, "datum": {"Measurement": datum}}, "rationale": SavedText.METALLURGY_ZINC_ASSAY}
				if instrument == "met-tin-analysis":
					return {"source": {"record": record.metadata.id, "step": step_index, "datum": {"Measurement": datum}}, "rationale": SavedText.METALLURGY_TIN_ASSAY}
				if instrument == "met-mercury-analysis":
					return {"source": {"record": record.metadata.id, "step": step_index, "datum": {"Measurement": datum}}, "rationale": SavedText.METALLURGY_MERCURY_ASSAY}
				if instrument == "met-silver-analysis":
					return {"source": {"record": record.metadata.id, "step": step_index, "datum": {"Measurement": datum}}, "rationale": SavedText.METALLURGY_SILVER_ASSAY}
				if found.is_empty() and step.operation is Dictionary and step.operation.has("WeighLot"):
					found = {"record": record.metadata.id, "step": step_index, "datum": {"Measurement": datum}}
		if found.is_empty(): continue
		if method.begins_with(SavedText.METALLURGY_CRUCIBLE.split("{")[0]): rationale = SavedText.METALLURGY_RATIONALE_CRUCIBLE
		elif method.begins_with(SavedText.METALLURGY_RETORT.split("{")[0]): rationale = SavedText.METALLURGY_RATIONALE_RETORT
		else: continue
		return {"source": found, "rationale": rationale}
	return {}


func _render_records() -> void:
	for child in records.get_children():
		records.remove_child(child)
		child.queue_free()
	var notebook: RefCounted = NotebookWorkspace.notebook
	if notebook == null: return
	var dates: Dictionary = SandboxWorkspace.session.research_record_dates() if SandboxWorkspace.active and SandboxWorkspace.session != null and SandboxWorkspace.session.has_method("research_record_dates") else {}
	var shown := 0
	var listed: Array = notebook.get_state().get("records", [])
	for index in range(listed.size() - 1, -1, -1):
		var record: Dictionary = listed[index]
		var method := str(record.metadata.get("method", ""))
		if not _metallurgy_method(method): continue
		var id := int(record.metadata.id)
		var line := View.label(SavedText.display(method), "", true)
		line.name = "MetallurgyRecord_%d" % id
		records.add_child(line)
		var span: Variant = dates.get("records", {}).get(str(id))
		if span is Dictionary:
			var when := View.label(tr("research_work.notebook.dates") % [int(span.started_day), int(span.completed_day)], "MutedLabel")
			when.name = "MetallurgyRecordDates_%d" % id
			records.add_child(when)
		shown += 1
		if shown >= 6: break
	# This panel's claim and how far its evidence goes (the notebook's stages).
	study_column.render()


static func _metallurgy_method(method: String) -> bool:
	return method == SavedText.METALLURGY_ASSAY or method.begins_with(SavedText.METALLURGY_CRUCIBLE.split("{")[0]) or method.begins_with(SavedText.METALLURGY_RETORT.split("{")[0]) or method.begins_with(SavedText.WORK_PANEL_NAME.format({"panel": KEY, "action": ""}))


# --- the bench ----------------------------------------------------------------

func refresh() -> void:
	if session == null: return
	if SandboxWorkspace.active: _day = int(SandboxWorkspace.state().get("day", 0))
	var state: Dictionary = session.get_state()
	var job := Work.pending(KEY)
	Work.lock(self, not job.is_empty() or _working, ["CloseMetallurgyPanel"])
	pending_line.text = Work.pending_text(job) if not job.is_empty() else ""
	pending_line.visible = not pending_line.text.is_empty()
	# As the other panels: the waiting work is said on the status line too.
	if not job.is_empty(): status.text = pending_line.text
	elif status.text == _pending_text: status.text = ""
	_pending_text = pending_line.text
	_render_sources()
	pack.get_parent().get_child(pack.get_index() - 1).visible = str(View.value(atmosphere)) == "charcoal"
	pack.visible = str(View.value(atmosphere)) == "charcoal"
	var weighed: Variant = state.get("weighed")
	weighed_line.text = ""
	if weighed is Dictionary and weighed.get("reading") is Dictionary:
		weighed_line.text = tr("metallurgy_panel.product") % [tr("metallurgy_panel.name.weighed"), _grams(weighed.reading)]
	weighed_line.visible = not weighed_line.text.is_empty()
	_render_iron(state.get("assay"))
	_render_lead(state.get("lead_assay"))
	_render_zinc(state.get("zinc_assay"))
	_render_tin(state.get("tin_assay"))
	_render_mercury(state.get("mercury_assay"))
	_render_results(state.get("last_run"))
	# A result that has just arrived is brought into view.
	var run := JSON.stringify(state.get("last_run"))
	if run != _shown_run and not _shown_run.is_empty() and state.get("last_run") is Dictionary:
		_scroll_to_results.call_deferred()
	_shown_run = run
	_render_records()
	_refresh_estimates()


func _scroll_to_results() -> void:
	# The rows have their size after the next layout: the results are the
	# column's end, so it is scrolled to its end then.
	for index in range(2):
		if not is_inside_tree(): return
		await get_tree().process_frame
	if is_instance_valid(_operations_scroll):
		_operations_scroll.scroll_vertical = int(_operations_scroll.get_v_scroll_bar().max_value)


static func _grams(reading: Dictionary) -> String:
	var shown := "%.4f" % (float(reading.value) * 1000.0)
	return shown.trim_prefix("-") if shown == "-0.0000" else shown


func _render_iron(assay: Variant) -> void:
	iron_line.text = ""
	if assay is Dictionary and assay.get("iron") is Dictionary and assay.get("residue") is Dictionary:
		iron_line.text = tr("metallurgy_panel.assay.result") % [float(assay.iron.value) * 100.0, _grams(assay.residue)]
	# NOTE2d: the blank run with this calculation, on a line of its own.
	if assay is Dictionary and assay.get("blank_test") is Array:
		for reading: Dictionary in assay.blank_test:
			var blank := View.blank_text(View.instrument_name(str(reading.instrument)) + " %.2f %%" % (float(reading.value) * 100.0))
			iron_line.text = blank if iron_line.text.is_empty() else iron_line.text + "\n" + blank
	iron_line.visible = not iron_line.text.is_empty()


## MET3S 「鉛の分析」: the lead worked out from the weighings the player made.
func _render_lead(assay: Variant) -> void:
	lead_line.text = ""
	if assay is Dictionary and assay.get("fraction_percent") != null:
		lead_line.text = tr("metallurgy_panel.lead_assay.result") % [float(assay.fraction_percent), _grams(assay.pbso4)]
	lead_line.visible = not lead_line.text.is_empty()


## MET4S: the zinc worked out from the weighings the player made.
func _render_zinc(assay: Variant) -> void:
	zinc_line.text = ""
	if assay is Dictionary and assay.get("fraction_percent") != null:
		zinc_line.text = tr("metallurgy_panel.zn.assay.result") % ("%.2f" % float(assay.fraction_percent))
	zinc_line.visible = not zinc_line.text.is_empty()


## MET5S: the tin and the mercury worked out from the weighings the player made; a bronze's class
## from that tin fraction (never from the model).
func _render_tin(assay: Variant) -> void:
	tin_line.text = ""
	tin_class_line.text = ""
	if assay is Dictionary and assay.get("fraction_percent") != null:
		tin_line.text = tr("metallurgy_panel.tin.assay.result") % ("%.2f" % float(assay.fraction_percent))
		if assay.get("bronze_class") != null:
			tin_class_line.text = tr(str(BRONZE_CLASS_KEYS.get(str(assay.bronze_class), BRONZE_CLASS_KEYS["bronze.other"])))
	tin_line.visible = not tin_line.text.is_empty()
	tin_class_line.visible = not tin_class_line.text.is_empty()
	tin_class_note.visible = tin_class_line.visible


func _render_mercury(assay: Variant) -> void:
	hg_line.text = ""
	if assay is Dictionary and assay.get("fraction_percent") != null:
		hg_line.text = tr("metallurgy_panel.hg.assay.result") % ("%.2f" % float(assay.fraction_percent))
	hg_line.visible = not hg_line.text.is_empty()


func _render_results(run: Variant) -> void:
	for child in results.get_children():
		results.remove_child(child)
		child.queue_free()
	if not run is Dictionary: return
	var index := 0
	for product: Dictionary in run.get("products", []):
		var reading: Variant = product.get("reading")
		var name := lot_name(str(product.tag), product.get("material"))
		if name.is_empty() or not reading is Dictionary: continue
		index += 1
		var line := View.label(tr("metallurgy_panel.product") % [name, _grams(reading)], "MonoLabel", true)
		line.name = "MetallurgyProduct_%d" % index
		results.add_child(line)
		# MET1c-2: what is seen of a solid product (colour, the magnet).
		if product.get("appearance") is Dictionary:
			var seen := View.label(View.lot_appearance_text(name, product.appearance), "NoteLabel", true)
			seen.name = "MetallurgyAppearance_%d" % index
			results.add_child(seen)
		if product.get("litres") != null:
			var volume := View.label("　" + tr("metallurgy_panel.gas_volume") % _number_text(snappedf(float(product.litres), 0.01)), "MonoLabel", true)
			volume.name = "MetallurgyGasVolume"
			results.add_child(volume)
	if str(run.get("kind", "")) == "furnace":
		results.add_child(View.label(tr("metallurgy_panel.crucible.note"), "MutedLabel", true))
		results.add_child(View.label(tr("metallurgy_panel.fuel_note"), "MutedLabel", true))
		return
	if str(run.get("kind", "")) in ["lead_furnace", "cupel", "reduce", "pattinson"]:
		_render_lead_run(run)
		return
	# MET2S-1: the copper sulfide route shows its products only (notes stand under the items).
	if str(run.get("kind", "")) in ["copper_roast", "copper_matte", "copper_converter", "zinc", "tin", "mercury"]:
		return
	match str(run.get("branch", "")):
		"assay500":
			var errors: Array[String] = []
			for item: Dictionary in run.get("standard_errors", []):
				errors.append(tr("metallurgy_panel.product") % [lot_name(str(item.tag), _product_material(run, str(item.tag))), Uncertainty.number(float(item.grams), 2)])
			var note := View.label(tr("metallurgy_panel.retort.note_500") % "、".join(errors), "MutedLabel", true)
			note.name = "RetortNote500"
			results.add_child(note)
		"pilot900":
			var note := View.label(tr("metallurgy_panel.retort.note_900"), "MutedLabel", true)
			note.name = "RetortNote900"
			results.add_child(note)
	results.add_child(View.label(tr("metallurgy_panel.retort.heat_note"), "MutedLabel", true))
	results.add_child(View.label(tr("metallurgy_panel.fuel_note"), "MutedLabel", true))


## MET3S: the reactions' verdicts (the core's ids "a" and "b").
const LEAD_RUNS_KEYS := {"a": "metallurgy_panel.lead.runs_a", "b": "metallurgy_panel.lead.runs_b"}
const LEAD_BLOCKED_KEYS := {"a": "metallurgy_panel.lead.blocked_a", "b": "metallurgy_panel.lead.blocked_b"}


## MET3S: pressure in bar shown in atmospheres.
static func _atm_text(bar: float) -> String:
	var atm := bar / 1.01325
	return _number_text(atm, 4 if atm < 0.1 else 3)


## MET3S: what a lead or silver run adds under its products: the gas and the
## reactions' verdicts, the readings the player works out, and the notes.
func _render_lead_run(run: Dictionary) -> void:
	var lines: Array[Label] = []
	var kind := str(run.get("kind", ""))
	if kind == "lead_furnace":
		var gas := View.label(tr("metallurgy_panel.lead.gas") % _number_text(snappedf(float(run.so2_litres), 0.01)), "MonoLabel", true)
		gas.name = "LeadGasVolume"
		lines.append(gas)
		var react_c := int(round(float(run.react_c)))
		var furnace := _atm_text(float(run.furnace_so2_bar))
		for reaction: Dictionary in run.get("reactions", []):
			var suffix := str(reaction.id)
			var equilibrium := _atm_text(float(reaction.equilibrium_bar)) if reaction.get("equilibrium_bar") != null else tr("metallurgy_panel.lead.unknown_pressure")
			var verdict: String
			if bool(reaction.runs): verdict = tr(str(LEAD_RUNS_KEYS[suffix])) % [react_c, equilibrium, furnace]
			else: verdict = tr(str(LEAD_BLOCKED_KEYS[suffix])) % [furnace, react_c, equilibrium]
			var line := View.label(verdict, "NoteLabel", true)
			line.name = "LeadReaction_" + suffix
			lines.append(line)
		if run.get("recovery_percent") != null:
			var recovery := View.label(tr("metallurgy_panel.lead.recovery") % _number_text(snappedf(float(run.recovery_percent), 0.1), 1), "MonoLabel", true)
			recovery.name = "LeadRecovery"
			lines.append(recovery)
		var silver := View.label(tr("metallurgy_panel.lead.silver_unknown"), "MutedLabel", true)
		silver.name = "LeadSilverUnknown"
		lines.append(silver)
	elif kind == "cupel":
		var bead := 0.0
		for product: Dictionary in run.get("products", []):
			if str(product.tag) == "ldore" and product.get("reading") is Dictionary: bead = float(product.reading.value) * 1e6
		if run.get("silver_percent") != null and bead > 0.0:
			var reading := View.label(tr("metallurgy_panel.cupel.reading") % [_number_text(float(run.silver_percent), 3), _number_text(snappedf(bead, 0.1), 1)], "MonoLabel", true)
			reading.name = "SilverFraction"
			lines.append(reading)
		lines.append(View.label(tr("metallurgy_panel.silver.note_vanished"), "MutedLabel", true))
	elif kind == "pattinson":
		lines.append(View.label(tr("metallurgy_panel.pattinson.note_liquor"), "MutedLabel", true))
	for line in lines: results.add_child(line)


static func _product_material(run: Dictionary, tag: String) -> Variant:
	for product: Dictionary in run.get("products", []):
		if str(product.tag) == tag: return product.get("material")
	return null
