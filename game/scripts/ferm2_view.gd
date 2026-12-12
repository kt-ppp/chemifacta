extends VBoxContainer
## FERM2-4 (docs/design/ferm2-screens-texts.md): one tab of the 「医薬の実験」 /
## 「食品の実験」 screen. Three columns as the other benches': the materials
## and containers (left); the operations, the tests and the results grouped
## by work (centre); the research notebook (right, the shared `StudyColumn`).
## The native PharmaFoodLabSession owns the bench and its chemistry and
## returns only codes, readings and what is seen; this script renders its
## state. Its research work and locks use the key `mode` (`pharma`, `food`).
## What a lot is made of is never shown: a container is named by what the
## player made it with, a reading only by a test.

const View = preload("res://scripts/research_notebook.gd")
const StudyColumn = preload("res://scripts/study_column.gd")
const Work = preload("res://scripts/research_panel_work.gd")
const SavedText = preload("res://scripts/saved_text.gd")

const SHOWN_BATCHES := 3
const KG_STEP := 0.01
## Containers that hold only a gas or a vapour: not listed.
const HIDDEN_SUFFIXES := ["_vapour", "_gas"]

## What the merchants' stocks are called, by the bench's tag.
const STOCK_NAMES := {
	"phenol": "ferm2_panel.stock.phenol", "aniline": "ferm2_panel.stock.aniline",
	"glacial_acetic_acid": "ferm2_panel.stock.glacial_acetic_acid", "acetic_anhydride": "ferm2_panel.stock.acetic_anhydride",
	"methanol": "ferm2_panel.stock.methanol", "ethanol90": "ferm2_panel.stock.ethanol90",
	"acetone": "ferm2_panel.stock.acetone", "bleaching_powder": "ferm2_panel.stock.bleaching_powder",
	"diffusion_juice": "ferm2_panel.stock.diffusion_juice", "raw_sugar": "ferm2_panel.stock.raw_sugar",
	"lime": "ferm2_panel.stock.lime", "bone_char": "ferm2_panel.stock.bone_char",
	"bicarbonate_crude": "ferm2_panel.stock.bicarbonate_crude", "bicarbonate_pure": "ferm2_panel.stock.bicarbonate_pure",
}
## The operations of each bench: the session's step kinds in the order shown.
const PHARMA_OPS := ["carboxylate", "acidify", "recrystallise", "dry", "acetanilide", "aspirin", "drown", "ester", "ether", "chloroform", "rectify"]
const FOOD_OPS := ["melt", "defecate", "carbonate", "evaporate", "filter", "sweeten_off", "revivify", "crystallise", "dry"]
## The trials a lot is tested with, and what an operation's product is called.
const PHARMA_TESTS := ["melting_point", "ferric_chloride", "ash_residue", "acid_titration", "gravity", "litmus", "chloride", "aldehyde"]
const FOOD_TESTS := ["brix", "polarisation", "reducing", "alkalinity", "colour", "ash", "moisture", "char_activity", "char_sulphide", "ignition_loss", "bicarbonate_titration", "chloride"]
## The product a lot is of, by the tag it is made under (an operation's
## main product is named by the operation, the others by what they are).
const SUFFIX_NAMES := {
	"distillate": "ferm2_panel.product.distillate", "liquor": "ferm2_panel.product.liquor",
	"residue": "ferm2_panel.product.residue", "pot": "ferm2_panel.product.pot",
	"forerun": "ferm2_panel.product.forerun", "scum": "ferm2_panel.product.scum",
	"scale": "ferm2_panel.product.scale", "spent": "ferm2_panel.product.spent",
	"water": "ferm2_panel.product.water", "syrup": "ferm2_panel.product.syrup",
}
const REFUSALS := {
	"input": "ferm2_panel.refusal.input", "insufficient_material": "ferm2_panel.refusal.insufficient_material",
	"missing": "ferm2_panel.refusal.container", "container": "ferm2_panel.refusal.container",
	"unknown_substance": "ferm2_panel.refusal.wrong_material", "wrong_material": "ferm2_panel.refusal.wrong_material",
	"instrument": "ferm2_panel.refusal.instrument", "empty_lot": "ferm2_panel.refusal.empty_lot",
	"bad": "ferm2_panel.refusal.bad", "bad_stock": "ferm2_panel.refusal.bad",
	"no_phenol": "ferm2_panel.refusal.no_phenol", "no_aniline": "ferm2_panel.refusal.no_aniline",
	"no_acetic_acid": "ferm2_panel.refusal.no_acetic_acid", "no_salicylic_acid": "ferm2_panel.refusal.no_salicylic_acid",
	"no_anhydride": "ferm2_panel.refusal.no_anhydride", "no_methanol": "ferm2_panel.refusal.no_methanol",
	"no_ethanol": "ferm2_panel.refusal.no_ethanol", "no_substrate": "ferm2_panel.refusal.no_substrate",
	"no_bleaching_powder": "ferm2_panel.refusal.no_bleaching_powder", "no_water": "ferm2_panel.refusal.no_water",
	"no_juice": "ferm2_panel.refusal.no_juice", "no_lime": "ferm2_panel.refusal.no_lime", "no_sugar": "ferm2_panel.refusal.no_sugar",
	"pressure_too_low": "ferm2_panel.refusal.pressure_too_low", "pressure_too_high": "ferm2_panel.refusal.pressure_too_high",
	"temperature_too_low": "ferm2_panel.refusal.temperature_too_low", "not_enough_water": "ferm2_panel.refusal.not_enough_water",
	"lime_shortage": "ferm2_panel.refusal.lime_shortage", "catalyst_too_much": "ferm2_panel.refusal.catalyst_too_much",
	"cooling_order": "ferm2_panel.refusal.cooling_order", "dry_too_hot": "ferm2_panel.refusal.dry_too_hot",
	"above_melting": "ferm2_panel.refusal.above_melting", "not_a_crystalline_solid": "ferm2_panel.refusal.not_a_crystalline_solid",
	"not_a_liquid": "ferm2_panel.refusal.not_a_liquid", "brix_not_higher": "ferm2_panel.refusal.brix_not_higher",
	"supersaturated": "ferm2_panel.refusal.supersaturated", "not_clear": "ferm2_panel.refusal.not_clear",
}
## `<field>_out_of_range` codes: the heading of the field the refusal names.
const RANGE_FIELDS := {
	"charge": "ferm2_panel.range.charge", "water": "ferm2_panel.range.water", "temperature": "ferm2_panel.range.temperature",
	"bed_temperature": "ferm2_panel.range.bed_temperature", "hours": "ferm2_panel.range.hours", "pressure": "ferm2_panel.range.pressure",
	"gas": "ferm2_panel.range.gas", "air": "ferm2_panel.range.air", "lime": "ferm2_panel.range.lime", "brix": "ferm2_panel.range.brix",
	"alkali_ratio": "ferm2_panel.range.alkali_ratio", "catalyst": "ferm2_panel.range.catalyst", "cut": "ferm2_panel.range.cut",
	"water_fraction": "ferm2_panel.range.water_fraction", "wash": "ferm2_panel.range.wash",
}
const LOOKS := {
	"white_powder": "ferm2_panel.look.white_powder", "brown_cake": "ferm2_panel.look.brown_cake",
	"white_crystals": "ferm2_panel.look.white_crystals", "tinted_crystals": "ferm2_panel.look.tinted_crystals",
	"damp_crystals": "ferm2_panel.look.damp_crystals", "paste": "ferm2_panel.look.paste",
	"clear_mobile_liquid": "ferm2_panel.look.clear_mobile_liquid", "clear_liquid": "ferm2_panel.look.clear_liquid",
	"clear_heavy_liquid": "ferm2_panel.look.clear_heavy_liquid", "cloudy_liquid": "ferm2_panel.look.cloudy_liquid",
	"dark_liquid": "ferm2_panel.look.dark_liquid", "gas": "ferm2_panel.look.gas",
	"brown_crystals": "ferm2_panel.look.brown_crystals", "damp_powder": "ferm2_panel.look.damp_powder",
	"amber_liquid": "ferm2_panel.look.amber_liquid", "black_granules": "ferm2_panel.look.black_granules",
	"wet_black_granules": "ferm2_panel.look.wet_black_granules",
}
const VERDICTS := {
	"ferric_violet": "ferm2_panel.verdict.ferric_violet", "ferric_faint_violet": "ferm2_panel.verdict.ferric_faint_violet",
	"ferric_no_colour": "ferm2_panel.verdict.ferric_no_colour", "litmus_acid": "ferm2_panel.verdict.litmus_acid",
	"litmus_alkaline": "ferm2_panel.verdict.litmus_alkaline", "litmus_neutral": "ferm2_panel.verdict.litmus_neutral",
	"chloride_turbid": "ferm2_panel.verdict.chloride_turbid", "chloride_clear": "ferm2_panel.verdict.chloride_clear",
	"aldehyde_reduces": "ferm2_panel.verdict.aldehyde_reduces", "aldehyde_no_reaction": "ferm2_panel.verdict.aldehyde_no_reaction",
	"phenolphthalein_red": "ferm2_panel.verdict.phenolphthalein_red", "phenolphthalein_colourless": "ferm2_panel.verdict.phenolphthalein_colourless",
}
## The tests whose result is what is seen (not a number).
const SEEN_TRIALS := ["ferric_chloride", "litmus", "chloride", "aldehyde", "alkalinity_colour"]
## The quantities a prediction may name, by bench: the target, the
## instrument its reading comes from, the unit it is stored in.
const TARGETS := {
	"pharma": ["melting", "gravity"],
	"food": ["brix", "polarisation"],
}
const TARGET_KEYS := {
	"melting": "ferm2_panel.target.melting", "gravity": "ferm2_panel.target.gravity",
	"brix": "ferm2_panel.target.brix", "polarisation": "ferm2_panel.target.polarisation",
}
const TARGET_INSTRUMENTS := {
	"melting": "pharma-melting-point-apparatus", "gravity": "pharma-hydrometer",
	"brix": "food-refractometer", "polarisation": "food-polarimeter",
}
## The keys the tables above build from their parts (so each is spelled out once
## for the text check): field headings, names of what a container was made by, ...
const DYNAMIC_KEYS := [
	"ferm2_panel.route.kolbe",
	"ferm2_panel.route.schmitt",
	"ferm2_panel.acid.hydrochloric",
	"ferm2_panel.acid.sulfuric",
	"ferm2_panel.solvent.water",
	"ferm2_panel.solvent.ethanol90",
	"ferm2_panel.gas.carbon_dioxide",
	"ferm2_panel.gas.sulphur_dioxide",
	"ferm2_panel.test.ferric_chloride",
	"ferm2_panel.test.litmus",
	"ferm2_panel.test.chloride",
	"ferm2_panel.test.aldehyde",
	"ferm2_panel.test.char_sulphide",
	"ferm2_panel.test.ignition_loss",
	"ferm2_panel.short.acidify",
	"ferm2_panel.short.recrystallise",
	"ferm2_panel.short.dry",
	"ferm2_panel.short.acetanilide",
	"ferm2_panel.short.aspirin",
	"ferm2_panel.short.drown",
	"ferm2_panel.short.ester",
	"ferm2_panel.short.ether",
	"ferm2_panel.short.chloroform",
	"ferm2_panel.short.rectify",
	"ferm2_panel.short.melt",
	"ferm2_panel.short.defecate",
	"ferm2_panel.short.carbonate",
	"ferm2_panel.short.evaporate",
	"ferm2_panel.short.filter",
	"ferm2_panel.short.sweeten_off",
	"ferm2_panel.short.revivify",
	"ferm2_panel.short.crystallise",
	"ferm2_panel.field.phenol",
	"ferm2_panel.field.phenol_kg",
	"ferm2_panel.field.naoh_kg",
	"ferm2_panel.field.route",
	"ferm2_panel.field.temperature_c",
	"ferm2_panel.field.pressure_atm",
	"ferm2_panel.field.hours",
	"ferm2_panel.field.cake",
	"ferm2_panel.field.cake_kg",
	"ferm2_panel.field.acid",
	"ferm2_panel.field.acid_kg",
	"ferm2_panel.field.water_kg",
	"ferm2_panel.field.crude",
	"ferm2_panel.field.crude_kg",
	"ferm2_panel.field.solvent",
	"ferm2_panel.field.solvent_kg",
	"ferm2_panel.field.hot_c",
	"ferm2_panel.field.cool_c",
	"ferm2_panel.field.wet",
	"ferm2_panel.field.kg",
	"ferm2_panel.field.aniline",
	"ferm2_panel.field.aniline_kg",
	"ferm2_panel.field.acetic",
	"ferm2_panel.field.acetic_kg",
	"ferm2_panel.field.open",
	"ferm2_panel.field.anhydride",
	"ferm2_panel.field.anhydride_kg",
	"ferm2_panel.field.catalyst_kg",
	"ferm2_panel.field.iron_vessel",
	"ferm2_panel.field.mix",
	"ferm2_panel.field.mix_kg",
	"ferm2_panel.field.methanol",
	"ferm2_panel.field.methanol_kg",
	"ferm2_panel.field.alcohol",
	"ferm2_panel.field.alcohol_kg",
	"ferm2_panel.field.substrate",
	"ferm2_panel.field.substrate_kg",
	"ferm2_panel.field.powder",
	"ferm2_panel.field.powder_kg",
	"ferm2_panel.field.low_c",
	"ferm2_panel.field.high_c",
	"ferm2_panel.field.sugar",
	"ferm2_panel.field.sugar_kg",
	"ferm2_panel.field.juice",
	"ferm2_panel.field.juice_kg",
	"ferm2_panel.field.lime",
	"ferm2_panel.field.lime_kg",
	"ferm2_panel.field.limed",
	"ferm2_panel.field.limed_kg",
	"ferm2_panel.field.gas",
	"ferm2_panel.field.gas_kg",
	"ferm2_panel.field.liquor",
	"ferm2_panel.field.liquor_kg",
	"ferm2_panel.field.target_brix_percent",
	"ferm2_panel.field.bed",
	"ferm2_panel.field.bed_kg",
	"ferm2_panel.field.liquor_c",
	"ferm2_panel.field.bed_c",
	"ferm2_panel.field.kiln_c",
	"ferm2_panel.field.air_kg",
	"ferm2_panel.field.water_percent",
	"ferm2_panel.field.pan_c",
	"ferm2_panel.field.wash_kg",
]
const CELSIUS_ZERO_K := 273.15

