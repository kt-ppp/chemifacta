extends PanelContainer
## FERM1-3 (docs/design/ferm1-fermentation.md 「FERM1-3 の文言」):
## 「発酵と糖の実験」 screen. Three columns:
## - left: crops, wood-distillery reference samples and made containers (observe / weigh / pour)
## - centre: root pressing, malt/acid saccharification, alcohol/acetic fermentation, still, tests, draft queue and results (with biological limit warnings)
## - right: shared StudyColumn + separated microbial strain hypotheses («仮説：») and measurements («測定：») + recent records.

const KEY := "fermentation"
const View = preload("res://scripts/research_notebook.gd")
const StudyColumn = preload("res://scripts/study_column.gd")
const Work = preload("res://scripts/research_panel_work.gd")
const SavedText = preload("res://scripts/saved_text.gd")
const Metallurgy = preload("res://scripts/metallurgy_panel.gd")
const Bar = preload("res://scripts/sandbox_bar.gd")

const KEEP := ["FermSamplesScroll", "FermOperationsScroll", "FermNotebookScroll", "CloseFermPanel"]
const CELSIUS_ZERO_K := 273.15
const SHOWN_BATCHES := 3

const ETHANOL_INSTR := "ferm-ethanol-fraction"
const ACETIC_INSTR := "ferm-acetic-fraction"
const SUGAR_INSTR := "ferm-reducing-sugar"
const REFRACT_INSTR := "ferm-refractometer"
const BALLING_INSTR := "ferm-balling-scale"
const POLARIMETER_INSTR := "ferm-polarimeter"

const STOCK_IDS := {
	"ferm-grain": "grain",
	"ferm-malt": "malt",
	"ferm-root": "root",
	"ferm-tuber": "tuber",
	"ferm-wood-spirit": "wood_spirit",
	"ferm-wood-vinegar": "wood_vinegar",
}
const STOCK_ORDER := ["grain", "malt", "root", "tuber", "wood_spirit", "wood_vinegar"]

const KINDS := {
	"grain": "ferm_panel.name.grain",
	"malt": "ferm_panel.name.malt",
	"root": "ferm_panel.name.root",
	"tuber": "ferm_panel.name.tuber",
	"sweet_juice": "ferm_panel.name.sweet_juice",
	"juice": "ferm_panel.name.sweet_juice",
	"pulp": "ferm_panel.name.pulp",
	"mash": "ferm_panel.name.mash",
	"beer": "ferm_panel.name.beer",
	"vinegar": "ferm_panel.name.vinegar",
	"stillage": "ferm_panel.name.stillage",
	"sludge": "ferm_panel.name.sludge",
	"gas": "ferm_panel.name.gas",
	"wood_spirit": "ferm_panel.name.wood_spirit",
	"wood_vinegar": "ferm_panel.name.wood_vinegar",
	"pyroligneous": "ferm_panel.name.wood_vinegar",
	"spirit": "ferm_panel.name.spirit",
	"mixed": "ferm_panel.name.mixed",
}

const MATERIALS := {
	"material.starchy_grain": "ferm_panel.name.grain",
	"material.malted_grain": "ferm_panel.name.malt",
	"material.sugar_root": "ferm_panel.name.root",
	"material.starch_tuber": "ferm_panel.name.tuber",
	"material.sweet_juice": "ferm_panel.name.sweet_juice",
	"material.pressed_pulp": "ferm_panel.name.pulp",
	"material.ferm_mash": "ferm_panel.name.mash",
	"material.fermented_beer": "ferm_panel.name.beer",
	"material.vinegar_solution": "ferm_panel.name.vinegar",
	"material.stillage": "ferm_panel.name.stillage",
	"material.saccharification_sludge": "ferm_panel.name.sludge",
	"material.fermentation_gas": "ferm_panel.name.gas",
	"material.wood_spirit": "ferm_panel.name.wood_spirit",
	"material.pyroligneous_acid": "ferm_panel.name.wood_vinegar",
	"material.fermented_spirit": "ferm_panel.name.spirit",
}

const HIDDEN := ["gas", "sludge"]

const STRAIN_KEYS := {
	"brewing_1": "ferm_panel.strain.brewing_1",
	"brewing_2_cold": "ferm_panel.strain.brewing_2_cold",
	"wild_monosaccharide": "ferm_panel.strain.wild_monosaccharide",
	"slow_cask": "ferm_panel.strain.slow_cask",
	"fast_tower": "ferm_panel.strain.fast_tower",
}
const ALL_STRAINS := ["brewing_1", "brewing_2_cold", "wild_monosaccharide", "slow_cask", "fast_tower"]
const YEAST_STRAINS := ["brewing_1", "brewing_2_cold", "wild_monosaccharide"]
const ACETIC_STRAINS := ["slow_cask", "fast_tower"]
const ACETIC_METHODS := {"cask": "ferm_panel.acetic_method.cask", "tower": "ferm_panel.acetic_method.tower"}

const STEPS := {
	"extract_juice": ["ferm_extract_juice", "ferm_panel.op.extract_juice"],
	"saccharify_malt": ["ferm_saccharify_malt", "ferm_panel.op.saccharify_malt"],
	"saccharify_acid": ["ferm_saccharify_acid", "ferm_panel.op.saccharify_acid"],
	"ferment_alcohol": ["ferm_alcohol", "ferm_panel.op.ferment_alcohol"],
	"ferment_acetic": ["ferm_acetic", "ferm_panel.op.ferment_acetic"],
	"send_to_still": ["ferm_still", "ferm_panel.op.send_to_still"],
	"polarimeter": ["ferm_polarimeter", "ferm_panel.op.polarimeter"],
	"clerget": ["ferm_clerget", "ferm_panel.op.clerget"],
	"fehling": ["ferm_fehling", "ferm_panel.op.fehling"],
	"barfoed": ["ferm_barfoed", "ferm_panel.op.barfoed"],
	"iodine": ["ferm_iodine", "ferm_panel.op.iodine"],
	"balling": ["ferm_balling", "ferm_panel.op.balling"],
	"total_acid": ["ferm_acid_titrate", "ferm_panel.op.acid_total"],
	"volatile_acid": ["ferm_acid_titrate", "ferm_panel.op.acid_volatile"],
	"barium_ash": ["ferm_barium_ash", "ferm_panel.op.barium_ash"],
	"methanol_colour": ["ferm_methanol_test", "ferm_panel.op.methanol_test"],
	"methanol_refractometer": ["ferm_methanol_test", "ferm_panel.op.methanol_refractometer"],
	"pour": ["ferm_pour", "rubber_panel.op.pour"],
	"weigh": ["ferm_weigh", "organic_panel.weigh"],
	"observe": ["ferm_observe", "ceramics_panel.observe"],
}

const WORK_ORDER := [
	"ferment_alcohol", "ferment_acetic", "send_to_still",
	"saccharify_malt", "saccharify_acid", "extract_juice",
	"polarimeter", "clerget", "fehling", "barfoed", "iodine",
	"balling", "total_acid", "volatile_acid", "barium_ash",
	"methanol_colour", "methanol_refractometer",
	"pour", "weigh", "observe",
]

const REFUSALS := {
	"input": "ferm_panel.refusal.kind",
	"instrument": "ferm_panel.refusal.kind",
	"short": "resin_panel.refusal.short",
	"kind": "ferm_panel.refusal.kind",
	"container": "resin_panel.refusal.busy",
	"temperature": "ferm_panel.refusal.temperature",
	"hours": "ferm_panel.refusal.input",
	"charge": "ferm_panel.refusal.input",
	"water": "ferm_panel.refusal.input",
	"titre": "ferm_panel.refusal.titre",
	"methanol": "ferm_panel.refusal.methanol",
	"no_alcohol": "ferm_panel.refusal.no_alcohol",
	"too_strong": "ferm_panel.refusal.too_strong",
	"too_thick": "ferm_panel.refusal.too_thick",
	"too_dry": "ferm_panel.refusal.too_dry",
	"no_enrichment": "ferm_panel.refusal.kind",
}

