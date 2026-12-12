extends VBoxContainer
## HP1e-3 (docs/design/hp1e-nitric.md 「HP1e-3」): the 「硝酸」 tab of the acid
## and fertilizer screen. Three columns — materials and containers (left);
## the nitre retort, ammonia oxidation, the absorption and soda towers, venting,
## pouring and the analyses, the draft queue and the results grouped by work
## (centre); the research notebook (right). The native NitricSession owns the
## bench and returns only readings, values worked out from them and what is
## seen; this script renders its state and drafts. Its research work,
## estimates and locks use the key "nitric".

const KEY := "nitric"
const View = preload("res://scripts/research_notebook.gd")
const StudyColumn = preload("res://scripts/study_column.gd")
const Work = preload("res://scripts/research_panel_work.gd")
const SavedText = preload("res://scripts/saved_text.gd")
const Metallurgy = preload("res://scripts/metallurgy_panel.gd")
const Readings = preload("res://scripts/elec_panel.gd")
const Bar = preload("res://scripts/sandbox_bar.gd")

const KEEP := ["NitricSamplesScroll", "NitricOperationsScroll", "NitricNotebookScroll"]
const STOCK_ORDER := ["nitre", "sulfuric", "water", "soda_ash", "ammonia"]
const NAMES := {
	"nitre": "nitric_panel.name.nitre",
	"sulfuric": "nitric_panel.name.sulfuric",
	"water": "nitric_panel.name.water",
	"soda_ash": "nitric_panel.name.soda_ash",
	"ammonia": "nitric_panel.name.ammonia",
	"distillate": "nitric_panel.name.distillate",
	"cake": "nitric_panel.name.cake",
	"fumes": "nitric_panel.name.fumes",
	"oxgas": "nitric_panel.name.oxgas",
	"condensate": "nitric_panel.name.condensate",
	"toweracid": "nitric_panel.name.toweracid",
	"tail": "nitric_panel.name.tail",
	"liquor": "nitric_panel.name.liquor",
	"washed": "nitric_panel.name.washed",
}
const STOCK_IDS := {
	"nitric-dried-soda-nitre": "nitre",
	"nitric-sulfuric-acid": "sulfuric",
	"nitric-water": "water",
	"nitric-soda-ash": "soda_ash",
	"nitric-ammonia": "ammonia",
}
## Names by ledger material, for a lot of no known kind.
const MATERIAL_NAMES := {
	"material.nitric_acid": "nitric_panel.material.nitric_acid",
	"material.dried_soda_nitre": "nitric_panel.material.dried_soda_nitre",
	"material.nitre_cake": "nitric_panel.material.nitre_cake",
	"material.platinum_gauze": "nitric_panel.material.platinum_gauze",
	"material.nitrite_nitrate_liquor": "nitric_panel.material.nitrite_nitrate_liquor",
	"substance.sodium_nitrite": "nitric_panel.material.sodium_nitrite",
}
## Draft step kinds (also the result entries' kinds) -> [work action key, name].
const STEPS := {
	"retort": ["nitric_retort", "nitric_panel.op.retort"],
	"oxidize": ["nitric_oxidize", "nitric_panel.op.oxidize"],
	"absorb": ["nitric_absorb", "nitric_panel.op.absorb"],
	"soda": ["nitric_soda", "nitric_panel.op.soda"],
	"titrate": ["nitric_titrate", "nitric_panel.op.titrate"],
	"hydrometer": ["nitric_hydrometer", "nitric_panel.op.hydrometer"],
	"pour": ["nitric_pour", "nitric_panel.op.pour"],
	"vent": ["nitric_vent", "nitric_panel.op.vent"],
	"weigh": ["nitric_weigh", "nitric_panel.op.weigh"],
	"observe": ["nitric_observe", "nitric_panel.op.observe"],
}
## The first of these among the draft's steps names the work (the session
## does the same).
const MAIN_STEPS := ["oxidize", "retort", "absorb", "soda", "titrate", "hydrometer"]
const REFUSALS := {
	"input": "nitric_panel.refusal.input",
	"temperature_range": "nitric_panel.refusal.temperature_range",
	"composition_range": "nitric_panel.refusal.composition_range",
	"explosive_mixture": "nitric_panel.refusal.explosive_mixture",
	"oxygen_short": "nitric_panel.refusal.oxygen_short",
	"towers_range": "nitric_panel.refusal.towers_range",
	"acid_too_strong": "nitric_panel.refusal.acid_too_strong",
	"no_nitrogen_oxides": "nitric_panel.refusal.no_nitrogen_oxides",
	"soda_short": "nitric_panel.refusal.soda_short",
	"unsolved": "nitric_panel.refusal.unsolved",
	"occupied": "nitric_panel.refusal.occupied",
	"short": "nitric_panel.refusal.short",
	"charge_too_large": "nitric_panel.refusal.charge_too_large",
	"wrong_stock": "nitric_panel.refusal.wrong_stock",
	"not_titratable": "nitric_panel.refusal.not_titratable",
	"sample_measure": "nitric_panel.refusal.sample_measure",
	"not_nitric_acid": "nitric_panel.refusal.not_nitric_acid",
	"sample_too_small": "nitric_panel.refusal.sample_too_small",
}
## Where a reading was taken (the head of its line).
const PLACES := {
	"nitric-retort-pot": "nitric_panel.place.retort_pot",
	"nitric-gauze": "nitric_panel.place.gauze",
	"nitric-water-jacket": "nitric_panel.place.water_jacket",
	"nitric-sample": "nitric_panel.place.sample",
	"nitric-alkali-burette": "nitric_panel.place.alkali_burette",
	"nitric-hydrometer-jar": "nitric_panel.place.hydrometer_jar",
}
const INSTRUMENTS := {
	"nitric-balance": "nitric_panel.instrument.balance",
	"nitric-burette": "nitric_panel.instrument.burette",
	"nitric-hydrometer": "nitric_panel.instrument.hydrometer",
	"nitric-thermometer": "nitric_panel.instrument.thermometer",
}
## The values worked out from readings.
const DERIVED := {
	"nitric-acid-fraction": "nitric_panel.value.acid",
	"nitric-free-acid-fraction": "nitric_panel.value.free_acid",
	"nitric-density-fraction": "nitric_panel.value.density",
}
const SEEN := {
	"gas_brown": "nitric_panel.seen.gas_brown",
	"gas_colourless": "nitric_panel.seen.gas_colourless",
	"acid_fumes": "nitric_panel.seen.acid_fumes",
	"acid_no_fumes": "nitric_panel.seen.acid_no_fumes",
	"solid": "nitric_panel.seen.solid",
	"liquid": "nitric_panel.seen.liquid",
}
## The kinds of containers each operation takes, and the newest containers a
## choice can take when the step runs (also ones the same work makes first).
const GAS_TAGS := ["fumes", "oxgas", "tail", "washed"]
const ACID_TAGS := ["distillate", "toweracid"]
const TITRATABLE_TAGS := ["distillate", "toweracid", "cake", "sulfuric"]
const AUTOS := {
	"absorb": ["oxgas", "fumes"],
	"soda": ["tail", "fumes"],
	"vent": ["washed", "tail", "fumes"],
	"titrate": ["distillate", "toweracid", "cake"],
	"hydrometer": ["distillate", "toweracid"],
}
## The notes under the results.
const NOTES := ["nitric_panel.note.retort", "nitric_panel.note.gauze", "nitric_panel.note.ict"]
const SHOWN_BATCHES := 3

