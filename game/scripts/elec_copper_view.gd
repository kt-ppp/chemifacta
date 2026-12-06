extends RefCounted
## MET2S-1: the copper items of 「電気の実験」: 浸出と置換の槽 (MET2a),
## 火の精製の炉床 (MET2b) and 銅の電解精錬 (ELEC3b), made as the tab 「銅」 of
## elec_panel.gd, with the same layout and look as the other tabs: feeds in
## the left column, operations in the centre, readings under the draft. The
## panel's own helpers (feed rows, number inputs, the draft) are used; this
## script holds the copper items' widgets, names and the lines of their
## results. Nothing here names a composition before an analysis (AGENTS 3.3):
## a vessel shows what the eye sees and the readings the player took.

const View = preload("res://scripts/research_notebook.gd")

## Stock containers of the three benches, by ID: the catalog key of the name.
const STOCK_NAMES := {
	"cw-water": "elec_panel.name.water",
	"cw-oil-of-vitriol": "elec_panel.copper.name.acid",
	"cw-ore-crushed": "elec_panel.copper.name.ore_crushed",
	"cw-ore-ground": "elec_panel.copper.name.ore_ground",
	"cw-ore-picked-ground": "elec_panel.copper.name.ore_picked",
	"cw-iron-sheet": "elec_panel.copper.name.iron_sheet",
	"cw-iron-lump": "elec_panel.copper.name.iron_lump",
	"cw-iron-powder": "elec_panel.copper.name.iron_powder",
	"cf-cement-copper": "elec_panel.copper.name.cement_copper",
	"cf-blister": "elec_panel.copper.name.blister",
	"cf-sand": "elec_panel.copper.name.sand",
	"cf-charcoal": "elec_panel.copper.name.charcoal",
	"cf-wood-pole": "elec_panel.copper.name.wood_pole",
	"cr-water": "elec_panel.name.water",
	"cr-chalcanthite": "elec_panel.name.chalcanthite",
	"cr-oil-of-vitriol": "elec_panel.copper.name.acid",
	"cr-hydrochloric-acid": "elec_panel.copper.name.hydrochloric",
	"cr-starter-sheet": "elec_panel.copper.name.starter_sheet",
	"cr-anode-fire-refined": "elec_panel.copper.name.anode_fire_refined",
	"cr-anode-blister": "elec_panel.copper.name.anode_blister",
	"cr-anode-nickeliferous": "elec_panel.copper.name.anode_nickeliferous",
}
## Containers the benches' steps make, named by their role (the ID's tag).
const TAG_NAMES := {
	"liquor": "elec_panel.copper.name.liquor",
	"cement": "elec_panel.copper.name.solids",
	"ironpieces": "elec_panel.copper.name.iron_pieces",
	"slag": "elec_panel.copper.name.slag",
	"sample": "elec_panel.copper.name.sample",
	"anode": "elec_panel.copper.name.anode",
	"bath": "elec_panel.copper.name.bath",
	"refanode": "elec_panel.copper.name.used_anode",
	"refcathode": "elec_panel.copper.name.cathode",
	"refbath": "elec_panel.copper.name.used_bath",
	"slime": "elec_panel.copper.name.slime",
}
## The words of the analysis readings (the instrument's name in the notebook).
const READING_WORDS := {
	"cw-liquor-copper": "copper", "cw-liquor-acid": "acid", "cw-liquor-iron-ii": "iron_ii",
	"cw-liquor-iron-iii": "iron_iii", "cw-liquor-chloride": "chloride",
	"cw-solid-copper": "copper", "cw-solid-iron": "iron", "cw-solid-chlorine": "chlorine", "cw-solid-silicon": "silicon",
	"cf-sample-copper": "copper", "cf-sample-iron": "iron", "cf-sample-nickel": "nickel", "cf-sample-lead": "lead",
	"cf-sample-arsenic": "arsenic", "cf-sample-antimony": "antimony", "cf-sample-silver": "silver",
	"cf-sample-gold": "gold", "cf-sample-silicon": "silicon", "cf-sample-oxygen": "oxygen",
	"cr-bath-copper": "copper", "cr-bath-acid": "acid", "cr-bath-arsenic": "arsenic", "cr-bath-nickel": "nickel",
	"cr-bath-iron": "iron", "cr-bath-chloride": "chloride",
	"cr-solid-copper": "copper", "cr-solid-silver": "silver", "cr-solid-gold": "gold", "cr-solid-arsenic": "arsenic",
	"cr-solid-antimony": "antimony", "cr-solid-nickel": "nickel", "cr-solid-iron": "iron", "cr-solid-lead": "lead",
	# MET2S-1.1: the readings the lab works from the player's weighings of a run.
	"cr-anode-loss": "anode_loss", "cr-cathode-gain": "cathode_gain", "cr-current-efficiency": "efficiency",
}
## Readings in g/L (the rest are mass fractions shown in %).
const LIQUID_READINGS := ["cw-liquor-copper", "cw-liquor-acid", "cw-liquor-iron-ii", "cw-liquor-iron-iii", "cw-liquor-chloride",
	"cr-bath-copper", "cr-bath-acid", "cr-bath-arsenic", "cr-bath-nickel", "cr-bath-iron", "cr-bath-chloride"]