const ALERTS := {
	"temperature_too_high": "ferm_panel.alert.temperature_high",
	"ethanol_too_strong": "ferm_panel.alert.ethanol_strong",
	"tar_poisoned": "ferm_panel.alert.tar_poisoned",
}

const TARGETS := ["ethanol", "reducing_sugar", "acetic_acid"]
const TARGET_KEYS := {
	"ethanol": "ferm_panel.target.ethanol",
	"reducing_sugar": "ferm_panel.target.reducing_sugar",
	"acetic_acid": "ferm_panel.target.acetic_acid",
}
const OPERATIONS := [
	"PourFerm", "WeighFerm", "ObserveFerm", "PressJuiceFerm",
	"MashMaltFerm", "CookAcidFerm", "FermentAlcoholFerm",
	"FermentAceticFerm", "StripBeerFerm", "TestFerm",
]

var session: RefCounted
var status: Label
# Left column
var source_choice: OptionButton
var pour_to: OptionButton
var pour_grams: SpinBox
var source_items: Array = []
var container_list: VBoxContainer
# Centre column
var _operations_scroll: ScrollContainer
var choices := {}
var grams := {}
var temperatures := {}
var hours_spins := {}
var yeast_strain_choice: OptionButton
var acetic_strain_choice: OptionButton
var acetic_method_choice: OptionButton
var acid_mode_choice: OptionButton
var fehling_dilution: SpinBox
var draft: Array = []
var draft_rows: VBoxContainer
var draft_estimate: Label
var pending_line: Label
var results: VBoxContainer
# Right column
var claim: LineEdit
var predicted: SpinBox
var predicted_label: Label
var tolerance: SpinBox
var role: OptionButton
var study_line: Label
var study_limits: Label
var study_column: RefCounted
var target_choice: OptionButton
var strain_select: OptionButton
var hypo_sugars: LineEdit
var hypo_temp: LineEdit
var hypo_methanol: LineEdit
var hypo_tar: LineEdit
var measured_text: Label
var records: VBoxContainer

var _working := false
var _preparing: Control
var _shown_results := ""
var _estimated := {}
var _estimating := {}
var _day := 0
var _pending_text := ""
var _target := "ethanol"
var _shown_strain := "brewing_1"


static func open(parent: Node, _context: String = "lab") -> Control:
	var panel := new()
	panel.theme = preload("res://themes/instrument.tres")
	panel.name = "FermentationPanel"
	preload("res://scripts/overlay_panel.gd").mount(parent, panel)
	return panel


static func container_name(tag: String, number: Variant = null, code: String = "") -> String:
	var key := ""
	if not code.is_empty() and KINDS.has(code): key = KINDS[code]
	elif KINDS.has(tag): key = KINDS[tag]
	if key.is_empty(): return ""
	var kind := str(TranslationServer.translate(key))
	if number == null: return kind
	return str(TranslationServer.translate("rubber_panel.name.numbered")) % [kind, int(number)]


static func listed_name(item: Dictionary) -> String:
	return container_name(str(item.get("tag", "")), item.get("number"), str(item.get("name_code", "")))


static func id_name(id: String) -> String:
	if STOCK_IDS.has(id): return container_name(STOCK_IDS[id])
	var parts := id.split("-")
	if parts.size() == 4 and parts[0] == "ferm" and KINDS.has(parts[1]) and parts[3].is_valid_int():
		return container_name(parts[1], int(parts[3]))
	return ""


static func seen_text(name: String, trial: String, appearance: String, code: String) -> String:
	var result := ""
	match trial:
		"iodine":
			match code:
				"iodine_blue": result = TranslationServer.translate("ferm_panel.look.iodine_blue")
				"iodine_violet", "iodine_red_brown": result = TranslationServer.translate("ferm_panel.look.iodine_red_brown")
				"iodine_colourless": result = TranslationServer.translate("ferm_panel.look.iodine_clear")
		"fehling":
			result = TranslationServer.translate("ferm_panel.look.fehling_none" if code == "no_reduction" else "ferm_panel.look.fehling_red")
		"barfoed":
			match code:
				"barfoed_quick_red": result = TranslationServer.translate("ferm_panel.look.barfoed_quick")
				"barfoed_slow_red": result = TranslationServer.translate("ferm_panel.look.barfoed_slow")
				"barfoed_none": result = TranslationServer.translate("ferm_panel.look.barfoed_none")
		"methanol_colour":
			match code:
				"methanol_violet", "methanol_reddish_violet": result = TranslationServer.translate("ferm_panel.look.methanol_violet")
				"methanol_red": result = TranslationServer.translate("ferm_panel.look.methanol_clear")
		"mineral_acid":
			match code:
				"barium_precipitate": result = TranslationServer.translate("ferm_panel.look.barium_precipitate")
				"barium_clear": result = TranslationServer.translate("ferm_panel.look.barium_clear")
		_:
			match appearance:
				"cloudy_beer": result = TranslationServer.translate("ferm_panel.look.cloudy_beer")
				"clear_sour_liquid": result = TranslationServer.translate("ferm_panel.look.clear_vinegar")
				"fermentation_gas", "gas": result = TranslationServer.translate("ferm_panel.look.foaming")
				"clear_spirit": result = TranslationServer.translate("ferm_panel.name.spirit")
				"pale_mash": result = TranslationServer.translate("ferm_panel.name.mash")
				"sweet_juice": result = TranslationServer.translate("ferm_panel.name.sweet_juice")
				"dark_wood_vinegar": result = TranslationServer.translate("ferm_panel.name.wood_vinegar")
				"wood_spirit": result = TranslationServer.translate("ferm_panel.name.wood_spirit")
	if result.is_empty(): return ""
	return name + "　" + str(result)


static func reading_line(reading: Dictionary, at: String) -> String:
	var instrument := str(reading.get("instrument", ""))
	var v := float(reading.get("value", 0.0))
	var text := ""
	match instrument:
		POLARIMETER_INSTR:
			text = str(TranslationServer.translate("ferm_panel.reading.polarimeter")) % ("%.2f" % v)
		SUGAR_INSTR:
			text = str(TranslationServer.translate("ferm_panel.reading.reducing_sugar")) % ("%.2f" % (v / 10.0))
		BALLING_INSTR:
			text = str(TranslationServer.translate("ferm_panel.reading.balling")) % ("%.1f" % (v * 100.0))
		ACETIC_INSTR:
			text = str(TranslationServer.translate("ferm_panel.reading.acetic")) % ("%.2f" % (v * 100.0))
		ETHANOL_INSTR:
			text = str(TranslationServer.translate("ferm_panel.reading.ethanol")) % ("%.2f" % (v * 100.0))
		REFRACT_INSTR:
			text = str(TranslationServer.translate("ferm_panel.reading.refractometer")) % ("%.1f" % (v * 100.0))
		_:
			text = View.quantity_text(reading)
	var head := id_name(at)
	return text if head.is_empty() else head + "　" + text