var session: RefCounted
var status: Label
# Left: materials and containers
var source_choice: OptionButton
var source_items: Array = []
var container_list: VBoxContainer
var weigh_button: Button
# Centre
var _operations_scroll: ScrollContainer
var choices := {}
var retort_nitre_g: SpinBox
var retort_acid_g: SpinBox
var pot_c: SpinBox
var condenser_c: SpinBox
var ammonia_mol: SpinBox
var ammonia_percent: SpinBox
var preheat_c: SpinBox
var electric: CheckBox
## HP1e-3.1: the electric gauze's temperature (shown with 「網を電気で温める」)
## and the cooling after the gauze.
var gauze_c: SpinBox
var cooling_c: SpinBox
var absorbent_g: SpinBox
var absorbent_row: Control
var secondary_air_mol: SpinBox
var towers: SpinBox
var tower_water_c: SpinBox
var soda_ash_g: SpinBox
var soda_water_g: SpinBox
var soda_water_c: SpinBox
var titrate_g: SpinBox
var hydrometer_c: SpinBox
var titrate_blank: CheckBox
var draft: Array = []
var draft_rows: VBoxContainer
var draft_estimate: Label
var pending_line: Label
var results: VBoxContainer
# Right: research notebook
var claim: LineEdit
var predicted: SpinBox
var predicted_label: Label
var tolerance: SpinBox
var role: OptionButton
var study_line: Label
var study_limits: Label
var study_column: RefCounted
var records: VBoxContainer

var _working := false
var _preparing: Label
var _shown_results := ""
var _estimated := {}
var _estimating := {}
var _day := 0
var _pending_text := ""


## A container's name: its kind, numbered when it was made on the bench.
static func container_name(tag: String, number: Variant = null, material: Variant = null) -> String:
	var key := str(NAMES.get(tag, ""))
	if key.is_empty(): key = str(MATERIAL_NAMES.get(str(material), ""))
	var kind := str(TranslationServer.translate(key)) if not key.is_empty() else tag
	if not kind.contains("%d"): return kind
	if number == null: return kind.replace("%d", "").strip_edges()
	return kind % int(number)


## The name of a container ID `nitric-<tag>-<step>-<number>`, of a stock or of
## a reading place (the notebook has only the ID); empty for any other ID.
static func id_name(id: String) -> String:
	if PLACES.has(id): return str(TranslationServer.translate(PLACES[id]))
	if STOCK_IDS.has(id): return container_name(STOCK_IDS[id])
	var parts := id.split("-")
	if parts.size() == 4 and parts[0] == "nitric" and NAMES.has(parts[1]) and parts[3].is_valid_int():
		return container_name(parts[1], int(parts[3]))
	return ""


static func instrument_name(instrument: String) -> String:
	return str(TranslationServer.translate(INSTRUMENTS[instrument])) if INSTRUMENTS.has(instrument) else ""


static func seen_text(name: String, seen: Variant) -> String:
	var code := ""
	if seen is Dictionary and seen.has("Gas"):
		code = "gas_brown" if bool(seen.Gas.get("brown", false)) else "gas_colourless"
	elif seen is Dictionary and seen.has("Acid"):
		code = "acid_fumes" if bool(seen.Acid.get("fumes", false)) else "acid_no_fumes"
	elif str(seen) == "Solid":
		code = "solid"
	elif str(seen) == "Liquid":
		code = "liquid"
	if not SEEN.has(code): return ""
	return name + "　" + str(TranslationServer.translate(SEEN[code]))


static func refusal_text(response: Dictionary) -> String:
	var error: Dictionary = response.get("error", {})
	var code := str(error.get("code", ""))
	if str(error.get("kind", "")) == "nitric" and REFUSALS.has(code):
		return str(TranslationServer.translate(REFUSALS[code]))
	return Work.ResearchJobs.refusal_text(response)


## A value and its uncertainty; a blank's noise below zero that rounds to
## zero is shown without the minus.
static func _measured(reading: Dictionary, scale: float, decimals: int) -> String:
	var shown: String = Readings._measure_text(reading, scale, decimals)
	if shown.begins_with("-") and float(shown.get_slice(" ", 0)) == 0.0:
		return shown.substr(1)
	return shown