const WET_LIQUOR_ORDER := ["cw-liquor-copper", "cw-liquor-acid", "cw-liquor-iron-ii", "cw-liquor-iron-iii", "cw-liquor-chloride"]
const WET_LIQUOR_KEYS := {"cw-liquor-copper": "elec_panel.copper.wet.liquor_copper", "cw-liquor-acid": "elec_panel.copper.wet.liquor_acid", "cw-liquor-iron-ii": "elec_panel.copper.wet.liquor_iron_ii",
	"cw-liquor-iron-iii": "elec_panel.copper.wet.liquor_iron_iii", "cw-liquor-chloride": "elec_panel.copper.wet.liquor_chloride"}
const WET_SOLID_ORDER := ["cw-solid-copper", "cw-solid-iron", "cw-solid-chlorine", "cw-solid-silicon"]
const WET_SOLID_KEYS := {"cw-solid-copper": "elec_panel.copper.wet.solid_copper", "cw-solid-iron": "elec_panel.copper.wet.solid_iron", "cw-solid-chlorine": "elec_panel.copper.wet.solid_chlorine", "cw-solid-silicon": "elec_panel.copper.wet.solid_silicon"}
const FIRE_KEYS := {"copper": "elec_panel.copper.fire.copper", "iron": "elec_panel.copper.fire.iron", "nickel": "elec_panel.copper.fire.nickel",
	"lead": "elec_panel.copper.fire.lead", "arsenic": "elec_panel.copper.fire.arsenic", "antimony": "elec_panel.copper.fire.antimony",
	"silver": "elec_panel.copper.fire.silver", "gold": "elec_panel.copper.fire.gold", "silicon": "elec_panel.copper.fire.silicon", "oxygen": "elec_panel.copper.fire.oxygen"}
const FIRE_ORDER := ["copper", "iron", "nickel", "lead", "arsenic", "antimony", "silver", "gold", "silicon", "oxygen"]
const REFINING_BATH_ORDER := ["cr-bath-copper", "cr-bath-acid", "cr-bath-nickel", "cr-bath-iron", "cr-bath-arsenic", "cr-bath-chloride"]
const REFINING_SOLID_ORDER := ["cr-solid-copper", "cr-solid-silver", "cr-solid-gold", "cr-solid-arsenic", "cr-solid-antimony", "cr-solid-nickel", "cr-solid-iron", "cr-solid-lead"]

const WET_SOLID_STOCKS := ["cw-ore-picked-ground", "cw-ore-ground", "cw-ore-crushed", "cw-iron-sheet", "cw-iron-lump", "cw-iron-powder"]
const WET_LIQUID_STOCKS := ["cw-water", "cw-oil-of-vitriol"]
const FIRE_METAL_STOCKS := ["cf-cement-copper", "cf-blister"]
const FIRE_ADD_STOCKS := ["cf-cement-copper", "cf-blister", "cf-sand", "cf-charcoal"]
const REFINING_ANODE_STOCKS := ["cr-anode-fire-refined", "cr-anode-blister", "cr-anode-nickeliferous"]

