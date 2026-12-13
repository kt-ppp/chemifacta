extends RefCounted
## Generated wording that is written into save data: research-notebook record
## metadata (purpose, method, notes), procedure titles and ledger descriptions.
##
## The stored value is always the fixed original below, never catalog text.
## Old saves, replays and the research rules that compare record methods
## ("same method") must not change when game/text/ja.csv is rewritten.
## Screens show the catalog wording through display(); text a player typed is
## returned unchanged unless it is exactly one of these generated originals.
##
## The Rust adapter writes the same kind of originals; they are listed in
## crates/chemifacta-godot/src/translation.rs (mod saved) and mapped here too.
## So do the upstream crates, in their `saved` modules
## (crates/chemifacta-challenge/src/saved.rs, crates/chemifacta-economy/src/saved.rs,
## crates/chemifacta-research/src/saved.rs). tools/check-ui-text.py checks that
## every one of those originals is written below.

const Conditions = preload("res://scripts/process_conditions.gd")
const Bar = preload("res://scripts/sandbox_bar.gd")

const CHALLENGE_INSPECTION_PURPOSE := "依頼主の品質検査 #"
const CHALLENGE_INSPECTION_METHOD := "塩商組合の品質検査"
const CHALLENGE_INSPECTION_NOTES := "依頼主から受け取った測定値と品質所見。"
const CHALLENGE_PROCEDURE_PURPOSE := "塩の精製 / 提出工程 #"
const CHALLENGE_PROCEDURE_METHOD := "提出工程の再現記録"
const CHALLENGE_PROCEDURE_NOTES := "依頼主の検査に合格した工程。任意の方法の正解を保証するものではありません。"
const CHALLENGE_PROCEDURE_TITLE := "塩の精製 / 工程 v"
const PROCESS_PURPOSE_PREFIX := "塩精製 / "
const PROCESS_PURPOSE_SUFFIX := " 運転比較"
const PROCESS_METHOD := "工程定常計算（近似・未校正）"
const WORK_SPECIMEN := "試料 "
## RT1b-3: research work names (crates/chemifacta-research/src/saved.rs).
const WORK_BENCH_NAME := "{sample} の実験（{operations} 操作）"
const WORK_BENCH_NAME_MANY := "{sample} ほか {others} 試料の実験（{operations} 操作）"
const WORK_PANEL_NAME := "{panel}：{action}"
## Tool panels and their experiment buttons, by the keys research work stores.
const WORK_PANELS := {
	"water": "water_panel.title",
	"recovery": "facility.build_ui.button",
	"preheater": "facility.build_ui.button",
	"sulfuric": "sulfuric_panel.title",
	"metallurgy": "metallurgy_panel.title",
	"ceramics": "ceramics_panel.title",
	"fertilizer": "fertilizer_panel.title",
	"soap": "soap_panel.title",
	"elec": "elec_panel.title",
	"organic": "organic_panel.title",
	# ELEC2c: the salt tab's work is the electricity screen's.
	"chlor-alkali": "elec_panel.title",
	# ORG1d-2: the dyeing tab's work is the organic screen's.
	"dyeing": "organic_panel.title",
	# HP1c 「高圧の実験」.
	"high-pressure": "hp_panel.title",
	# HP1f-1.2: the 「石炭のガス」 tab's work is the high-pressure screen's.
	"coal-gas": "hp_panel.title",
	# HP1f-2.2: the 「空気の分離」 and 「コークス炉ガス」 tabs' work is too.
	"air-separation": "hp_panel.title",
	"coke-oven-gas": "hp_panel.title",
	# POLY1b-2 「高分子の実験」 (the rubber tab's work).
	"rubber": "polymer_panel.title",
	# POLY1c-3 (the resin tab's work).
	"resin": "polymer_panel.title",
	# POLY1d-3 (the regenerated-cellulose tab's work).
	"cellulose": "polymer_panel.title",
	# HP1e-3: the nitric tab's work is the acid and fertilizer screen's.
	"nitric": "fertilizer_panel.title",
	# PET1c-2 「石油の実験」.
	"petroleum": "petroleum_lab.title",
	# FERM1-3 「発酵と糖の実験」.
	"fermentation": "ferm_panel.title",
	# FERM2-4 「医薬の実験」「食品の実験」.
	"pharma": "ferm2_panel.title.pharma",
	"food": "ferm2_panel.title.food",
	# ADV1S: the field-j benches, named by their tabs.
	"lead-acid": "adv_panel.tab.lead_acid",
	"dry-cell": "adv_panel.tab.dry_cell",
	"nickel": "adv_panel.tab.nickel",
	"photo": "adv_panel.tab.photo",
	"silicon": "adv_panel.tab.silicon",
	"cuprous": "adv_panel.tab.cuprous",
	# FERM3S.
	"provisions": "adv_panel.tab.provisions",
	# ELEC4S: the aluminium tab's work is the electricity screen's.
	"aluminium": "elec_panel.title",
	"pot-materials": "elec_panel.title",
	# NUC1S 「放射能」.
	"radiation": "nuc_panel.title",
}
const WORK_ACTIONS := {
	# RES3b: the water bench's analyses.
	"residue": "water_panel.method.residue",
	"chloride": "water_panel.method.chloride",
	"hardness": "water_panel.method.hardness",
	"sulfate": "water_panel.method.sulfate",
	"density": "water_panel.method.density",
	"hardness_permanent": "water_panel.method.hardness_permanent",
	"distill": "recovery_panel.ready.button_3",
	"test_tower": "recovery_panel.ready.label",
	"pilot": "recovery_panel.ready.run_pilot",
	"distill_without_lime": "recovery_panel.preheater.distill_without_lime",
	"distill_with_lime": "recovery_panel.preheater.distill_with_lime",
	"weigh_precipitate": "recovery_panel.preheater.weigh_precipitate",
	"burn": "sulfuric_panel.burn",
	"test_precipitate": "sulfuric_panel.add_acid",
	"absorber_test": "sulfuric_panel.tab_absorber",
	# MET1c 「冶金の実験」.
	"sample": "metallurgy_panel.weigh",
	"fire_crucible": "metallurgy_panel.crucible.fire",
	"carbonize": "metallurgy_panel.retort.run",
	"digest": "metallurgy_panel.assay.digest",
	"add_ammonia": "metallurgy_panel.assay.ammonia",
	"filter": "metallurgy_panel.assay.filter",
	"wash": "metallurgy_panel.assay.wash",
	"ignite": "metallurgy_panel.assay.ignite",
	"weigh": "metallurgy_panel.assay.weigh",
	"calculate_iron": "metallurgy_panel.assay.calculate",
	"iron_assay": "metallurgy_panel.assay.title",
	"clean_glassware": "metallurgy_panel.assay.clean",
	# MET3S 「冶金の実験」の鉛と銀.
	"fire_lead_furnace": "metallurgy_panel.record.lead_furnace",
	"assay_lead": "metallurgy_panel.record.lead_assay",
	"cupel": "metallurgy_panel.record.cupel",
	"reduce_litharge": "metallurgy_panel.record.reduce",
	"pattinson": "metallurgy_panel.record.pattinson",
	"roast_zinc": "metallurgy_panel.zn.roast.button",
	"distil_zinc": "metallurgy_panel.zn.retort.button",
	"assay_zinc": "metallurgy_panel.zn.assay.button",
	"parkes": "metallurgy_panel.zn.parkes.button",
	"distil_crust": "metallurgy_panel.zn.crust.button",
	"dezinc": "metallurgy_panel.zn.dezinc.button",
	"calcine_tin": "metallurgy_panel.tin.calcine.button",
	"smelt_tin": "metallurgy_panel.tin.smelt.button",
	"smelt_tin_slag": "metallurgy_panel.tin.slag.button",
	"refine_tin": "metallurgy_panel.tin.refine.button",
	"cast_bronze": "metallurgy_panel.tin.bronze.button",
	"dip_tinplate": "metallurgy_panel.tin.plate.button",
	"assay_tin": "metallurgy_panel.tin.assay.button",
	"roast_cinnabar": "metallurgy_panel.hg.roast.button",
	"assay_mercury": "metallurgy_panel.hg.assay.button",
	"grind_ethiops": "metallurgy_panel.hg.grind.button",
	"sublime_vermilion": "metallurgy_panel.hg.sublime.button",
	"patio_heap": "metallurgy_panel.patio.heap.button",
	"distil_amalgam": "metallurgy_panel.patio.distil.button",
	# CER1c 「窯業の実験」 ("sample" and "weigh" are the metallurgy panel's words).
	"batch": "ceramics_panel.glass.weigh_batch",
	"melt": "ceramics_panel.glass.melt",
	"form": "ceramics_panel.form",
	"anneal": "ceramics_panel.glass.anneal",
	"cool_in_air": "ceramics_panel.glass.cool_in_air",
	"observe": "ceramics_panel.observe",
	"calcine": "ceramics_panel.lime.calcine",
	"slake": "ceramics_panel.lime.slake",
	"mortar": "ceramics_panel.lime.mortar",
	"mould": "ceramics_panel.form",
	"cure": "ceramics_panel.lime.cure",
	"test": "ceramics_panel.lime.test",
	# GEO1d-3b 「磁器」.
	"body": "ceramics_panel.porcelain.weigh_body",
	"glaze_mix": "ceramics_panel.porcelain.weigh_glaze",
	"fire_body": "ceramics_panel.porcelain.fire_body",
	"fire_glaze": "ceramics_panel.porcelain.fire_glaze",
	"absorption": "ceramics_panel.porcelain.absorption",
	# ACID2c 「酸と肥料の実験」.
	"generate_hcl": "fertilizer_panel.hcl.generate",
	"absorb_hcl": "fertilizer_panel.hcl.absorb",
	"mix_superphosphate": "fertilizer_panel.superphosphate.mix",
	"cure_superphosphate": "fertilizer_panel.superphosphate.cure",
	"combine_ammonia": "fertilizer_panel.ammonium_sulfate.combine",
	"crystallize_ammonium_sulfate": "fertilizer_panel.ammonium_sulfate.crystallize",
	"extract_phosphorus": "fertilizer_panel.analysis.extract",
	"precipitate_phosphorus": "fertilizer_panel.analysis.precipitate",
	"ignite_pyrophosphate": "fertilizer_panel.analysis.ignite",
	"calculate_phosphorus": "fertilizer_panel.analysis.calculate",
	"titrate_acid": "fertilizer_panel.titrate",
	"observe_fertilizer": "fertilizer_panel.observe",
	"weigh_fertilizer": "fertilizer_panel.weigh",
	# FAT1c 「油脂の実験」.
	"causticize": "soap_panel.causticize",
	"saponify": "soap_panel.saponify",
	"salt_out": "soap_panel.salt_out",
	"take_out": "soap_panel.take_out",
	"dose": "soap_panel.dose",
	"titrate": "soap_panel.titrate",
	# ELEC1c 「電気の実験」.
	"prepare_solution": "elec_panel.prepare_solution",
	"assemble_daniell": "elec_panel.assemble_daniell",
	"assemble_electrolysis": "elec_panel.assemble_electrolysis",
	"measure_voltage": "elec_panel.measure_voltage",
	"discharge": "elec_panel.discharge",
	"electrolyze_battery": "elec_panel.electrolyze_battery",
	"electrolyze_supply": "elec_panel.electrolyze_supply",
	"weigh_electrodes": "elec_panel.weigh_electrodes",
	"measure_gas": "elec_panel.measure_gas",
	# MET2S-1 「電気の実験」の銅.
	"wet_charge": "elec_panel.copper.wet.charge",
	"wet_add": "elec_panel.copper.wet.add",
	"wet_run": "elec_panel.copper.wet.run",
	"wet_separate": "elec_panel.copper.wet.separate",
	"wet_assay_liquor": "elec_panel.copper.wet.assay_liquor",
	"wet_assay_solid": "elec_panel.copper.wet.assay_solid",
	"fire_charge": "elec_panel.copper.fire.charge",
	"fire_add": "elec_panel.copper.fire.add",
	"fire_blow": "elec_panel.copper.fire.blow",
	"fire_hold": "elec_panel.copper.fire.hold",
	"fire_pole": "elec_panel.copper.fire.pole",
	"fire_skim": "elec_panel.copper.fire.skim",
	"fire_sample": "elec_panel.copper.fire.sample",
	"fire_cast": "elec_panel.copper.fire.cast",
	"fire_assay": "elec_panel.copper.fire.assay",
	"bath_prepare": "elec_panel.copper.refine.bath",
	"cell_assemble": "elec_panel.copper.refine.assemble",
	"cell_run": "elec_panel.copper.refine.run",
	"cell_disassemble": "elec_panel.copper.refine.disassemble",
	"bath_assay": "elec_panel.copper.refine.assay_bath",
	"cell_solid_assay": "elec_panel.copper.refine.assay_solid",
	# MET2S-1 「冶金の実験」の硫化銅.
	"roast_copper": "metallurgy_panel.record.cu_roast",
	"smelt_matte": "metallurgy_panel.record.cu_matte",
	"convert_matte": "metallurgy_panel.record.cu_converter",
	"disassemble": "elec_panel.disassemble",
	"calibrate": "elec_panel.calibrate",
	# ORG1e 「有機の実験」.
	"organic_distill": "organic_panel.distill",
	"organic_stages": "organic_panel.calculate_stages",
	"organic_reflux": "organic_panel.reflux",
	"organic_strength": "organic_panel.measure_strength",
	"organic_pour": "organic_panel.weigh",
	"organic_observe": "ceramics_panel.observe",
	# ELEC2c 「食塩の電気分解」.
	"salt_brine": "salt_panel.prepare_brine",
	"salt_assemble": "salt_panel.assemble",
	"salt_run": "salt_panel.run",
	"salt_disassemble": "elec_panel.disassemble",
	"salt_gas": "salt_panel.analyse_gas",
	"salt_titrate": "salt_panel.titrate",
	"salt_weigh": "elec_panel.weigh_electrodes",
	"salt_observe": "ceramics_panel.observe",
	"salt_absorb": "salt_panel.absorb",
	"salt_assay": "salt_panel.assay",
	"hp_wash": "hp_panel.op.wash",
	"hp_deoxidize": "hp_panel.op.deoxidize",
	"hp_burn": "hp_panel.op.burn",
	"hp_mix": "lab_bench.build_bench.button_2",
	"hp_dry": "hp_panel.op.dry",
	"hp_compress": "hp_panel.op.compress",
	"hp_synthesis": "hp_panel.op.synthesis",
	"hp_titrate": "hp_panel.op.titrate",
	"hp_water": "hp_panel.op.water",
	"hp_analyse": "hp_panel.op.analyse",
	"hp_weigh": "organic_panel.weigh",
	"hp_observe": "ceramics_panel.observe",
	# HP1f-1.2 「石炭のガス」.
	"coal_generate": "hp_panel.work.coal_generate",
	"coal_shift": "hp_panel.work.coal_shift",
	"coal_scrub": "hp_panel.work.coal_scrub",
	"coal_copper": "hp_panel.work.coal_copper",
	"coal_regenerate": "hp_panel.work.coal_regenerate",
	"coal_analyse": "hp_panel.work.coal_analyse",
	"coal_trace": "hp_panel.work.coal_trace",
	# HP1f-2.2 「空気の分離」「コークス炉ガス」.
	"air_liquefy": "hp_panel.op.air_liquefy",
	"air_boil_off": "hp_panel.op.air_boil_off",
	"air_plant": "hp_panel.op.air_plant",
	"coke_water_wash": "hp_panel.op.coke_water_wash",
	"coke_ammonia_wash": "hp_panel.op.coke_ammonia_wash",
	"coke_separate": "hp_panel.op.coke_separate",
	# HP1e-3 「硝酸」.
	"nitric_retort": "nitric_panel.op.retort",
	"nitric_oxidize": "nitric_panel.op.oxidize",
	"nitric_absorb": "nitric_panel.op.absorb",
	"nitric_soda": "nitric_panel.op.soda",
	"nitric_titrate": "nitric_panel.op.titrate",
	"nitric_hydrometer": "nitric_panel.op.hydrometer",
	"nitric_pour": "nitric_panel.op.pour",
	"nitric_vent": "nitric_panel.op.vent",
	"nitric_weigh": "nitric_panel.op.weigh",
	"nitric_observe": "nitric_panel.op.observe",
	# POLY1b-2 「高分子の実験」のゴム.
	"rubber_cure": "rubber_panel.work.cure",
	"rubber_assay": "rubber_panel.work.assay",
	"rubber_mill": "rubber_panel.work.mill",
	"rubber_coagulate": "rubber_panel.work.coagulate",
	"rubber_trial": "rubber_panel.work.trial",
	"rubber_pour": "rubber_panel.op.pour",
	"rubber_weigh": "organic_panel.weigh",
	"rubber_observe": "dyeing_panel.work.observe",
	# POLY1c-3 「高分子の実験」の樹脂.
	"resin_distill": "resin_panel.method.distill",
	"resin_oxidize": "resin_panel.method.oxidize",
	"resin_hexa": "resin_panel.op.hexa",
	"resin_condense": "resin_panel.op.condense",
	"resin_compound": "resin_panel.op.compound",
	"resin_cure": "resin_panel.op.cure",
	"resin_milk": "resin_panel.method.milk",
	"resin_harden": "resin_panel.method.harden",
	"resin_solvent": "resin_panel.method.solvent",
	"resin_heat": "resin_panel.method.heat",
	"resin_absorption": "resin_panel.method.absorption",
	"resin_strength": "resin_panel.method.strength",
	"resin_insulation": "resin_panel.method.insulation",
	"resin_measure": "resin_panel.op.measure",
	"resin_weigh": "organic_panel.weigh",
	"resin_observe": "dyeing_panel.work.observe",
	# POLY1d-3 「高分子の実験」の再生セルロース.
	"cellulose_cs2_retort": "rayon_panel.op.make_cs2_retort",
	"cellulose_cs2_electric": "rayon_panel.op.make_cs2_electric",
	"cellulose_cook_sulfite": "rayon_panel.op.cook_sulfite",
	"cellulose_cook_soda": "rayon_panel.op.cook_soda",
	"cellulose_purify": "rayon_panel.op.purify_pulp",
	"cellulose_steep": "rayon_panel.op.steep_and_age",
	"cellulose_xanthate": "rayon_panel.op.xanthate",
	"cellulose_ripen": "rayon_panel.op.dissolve_and_ripen",
	"cellulose_spin_viscose": "rayon_panel.op.spin_viscose_rayon",
	"cellulose_cast": "rayon_panel.op.cast_cellophane",
	"cellulose_cupra": "rayon_panel.op.prepare_cuprammonium",
	"cellulose_spin_cupra": "rayon_panel.op.spin_cuprammonium",
	"cellulose_test": "rayon_panel.op.test_properties",
	"cellulose_pour": "rubber_panel.op.pour",
	"cellulose_weigh": "organic_panel.weigh",
	"cellulose_observe": "dyeing_panel.work.observe",
	# PET1c-2 「石油の実験」.
	"petroleum_retort": "petroleum_lab.work.petroleum_retort",
	"petroleum_distill": "petroleum_lab.work.petroleum_distill",
	"petroleum_press": "petroleum_lab.work.petroleum_press",
	"petroleum_wash": "petroleum_lab.work.petroleum_wash",
	"petroleum_fire_test": "petroleum_lab.work.petroleum_fire_test",
	"petroleum_gravity": "petroleum_lab.work.petroleum_gravity",
	"petroleum_pour": "petroleum_lab.work.petroleum_pour",
	"petroleum_weigh": "petroleum_lab.work.petroleum_weigh",
	"petroleum_observe": "petroleum_lab.work.petroleum_observe",
	"petroleum_receive": "petroleum_lab.work.petroleum_receive",
	# ORG1d-2 「有機の実験」の染色.
	"dyeing_receive": "petroleum_lab.work.petroleum_receive",
	"dyeing_cut": "dyeing_panel.op.cut",
	"dyeing_oil": "dyeing_panel.op.oil",
	"dyeing_mordant": "dyeing_panel.work.mordant",
	"dyeing_dye": "dyeing_panel.op.dye",
	"dyeing_soap": "dyeing_panel.work.soap",
	"dyeing_test": "dyeing_panel.section.test",
	"dyeing_observe": "dyeing_panel.work.observe",
	# FERM1-3 「発酵と糖の実験」.
	"ferm_extract_juice": "ferm_panel.op.extract_juice",
	"ferm_saccharify_malt": "ferm_panel.op.saccharify_malt",
	"ferm_saccharify_acid": "ferm_panel.op.saccharify_acid",
	"ferm_alcohol": "ferm_panel.op.ferment_alcohol",
	"ferm_acetic": "ferm_panel.op.ferment_acetic",
	"ferm_still": "ferm_panel.op.send_to_still",
	"ferm_polarimeter": "ferm_panel.op.polarimeter",
	"ferm_clerget": "ferm_panel.op.clerget",
	"ferm_fehling": "ferm_panel.op.fehling",
	"ferm_barfoed": "ferm_panel.op.barfoed",
	"ferm_iodine": "ferm_panel.op.iodine",
	"ferm_balling": "ferm_panel.op.balling",
	"ferm_acid_titrate": "ferm_panel.op.acid_titrate",
	"ferm_barium_ash": "ferm_panel.op.barium_ash",
	"ferm_methanol_test": "ferm_panel.op.methanol_test",
	"ferm_pour": "rubber_panel.op.pour",
	"ferm_weigh": "organic_panel.weigh",
	"ferm_observe": "dyeing_panel.work.observe",
	# FERM2-4.
	"pharma_carboxylate": "ferm2_panel.op.carboxylate",
	"pharma_acidify": "ferm2_panel.op.acidify",
	"pharma_recrystallise": "ferm2_panel.op.recrystallise",
	"pharma_dry": "ferm2_panel.op.dry",
	"pharma_acetanilide": "ferm2_panel.op.acetanilide",
	"pharma_aspirin": "ferm2_panel.op.aspirin",
	"pharma_drown": "ferm2_panel.op.drown",
	"pharma_ester": "ferm2_panel.op.ester",
	"pharma_ether": "ferm2_panel.op.ether",
	"pharma_chloroform": "ferm2_panel.op.chloroform",
	"pharma_rectify": "ferm2_panel.op.rectify",
	"pharma_pour": "rubber_panel.op.pour",
	"pharma_weigh": "organic_panel.weigh",
	"pharma_observe": "ferm2_panel.look",
	"pharma_test": "ferm2_panel.tests.run",
	"food_melt": "ferm2_panel.op.melt",
	"food_defecate": "ferm2_panel.op.defecate",
	"food_carbonate": "ferm2_panel.op.carbonate",
	"food_evaporate": "ferm2_panel.op.evaporate",
	"food_filter": "ferm2_panel.op.filter",
	"food_sweeten_off": "ferm2_panel.op.sweeten_off",
	"food_revivify": "ferm2_panel.op.revivify",
	"food_crystallise": "ferm2_panel.op.crystallise",
	"food_dry": "ferm2_panel.op.dry",
	"food_pour": "rubber_panel.op.pour",
	"food_weigh": "organic_panel.weigh",
	"food_observe": "ferm2_panel.look",
	"food_test": "ferm2_panel.tests.run",
	# ADV1S: the field-j benches' work.
	"adv_observe": "ceramics_panel.observe",
	"adv_disassemble": "elec_panel.disassemble",
	"adv_assemble": "adv_panel.op.assemble",
	"adv_charge": "adv_panel.op.charge",
	"adv_discharge": "adv_panel.op.discharge",
	"la_acid": "adv_panel.op.la_acid",
	"la_paste": "adv_panel.op.la_paste",
	"la_hydrometer": "adv_panel.op.la_hydrometer",
	"la_titrate": "adv_panel.op.la_titrate",
	"dc_liquid": "elec_panel.prepare_solution",
	"dc_rest": "adv_panel.op.dc_rest",
	"dc_assay": "elec_panel.copper.fire.assay",
	"ni_roast": "metallurgy_panel.cu.roast.button",
	"ni_smelt": "metallurgy_panel.cu.matte.button",
	"ni_refine": "metallurgy_panel.cu.converter.button",
	"ni_dead_roast": "adv_panel.op.ni_dead_roast",
	"ni_reduce": "metallurgy_panel.reduce.button",
	"ni_hydroxide": "adv_panel.op.ni_hydroxide",
	"ni_assay": "elec_panel.copper.fire.assay",
	"ph_mix": "adv_panel.op.ph_mix",
	"ph_dissolve": "adv_panel.op.ph_dissolve",
	"ph_coat": "adv_panel.op.ph_coat",
	"ph_expose": "adv_panel.op.ph_expose",
	"ph_immerse": "adv_panel.op.ph_immerse",
	"ph_density": "adv_panel.op.ph_density",
	"ph_weigh": "adv_panel.op.ph_weigh",
	"ph_mirror": "adv_panel.op.ph_mirror",
	"ph_read_mirror": "adv_panel.op.ph_read_mirror",
	"ph_recover": "adv_panel.op.ph_recover",
	"dp_strip": "adv_panel.op.dp_strip",
	"dp_salt": "adv_panel.op.dp_salt",
	"dp_assay": "adv_panel.op.dp_assay",
	"dp_emulsify": "adv_panel.op.dp_emulsify",
	"dp_ripen": "adv_panel.op.dp_ripen",
	"dp_wash": "adv_panel.op.dp_wash",
	"dp_coat": "adv_panel.op.dp_coat",
	"cx_weigh": "adv_panel.op.cx_weigh",
	"cx_oxidize": "adv_panel.op.cx_oxidize",
	"cx_polish": "adv_panel.op.cx_polish",
	# FERM3S.
	"pv_wash": "adv_panel.op.pv_wash",
	"pv_lime": "adv_panel.op.pv_lime",
	"pv_delime": "adv_panel.op.pv_delime",
	"pv_demineralise": "adv_panel.op.pv_demineralise",
	"pv_phosphate": "adv_panel.op.pv_phosphate",
	"pv_boil": "adv_panel.op.pv_boil",
	"pv_blend": "adv_panel.op.pv_blend",
	"pv_clarify": "adv_panel.op.pv_clarify",
	"pv_evaporate": "adv_panel.op.pv_evaporate",
	"pv_dry_gelatin": "adv_panel.op.pv_dry_gelatin",
	"pv_pack": "adv_panel.op.pv_pack",
	"bench_transfer": "adv_panel.transfer.button",
	"pv_rasp": "adv_panel.op.pv_rasp",
	"pv_settle": "adv_panel.op.pv_settle",
	"pv_dry_starch": "adv_panel.op.pv_dry_starch",
	"pv_cure": "adv_panel.op.pv_cure",
	"pv_examine": "adv_panel.op.pv_examine",
	"cx_reduce": "adv_panel.op.cx_reduce",
	"cx_filter": "adv_panel.op.cx_filter",
	"cx_test": "adv_panel.op.cx_test",
	"cx_hydrogen": "adv_panel.op.cx_hydrogen",
	"si_furnace": "adv_panel.op.si_furnace",
	"si_assay": "adv_panel.op.si_assay",
	"si_hcl": "adv_panel.op.si_hcl",
	"si_chlorine": "adv_panel.op.si_chlorine",
	"si_rectify": "adv_panel.op.si_rectify",
	"si_analyse": "adv_panel.op.si_analyse",
	"al_prepare_bath": "al_panel.op.prepare_bath",
	"al_assemble": "al_panel.op.assemble",
	"al_heat": "al_panel.op.heat",
	"al_run": "al_panel.op.run",
	"al_feed": "al_panel.op.feed",
	"al_tap": "al_panel.op.tap",
	"al_sample": "al_panel.op.sample",
	"al_assay_alumina": "al_panel.op.assay_alumina",
	"al_assay_ratio": "al_panel.op.assay_ratio",
	"al_observe": "ceramics_panel.observe",
	"al_disassemble": "elec_panel.disassemble",
	"potm_calcine": "potm_panel.op.calcine",
	"potm_mix": "potm_panel.op.mix",
	"potm_bake": "potm_panel.op.bake",
	"potm_assay_carbon": "potm_panel.op.assay_carbon",
	"potm_make_acid": "potm_panel.op.make_acid",
	"potm_precipitate": "potm_panel.op.precipitate",
	"potm_fluorinate": "potm_panel.op.fluorinate",
	"potm_assay_solid": "potm_panel.op.assay_solid",
	"potm_assay_acid": "potm_panel.op.assay_acid",
	"potm_observe": "ceramics_panel.observe",
	"nuc_install": "nuc_panel.op.install",
	"nuc_receive": "nuc_panel.op.receive",
	"nuc_separate": "nuc_panel.op.separate",
	"nuc_measure": "nuc_panel.op.measure",
	"nuc_background": "nuc_panel.op.background",
	"nuc_wait": "nuc_panel.op.wait",
	"nuc_fit": "nuc_panel.op.fit",
}
## MET1c: the methods of metallurgy records (crates/chemifacta-research/src/saved.rs).
const METALLURGY_CRUCIBLE := "るつぼ炉（{temperature} ℃、{atmosphere}、{minutes} 分）"
const METALLURGY_RETORT := "乾留（最終 {temperature} ℃、{rate} ℃/分）"
const METALLURGY_ASSAY := "重量分析（鉄）"
## MET3S.1: the evidence rationales of the lead assay and the silver fire assay.
const METALLURGY_LEAD_ASSAY := "重量分析（鉛）"
const METALLURGY_SILVER_ASSAY := "灰吹き試金（銀）"
## MET4S: the evidence rationale of the zinc assay.
const METALLURGY_ZINC_ASSAY := "亜鉛の分析"
## MET5S: the evidence rationales of the tin and mercury assays.
const METALLURGY_TIN_ASSAY := "スズの分析"
const METALLURGY_MERCURY_ASSAY := "水銀の分析"
## MET1c-2: the 「研究ノート」 column of 「冶金の実験」: the prediction's
## statement ({value}: the predicted iron fraction, %, one decimal) and the
## evidence rationales (the assay's is METALLURGY_ASSAY).
const METALLURGY_PREDICTION := "予測する鉄の割合 {value}%"
const METALLURGY_PREDICTION_LEAD := "予測する鉛の割合 {value}%"
const METALLURGY_PREDICTION_SILVER := "予測する銀の割合 {value}%"
const METALLURGY_PREDICTION_ZINC := "予測する亜鉛の割合 {value}%"
const METALLURGY_PREDICTION_TIN := "予測するスズの割合 {value}%"
const METALLURGY_PREDICTION_MERCURY := "予測する水銀の割合 {value}%"
const METALLURGY_RATIONALE_CRUCIBLE := "るつぼ炉の試験"
const METALLURGY_RATIONALE_RETORT := "乾留の試験"
## CER1c: the methods of ceramics records (crates/chemifacta-research/src/saved.rs).
const GLASS_MELT := "ガラスの溶融（{temperature} ℃、{minutes} 分）"
const GLASS_FORM := "成形（{temperature} ℃）"
const GLASS_ANNEAL := "徐冷（{temperature} ℃、{minutes} 分）"
const LIME_CALCINE := "石灰の焼成（{temperature} ℃、{minutes} 分、{ventilation}）"
const LIME_SLAKE := "消化"
const LIME_MOULD := "モルタルの成形（{shape}、{count} 本）"
const LIME_CURE := "養生（{place}、{days} 日）"
const LIME_TEST := "強度の試験（{mode}）"
## GEO1d-3b: the porcelain bench's methods (crates/chemifacta-research/src/saved.rs).
const PORCELAIN_FIRE := "素地の焼成（{temperature} ℃、{minutes} 分）"
const PORCELAIN_GLAZE := "釉の焼成（{temperature} ℃、{minutes} 分）"
const PORCELAIN_ABSORPTION := "磁器の吸水の試験"
## CER1c: the 「研究ノート」 column of 「窯業の実験」: the predictions'
## statements ({value}: the glass's mass, g, one decimal (CER1c-2: a balance
## reading instead of the melting temperature); the strength, MPa, two
## decimals) and the evidence rationales.
const CERAMICS_PREDICTION_GLASS_MASS := "予測するガラスの重さ {value} g"
const CERAMICS_PREDICTION_STRENGTH := "予測する強さ {value} MPa"
const CERAMICS_PREDICTION_PORCELAIN_MASS := "予測する焼いた素地の重さ {value} g"
const CERAMICS_RATIONALE_PORCELAIN_MASS := "焼いた素地の重さの測定"
const CERAMICS_RATIONALE_GLASS_MASS := "ガラスの重さの測定"
const CERAMICS_RATIONALE_CALCINE := "焼成の試験"
const CERAMICS_RATIONALE_STRENGTH := "強度の試験"
## The keys a ceramics method stores -> the panel's words.
const CERAMICS_SHAPES := {"briquette": "ceramics_panel.lime.shape.briquette", "prism": "ceramics_panel.lime.shape.prism",
	"cylinder": "ceramics_panel.lime.shape.cylinder", "slab_one": "ceramics_panel.lime.shape.slab_one", "slab_two": "ceramics_panel.lime.shape.slab_two"}
