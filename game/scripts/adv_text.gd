extends RefCounted
## ADV1S: the words of the field-j benches (docs/design/adv1-advanced-materials.md
## 「分野 j の画面の文言」): stock and product names, looks, events, stop
## reasons and readings, from the keys the native side returns. Used by the
## bench tabs (adv_bench_view.gd) and the research notebook.

## The benches' stocks by container ID.
const STOCKS := {
	"la-water": "elec_panel.name.water",
	"la-oil-of-vitriol": "elec_panel.copper.name.acid",
	"la-lead-sheet": "adv_panel.look.grey_lead_sheet",
	"la-litharge": "metallurgy_panel.name.llitharge",
	"lc-water": "elec_panel.name.water",
	"lc-sal-ammoniac": "adv_panel.name.sal_ammoniac",
	"lc-zinc-chloride": "adv_panel.name.zinc_chloride",
	"lc-zinc": "elec_panel.name.zinc_plate",
	"lc-ore": "planet.resource.manganese_ore",
	"lc-ore-ferruginous": "adv_panel.name.ferruginous_ore",
	"lc-carbon": "works.elec.anode.carbon",
	"ni-ore": "planet.resource.nickel_ore",
	"ni-iron-ore": "works.lead.flux.iron_ore",
	"ni-limestone": "location_study.material_name.limestone",
	"ni-silica": "elec_panel.copper.name.sand",
	"ni-charcoal": "metallurgy_panel.name.charcoal",
	"ni-acid": "location_study.material_name.sulfuric_acid",
	"ni-soda": "works.item.caustic_liquor",
	"ni-potash": "adv_panel.name.potash_liquor",
	"ni-iron-powder": "elec_panel.copper.name.iron_powder",
	"ni-hydroxide": "adv_panel.name.nickel_hydroxide",
	"ni-graphite": "adv_panel.name.graphite_powder",
	"ni-flake": "adv_panel.name.nickel_flake",
	"ph-water": "elec_panel.name.water",
	"ph-salt": "salt_panel.name.brine",
	"ph-copperas": "dyeing_panel.name.green_vitriol",
	"ph-thiosulfate": "adv_panel.name.thiosulfate",
	"ph-ammonia": "fertilizer_panel.name.ammonia_liquor",
	"ph-lye": "works.item.caustic_liquor",
	"ph-formaldehyde": "works.item.formalin",
	"ph-sugar": "adv_panel.name.invert_sugar",
	"ph-nitric-acid": "works.item.nitric_acid",
	"ph-silver": "elec_panel.copper.word.silver",
	"ph-iron": "elec_panel.copper.name.iron_pieces",
	"dp-bittern": "adv_panel.name.bittern",
	"dp-chlorine": "elec_panel.copper.word.chlorine",
	"dp-potash": "adv_panel.name.potassium_carbonate",
	"dp-oxalate": "adv_panel.name.potassium_oxalate",
	"dp-gelatin": "adv_panel.name.gelatin",
	"cx-plate": "adv_panel.name.copper_plate",
	"cx-vitriol": "adv_panel.name.vitriol_liquor",
	"cx-rochelle": "adv_panel.name.rochelle_liquor",
	"cx-lye": "works.item.caustic_liquor",
	"cx-sugar": "adv_panel.name.invert_sugar",
	"cx-sulfuric": "adv_panel.name.dilute_sulfuric",
	"cx-hydrochloric": "adv_panel.name.hydrochloric",
	"cx-ammonia": "fertilizer_panel.name.ammonia_liquor",
	"cx-water": "elec_panel.name.water",
	"si-quartz": "adv_panel.name.quartz",
	"si-sand": "elec_panel.copper.name.sand",
	"si-coke": "metallurgy_panel.name.coke",
	"si-charcoal": "metallurgy_panel.name.charcoal",
	"si-lye": "works.item.caustic_liquor",
	"si-hydrogen-chloride": "RUST_REGIONAL_MATERIAL_HYDROGEN_CHLORIDE",
	"si-chlorine": "elec_panel.copper.word.chlorine",
	# FERM3S.
	"pv-hide": "adv_panel.name.pv_hide",
	"pv-bone": "adv_panel.name.pv_bone",
	"pv-lime": "adv_panel.name.pv_lime",
	"pv-acid": "adv_panel.name.pv_acid",
	"pv-phosphoric": "adv_panel.name.pv_phosphoric",
	"pv-water": "adv_panel.name.pv_water",
	"pv-tuber": "adv_panel.name.pv_tuber",
	"pv-root": "adv_panel.name.pv_root",
	"pv-meat": "adv_panel.name.pv_meat",
	"pv-common-salt": "adv_panel.name.pv_common_salt",
	"pv-pure-salt": "adv_panel.name.pv_pure_salt",
	"pv-vinegar": "adv_panel.name.pv_vinegar",
}
## Ledger materials with a name of their own (made, brought in or mixed).
const MATERIALS := {
	"material.accumulator_acid": "adv_panel.name.battery_acid",
	"material.manganese_ore": "planet.resource.manganese_ore",
	"material.nickel_sulfide_ore": "planet.resource.nickel_ore",
}
## What the eye sees of a lot, by the look keys of every bench.
const LOOKS := {
	# lead-acid
	"GreyLeadSheet": "adv_panel.look.grey_lead_sheet",
	"YellowPowder": "adv_panel.look.yellow_powder",
	"PalePastedPlate": "adv_panel.look.pale_pasted_plate",
	"GreyPlate": "adv_panel.look.grey_plate",
	"DarkBrownPlate": "adv_panel.look.dark_brown_plate",
	"WhiteCoatedPlate": "adv_panel.look.white_coated_plate",
	"ColorlessLiquid": "adv_panel.look.colorless_liquid",
	"OilyColorlessLiquid": "adv_panel.look.oily_liquid",
	# dry cell
	"WhiteCrystals": "adv_panel.look.white_crystals",
	"BlackOre": "adv_panel.look.black_ore",
	"BlackPowder": "adv_panel.look.black_powder",
	"BlackMix": "adv_panel.look.black_mix",
	"CrystallinePaste": "adv_panel.look.crystalline_paste",
	"ClearPaste": "adv_panel.look.clear_paste",
	# nickel
	"SulfideOre": "adv_panel.look.sulfide_ore",
	"Calcine": "adv_panel.look.calcine",
	"Matte": "adv_panel.look.matte",
	"Slag": "adv_panel.look.slag",
	"GreenOxide": "adv_panel.look.green_oxide",
	"GreyMetal": "adv_panel.look.grey_metal",
	"ClearLiquid": "adv_panel.look.clear_liquid",
	"GreenLiquid": "adv_panel.look.green_liquid",
	"DarkResidue": "adv_panel.look.dark_residue",
	"GreenCake": "adv_panel.look.green_cake",
	"BlackCake": "adv_panel.look.black_cake",
	"DarkPowder": "adv_panel.look.dark_powder",
	# dry plate (colourless liquid and white crystals as above)
	"SpentLiquor": "adv_panel.look.spent_liquor",
	"OrangeLiquor": "adv_panel.look.orange_liquor",
	"PaleGreenLiquor": "adv_panel.look.pale_green_liquor",
	"GreyResidue": "adv_panel.look.grey_residue",
	"YellowGreenGas": "adv_panel.look.yellow_green_gas",
	"GelatinSheets": "adv_panel.look.gelatin_sheets",
	"RedLiquid": "adv_panel.look.red_liquid",
	"GreenishLiquid": "adv_panel.look.greenish_liquid",
	"YellowPrecipitate": "adv_panel.look.yellow_precipitate",
	"PaleYellowPrecipitate": "adv_panel.look.pale_yellow_precipitate",
	# silicon
	"SiliconMetal": "adv_panel.look.silicon_metal",
	"CarbideLump": "adv_panel.look.carbide_lump",
	"FurnaceResidue": "adv_panel.look.furnace_residue",
	"Fume": "adv_panel.look.fume",
	"AssaySlurry": "adv_panel.look.assay_slurry",
	"FumingLiquid": "adv_panel.look.fuming_liquid",
	"SaltResidue": "adv_panel.look.salt_residue",
	# FERM3S: glue, starch and preserving (the core's own codes).
	"salted_hide": "adv_panel.look.pv_salted_hide",
	"plump_hide": "adv_panel.look.pv_plump_hide",
	"washed_hide": "adv_panel.look.pv_washed_hide",
	"crushed_bone": "adv_panel.look.pv_crushed_bone",
	"soft_ossein": "adv_panel.look.pv_soft_ossein",
	"clear_liquid": "adv_panel.look.pv_clear_liquid",
	"cloudy_liquor": "adv_panel.look.pv_cloudy_liquor",
	"dark_liquor": "adv_panel.look.pv_dark_liquor",
	"pale_liquor": "adv_panel.look.pv_pale_liquor",
	"firm_jelly": "adv_panel.look.pv_firm_jelly",
	"soft_jelly": "adv_panel.look.pv_soft_jelly",
	"cloudy_sheets": "adv_panel.look.pv_cloudy_sheets",
	"pale_sheets": "adv_panel.look.pv_pale_sheets",
	"amber_sheets": "adv_panel.look.pv_amber_sheets",
	"brown_sheets": "adv_panel.look.pv_brown_sheets",
	"white_precipitate": "adv_panel.look.pv_white_precipitate",
	"starch_milk": "adv_panel.look.pv_starch_milk",
	"wet_starch": "adv_panel.look.pv_wet_starch",
	"fibrous_pulp": "adv_panel.look.pv_fibrous_pulp",
	"grey_starch": "adv_panel.look.pv_grey_starch",
	"white_starch": "adv_panel.look.pv_white_starch",
	"tubers": "adv_panel.look.pv_tubers",
	"roots": "adv_panel.look.pv_roots",
	"fresh_meat": "adv_panel.look.pv_fresh_meat",
	"salted_meat": "adv_panel.look.pv_salted_meat",
	"pickled_roots": "adv_panel.look.pv_pickled_roots",
	"spoiled_food": "adv_panel.look.pv_spoiled_food",
	"white_salt": "adv_panel.look.pv_white_salt",
	"white_powder": "adv_panel.look.pv_white_powder",
	"fuming_liquid": "adv_panel.look.pv_fuming_liquid",
	"sharp_liquid": "adv_panel.look.pv_sharp_liquid",
	"curing_liquor": "adv_panel.look.pv_curing_liquor",
	"vapour": "adv_panel.look.pv_vapour",
	"waste": "adv_panel.look.pv_waste",
	"photographic_gelatin": "adv_panel.name.gelatin",
}
const TONES := {"Blank": "adv_panel.tone.blank", "Faint": "adv_panel.tone.faint", "Light": "adv_panel.tone.light",
	"Medium": "adv_panel.tone.medium", "Dark": "adv_panel.tone.dark", "Black": "adv_panel.tone.black"}