## The bench: `pharma` or `food` (set before the view enters the tree).
var mode := "pharma"
var session: RefCounted
var status: Label
var container_list: VBoxContainer
var lot_items: Array = []
var _operations_scroll: ScrollContainer
## Step kind -> field key -> control.
var fields := {}
var test_lot: OptionButton
var test_choice: OptionButton
var other_lot: OptionButton
var pour_from: OptionButton
var pour_kg: SpinBox
var pending_line: Label
var results: VBoxContainer
var claim: LineEdit
var predicted: SpinBox
var predicted_label: Label
var tolerance: SpinBox
var role: OptionButton
var study_line: Label
var study_limits: Label
var study_column: RefCounted
var target_choice: OptionButton
var records: VBoxContainer
var _working := false
var _preparing: Label
var _shown_results := ""
var _day := 0
var _pending_text := ""
var _target := ""
var _form_boxes := {}


## The prefix of the node names of this bench's controls.
func prefix() -> String:
	return "Pharma" if mode == "pharma" else "Food"


func _key() -> String:
	return mode


func keep_names() -> Array:
	var p := prefix()
	return [p + "SamplesScroll", p + "OperationsScroll", p + "NotebookScroll"]


# --- names ---------------------------------------------------------------------

## A container's name: a stock by what it is, a made one by the work that
## made it (never by what it holds), numbered 「<name> <number>」.
static func container_name(tag: String, number: Variant = null) -> String:
	var key := ""
	if STOCK_NAMES.has(tag):
		key = STOCK_NAMES[tag]
	elif tag != "received" and tag != "mixed":
		var cut := tag.rfind("_")
		var tail := tag.substr(cut + 1) if cut >= 0 else ""
		if cut >= 0 and SUFFIX_NAMES.has(tail):
			key = SUFFIX_NAMES[tail]
		else:
			key = "ferm2_panel.short." + tag
	elif tag == "mixed":
		key = "ferm2_panel.product.mixed"
	if key.is_empty(): return ""
	var kind := str(TranslationServer.translate(key))
	if number == null: return kind
	return str(TranslationServer.translate("rubber_panel.name.numbered")) % [kind, int(number)]