const CERAMICS_PLACES := {"air": "ceramics_panel.lime.place.air", "moist": "ceramics_panel.lime.place.moist",
	"sealed": "ceramics_panel.lime.place.sealed", "water": "ceramics_panel.lime.place.water"}
const CERAMICS_MODES := {"tension": "ceramics_panel.lime.mode.tension", "compression": "ceramics_panel.lime.mode.compression"}
## ACID2c: the methods of acids and fertilizer records (crates/chemifacta-research/src/saved.rs).
const FERTILIZER_HCL_GENERATE := "塩化水素の発生（{temperature} ℃）"
const FERTILIZER_HCL_ABSORB := "塩酸の吸収"
const FERTILIZER_SSP_MIX := "過リン酸石灰の混合"
const FERTILIZER_SSP_CURE := "熟成（{days} 日）"
const FERTILIZER_AMMONIUM_SULFATE := "硫安の晶析"
const FERTILIZER_PHOSPHORUS_ASSAY := "リンの重量分析（{mode}）"
const FERTILIZER_TITRATION := "酸の滴定"
const FERTILIZER_PREDICTION_P2O5 := "予測する可給態の P₂O₅ {value} %"
const FERTILIZER_RATIONALE_PHOSPHORUS := "リンの重量分析"
const FERTILIZER_AMMONIA_ASSAY := "アンモニアの定量"
const FERTILIZER_MODES := {
	"water": "fertilizer_panel.reading.from.water",
	"citrate": "fertilizer_panel.reading.from.citrate",
	"acid": "fertilizer_panel.reading.from.acid",
}
## FAT1c: the methods, prediction and rationales of soap records.
const SOAP_CAUSTICIZE := "苛性化（{temperature} ℃、{minutes} 分）"
const SOAP_SAPONIFY := "けん化（{temperature} ℃、{minutes} 分）"
const SOAP_SALT_OUT := "塩析（食塩 {grams} g）"
const SOAP_HARDNESS := "硬度の試験（Clark）"
const SOAP_TITRATE := "滴定（{method}）"
const SOAP_PREDICTION_SV := "予測するけん化価 {value} mg KOH/g"
const SOAP_RATIONALE_SV := "けん化価の滴定"
const SOAP_RATIONALE_HARDNESS := "硬度の試験"
const SOAP_METHODS := {"saponification": "soap_panel.method.saponification", "acid": "soap_panel.method.acid", "free_alkali": "soap_panel.method.free_alkali"}
## ELEC1c: the methods, prediction and rationales of electricity records.
const ELEC_EMF := "起電力の測定"
const ELEC_DISCHARGE := "電池の放電"
const ELEC_ELECTROLYSIS := "電気分解（{source}）"
const ELEC_WEIGH := "電極の秤量"
const ELEC_GAS_VOLUME := "気体の体積の測定"
const ELEC_PREDICTION_EMF := "予測する起電力 {value} V"
## MET2S-1: the predictions of an analysis of the copper items (g/L, %) and
## the name of such a reading as evidence.
const ELEC_PREDICTION_LIQUOR := "予測する分析の値 {value} g/L"
const ELEC_PREDICTION_PERCENT := "予測する分析の値 {value}%"
const ELEC_PREDICTION_GRAMS := "予測する分析の値 {value} g"
const ELEC_COPPER_ASSAY := "銅の実験の分析"
const ELEC_SOURCES := {"battery": "elec_panel.tab.battery", "supply": "elec_panel.source.supply"}
## ORG1e: the organic panel's record methods, rationale and prediction
## originals (crates/chemifacta-research/src/saved.rs).
const ORGANIC_TAR := "タールの分留（{still}）"
const ORGANIC_SPIRIT := "アルコールの分留"
const ORGANIC_STAGES := "塔の段数の測定"
const ORGANIC_GRAVITY := "比重の測定"
const ORGANIC_PREDICTION_STAGES := "予測する理論段 {value} 段"
const ORGANIC_STILLS := {"retort": "organic_panel.still.retort", "column": "organic_panel.still.column"}
## ELEC2c: the salt tab's record methods, rationale and prediction originals
## (crates/chemifacta-research/src/saved.rs).
const SALT_ELECTROLYSIS := "食塩の電気分解（{anode}の陽極）"
const SALT_GAS := "ガスの分析"
const SALT_CATHOLYTE := "陰極の側の液の滴定"
const SALT_BLEACH := "さらし粉づくり"
const SALT_CHLORINE := "有効塩素の測定"
const SALT_PREDICTION_EFFICIENCY := "予測する電流効率 {value} %"
const SALT_ANODES := {"magnetite": "salt_panel.anode.magnetite", "carbon": "salt_panel.anode.carbon"}
## HP1c: the high-pressure bench's record methods, rationales and prediction
## originals (crates/chemifacta-research/src/saved.rs). The gas analysis
## original is the salt bench's.
const HP_SYNTHESIS := "アンモニアの合成（{pressure} atm・{temperature} ℃）"
const HP_TITRATE := "アンモニアの滴定"
const HP_WATER := "水分の測定"
const HP_ANALYSE := SALT_GAS
const HP_PREDICTION_AMMONIA := "予測するアンモニア {value} %（出口のガス）"
## HP1f-1.2: the coal gas bench's record methods, rationales and prediction
## originals (crates/chemifacta-research/src/saved.rs). The gas analysis
## original is the salt bench's; {gas} is a generator.
const COAL_GENERATE := "ガスの発生（{gas}）"
const COAL_SHIFT := "CO の転化"
const COAL_SCRUB := "水洗"
const COAL_COPPER := "銅の液の洗浄"
const COAL_MONOXIDE := "微量の CO の分析"
const COAL_PREDICTION_MONOXIDE := "予測する CO {value} %"
## HP1f-2.2: the air separation and coke-oven gas benches' record methods and
## prediction originals (crates/chemifacta-research/src/saved.rs).
## {machine} is `linde` or `claude`, {columns} `single` or `double`.
const AIR_LIQUEFY := "空気の液化（{machine}）"
const AIR_PLANT := "空気の分離（{machine}・{columns}）"
const COKE_SEPARATE := "コークス炉ガスの低温分離"
const AIR_PREDICTION_OXYGEN := "予測する酸素の純度 {value} %"
const AIR_PREDICTION_NITROGEN := "予測する窒素の純度 {value} %"
const COKE_PREDICTION_HYDROGEN := "予測する水素の純度 {value} %"
const AIR_MACHINES := {"linde": "saved_text.air.machine.linde", "claude": "saved_text.air.machine.claude"}
const AIR_COLUMNS := {"single": "saved_text.air.columns.single", "double": "saved_text.air.columns.double"}
const COAL_GENERATORS := {"water_gas": "hp_panel.name.watergas", "producer_gas": "hp_panel.name.producergas"}
## HP1e-3: the nitric acid bench's record methods and prediction originals
## (crates/chemifacta-research/src/saved.rs). The titration's and the
## hydrometer's originals are the evidence rationales too; the hydrometer's
## is the organic bench's gravity measurement.
const NITRIC_RETORT := "硝酸の蒸留（{temperature} ℃）"
const NITRIC_OXIDATION := "アンモニアの酸化"
const NITRIC_TITRATE := "硝酸の滴定"
## HP1e-3.1: titrations of the other acids of the nitric bench.
const NITRIC_SULFURIC_TITRATE := "硫酸の滴定"
const NITRIC_CAKE_TITRATE := "遊離の酸の滴定"
const NITRIC_HYDROMETER := ORGANIC_GRAVITY
const NITRIC_PREDICTION := "予測する硝酸 {value} %"
## POLY1b-2: the rubber bench's record methods, rationale and prediction
## originals (crates/chemifacta-research/src/saved.rs).
const RUBBER_CURE := "加硫（{temperature} ℃・{minutes} 分）"
const RUBBER_ASSAY := "結合硫黄の定量"
const RUBBER_TRIAL := "膨れと伸びの試験"
const RUBBER_PREDICTION_SULPHUR := "予測する結合硫黄 {value} %"
## POLY1c-3: the resin bench's record methods, rationales and prediction
## originals (crates/chemifacta-research/src/saved.rs for the methods).
const RESIN_CONDENSE_AMMONIA := "樹脂の縮合（アンモニア）"
const RESIN_CONDENSE_ACID := "樹脂の縮合（酸）"
const RESIN_CURE := "樹脂の硬化（{temperature} ℃）"
const RESIN_ABSORPTION := "吸水の試験"
const RESIN_STRENGTH := "強さの測定"
const RESIN_PREDICTION_GRAVITY := "予測する比重 {value}"
const RESIN_PREDICTION_ABSORPTION := "予測する吸水 {value} %"
const RESIN_PREDICTION_TENSILE := "予測する引張強さ {value} MPa"
## POLY1d-3: the regenerated-cellulose bench's record methods, rationales and
## prediction originals (crates/chemifacta-research/src/saved.rs for the methods).
const CELLULOSE_COOK_SULFITE := "蒸解（亜硫酸法）"
const CELLULOSE_COOK_SODA := "蒸解（ソーダ法）"
const CELLULOSE_VISCOSE := "ビスコースの調製"
const CELLULOSE_SPIN_VISCOSE := "紡糸（ビスコース法）"
const CELLULOSE_SPIN_CUPRA := "紡糸（銅アンモニア法）"
const CELLULOSE_CAST := "膜の製造"
const CELLULOSE_TEST := "糸と膜の試験"
const RAYON_TEST := CELLULOSE_TEST
const RAYON_PREDICTION_WET := "予測するぬれた強さ {value} g/d"
const RAYON_PREDICTION_GRAVITY := "予測する比重 {value}"
## PET1c-2: the petroleum bench's record methods, rationales and prediction
## originals (crates/chemifacta-research/src/saved.rs). A gravity record's
## original is the organic bench's (ORGANIC_GRAVITY).
const PETROLEUM_DISTILL := "石油の蒸留"
const FERM2_PREDICTION_MELTING := "予測する融点 {value} ℃"
const FERM2_PREDICTION_GRAVITY := "予測する比重 {value}（25 ℃）"
const FERM2_PREDICTION_BRIX := "予測する Brix {value} 度"
const FERM2_PREDICTION_POLARISATION := "予測する糖度 {value} °Z"
const FERM2_TEST := "試験の読み"
const PETROLEUM_DISTILL_CRACKING := "石油の蒸留（分解）"
const PETROLEUM_RETORT := "乾留"
const PETROLEUM_ACID_WASH := "硫酸の洗浄"
const PETROLEUM_PRESS := "蝋の圧搾"
const PETROLEUM_FIRE_TEST := "燃焼点の試験"
const PETROLEUM_PREDICTION_FIRE := "予測する燃焼点 {value} ℃"
const PETROLEUM_PREDICTION_GRAVITY := "予測する比重 {value}"
## ORG1d-2: the dyeing bench's record methods and rationale originals
## (crates/chemifacta-research/src/saved.rs); the placeholders are the dyeing
## core's codes, `{tests}` several of them joined by 「・」.
const DYEING_DYE := "染色（{fibre}・{mordant}・{dyestuff}）"
const DYEING_TEST := "堅牢度の試験（{tests}）"
const DYEING_RATIONALE_DYE := "染色"
const DYEING_RATIONALE_TEST := "堅牢度の試験"
const DYEING_FIBRES := {"wool": "dyeing_panel.fibre.wool", "cotton": "dyeing_panel.fibre.cotton"}
const DYEING_MORDANTS := {"none": "dyeing_panel.mordant.none", "alum": "dyeing_panel.mordant.alum", "iron": "dyeing_panel.mordant.iron"}
const DYEING_STUFFS := {"madder": "dyeing_panel.name.madder", "alizarin_paste": "dyeing_panel.name.alizarin_paste"}
const DYEING_TESTS := {"light": "dyeing_panel.test.light", "washing": "dyeing_panel.test.washing", "rubbing": "dyeing_panel.test.rubbing"}
const DYEING_TEST_SEPARATOR := "・"
## FERM1-3: the fermentation bench's record methods and prediction statements.
const FERM_JUICE := "搾汁"
const FERM_SACCHARIFY := "糖化（{method}）"
const FERM_FERMENT := "発酵（{strain}）"
const FERM_POLARIMETER := "旋光の測定"
const FERM_FEHLING := "フェーリングの滴定"
const FERM_IODINE := "ヨウ素の試験"
const FERM_BALLING := "糖度の測定"
const FERM_ACID_TITRATE := FERTILIZER_TITRATION
const FERM_METHANOL_TEST := "メタノールの試験"
const FERM_RATIONALE_SUGAR := FERM_FEHLING
const FERM_RATIONALE_ETHANOL := FERM_BALLING
const FERM_RATIONALE_ACETIC := FERM_ACID_TITRATE
const FERM_PREDICTION_REDUCING_SUGAR := "予測する還元糖 {value} g/100 mL"
const FERM_PREDICTION_ETHANOL := "予測するエタノール {value} %"
const FERM_PREDICTION_ACETIC := "予測する酢酸 {value} %"
const FERM_SACCHARIFY_METHODS := {"malt": "works.ferm.saccharify.malt", "acid": "works.ferm.saccharify.acid"}
const FERM_STRAINS := {"brewing_1": "ferm_panel.strain.brewing_1", "brewing_2_cold": "ferm_panel.strain.brewing_2_cold", "wild_monosaccharide": "ferm_panel.strain.wild_monosaccharide", "slow_cask": "ferm_panel.strain.slow_cask", "fast_tower": "ferm_panel.strain.fast_tower"}
## ADV1S: the field-j benches' record methods (crates/chemifacta-research/src/saved.rs).
const ACCUMULATOR_CHARGE := "鉛蓄電池の充電"
const ACCUMULATOR_DISCHARGE := "鉛蓄電池の放電"
const ACCUMULATOR_ACID_ASSAY := "電池の酸の滴定"
const ACCUMULATOR_HYDROMETER := "電池の酸の比重"
const DRY_CELL_DISCHARGE := "乾電池の放電"
const DRY_CELL_REST := "乾電池の休止"
const DRY_CELL_ORE_ASSAY := "マンガン鉱の分析"
const NICKEL_ROAST := "鉱石の焙焼"
const NICKEL_SMELT := "マットの溶錬"
const NICKEL_REFINE := "マットの吹き"
const NICKEL_DEAD_ROAST := "死焼き"
const NICKEL_REDUCE := "酸化ニッケルの還元"
const NICKEL_HYDROXIDE := "水酸化ニッケルの沈殿"
const NICKEL_IRON_CHARGE := "ニッケル・鉄電池の充電"
const NICKEL_IRON_DISCHARGE := "ニッケル・鉄電池の放電"
const NICKEL_ASSAY := "ニッケルの分析"
const PHOTO_COAT := "感光紙の塗布"
const PHOTO_EXPOSE := "露光"
const PHOTO_DEVELOP := "現像"
const PHOTO_FIX := "定着"
const PHOTO_DENSITY := "濃度の読み"
const SILVER_MIRROR := "銀鏡"
const SILVER_RECOVERY := "銀の回収"
const BROMINE_STRIP := "苦汁からの臭素の追い出し"
const POTASSIUM_BROMIDE := "臭化カリの調製"
const BROMIDE_ASSAY := "臭化物の分析"
const EMULSION_MAKE := "乳剤の調製"
const EMULSION_RIPEN := "乳剤の熟成"
const EMULSION_WASH := "乳剤の水洗"
const DRY_PLATE_COAT := "乾板の塗布"
const COPPER_PLATE_OXIDATION := "銅板の酸化"
const COPPER_PLATE_POLISH := "黒い皮の研磨"
const COPPER_SUGAR_REDUCTION := "フェーリング液の還元"
const COPPER_FILTRATION := "沈殿のろ過"
const COPPER_TUBE_TEST := "溶け方の試験"
const COPPER_HYDROGEN_ASSAY := "水素還元の減量"
const SILICON_FURNACE := "電気炉でのケイ素の還元"
const SILICON_ASSAY := "ケイ素の分析"
const SILICON_CHLORINATION := "ケイ素の塩素化"
const SILICON_RECTIFICATION := "塩化物の精留"
const SILICON_ANALYSIS := "塩化物の分析"
## FIX5: the record of a lot carried to another bench.
const BENCH_TRANSFER := "実験台の間の移し替え"
## FERM3S: the methods of glue and preserving records.
const GLUE_STOCK_PREPARATION := "皮と骨の下ごしらえ"
const BONE_LEACHING := "骨の脱灰"
const GLUE_BOILING := "膠の煮出し"
const GLUE_FINISHING := "膠の仕上げ"
const STARCH_WASHING := "デンプンの洗い出し"
const FOOD_CURING := "食べ物の漬け込み"
const PROVISION_TEST := "膠と保存食の試験"
const PROCESS_NOTES := "プレイヤーが表示した工程計算結果。実測ではない。"
## Written by the Rust adapter as its own line of process-record notes.
const PROCESS_ESTIMATE_NOTE := "M9 工程定常計算。実測・校正済み分析ではありません。純度はM6規約の計算推定値です。"