const CLOUDS := {"Clear": "adv_panel.cloud.clear", "Brown": "adv_panel.cloud.brown", "White": "adv_panel.cloud.white",
	"Dark": "adv_panel.cloud.dark"}
## The colour of an emulsion held against the light.
const TINTS := {"Orange": "adv_panel.tint.orange", "Violet": "adv_panel.tint.violet", "Green": "adv_panel.tint.green"}
## ADV1f-4: the cuprous oxide bench's form, colours, test signs and reagents.
const CUPROUS_FORMS := {"Plate": "adv_panel.cuprous.form.plate", "Powder": "adv_panel.cuprous.form.powder",
	"Slurry": "adv_panel.cuprous.form.slurry", "Liquid": "adv_panel.cuprous.form.liquid"}
const CUPROUS_SOLIDS := {"Copper": "adv_panel.cuprous.solid.copper", "Black": "adv_panel.cuprous.solid.black",
	"DarkRed": "adv_panel.cuprous.solid.dark_red", "Red": "adv_panel.cuprous.solid.red", "Brown": "adv_panel.cuprous.solid.brown",
	"YellowRed": "adv_panel.cuprous.solid.yellow_red", "PaleBlue": "adv_panel.cuprous.solid.pale_blue"}
const CUPROUS_LIQUIDS := {"Colourless": "adv_panel.cuprous.liquid.colourless", "Blue": "adv_panel.cuprous.liquid.blue",
	"DeepBlue": "adv_panel.cuprous.liquid.deep_blue"}