static func conditions_text(step: Dictionary) -> String:
	var parts: Array[String] = []
	if step.has("liquefy_c"):
		parts.append(str(TranslationServer.translate("salt_panel.input.temperature")) % int(round(float(step.liquefy_c))))
	if step.has("temperature_c"):
		parts.append(str(TranslationServer.translate("salt_panel.input.temperature")) % int(round(float(step.temperature_c))))
	if step.has("hours"):
		parts.append(str(TranslationServer.translate("ferm_panel.input.hours")) % Metallurgy._number_text(float(step.hours)))
	if step.has("strain") and STRAIN_KEYS.has(str(step.strain)):
		parts.append(str(TranslationServer.translate(STRAIN_KEYS[str(step.strain)])))
	if step.has("method") and ACETIC_METHODS.has(str(step.method)):
		parts.append(str(TranslationServer.translate(ACETIC_METHODS[str(step.method)])))
	return "　".join(PackedStringArray(parts))


func _ready() -> void:
	var shell := View.column(self)
	shell.add_theme_constant_override("separation", 8)
	var header := View.row(shell)
	header.add_theme_constant_override("separation", 10)
	header.add_child(View.label(tr("ferm_panel.title"), "PanelTitle"))
	pending_line = View.label("", "NoteLabel")
	pending_line.name = "FermPendingLine"
	pending_line.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	header.add_child(pending_line)
	View.button(header, tr("recovery_panel.ready.button"), func():
		var owner_screen := get_parent().get_parent()
		if owner_screen.has_method("refresh"): owner_screen.refresh()
		get_parent().queue_free()).name = "CloseFermPanel"

	session = NotebookWorkspace.ensure_fermentation()
	session.open_bench()
	var body := View.row(shell)
	body.size_flags_vertical = Control.SIZE_EXPAND_FILL
	body.add_theme_constant_override("separation", 10)
	_build_samples(body)
	_build_operations(body)
	_build_notebook(body)
	status = View.label("", "DangerLabel", true)
	status.name = "FermStatus"
	shell.add_child(status)
	SandboxWorkspace.changed.connect(_world_changed)
	refresh()


func _world_changed() -> void:
	if is_inside_tree() and not _working: refresh()


func _limits() -> Dictionary:
	var l: Variant = session.get_state().get("limits")
	return l if l is Dictionary else {}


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


func _selection_changed() -> void:
	if not draft.is_empty(): _refresh_estimates()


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


static func grams_text(value: float) -> String:
	return str(TranslationServer.translate("soap_panel.weigh_amount")) % Metallurgy._number_text(value)


func _grams_row(parent: Control, node_name: String, minimum: float, maximum: float, step_val: float, initial: float, what: String = "") -> SpinBox:
	var line := View.row(parent)
	line.add_theme_constant_override("separation", 6)
	var text := View.label("", "NoteLabel", true)
	text.name = node_name + "Label"
	text.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	line.add_child(text)
	var control := _spin(line, node_name, minimum, maximum, step_val, initial)
	var render := func(v: float):
		text.text = grams_text(v) if what.is_empty() else what + "　" + grams_text(v)
		if draft_estimate != null and not draft.is_empty(): _refresh_estimates()
	control.value_changed.connect(render)
	render.call(initial)
	return control


func _labelled_spin(parent: Control, key: String, node_name: String, minimum: float, maximum: float, step_val: float, initial: float) -> SpinBox:
	var line := View.row(parent)
	line.add_theme_constant_override("separation", 6)
	var text := View.label("", "NoteLabel", true)
	text.name = node_name + "Label"
	text.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	line.add_child(text)
	var control := _spin(line, node_name, minimum, maximum, step_val, initial)
	var render := func(v: float):
		text.text = tr(key) % Metallurgy._number_text(v)
		if draft_estimate != null and not draft.is_empty(): _refresh_estimates()
	control.value_changed.connect(render)
	render.call(initial)
	return control


func _temperature_choice(parent: Control, node_name: String, limit_key: String, wanted: float) -> OptionButton:
	var choice := _dropdown(parent, node_name)
	for celsius: Variant in _limits().get(limit_key, []):
		View.add_option(choice, tr("salt_panel.input.temperature") % int(round(float(celsius))), float(celsius))
	View.choose(choice, wanted)
	if choice.selected < 0 and choice.item_count > 0: choice.select(0)
	return choice


func _build_samples(parent: Control) -> void:
	var frame := View.panel(parent, tr("ceramics_panel.column.samples"), 340)
	var scroll := View.scrollbox(frame)
	scroll.name = "FermSamplesScroll"
	var left := View.column(scroll)
	left.add_theme_constant_override("separation", 5)
	source_choice = _dropdown(left, "FermSources")
	var row := View.row(left)
	row.add_theme_constant_override("separation", 4)
	View.button(row, tr("ceramics_panel.observe"), _queue_source.bind("observe")).name = "FermObserve"
	View.button(row, tr("organic_panel.weigh"), _queue_source.bind("weigh")).name = "FermWeigh"
	pour_to = _dropdown(left, "FermPourTo")
	pour_grams = _grams_row(left, "FermPourGrams", 1.0, 2000.0, 1.0, 50.0)
	View.button(left, tr("rubber_panel.op.pour"), _queue_pour).name = "FermPour"
	left.add_child(HSeparator.new())
	container_list = View.column(left)
	container_list.name = "FermContainers"
	container_list.add_theme_constant_override("separation", 2)


func _operation(parent: Control, kind: String, key: String) -> VBoxContainer:
	if parent.get_child_count() > 0: parent.add_child(HSeparator.new())
	var box := View.column(parent)
	box.name = "FermOp_" + kind
	box.add_theme_constant_override("separation", 4)
	box.add_child(View.label(tr(key), "SectionTitle"))
	return box