## ELEC4S・NUC1S: the methods of aluminium and radiation records
## (crates/chemifacta-research/src/saved.rs).
const ALUMINIUM_RUN := "アルミニウムの電解"
const ALUMINIUM_HEATING := "浴の加熱"
const ALUMINIUM_BATH_ASSAY := "浴の分析"
const RADIATION_MEASURE := "放射能の測定"
const RADIATION_BACKGROUND := "背景の測定"
const RADIATION_SEPARATE := "元素の分離"
const RADIATION_FIT := "半減期の当てはめ"

## ELEC4-5S: the methods of anode and fluoride records.
const ANODE_CALCINATION := "コークスの仮焼"
const ANODE_BAKING := "陽極の焼成"
const ANODE_ASSAY := "陽極の分析"
const HYDROFLUORIC_ACID := "ふっ化水素酸の発生"
const CRYOLITE_SYNTHESIS := "氷晶石の合成"
const ALUMINIUM_FLUORIDE_SYNTHESIS := "ふっ化アルミニウムの合成"
const FLUORIDE_ASSAY := "ふっ化物の分析"

## Stored original -> catalog key.
const EXACT := {
	ANODE_CALCINATION: "saved_text.pot_materials.calcination",
	ANODE_BAKING: "saved_text.pot_materials.baking",
	ANODE_ASSAY: "saved_text.pot_materials.anode_assay",
	HYDROFLUORIC_ACID: "saved_text.pot_materials.acid",
	CRYOLITE_SYNTHESIS: "saved_text.pot_materials.cryolite",
	ALUMINIUM_FLUORIDE_SYNTHESIS: "saved_text.pot_materials.aluminium_fluoride",
	FLUORIDE_ASSAY: "saved_text.pot_materials.fluoride_assay",
	ALUMINIUM_RUN: "saved_text.aluminium.run",
	ALUMINIUM_HEATING: "saved_text.aluminium.heating",
	ALUMINIUM_BATH_ASSAY: "saved_text.aluminium.assay",
	RADIATION_MEASURE: "saved_text.radiation.measure",
	RADIATION_BACKGROUND: "saved_text.radiation.background",
	RADIATION_SEPARATE: "saved_text.radiation.separate",
	RADIATION_FIT: "saved_text.radiation.fit",
	"アンモニアの回収": "saved_text.recovery.purpose",
	"滴定する": "saved_text.recovery.method_titration",
	"小型の試験塔": "saved_text.recovery.method_test_tower",
	"建設": "saved_text.ledger.construction",
	"輸送": "saved_text.ledger.transport",
	CHALLENGE_INSPECTION_NOTES: "saved_text.challenge.inspection_notes",
	CHALLENGE_PROCEDURE_METHOD: "saved_text.challenge.procedure_method",
	CHALLENGE_PROCEDURE_NOTES: "saved_text.challenge.procedure_notes",
	"試験塔の入口と出口の濃度から性能を求めた": "saved_text.recovery.rationale_tower",
	"吸収液を逆滴定して回収率を測った": "saved_text.recovery.rationale_titration",
	"事前の予測と、別の試料で測った値を比べた": "saved_text.recovery.rationale_independent_sample",
	"同じ条件で独立に行った再実験と比べた": "saved_text.recovery.rationale_replication",
	"物質と熱の収支を確かめたパイロット運転と、研究室の記録を比べた": "saved_text.recovery.rationale_pilot",
	"選んだ運転条件での回収率を、測る前に予測した": "saved_text.recovery.prediction_recovery",
	"硫酸の製造": "saved_text.sulfuric.purpose",
	"ガラス鐘の中で燃やす": "saved_text.sulfuric.method_bell_jar",
	"鉛室法": "saved_text.sulfuric.method_pilot",
	"回収塔の試験": "saved_text.sulfuric.method_absorber",
	"鐘の中で硫黄を燃やし、水に溶けた酸を滴定した": "saved_text.sulfuric.rationale_bell_jar",
	"塩化バリウムの沈殿が希塩酸に溶けるかを確かめた": "saved_text.sulfuric.rationale_precipitate",
	"選んだ条件で硫酸になる割合を、測る前に予測した": "saved_text.sulfuric.prediction_sulfate",
	"パイロットの鉛室の運転と、研究室の記録を比べた": "saved_text.sulfuric.rationale_pilot",
	"回収塔の入口と出口の窒素酸化物から回収率を求めた": "saved_text.sulfuric.rationale_absorber",
	# R3b: the pre-heater study's automatic entries (crates/chemifacta-research/src/saved.rs).
	"石灰を入れる前と後に分けて蒸留し、出てきたアンモニアをそれぞれ滴定した": "saved_text.preheater.rationale_free_and_fixed",
	"出てくる気体を水酸化バリウム水溶液に通し、二酸化炭素を確かめた": "saved_text.preheater.rationale_gas_wash",
	"予熱部の段数を変えたパイロットの運転と、研究室の記録を比べた": "saved_text.preheater.rationale_pilot",
	# data/challenges/salt_lake.toml provisional_note: part of the challenge
	# definition whose fingerprint a challenge save must match, so it stays.
	"97質量%・提出量・検査精度・報酬はM6の暫定ゲーム設定。依頼主は乾燥物基準のNaCl推定純度・提出量・合否と商人としての品質所見を返す。品質所見の閾値はゲーム上の簡略化。食品としての安全性や規格適合を保証する基準ではない。": "saved_text.challenge.provisional_note",
	PROCESS_METHOD: "saved_text.process.method",
	PROCESS_NOTES: "saved_text.process.notes",
	# ADV1S.
	ACCUMULATOR_CHARGE: "saved_text.adv.accumulator_charge",
	ACCUMULATOR_DISCHARGE: "saved_text.adv.accumulator_discharge",
	ACCUMULATOR_ACID_ASSAY: "saved_text.adv.accumulator_acid_assay",
	ACCUMULATOR_HYDROMETER: "saved_text.adv.accumulator_hydrometer",
	DRY_CELL_DISCHARGE: "saved_text.adv.dry_cell_discharge",
	DRY_CELL_REST: "saved_text.adv.dry_cell_rest",
	DRY_CELL_ORE_ASSAY: "saved_text.adv.dry_cell_ore_assay",
	NICKEL_ROAST: "saved_text.adv.nickel_roast",
	NICKEL_SMELT: "saved_text.adv.nickel_smelt",
	NICKEL_REFINE: "saved_text.adv.nickel_refine",
	NICKEL_DEAD_ROAST: "saved_text.adv.nickel_dead_roast",
	NICKEL_REDUCE: "saved_text.adv.nickel_reduce",
	NICKEL_HYDROXIDE: "saved_text.adv.nickel_hydroxide",
	NICKEL_IRON_CHARGE: "saved_text.adv.nickel_iron_charge",
	NICKEL_IRON_DISCHARGE: "saved_text.adv.nickel_iron_discharge",
	NICKEL_ASSAY: "saved_text.adv.nickel_assay",
	PHOTO_COAT: "saved_text.adv.photo_coat",
	PHOTO_EXPOSE: "saved_text.adv.photo_expose",
	PHOTO_DEVELOP: "saved_text.adv.photo_develop",
	PHOTO_FIX: "saved_text.adv.photo_fix",
	PHOTO_DENSITY: "saved_text.adv.photo_density",
	SILVER_MIRROR: "saved_text.adv.silver_mirror",
	SILVER_RECOVERY: "saved_text.adv.silver_recovery",
	BROMINE_STRIP: "saved_text.adv.bromine_strip",
	POTASSIUM_BROMIDE: "saved_text.adv.potassium_bromide",
	BROMIDE_ASSAY: "saved_text.adv.bromide_assay",
	EMULSION_MAKE: "saved_text.adv.emulsion_make",
	EMULSION_RIPEN: "saved_text.adv.emulsion_ripen",
	EMULSION_WASH: "saved_text.adv.emulsion_wash",
	DRY_PLATE_COAT: "saved_text.adv.dry_plate_coat",
	COPPER_PLATE_OXIDATION: "saved_text.adv.copper_plate_oxidation",
	COPPER_PLATE_POLISH: "saved_text.adv.copper_plate_polish",
	COPPER_SUGAR_REDUCTION: "saved_text.adv.copper_sugar_reduction",
	COPPER_FILTRATION: "saved_text.adv.copper_filtration",
	COPPER_TUBE_TEST: "saved_text.adv.copper_tube_test",
	COPPER_HYDROGEN_ASSAY: "saved_text.adv.copper_hydrogen_assay",
	BENCH_TRANSFER: "saved_text.adv.bench_transfer",
	# FERM3S.
	GLUE_STOCK_PREPARATION: "saved_text.adv.glue_stock_preparation",
	BONE_LEACHING: "saved_text.adv.bone_leaching",
	GLUE_BOILING: "saved_text.adv.glue_boiling",
	GLUE_FINISHING: "saved_text.adv.glue_finishing",
	STARCH_WASHING: "saved_text.adv.starch_washing",
	FOOD_CURING: "saved_text.adv.food_curing",
	PROVISION_TEST: "saved_text.adv.provision_test",
	SILICON_FURNACE: "saved_text.adv.silicon_furnace",
	SILICON_ASSAY: "saved_text.adv.silicon_assay",
	SILICON_CHLORINATION: "saved_text.adv.silicon_chlorination",
	SILICON_RECTIFICATION: "saved_text.adv.silicon_rectification",
	SILICON_ANALYSIS: "saved_text.adv.silicon_analysis",
	# CER1c.
	LIME_SLAKE: "saved_text.ceramics.lime_slake",
	CERAMICS_RATIONALE_GLASS_MASS: "saved_text.ceramics.rationale_glass_mass",
	CERAMICS_RATIONALE_CALCINE: "saved_text.ceramics.rationale_calcine",
	CERAMICS_RATIONALE_STRENGTH: "saved_text.ceramics.rationale_strength",
	CERAMICS_RATIONALE_PORCELAIN_MASS: "saved_text.ceramics.rationale_porcelain_mass",
	PORCELAIN_ABSORPTION: "saved_text.ceramics.porcelain_absorption",
	# ACID2c.
	FERTILIZER_HCL_ABSORB: "saved_text.fertilizer.hcl_absorb",
	FERTILIZER_SSP_MIX: "saved_text.fertilizer.ssp_mix",
	FERTILIZER_AMMONIUM_SULFATE: "saved_text.fertilizer.ammonium_sulfate",
	FERTILIZER_TITRATION: "saved_text.fertilizer.titration",
	FERTILIZER_RATIONALE_PHOSPHORUS: "saved_text.fertilizer.rationale_phosphorus",
	FERTILIZER_AMMONIA_ASSAY: "saved_text.fertilizer.ammonia_assay",
	# FAT1c.
	SOAP_HARDNESS: "saved_text.soap.hardness",
	SOAP_RATIONALE_SV: "saved_text.soap.rationale_sv",
	SOAP_RATIONALE_HARDNESS: "saved_text.soap.rationale_hardness",
	# ELEC1c.
	ELEC_EMF: "saved_text.elec.emf",
	ELEC_DISCHARGE: "saved_text.elec.discharge",
	ELEC_WEIGH: "saved_text.elec.weigh",
	ELEC_GAS_VOLUME: "saved_text.elec.gas_volume",
	# MET2S-1.
	ELEC_COPPER_ASSAY: "saved_text.elec.copper_assay",
	# ORG1e.
	ORGANIC_SPIRIT: "saved_text.organic.spirit",
	ORGANIC_STAGES: "saved_text.organic.stages",
	ORGANIC_GRAVITY: "saved_text.organic.gravity",
	# ORG1d-2.
	DYEING_RATIONALE_DYE: "saved_text.dyeing.rationale_dye",
	DYEING_RATIONALE_TEST: "saved_text.dyeing.rationale_test",
	# ELEC2c.
	SALT_GAS: "saved_text.salt.gas",
	SALT_CATHOLYTE: "saved_text.salt.catholyte",
	SALT_BLEACH: "saved_text.salt.bleach",
	SALT_CHLORINE: "saved_text.salt.chlorine",
	# HP1c.
	HP_TITRATE: "saved_text.hp.titrate",
	HP_WATER: "saved_text.hp.water",
	# HP1f-1.2.
	COAL_SHIFT: "saved_text.coal.shift",
	COAL_SCRUB: "saved_text.coal.scrub",
	COAL_COPPER: "saved_text.coal.copper",
	COAL_MONOXIDE: "saved_text.coal.monoxide",
	COKE_SEPARATE: "saved_text.coke.separate",
	# HP1e-3.
	NITRIC_OXIDATION: "saved_text.nitric.oxidation",
	NITRIC_TITRATE: "saved_text.nitric.titrate",
	NITRIC_SULFURIC_TITRATE: "saved_text.nitric.sulfuric_titrate",
	NITRIC_CAKE_TITRATE: "saved_text.nitric.cake_titrate",
	# POLY1b-2.
	RUBBER_ASSAY: "saved_text.rubber.assay",
	RUBBER_TRIAL: "saved_text.rubber.trial",
	# POLY1c-3.
	RESIN_CONDENSE_AMMONIA: "saved_text.resin.condense_ammonia",
	RESIN_CONDENSE_ACID: "saved_text.resin.condense_acid",
	RESIN_ABSORPTION: "resin_panel.method.absorption",
	RESIN_STRENGTH: "resin_panel.method.strength",
	# POLY1d-3.
	CELLULOSE_COOK_SULFITE: "saved_text.rayon.cook_sulfite",
	CELLULOSE_COOK_SODA: "saved_text.rayon.cook_soda",
	CELLULOSE_VISCOSE: "saved_text.rayon.viscose",
	CELLULOSE_SPIN_VISCOSE: "saved_text.rayon.spin_viscose",
	CELLULOSE_SPIN_CUPRA: "saved_text.rayon.spin_cupra",
	CELLULOSE_CAST: "saved_text.rayon.cast",
	CELLULOSE_TEST: "saved_text.rayon.test",
	# PET1c-2.
	PETROLEUM_DISTILL: "saved_text.petroleum.distill",
	PETROLEUM_DISTILL_CRACKING: "saved_text.petroleum.distill_cracking",
	PETROLEUM_RETORT: "saved_text.petroleum.retort",
	PETROLEUM_ACID_WASH: "saved_text.petroleum.acid_wash",
	PETROLEUM_PRESS: "saved_text.petroleum.press",
	PETROLEUM_FIRE_TEST: "saved_text.petroleum.fire_test",
	# FERM1-3.
	FERM_JUICE: "saved_text.ferm.juice",
	FERM_POLARIMETER: "saved_text.ferm.polarimeter",
	FERM_FEHLING: "saved_text.ferm.fehling",
	FERM_IODINE: "saved_text.ferm.iodine",
	FERM_BALLING: "saved_text.ferm.balling",
	FERM_METHANOL_TEST: "saved_text.ferm.methanol_test",
	PROCESS_ESTIMATE_NOTE: "saved_text.process.estimate_note",
}