## One reading as shown: 「<place or container>　<instrument> value unit」, or a
## value worked out from readings.
static func reading_line(reading: Dictionary, at: String, container: Variant) -> String:
	var instrument := str(reading.get("instrument", ""))
	var head := id_name(at)
	if head.is_empty() and container is Dictionary:
		head = container_name(str(container.get("tag", "")), container.get("number"))
	var text := ""
	if DERIVED.has(instrument):
		text = str(TranslationServer.translate(DERIVED[instrument])) % _measured(reading, 100.0, 2)
	else:
		match instrument:
			"nitric-balance":
				text = str(TranslationServer.translate("elec_panel.reading.balance")) % _measured(reading, 1000.0, 2)
			"nitric-burette":
				text = str(TranslationServer.translate("soap_panel.reading.burette")) % _measured(reading, 1.0e6, 2)
			"nitric-thermometer":
				text = str(TranslationServer.translate("salt_panel.obs.temperature")) % Readings._temp_text(reading)
			"nitric-hydrometer":
				text = instrument_name(instrument) + " " + _measured(reading, 1.0, 1) + " kg/m³"
			_:
				text = View.quantity_text(reading)
	return text if head.is_empty() else head + "　" + text


func _ready() -> void:
	session = NotebookWorkspace.ensure_nitric()
	session.open_bench()
	add_theme_constant_override("separation", 6)
	var body := View.row(self)
	body.name = "NitricColumns"
	body.size_flags_vertical = Control.SIZE_EXPAND_FILL
	body.add_theme_constant_override("separation", 10)
	_build_samples(body)
	_build_operations(body)
	_build_notebook(body)
	status = View.label("", "DangerLabel", true)
	status.name = "NitricStatus"
	add_child(status)
	# The acid and fertilizer screen refreshes this tab with itself.
	refresh()


# --- layout -------------------------------------------------------------------

func _dropdown(parent: Control, node_name: String) -> OptionButton:
	var control := OptionButton.new()
	control.name = node_name
	control.fit_to_longest_item = false
	control.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	control.clip_text = true
	control.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	control.custom_minimum_size = Vector2(100, 24)
	control.item_selected.connect(func(_i: int):
		control.tooltip_text = control.get_item_text(control.selected) if control.selected >= 0 else ""
		_selection_changed())
	parent.add_child(control)
	return control


func _spin(parent: Control, node_name: String, minimum: float, maximum: float, step_val: float, initial: float) -> SpinBox:
	var control := SpinBox.new()
	control.name = node_name
	control.min_value = minimum
	control.max_value = maximum
	control.step = step_val
	control.value = initial
	control.custom_minimum_size = Vector2(96, 26)
	parent.add_child(control)
	return control


## A dropdown under a name heading.
func _named_choice(parent: Control, heading: String, node_name: String) -> OptionButton:
	var line := View.row(parent)
	line.add_theme_constant_override("separation", 6)
	var text := View.label(heading, "NoteLabel")
	text.name = node_name + "Label"
	line.add_child(text)
	return _dropdown(line, node_name)


## A line whose label is `text` of the spin box's value.
func _value_row(parent: Control, text: Callable, minimum: float, maximum: float, step_val: float, initial: float, node_name: String) -> SpinBox:
	var line := View.row(parent)
	line.add_theme_constant_override("separation", 6)
	var label := View.label("", "NoteLabel", true)
	label.name = node_name + "Label"
	label.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	line.add_child(label)
	var control := _spin(line, node_name, minimum, maximum, step_val, initial)
	var render := func(v: float):
		label.text = str(text.call(v))
		if draft_estimate != null and not draft.is_empty(): _refresh_estimates()
	control.value_changed.connect(render)
	render.call(initial)
	return control


## The catalog text filled with the value (whole number for %d).
func _filled(key: String) -> Callable:
	return func(v: float): return number_text(key, v)


static func number_text(key: String, value: float) -> String:
	var template := str(TranslationServer.translate(key))
	return template % (int(round(value)) if template.contains("%d") else Metallurgy._number_text(value))


## 「<name> %s g」 as the acid and fertilizer screen's charges.
static func grams_text(tag: String, grams: float) -> String:
	return "%s %s g" % [container_name(tag), Metallurgy._number_text(grams)]


## 「<name>　量 %s mol」.
static func amount_text(name: String, mol: float) -> String:
	return name + "　" + number_text("hp_panel.input.amount", mol)


func _operation(parent: Control, key: String) -> VBoxContainer:
	if parent.get_child_count() > 0: parent.add_child(HSeparator.new())
	var box := View.column(parent)
	box.add_theme_constant_override("separation", 4)
	box.add_child(View.label(tr(STEPS[key][1]), "SectionTitle"))
	return box


func _action_button(parent: Control, key: String, node_name: String, action: Callable) -> Button:
	var button := View.button(parent, tr(STEPS[key][1]), action)
	button.name = node_name
	return button


func _build_samples(parent: Control) -> void:
	var frame := View.panel(parent, tr("ceramics_panel.column.samples"), 346)
	var scroll := View.scrollbox(frame)
	scroll.name = "NitricSamplesScroll"
	var left := View.column(scroll)
	left.add_theme_constant_override("separation", 5)
	source_choice = _dropdown(left, "NitricSources")
	var row := View.row(left)
	row.add_theme_constant_override("separation", 4)
	_action_button(row, "observe", "NitricObserve", _queue_observe)
	weigh_button = _action_button(row, "weigh", "NitricWeigh", _queue_weigh)
	left.add_child(HSeparator.new())
	container_list = View.column(left)
	container_list.name = "NitricContainers"
	container_list.add_theme_constant_override("separation", 2)