func _build_operations(parent: Control) -> void:
	var frame := View.panel(parent, tr("metallurgy_panel.column.operations"), 500)
	frame.get_parent().size_flags_horizontal = Control.SIZE_EXPAND_FILL
	var scroll := View.scrollbox(frame)
	scroll.name = "FermOperationsScroll"
	_operations_scroll = scroll
	var centre := View.column(scroll)
	centre.add_theme_constant_override("separation", 6)

	var note_hyp := View.label(tr("ferm_panel.note.hypotheses_split"), "MutedLabel", true)
	note_hyp.name = "FermNoteHypotheses"
	centre.add_child(note_hyp)
	var note_vap := View.label(tr("ferm_panel.note.ethanol_flammable"), "MutedLabel", true)
	note_vap.name = "FermNoteVapour"
	centre.add_child(note_vap)

	# 1. Extract juice from sugar roots
	var juice := _operation(centre, "extract_juice", "ferm_panel.op.extract_juice")
	choices["extract_juice"] = _dropdown(juice, "FermExtractRoots")
	grams["extract_juice"] = _grams_row(juice, "FermExtractGrams", 50.0, 5000.0, 50.0, 500.0)
	grams["extract_water"] = _grams_row(juice, "FermExtractWater", 0.0, 10000.0, 50.0, 500.0, tr("location_study.material_name.water"))
	View.button(juice, tr("ferm_panel.op.extract_juice"), _queue_extract_juice).name = "FermQueueExtractJuice"

	# 2. Malt saccharification
	var malt_box := _operation(centre, "saccharify_malt", "ferm_panel.op.saccharify_malt")
	choices["malt_base"] = _dropdown(malt_box, "FermMaltBase")
	grams["malt_base"] = _grams_row(malt_box, "FermMaltBaseGrams", 50.0, 5000.0, 50.0, 500.0)
	choices["malt_malt"] = _dropdown(malt_box, "FermMaltAgent")
	grams["malt_malt"] = _grams_row(malt_box, "FermMaltAgentGrams", 10.0, 2000.0, 10.0, 100.0, tr("ferm_panel.name.malt"))
	grams["malt_water"] = _grams_row(malt_box, "FermMaltWaterGrams", 0.0, 15000.0, 50.0, 1500.0, tr("location_study.material_name.water"))
	temperatures["malt_liquefy"] = _temperature_choice(malt_box, "FermMaltLiquefyTemp", "liquefy_temperatures_c", 75.0)
	temperatures["malt_rest"] = _temperature_choice(malt_box, "FermMaltRestTemp", "rest_temperatures_c", 65.0)
	hours_spins["malt"] = _labelled_spin(malt_box, "ferm_panel.input.hours", "FermMaltHours", 0.25, 24.0, 0.25, 2.0)
	View.button(malt_box, tr("ferm_panel.op.saccharify_malt"), _queue_saccharify_malt).name = "FermQueueSaccharifyMalt"

	# 3. Acid saccharification
	var acid_box := _operation(centre, "saccharify_acid", "ferm_panel.op.saccharify_acid")
	choices["acid_source"] = _dropdown(acid_box, "FermAcidSource")
	grams["acid_source"] = _grams_row(acid_box, "FermAcidSourceGrams", 50.0, 5000.0, 50.0, 500.0)
	grams["acid_h2so4"] = _grams_row(acid_box, "FermAcidH2SO4Grams", 1.0, 500.0, 1.0, 15.0, tr("location_study.material_name.sulfuric_acid"))
	grams["acid_water"] = _grams_row(acid_box, "FermAcidWaterGrams", 100.0, 15000.0, 50.0, 1500.0, tr("location_study.material_name.water"))
	temperatures["acid"] = _temperature_choice(acid_box, "FermAcidTemp", "acid_cook_temperatures_c", 135.0)
	hours_spins["acid"] = _labelled_spin(acid_box, "ferm_panel.input.hours", "FermAcidHours", 0.25, 24.0, 0.25, 2.0)
	grams["acid_caco3"] = _grams_row(acid_box, "FermAcidChalkGrams", 0.0, 1000.0, 1.0, 20.0, tr("works.item.chalk"))
	View.button(acid_box, tr("ferm_panel.op.saccharify_acid"), _queue_saccharify_acid).name = "FermQueueSaccharifyAcid"

	# 4. Alcoholic fermentation
	var alc := _operation(centre, "ferment_alcohol", "ferm_panel.op.ferment_alcohol")
	choices["ferment_alcohol"] = _dropdown(alc, "FermAlcoholMust")
	grams["ferment_alcohol"] = _grams_row(alc, "FermAlcoholGrams", 50.0, 5000.0, 50.0, 500.0)
	yeast_strain_choice = _dropdown(alc, "FermYeastStrain")
	for sc: String in YEAST_STRAINS:
		View.add_option(yeast_strain_choice, tr(STRAIN_KEYS[sc]), sc)
	temperatures["ferment_alcohol"] = _temperature_choice(alc, "FermAlcoholTemp", "ferment_temperatures_c", 30.0)
	hours_spins["ferment_alcohol"] = _labelled_spin(alc, "ferm_panel.input.hours", "FermAlcoholHours", 1.0, 240.0, 1.0, 48.0)
	View.button(alc, tr("ferm_panel.op.ferment_alcohol"), _queue_ferment_alcohol).name = "FermQueueFermentAlcohol"

	# 5. Beer still
	var still := _operation(centre, "send_to_still", "ferm_panel.op.send_to_still")
	choices["send_to_still"] = _dropdown(still, "FermStillBeer")
	grams["send_to_still"] = _grams_row(still, "FermStillGrams", 50.0, 5000.0, 50.0, 500.0)
	View.button(still, tr("ferm_panel.op.send_to_still"), _queue_still).name = "FermQueueStill"

	# 6. Acetic fermentation
	var vin := _operation(centre, "ferment_acetic", "ferm_panel.op.ferment_acetic")
	choices["ferment_acetic"] = _dropdown(vin, "FermAceticLiquor")
	grams["ferment_acetic"] = _grams_row(vin, "FermAceticGrams", 50.0, 5000.0, 50.0, 500.0)
	acetic_strain_choice = _dropdown(vin, "FermAceticStrain")
	for sc: String in ACETIC_STRAINS:
		View.add_option(acetic_strain_choice, tr(STRAIN_KEYS[sc]), sc)
	acetic_method_choice = _dropdown(vin, "FermAceticMethod")
	for mc: String in ["cask", "tower"]:
		View.add_option(acetic_method_choice, tr(ACETIC_METHODS[mc]), mc)
	temperatures["ferment_acetic"] = _temperature_choice(vin, "FermAceticTemp", "acetic_temperatures_c", 30.0)
	hours_spins["ferment_acetic"] = _labelled_spin(vin, "ferm_panel.input.hours", "FermAceticHours", 1.0, 240.0, 1.0, 48.0)
	View.button(vin, tr("ferm_panel.op.ferment_acetic"), _queue_ferment_acetic).name = "FermQueueFermentAcetic"

	# 7. Classical sugar, alcohol, acid and methanol tests
	var tests := _operation(centre, "tests", "ferm_panel.op.tests_heading")
	choices["test_lot"] = _dropdown(tests, "FermTestLot")
	var t_row1 := View.row(tests)
	t_row1.add_theme_constant_override("separation", 4)
	View.button(t_row1, tr("ferm_panel.op.polarimeter"), _queue_test.bind("polarimeter")).name = "FermTestPolarimeter"
	View.button(t_row1, tr("ferm_panel.op.clerget"), _queue_test.bind("clerget")).name = "FermTestClerget"
	var t_row2 := View.row(tests)
	t_row2.add_theme_constant_override("separation", 4)
	View.button(t_row2, tr("ferm_panel.op.barfoed"), _queue_test.bind("barfoed")).name = "FermTestBarfoed"
	View.button(t_row2, tr("ferm_panel.op.iodine"), _queue_test.bind("iodine")).name = "FermTestIodine"
	View.button(t_row2, tr("ferm_panel.op.balling"), _queue_test.bind("balling")).name = "FermTestBalling"
	var feh_row := View.row(tests)
	feh_row.add_theme_constant_override("separation", 4)
	fehling_dilution = _spin(feh_row, "FermFehlingDilution", 1.0, 100.0, 1.0, 1.0)
	View.button(feh_row, tr("ferm_panel.op.fehling"), _queue_fehling).name = "FermTestFehling"
	var acid_row := View.row(tests)
	acid_row.add_theme_constant_override("separation", 4)
	acid_mode_choice = _dropdown(acid_row, "FermAcidMode")
	View.add_option(acid_mode_choice, tr("ferm_panel.op.acid_total"), "total_acid")
	View.add_option(acid_mode_choice, tr("ferm_panel.op.acid_volatile"), "volatile_acid")
	View.button(acid_row, tr("ferm_panel.op.acid_titrate"), _queue_acid_titrate).name = "FermTestAcidTitrate"
	var t_row3 := View.row(tests)
	t_row3.add_theme_constant_override("separation", 4)
	View.button(t_row3, tr("ferm_panel.op.barium_ash"), _queue_test.bind("barium_ash")).name = "FermTestBarium"
	View.button(t_row3, tr("ferm_panel.op.methanol_test"), _queue_methanol_test).name = "FermTestMethanol"

	# Draft queue & results
	centre.add_child(HSeparator.new())
	centre.add_child(View.label(tr("research_work.draft.title"), "SectionTitle"))
	draft_rows = View.column(centre)
	draft_rows.name = "FermDraft"
	draft_estimate = View.label("", "NoteLabel", true)
	draft_estimate.name = "FermDraftEstimate"
	centre.add_child(draft_estimate)
	var draft_actions := View.row(centre)
	draft_actions.name = "FermDraftActions"
	draft_actions.add_theme_constant_override("separation", 6)
	View.button(draft_actions, tr("research_work.draft.request"), request_draft).name = "FermRequestDraft"
	View.button(draft_actions, tr("research_work.draft.clear"), clear_draft).name = "FermClearDraft"

	centre.add_child(HSeparator.new())
	results = View.column(centre)
	results.name = "FermResults"
	results.add_theme_constant_override("separation", 6)