static func listed_name(item: Dictionary) -> String:
	return container_name(str(item.get("tag", "")), item.get("number"))


## The name of a container ID (`pf-<tag>-<number>` or a stock's), for the
## research notebook (it has only the ID).
static func id_name(id: String) -> String:
	for stocks: Array in [PHARMA_STOCK_IDS, FOOD_STOCK_IDS]:
		for entry: Array in stocks:
			if str(entry[0]) == id: return container_name(str(entry[1]))
	var parts := id.split("-")
	if parts.size() == 3 and parts[0] == "pf" and parts[2].is_valid_int():
		return container_name(parts[1], int(parts[2]))
	return ""


const PHARMA_STOCK_IDS := [["pharma-phenol", "phenol"], ["pharma-aniline", "aniline"], ["pharma-acetic-acid", "glacial_acetic_acid"], ["pharma-acetic-anhydride", "acetic_anhydride"], ["pharma-methanol", "methanol"], ["pharma-ethanol", "ethanol90"], ["pharma-acetone", "acetone"], ["pharma-bleaching-powder", "bleaching_powder"]]
const FOOD_STOCK_IDS := [["food-diffusion-juice", "diffusion_juice"], ["food-raw-sugar", "raw_sugar"], ["food-slaked-lime", "lime"], ["food-bone-black", "bone_char"], ["food-bicarbonate-crude", "bicarbonate_crude"], ["food-bicarbonate-pure", "bicarbonate_pure"]]


static func refusal_text(response: Dictionary) -> String:
	var error: Dictionary = response.get("error", {})
	var code := str(error.get("code", ""))
	if str(error.get("kind", "")) == "ferm2_lab":
		if REFUSALS.has(code): return str(TranslationServer.translate(REFUSALS[code]))
		if code.ends_with("_out_of_range") and RANGE_FIELDS.has(code.trim_suffix("_out_of_range")):
			return str(TranslationServer.translate("ferm2_panel.refusal.range")) % str(TranslationServer.translate(RANGE_FIELDS[code.trim_suffix("_out_of_range")]))
		return str(TranslationServer.translate("ferm2_panel.refusal.input"))
	return Work.ResearchJobs.refusal_text(response)


## What a look, a test or a trial shows, after the container's name.
static func seen_text(name: String, trial: String, appearance: String, code: String) -> String:
	var said := ""
	if trial in SEEN_TRIALS and VERDICTS.has(code):
		said = str(TranslationServer.translate(VERDICTS[code]))
	elif LOOKS.has(appearance):
		said = str(TranslationServer.translate(LOOKS[appearance]))
	if said.is_empty(): return ""
	return name + "　" + said


static func _fraction(value: float, digits: int = 2) -> String:
	return "%.*f" % [digits, value * 100.0]


## One reading as shown: 「<container>　<reading>」. `kind` is the test the
## reading was taken in (the black's two tests share an instrument).
static func reading_line(reading: Dictionary, kind: String = "") -> String:
	var tr_ := func(key: String) -> String: return str(TranslationServer.translate(key))
	var value := float(reading.get("value", 0.0))
	var instrument := str(reading.get("instrument", ""))
	var text := ""
	match instrument:
		"pharma-balance", "food-balance":
			text = tr_.call("ferm2_panel.reading.balance") % ("%.3f" % value)
		"pharma-thermometer", "food-thermometer":
			text = tr_.call("salt_panel.obs.temperature") % ("%.1f" % (value - CELSIUS_ZERO_K))
		"pharma-calorimeter", "food-calorimeter":
			text = tr_.call("ferm2_panel.reading.heat") % ("%.1f" % (value / 1000.0))
		"pharma-melting-point-apparatus":
			text = tr_.call("ferm2_panel.reading.melting_point") % ("%.1f" % (value - CELSIUS_ZERO_K))
		"pharma-ash-balance":
			text = tr_.call("ferm2_panel.reading.ash_residue") % _fraction(value, 3)
		"pharma-burette":
			text = tr_.call("ferm2_panel.reading.acid_titration") % ("%.2f" % (value * 1.0e6))
		"food-burette":
			text = tr_.call("ferm2_panel.reading.bicarbonate_titration") % ("%.2f" % (value * 1.0e6))
		"pharma-hydrometer":
			text = tr_.call("ferm2_panel.reading.gravity") % ("%.3f" % value)
		"food-refractometer":
			text = tr_.call("ferm2_panel.reading.brix") % _fraction(value, 2)
		"food-polarimeter":
			text = tr_.call("ferm2_panel.reading.polarisation") % _fraction(value, 2)
		"food-alkalinity-titration":
			text = tr_.call("ferm2_panel.reading.alkalinity") % _fraction(value, 3)
		"food-char-test":
			text = tr_.call("ferm2_panel.short.char_sulphide" if kind == "char_sulphide" else "ferm2_panel.short.char_activity") + "　" + tr_.call("ferm2_panel.reading.fraction") % _fraction(value, 2)
		"food-reducing-sugar-test":
			text = tr_.call("ferm2_panel.short.reducing") + "　" + tr_.call("ferm2_panel.reading.fraction") % _fraction(value, 2)
		"food-colorimeter":
			text = tr_.call("ferm2_panel.short.colour") + "　" + tr_.call("ferm2_panel.reading.fraction") % _fraction(value, 3)
		"food-ash-balance":
			text = tr_.call("ferm2_panel.short.ash") + "　" + tr_.call("ferm2_panel.reading.fraction") % _fraction(value, 3)
		"food-moisture-balance":
			text = tr_.call(("ferm2_panel.short.ignition_loss" if kind == "ignition_loss" else "ferm2_panel.short.moisture")) + "　" + tr_.call("ferm2_panel.reading.fraction") % _fraction(value, 3)
		_:
			text = View.quantity_text(reading)
	var head := id_name(str(reading.get("at", reading.get("vessel", ""))))
	return text if head.is_empty() else head + "　" + text