const WET_LOOK_KEYS := {
	"ColorlessLiquid": "elec_panel.copper.wet.look_colorless_liquid", "OilyColorlessLiquid": "elec_panel.copper.wet.look_oily_liquid", "BlueLiquid": "elec_panel.copper.wet.look_blue_liquid",
	"GreenLiquid": "elec_panel.copper.wet.look_green_liquid", "PaleGreenLiquid": "elec_panel.copper.wet.look_pale_green_liquid", "YellowishGreenLiquid": "elec_panel.copper.wet.look_yellowish_green_liquid",
	"GreenSpeckledRock": "elec_panel.copper.wet.look_green_speckled_rock", "GreyRockOrSand": "elec_panel.copper.wet.look_grey_rock", "GreyMetalPieces": "elec_panel.copper.wet.look_grey_metal",
	"GreyPowder": "elec_panel.copper.wet.look_grey_powder", "RedBrownSpongyPowder": "elec_panel.copper.wet.look_red_brown_powder", "DullSolid": "elec_panel.copper.wet.look_dull_solid",
}
const REFINING_LOOK_KEYS := {
	"BlueLiquid": "elec_panel.copper.refine.look_blue", "PaleBlueLiquid": "elec_panel.copper.refine.look_pale_blue", "GreenishBlueLiquid": "elec_panel.copper.refine.look_greenish_blue",
	"ColorlessLiquid": "elec_panel.copper.refine.look_colorless", "OilyColorlessLiquid": "elec_panel.copper.refine.look_oily", "CopperPlate": "elec_panel.copper.refine.look_plate",
	"CopperSheet": "elec_panel.copper.refine.look_sheet", "DarkBrownPowder": "elec_panel.copper.refine.look_powder",
}
const CATHODE_KEYS := {"Smooth": "elec_panel.copper.refine.cathode_smooth", "Dark": "elec_panel.copper.refine.cathode_dark", "Rough": "elec_panel.copper.refine.cathode_rough"}
const SURFACE_KEYS := {"Bright": "elec_panel.copper.fire.surface_bright", "Dull": "elec_panel.copper.fire.surface_dull", "Crusted": "elec_panel.copper.fire.surface_crusted"}
## Refusal codes of the copper items -> catalog keys.
const REFUSALS := {
	"old_bench": "elec_panel.copper.refusal.old_bench", "no_tank": "elec_panel.copper.refusal.no_tank",
	"no_cell": "elec_panel.copper.refusal.no_cell", "slag_left": "elec_panel.copper.refusal.slag_left",
	"hearth_empty": "elec_panel.copper.refusal.hearth_empty", "no_slag": "elec_panel.copper.refusal.no_slag",
	"charge_range": "elec_panel.copper.refusal.charge_range", "sample_big": "elec_panel.copper.refusal.sample_big",
	"too_oxidised": "elec_panel.copper.refusal.too_oxidised", "wrong_sample": "elec_panel.copper.refusal.wrong_sample",
	"wet_range": "elec_panel.copper.refusal.wet_range", "refine_range": "elec_panel.copper.refusal.refine_range",
	"refine_anode": "elec_panel.copper.refusal.refine_anode",
}
## The notebook's work names of the copper steps: step kind -> [action, button key].
const STEPS := {
	"wet_charge": ["wet_charge", "elec_panel.copper.wet.charge"],
	"wet_add": ["wet_add", "elec_panel.copper.wet.add"],
	"wet_run": ["wet_run", "elec_panel.copper.wet.run"],
	"wet_separate": ["wet_separate", "elec_panel.copper.wet.separate"],
	"wet_assay_liquor": ["wet_assay_liquor", "elec_panel.copper.wet.assay_liquor"],
	"wet_assay_solid": ["wet_assay_solid", "elec_panel.copper.wet.assay_solid"],
	"fire_charge": ["fire_charge", "elec_panel.copper.fire.charge"],
	"fire_add": ["fire_add", "elec_panel.copper.fire.add"],
	"fire_blow": ["fire_blow", "elec_panel.copper.fire.blow"],
	"fire_pole": ["fire_pole", "elec_panel.copper.fire.pole"],
	"fire_skim": ["fire_skim", "elec_panel.copper.fire.skim"],
	"fire_sample": ["fire_sample", "elec_panel.copper.fire.sample"],
	"fire_cast": ["fire_cast", "elec_panel.copper.fire.cast"],
	"fire_assay": ["fire_assay", "elec_panel.copper.fire.assay"],
	"bath_prepare": ["bath_prepare", "elec_panel.copper.refine.bath"],
	"cell_assemble": ["cell_assemble", "elec_panel.copper.refine.assemble"],
	"cell_run": ["cell_run", "elec_panel.copper.refine.run"],
	"cell_disassemble": ["cell_disassemble", "elec_panel.copper.refine.disassemble"],
	"bath_assay": ["bath_assay", "elec_panel.copper.refine.assay_bath"],
	"cell_solid_assay": ["cell_solid_assay", "elec_panel.copper.refine.assay_solid"],
}
## The steps that name a draft (as MAIN_ACTIONS of elec_session.rs).
const MAIN_STEPS := ["wet_run", "wet_assay_liquor", "wet_assay_solid", "fire_blow", "fire_pole", "fire_assay", "cell_run", "bath_assay", "cell_solid_assay"]

var panel: Control
var left: VBoxContainer
var center: VBoxContainer
var wet_solid_a: OptionButton
var wet_solid_a_grams: SpinBox
var wet_solid_b: OptionButton
var wet_solid_b_grams: SpinBox
var wet_liquid_a: OptionButton
var wet_liquid_a_grams: SpinBox
var wet_liquid_b: OptionButton
var wet_liquid_b_grams: SpinBox
var wet_add_choice: OptionButton
var wet_add_grams: SpinBox
var wet_assay_choice: OptionButton
var wet_assay_grams: SpinBox
var wet_hours: SpinBox
var fire_metal: OptionButton
var fire_metal_grams: SpinBox
var fire_sand_choice: OptionButton
var fire_sand_grams: SpinBox
var fire_add_choice: OptionButton
var fire_add_grams: SpinBox
var fire_sample_grams: SpinBox
var fire_pole_grams: SpinBox
var fire_assay_choice: OptionButton
var fire_assay_grams: SpinBox
var fire_temperature: SpinBox
var fire_minutes: SpinBox
var refine_copper: SpinBox
var refine_acid: SpinBox
var refine_anode: OptionButton
var refine_anode_grams: SpinBox
var refine_gap: SpinBox
var refine_density: SpinBox
var refine_hours: SpinBox
var refine_temperature: SpinBox
var refine_bath_choice: OptionButton
var refine_bath_grams: SpinBox
var refine_solid_choice: OptionButton
var refine_solid_grams: SpinBox


func _init(owner_panel: Control) -> void:
	panel = owner_panel


static func _number_text(value: float, decimals: int = 2) -> String:
	var shown := "%.*f" % [decimals, value]
	if shown.contains("."): shown = shown.rstrip("0").rstrip(".")
	return shown


static func _t(key: String) -> String:
	return str(TranslationServer.translate(key))


## The ID a dropdown has chosen ("" when nothing is chosen or none is meant).
static func _id(control: OptionButton) -> String:
	var chosen: Variant = View.value(control)
	return "" if chosen == null else str(chosen)


# --- names -----------------------------------------------------------------------

static func is_stock(id: String) -> bool:
	return STOCK_NAMES.has(id)