const TEST_SIGNS := {"NothingDissolves": "adv_panel.cuprous.sign.nothing_dissolves", "ColourlessSolution": "adv_panel.cuprous.sign.colourless",
	"BlueSolution": "adv_panel.cuprous.sign.blue", "GreenSolution": "adv_panel.cuprous.sign.green", "BlueInAir": "adv_panel.cuprous.sign.blue_in_air",
	"WhiteOnDilution": "adv_panel.cuprous.sign.white_on_dilution", "RedMetalLeft": "adv_panel.cuprous.sign.red_metal",
	"SolidLeft": "adv_panel.cuprous.sign.solid_left"}
const TEST_REAGENTS := {"SulfuricAcid": "adv_panel.name.dilute_sulfuric", "HydrochloricAcid": "adv_panel.name.hydrochloric",
	"Ammonia": "fertilizer_panel.name.ammonia_liquor"}
## Why a run or furnace ended: [event kind, key] -> sentence.
const STOPS := {
	"AccumulatorEvent": {"Exhausted": "adv_panel.stop.plates", "VoltageLimit": "adv_panel.stop.voltage",
		"ElectrolyteRange": "adv_panel.stop.acid_range", "AcidRange": "adv_panel.stop.acid_range"},
	"DryCellEvent": {"Exhausted": "adv_panel.stop.manganese", "ElectrolyteSpent": "adv_panel.stop.liquid_spent",
		"ZincConsumed": "adv_panel.stop.zinc", "VoltageLimit": "adv_panel.stop.voltage"},
	"NickelEvent": {"Exhausted": "adv_panel.stop.plates", "VoltageLimit": "adv_panel.stop.voltage",
		"ElectrolyteRange": "adv_panel.stop.liquid_range"},
}
## The silicon furnace's and column's endings (the session's keys).
const ENDINGS := {
	"furnace_not_hot": "adv_panel.ending.not_hot", "furnace_carbon": "adv_panel.ending.carbon",
	"furnace_quartz": "adv_panel.ending.quartz", "furnace_energy": "adv_panel.ending.energy",
	"rectify_last_cut": "adv_panel.ending.last_cut", "rectify_pot_low": "adv_panel.event.pot_low",
	"rectify_time": "adv_panel.ending.time", "rectify_column_dry": "adv_panel.event.column_dry",
}
const SILICON_EVENTS := {"FurnaceMouthFlame": "adv_panel.event.furnace_flame", "GasFromFlask": "adv_panel.event.flask_gas",
	"AcidGasToHood": "adv_panel.event.acid_gas", "FumingLiquid": "adv_panel.event.fuming",
	"PotRanLow": "adv_panel.event.pot_low", "ColumnRanDry": "adv_panel.event.column_dry"}