func _ready() -> void:
	add_theme_constant_override("separation", 8)
	session = NotebookWorkspace.ensure_pharma_food(mode)
	session.open_bench()
	_target = TARGETS[mode][0]
	var body := View.row(self)
	body.size_flags_vertical = Control.SIZE_EXPAND_FILL
	body.add_theme_constant_override("separation", 10)
	_build_samples(body)
	_build_operations(body)
	_build_notebook(body)
	status = View.label("", "DangerLabel", true)
	status.name = prefix() + "Status"
	add_child(status)
	SandboxWorkspace.changed.connect(_world_changed)
	refresh()


func _world_changed() -> void:
	if is_inside_tree() and not _working: refresh()


func _limits() -> Dictionary:
	var limits: Variant = session.get_state().get("limits")
	return limits if limits is Dictionary else {}


func _bench() -> Dictionary:
	var bench: Variant = session.get_state().get("bench")
	return bench if bench is Dictionary else {}


# --- the left column: containers ---------------------------------------------

func _build_samples(parent: Control) -> void:
	var frame := View.panel(parent, tr("ferm2_panel.samples"), 250)
	var scroll := View.scrollbox(frame)
	scroll.name = prefix() + "SamplesScroll"
	var left := View.column(scroll)
	left.add_theme_constant_override("separation", 5)
	left.add_child(View.label(tr("ferm2_panel.description." + mode), "NoteLabel", true))
	container_list = View.column(left)
	container_list.name = prefix() + "Containers"
	container_list.add_theme_constant_override("separation", 3)
	left.add_child(HSeparator.new())
	for note_key: String in _note_keys():
		left.add_child(View.label(tr(note_key), "MutedLabel", true))


func _note_keys() -> Array:
	var keys := ["ferm2_panel.note.spec", "ferm2_panel.note.no_effect"]
	if mode == "pharma": keys.append("ferm2_panel.note.vapours")
	return keys


## Every container that holds something shown, newest last.
func _lots() -> Array:
	var lots: Array = []
	for item: Dictionary in _bench().get("lots", []):
		var tag := str(item.get("tag", ""))
		var hidden := false
		for suffix: String in HIDDEN_SUFFIXES:
			if tag.ends_with(suffix): hidden = true
		if not hidden: lots.append(item)
	return lots


func _lot_text(item: Dictionary) -> String:
	return tr("ferm2_panel.lot_line") % [listed_name(item), "%.3f" % float(item.get("kg", 0.0))]


func _render_sources() -> void:
	lot_items = _lots()
	View.clear(container_list)
	for item: Dictionary in lot_items:
		var line := View.label(_lot_text(item), "MonoLabel", true)
		line.name = "%sContainer_%s" % [prefix(), str(item.id)]
		container_list.add_child(line)
	for choice: OptionButton in _lot_choices():
		_fill(choice)


func _lot_choices() -> Array:
	var choices: Array = [test_lot, other_lot, pour_from]
	for kind: String in fields:
		for key: String in fields[kind]:
			var control: Variant = fields[kind][key]
			if control is OptionButton and control.has_meta("lot"): choices.append(control)
	return choices.filter(func(c: Variant): return c != null)


func _fill(choice: OptionButton) -> void:
	var keep: Variant = View.value(choice)
	choice.clear()
	var tags: Array = choice.get_meta("tags", [])
	for item: Dictionary in lot_items:
		if tags.is_empty() or str(item.tag) in tags:
			View.add_option(choice, _lot_text(item), str(item.id))
	if keep != null: View.choose(choice, keep)
	if choice.selected < 0 and choice.item_count > 0: choice.select(0)


func _lot_mass(id: Variant) -> float:
	for item: Dictionary in lot_items:
		if str(item.id) == str(id): return float(item.get("kg", 0.0))
	return 0.0


# --- the centre column: operations ------------------------------------------