## The name of a lot of the copper benches ("" when it is not theirs).
static func lot_name(id: String, tag: String) -> String:
	if STOCK_NAMES.has(id): return _t(STOCK_NAMES[id])
	if TAG_NAMES.has(tag): return _t(TAG_NAMES[tag])
	return ""


static func is_analysis(instrument: String) -> bool:
	return READING_WORDS.has(instrument)


## The readings that are an electrode's mass change (kg in the record, g shown).
static func is_mass_reading(instrument: String) -> bool:
	return instrument == "cr-anode-loss" or instrument == "cr-cathode-gain"


static func is_liquid_reading(instrument: String) -> bool:
	return instrument in LIQUID_READINGS


static func reading_name(instrument: String) -> String:
	return _t("elec_panel.copper.word." + str(READING_WORDS[instrument])) if READING_WORDS.has(instrument) else ""


## The sentence of a refused copper step ("" when the code is not theirs).
static func refusal_text(error: Dictionary) -> String:
	var code := str(error.get("code", ""))
	if code == "temperature_range" and error.has("low_c"):
		return _t("metallurgy_panel.refusal.temperature_range") % [int(error.low_c), int(error.high_c)]
	if REFUSALS.has(code): return _t(REFUSALS[code])
	return ""


# --- the left column: what goes in -------------------------------------------------

func build_left(parent: VBoxContainer) -> void:
	left = parent
	left.name = "ElecCopperLeft"
	left.add_theme_constant_override("separation", 3)
	left.add_child(View.label(_t("elec_panel.copper.wet.title"), "NoteLabel"))
	var a: Array = panel._feed_row(left, "CopperWetSolidA", "elec_panel.copper.wet.solid_feed", 100.0, true)
	wet_solid_a = a[0]
	wet_solid_a_grams = a[1]
	var b: Array = panel._feed_row(left, "CopperWetSolidB", "", 100.0)
	wet_solid_b = b[0]
	wet_solid_b_grams = b[1]
	var c: Array = panel._feed_row(left, "CopperWetLiquidA", "elec_panel.copper.wet.liquid_feed", 1000.0, true)
	wet_liquid_a = c[0]
	wet_liquid_a_grams = c[1]
	var d: Array = panel._feed_row(left, "CopperWetLiquidB", "", 100.0)
	wet_liquid_b = d[0]
	wet_liquid_b_grams = d[1]
	var e: Array = panel._feed_row(left, "CopperWetAdd", "elec_panel.copper.wet.add_feed", 50.0, true)
	wet_add_choice = e[0]
	wet_add_grams = e[1]
	var f: Array = panel._feed_row(left, "CopperWetAssay", "elec_panel.copper.wet.assay_lot", 10.0, true)
	wet_assay_choice = f[0]
	wet_assay_grams = f[1]
	left.add_child(HSeparator.new())
	left.add_child(View.label(_t("elec_panel.copper.fire.title"), "NoteLabel"))
	var g: Array = panel._feed_row(left, "CopperFireMetal", "elec_panel.copper.fire.charge_feed", 1000.0, true)
	fire_metal = g[0]
	fire_metal_grams = g[1]
	var h: Array = panel._feed_row(left, "CopperFireSand", "elec_panel.copper.fire.sand_feed", 100.0, true)
	fire_sand_choice = h[0]
	fire_sand_grams = h[1]
	var i: Array = panel._feed_row(left, "CopperFireAdd", "elec_panel.copper.fire.add_feed", 50.0, true)
	fire_add_choice = i[0]
	fire_add_grams = i[1]
	var j: Array = panel._feed_row(left, "CopperFireAssay", "elec_panel.copper.wet.assay_lot", 5.0, true)
	fire_assay_choice = j[0]
	fire_assay_grams = j[1]
	left.add_child(HSeparator.new())
	left.add_child(View.label(_t("elec_panel.copper.refine.title"), "NoteLabel"))
	var k: Array = panel._feed_row(left, "CopperRefineAnode", "elec_panel.copper.refine.anode_feed", 200.0, true)
	refine_anode = k[0]
	refine_anode_grams = k[1]
	var m: Array = panel._feed_row(left, "CopperRefineBathAssay", "elec_panel.copper.wet.assay_lot", 20.0, true)
	refine_bath_choice = m[0]
	refine_bath_grams = m[1]
	var n: Array = panel._feed_row(left, "CopperRefineSolidAssay", "elec_panel.copper.wet.assay_lot", 1.0, true)
	refine_solid_choice = n[0]
	refine_solid_grams = n[1]
	# Amounts up to 5000 g must show in full (the battery tab's 88 px clips four digits).
	# A long field name wraps instead of widening the column past the screen.
	for field: Node in left.find_children("Copper*Label", "Label", true, false):
		var field_label := field as Label
		field_label.autowrap_mode = TextServer.AUTOWRAP_ARBITRARY
		field_label.custom_minimum_size.x = 64
	for spin: Node in left.find_children("*Grams", "SpinBox", true, false):
		(spin as SpinBox).custom_minimum_size = Vector2(100, 24)


func _section(title_key: String, description_key: String) -> void:
	center.add_child(View.label(_t(title_key), "SectionTitle"))
	center.add_child(View.label(_t(description_key), "MutedLabel", true))