## Ledger-only originals (crates/chemifacta-economy/src/saved.rs). Kept apart
## from EXACT so that a player's notebook line "炭酸ガス" stays as typed.
const LEDGER_EXACT := {
	"調査": "saved_text.ledger.survey",
	"人件費": "saved_text.ledger.labor",
	"研究員の給与": "saved_text.ledger.researcher_wages",
	"実験台の器具": "saved_text.ledger.bench_apparatus",
	"維持費": "saved_text.ledger.upkeep",
	"処分": "saved_text.ledger.disposal",
	"小口": "ledger.loan_names.small",
	"中口": "ledger.loan_names.medium",
	"大口": "ledger.loan_names.large",
	"長期借入": "ledger.loan_names.long",
	"硫酸塩法": "saved_text.ledger.method_sulfate",
	"アンモニア法": "saved_text.ledger.method_ammonia",
	# SALT1b-2: the saltworks' construction and running costs.
	"製塩所": "saved_text.ledger.method_saltworks",
	"食塩": "saved_text.ledger.material_salt",
	"鹹水": "saved_text.ledger.material_brine",
	"石灰石": "saved_text.ledger.material_limestone",
	"炭": "saved_text.ledger.material_carbon",
	"水": "saved_text.ledger.material_water",
	"硫酸": "saved_text.ledger.material_sulfuric_acid",
	"硫黄": "saved_text.ledger.material_sulfur",
	"アンモニア": "saved_text.ledger.material_ammonia",
	"炭酸ガス": "saved_text.ledger.material_carbon_dioxide",
	"ソーダ灰": "saved_text.ledger.material_soda_ash",
	"残渣": "saved_text.ledger.material_residue",
	"廃液": "saved_text.ledger.material_liquid_waste",
	"回収した塩酸": "saved_text.ledger.material_recovered_acid",
	# CH1b: lead-chamber raw materials (existing catalog wording).
	"黄鉄鉱": "planet.resource.pyrite",
	"硝石": "sulfuric_panel.reagent_nitre",
	# ACID2d-1: fertilizer market & feedstocks.
	"肥料": "saved_text.ledger.fertilizer",
	"リン鉱石": "saved_text.ledger.material_phosphate_rock",
	"骨灰": "saved_text.ledger.material_bone_ash",
	# FAT1d: soap feedstock purchases, soap sales, and soap works.
	"獣脂": "works.item.tallow",
	"重クロム酸カリ": "works.item.potassium_dichromate",
	"発煙硫酸": "works.item.fuming_sulfuric_acid",
	"塩素酸カリ": "works.item.potassium_chlorate",
	"ヤシ油": "works.item.coconut_oil",
	"石けん": "works.item.soap",
	"石けん工場": "works.name.soap_works",
	# POLY1e: the rubber works' ledger names.
	"生ゴム（洗う前）": "works.item.crude_rubber",
	# ELEC3d: the blister the electrolytic refinery buys.
	"粗銅": "works.item.blister_copper",
	"亜鉛": "works.item.zinc",
	"くず鉄と石灰": "saved_text.ledger.scrap_and_lime",
	"銅": "saved_text.ledger.copper",
	"黒い鉄板と酸と獣脂": "saved_text.ledger.tinplate_materials",
	"布と配合剤": "saved_text.ledger.rubber_materials",
	# POLY1c-2: the casein plastic works' milk and the resin works' chemicals.
	"脱脂乳": "works.item.skim_milk",
	"薬品代": "saved_text.ledger.merchant_chemicals",
	# FERM1-2 / FERM1-3: crops bought for fermentation works.
	"作物（穂実・甘根・丸芋）": "saved_text.ledger.crops",
	"獣の皮・骨・肉の買い入れ": "saved_text.ledger.animal_supplies",
	# ACID2e: commercial explosives, repair, and compensation.
	"黒色火薬": "works.item.black_powder",
	"ダイナマイト": "works.item.dynamite",
	"修理": "saved_text.ledger.repair",
	"事故の補償": "saved_text.ledger.compensation",
	# ECON5: the sales of raw goods, by their codes (data/economy/raw-sales.toml).
	"raw:wood": "works.item.wood",
	"raw:coal": "planet.resource.coal",
	"raw:coal_carbon": "planet.resource.coal",
	"raw:limestone": "planet.resource.limestone",
	"raw:sulfur": "saved_text.ledger.material_sulfur",
	"raw:pyrite": "planet.resource.pyrite",
	"raw:nitre": "sulfuric_panel.reagent_nitre",
	"raw:copper_ore": "planet.resource.copper_ore",
	"raw:lead_ore": "planet.resource.lead_ore",
	"raw:zinc_ore": "planet.resource.zinc_ore",
	"raw:tin_ore": "planet.resource.tin_ore",
	"raw:mercury_ore": "planet.resource.mercury_ore",
	"raw:iron_ore": "planet.resource.hematite",
}