## A field of an operation: [key, type, options]. Types: lot (a container;
## options.tags limits it to those stocks), kg (options.follow names the lot
## field whose mass it takes), temperature, atm, hours, percent, choice
## (options.codes, options.keys), check.
func _op_fields(kind: String) -> Array:
	match kind:
		"carboxylate": return [["phenol", "lot", {"tags": ["phenol"]}], ["phenol_kg", "kg", {"follow": "phenol"}], ["naoh_kg", "kg", {"default": 4.0}], ["route", "choice", {"codes": ["kolbe", "schmitt"], "prefix": "ferm2_panel.route."}], ["temperature_c", "temperature", {"default": 130.0}], ["pressure_atm", "atm", {"default": 5.0}], ["hours", "hours", {"default": 6.0}]]
		"acidify": return [["cake", "lot", {}], ["cake_kg", "kg", {"follow": "cake"}], ["acid", "choice", {"codes": ["hydrochloric", "sulfuric"], "prefix": "ferm2_panel.acid."}], ["acid_kg", "kg", {"default": 3.65}], ["water_kg", "kg", {"default": 60.0}], ["temperature_c", "temperature", {"default": 15.0}]]
		"recrystallise": return [["crude", "lot", {}], ["crude_kg", "kg", {"follow": "crude"}], ["solvent", "choice", {"codes": ["water", "ethanol90"], "prefix": "ferm2_panel.solvent."}], ["solvent_kg", "kg", {"default": 250.0}], ["hot_c", "temperature", {"default": 95.0}], ["cool_c", "temperature", {"default": 5.0}], ["hours", "hours", {"default": 0.5}]]
		"dry":
			if mode == "pharma": return [["wet", "lot", {}], ["temperature_c", "temperature", {"default": 60.0}], ["hours", "hours", {"default": 12.0}]]
			return [["wet", "lot", {}], ["kg", "kg", {"follow": "wet"}], ["temperature_c", "temperature", {"default": 60.0}], ["hours", "hours", {"default": 2.0}]]
		"acetanilide": return [["aniline", "lot", {"tags": ["aniline"]}], ["aniline_kg", "kg", {"default": 9.31}], ["acetic", "lot", {"tags": ["glacial_acetic_acid"]}], ["acetic_kg", "kg", {"default": 6.6}], ["temperature_c", "temperature", {"default": 160.0}], ["hours", "hours", {"default": 12.0}], ["open", "check", {"default": true}]]
		"aspirin": return [["acid", "lot", {}], ["acid_kg", "kg", {"follow": "acid"}], ["anhydride", "lot", {"tags": ["acetic_anhydride"]}], ["anhydride_kg", "kg", {"default": 5.0}], ["catalyst_kg", "kg", {"default": 0.01}], ["iron_vessel", "check", {"default": false}], ["temperature_c", "temperature", {"default": 50.0}], ["hours", "hours", {"default": 8.0}]]
		"drown": return [["mix", "lot", {}], ["mix_kg", "kg", {"follow": "mix"}], ["water_kg", "kg", {"default": 100.0}], ["temperature_c", "temperature", {"default": 5.0}]]
		"ester": return [["acid", "lot", {}], ["acid_kg", "kg", {"follow": "acid"}], ["methanol", "lot", {"tags": ["methanol"]}], ["methanol_kg", "kg", {"default": 10.0}], ["catalyst_kg", "kg", {"default": 0.1}], ["temperature_c", "temperature", {"default": 65.0}], ["hours", "hours", {"default": 6.0}]]
		"ether": return [["alcohol", "lot", {"tags": ["ethanol90"]}], ["alcohol_kg", "kg", {"default": 10.0}], ["acid_kg", "kg", {"default": 2.0}], ["temperature_c", "temperature", {"default": 140.0}], ["hours", "hours", {"default": 5.0}]]
		"chloroform": return [["substrate", "lot", {"tags": ["ethanol90", "acetone"]}], ["substrate_kg", "kg", {"default": 2.0}], ["powder", "lot", {"tags": ["bleaching_powder"]}], ["powder_kg", "kg", {"default": 20.0}], ["water_kg", "kg", {"default": 60.0}], ["temperature_c", "temperature", {"default": 40.0}], ["hours", "hours", {"default": 8.0}]]
		"rectify": return [["crude", "lot", {}], ["crude_kg", "kg", {"follow": "crude"}], ["low_c", "temperature", {"default": 27.0}], ["high_c", "temperature", {"default": 45.0}]]
		"melt": return [["sugar", "lot", {"tags": ["raw_sugar"]}], ["sugar_kg", "kg", {"default": 40.0}], ["water_kg", "kg", {"default": 20.0}], ["temperature_c", "temperature", {"default": 80.0}]]
		"defecate": return [["juice", "lot", {}], ["juice_kg", "kg", {"follow": "juice"}], ["lime", "lot", {"tags": ["lime"]}], ["lime_kg", "kg", {"default": 1.5}], ["temperature_c", "temperature", {"default": 85.0}], ["hours", "hours", {"default": 0.3}]]
		"carbonate": return [["limed", "lot", {}], ["limed_kg", "kg", {"follow": "limed"}], ["gas", "choice", {"codes": ["carbon_dioxide", "sulphur_dioxide"], "prefix": "ferm2_panel.gas."}], ["gas_kg", "kg", {"default": 0.83}], ["temperature_c", "temperature", {"default": 85.0}], ["hours", "hours", {"default": 0.3}]]
		"evaporate": return [["liquor", "lot", {}], ["liquor_kg", "kg", {"follow": "liquor"}], ["target_brix_percent", "percent", {"default": 55.0}], ["temperature_c", "temperature", {"default": 70.0}], ["hours", "hours", {"default": 1.0}]]
		"filter": return [["liquor", "lot", {}], ["liquor_kg", "kg", {"follow": "liquor"}], ["bed", "lot", {"tags": ["bone_char"]}], ["bed_kg", "kg", {"default": 30.0}], ["liquor_c", "temperature", {"default": 80.0}], ["bed_c", "temperature", {"default": 80.0}], ["hours", "hours", {"default": 4.0}]]
		"sweeten_off": return [["bed", "lot", {}], ["bed_kg", "kg", {"follow": "bed"}], ["water_kg", "kg", {"default": 20.0}], ["temperature_c", "temperature", {"default": 90.0}]]
		"revivify": return [["bed", "lot", {}], ["bed_kg", "kg", {"follow": "bed"}], ["kiln_c", "temperature", {"default": 527.0}], ["hours", "hours", {"default": 3.0}], ["air_kg", "kg", {"default": 12.0}]]
		"crystallise": return [["liquor", "lot", {}], ["liquor_kg", "kg", {"follow": "liquor"}], ["water_percent", "percent", {"default": 10.0}], ["pan_c", "temperature", {"default": 70.0}], ["cool_c", "temperature", {"default": 40.0}], ["hours", "hours", {"default": 6.0}], ["wash_kg", "kg", {"default": 0.5}]]
	return []


func _build_operations(parent: Control) -> void:
	var frame := View.panel(parent, tr("ferm2_panel.operations"), 430)
	frame.get_parent().size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_operations_scroll = View.scrollbox(frame)
	_operations_scroll.name = prefix() + "OperationsScroll"
	var centre := View.column(_operations_scroll)
	centre.add_theme_constant_override("separation", 6)
	pending_line = View.label("", "WarningLabel", true)
	pending_line.name = prefix() + "Pending"
	pending_line.visible = false
	centre.add_child(pending_line)
	for kind: String in (PHARMA_OPS if mode == "pharma" else FOOD_OPS):
		_build_form(centre, kind)
	centre.add_child(HSeparator.new())
	_build_handling(centre)
	centre.add_child(HSeparator.new())
	results = View.column(centre)
	results.name = prefix() + "Results"
	results.add_theme_constant_override("separation", 4)


func _build_form(parent: Control, kind: String) -> void:
	var box := View.column(parent)
	box.name = "%sOp_%s" % [prefix(), kind]
	box.add_theme_constant_override("separation", 3)
	box.add_child(View.label(tr("ferm2_panel.op." + kind), "SectionTitle", true))
	_form_boxes[kind] = box
	fields[kind] = {}
	var limits := _limits()
	for spec: Array in _op_fields(kind):
		var key := str(spec[0])
		var title := tr("ferm2_panel.field." + key)
		var options: Dictionary = spec[2]
		var control: Control
		match str(spec[1]):
			"lot":
				var choice := View.option(box, title)
				choice.set_meta("lot", true)
				choice.set_meta("tags", options.get("tags", []))
				choice.item_selected.connect(_lot_chosen.bind(kind, key))
				control = choice
			"kg":
				control = View.number(box, title, 0.0, 100000.0, KG_STEP, float(options.get("default", 1.0)))
			"temperature":
				var degrees: Dictionary = limits.get("temperature_c", {"min": 0.0, "max": 300.0})
				control = View.number(box, title, float(degrees.min), 800.0 if kind == "revivify" else float(degrees.max), 0.5, float(options.get("default", 25.0)))
			"atm":
				var atm: Dictionary = limits.get("pressure_atm", {"min": 0.9, "max": 20.0})
				control = View.number(box, title, float(atm.min), float(atm.max), 0.1, float(options.get("default", 1.0)))
			"hours":
				var hours: Dictionary = limits.get("hours", {"min": 0.05, "max": 100.0})
				control = View.number(box, title, float(hours.min), float(hours.max), 0.05, float(options.get("default", 1.0)))
			"percent":
				control = View.number(box, title, 0.0, 100.0, 0.5, float(options.get("default", 10.0)))
			"choice":
				var choice := View.option(box, title)
				for code: String in options.codes:
					View.add_option(choice, tr(str(options.prefix) + code), code)
				control = choice
			"check":
				var check := CheckBox.new()
				check.text = title
				check.button_pressed = bool(options.get("default", false))
				box.add_child(check)
				control = check
		control.name = "%s%s_%s" % [prefix(), kind, key]
		fields[kind][key] = control
		control.set_meta("follow", str(options.get("follow", "")))
	var run := View.button(box, tr("ferm2_panel.run"), _run_op.bind(kind))
	run.name = "%sRun_%s" % [prefix(), kind]
	box.add_child(HSeparator.new())