## The elements and compounds an analysis reads, by instrument.
const ASSAYS := {
	"la-acid-titration": "location_study.material_name.sulfuric_acid",
	"lc-manganese-assay": "adv_panel.word.manganese_dioxide",
	"lc-iron-assay": "elec_panel.copper.word.iron",
	"ni-nickel-assay": "elec_panel.copper.word.nickel",
	"ni-iron-assay": "elec_panel.copper.word.iron",
	"ni-sulfur-assay": "adv_panel.word.sulfur",
}
## The instruments' names in the notebook.
const INSTRUMENTS := {
	"la-hydrometer": "saved_text.adv.accumulator_hydrometer",
	"la-acid-titration": "saved_text.adv.accumulator_acid_assay",
	"lc-manganese-assay": "adv_panel.word.manganese_dioxide",
	"lc-iron-assay": "elec_panel.copper.word.iron",
	"ni-nickel-assay": "elec_panel.copper.word.nickel",
	"ni-iron-assay": "elec_panel.copper.word.iron",
	"ni-sulfur-assay": "adv_panel.word.sulfur",
	"ph-densitometer": "adv_panel.instrument.densitometer",
	"ph-reflectometer": "adv_panel.instrument.reflectometer",
	"dp-bromine-assay": "adv_panel.instrument.bromine",
	"dp-chlorine-assay": "adv_panel.instrument.chlorine",
	"si-energy-meter": "adv_panel.instrument.energy",
	"si-gas-burette": "adv_panel.instrument.hydrogen",
	"si-chloride-titrator": "adv_panel.instrument.chloride",
	"si-head-thermometer": "adv_panel.instrument.head",
	"pv-jelly-tester": "adv_panel.instrument.pv_jelly",
	"pv-ash": "adv_panel.instrument.pv_ash",
	"pv-moisture": "adv_panel.instrument.pv_moisture",
	"pv-salt-assay": "adv_panel.instrument.pv_salt",
	"pv-acid-assay": "adv_panel.instrument.pv_acid",
	"pv-hygrometer": "adv_panel.instrument.pv_hygrometer",
}
## FERM3S: the glue and preserving bench's test signs, grades and keeping.
const VERDICTS := {
	"sets": "adv_panel.verdict.pv_sets",
	"does_not_set": "adv_panel.verdict.pv_does_not_set",
	"iodine_blue": "adv_panel.verdict.pv_iodine_blue",
	"iodine_no_colour": "adv_panel.verdict.pv_iodine_no_colour",
	"photographic": "adv_panel.verdict.pv_photographic",
	"edible": "adv_panel.verdict.pv_edible",
	"glue": "adv_panel.verdict.pv_glue",
	"unsaleable": "adv_panel.verdict.pv_unsaleable",
	"keeps_long": "adv_panel.verdict.pv_keeps_long",
	"keeps_short": "adv_panel.verdict.pv_keeps_short",
	"not_cured": "adv_panel.verdict.pv_not_cured",
	"spoiled": "adv_panel.verdict.pv_spoiled",
}
## The stock jars that are themselves the charge, and how they look untouched.
const CHARGES := {"pv-hide": "salted_hide", "pv-bone": "crushed_bone"}
## The recorded steps' names.
const PROVISION_STEPS := {"Wash": "wash", "Lime": "lime", "Delime": "delime", "Demineralise": "demineralise", "PrecipitatePhosphate": "phosphate", "Boil": "boil", "Blend": "blend", "Clarify": "clarify", "Evaporate": "evaporate", "DryGelatin": "dry_gelatin", "PackPhotographic": "pack", "Rasp": "rasp", "Settle": "settle", "DryStarch": "dry_starch", "Cure": "cure", "Examine": "examine"}
## What made a container of the glue and preserving bench, by its tag.
const PROVISION_TAGS := {"washings": "pv_wash", "limeliquor": "pv_lime", "delimed": "pv_delime", "leach": "pv_demineralise",
	"phosphate": "pv_phosphate", "liquor": "pv_boil", "cake": "pv_clarify", "gelatin": "pv_pack", "rasp-milk": "pv_rasp",
	"rasp-pulp": "pv_rasp", "settled": "pv_settle", "cured": "pv_cure", "cured-liquor": "pv_cure"}


static func _t(key: String) -> String:
	return str(TranslationServer.translate(key))


## The tag of a container ID the bench made (`ni-m-matte-3` -> "matte",
## `si-m-furnace-5-metal` -> "furnace-metal"), or "".
static func tag_of(id: String) -> String:
	var parts := id.split("-")
	if parts.size() < 4 or parts[1] != "m": return ""
	var words: Array[String] = [parts[2]]
	for index in range(4, parts.size()):
		words.append(parts[index].rstrip("0123456789"))
	return "-".join(PackedStringArray(words))