## Clients of the founding region's orders (generated, data/economy/orders.toml
## and the salt-lake challenge). W3.1: shown with the city name like the other
## cities' clients (「セランの塩商組合」); the stored originals stay as they are.
const ORDER_CLIENTS := {
	"交易都市の塩商組合": "saved_text.order.client_salt_guild_city",
	"交易都市のガラス工房組合": "saved_text.order.client_glass_guild_city",
	"交易都市の石けん職人組合": "saved_text.order.client_soap_guild_city",
}
## PH1c: the clients later phases add, stored as keys. In the founding region
## the name stands alone, as the card of the phase announces it.
const LATER_CLIENTS := {
	"great_work.client.harbour_shipowners": "great_work.client.phase_2",
	"great_work.client.capital_offices": "great_work.client.phase_3",
	"great_work.client.state_granary": "great_work.client.phase_4",
}
## The salt-lake challenge's inspecting client (its notebook method line).
const CHALLENGE_CLIENT := "交易都市の塩商組合"

## Clients of a city outside the founding region (W3): the stored original
## holds the planet region number; the screen shows 「{都市名}の…」.
const REGIONAL_ORDER_CLIENTS := [
	["地域{region}の塩商組合", "saved_text.order.client_salt_guild_city"],
	["地域{region}のガラス工房組合", "saved_text.order.client_glass_guild_city"],
	["地域{region}の石けん職人組合", "saved_text.order.client_soap_guild_city"],
	["great_work.client.harbour_shipowners@{region}", "saved_text.order.client_harbour_shipowners_city"],
	["great_work.client.capital_offices@{region}", "saved_text.order.client_capital_offices_city"],
	["great_work.client.state_granary@{region}", "saved_text.order.client_state_granary_city"],
]
## City name keys of the planet region slots (data/planet/planet.toml).
const REGION_CITY_KEYS := {1: "planet.city.salt_basin", 2: "planet.city.coastal_port", 3: "planet.city.coal_iron_hills",
	4: "planet.city.volcanic_field", 5: "planet.city.alluvial_plain", 6: "planet.city.arid_plateau"}