## A container was chosen: the quantity that takes its whole mass follows it.
func _lot_chosen(_index: int, kind: String, lot_key: String) -> void:
	fields[kind][lot_key].set_meta("followed", str(View.value(fields[kind][lot_key])))
	_follow_lots(kind, lot_key)


func _follow_lots(kind: String, lot_key: String) -> void:
	var lot_control: OptionButton = fields[kind][lot_key]
	for key: String in fields[kind]:
		var control: Control = fields[kind][key]
		if control is SpinBox and str(control.get_meta("follow", "")) == lot_key:
			var mass := _lot_mass(View.value(lot_control))
			# A hair under, so that the balance's own error cannot ask for more than is there.
			control.value = minf(control.max_value, floorf(mass * 1000.0 * 0.999) / 1000.0)


func _build_handling(parent: Control) -> void:
	parent.add_child(View.label(tr("ferm2_panel.pour.title"), "SectionTitle", true))
	pour_from = View.option(parent, tr("ferm2_panel.pour.from"))
	pour_from.name = prefix() + "PourFrom"
	pour_kg = View.number(parent, tr("ferm2_panel.pour.kg"), 0.0, 5000.0, KG_STEP, 1.0)
	pour_kg.name = prefix() + "PourKg"
	View.button(parent, tr("rubber_panel.op.pour"), _run_pour).name = prefix() + "RunPour"
	parent.add_child(HSeparator.new())
	parent.add_child(View.label(tr("ferm2_panel.tests.title"), "SectionTitle", true))
	test_lot = View.option(parent, tr("ferm2_panel.tests.lot"))
	test_lot.name = prefix() + "TestLot"
	test_choice = View.option(parent, tr("ferm2_panel.tests.which"))
	test_choice.name = prefix() + "TestChoice"
	for code: String in (PHARMA_TESTS if mode == "pharma" else FOOD_TESTS):
		View.add_option(test_choice, tr("ferm2_panel.test." + code), code)
	View.button(parent, tr("ferm2_panel.tests.run"), _run_test).name = prefix() + "RunTest"
	parent.add_child(HSeparator.new())
	other_lot = View.option(parent, tr("ferm2_panel.tests.lot"))
	other_lot.name = prefix() + "OtherLot"
	var line := View.row(parent)
	View.button(line, tr("organic_panel.weigh"), _run_weigh).name = prefix() + "RunWeigh"
	View.button(line, tr("ferm2_panel.look"), _run_look).name = prefix() + "RunLook"
	for choice: OptionButton in [pour_from, test_lot, test_choice, other_lot]:
		choice.clip_text = true
		choice.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS


func _value(control: Control) -> Variant:
	if control is OptionButton: return View.value(control)
	if control is CheckBox: return control.button_pressed
	return (control as SpinBox).value


## The step of `kind` as the session reads it.
func step_of(kind: String) -> Dictionary:
	var step := {"kind": kind}
	for key: String in fields[kind]:
		step[key] = _value(fields[kind][key])
	return step


func _run_op(kind: String) -> Dictionary:
	return _request([step_of(kind)], _action(kind))


func _run_pour() -> Dictionary:
	return _request([{"kind": "pour", "from": str(View.value(pour_from)), "kg": pour_kg.value}], mode + "_pour")


func _run_test() -> Dictionary:
	return _request([{"kind": "test", "lot": str(View.value(test_lot)), "test": str(View.value(test_choice))}], mode + "_test")


func _run_weigh() -> Dictionary:
	return _request([{"kind": "weigh", "lot": str(View.value(other_lot))}], mode + "_weigh")


func _run_look() -> Dictionary:
	return _request([{"kind": "observe", "lot": str(View.value(other_lot))}], mode + "_observe")


func _action(kind: String) -> String:
	return "%s_%s" % [mode, kind]


# --- research work -------------------------------------------------------------

func _request(steps: Array, action: String) -> Dictionary:
	var text := JSON.stringify(steps)
	if not Work.active():
		var worked: Dictionary = session.work_now(text)
		if worked.get("ok", false):
			worked = session.restore_json(str(worked.stages.back()), NotebookWorkspace.notebook)
		_worked(worked)
		return worked
	if SandboxWorkspace.background_compute:
		var begun := Work.start_request(session, _key(), "steps", [text], action, 1, func(response: Dictionary) -> void:
			_working = false
			if is_instance_valid(_preparing): _preparing.queue_free()
			_preparing = null
			if not is_inside_tree(): return
			Work.lock(self, false, keep_names())
			_worked(response))
		if begun.get("ok", false):
			_working = true
			Work.lock(self, true, keep_names())
			_preparing = Work.ResearchJobs.preparing_label(pending_line)
		else:
			status.text = refusal_text(begun)
		return begun
	var worked: Dictionary = session.work_now(text)
	if not worked.get("ok", false):
		_worked(worked)
		return worked
	var requested := SandboxWorkspace.research_request_panel(_key(), str(worked.before), worked.stages, action)
	if not requested.get("ok", false):
		requested["error"] = requested.get("error", {})
		requested.error["message"] = Work.ResearchJobs.refusal_text(requested)
	_worked(requested)
	return requested


func _worked(response: Dictionary) -> void:
	if response.get("ok", false):
		status.text = ""
		refresh()
	else:
		refresh()
		status.text = refusal_text(response)


# --- the notebook --------------------------------------------------------------

func _build_notebook(parent: Control) -> void:
	var frame := View.panel(parent, tr("recovery_panel.ready.label_10"), 300)
	var scroll := View.scrollbox(frame)
	scroll.name = prefix() + "NotebookScroll"
	var right := View.column(scroll)
	right.add_theme_constant_override("separation", 5)
	study_column = StudyColumn.new(_study_spec())
	study_column.build(right)
	_alias_study_column()
	# Which reading the prediction names.
	target_choice = OptionButton.new()
	target_choice.name = prefix() + "PredictTarget"
	target_choice.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	target_choice.custom_minimum_size = Vector2(100, 28)
	right.add_child(target_choice)
	for target: String in TARGETS[mode]:
		View.add_option(target_choice, tr(TARGET_KEYS[target]), target)
	target_choice.item_selected.connect(func(_i: int): select_target(str(View.value(target_choice))))
	right.move_child(target_choice, study_column.predicted_label.get_index())
	right.add_child(HSeparator.new())
	records = View.column(right)
	records.name = prefix() + "Records"
	records.add_theme_constant_override("separation", 6)