func _build_notebook(parent: Control) -> void:
	var frame := View.panel(parent, tr("recovery_panel.ready.label_10"), 340)
	var scroll := View.scrollbox(frame)
	scroll.name = "FermNotebookScroll"
	var right := View.column(scroll)
	right.add_theme_constant_override("separation", 5)

	study_column = StudyColumn.new(_study_spec())
	study_column.build(right)
	_alias_study_column()

	target_choice = OptionButton.new()
	target_choice.name = "FermPredictTarget"
	target_choice.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	target_choice.custom_minimum_size = Vector2(100, 28)
	right.add_child(target_choice)
	for target: String in TARGETS:
		View.add_option(target_choice, tr(TARGET_KEYS[target]), target)
	target_choice.item_selected.connect(func(_i: int): select_target(str(View.value(target_choice))))
	right.move_child(target_choice, study_column.predicted_label.get_index())

	# Strain properties: strict split between hypotheses («仮説：») and measurements («測定：»)
	right.add_child(HSeparator.new())
	var strain_title := View.label(tr("ferm_panel.strain.section_title"), "SectionTitle", true)
	strain_title.name = "FermStrainSectionTitle"
	right.add_child(strain_title)
	strain_select = _dropdown(right, "FermStrainSelect")
	for sc: String in ALL_STRAINS:
		View.add_option(strain_select, tr(STRAIN_KEYS[sc]), sc)
	strain_select.item_selected.connect(func(_i: int):
		_shown_strain = str(View.value(strain_select))
		_render_strain_panel(session.get_state()))

	var hyp_head := View.label(tr("ferm_panel.strain.hypothesis_heading"), "SectionTitle", true)
	hyp_head.name = "FermHypoHeading"
	right.add_child(hyp_head)
	hypo_sugars = _hypo_field(right, "FermHypoSugars", "ferm_panel.strain.hypo.sugars")
	hypo_temp = _hypo_field(right, "FermHypoTemp", "ferm_panel.strain.hypo.temperature")
	hypo_methanol = _hypo_field(right, "FermHypoMethanol", "ferm_panel.strain.hypo.makes_methanol")
	hypo_tar = _hypo_field(right, "FermHypoTar", "ferm_panel.strain.hypo.tar_tolerant")
	View.button(right, tr("ferm_panel.strain.save_hypothesis"), save_hypothesis).name = "FermSaveHypothesis"

	var meas_head := View.label(tr("ferm_panel.strain.measured_heading"), "SectionTitle", true)
	meas_head.name = "FermMeasuredHeading"
	right.add_child(meas_head)
	measured_text = View.label("", "NoteLabel", true)
	measured_text.name = "FermMeasuredText"
	right.add_child(measured_text)

	right.add_child(HSeparator.new())
	records = View.column(right)
	records.name = "FermRecords"
	records.add_theme_constant_override("separation", 6)


func _hypo_field(parent: Control, node_name: String, label_key: String) -> LineEdit:
	var lbl := View.label(tr(label_key), "MutedLabel", true)
	lbl.name = node_name + "Label"
	parent.add_child(lbl)
	var edit := LineEdit.new()
	edit.name = node_name
	edit.placeholder_text = tr(label_key)
	parent.add_child(edit)
	return edit


func save_hypothesis() -> Dictionary:
	if _shown_strain.is_empty(): return {"ok": false}
	var res: Dictionary = session.set_hypothesis(_shown_strain, hypo_sugars.text, hypo_temp.text, hypo_methanol.text, hypo_tar.text)
	status.text = "" if res.get("ok", false) else str(res.get("error", {}).get("message", ""))
	if res.get("ok", false):
		_render_strain_panel(res)
	return res


func _render_strain_panel(state: Dictionary) -> void:
	if strain_select == null or hypo_sugars == null: return
	var hyps: Variant = state.get("hypotheses", {})
	var cur_h: Dictionary = hyps.get(_shown_strain, {}) if hyps is Dictionary else {}
	hypo_sugars.text = str(cur_h.get("sugars", ""))
	hypo_temp.text = str(cur_h.get("temperature", ""))
	hypo_methanol.text = str(cur_h.get("makes_methanol", ""))
	hypo_tar.text = str(cur_h.get("tar_tolerant", ""))

	var meas_all: Variant = state.get("strain_measurements", {})
	var cur_m: Dictionary = meas_all.get(_shown_strain, {}) if meas_all is Dictionary else {}
	var trials := int(cur_m.get("trials", 0))
	if trials == 0:
		measured_text.text = tr("ferm_panel.strain.no_measurements")
		return
	var lines: Array[String] = []
	lines.append(tr("ferm_panel.strain.measured.trials") % trials)
	if cur_m.get("min_temp_c") != null and cur_m.get("max_temp_c") != null:
		lines.append(tr("ferm_panel.strain.measured.temp_range") % [Metallurgy._number_text(float(cur_m.min_temp_c)), Metallurgy._number_text(float(cur_m.max_temp_c))])
	var worked: Array = cur_m.get("worked_substrates", [])
	if not worked.is_empty():
		lines.append(tr("ferm_panel.strain.measured.worked") % SavedText.DYEING_TEST_SEPARATOR.join(PackedStringArray(worked.map(func(s): return container_name(str(s))))))
	var failed: Array = cur_m.get("failed_substrates", [])
	if not failed.is_empty():
		lines.append(tr("ferm_panel.strain.measured.failed") % SavedText.DYEING_TEST_SEPARATOR.join(PackedStringArray(failed.map(func(s): return container_name(str(s))))))
	if cur_m.get("max_ethanol_pct") != null:
		lines.append(tr("ferm_panel.strain.measured.max_ethanol") % ("%.2f" % float(cur_m.max_ethanol_pct)))
	if cur_m.get("max_acetic_pct") != null:
		lines.append(tr("ferm_panel.strain.measured.max_acetic") % ("%.2f" % float(cur_m.max_acetic_pct)))
	if cur_m.get("max_heat_kj") != null:
		lines.append(tr("ferm_panel.strain.measured.max_heat") % ("%.2f" % float(cur_m.max_heat_kj)))
	if bool(cur_m.get("temperature_too_high", false)):
		lines.append(tr("ferm_panel.alert.temperature_high"))
	if bool(cur_m.get("stopped_by_alcohol", false)):
		lines.append(tr("ferm_panel.alert.ethanol_strong"))
	if bool(cur_m.get("tar_poisoned", false)):
		lines.append(tr("ferm_panel.alert.tar_poisoned"))
	for mv: Variant in cur_m.get("methanol_verdicts", []):
		if str(mv) in ["methanol_violet", "methanol_reddish_violet"]:
			lines.append(tr("ferm_panel.look.methanol_violet"))
	measured_text.text = "\n".join(PackedStringArray(lines))


static func _made(id: String) -> int:
	var parts := id.split("-")
	return int(parts[2]) if parts.size() == 4 and parts[2].is_valid_int() else 0