## Inspection results, short failure reasons and merchant findings inside the
## inspection notes line (crates/chemifacta-challenge/src/saved.rs).
const INSPECTION_RESULTS := {"合格": "saved_text.challenge.result_pass", "不合格": "saved_text.challenge.result_fail"}
const INSPECTION_REASON_MASS := "提出量不足"
const INSPECTION_REASON_PURITY := "{component}純度不足"
const INSPECTION_REASON_SEPARATOR := "、"
const QUALITY_FINDINGS := {
	"苦みがある": "saved_text.challenge.finding_bitter",
	"湿気を吸って固まりやすい": "saved_text.challenge.finding_hygroscopic",
	"水に溶かすと濁る": "saved_text.challenge.finding_cloudy",
	METALLURGY_ASSAY: "saved_text.metallurgy.assay",
	METALLURGY_LEAD_ASSAY: "saved_text.metallurgy.assay_lead",
	METALLURGY_SILVER_ASSAY: "saved_text.metallurgy.assay_silver",
	METALLURGY_ZINC_ASSAY: "saved_text.metallurgy.assay_zinc",
	METALLURGY_TIN_ASSAY: "saved_text.metallurgy.assay_tin",
	METALLURGY_MERCURY_ASSAY: "saved_text.metallurgy.assay_mercury",
	METALLURGY_RATIONALE_CRUCIBLE: "saved_text.metallurgy.rationale_crucible",
	METALLURGY_RATIONALE_RETORT: "saved_text.metallurgy.rationale_retort",
}