## The number a prediction of `target` is entered in. The melting point is
## entered in °C and stored in kelvin; the others as the reading is.
static func number_spec(target: String) -> Dictionary:
	match target:
		"melting":
			return {"spin": {"min": 0.0, "max": 400.0, "step": 0.1, "suffix": "", "value": 157.0},
				"tolerance": {"min": 0.1, "max": 20.0, "step": 0.1, "suffix": "", "value": 1.0},
				"label": func(v: float): return str(TranslationServer.translate("ferm2_panel.predict.melting")) % ("%.1f" % v),
				"statement": func(v: float): return SavedText.ferm2_prediction_melting(v),
				"unit": func(): return "Kelvin", "scale": func(): return 1.0, "offset": func(): return CELSIUS_ZERO_K}
		"gravity":
			return {"spin": {"min": 0.5, "max": 2.5, "step": 0.001, "suffix": "", "value": 0.714},
				"tolerance": {"min": 0.001, "max": 0.1, "step": 0.001, "suffix": "", "value": 0.005},
				"label": func(v: float): return str(TranslationServer.translate("ferm2_panel.predict.gravity")) % ("%.3f" % v),
				"statement": func(v: float): return SavedText.ferm2_prediction_gravity(v),
				"unit": func(): return "SpecificGravity", "scale": func(): return 1.0}
		"brix":
			return {"spin": {"min": 0.0, "max": 100.0, "step": 0.1, "suffix": "", "value": 55.0},
				"tolerance": {"min": 0.1, "max": 10.0, "step": 0.1, "suffix": "", "value": 1.0},
				"label": func(v: float): return str(TranslationServer.translate("ferm2_panel.predict.brix")) % ("%.1f" % v),
				"statement": func(v: float): return SavedText.ferm2_prediction_brix(v),
				"unit": func(): return "Fraction", "scale": func(): return 0.01}
	return {"spin": {"min": 0.0, "max": 100.0, "step": 0.1, "suffix": "", "value": 99.0},
		"tolerance": {"min": 0.1, "max": 10.0, "step": 0.1, "suffix": "", "value": 1.0},
		"label": func(v: float): return str(TranslationServer.translate("ferm2_panel.predict.polarisation")) % ("%.1f" % v),
		"statement": func(v: float): return SavedText.ferm2_prediction_polarisation(v),
		"unit": func(): return "Fraction", "scale": func(): return 0.01}


func select_target(target: String) -> void:
	if target not in TARGETS[mode]: return
	_target = target
	View.choose(target_choice, target)
	study_column.spec["number"] = number_spec(target)
	StudyColumn.configure(study_column.predicted, study_column.spec.number.spin)
	StudyColumn.configure(study_column.tolerance, study_column.spec.number.tolerance)
	study_column.render()


## What the shared research column needs of this screen (NOTE2d).
func _study_spec() -> Dictionary:
	var p := prefix()
	return {
		"names": {"claim": p + "Claim", "add": p + "AddClaim", "predicted": p + "Predicted", "tolerance": p + "Tolerance", "predict": p + "Predict", "role": p + "EvidenceRole", "link": p + "Evidence", "stage": p + "Stage", "limits": p + "Limits"},
		"claim_id": _claim_id,
		"set_claim": func(id: int): session.set_claim(id),
		"result": _notebook_result,
		"own": record_is_own,
		"source": evidence_source,
		"line": func(measured: Dictionary): return reading_line(measured, ""),
		"number": number_spec(TARGETS[mode][0]),
	}


func _alias_study_column() -> void:
	claim = study_column.claim
	role = study_column.role
	study_line = study_column.study_line
	study_limits = study_column.study_limits
	predicted_label = study_column.predicted_label
	predicted = study_column.predicted
	tolerance = study_column.tolerance


func create_claim() -> Dictionary:
	return study_column.create_claim()


func predict() -> Dictionary:
	return study_column.predict()


func link_evidence() -> Dictionary:
	return study_column.link_evidence()


func _claim_id() -> int:
	var id: Variant = session.get_state().get("claim")
	return int(id) if id != null else 0


func _notebook_result(response: Dictionary) -> Dictionary:
	status.text = "" if response.get("ok", false) else str(response.get("error", {}).get("message", ""))
	refresh()
	return response


## A record of this bench: one of its operations.
func record_is_own(record: Dictionary) -> bool:
	var suffix := "Pharma" if mode == "pharma" else "Food"
	for step: Dictionary in record.get("steps", []):
		var operation: Variant = step.get("operation")
		if operation is Dictionary and not operation.is_empty() and str(operation.keys()[0]).ends_with(suffix):
			return true
	return false


## The newest record's reading of the quantity the prediction names.
func evidence_source() -> Dictionary:
	if NotebookWorkspace.notebook == null: return {}
	var wanted: String = TARGET_INSTRUMENTS[_target]
	var listed: Array = NotebookWorkspace.notebook.get_state().get("records", [])
	for index in range(listed.size() - 1, -1, -1):
		var record: Dictionary = listed[index]
		if not record_is_own(record): continue
		for step_index in range(record.steps.size() - 1, -1, -1):
			var step: Dictionary = record.steps[step_index]
			var measured: Array = step.report.get("measurements", [])
			for datum in measured.size():
				if str(measured[datum].get("instrument", "")) == wanted:
					return {"source": {"record": record.metadata.id, "step": step_index, "datum": {"Measurement": datum}}, "rationale": SavedText.FERM2_TEST}
	return {}


func _record_dates() -> Dictionary:
	return SandboxWorkspace.session.research_record_dates() if SandboxWorkspace.active and SandboxWorkspace.session != null and SandboxWorkspace.session.has_method("research_record_dates") else {}


func _own_records() -> Array:
	if NotebookWorkspace.notebook == null: return []
	return NotebookWorkspace.notebook.get_state().get("records", []).filter(record_is_own)


func _render_records() -> void:
	View.clear(records)
	var notebook: RefCounted = NotebookWorkspace.notebook
	if notebook == null: return
	var dates := _record_dates()
	var shown := 0
	var listed: Array = notebook.get_state().get("records", [])
	for index in range(listed.size() - 1, -1, -1):
		var record: Dictionary = listed[index]
		if not record_is_own(record): continue
		var box := View.column(records)
		box.add_theme_constant_override("separation", 2)
		var id := int(record.metadata.id)
		box.add_child(View.label("#%d  %s" % [id, SavedText.display(record.metadata.get("method", ""))], "NoteLabel", true))
		var span: Variant = dates.get("records", {}).get(str(id))
		if span is Dictionary:
			box.add_child(View.label(tr("research_work.notebook.dates") % [int(span.started_day), int(span.completed_day)], "MutedLabel"))
		for step: Dictionary in record.steps:
			var op_line := View.operation_text(step.operation)
			if not op_line.is_empty(): box.add_child(View.label(op_line, "MutedLabel", true))
			for reading: Dictionary in step.report.get("measurements", []):
				box.add_child(View.label(reading_line(reading, ""), "MonoLabel", true))
			for seen: Dictionary in step.report.get("observations", []):
				var line := View.observation_text(seen.kind, str(seen.vessel))
				if not line.is_empty(): box.add_child(View.label(line, "NoteLabel", true))
		shown += 1
		if shown >= 6: break
	study_column.render()