func _ordered(lots: Array) -> Array:
	var items: Array = lots.filter(func(item: Dictionary): return not str(item.get("tag", "")) in HIDDEN)
	items.sort_custom(func(a: Dictionary, b: Dictionary):
		var xa := STOCK_ORDER.find(str(a.get("tag", ""))) if STOCK_IDS.has(str(a.get("id", ""))) else STOCK_ORDER.size()
		var xb := STOCK_ORDER.find(str(b.get("tag", ""))) if STOCK_IDS.has(str(b.get("id", ""))) else STOCK_ORDER.size()
		return [xa, _made(str(a.get("id", ""))), str(a.get("id", ""))] < [xb, _made(str(b.get("id", ""))), str(b.get("id", ""))])
	return items


func _item(id: String) -> Dictionary:
	for item: Dictionary in source_items:
		if str(item.get("id", "")) == id: return item
	return {}


func _fill(control: OptionButton, tags: Array, preferred_tags: Array, first: String = "", none_text: String = "") -> void:
	var previous := str(View.value(control)) if control.item_count > 0 and control.selected >= 0 else ""
	control.clear()
	if not none_text.is_empty(): View.add_option(control, none_text, "")
	for item: Dictionary in source_items:
		if tags.is_empty() or str(item.tag) in tags:
			View.add_option(control, str(item.name), str(item.id))
	if not previous.is_empty(): View.choose(control, previous)
	elif not first.is_empty(): View.choose(control, first)
	if control.selected < 0:
		for item: Dictionary in source_items:
			if str(item.tag) in preferred_tags:
				View.choose(control, str(item.id))
				break
	if control.selected < 0 and control.item_count > 0: control.select(0)
	control.tooltip_text = control.get_item_text(control.selected) if control.selected >= 0 else ""


func _render_sources(bench: Dictionary) -> void:
	var items := _ordered(bench.get("lots", []))
	for item: Dictionary in items:
		item["name"] = listed_name(item)
	if JSON.stringify(items) == JSON.stringify(source_items): return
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
		var name_lbl := View.label(str(item.name), "MutedLabel", true)
		name_lbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		line.add_child(name_lbl)
		if item.get("kg") != null:
			var mass := View.label(Bar.grouped("%.1f" % (float(item.kg) * 1000.0)) + " g", "MonoLabel")
			line.add_child(mass)

	_fill(pour_to, [], [], "", tr("ferm_panel.pour.new_vessel"))
	_fill(choices["extract_juice"], ["root"], ["root"], "ferm-root")
	_fill(choices["malt_base"], ["grain", "tuber", "sweet_juice", "juice"], ["grain", "tuber"], "ferm-grain")
	_fill(choices["malt_malt"], ["malt"], ["malt"], "ferm-malt")
	_fill(choices["acid_source"], ["grain", "tuber", "sweet_juice", "juice", "mash"], ["grain", "tuber"], "ferm-grain")
	_fill(choices["ferment_alcohol"], ["mash", "sweet_juice", "juice", "grain", "tuber", "malt"], ["mash", "sweet_juice", "juice"], "ferm-grain")
	_fill(choices["send_to_still"], ["beer"], ["beer"])
	_fill(choices["ferment_acetic"], ["spirit", "beer", "mixed", "wood_spirit", "pyroligneous", "wood_vinegar"], ["spirit", "mixed"], "ferm-wood-spirit")
	_fill(choices["test_lot"], [], ["spirit", "beer", "vinegar", "mash", "sweet_juice", "juice", "mixed"], "ferm-root")


func _chosen(control: OptionButton) -> Array:
	if control.item_count == 0 or control.selected < 0: return ["", ""]
	var id := str(View.value(control))
	var item := _item(id)
	return [id, str(item.name) if not item.is_empty() else control.get_item_text(control.selected)]


func _queue_source(kind: String) -> void:
	var c := _chosen(source_choice)
	if str(c[0]).is_empty(): return
	add_step({"kind": kind, "name": c[1], "lot": c[0]})


func _queue_pour() -> void:
	var src := _chosen(source_choice)
	if str(src[0]).is_empty(): return
	var dst := _chosen(pour_to)
	var step := {"kind": "pour", "name": src[1], "from": src[0], "grams": snappedf(pour_grams.value, 0.1)}
	if not str(dst[0]).is_empty():
		step["to"] = dst[0]
		step["to_name"] = dst[1]
	add_step(step)


func _queue_extract_juice() -> void:
	var c := _chosen(choices["extract_juice"])
	if str(c[0]).is_empty(): return
	add_step({"kind": "extract_juice", "name": c[1], "roots": c[0],
		"grams": snappedf(grams["extract_juice"].value, 1.0),
		"water_grams": snappedf(grams["extract_water"].value, 1.0)})


func _queue_saccharify_malt() -> void:
	var b := _chosen(choices["malt_base"])
	var m := _chosen(choices["malt_malt"])
	if str(b[0]).is_empty() or str(m[0]).is_empty(): return
	add_step({"kind": "saccharify_malt", "name": b[1], "base": b[0],
		"grams": snappedf(grams["malt_base"].value, 1.0),
		"malt": m[0], "malt_name": m[1], "malt_grams": snappedf(grams["malt_malt"].value, 1.0),
		"water_grams": snappedf(grams["malt_water"].value, 1.0),
		"liquefy_c": float(View.value(temperatures["malt_liquefy"])),
		"rest_c": float(View.value(temperatures["malt_rest"])),
		"rest_hours": snappedf(hours_spins["malt"].value, 0.25)})


func _queue_saccharify_acid() -> void:
	var c := _chosen(choices["acid_source"])
	if str(c[0]).is_empty(): return
	add_step({"kind": "saccharify_acid", "name": c[1], "source": c[0],
		"grams": snappedf(grams["acid_source"].value, 1.0),
		"h2so4_grams": snappedf(grams["acid_h2so4"].value, 0.5),
		"water_grams": snappedf(grams["acid_water"].value, 1.0),
		"temperature_c": float(View.value(temperatures["acid"])),
		"hours": snappedf(hours_spins["acid"].value, 0.25),
		"caco3_grams": snappedf(grams["acid_caco3"].value, 0.5)})


func _queue_ferment_alcohol() -> void:
	var c := _chosen(choices["ferment_alcohol"])
	if str(c[0]).is_empty(): return
	add_step({"kind": "ferment_alcohol", "name": c[1], "must": c[0],
		"grams": snappedf(grams["ferment_alcohol"].value, 1.0),
		"strain": str(View.value(yeast_strain_choice)),
		"temperature_c": float(View.value(temperatures["ferment_alcohol"])),
		"hours": snappedf(hours_spins["ferment_alcohol"].value, 0.5)})


func _queue_still() -> void:
	var c := _chosen(choices["send_to_still"])
	if str(c[0]).is_empty(): return
	add_step({"kind": "send_to_still", "name": c[1], "beer": c[0],
		"grams": snappedf(grams["send_to_still"].value, 1.0)})


func _queue_ferment_acetic() -> void:
	var c := _chosen(choices["ferment_acetic"])
	if str(c[0]).is_empty(): return
	add_step({"kind": "ferment_acetic", "name": c[1], "liquor": c[0],
		"grams": snappedf(grams["ferment_acetic"].value, 1.0),
		"strain": str(View.value(acetic_strain_choice)),
		"method": str(View.value(acetic_method_choice)),
		"temperature_c": float(View.value(temperatures["ferment_acetic"])),
		"hours": snappedf(hours_spins["ferment_acetic"].value, 0.5)})


func _queue_test(kind: String) -> void:
	var c := _chosen(choices["test_lot"])
	if str(c[0]).is_empty(): return
	add_step({"kind": "test", "test": kind, "display_kind": kind, "name": c[1], "lot": c[0]})