## [stored template, catalog key, {placeholder: how its value is shown}].
## A stored text matches when it has the template's fixed parts; each
## placeholder's value is shown as stored ("") or converted:
## "percent" (kg/kg -> %.1f), "number" (at most 6 significant digits, so a
## stored 0.000015000000000000002 shows as 0.000015), "client" (ORDER_CLIENTS), "result",
## "reasons", "finding". A value that cannot be converted means no match.
const TEMPLATES := [
	["依頼主検査 #{attempt}: 提出質量 {mass} kg（分解能 {mass_resolution} kg、標準不確かさ {mass_uncertainty} kg、最大誤差 ±{mass_error} kg）。{component}測定質量分率 {fraction}（乾燥物基準）（分解能 {fraction_resolution}、標準不確かさ {fraction_uncertainty}、最大誤差 ±{fraction_error}）。判定: {result}。不合格理由: {reasons}。",
		"saved_text.challenge.inspection_summary",
		{"mass": "number", "mass_resolution": "number", "mass_uncertainty": "number", "mass_error": "number", "fraction": "percent", "fraction_resolution": "percent", "fraction_uncertainty": "percent", "fraction_error": "percent", "result": "result", "reasons": "reasons"}],
	["商人の品質所見: {finding}。", "saved_text.challenge.quality_line", {"finding": "finding"}],
	["等価段の高さ {center} m（±{half}）", "saved_text.recovery.prediction_hetp", {}],
	["段効率 {center}（±{half}）", "saved_text.recovery.prediction_efficiency", {}],
	["母液の遊離のアンモニア {center} g/L（±{half}）", "saved_text.preheater.prediction_free_ammonia", {}],
	["製品 1 t あたりの石灰石 {center} kg（±{half}）", "saved_text.preheater.prediction_limestone", {}],
	[WORK_BENCH_NAME_MANY, "saved_text.research.bench_name_many", {"sample": "specimen", "others": "integer", "operations": "integer"}],
	[WORK_BENCH_NAME, "saved_text.research.bench_name", {"sample": "specimen", "operations": "integer"}],
	[WORK_PANEL_NAME, "saved_text.research.panel_name", {"panel": "work_panel", "action": "work_action"}],
	[METALLURGY_CRUCIBLE, "saved_text.metallurgy.crucible", {"temperature": "integer", "atmosphere": "atmosphere", "minutes": "integer"}],
	[METALLURGY_RETORT, "saved_text.metallurgy.retort", {"temperature": "integer"}],
	[METALLURGY_PREDICTION, "saved_text.metallurgy.prediction", {}],
	[METALLURGY_PREDICTION_LEAD, "saved_text.metallurgy.prediction_lead", {}],
	[METALLURGY_PREDICTION_SILVER, "saved_text.metallurgy.prediction_silver", {}],
	[METALLURGY_PREDICTION_ZINC, "saved_text.metallurgy.prediction_zinc", {}],
	[METALLURGY_PREDICTION_TIN, "saved_text.metallurgy.prediction_tin", {}],
	[METALLURGY_PREDICTION_MERCURY, "saved_text.metallurgy.prediction_mercury", {}],
	[GLASS_MELT, "saved_text.ceramics.glass_melt", {"temperature": "integer", "minutes": "integer"}],
	[GLASS_FORM, "saved_text.ceramics.glass_form", {"temperature": "integer"}],
	[GLASS_ANNEAL, "saved_text.ceramics.glass_anneal", {"temperature": "integer", "minutes": "integer"}],
	[LIME_CALCINE, "saved_text.ceramics.lime_calcine", {"temperature": "integer", "minutes": "integer", "ventilation": "ventilation"}],
	[LIME_MOULD, "saved_text.ceramics.lime_mould", {"shape": "shape", "count": "integer"}],
	[LIME_CURE, "saved_text.ceramics.lime_cure", {"place": "place"}],
	[LIME_TEST, "saved_text.ceramics.lime_test", {"mode": "strength_mode"}],
	[PORCELAIN_FIRE, "saved_text.ceramics.porcelain_fire", {"temperature": "integer", "minutes": "integer"}],
	[PORCELAIN_GLAZE, "saved_text.ceramics.porcelain_glaze", {"temperature": "integer", "minutes": "integer"}],
	[CERAMICS_PREDICTION_PORCELAIN_MASS, "saved_text.ceramics.prediction_porcelain_mass", {}],
	[CERAMICS_PREDICTION_GLASS_MASS, "saved_text.ceramics.prediction_glass_mass", {}],
	[CERAMICS_PREDICTION_STRENGTH, "saved_text.ceramics.prediction_strength", {}],
	[FERTILIZER_HCL_GENERATE, "saved_text.fertilizer.hcl_generate", {"temperature": "integer"}],
	[FERTILIZER_SSP_CURE, "saved_text.fertilizer.ssp_cure", {"days": "integer"}],
	[FERTILIZER_PHOSPHORUS_ASSAY, "saved_text.fertilizer.phosphorus_assay", {"mode": "phosphorus_mode"}],
	[FERTILIZER_PREDICTION_P2O5, "saved_text.fertilizer.prediction_p2o5", {}],
	[SOAP_CAUSTICIZE, "saved_text.soap.causticize", {"temperature": "integer", "minutes": "integer"}],
	[SOAP_SAPONIFY, "saved_text.soap.saponify", {"temperature": "integer", "minutes": "integer"}],
	[SOAP_SALT_OUT, "saved_text.soap.salt_out", {}],
	[SOAP_TITRATE, "saved_text.soap.titrate", {"method": "soap_method"}],
	[SOAP_PREDICTION_SV, "saved_text.soap.prediction_sv", {}],
	[ELEC_ELECTROLYSIS, "saved_text.elec.electrolysis", {"source": "elec_source"}],
	[ELEC_PREDICTION_EMF, "saved_text.elec.prediction_emf", {}],
	[ELEC_PREDICTION_LIQUOR, "saved_text.elec.prediction_liquor", {}],
	[ELEC_PREDICTION_PERCENT, "saved_text.elec.prediction_percent", {}],
	[ELEC_PREDICTION_GRAMS, "saved_text.elec.prediction_grams", {}],
	[ORGANIC_TAR, "saved_text.organic.tar", {"still": "organic_still"}],
	[ORGANIC_PREDICTION_STAGES, "saved_text.organic.prediction_stages", {}],
	[DYEING_DYE, "saved_text.dyeing.dye", {"fibre": "dye_fibre", "mordant": "dye_mordant", "dyestuff": "dye_stuff"}],
	[DYEING_TEST, "saved_text.dyeing.test", {"tests": "dye_tests"}],
	[SALT_ELECTROLYSIS, "saved_text.salt.electrolysis", {"anode": "salt_anode"}],
	[SALT_PREDICTION_EFFICIENCY, "saved_text.salt.prediction_efficiency", {}],
	[HP_SYNTHESIS, "saved_text.hp.synthesis", {"pressure": "integer", "temperature": "integer"}],
	[HP_PREDICTION_AMMONIA, "saved_text.hp.prediction_ammonia", {}],
	[COAL_GENERATE, "saved_text.coal.generate", {"gas": "coal_gas"}],
	[COAL_PREDICTION_MONOXIDE, "saved_text.coal.prediction_monoxide", {}],
	[AIR_LIQUEFY, "saved_text.air.liquefy", {"machine": "air_machine"}],
	[AIR_PLANT, "saved_text.air.plant", {"machine": "air_machine", "columns": "air_columns"}],
	[AIR_PREDICTION_OXYGEN, "saved_text.air.prediction_oxygen", {}],
	[AIR_PREDICTION_NITROGEN, "saved_text.air.prediction_nitrogen", {}],
	[COKE_PREDICTION_HYDROGEN, "saved_text.coke.prediction_hydrogen", {}],
	[NITRIC_RETORT, "saved_text.nitric.retort", {"temperature": "integer"}],
	[NITRIC_PREDICTION, "saved_text.nitric.prediction", {}],
	[RUBBER_CURE, "saved_text.rubber.cure", {"temperature": "integer", "minutes": "integer"}],
	[RUBBER_PREDICTION_SULPHUR, "saved_text.rubber.prediction_sulphur", {}],
	[RESIN_CURE, "saved_text.resin.cure", {"temperature": "integer"}],
	[RESIN_PREDICTION_GRAVITY, "saved_text.resin.prediction_gravity", {}],
	[RESIN_PREDICTION_ABSORPTION, "saved_text.resin.prediction_absorption", {}],
	[RESIN_PREDICTION_TENSILE, "saved_text.resin.prediction_tensile", {}],
	[RAYON_PREDICTION_WET, "saved_text.rayon.prediction_wet", {}],
	[RAYON_PREDICTION_GRAVITY, "saved_text.rayon.prediction_gravity", {}],
	[FERM2_PREDICTION_MELTING, "saved_text.ferm2.prediction_melting", {}],
	[FERM2_PREDICTION_GRAVITY, "saved_text.ferm2.prediction_gravity", {}],
	[FERM2_PREDICTION_BRIX, "saved_text.ferm2.prediction_brix", {}],
	[FERM2_PREDICTION_POLARISATION, "saved_text.ferm2.prediction_polarisation", {}],
	[FERM2_TEST, "saved_text.ferm2.test", {}],
	[PETROLEUM_PREDICTION_FIRE, "saved_text.petroleum.prediction_fire", {}],
	[PETROLEUM_PREDICTION_GRAVITY, "saved_text.petroleum.prediction_gravity", {}],
	[FERM_SACCHARIFY, "saved_text.ferm.saccharify", {"method": "ferm_saccharify_method"}],
	[FERM_FERMENT, "saved_text.ferm.ferment", {"strain": "ferm_strain"}],
	[FERM_PREDICTION_REDUCING_SUGAR, "saved_text.ferm.prediction_reducing_sugar", {}],
	[FERM_PREDICTION_ETHANOL, "saved_text.ferm.prediction_ethanol", {}],
	[FERM_PREDICTION_ACETIC, "saved_text.ferm.prediction_acetic", {}],
]

## Generated special orders (crates/chemifacta-economy/src/saved.rs).
const ORDER_TEMPLATES := [
	["{client}の塩", "saved_text.order.salt_title", {"client": "client"}],
	["{client}向けのソーダ灰", "saved_text.order.soda_title", {"client": "client"}],
	["{client}で使う塩が足りない。{quantity}を{deadline}日以内に納めてほしい。質は{quality}以上で頼む。", "saved_text.order.salt_request", {"client": "client", "quantity": "kilograms", "deadline": "integer", "quality": "whole_percent"}],
	["{client}でソーダ灰が不足している。{quantity}を{deadline}日以内に用意してほしい。純度は{quality}以上が必要だ。", "saved_text.order.soda_request", {"client": "client", "quantity": "kilograms", "deadline": "integer", "quality": "whole_percent"}],
]

static var _patterns := {}

## [stored prefix, stored suffix, catalog key, numbered]. The catalog text has
## one %d (numbered) or %s for the generated part between prefix and suffix.
const AFFIXED := [
	[CHALLENGE_INSPECTION_PURPOSE, "", "saved_text.challenge.inspection_purpose", true],
	[CHALLENGE_PROCEDURE_PURPOSE, "", "saved_text.challenge.procedure_purpose", true],
	[CHALLENGE_PROCEDURE_TITLE, "", "saved_text.challenge.procedure_title", true],
	[PROCESS_PURPOSE_PREFIX, PROCESS_PURPOSE_SUFFIX, "saved_text.process.purpose", false],
	## RT1b-2: the specimen of a research job's record (research saved.rs).
	[WORK_SPECIMEN, "", "saved_text.research.specimen", true],
]


static func challenge_inspection_purpose(attempt: int) -> String:
	return CHALLENGE_INSPECTION_PURPOSE + str(attempt)


static func challenge_procedure_purpose(attempt: int) -> String:
	return CHALLENGE_PROCEDURE_PURPOSE + str(attempt)


static func challenge_procedure_title(attempt: int) -> String:
	return CHALLENGE_PROCEDURE_TITLE + str(attempt)


## MET1c-2: the stored statement of an iron-fraction prediction (%); MET3S.1:
## of a lead or a silver fraction (`what` "lead", "silver"; else iron).
static func metallurgy_prediction(percent: float, what: String = "iron") -> String:
	var template: String = {"lead": METALLURGY_PREDICTION_LEAD, "silver": METALLURGY_PREDICTION_SILVER, "zinc": METALLURGY_PREDICTION_ZINC, "tin": METALLURGY_PREDICTION_TIN, "mercury": METALLURGY_PREDICTION_MERCURY}.get(what, METALLURGY_PREDICTION)
	return template.format({"value": "%.1f" % percent})


## CER1c: the stored statements of the ceramics panel's predictions.
static func ceramics_prediction_glass_mass(grams: float) -> String:
	return CERAMICS_PREDICTION_GLASS_MASS.format({"value": "%.1f" % grams})


static func ceramics_prediction_strength(megapascals: float) -> String:
	return CERAMICS_PREDICTION_STRENGTH.format({"value": "%.2f" % megapascals})


static func ceramics_prediction_porcelain_mass(grams: float) -> String:
	return CERAMICS_PREDICTION_PORCELAIN_MASS.format({"value": "%.1f" % grams})


## ACID2c: the stored statement of the acids and fertilizer panel's P2O5 prediction.
static func fertilizer_prediction_p2o5(percent: float) -> String:
	return FERTILIZER_PREDICTION_P2O5.format({"value": "%.1f" % percent})


## FAT1c: the stored statement of a saponification value prediction (mg KOH/g).
static func soap_prediction_sv(mg_koh_per_g: float) -> String:
	return SOAP_PREDICTION_SV.format({"value": "%.1f" % mg_koh_per_g})


## ELEC1c: the stored statement of an open-circuit EMF prediction (V).
static func elec_prediction_emf(volts: float) -> String:
	return ELEC_PREDICTION_EMF.format({"value": "%.2f" % volts})


## MET2S-1: the stored statements of an analysis prediction (g/L; %).
static func elec_prediction_liquor(grams_per_litre: float) -> String:
	return ELEC_PREDICTION_LIQUOR.format({"value": "%.2f" % grams_per_litre})


static func elec_prediction_percent(percent: float) -> String:
	return ELEC_PREDICTION_PERCENT.format({"value": "%.3f" % percent})


## MET2S-1.1: the stored statement of an electrode's mass-change prediction (g).
static func elec_prediction_grams(grams: float) -> String:
	return ELEC_PREDICTION_GRAMS.format({"value": "%.3f" % grams})


## ORG1e: the stored statement of a theoretical-stage prediction.
static func organic_prediction_stages(stages: float) -> String:
	return ORGANIC_PREDICTION_STAGES.format({"value": "%.1f" % stages})


## ELEC2c: the stored statement of a current-efficiency prediction (%).
static func salt_prediction_efficiency(percent: float) -> String:
	return SALT_PREDICTION_EFFICIENCY.format({"value": "%.1f" % percent})


## POLY1b-2: the stored statement of a combined-sulphur prediction (%).
static func rubber_prediction_sulphur(percent: float) -> String:
	return RUBBER_PREDICTION_SULPHUR.format({"value": "%.1f" % percent})


## POLY1c-3: the stored statements of the resin bench's three predictions.
static func resin_prediction_gravity(value: float) -> String:
	return RESIN_PREDICTION_GRAVITY.format({"value": "%.2f" % value})


static func resin_prediction_absorption(percent: float) -> String:
	return RESIN_PREDICTION_ABSORPTION.format({"value": "%.2f" % percent})


static func resin_prediction_tensile(mpa: float) -> String:
	return RESIN_PREDICTION_TENSILE.format({"value": "%.1f" % mpa})


## POLY1d-3: the stored statements of the regenerated-cellulose bench's two predictions.
static func rayon_prediction_wet(g_per_denier: float) -> String:
	return RAYON_PREDICTION_WET.format({"value": "%.2f" % g_per_denier})