# --- the bench and the results -----------------------------------------------

func refresh() -> void:
	if session == null or status == null: return
	if SandboxWorkspace.active: _day = int(SandboxWorkspace.state().get("day", 0))
	var job := Work.pending(_key())
	Work.lock(self, not job.is_empty() or _working, keep_names())
	pending_line.text = Work.pending_text(job) if not job.is_empty() else ""
	pending_line.visible = not pending_line.text.is_empty()
	if not job.is_empty(): status.text = pending_line.text
	elif status.text == _pending_text: status.text = ""
	_pending_text = pending_line.text
	_render_sources()
	for kind: String in fields:
		for key: String in fields[kind]:
			var control: Control = fields[kind][key]
			if control is OptionButton and control.has_meta("lot") and not str(control.get_meta("follow", "")).is_empty(): pass
	_apply_follow()
	var bench := _bench()
	_render_results(bench)
	var snapshot := JSON.stringify(bench.get("batches"))
	if snapshot != _shown_results and not _shown_results.is_empty():
		_scroll_to_results.call_deferred()
	_shown_results = snapshot
	_render_records()


## The quantities that take a whole container's mass follow the container
## chosen, but only until the player has typed their own number.
func _apply_follow() -> void:
	for kind: String in fields:
		for key: String in fields[kind]:
			var control: Control = fields[kind][key]
			if control is OptionButton and control.has_meta("lot"):
				var chosen := str(View.value(control))
				if str(control.get_meta("followed", "")) != chosen:
					control.set_meta("followed", chosen)
					_follow_lots(kind, key)


func _scroll_to_results() -> void:
	for _i in range(2):
		if not is_inside_tree(): return
		await get_tree().process_frame
	if is_instance_valid(_operations_scroll) and is_instance_valid(results):
		_operations_scroll.scroll_vertical = maxi(0, int(results.position.y) - 8)


func _line(parent: Control, text: String, variation: String, node_name: String) -> void:
	if text.is_empty(): return
	var label := View.label(text, variation, true)
	label.name = node_name
	parent.add_child(label)


## 「温度 %d ℃」 and the other conditions a step carries, after its quantity.
static func conditions_text(set_to: Dictionary) -> String:
	var parts: Array[String] = []
	var t := func(key: String) -> String: return str(TranslationServer.translate(key))
	if set_to.has("kg"): parts.append(t.call("ferm2_panel.set.kg") % ("%.2f" % float(set_to.kg)))
	if set_to.has("temperature_c"): parts.append(t.call("salt_panel.input.temperature") % int(round(float(set_to.temperature_c))))
	if set_to.has("pressure_atm"): parts.append(t.call("ferm2_panel.set.pressure") % ("%.1f" % float(set_to.pressure_atm)))
	if set_to.has("hours"): parts.append(t.call("ferm2_panel.set.hours") % ("%.2f" % float(set_to.hours)))
	if set_to.has("route"): parts.append(t.call("ferm2_panel.route." + str(set_to.route)))
	if set_to.has("acid"): parts.append(t.call("ferm2_panel.acid." + str(set_to.acid)))
	if set_to.has("solvent"): parts.append(t.call("ferm2_panel.solvent." + str(set_to.solvent)))
	if set_to.has("gas"): parts.append(t.call("ferm2_panel.gas." + str(set_to.gas)))
	return "　".join(PackedStringArray(parts))


## One step of a work: what was done (with its conditions), what was read
## and what was seen.
func _render_entry(group: Control, entry: Dictionary, prefix_name: String) -> void:
	var kind := str(entry.get("kind", ""))
	var name_key := ""
	if kind == "pour": name_key = "rubber_panel.op.pour"
	elif kind == "weigh": name_key = "organic_panel.weigh"
	elif kind == "observe": name_key = "ferm2_panel.look"
	elif kind in PHARMA_TESTS or kind in FOOD_TESTS: name_key = "ferm2_panel.test." + kind
	else: name_key = "ferm2_panel.op." + kind
	var op := tr(name_key)
	var set_to: Variant = entry.get("set")
	if set_to is Dictionary:
		var conditions := conditions_text(set_to)
		if not conditions.is_empty(): op += "　" + conditions
	_line(group, op, "MutedLabel", prefix_name + "Op")
	var number := 0
	for reading: Dictionary in entry.get("readings", []):
		number += 1
		var instrument := str(reading.get("instrument", ""))
		_line(group, reading_line(reading, kind), "MonoLabel", "%sReading_%d_%s" % [prefix_name, number, instrument.replace("-", "_")])
	number = 0
	for seen: Dictionary in entry.get("seen", []):
		number += 1
		var vessel: Dictionary = seen.get("vessel", {})
		var name := container_name(str(vessel.get("tag", "")), vessel.get("number"))
		var trial := str(seen.get("trial", ""))
		if kind == "alkalinity": trial = "alkalinity_colour"
		_line(group, seen_text(name, trial if trial in SEEN_TRIALS else "", str(seen.get("appearance", "")), str(seen.get("code", ""))), "", "%sSeen_%d" % [prefix_name, number])


func _batch_heading(batch: Dictionary, own: Array, dates: Dictionary) -> String:
	var action := str(batch.get("action", ""))
	var work_name := tr("research_work.job.panel_name") % [tr("ferm2_panel.title." + mode), SavedText.action_name(action)]
	var day := _day
	var index := int(batch.get("batch_index", -1))
	var count := int(batch.get("batch_count", 0))
	if index >= 0 and count > 0 and own.size() >= count:
		var record: Dictionary = own[own.size() - count + index]
		var span: Variant = dates.get("records", {}).get(str(int(record.metadata.id)))
		if span is Dictionary: day = int(span.completed_day)
	return tr("elec_panel.result_group") % [work_name, day]


func _render_results(bench: Dictionary) -> void:
	View.clear(results)
	var batches: Array = bench.get("batches", [])
	if batches.is_empty(): return
	var own := _own_records()
	var dates := _record_dates()
	for index in mini(SHOWN_BATCHES, batches.size()):
		if index > 0: results.add_child(HSeparator.new())
		var group := View.column(results)
		group.name = "%sBatch_%d" % [prefix(), index]
		group.add_theme_constant_override("separation", 2)
		_line(group, _batch_heading(batches[index], own, dates), "NoteLabel", "%sBatchHeading_%d" % [prefix(), index])
		var number := 0
		for entry: Dictionary in batches[index].get("steps", []):
			number += 1
			_render_entry(group, entry, "%s%d_%d_" % [prefix(), index, number])


func _exit_tree() -> void:
	pass