func _queue_fehling() -> void:
	var c := _chosen(choices["test_lot"])
	if str(c[0]).is_empty(): return
	add_step({"kind": "test", "test": "fehling", "display_kind": "fehling", "name": c[1], "lot": c[0],
		"dilution": snappedf(fehling_dilution.value, 1.0)})


func _queue_acid_titrate() -> void:
	var c := _chosen(choices["test_lot"])
	if str(c[0]).is_empty(): return
	var mode := str(View.value(acid_mode_choice))
	add_step({"kind": "test", "test": mode, "display_kind": mode, "name": c[1], "lot": c[0]})


func _queue_methanol_test() -> void:
	var c := _chosen(choices["test_lot"])
	if str(c[0]).is_empty(): return
	add_step({"kind": "test", "test": "methanol_colour", "display_kind": "methanol_colour", "name": c[1], "lot": c[0]})
	add_step({"kind": "test", "test": "methanol_refractometer", "display_kind": "methanol_refractometer", "name": c[1], "lot": c[0]})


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


func _draft_steps() -> Array:
	var steps: Array = []
	for step: Dictionary in draft:
		var copy := step.duplicate(true)
		for extra: String in ["name", "malt_name", "to_name", "display_kind"]:
			copy.erase(extra)
		steps.append(copy)
	return steps


static func _step_kind(step: Dictionary) -> String:
	if str(step.get("kind", "")) == "test":
		return str(step.get("test", step.get("display_kind", "test")))
	return StudyColumn.kind_of(step)


static func draft_action(steps: Array) -> String:
	for main: String in WORK_ORDER:
		for step: Dictionary in steps:
			var k := _step_kind(step)
			if k == main:
				return str(STEPS[k][0])
	return "ferm_observe"


func request_draft() -> Dictionary:
	if draft.is_empty(): return {"ok": false}
	var steps := _draft_steps()
	var response := _request(steps, draft_action(steps), find_child("FermDraftActions", true, false))
	if response.get("ok", false):
		draft.clear()
		_render_draft()
	return response


func _step_text(step: Dictionary) -> String:
	var k := _step_kind(step)
	var title := tr(str(STEPS[k][1])) if STEPS.has(k) else k
	var parts: Array[String] = [title, str(step.get("name", ""))]
	if step.has("grams"): parts.append(grams_text(float(step.grams)))
	var cond := conditions_text(step)
	if not cond.is_empty(): parts.append(cond)
	return "　".join(PackedStringArray(parts.filter(func(p: String): return not p.is_empty())))


func _render_draft() -> void:
	View.clear(draft_rows)
	for index in draft.size():
		var line := View.row(draft_rows)
		line.name = "FermDraftStep_%d" % (index + 1)
		var text := View.label(tr("research_work.draft.number") % (index + 1) + " " + _step_text(draft[index]), "MonoLabel", true)
		text.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		line.add_child(text)
		View.button(line, tr("research_work.draft.remove"), remove_step.bind(index)).name = "FermDraftRemove_%d" % (index + 1)