static func rayon_prediction_gravity(value: float) -> String:
	return RAYON_PREDICTION_GRAVITY.format({"value": "%.2f" % value})


## FERM2-4: the stored statements of the pharmaceutical and food benches' predictions.
static func ferm2_prediction_melting(celsius: float) -> String:
	return FERM2_PREDICTION_MELTING.format({"value": "%.1f" % celsius})


static func ferm2_prediction_gravity(value: float) -> String:
	return FERM2_PREDICTION_GRAVITY.format({"value": "%.3f" % value})


static func ferm2_prediction_brix(value: float) -> String:
	return FERM2_PREDICTION_BRIX.format({"value": "%.1f" % value})


static func ferm2_prediction_polarisation(value: float) -> String:
	return FERM2_PREDICTION_POLARISATION.format({"value": "%.1f" % value})


## PET1c-2: the stored statements of the petroleum bench's predictions.
static func petroleum_prediction_fire(celsius: float) -> String:
	return PETROLEUM_PREDICTION_FIRE.format({"value": "%.1f" % celsius})


static func petroleum_prediction_gravity(gravity: float) -> String:
	return PETROLEUM_PREDICTION_GRAVITY.format({"value": "%.3f" % gravity})


## FERM1-3: the stored statements of the fermentation bench's predictions.
static func ferm_prediction_reducing_sugar(g_per_100ml: float) -> String:
	return FERM_PREDICTION_REDUCING_SUGAR.format({"value": "%.1f" % g_per_100ml})


static func ferm_prediction_ethanol(percent: float) -> String:
	return FERM_PREDICTION_ETHANOL.format({"value": "%.1f" % percent})


static func ferm_prediction_acetic(percent: float) -> String:
	return FERM_PREDICTION_ACETIC.format({"value": "%.1f" % percent})


## HP1c: the stored statement of an off-gas ammonia prediction (%).
static func hp_prediction_ammonia(percent: float) -> String:
	return HP_PREDICTION_AMMONIA.format({"value": "%.1f" % percent})


## HP1f-1.2: the stored statement of a carbon monoxide prediction (%).
static func coal_prediction_monoxide(percent: float) -> String:
	return COAL_PREDICTION_MONOXIDE.format({"value": "%.3f" % percent})


## HP1f-2.2: the stored statements of a purity prediction (%).
static func air_prediction_oxygen(percent: float) -> String:
	return AIR_PREDICTION_OXYGEN.format({"value": "%.1f" % percent})


static func air_prediction_nitrogen(percent: float) -> String:
	return AIR_PREDICTION_NITROGEN.format({"value": "%.1f" % percent})


static func coke_prediction_hydrogen(percent: float) -> String:
	return COKE_PREDICTION_HYDROGEN.format({"value": "%.1f" % percent})


## HP1e-3: the stored statement of a nitric acid strength prediction (%).
static func nitric_prediction(percent: float) -> String:
	return NITRIC_PREDICTION.format({"value": "%.1f" % percent})


static func process_purpose(scale: String) -> String:
	return PROCESS_PURPOSE_PREFIX + scale + PROCESS_PURPOSE_SUFFIX


## Notes join generated lines with player or calculation lines; map each line.
static func display_lines(stored: Variant) -> String:
	var lines := str(stored).split("\n")
	for index in lines.size():
		lines[index] = display(lines[index])
	return "\n".join(lines)


## Catalog wording for a stored generated original; anything else unchanged.
static func display(stored: Variant) -> String:
	var text := str(stored)
	if EXACT.has(text):
		return str(TranslationServer.translate(EXACT[text]))
	if text == CHALLENGE_INSPECTION_METHOD:
		return _tr("saved_text.challenge.inspection_method").format({"client": order(CHALLENGE_CLIENT)})
	for entry: Array in AFFIXED:
		var prefix: String = entry[0]
		var suffix: String = entry[1]
		if text.length() <= prefix.length() + suffix.length() or not text.begins_with(prefix) or not text.ends_with(suffix):
			continue
		var inner := text.substr(prefix.length(), text.length() - prefix.length() - suffix.length())
		if entry[3]:
			if not inner.is_valid_int():
				continue
			return str(TranslationServer.translate(entry[2])) % int(inner)
		# The generated part of a process purpose is a scale code (LAB/PILOT/INDUSTRY).
		return str(TranslationServer.translate(entry[2])) % Conditions.scale_name(inner)
	for entry: Array in TEMPLATES:
		var shown: Variant = _fill(text, entry)
		if shown != null:
			return shown
	return text


## RT1b-3: a tool panel's and an experiment button's name by their keys.
static func panel_name(key: String) -> String:
	return _tr(WORK_PANELS.get(key, ""))


static func action_name(key: String) -> String:
	return _tr(WORK_ACTIONS.get(key, ""))


## A ledger description: economy originals, order titles, then display().
static func ledger(stored: Variant) -> String:
	var text := str(stored)
	if LEDGER_EXACT.has(text):
		return _tr(LEDGER_EXACT[text])
	# PH1d: 「great_work.<key>」 is the memo of a completed great work's reward.
	if text.begins_with("great_work."):
		return _tr("great_work.ledger.reward")
	var shown := order(text)
	return shown if shown != text else display(text)


## An order's client, title or request: generated originals in catalog wording;
## orders from data/economy/orders.toml are shown as written there.
static func order(stored: Variant) -> String:
	var text := str(stored)
	var client: Variant = _client(text)
	if client != null:
		return client
	for entry: Array in ORDER_TEMPLATES:
		var shown: Variant = _fill(text, entry)
		if shown != null:
			return shown
	return text


static func _tr(key: String) -> String:
	return str(TranslationServer.translate(key))


## Catalog wording for `text` if it has the shape of the template `entry`,
## else null. Placeholder values are taken from the stored text.
static func _fill(text: String, entry: Array) -> Variant:
	var template: String = entry[0]
	if not _patterns.has(template):
		_patterns[template] = _compile(template)
	var found: RegExMatch = (_patterns[template] as RegEx).search(text)
	if found == null:
		return null
	var values := {}
	var kinds: Dictionary = entry[2]
	for name: String in found.names:
		var value: Variant = _value(found.get_string(name), str(kinds.get(name, "")))
		if value == null:
			return null
		values[name] = value
	return _tr(entry[1]).format(values)


static func _compile(template: String) -> RegEx:
	var pattern := "^"
	var rest := template
	while true:
		var start := rest.find("{")
		var end := rest.find("}", start)
		if start < 0 or end < 0:
			break
		pattern += _escape(rest.substr(0, start)) + "(?<" + rest.substr(start + 1, end - start - 1) + ">.*?)"
		rest = rest.substr(end + 1)
	var regex := RegEx.new()
	regex.compile(pattern + _escape(rest) + "$")
	return regex


static func _escape(literal: String) -> String:
	var escaped := ""
	for character in literal:
		escaped += ("\\" + character) if "\\^$.|?*+()[]{}".contains(character) else character
	return escaped


static func _value(value: String, kind: String) -> Variant:
	match kind:
		"":
			return value
		"percent":
			return "%.1f" % (float(value) * 100.0) if value.is_valid_float() else null
		"number":
			if not value.is_valid_float():
				return null
			var number := float(value)
			if number == 0.0:
				return "0"
			var decimals := clampi(5 - int(floor(log(absf(number)) / log(10.0))), 0, 15)
			return Bar.grouped(String.num(number, decimals))
		"kilograms":
			# Stored "N kg" (whole kg) -> 「1,727 kg」.
			var amount := value.trim_suffix(" kg")
			return Bar.grouped(amount) + " kg" if amount != value and amount.is_valid_int() else null
		"integer":
			return value if value.is_valid_int() else null
		"specimen":
			var number := value.trim_prefix(WORK_SPECIMEN)
			return _tr("saved_text.research.specimen") % int(number) if value.begins_with(WORK_SPECIMEN) and number.is_valid_int() else null
		"work_panel":
			return panel_name(value) if WORK_PANELS.has(value) else null
		"work_action":
			return action_name(value) if WORK_ACTIONS.has(value) else null
		"atmosphere":
			# MET1c: 「空気中」「炭に埋めて」 of a crucible run.
			match value:
				"air": return _tr("metallurgy_panel.atmosphere.air")
				"charcoal": return _tr("metallurgy_panel.crucible.charcoal")
			return null
		"ventilation":
			# CER1c: 「蓋をして」「炉の空気の中で」 of a burn.
			match value:
				"covered": return _tr("ceramics_panel.lime.covered")
				"air": return _tr("ceramics_panel.lime.furnace_air")
			return null
		"shape":
			return _tr(CERAMICS_SHAPES[value]) if CERAMICS_SHAPES.has(value) else null
		"place":
			return _tr(CERAMICS_PLACES[value]) if CERAMICS_PLACES.has(value) else null
		"strength_mode":
			return _tr(CERAMICS_MODES[value]) if CERAMICS_MODES.has(value) else null
		"phosphorus_mode":
			return _tr(FERTILIZER_MODES[value]) if FERTILIZER_MODES.has(value) else null
		"soap_method":
			return _tr(SOAP_METHODS[value]) if SOAP_METHODS.has(value) else null
		"elec_source":
			return _tr(ELEC_SOURCES[value]) if ELEC_SOURCES.has(value) else null
		"organic_still":
			return _tr(ORGANIC_STILLS[value]) if ORGANIC_STILLS.has(value) else null
		"salt_anode":
			return _tr(SALT_ANODES[value]) if SALT_ANODES.has(value) else null
		"coal_gas":
			return _tr(COAL_GENERATORS[value]) if COAL_GENERATORS.has(value) else null
		"air_machine":
			return _tr(AIR_MACHINES[value]) if AIR_MACHINES.has(value) else null
		"air_columns":
			return _tr(AIR_COLUMNS[value]) if AIR_COLUMNS.has(value) else null
		"dye_fibre":
			return _tr(DYEING_FIBRES[value]) if DYEING_FIBRES.has(value) else null
		"dye_mordant":
			return _tr(DYEING_MORDANTS[value]) if DYEING_MORDANTS.has(value) else null
		"dye_stuff":
			return _tr(DYEING_STUFFS[value]) if DYEING_STUFFS.has(value) else null
		"ferm_saccharify_method":
			return _tr(FERM_SACCHARIFY_METHODS[value]) if FERM_SACCHARIFY_METHODS.has(value) else null
		"ferm_strain":
			return _tr(FERM_STRAINS[value]) if FERM_STRAINS.has(value) else null
		"dye_tests":
			var named: Array[String] = []
			for code in value.split(DYEING_TEST_SEPARATOR):
				if not DYEING_TESTS.has(code):
					return null
				named.append(_tr(DYEING_TESTS[code]))
			return DYEING_TEST_SEPARATOR.join(PackedStringArray(named))
		"whole_percent":
			# Stored "N%" -> 「97%」.
			var percent := value.trim_suffix("%")
			return percent + "%" if percent != value and percent.is_valid_int() else null
		"client":
			return _client(value)
		"result":
			return _tr(INSPECTION_RESULTS[value]) if INSPECTION_RESULTS.has(value) else null
		"finding":
			return _tr(QUALITY_FINDINGS[value]) if QUALITY_FINDINGS.has(value) else null
		"reasons":
			if value.is_empty():
				return ""
			var shown: Array[String] = []
			for reason in value.split(INSPECTION_REASON_SEPARATOR):
				if reason == INSPECTION_REASON_MASS:
					shown.append(_tr("saved_text.challenge.reason_mass"))
					continue
				var purity: Variant = _fill(reason, [INSPECTION_REASON_PURITY, "saved_text.challenge.reason_purity", {}])
				if purity == null:
					return null
				shown.append(purity)
			return _tr("saved_text.challenge.inspection_reasons").format({"reasons": _tr("saved_text.challenge.reason_separator").join(shown)})
	return null


## A client in catalog wording (「{都市名}の…組合」), or null.
static func _client(text: String) -> Variant:
	if ORDER_CLIENTS.has(text):
		return _tr(ORDER_CLIENTS[text]).format({"city": _tr(REGION_CITY_KEYS[1])})
	if LATER_CLIENTS.has(text):
		return _tr(LATER_CLIENTS[text])
	return _regional_client(text)


## A W3 city client in catalog wording, or null.
static func _regional_client(text: String) -> Variant:
	for entry: Array in REGIONAL_ORDER_CLIENTS:
		var template: String = entry[0]
		if not _patterns.has(template):
			_patterns[template] = _compile(template)
		var found: RegExMatch = (_patterns[template] as RegEx).search(text)
		if found == null:
			continue
		var number := found.get_string("region")
		if not number.is_valid_int() or not REGION_CITY_KEYS.has(int(number)):
			return null
		return _tr(entry[1]).format({"city": _tr(REGION_CITY_KEYS[int(number)])})
	return null