func _build_operations(parent: Control) -> void:
	var frame := View.panel(parent, tr("metallurgy_panel.column.operations"), 500)
	frame.get_parent().size_flags_horizontal = Control.SIZE_EXPAND_FILL
	# The poison warning stays in sight whatever the column scrolls to.
	var warning := View.label(tr("nitric_panel.note.toxic"), "MutedLabel", true)
	warning.name = "NitricToxicNote"
	frame.add_child(warning)
	_operations_scroll = View.scrollbox(frame)
	_operations_scroll.name = "NitricOperationsScroll"
	var col := View.column(_operations_scroll)
	col.add_theme_constant_override("separation", 5)
	var work := View.column(col)
	work.add_theme_constant_override("separation", 5)
	_build_making(work)
	_build_gases(work)
	_build_analyses(work)

	col.add_child(HSeparator.new())
	col.add_child(View.label(tr("research_work.draft.title"), "NoteLabel"))
	draft_rows = View.column(col)
	draft_rows.name = "NitricDraftRows"
	draft_rows.add_theme_constant_override("separation", 2)
	draft_estimate = View.label("", "MutedLabel", true)
	draft_estimate.name = "NitricDraftEstimate"
	col.add_child(draft_estimate)
	var actions := View.row(col)
	actions.name = "NitricDraftActions"
	View.button(actions, tr("research_work.draft.request"), request_draft).name = "NitricDraftRequest"
	View.button(actions, tr("research_work.draft.clear"), clear_draft).name = "NitricDraftClear"

	col.add_child(HSeparator.new())
	pending_line = View.label("", "NoteLabel", true)
	pending_line.name = "NitricPending"
	col.add_child(pending_line)
	results = View.column(col)
	results.name = "NitricResults"
	results.add_theme_constant_override("separation", 2)
	for index in NOTES.size():
		var note := View.label(tr(NOTES[index]), "MutedLabel", true)
		note.name = "NitricNote_%d" % (index + 1)
		col.add_child(note)


func _build_making(parent: VBoxContainer) -> void:
	var retort := _operation(parent, "retort")
	retort_nitre_g = _value_row(retort, func(v: float): return grams_text("nitre", v), 1.0, 1000.0, 1.0, 200.0, "NitricRetortNitre")
	retort_acid_g = _value_row(retort, func(v: float): return grams_text("sulfuric", v), 1.0, 1000.0, 1.0, 206.0, "NitricRetortAcid")
	pot_c = _value_row(retort, _filled("nitric_panel.input.pot"), 20.0, 400.0, 1.0, 250.0, "NitricPot")
	condenser_c = _value_row(retort, _filled("nitric_panel.input.condenser"), 0.0, 60.0, 1.0, 15.0, "NitricCondenser")
	_action_button(retort, "retort", "NitricRetort", _queue_retort)

	var oxidize := _operation(parent, "oxidize")
	ammonia_mol = _value_row(oxidize, func(v: float): return amount_text(container_name("ammonia"), v), 0.01, 2.0, 0.01, 0.1, "NitricAmmoniaMol")
	ammonia_percent = _value_row(oxidize, _filled("nitric_panel.input.ammonia"), 1.0, 20.0, 0.1, 10.0, "NitricAmmoniaPercent")
	preheat_c = _value_row(oxidize, _filled("nitric_panel.input.preheat"), 25.0, 400.0, 1.0, 100.0, "NitricPreheat")
	electric = CheckBox.new()
	electric.name = "NitricElectric"
	electric.text = tr("nitric_panel.input.electric")
	oxidize.add_child(electric)
	var gauze_row := View.column(oxidize)
	gauze_row.name = "NitricGauzeRow"
	gauze_c = _value_row(gauze_row, _filled("nitric_panel.input.gauze"), 750.0, 850.0, 1.0, 800.0, "NitricGauzeTemperature")
	gauze_row.visible = false
	electric.toggled.connect(func(on: bool):
		preheat_c.editable = not on
		gauze_row.visible = on
		if not draft.is_empty(): _refresh_estimates())
	cooling_c = _value_row(oxidize, _filled("nitric_panel.input.cooling"), 5.0, 40.0, 1.0, 25.0, "NitricCooling")
	_action_button(oxidize, "oxidize", "NitricOxidize", _queue_oxidize)


func _build_gases(parent: VBoxContainer) -> void:
	var absorb := _operation(parent, "absorb")
	choices["absorb"] = _dropdown(View.row(absorb), "NitricAbsorbGas")
	choices["absorbent"] = _dropdown(View.row(absorb), "NitricAbsorbent")
	absorbent_row = View.column(absorb)
	absorbent_g = _value_row(absorbent_row, func(v: float): return grams_text("water", v), 0.1, 2000.0, 0.1, 12.0, "NitricAbsorbentGrams")
	secondary_air_mol = _value_row(absorb, func(v: float): return amount_text(tr("sulfuric_panel.parameter_air"), v), 0.0, 100.0, 0.01, 0.2, "NitricSecondaryAir")
	towers = _value_row(absorb, _filled("nitric_panel.input.towers"), 1.0, 12.0, 1.0, 3.0, "NitricTowers")
	tower_water_c = _value_row(absorb, _filled("nitric_panel.input.water_temperature"), 0.0, 60.0, 1.0, 20.0, "NitricTowerWater")
	_action_button(absorb, "absorb", "NitricAbsorb", _queue_absorb)

	var soda := _operation(parent, "soda")
	choices["soda"] = _dropdown(View.row(soda), "NitricSodaGas")
	soda_ash_g = _value_row(soda, func(v: float): return grams_text("soda_ash", v), 0.1, 200.0, 0.1, 5.0, "NitricSodaAsh")
	soda_water_g = _value_row(soda, func(v: float): return grams_text("water", v), 1.0, 2000.0, 1.0, 30.0, "NitricSodaWater")
	soda_water_c = _value_row(soda, _filled("nitric_panel.input.water_temperature"), 0.0, 60.0, 1.0, 20.0, "NitricSodaTemperature")
	_action_button(soda, "soda", "NitricSoda", _queue_soda)

	var vent := _operation(parent, "vent")
	choices["vent"] = _dropdown(View.row(vent), "NitricVentGas")
	_action_button(vent, "vent", "NitricVent", _queue_vent)

	# 注ぐ: the first acid goes into the second.
	var pour := _operation(parent, "pour")
	choices["pour_from"] = _named_choice(pour, tr("nitric_panel.input.pour_from"), "NitricPourFrom")
	choices["pour_into"] = _named_choice(pour, tr("lab_bench.build_operations.option_2"), "NitricPourInto")
	_action_button(pour, "pour", "NitricPour", _queue_pour)