## The names of the made containers that the notebook can tell from the ID
## alone (a bench lot also has its material and look).
static func made_name(prefix: String, tag: String) -> String:
	if prefix == "pv":
		return _t("adv_panel.op." + str(PROVISION_TAGS[tag])) if PROVISION_TAGS.has(tag) else ""
	match [prefix, tag]:
		["la", "acid"]: return _t("adv_panel.name.battery_acid")
		["la", "plate"]: return _t("adv_panel.look.pale_pasted_plate")
		["la", "cell"]: return _t("adv_panel.tab.lead_acid")
		["la", "positive"]: return _t("elec_panel.obs.anode")
		["la", "negative"]: return _t("elec_panel.obs.cathode")
		["lc", "cell"]: return _t("adv_panel.tab.dry_cell")
		["lc", "liquid"]: return _t("regional_inventory.phase.aqueous")
		["lc", "can"]: return _t("elec_panel.name.zinc_plate")
		["lc", "usedmix"]: return _t("adv_panel.look.black_mix")
		["lc", "paste"]: return _t("elec_panel.name.used_liquid")
		["ni", "cell"]: return _t("adv_panel.tab.nickel_iron")
		["ni", "calcine"]: return _t("adv_panel.look.calcine")
		["ni", "matte"], ["ni", "refined"]: return _t("metallurgy_panel.cu.name.matte")
		["ni", "slag"], ["ni", "rslag"]: return _t("metallurgy_panel.cu.name.mslag")
		["ni", "oxide"]: return _t("adv_panel.look.green_oxide")
		["ni", "metal"]: return _t("adv_panel.look.grey_metal")
		["ni", "liquor"]: return _t("adv_panel.look.green_liquid")
		["ni", "residue"]: return _t("adv_panel.look.dark_residue")
		["ni", "cake"]: return _t("adv_panel.look.green_cake")
		["ni", "filtrate"]: return _t("elec_panel.name.used_liquid")
		["ni", "positive"]: return _t("elec_panel.obs.anode")
		["ni", "negative"]: return _t("elec_panel.obs.cathode")
		["ni", "potash"]: return _t("adv_panel.name.potash_liquor")
		["ni", "received"], ["ni", "field"]: return _t("planet.resource.nickel_ore")
		["lc", "received"], ["lc", "field"]: return _t("planet.resource.manganese_ore")
		["ph", "mix"]: return _t("regional_inventory.phase.aqueous")
		["ph", "fix"]: return _t("adv_panel.name.thiosulfate")
		["ph", "nitrate"]: return _t("adv_panel.name.silver_nitrate")
		["ph", "sheet"]: return _t("adv_panel.name.paper")
		["ph", "plate"]: return _t("adv_panel.name.glass_plate")
		["ph", "strip-spent"]: return _t("adv_panel.look.spent_liquor")
		["ph", "strip-liquor"]: return _t("adv_panel.look.pale_green_liquor")
		["ph", "kbr-salt"]: return _t("adv_panel.look.white_crystals")
		["ph", "kbr-residue"]: return _t("adv_panel.look.grey_residue")
		["ph", "emulsion"]: return _t("adv_panel.name.emulsion")
		["ph", "washings"]: return _t("elec_panel.name.used_liquid")
		["ph", "dryplate"]: return _t("adv_panel.name.dry_plate")
		["cx", "skin"], ["cx", "red"], ["cx", "filter-solid"]: return _t("adv_panel.name.cuprous_lot")
		["cx", "filter-filtrate"]: return _t("adv_panel.cuprous.form.liquid")
		["cx", "tube"]: return _t("adv_panel.name.copper_test")
		["cx", "boat"]: return _t("adv_panel.cuprous.form.powder")
		["si", "furnace"]: return _t("adv_panel.tab.silicon")
		["si", "furnace-metal"]: return _t("adv_panel.look.silicon_metal")
		["si", "furnace-carbide"]: return _t("adv_panel.look.carbide_lump")
		["si", "furnace-residue"]: return _t("adv_panel.look.furnace_residue")
		["si", "furnace-fume"]: return _t("adv_panel.look.fume")
		["si", "assay"]: return _t("adv_panel.look.assay_slurry")
		["si", "chloride"], ["si", "column-cut"], ["si", "column"]: return _t("adv_panel.look.fuming_liquid")
		["si", "chloride-residue"], ["si", "column-pot"]: return _t("adv_panel.look.salt_residue")
	return ""


## A container ID's name for the notebook, or "".
static func vessel_name(id: String) -> String:
	if STOCKS.has(id): return _t(STOCKS[id])
	var tag := tag_of(id)
	if tag.is_empty(): return ""
	return made_name(id.split("-")[0], tag)


## A bench lot's name: a stock's own, a material's, the stocks it was mixed
## from, its look, else what its ID says. Never from what it has come to hold:
## that waits for an analysis.
static func lot_name(lot: Dictionary) -> String:
	var id := str(lot.get("id", ""))
	if id.begins_with("pv-"): return _provision_name(lot)
	if STOCKS.has(id): return _t(STOCKS[id])
	var material := str(lot.get("material", ""))
	if MATERIALS.has(material): return _t(MATERIALS[material])
	var parts: Array = lot.get("parts", [])
	if not parts.is_empty():
		# Green vitriol in potassium oxalate (with water, and bromide to hold the fog back).
		if "ph-copperas" in parts and "dp-oxalate" in parts and parts.all(func(p: Variant): return str(p) in ["ph-copperas", "dp-oxalate", "ph-water"]):
			return _t("adv_panel.name.oxalate_developer")
		# The dissolved silver, diluted or made ammoniacal, keeps its own name.
		if "silver-nitrate" in parts and parts.all(func(p: Variant): return str(p) in ["silver-nitrate", "ph-water", "ph-ammonia"]):
			return _t("adv_panel.name.ammoniacal_silver" if "ph-ammonia" in parts else "adv_panel.name.silver_nitrate")
		var names: Array[String] = []
		for part: Variant in parts:
			if str(part) == "silver-nitrate": names.append(_t("adv_panel.name.silver_nitrate"))
			if STOCKS.has(str(part)): names.append(_t(STOCKS[str(part)]))
		if not names.is_empty(): return " + ".join(PackedStringArray(names))
	var look: Variant = lot.get("look")
	if look is Dictionary and look.has("form"): return cuprous_look(look)
	if look != null and LOOKS.has(str(look)): return _t(LOOKS[str(look)])
	var named := vessel_name(id)
	return named if not named.is_empty() else id