func _button(row: Control, text_key: String, node_name: String, step: Callable) -> Button:
	var button := View.button(row, _t(text_key), func(): panel.add_step(step.call()))
	button.name = node_name
	return button


# --- the centre: what is done ---------------------------------------------------------

func build_center(parent: VBoxContainer) -> void:
	center = parent
	center.name = "ElecCopperOps"
	center.add_theme_constant_override("separation", 5)
	# 浸出と置換の槽
	_section("elec_panel.copper.wet.title", "elec_panel.copper.wet.description")
	var wet_top := View.row(center)
	wet_top.add_theme_constant_override("separation", 6)
	_button(wet_top, "elec_panel.copper.wet.charge", "CopperWetCharge", func(): return {"kind": "wet_charge",
		"solids": _parts([[wet_solid_a, wet_solid_a_grams], [wet_solid_b, wet_solid_b_grams]]),
		"liquids": _parts([[wet_liquid_a, wet_liquid_a_grams], [wet_liquid_b, wet_liquid_b_grams]])})
	_button(wet_top, "elec_panel.copper.wet.add", "CopperWetAddButton", func(): return {"kind": "wet_add",
		"stock": _id(wet_add_choice), "grams": wet_add_grams.value})
	wet_hours = panel._formatted_spin(center, "elec_panel.copper.wet.hours", 0.1, 72.0, 0.1, 6.0, "CopperWetHours")
	_button(center, "elec_panel.copper.wet.run", "CopperWetRun", func(): return {"kind": "wet_run", "hours": wet_hours.value})
	_button(center, "elec_panel.copper.wet.separate", "CopperWetSeparate", func(): return {"kind": "wet_separate"})
	var wet_assay := View.row(center)
	wet_assay.add_theme_constant_override("separation", 6)
	_button(wet_assay, "elec_panel.copper.wet.assay_liquor", "CopperWetAssayLiquor", func(): return {"kind": "wet_assay_liquor",
		"lot": _id(wet_assay_choice), "grams": wet_assay_grams.value})
	_button(wet_assay, "elec_panel.copper.wet.assay_solid", "CopperWetAssaySolid", func(): return {"kind": "wet_assay_solid",
		"lot": _id(wet_assay_choice), "grams": wet_assay_grams.value})
	_button(wet_assay, "ceramics_panel.observe", "CopperWetObserve", func(): return {"kind": "observe", "target": "auto:wet-copper"})
	center.add_child(View.label(_t("elec_panel.copper.wet.note_heat"), "MutedLabel", true))
	center.add_child(HSeparator.new())
	# 火の精製の炉床
	_section("elec_panel.copper.fire.title", "elec_panel.copper.fire.description")
	fire_temperature = panel._formatted_spin(center, "elec_panel.copper.fire.temperature", 1127, 1226, 1, 1200, "CopperFireTemperature")
	var fire_top := View.row(center)
	fire_top.add_theme_constant_override("separation", 6)
	_button(fire_top, "elec_panel.copper.fire.charge", "CopperFireCharge", func(): return {"kind": "fire_charge",
		"stock": _id(fire_metal), "grams": fire_metal_grams.value,
		"sand_grams": 0.0 if _id(fire_sand_choice).is_empty() else fire_sand_grams.value,
		"temperature_c": fire_temperature.value})
	_button(fire_top, "elec_panel.copper.fire.add", "CopperFireAddButton", func(): return {"kind": "fire_add",
		"stock": _id(fire_add_choice), "grams": fire_add_grams.value})
	fire_minutes = panel._formatted_spin(center, "elec_panel.copper.fire.blow_minutes", 0.5, 480.0, 0.5, 20.0, "CopperFireMinutes")
	var fire_blow := View.row(center)
	fire_blow.add_theme_constant_override("separation", 6)
	_button(fire_blow, "elec_panel.copper.fire.blow", "CopperFireBlow", func(): return {"kind": "fire_blow", "minutes": fire_minutes.value, "air": true})
	_button(fire_blow, "elec_panel.copper.fire.hold", "CopperFireHold", func(): return {"kind": "fire_blow", "minutes": fire_minutes.value, "air": false})
	fire_pole_grams = _grams_input("CopperFirePole", "elec_panel.copper.fire.pole_input", 20.0)
	_button(center, "elec_panel.copper.fire.pole", "CopperFirePoleButton", func(): return {"kind": "fire_pole", "grams": fire_pole_grams.value})
	fire_sample_grams = _grams_input("CopperFireSample", "elec_panel.copper.fire.sample_input", 5.0)
	var fire_look := View.row(center)
	fire_look.add_theme_constant_override("separation", 6)
	_button(fire_look, "elec_panel.copper.fire.skim", "CopperFireSkim", func(): return {"kind": "fire_skim"})
	_button(fire_look, "elec_panel.copper.fire.sample", "CopperFireSampleButton", func(): return {"kind": "fire_sample", "grams": fire_sample_grams.value})
	_button(fire_look, "elec_panel.copper.fire.cast", "CopperFireCast", func(): return {"kind": "fire_cast"})
	var fire_end := View.row(center)
	fire_end.add_theme_constant_override("separation", 6)
	_button(fire_end, "elec_panel.copper.fire.assay", "CopperFireAssayButton", func(): return {"kind": "fire_assay",
		"lot": _id(fire_assay_choice), "grams": fire_assay_grams.value})
	_button(fire_end, "ceramics_panel.observe", "CopperFireObserve", func(): return {"kind": "observe", "target": "auto:copper-fire"})
	center.add_child(View.label(_t("elec_panel.copper.fire.note_surface"), "MutedLabel", true))
	center.add_child(View.label(_t("elec_panel.copper.fire.note_heat"), "MutedLabel", true))
	center.add_child(HSeparator.new())
	# 銅の電解精錬
	_section("elec_panel.copper.refine.title", "elec_panel.copper.refine.description")
	refine_copper = panel._formatted_spin(center, "elec_panel.copper.refine.bath_copper", 0.0, 75.0, 1.0, 40.0, "CopperRefineBathCopper")
	refine_acid = panel._formatted_spin(center, "elec_panel.copper.refine.bath_acid", 0.0, 90.0, 1.0, 50.0, "CopperRefineBathAcid")
	_button(center, "elec_panel.copper.refine.bath", "CopperRefineBath", func(): return {"kind": "bath_prepare",
		"copper_g_per_l": refine_copper.value, "acid_g_per_l": refine_acid.value})
	refine_gap = panel._formatted_spin(center, "elec_panel.copper.refine.gap", 1.0, 10.0, 0.5, 4.0, "CopperRefineGap")
	_button(center, "elec_panel.copper.refine.assemble", "CopperRefineAssemble", func(): return {"kind": "cell_assemble",
		"anode": _id(refine_anode), "anode_grams": refine_anode_grams.value, "gap_cm": refine_gap.value})
	refine_density = panel._formatted_spin(center, "elec_panel.copper.refine.density", 20.0, 500.0, 5.0, 150.0, "CopperRefineDensity")
	refine_hours = panel._formatted_spin(center, "elec_panel.copper.refine.hours", 0.1, 336.0, 0.1, 4.0, "CopperRefineHours")
	refine_temperature = panel._formatted_spin(center, "elec_panel.copper.refine.temperature", 20, 70, 1, 45, "CopperRefineTemperature")
	_button(center, "elec_panel.copper.refine.run", "CopperRefineRun", func(): return {"kind": "cell_run",
		"density_a_per_m2": refine_density.value, "hours": refine_hours.value, "temperature_c": refine_temperature.value})
	var refine_look := View.row(center)
	refine_look.add_theme_constant_override("separation", 6)
	_button(refine_look, "elec_panel.weigh_electrodes", "CopperRefineWeigh", func(): return {"kind": "weigh_electrodes", "cell": "auto:refining"})
	_button(refine_look, "ceramics_panel.observe", "CopperRefineObserve", func(): return {"kind": "observe", "target": "auto:refining"})
	_button(refine_look, "elec_panel.copper.refine.disassemble", "CopperRefineDisassemble", func(): return {"kind": "cell_disassemble"})
	var refine_assay := View.row(center)
	refine_assay.add_theme_constant_override("separation", 6)
	_button(refine_assay, "elec_panel.copper.refine.assay_bath", "CopperRefineAssayBath", func(): return {"kind": "bath_assay",
		"lot": _id(refine_bath_choice), "grams": refine_bath_grams.value})
	_button(refine_assay, "elec_panel.copper.refine.assay_solid", "CopperRefineAssaySolid", func(): return {"kind": "cell_solid_assay",
		"lot": _id(refine_solid_choice), "grams": refine_solid_grams.value})
	center.add_child(View.label(_t("elec_panel.copper.refine.safety"), "MutedLabel", true))