func _build_analyses(parent: VBoxContainer) -> void:
	var titrate := _operation(parent, "titrate")
	choices["titrate"] = _dropdown(View.row(titrate), "NitricTitrateLot")
	titrate_g = _value_row(titrate, func(v: float): return "%s %.2f g" % [tr("nitric_panel.place.sample"), v], 0.05, 10.0, 0.05, 1.0, "NitricTitrateSample")
	_action_button(titrate, "titrate", "NitricTitrate", _queue_titrate)
	titrate_blank = StudyColumn.blank_check(titrate, "NitricTitrateBlank")

	var hydrometer := _operation(parent, "hydrometer")
	choices["hydrometer"] = _dropdown(View.row(hydrometer), "NitricHydrometerLot")
	hydrometer_c = _value_row(hydrometer, _filled("salt_panel.input.temperature"), 0.0, 40.0, 1.0, 15.0, "NitricHydrometerTemperature")
	_action_button(hydrometer, "hydrometer", "NitricHydrometer", _queue_hydrometer)


# --- materials and containers -------------------------------------------------

func _bench() -> Dictionary:
	var bench: Variant = session.get_state().get("bench")
	return bench if bench is Dictionary else {}


static func _made(id: String) -> int:
	for part: String in id.split("-"):
		if part.is_valid_int(): return int(part)
	return 0


## The stocks in their order, then what was made, in the order made.
static func _ordered(entries: Array) -> Array:
	var items: Array = entries.duplicate()
	items.sort_custom(func(a: Dictionary, b: Dictionary):
		var x := [STOCK_ORDER.find(str(a.tag)) if STOCK_ORDER.has(str(a.tag)) else STOCK_ORDER.size(), _made(str(a.id)), str(a.id)]
		var y := [STOCK_ORDER.find(str(b.tag)) if STOCK_ORDER.has(str(b.tag)) else STOCK_ORDER.size(), _made(str(b.id)), str(b.id)]
		return x < y)
	return items


static func _is_jar(item: Dictionary) -> bool:
	return item.has("litres_stp")


## The containers with one of `tags`, after the `auto` kinds (the newest of
## a kind when the step runs, also one the same work makes first).
func _fill(control: OptionButton, tags: Array, auto: Array = [], first: String = "") -> void:
	var previous := str(View.value(control)) if control.item_count > 0 and control.selected >= 0 else ""
	control.clear()
	for tag: String in auto:
		View.add_option(control, container_name(tag), "auto:" + tag)
	for item: Dictionary in source_items:
		if str(item.tag) in tags:
			View.add_option(control, str(item.name), str(item.id))
	if not previous.is_empty(): View.choose(control, previous)
	elif not first.is_empty(): View.choose(control, first)
	if control.selected < 0 and control.item_count > 0: control.select(0)
	control.tooltip_text = control.get_item_text(control.selected) if control.selected >= 0 else ""


func _render_sources(bench: Dictionary) -> void:
	var items: Array = []
	for item: Dictionary in _ordered(bench.get("jars", []) + bench.get("lots", [])):
		item["name"] = container_name(str(item.tag), item.get("number"), item.get("material"))
		items.append(item)
	if JSON.stringify(items) == JSON.stringify(source_items):
		_selection_changed()
		return
	var chosen: Variant = View.value(source_choice) if source_choice.item_count > 0 else null
	source_items = items
	source_choice.clear()
	for item: Dictionary in items:
		View.add_option(source_choice, str(item.name), str(item.id))
	if chosen != null: View.choose(source_choice, chosen)
	if source_choice.selected < 0 and source_choice.item_count > 0: source_choice.select(0)
	View.clear(container_list)
	for item: Dictionary in items:
		var line := View.row(container_list)
		line.add_theme_constant_override("separation", 8)
		var name := View.label(str(item.name), "MutedLabel", true)
		name.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		line.add_child(name)
		var held := ""
		if _is_jar(item):
			held = Bar.grouped("%.2f" % float(item.litres_stp)) + " L"
		elif item.get("kg") != null:
			held = Bar.grouped("%.1f" % (float(item.kg) * 1000.0)) + " g"
		var amount := View.label(held, "MonoLabel")
		amount.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
		line.add_child(amount)
	_fill(choices["absorb"], GAS_TAGS, AUTOS.absorb, "auto:oxgas")
	_fill(choices["absorbent"], ["water"] + ACID_TAGS, ["toweracid"], "nitric-water")
	_fill(choices["soda"], GAS_TAGS, AUTOS.soda, "auto:tail")
	_fill(choices["vent"], GAS_TAGS, AUTOS.vent, "auto:washed")
	_fill(choices["pour_from"], ACID_TAGS, ["distillate"], "auto:distillate")
	_fill(choices["pour_into"], ACID_TAGS)
	_fill(choices["titrate"], TITRATABLE_TAGS, AUTOS.titrate, "auto:distillate")
	_fill(choices["hydrometer"], ACID_TAGS, AUTOS.hydrometer, "auto:distillate")
	_selection_changed()