## FERM3S: a stock jar by its name (a worked charge also by how it looks), a
## made lot by its look and number.
static func _provision_name(lot: Dictionary) -> String:
	var id := str(lot.get("id", ""))
	var look := str(lot.get("look", ""))
	var seen := _t(LOOKS[look]) if LOOKS.has(look) else ""
	if STOCKS.has(id):
		if CHARGES.has(id) and CHARGES[id] != look and not seen.is_empty():
			return "%s（%s）" % [_t(STOCKS[id]), seen]
		return _t(STOCKS[id])
	if seen.is_empty(): return vessel_name(id)
	return "%s %d" % [seen, int(lot.get("number", 0))]


## 「板（黒）」, or with a liquid 「泥（固体の色 赤、液の色 無色）」.
static func cuprous_look(look: Dictionary) -> String:
	var form := str(look.get("form", ""))
	if not CUPROUS_FORMS.has(form): return ""
	var solid := str(look.get("solid", ""))
	var liquid := str(look.get("liquid", ""))
	var colours: Array[String] = []
	if CUPROUS_SOLIDS.has(solid) and CUPROUS_LIQUIDS.has(liquid):
		colours.append(_t("adv_panel.cuprous.look.solid") % _t(CUPROUS_SOLIDS[solid]))
		colours.append(_t("adv_panel.cuprous.look.liquid") % _t(CUPROUS_LIQUIDS[liquid]))
	elif CUPROUS_SOLIDS.has(solid):
		colours.append(_t(CUPROUS_SOLIDS[solid]))
	elif CUPROUS_LIQUIDS.has(liquid):
		colours.append(_t(CUPROUS_LIQUIDS[liquid]))
	if colours.is_empty(): return _t(CUPROUS_FORMS[form])
	return "%s（%s）" % [_t(CUPROUS_FORMS[form]), "、".join(PackedStringArray(colours))]


static func _look_line(name: String, key: Variant) -> String:
	if not LOOKS.has(str(key)): return ""
	return _t("fertilizer_panel.observation.line") % [name, _t(LOOKS[str(key)])]


## Whether an observation payload belongs to the field-j benches.
static func owns(seen: Dictionary) -> bool:
	for key: String in ["AccumulatorCell", "AccumulatorLot", "AccumulatorEvent", "PhotoSheet", "PhotoLot", "PhotoEvent",
			"Emulsion", "DryPlateLot", "CuprousLot", "CopperTest", "SiliconLot", "SiliconEvent", "ProvisionLot", "ProvisionSign", "DryCell", "DryCellLot", "DryCellEvent", "NickelIron", "NickelLot", "NickelEvent"]:
		if seen.has(key): return true
	return false


## The lines of one observation (a look, a cell's view or an event).
static func observation_lines(name: String, seen: Dictionary) -> Array[String]:
	var lines: Array[String] = []
	for key: String in ["AccumulatorLot", "DryCellLot", "NickelLot"]:
		if seen.has(key): lines.append(_look_line(name, seen[key].get("look")))
	if seen.has("SiliconLot"):
		var line := _look_line(name, seen.SiliconLot.get("kind"))
		if bool(seen.SiliconLot.get("cloudy", false)): line += _t("adv_panel.look.cloudy")
		lines.append(line)
	if seen.has("AccumulatorCell"):
		var cell: Dictionary = seen.AccumulatorCell
		lines.append(_look_line(_t("elec_panel.obs.anode"), cell.get("positive")))
		lines.append(_look_line(_t("elec_panel.obs.cathode"), cell.get("negative")))
		if bool(cell.get("bubbling", false)): lines.append(_t("adv_panel.event.bubbles"))
		lines.append(_temperature_line(cell))
	if seen.has("NickelIron"):
		var cell: Dictionary = seen.NickelIron
		lines.append(_look_line(_t("elec_panel.obs.anode"), cell.get("positive")))
		if bool(cell.get("gassing", false)): lines.append(_t("adv_panel.event.bubbles"))
		lines.append(_temperature_line(cell))
	if seen.has("DryCell"):
		var cell: Dictionary = seen.DryCell
		lines.append(_look_line(_t("adv_panel.tab.dry_cell"), cell.get("paste")))
		if bool(cell.get("zinc_eaten", false)): lines.append(_t("adv_panel.event.zinc_eaten"))
		if bool(cell.get("gassing", false)): lines.append(_t("adv_panel.event.dry_cell_gas"))
		lines.append(_temperature_line(cell))
	if seen.has("ProvisionLot"):
		lines.append(_look_line(name, seen.ProvisionLot.get("look")))
	if seen.has("ProvisionSign"):
		lines.append(verdict_line(name, seen.ProvisionSign.get("verdict")))
	if seen.has("DryPlateLot"):
		lines.append(_look_line(name, seen.DryPlateLot))
	if seen.has("CuprousLot"):
		lines.append(_t("fertilizer_panel.observation.line") % [name, cuprous_look(seen.CuprousLot)])
	if seen.has("CopperTest"):
		var test: Dictionary = seen.CopperTest
		var reagent := str(test.get("reagent", ""))
		if TEST_REAGENTS.has(reagent):
			lines.append(_t("research_work.job.panel_name") % [_t("adv_panel.name.copper_test"), _t(TEST_REAGENTS[reagent])])
		for sign: Variant in test.get("signs", []):
			if TEST_SIGNS.has(str(sign)): lines.append(_t(TEST_SIGNS[str(sign)]))
	if seen.has("Emulsion") and TINTS.has(str(seen.Emulsion.get("tint", ""))):
		lines.append(_t("fertilizer_panel.observation.line") % [name, _t(TINTS[str(seen.Emulsion.tint)])])
	if seen.has("PhotoSheet"):
		lines.append_array(_sheet_lines(name, seen.PhotoSheet))
	if seen.has("PhotoLot"):
		var liquid: Dictionary = seen.PhotoLot
		if CLOUDS.has(str(liquid.get("cloud", ""))):
			lines.append(_t("fertilizer_panel.observation.line") % [name, _t(CLOUDS[str(liquid.cloud)])])
		if bool(liquid.get("ammonia_smell", false)): lines.append(_t("adv_panel.event.ammonia_smell"))
	if seen.has("PhotoEvent"):
		match str(seen.PhotoEvent):
			"AmmoniacalSilverStoodLong": lines.append(_t("adv_panel.warning.ammoniacal_silver"))
			"SludgeInLiquid": lines.append(_t("adv_panel.event.sludge"))
			"CrystalsOnPlate": lines.append(_t("adv_panel.event.crystals_on_plate"))
	if seen.has("SiliconEvent") and SILICON_EVENTS.has(str(seen.SiliconEvent)):
		lines.append(_t(SILICON_EVENTS[str(seen.SiliconEvent)]))
	for kind: String in STOPS:
		if seen.get(kind) is Dictionary:
			var stop := str(seen[kind].get("RunStopped", ""))
			if STOPS[kind].has(stop): lines.append(_t(STOPS[kind][stop]))
	return lines.filter(func(line: String): return not line.is_empty())