## A grams input with its own label line (the draft's amounts are in g).
func _grams_input(node_name: String, label_key: String, initial: float) -> SpinBox:
	var line := View.row(center)
	line.add_theme_constant_override("separation", 6)
	var text := View.label(_t(label_key), "NoteLabel", true)
	text.name = node_name + "Label"
	text.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	line.add_child(text)
	var spin: SpinBox = panel._grams_spin(line, node_name, initial)
	return spin


## The `[id, grams]` pairs of the chosen feeds (an empty choice is left out).
func _parts(feeds: Array) -> Array:
	var parts: Array = []
	for feed: Array in feeds:
		var id := _id(feed[0])
		if not id.is_empty(): parts.append([id, (feed[1] as SpinBox).value])
	return parts


# --- sources ------------------------------------------------------------------------------

static func _entry(id: String, tag: String) -> Dictionary:
	return {"id": id, "name": lot_name(id, tag)}


func _lots(lots: Array, ids: Array, tags: Array) -> Array:
	var out: Array = []
	var by_id := {}
	for lot: Dictionary in lots: by_id[str(lot.id)] = lot
	for id: String in ids:
		if by_id.has(id): out.append(_entry(id, str(by_id[id].tag)))
	for lot: Dictionary in lots:
		if str(lot.tag) in tags: out.append(_entry(str(lot.id), str(lot.tag)))
	return out


func _fill(control: OptionButton, entries: Array, default_id: String, optional: bool = false) -> void:
	var previous: Variant = View.value(control) if control.item_count > 0 else null
	control.clear()
	if optional: View.add_option(control, "—", "")
	for entry: Dictionary in entries:
		View.add_option(control, str(entry.name), str(entry.id))
	if previous != null: View.choose(control, previous)
	if control.selected < 0 and not default_id.is_empty(): View.choose(control, default_id)
	if control.selected < 0 and control.item_count > 0: control.select(0)
	control.tooltip_text = control.get_item_text(control.selected) if control.selected >= 0 else ""