## The water's amount is measured out; a weak acid goes in whole. Only a
## liquid or a solid can be weighed.
func _selection_changed() -> void:
	if choices.has("absorbent") and absorbent_row != null:
		var absorbent := str(View.value(choices["absorbent"])) if choices["absorbent"].item_count > 0 else ""
		absorbent_row.visible = absorbent == "nitric-water"
	if weigh_button != null:
		var id := str(View.value(source_choice)) if source_choice.item_count > 0 else ""
		weigh_button.disabled = source_items.any(func(item: Dictionary): return str(item.id) == id and _is_jar(item))
	if draft_estimate != null and not draft.is_empty(): _refresh_estimates()


# --- the draft ----------------------------------------------------------------

## [id, shown name] of a choice.
func _chosen(control: OptionButton) -> Array:
	if control.item_count == 0 or control.selected < 0: return ["", ""]
	var id := str(View.value(control))
	for item: Dictionary in source_items:
		if str(item.id) == id: return [id, str(item.name)]
	return [id, control.get_item_text(control.selected)]


func _queue_choice(kind: String, field: String, control: OptionButton, extra: Dictionary = {}) -> void:
	var chosen := _chosen(control)
	var step := {"kind": kind, "name": chosen[1]}
	step[field] = chosen[0]
	step.merge(extra)
	add_step(step)


func _queue_observe() -> void:
	_queue_choice("observe", "target", source_choice)


func _queue_weigh() -> void:
	_queue_choice("weigh", "lot", source_choice)


func _queue_retort() -> void:
	add_step({"kind": "retort", "nitre_g": snappedf(retort_nitre_g.value, 1.0), "acid_g": snappedf(retort_acid_g.value, 1.0),
		"pot_c": pot_c.value, "condenser_c": condenser_c.value})


## The air is what makes the mixture the chosen share of ammonia.
func _queue_oxidize() -> void:
	var share := ammonia_percent.value / 100.0
	var step := {"kind": "oxidize", "ammonia_mol": snappedf(ammonia_mol.value, 0.01),
		"air_mol": snappedf(ammonia_mol.value, 0.01) * (1.0 - share) / share, "cooled_c": cooling_c.value,
		"heating": "electric" if electric.button_pressed else "preheated",
		"heating_c": gauze_c.value if electric.button_pressed else preheat_c.value,
		"percent": ammonia_percent.value}
	add_step(step)


func _queue_absorb() -> void:
	var absorbent := _chosen(choices["absorbent"])
	var extra := {"absorbent": absorbent[0], "absorbent_name": absorbent[1], "bottles": int(towers.value),
		"water_c": tower_water_c.value, "air_mol": snappedf(secondary_air_mol.value, 0.01)}
	if absorbent[0] == "nitric-water": extra["absorbent_g"] = snappedf(absorbent_g.value, 0.1)
	_queue_choice("absorb", "gas", choices["absorb"], extra)


func _queue_soda() -> void:
	_queue_choice("soda", "gas", choices["soda"], {"soda_g": snappedf(soda_ash_g.value, 0.1),
		"water_g": snappedf(soda_water_g.value, 1.0), "temperature_c": soda_water_c.value})


func _queue_vent() -> void:
	_queue_choice("vent", "gas", choices["vent"])


func _queue_pour() -> void:
	var from := _chosen(choices["pour_from"])
	var into := _chosen(choices["pour_into"])
	add_step({"kind": "pour", "from": from[0], "into": into[0], "names": [from[1], into[1]]})


## NOTE2d: a titration, with its blank after it when asked for.
func _queue_titrate() -> void:
	var queued := draft.size()
	_queue_choice("titrate", "lot", choices["titrate"], {"sample_g": snappedf(titrate_g.value, 0.05)})
	if titrate_blank.button_pressed and draft.size() > queued: add_step(StudyColumn.blank_step(draft.back()))


func _queue_hydrometer() -> void:
	_queue_choice("hydrometer", "lot", choices["hydrometer"], {"temperature_c": hydrometer_c.value})


func add_step(step: Dictionary) -> void:
	draft.append(step)
	_estimated.erase("draft")
	_render_draft()
	_refresh_estimates()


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


## The session's steps: the screen's own fields dropped.
static func _session_step(step: Dictionary) -> Dictionary:
	var copy := step.duplicate(true)
	for key: String in ["name", "names", "percent", "absorbent_name"]:
		copy.erase(key)
	if copy.has("of"): copy["of"] = _session_step(copy.of)
	return copy


func _draft_steps() -> Array:
	return draft.map(_session_step)


static func draft_action(steps: Array) -> String:
	for main: String in MAIN_STEPS:
		for step: Dictionary in steps:
			if StudyColumn.kind_of(step) == main: return str(STEPS[main][0])
	return str(STEPS[StudyColumn.kind_of(steps[0])][0]) if not steps.is_empty() else "nitric_observe"


func request_draft() -> Dictionary:
	if draft.is_empty(): return {"ok": false}
	var steps := _draft_steps()
	var response := _request(steps, draft_action(steps), find_child("NitricDraftActions", true, false))
	if response.get("ok", false):
		draft.clear()
		_render_draft()
	return response