static func verdict_line(name: String, code: Variant) -> String:
	if not VERDICTS.has(str(code)): return ""
	return _t("fertilizer_panel.observation.line") % [name, _t(VERDICTS[str(code)])]


static func _temperature_line(cell: Dictionary) -> String:
	if cell.get("temperature_k") == null: return ""
	return _t("elec_panel.reading.temperature") % ("%.1f" % (float(cell.temperature_k) - 273.15))


static func _sheet_lines(name: String, sheet: Dictionary) -> Array[String]:
	var lines: Array[String] = []
	var zones: Array = sheet.get("zones", [])
	if zones.size() == 1:
		if TONES.has(str(zones[0])): lines.append(_t("fertilizer_panel.observation.line") % [name, _t(TONES[str(zones[0])])])
	else:
		var steps: Array[String] = []
		for index in zones.size():
			if TONES.has(str(zones[index])): steps.append(_t("adv_panel.input.step") % (index + 1) + " " + _t(TONES[str(zones[index])]))
		lines.append(_t("fertilizer_panel.observation.line") % [name, " / ".join(PackedStringArray(steps))])
	if bool(sheet.get("wet", false)): lines.append(_t("adv_panel.sheet.wet"))
	if bool(sheet.get("has_pale_salt", false)): lines.append(_t("adv_panel.sheet.pale_salt"))
	if bool(sheet.get("mirror_like", false)): lines.append(_t("adv_panel.sheet.mirror"))
	return lines


static func _number(value: float, decimals: int) -> String:
	return "%.*f" % [decimals, value]


## 「%s ± %s」 of a reading scaled for the unit shown.
static func _measured(reading: Dictionary, scale: float, decimals: int) -> String:
	var value := float(reading.get("value", 0.0)) * scale
	var uncertainty := float(reading.get("standard_uncertainty", 0.0)) * scale
	return "%s ± %s" % [_number(value, decimals), _number(uncertainty, decimals + 1)]


## One reading of a field-j bench in the panel's words.
static func reading_line(reading: Dictionary) -> String:
	var instrument := str(reading.get("instrument", ""))
	if ASSAYS.has(instrument):
		return _t(ASSAYS[instrument]) + " " + _measured(reading, 100.0, 1) + " %"
	match instrument:
		"dp-bromine-assay": return _t("adv_panel.reading.bromine") % _measured(reading, 100.0, 1)
		"dp-chlorine-assay": return _t("adv_panel.reading.chlorine") % _measured(reading, 100.0, 1)
		"ph-densitometer": return _t("adv_panel.reading.density") % _measured(reading, 1.0, 2)
		"ph-reflectometer": return _t("adv_panel.reading.reflectometer") % _measured(reading, 100.0, 1)
		"si-energy-meter": return _t("adv_panel.reading.energy") % _measured(reading, 1.0 / 3.6e6, 1)
		"si-gas-burette": return _t("adv_panel.reading.hydrogen") % _measured(reading, 1000.0, 2)
		"si-chloride-titrator": return _t("adv_panel.reading.chloride") % _measured(reading, 100.0, 1)
		"si-head-thermometer": return _t("adv_panel.reading.head") % _measured(reading, 1.0, 1) if str(reading.get("unit", "")) != "Kelvin" else _t("adv_panel.reading.head") % _celsius(reading)
		"la-hydrometer": return _t("adv_panel.input.gravity") % _measured(reading, 1.0, 3)
		"pv-jelly-tester": return _t("adv_panel.reading.pv_jelly") % _measured(reading, 1000.0, 0)
		"pv-ash": return _t("adv_panel.reading.pv_ash") % _measured(reading, 100.0, 2)
		"pv-moisture": return _t("adv_panel.reading.pv_moisture") % _measured(reading, 100.0, 1)
		"pv-salt-assay": return _t("adv_panel.reading.pv_salt") % _measured(reading, 100.0, 1)
		"pv-acid-assay": return _t("adv_panel.reading.pv_acidity") % _measured(reading, 100.0, 2)
		"pv-hygrometer": return _t("adv_panel.reading.pv_activity") % _measured(reading, 1.0, 3)
	match str(reading.get("unit", "")):
		"Kilogram": return _t("elec_panel.reading.balance") % _measured(reading, 1000.0, 2)
		"Volt": return _t("elec_panel.reading.voltage") % _measured(reading, 1.0, 3)
		"Ampere": return _t("elec_panel.reading.current") % _measured(reading, 1.0, 3)
		"Kelvin": return _t("elec_panel.reading.temperature") % _celsius(reading)
	return _measured(reading, 1.0, 3)