## The dropdowns from the bench's lots (the panel's `lots` of its state).
func render_sources(lots: Array) -> void:
	if left == null: return
	var solids := _lots(lots, WET_SOLID_STOCKS, ["cement", "ironpieces"])
	var liquids := _lots(lots, WET_LIQUID_STOCKS, ["liquor"])
	_fill(wet_solid_a, solids, "cw-ore-picked-ground")
	_fill(wet_solid_b, solids, "cw-iron-sheet", true)
	_fill(wet_liquid_a, liquids, "cw-water")
	_fill(wet_liquid_b, liquids, "cw-oil-of-vitriol", true)
	_fill(wet_add_choice, solids + liquids, "cw-iron-sheet")
	_fill(wet_assay_choice, _lots(lots, [], ["liquor", "cement", "ironpieces"]) + _lots(lots, WET_SOLID_STOCKS, []), "")
	_fill(fire_metal, _lots(lots, FIRE_METAL_STOCKS, ["cement", "anode"]), "cf-cement-copper")
	_fill(fire_sand_choice, _lots(lots, ["cf-sand"], []), "cf-sand", true)
	_fill(fire_add_choice, _lots(lots, FIRE_ADD_STOCKS, ["cement"]), "cf-sand")
	_fill(fire_assay_choice, _lots(lots, [], ["sample", "anode"]), "")
	_fill(refine_anode, _lots(lots, REFINING_ANODE_STOCKS, ["anode"]), "cr-anode-fire-refined")
	_fill(refine_bath_choice, _lots(lots, [], ["bath", "refbath"]), "")
	_fill(refine_solid_choice, _lots(lots, [], ["slime", "refcathode", "refanode"]), "")


# --- the draft ---------------------------------------------------------------------------------

## The text of a copper step in the draft.
static func step_text(step: Dictionary) -> String:
	var kind := str(step.kind)
	var parts: Array[String] = [_t(str(STEPS[kind][1]))]
	match kind:
		"wet_run": parts.append(_t("elec_panel.copper.wet.hours") % _number_text(float(step.hours)))
		"fire_charge": parts.append(_t("elec_panel.copper.fire.temperature") % int(round(float(step.temperature_c))))
		"fire_blow":
			if not bool(step.air): parts[0] = _t("elec_panel.copper.fire.hold")
			parts.append(_t("elec_panel.copper.fire.blow_minutes") % _number_text(float(step.minutes)))
		"bath_prepare":
			parts.append(_t("elec_panel.copper.refine.bath_copper") % _number_text(float(step.copper_g_per_l)))
			parts.append(_t("elec_panel.copper.refine.bath_acid") % _number_text(float(step.acid_g_per_l)))
		"cell_assemble": parts.append(_t("elec_panel.copper.refine.gap") % _number_text(float(step.gap_cm)))
		"cell_run":
			parts.append(_t("elec_panel.copper.refine.density") % _number_text(float(step.density_a_per_m2)))
			parts.append(_t("elec_panel.copper.refine.hours") % _number_text(float(step.hours)))
			parts.append(_t("elec_panel.copper.refine.temperature") % int(round(float(step.temperature_c))))
	return "　".join(PackedStringArray(parts))


## The action of a copper draft's first main step, else of its first step.
static func action_of(step: Dictionary) -> String:
	if str(step.kind) == "fire_blow" and not bool(step.get("air", true)): return "fire_hold"
	return str(STEPS[str(step.kind)][0])


# --- the results --------------------------------------------------------------------------------

func _line(group: Control, text: String, variation: String, node_name: String) -> void:
	if text.is_empty(): return
	var label := View.label(text, variation, true)
	label.name = node_name
	group.add_child(label)


func _assay_lines(group: Control, assay: Dictionary, prefix: String, index: int) -> void:
	var by_instrument := {}
	for item: Dictionary in assay.get("readings", []):
		by_instrument[str(item.instrument)] = item.reading
	var bench := str(assay.bench)
	var order: Array = []
	if bench == "wet_liquor": order = WET_LIQUOR_ORDER
	elif bench == "wet_solid": order = WET_SOLID_ORDER
	elif bench == "fire": order = FIRE_ORDER.map(func(word: String): return "cf-sample-" + word)
	elif bench == "bath": order = REFINING_BATH_ORDER
	else: order = REFINING_SOLID_ORDER
	for instrument: String in order:
		if not by_instrument.has(instrument): continue
		var reading: Dictionary = by_instrument[instrument]
		var liquid := is_liquid_reading(instrument)
		var scale := 1.0 if liquid else 100.0
		var places := 2 if liquid else 3
		var unit := "g/L" if liquid else "%"
		var text: String
		# TXT5: a reading below twice its uncertainty is 「検出されず」, not a number.
		if WET_LIQUOR_KEYS.has(instrument): text = panel._assay_text(_t(str(WET_LIQUOR_KEYS[instrument])), reading, scale, places, unit)
		elif WET_SOLID_KEYS.has(instrument): text = panel._assay_text(_t(str(WET_SOLID_KEYS[instrument])), reading, scale, places, unit)
		elif bench == "fire": text = panel._assay_text(_t(str(FIRE_KEYS[str(READING_WORDS[instrument])])), reading, scale, places, unit)
		else: text = panel._assay_text(reading_name(instrument) + " %s " + unit.replace("%", "%%"), reading, scale, places, unit)
		_line(group, text, "MonoLabel", "%sCopperAssay_%d_%s" % [prefix, index, instrument])