func _step_text(step: Dictionary) -> String:
	var kind := str(step.kind)
	if kind == "blank": return View.blank_text(_step_text(step.of))
	var parts: Array[String] = [tr(str(STEPS[kind][1])), str(step.get("name", ""))]
	match kind:
		"retort":
			parts.append(grams_text("nitre", float(step.nitre_g)))
			parts.append(grams_text("sulfuric", float(step.acid_g)))
			parts.append(number_text("nitric_panel.input.pot", float(step.pot_c)))
			parts.append(number_text("nitric_panel.input.condenser", float(step.condenser_c)))
		"oxidize":
			parts.append(amount_text(container_name("ammonia"), float(step.ammonia_mol)))
			parts.append(number_text("nitric_panel.input.ammonia", float(step.percent)))
			if str(step.heating) == "electric":
				parts.append(tr("nitric_panel.input.electric"))
				parts.append(number_text("nitric_panel.input.gauze", float(step.heating_c)))
			else: parts.append(number_text("nitric_panel.input.preheat", float(step.heating_c)))
			parts.append(number_text("nitric_panel.input.cooling", float(step.cooled_c)))
		"absorb":
			if step.has("absorbent_g"): parts.append(grams_text("water", float(step.absorbent_g)))
			else: parts.append(str(step.get("absorbent_name", "")))
			parts.append(amount_text(tr("sulfuric_panel.parameter_air"), float(step.air_mol)))
			parts.append(number_text("nitric_panel.input.towers", float(step.bottles)))
			parts.append(number_text("nitric_panel.input.water_temperature", float(step.water_c)))
		"soda":
			parts.append(grams_text("soda_ash", float(step.soda_g)))
			parts.append(grams_text("water", float(step.water_g)))
			parts.append(number_text("nitric_panel.input.water_temperature", float(step.temperature_c)))
		"pour":
			var names: Array = step.get("names", ["", ""])
			parts.append("%s → %s" % [names[0], names[1]])
		"titrate":
			parts.append("%s %.2f g" % [tr("nitric_panel.place.sample"), float(step.sample_g)])
		"hydrometer":
			parts.append(number_text("salt_panel.input.temperature", float(step.temperature_c)))
	return "　".join(PackedStringArray(parts.filter(func(p: String): return not p.is_empty())))


func _render_draft() -> void:
	View.clear(draft_rows)
	for index in draft.size():
		var line := View.row(draft_rows)
		line.name = "NitricDraftStep_%d" % (index + 1)
		var text := View.label(tr("research_work.draft.number") % (index + 1) + " " + _step_text(draft[index]), "MonoLabel", true)
		text.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		line.add_child(text)
		View.button(line, tr("research_work.draft.remove"), remove_step.bind(index)).name = "NitricDraftRemove_%d" % (index + 1)


# --- research work & estimates ------------------------------------------------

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
			Work.lock(self, false, KEEP)
			_worked(response))
		if begun.get("ok", false):
			_working = true
			Work.lock(self, true, KEEP)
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
	if name == "draft" and Work.pending(KEY).is_empty() and not _working:
		draft_estimate.text = text
		draft_estimate.visible = not text.is_empty()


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


func _refresh_estimates() -> void:
	if draft_estimate == null: return
	var shown := Work.active() and Work.pending(KEY).is_empty() and not _working
	draft_estimate.text = _estimate("draft", _draft_steps()) if shown else ""
	draft_estimate.visible = shown and not draft_estimate.text.is_empty()


# --- the notebook -------------------------------------------------------------

func _build_notebook(parent: Control) -> void:
	var frame := View.panel(parent, tr("recovery_panel.ready.label_10"), 300)
	var scroll := View.scrollbox(frame)
	scroll.name = "NitricNotebookScroll"
	var right := View.column(scroll)
	right.add_theme_constant_override("separation", 5)
	study_column = StudyColumn.new(_study_spec())
	study_column.build(right)
	claim = study_column.claim
	role = study_column.role
	study_line = study_column.study_line
	study_limits = study_column.study_limits
	predicted_label = study_column.predicted_label
	predicted = study_column.predicted
	tolerance = study_column.tolerance
	right.add_child(HSeparator.new())
	records = View.column(right)
	records.name = "NitricRecords"
	records.add_theme_constant_override("separation", 6)


## What the shared research column needs of this screen (NOTE2d).
func _study_spec() -> Dictionary:
	return {
		"names": {"claim": "NitricClaim", "add": "NitricAddClaim", "predicted": "NitricPredicted", "tolerance": "NitricTolerance", "predict": "NitricPredict", "role": "NitricEvidenceRole", "link": "NitricEvidence", "stage": "NitricStage", "limits": "NitricLimits"},
		"claim_id": _claim_id,
		"set_claim": func(id: int): session.set_claim(id),
		"result": _notebook_result,
		"own": record_is_nitric,
		"source": evidence_source,
		"line": func(measured: Dictionary): return reading_line(measured, str(measured.get("vessel", "")), null),
		"number": {"spin": {"min": 0.0, "max": 100.0, "step": 0.1, "suffix": " %", "value": 50.0},
			"tolerance": {"min": 0.1, "max": 50.0, "step": 0.1, "suffix": " %", "value": 3.0},
			"label": func(v: float): return tr("nitric_panel.predict") % ("%.1f" % v),
			"statement": func(v: float): return SavedText.nitric_prediction(v),
			"unit": func(): return "Fraction", "scale": func(): return 0.01},
	}


func create_claim() -> Dictionary:
	return study_column.create_claim()


func predict() -> Dictionary:
	return study_column.predict()


func link_evidence() -> Dictionary:
	return study_column.link_evidence()


func _claim_id() -> int:
	var id: Variant = session.get_state().get("claim")
	return int(id) if id != null else 0


func _claim() -> Dictionary:
	return study_column.claim_item()


func _notebook_result(response: Dictionary) -> Dictionary:
	status.text = "" if response.get("ok", false) else str(response.get("error", {}).get("message", ""))
	refresh()
	return response


## The operation's key, a blank test's own analysis'.
static func _operation_key(operation: Variant) -> String:
	if not operation is Dictionary or operation.is_empty(): return ""
	var key := str(operation.keys()[0])
	if key == "Blank": return _operation_key(operation.Blank.get("of"))
	return key


## A record of this bench: one of its operations (their keys start "Nitric").
static func record_is_nitric(record: Dictionary) -> bool:
	for step: Dictionary in record.get("steps", []):
		if _operation_key(step.get("operation")).begins_with("Nitric"): return true
	return false