static func _celsius(reading: Dictionary) -> String:
	return "%s ± %s" % [_number(float(reading.get("value", 0.0)) - 273.15, 1), _number(float(reading.get("standard_uncertainty", 0.0)), 2)]


## The notebook's wording of one of these benches' operations, or "".
static func operation_text(kind: String, data: Dictionary) -> String:
	if kind == "Provision":
		var step := str(data.keys()[0]) if not data.is_empty() else ""
		return _t("adv_panel.op.pv_" + str(PROVISION_STEPS[step])) if PROVISION_STEPS.has(step) else ""
	match kind:
		"PrepareAccumulatorAcid": return _t("adv_panel.op.la_acid")
		"PastePlate": return _t("adv_panel.op.la_paste")
		"AssembleAccumulator", "AssembleDryCell", "AssembleNickelIronCell": return _t("adv_panel.op.assemble")
		"RunAccumulator", "RunNickelIronCell":
			var charging := str(data.get("direction", "")) == "Charge"
			return _t("adv_panel.op.charge" if charging else "adv_panel.op.discharge")
		"ReadAccumulatorHydrometer": return _t("adv_panel.op.la_hydrometer")
		"AssayAccumulatorAcid": return _t("adv_panel.op.la_titrate")
		"PrepareDryCellElectrolyte": return _t("elec_panel.prepare_solution")
		"RunDryCell": return _t("adv_panel.op.discharge" if data.get("load_ohm") != null else "adv_panel.op.dc_rest")
		"AssayManganeseOre", "AssayNickelSample": return _t("elec_panel.copper.fire.assay")
		"RoastNickelOre": return _t("metallurgy_panel.cu.roast.button")
		"SmeltNickelMatte": return _t("metallurgy_panel.cu.matte.button")
		"RefineNickelMatte": return _t("metallurgy_panel.cu.converter.button")
		"DeadRoastNickelMatte": return _t("adv_panel.op.ni_dead_roast")
		"ReduceNickelOxide": return _t("metallurgy_panel.reduce.button")
		"DissolveNickelOxide", "PrecipitateNickelHydroxide": return _t("adv_panel.op.ni_hydroxide")
		"MixPhotoSolutions": return _t("adv_panel.op.ph_mix")
		"DissolveSilverInAcid": return _t("adv_panel.op.ph_dissolve")
		"CoatPhotoSheet": return _t("adv_panel.op.ph_coat")
		"ExposePhotoSheet": return _t("adv_panel.op.ph_expose")
		"ImmersePhotoSheet": return _t("adv_panel.op.ph_immerse")
		"ReadPhotoDensity": return _t("adv_panel.op.ph_density")
		"WeighPhotoSheet": return _t("adv_panel.op.ph_weigh")
		"MakeSilverMirror": return _t("adv_panel.op.ph_mirror")
		"ReadMirror": return _t("adv_panel.op.ph_read_mirror")
		"RecoverSilverWithIron": return _t("adv_panel.op.ph_recover")
		"StripBromine": return _t("adv_panel.op.dp_strip")
		"MakePotassiumBromide": return _t("adv_panel.op.dp_salt")
		"AssayBromideSalt": return _t("adv_panel.op.dp_assay")
		"MakeEmulsion": return _t("adv_panel.op.dp_emulsify")
		"RipenEmulsion": return _t("adv_panel.op.dp_ripen")
		"WashEmulsion": return _t("adv_panel.op.dp_wash")
		"CoatDryPlate": return _t("adv_panel.op.dp_coat")
		"WeighCopperSample": return _t("adv_panel.op.cx_weigh")
		"OxidizeCopperPlate": return _t("adv_panel.op.cx_oxidize")
		"PolishCopperPlate": return _t("adv_panel.op.cx_polish")
		"ReduceCopperSolution": return _t("adv_panel.op.cx_reduce")
		"FilterCopperPrecipitate": return _t("adv_panel.op.cx_filter")
		"TestCopperPowder": return _t("adv_panel.op.cx_test")
		"ReduceCopperInHydrogen": return _t("adv_panel.op.cx_hydrogen")
		"RunElectricFurnace": return _t("adv_panel.op.si_furnace")
		"AssaySilicon": return _t("adv_panel.op.si_assay")
		"ChlorinateSilicon": return _t("adv_panel.op.si_chlorine" if str(data.get("reagent", "")) == "si-chlorine" else "adv_panel.op.si_hcl")
		"RectifyChlorosilane": return _t("adv_panel.op.si_rectify")
		"AnalyseChlorosilane": return _t("adv_panel.op.si_analyse")
	return ""