## The lines a batch's copper work adds under its heading: the analyses, the
## refining cell's voltage and weighings, and what stopped a run.
func render_batch(group: Control, batch: Dictionary, prefix: String) -> void:
	var copper: Variant = batch.get("copper")
	if not copper is Dictionary: return
	var index := 0
	for assay: Dictionary in copper.get("assays", []):
		index += 1
		_assay_lines(group, assay, prefix, index)
	var run: Variant = copper.get("refining_run")
	if run is Dictionary and run.get("voltage") is Dictionary:
		_line(group, _t("elec_panel.copper.refine.voltage") % panel._measure_text(run.voltage, 1.0, 3), "MonoLabel", prefix + "CopperVoltage")
	var summary: Variant = batch.get("refining")
	if summary is Dictionary:
		if summary.get("anode_loss_g") != null:
			_line(group, _t("elec_panel.copper.refine.anode_loss") % View.significant(float(summary.anode_loss_g), 4), "MonoLabel", prefix + "CopperAnodeLoss")
		if summary.get("cathode_gain_g") != null:
			_line(group, _t("elec_panel.copper.refine.cathode_gain") % View.significant(float(summary.cathode_gain_g), 4), "MonoLabel", prefix + "CopperCathodeGain")
		if summary.get("slime_g") != null:
			_line(group, _t("elec_panel.copper.refine.slime") % View.significant(float(summary.slime_g), 3), "MonoLabel", prefix + "CopperSlime")
		if summary.get("efficiency_percent") != null:
			_line(group, _t("elec_panel.copper.refine.efficiency") % ("%.1f" % float(summary.efficiency_percent)), "MonoLabel", prefix + "CopperEfficiency")
	var stops: Array = copper.get("stopped", [])
	var shown := {}
	for stop: String in stops:
		if shown.has(stop): continue
		shown[stop] = true
		var key: String = {"wet_range": "elec_panel.copper.wet.stopped", "refining_bath": "elec_panel.copper.refine.stop_bath", "refining_anode": "elec_panel.copper.refine.stop_anode"}.get(stop, "")
		if not str(key).is_empty(): _line(group, _t(str(key)), "WarningLabel", prefix + "CopperStop_" + stop)


## The lines of a seen copper vessel or lot (empty: not one of the copper items').
func view_lines(view: Dictionary) -> Array[String]:
	var lines: Array[String] = []
	if view.has("wet_copper_tank"):
		var tank: Dictionary = view.wet_copper_tank
		lines.append(_t("elec_panel.copper.wet.look_liquor") + "　" + _wet_look(str(tank.get("liquor", ""))))
		if bool(tank.get("solids_visible", false)):
			lines.append(_t("elec_panel.copper.wet.look_solids") + "　" + _wet_look(str(tank.get("solids", ""))))
		if bool(tank.get("bubbling", false)): lines.append(_t("elec_panel.copper.wet.look_bubbling"))
	elif view.has("wet_copper_lot"):
		lines.append(_wet_look(str(view.wet_copper_lot.get("look", ""))))
	elif view.has("copper_fire_hearth"):
		var surface := str(view.copper_fire_hearth.get("surface", ""))
		if SURFACE_KEYS.has(surface):
			lines.append(_t("elec_panel.copper.fire.surface") + "　" + _t(str(SURFACE_KEYS[surface])))
	elif view.has("refining_cell"):
		var cell: Dictionary = view.refining_cell
		lines.append(_t("elec_panel.copper.refine.bath_look") + "　" + _refining_look(str(cell.get("bath", ""))))
		if bool(cell.get("anode_slime_visible", false)):
			lines.append(_t("elec_panel.copper.refine.anode_slime"))
		if bool(cell.get("current_passed", false)) and CATHODE_KEYS.has(str(cell.get("cathode_surface", ""))):
			lines.append(_t("elec_panel.copper.refine.cathode_look") + "　" + _t(str(CATHODE_KEYS[str(cell.cathode_surface)])))
	elif view.has("refining_lot"):
		var lot: Dictionary = view.refining_lot
		lines.append(_refining_look(str(lot.get("look", ""))))
		if lot.get("surface") != null and CATHODE_KEYS.has(str(lot.surface)):
			lines.append(_t(str(CATHODE_KEYS[str(lot.surface)])))
	return lines


static func _wet_look(look: String) -> String:
	return _t(str(WET_LOOK_KEYS[look])) if WET_LOOK_KEYS.has(look) else ""


static func _refining_look(look: String) -> String:
	return _t(str(REFINING_LOOK_KEYS[look])) if REFINING_LOOK_KEYS.has(look) else ""


static func handles(view: Dictionary) -> bool:
	for key: String in ["wet_copper_tank", "wet_copper_lot", "copper_fire_hearth", "refining_cell", "refining_lot"]:
		if view.has(key): return true
	return false