func _request(steps: Array, action: String, anchor: Control = null) -> Dictionary:
	var text := JSON.stringify(steps)
	if not Work.active():
		var worked: Dictionary = session.work_now(text)
		if worked.get("ok", false):
			worked = session.restore_json(str(worked.stages.back()), NotebookWorkspace.notebook)
		_worked(worked)
		return worked
	if SandboxWorkspace.background_compute:
		var begun: Dictionary = Work.start_request(session, KEY, "steps", [text], action, 1, func(response: Dictionary) -> void:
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
			_show_error(begun)
		return begun
	var worked: Dictionary = session.work_now(text)
	if not worked.get("ok", false):
		_worked(worked)
		return worked
	var requested: Dictionary = SandboxWorkspace.research_request_panel(KEY, str(worked.before), worked.stages, action)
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
		_show_error(response)


func _show_error(result: Dictionary) -> Dictionary:
	var error: Dictionary = result.get("error", {})
	var code := str(error.get("code", ""))
	if REFUSALS.has(code): status.text = tr(REFUSALS[code])
	else: status.text = str(error.get("message", ""))
	return result


func _estimate(name: String, steps: Array) -> String:
	if steps.is_empty():
		_discard_estimate(name)
		_estimated.erase(name)
		return ""
	var serialized := JSON.stringify(steps)
	var cached: Variant = _estimated.get(name)
	if cached is Dictionary and str(cached.get("serialized", "")) == serialized:
		return str(cached.get("text", ""))
	if SandboxWorkspace.background_compute:
		var running: Variant = _estimating.get(name)
		if running is Dictionary and str(running.get("serialized", "")) == serialized:
			var done: Dictionary = session.poll_estimate(int(running.ticket))
			if done.get("pending", false): return ""
			_estimating.erase(name)
			if not done.get("ok", false):
				var err_text := _estimate_error(done)
				_estimated[name] = {"serialized": serialized, "text": err_text}
				return err_text
			var text := _estimate_text(str(done.before), done.stages)
			_estimated[name] = {"serialized": serialized, "text": text}
			return text
		_discard_estimate(name)
		var begun: Dictionary = session.start_estimate(serialized)
		if not begun.get("ok", false): return ""
		_estimating[name] = {"serialized": serialized, "ticket": int(begun.ticket)}
		return ""
	var worked: Dictionary = session.work_now(serialized)
	if not worked.get("ok", false): return _estimate_error(worked)
	var text := _estimate_text(str(worked.before), worked.stages)
	_estimated[name] = {"serialized": serialized, "text": text}
	return text


func _estimate_text(before: String, stages: Array) -> String:
	var estimate := SandboxWorkspace.research_estimate_panel(KEY, before, stages)
	return "" if not estimate.get("ok", false) else Work.estimate_text(estimate)


func _estimate_error(result: Dictionary) -> String:
	var code := str(result.get("error", {}).get("code", ""))
	return tr(REFUSALS[code]) if REFUSALS.has(code) else str(result.get("error", {}).get("message", ""))


func _discard_estimate(name: String) -> void:
	if not _estimating.has(name): return
	var running: Dictionary = _estimating[name]
	_estimating.erase(name)
	if session != null and session.has_method("discard_estimate"):
		session.discard_estimate(int(running.ticket))


func _exit_tree() -> void:
	for name: String in _estimating.keys().duplicate(): _discard_estimate(name)


func _refresh_estimates() -> void:
	if draft_estimate == null: return
	var shown := Work.active() and Work.pending(KEY).is_empty() and not _working
	draft_estimate.text = _estimate("draft", _draft_steps()) if shown else ""
	draft_estimate.visible = shown and not draft_estimate.text.is_empty()


# --- research notebook --------------------------------------------------------

func create_claim() -> Dictionary: return study_column.create_claim()
func predict() -> Dictionary: return study_column.predict()
func link_evidence() -> Dictionary: return study_column.link_evidence()


func _claim_id() -> int:
	var id: Variant = session.get_state().get("claim")
	return int(id) if id != null else 0


func _claim() -> Dictionary:
	return study_column.claim_item()


func _notebook_result(response: Dictionary) -> Dictionary:
	status.text = "" if response.get("ok", false) else str(response.get("error", {}).get("message", ""))
	refresh()
	return response


static func record_is_ferm(record: Dictionary) -> bool:
	for step: Dictionary in record.get("steps", []):
		var operation: Variant = step.get("operation")
		if operation is Dictionary and not operation.is_empty() and str(operation.keys()[0]) in OPERATIONS:
			return true
	return false


func _target_instrument() -> String:
	match _target:
		"reducing_sugar": return SUGAR_INSTR
		"acetic_acid": return ACETIC_INSTR
	return ETHANOL_INSTR


func evidence_source() -> Dictionary:
	if NotebookWorkspace.notebook == null: return {}
	var listed: Array = NotebookWorkspace.notebook.get_state().get("records", [])
	for index in range(listed.size() - 1, -1, -1):
		var record: Dictionary = listed[index]
		if not record_is_ferm(record): continue
		for step_index in range(record.steps.size() - 1, -1, -1):
			var step: Dictionary = record.steps[step_index]
			var operation: Variant = step.operation
			if not operation is Dictionary or not operation.has("TestFerm"): continue
			var measured: Array = step.report.get("measurements", [])
			for datum in measured.size():
				if str(measured[datum].get("instrument", "")) == _target_instrument():
					var rationale := SavedText.FERM_RATIONALE_ETHANOL
					if _target == "reducing_sugar": rationale = SavedText.FERM_RATIONALE_SUGAR
					elif _target == "acetic_acid": rationale = SavedText.FERM_RATIONALE_ACETIC
					return {"source": {"record": record.metadata.id, "step": step_index, "datum": {"Measurement": datum}}, "rationale": rationale}
	return {}


static func number_spec(target: String) -> Dictionary:
	match target:
		"reducing_sugar":
			return {"spin": {"min": 0.1, "max": 80.0, "step": 0.1, "suffix": " g/100 mL", "value": 10.0},
				"tolerance": {"min": 0.1, "max": 10.0, "step": 0.1, "suffix": " g/100 mL", "value": 1.0},
				"label": func(v: float): return str(TranslationServer.translate("ferm_panel.predict.reducing_sugar")) % ("%.1f" % v),
				"statement": func(v: float): return SavedText.ferm_prediction_reducing_sugar(v),
				"unit": func(): return "KilogramPerCubicMetre", "scale": func(): return 10.0}
		"acetic_acid":
			return {"spin": {"min": 0.1, "max": 30.0, "step": 0.1, "suffix": " %", "value": 5.0},
				"tolerance": {"min": 0.05, "max": 5.0, "step": 0.05, "suffix": " %", "value": 0.5},
				"label": func(v: float): return str(TranslationServer.translate("ferm_panel.predict.acetic")) % ("%.1f" % v),
				"statement": func(v: float): return SavedText.ferm_prediction_acetic(v),
				"unit": func(): return "Fraction", "scale": func(): return 0.01}
	return {"spin": {"min": 0.5, "max": 98.0, "step": 0.1, "suffix": " %", "value": 40.0},
		"tolerance": {"min": 0.1, "max": 15.0, "step": 0.1, "suffix": " %", "value": 1.0},
		"label": func(v: float): return str(TranslationServer.translate("ferm_panel.predict.ethanol")) % ("%.1f" % v),
		"statement": func(v: float): return SavedText.ferm_prediction_ethanol(v),
		"unit": func(): return "Fraction", "scale": func(): return 0.01}


func select_target(target: String) -> void:
	if target not in TARGETS: return
	_target = target
	View.choose(target_choice, target)
	study_column.spec["number"] = number_spec(target)
	StudyColumn.configure(study_column.predicted, study_column.spec.number.spin)
	StudyColumn.configure(study_column.tolerance, study_column.spec.number.tolerance)
	study_column.render()


func _study_spec() -> Dictionary:
	return {
		"names": {"claim": "FermClaim", "add": "FermAddClaim", "predicted": "FermPredicted",
			"tolerance": "FermTolerance", "predict": "FermPredict", "role": "FermEvidenceRole",
			"link": "FermEvidence", "stage": "FermStage", "limits": "FermLimits"},
		"claim_id": _claim_id,
		"set_claim": func(id: int): session.set_claim(id),
		"result": _notebook_result,
		"own": record_is_ferm,
		"source": evidence_source,
		"line": func(measured: Dictionary): return reading_line(measured, str(measured.get("vessel", ""))),
		"number": number_spec("ethanol"),
	}


func _alias_study_column() -> void:
	claim = study_column.claim
	role = study_column.role
	study_line = study_column.study_line
	study_limits = study_column.study_limits
	predicted_label = study_column.predicted_label
	predicted = study_column.predicted
	tolerance = study_column.tolerance


func _record_dates() -> Dictionary:
	return SandboxWorkspace.session.research_record_dates() if SandboxWorkspace.active and SandboxWorkspace.session != null and SandboxWorkspace.session.has_method("research_record_dates") else {}


func _own_records() -> Array:
	if NotebookWorkspace.notebook == null: return []
	return NotebookWorkspace.notebook.get_state().get("records", []).filter(record_is_ferm)


func _render_records() -> void:
	View.clear(records)
	var notebook: RefCounted = NotebookWorkspace.notebook
	if notebook == null: return
	var dates := _record_dates()
	var shown := 0
	var listed: Array = notebook.get_state().get("records", [])
	for index in range(listed.size() - 1, -1, -1):
		var record: Dictionary = listed[index]
		if not record_is_ferm(record): continue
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
			for r: Dictionary in step.report.get("measurements", []):
				box.add_child(View.label(reading_line(r, str(r.get("vessel", ""))), "MonoLabel", true))
			for seen: Dictionary in step.report.get("observations", []):
				var line := View.observation_text(seen.kind, str(seen.vessel))
				if not line.is_empty(): box.add_child(View.label(line, "NoteLabel", true))
		shown += 1
		if shown >= 6: break
	study_column.render()


func _bench() -> Dictionary:
	var bench: Variant = session.get_state().get("bench")
	return bench if bench is Dictionary else {}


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
	var state: Dictionary = session.get_state()
	var bench: Dictionary = state.get("bench") if state.get("bench") is Dictionary else {}
	_render_sources(bench)
	_render_results(bench)
	_render_strain_panel(state)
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


func _render_entry(group: Control, entry: Dictionary, prefix: String) -> void:
	var kind := str(entry.get("kind", ""))
	if STEPS.has(kind):
		var op := tr(STEPS[kind][1])
		var set_to: Variant = entry.get("set")
		if set_to is Dictionary: op += "　" + conditions_text(set_to)
		_line(group, op, "MutedLabel", prefix + "Op")
	var number := 0
	for r: Dictionary in entry.get("readings", []):
		number += 1
		var instrument := str(r.get("instrument", ""))
		_line(group, reading_line(r, str(r.get("at", ""))), "MonoLabel", "%sReading_%d_%s" % [prefix, number, instrument.replace("-", "_")])
	number = 0
	for seen: Dictionary in entry.get("seen", []):
		number += 1
		var vessel: Dictionary = seen.get("vessel", {})
		var name := container_name(str(vessel.get("tag", "")), vessel.get("number"))
		_line(group, seen_text(name, str(seen.get("trial", "")), str(seen.get("appearance", "")), str(seen.get("code", ""))), "", "%sSeen_%d" % [prefix, number])
	number = 0
	for alert: Variant in entry.get("alerts", []):
		var ak := str(alert)
		if ALERTS.has(ak):
			number += 1
			_line(group, tr(ALERTS[ak]), "WarningLabel", "%sAlert_%d" % [prefix, number])


func _batch_heading(batch: Dictionary, own: Array, dates: Dictionary) -> String:
	var action := str(batch.get("action", ""))
	var work_name := tr("research_work.job.panel_name") % [tr("ferm_panel.title"), SavedText.action_name(action)]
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
		group.name = "FermBatch_%d" % index
		group.add_theme_constant_override("separation", 2)
		_line(group, _batch_heading(batches[index], own, dates), "NoteLabel", "FermBatchHeading_%d" % index)
		var number := 0
		for entry: Dictionary in batches[index].get("steps", []):
			number += 1
			_render_entry(group, entry, "Ferm%d_%d_" % [index, number])