static func _measurement_index(step: Dictionary, instrument: String) -> int:
	var measured: Array = step.report.get("measurements", [])
	for index in measured.size():
		if str(measured[index].get("instrument", "")) == instrument: return index
	return -1


## The newest record's titrated nitric acid, else its strength from the
## density.
func evidence_source() -> Dictionary:
	if NotebookWorkspace.notebook == null: return {}
	var wanted := [
		["NitricTitrate", "nitric-acid-fraction", SavedText.NITRIC_TITRATE],
		["NitricHydrometer", "nitric-density-fraction", SavedText.NITRIC_HYDROMETER],
	]
	var listed: Array = NotebookWorkspace.notebook.get_state().get("records", [])
	for index in range(listed.size() - 1, -1, -1):
		var record: Dictionary = listed[index]
		if not record_is_nitric(record): continue
		for entry: Array in wanted:
			for step_index in range(record.steps.size() - 1, -1, -1):
				var step: Dictionary = record.steps[step_index]
				var operation: Variant = step.operation
				if not operation is Dictionary or not operation.has(entry[0]): continue
				var datum := _measurement_index(step, entry[1])
				if datum >= 0:
					return {"source": {"record": record.metadata.id, "step": step_index, "datum": {"Measurement": datum}}, "rationale": entry[2]}
	return {}


func _record_dates() -> Dictionary:
	return SandboxWorkspace.session.research_record_dates() if SandboxWorkspace.active and SandboxWorkspace.session != null and SandboxWorkspace.session.has_method("research_record_dates") else {}


func _own_records() -> Array:
	if NotebookWorkspace.notebook == null: return []
	return NotebookWorkspace.notebook.get_state().get("records", []).filter(record_is_nitric)


func _render_records() -> void:
	View.clear(records)
	if NotebookWorkspace.notebook == null: return
	var dates := _record_dates()
	var shown := 0
	var listed: Array = NotebookWorkspace.notebook.get_state().get("records", [])
	for index in range(listed.size() - 1, -1, -1):
		var record: Dictionary = listed[index]
		if not record_is_nitric(record): continue
		var box := View.column(records)
		box.name = "NitricRecord_%d" % int(record.metadata.id)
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
				var vessel := str(reading.get("vessel", ""))
				var line := reading_line(reading, vessel, null)
				if View.is_blank(step.operation): line = View.blank_text(line)
				box.add_child(View.label(line, "MonoLabel", true))
			for seen: Dictionary in step.report.get("observations", []):
				var line := View.observation_text(seen.kind, str(seen.vessel))
				if not line.is_empty(): box.add_child(View.label(line, "NoteLabel", true))
		shown += 1
		if shown >= 6: break
	study_column.render()


# --- the bench and results ----------------------------------------------------

func refresh() -> void:
	if session == null or status == null: return
	if SandboxWorkspace.active: _day = int(SandboxWorkspace.state().get("day", 0))
	var job := Work.pending(KEY)
	Work.lock(self, not job.is_empty() or _working, KEEP)
	pending_line.text = Work.pending_text(job) if not job.is_empty() else ""
	pending_line.visible = not pending_line.text.is_empty()
	if not job.is_empty(): status.text = pending_line.text
	elif status.text == _pending_text: status.text = ""
	_pending_text = pending_line.text
	var bench := _bench()
	_render_sources(bench)
	_render_results(bench)
	var snapshot := JSON.stringify(bench.get("batches"))
	if snapshot != _shown_results and not _shown_results.is_empty():
		_scroll_to_results.call_deferred()
	_shown_results = snapshot
	_render_records()
	_refresh_estimates()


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


## The acids a pour joined, 「from → into」.
static func _poured(request: Variant) -> String:
	if not request is Dictionary or not request.has("NitricPour"): return ""
	var pour: Dictionary = request.NitricPour
	return "%s → %s" % [id_name(str(pour.get("from", ""))), id_name(str(pour.get("into", "")))]


func _render_entry(group: Control, entry: Dictionary, prefix: String) -> void:
	var kind := str(entry.get("kind", ""))
	var blank := bool(entry.get("blank", false))
	if STEPS.has(kind):
		var op := tr(STEPS[kind][1])
		var poured := _poured(entry.get("request"))
		if not poured.is_empty(): op += "　" + poured
		_line(group, View.blank_text(op) if blank else op, "MutedLabel", prefix + "Op")
	var number := 0
	for reading: Dictionary in entry.get("readings", []):
		number += 1
		var instrument := str(reading.get("instrument", ""))
		var text := reading_line(reading, str(reading.get("at", "")), reading.get("container"))
		_line(group, View.blank_text(text) if blank else text, "MonoLabel", "%sReading_%d_%s" % [prefix, number, instrument.replace("-", "_")])
	var seen := str(entry.get("seen", "")) if entry.get("seen") != null else ""
	if SEEN.has(seen):
		var target: Variant = entry.get("target")
		var name := container_name(str(target.tag), target.get("number")) if target is Dictionary else ""
		_line(group, name + "　" + tr(SEEN[seen]), "NoteLabel", prefix + "Seen")


## 「%s（第 %d 日）」 with the day the work's record was completed.
func _batch_heading(batch: Dictionary, own: Array, dates: Dictionary) -> String:
	var action := str(batch.get("action", ""))
	var work_name := tr("research_work.job.panel_name") % [tr("fertilizer_panel.title"), SavedText.action_name(action)]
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
		group.name = "NitricBatch_%d" % index
		group.add_theme_constant_override("separation", 2)
		_line(group, _batch_heading(batches[index], own, dates), "NoteLabel", "NitricBatchHeading_%d" % index)
		var number := 0
		for entry: Dictionary in batches[index].get("entries", []):
			number += 1
			_render_entry(group, entry, "Nitric%d_%d_" % [index, number])
