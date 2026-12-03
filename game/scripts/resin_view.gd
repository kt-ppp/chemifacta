extends VBoxContainer
## POLY1c-3 (docs/design/pet1-petroleum-polymers.md 「POLY1c-3 の文言」): the
## 「樹脂」 tab of the 「高分子の実験」 screen. Three columns as the rubber tab's —
## materials and containers (left); distilling wood, oxidising methanol,
## hexa, condensing, mixing in wood flour, curing, casein, hardening and the
## trials, the draft queue and the results grouped by work (centre); the
## research notebook (right, the shared `StudyColumn`). The native
## ResinLabSession owns the bench and its chemistry and returns only names'
## codes, readings and what is seen; this script renders its state and drafts.
## Its research work, estimates and locks use the key "resin".

const KEY := "resin"
const View = preload("res://scripts/research_notebook.gd")
const StudyColumn = preload("res://scripts/study_column.gd")
const Work = preload("res://scripts/research_panel_work.gd")
const SavedText = preload("res://scripts/saved_text.gd")
const Metallurgy = preload("res://scripts/metallurgy_panel.gd")
const Bar = preload("res://scripts/sandbox_bar.gd")

const KEEP := ["ResinSamplesScroll", "ResinOperationsScroll", "ResinNotebookScroll"]
## The names of the containers by the role the bench gives them (a stock's own
## tag, or the tag of a made container).
const KINDS := {
	"broadleaf_wood": "resin_panel.material.wood_broadleaf",
	"conifer_wood": "resin_panel.material.wood_conifer",
	"methanol": "resin_panel.material.methanol",
	"formalin": "resin_panel.material.formalin",
	"formalin_20": "resin_panel.material.formalin_20",
	"phenol": "resin_panel.material.phenol",
	"hexa": "resin_panel.material.hexa",
	"skim_milk": "resin_panel.material.skim_milk",
	"acetic_acid": "resin_panel.material.acetic_acid",
	"charcoal": "resin_panel.material.charcoal",
	"pyroligneous": "resin_panel.material.pyroligneous",
	"tar": "resin_panel.material.wood_tar",
	"formalin_made": "resin_panel.material.formalin",
	"hexa_made": "resin_panel.material.hexa",
	"liquor": "location_study.material_name.liquid_waste",
	"whey": "location_study.material_name.liquid_waste",
	"bath": "location_study.material_name.liquid_waste",
	"resin": "polymer_panel.tab.resin",
	"piece": "polymer_panel.tab.resin",
	"casein": "resin_panel.material.dry_casein",
	"plastic": "resin_panel.material.casein_plastic",
}
## What the lot in a container is, by the code the bench gives (it tells the
## stages of the resin and the filled and foamed apart).
const MATERIALS := {
	"wood_broadleaf": "resin_panel.material.wood_broadleaf",
	"wood_conifer": "resin_panel.material.wood_conifer",
	"skim_milk": "resin_panel.material.skim_milk",
	"pyroligneous": "resin_panel.material.pyroligneous",
	"wood_tar": "resin_panel.material.wood_tar",
	"methanol": "resin_panel.material.methanol",
	"formalin": "resin_panel.material.formalin",
	"formalin_20": "resin_panel.material.formalin_20",
	"hexa": "resin_panel.material.hexa",
	"phenol": "resin_panel.material.phenol",
	"resol_a": "resin_panel.material.resol_a",
	"resol_b": "resin_panel.material.resol_b",
	"novolak": "resin_panel.material.novolak",
	"cured_foamed": "resin_panel.material.cured_foamed",
	"cured": "resin_panel.material.cured",
	"cured_filled": "resin_panel.material.cured_filled",
	"dry_casein": "resin_panel.material.dry_casein",
	"casein_plastic": "resin_panel.material.casein_plastic",
	"charcoal": "resin_panel.material.charcoal",
	"acetic_acid": "resin_panel.material.acetic_acid",
	"waste": "location_study.material_name.liquid_waste",
}
## The bench's stock container IDs.
const STOCK_IDS := {
	"resin-broadleaf-wood": "broadleaf_wood",
	"resin-conifer-wood": "conifer_wood",
	"resin-methanol": "methanol",
	"resin-formalin": "formalin",
	"resin-formalin-20": "formalin_20",
	"resin-phenol": "phenol",
	"resin-hexa": "hexa",
	"resin-skim-milk": "skim_milk",
	"resin-acetic-acid": "acetic_acid",
}
const STOCK_ORDER := ["broadleaf_wood", "conifer_wood", "methanol", "formalin", "formalin_20", "phenol", "hexa", "skim_milk", "acetic_acid"]
## Containers the bench uses by itself or that hold only gas: not listed.
const HIDDEN := ["oxygen", "water", "ammonia", "naoh", "h2so4", "coal_tar_oil", "benzene", "wood_flour", "gas", "offgas"]
## Containers a resin, a mixture or a plastic may be in.
const RESIN_TAGS := ["resin"]
const FORMALIN_TAGS := ["formalin", "formalin_made"]
const HEXA_TAGS := ["hexa", "hexa_made"]
## Draft step kinds -> [work action key, name]; a measuring step names its
## work by `view`.
const STEPS := {
	"distill": ["resin_distill", "resin_panel.op.distill"],
	"oxidize": ["resin_oxidize", "resin_panel.op.oxidize"],
	"hexa": ["resin_hexa", "resin_panel.op.hexa"],
	"condense": ["resin_condense", "resin_panel.op.condense"],
	"compound": ["resin_compound", "resin_panel.op.compound"],
	"cure": ["resin_cure", "resin_panel.op.cure"],
	"milk": ["resin_milk", "resin_panel.op.milk"],
	"harden": ["resin_harden", "resin_panel.op.harden"],
	"solvent": ["resin_solvent", "resin_panel.op.solvent"],
	"heat": ["resin_heat", "resin_panel.op.heat"],
	"measure": ["resin_absorption", "resin_panel.op.absorption"],
	"weigh": ["resin_weigh", "organic_panel.weigh"],
	"observe": ["resin_observe", "ceramics_panel.observe"],
}
const MEASURES := {
	"absorption": ["resin_absorption", "resin_panel.op.absorption"],
	"strength": ["resin_strength", "resin_panel.op.strength"],
	"insulation": ["resin_insulation", "resin_panel.op.insulation"],
}
## The first of these among the draft's steps names the work (the session
## does the same).
const WORK_ORDER := ["cure", "harden", "condense", "compound", "distill", "oxidize", "hexa", "milk", "solvent", "heat", "measure", "weigh", "observe"]
const REFUSALS := {
	"input": "resin_panel.refusal.input",
	"instrument": "resin_panel.refusal.input",
	"range": "resin_panel.refusal.input",
	"short": "resin_panel.refusal.short",
	"kind": "resin_panel.refusal.kind",
	"pour": "resin_panel.refusal.kind",
	"container": "resin_panel.refusal.busy",
	"container_busy": "resin_panel.refusal.busy",
	"temperature": "resin_panel.refusal.temperature",
	"pressure": "resin_panel.refusal.pressure",
	"ratio": "resin_panel.refusal.ratio",
	"catalyst": "resin_panel.refusal.catalyst",
	"stage": "resin_panel.refusal.unmeasured",
	"bath": "resin_panel.refusal.unmeasured",
}
## What is seen of a lot, by the bench's appearance code. A clear liquid is
## named by what it is (the pyroligneous acid) or says nothing.
const LOOKS := {
	"resin_viscous_a": "resin_panel.look.viscous",
	"resin_fusible_solid": "resin_panel.look.brittle_solid",
	"resin_brittle_b": "resin_panel.look.elastic_b",
	"resin_spongy_foamed": "resin_panel.look.foam",
	"resin_infusible_amber": "resin_panel.look.plate",
	"resin_molded_dense": "resin_panel.look.plate",
	"milky_liquid": "resin_panel.look.milky",
	"casein_unhardened_mass": "resin_panel.look.curd",
	"casein_horn_hard": "resin_panel.look.horn",
	"resin_charred": "resin_panel.look.charcoal",
	"black_charcoal": "resin_panel.look.charcoal",
	"dark_tarry_liquid": "resin_panel.look.tar",
}
const SOLVENT_WORDS := {
	"dissolves": "resin_panel.solvent.dissolves",
	"swells_softens": "resin_panel.solvent.swells",
	"partially_soluble": "resin_panel.solvent.swells",
	"insoluble": "resin_panel.solvent.insoluble",
}
const HEAT_WORDS := {
	"melts_fusibly": "resin_panel.heat.melts",
	"softens_then_sets": "resin_panel.heat.softens",
	"softens_then_chars": "resin_panel.heat.softens",
	"infusible_rigid": "resin_panel.heat.rigid",
	"chars_and_cracks": "resin_panel.heat.rigid",
}
const CATALYST_KEYS := {"none": "resin_panel.catalyst.none", "ammonia": "resin_panel.catalyst.ammonia", "acid": "resin_panel.catalyst.acid"}
const TARGET_KEYS := {"gravity": "resin_panel.target.gravity", "absorption": "resin_panel.target.absorption", "tensile": "resin_panel.target.tensile"}
const BALANCE := "resin-balance"
const THERMOMETER := "resin-thermometer"
const ABSORPTION := "resin-water-absorption"
const TENSILE := "resin-tensile-tester"
const DENSITY := "resin-density-meter"
const SHOWN_BATCHES := 3
## The three quantities a prediction may name -> its stored statement, the
## measuring instrument and the number's setting.
const TARGETS := ["gravity", "absorption", "tensile"]
const OPERATIONS := ["PourResin", "WeighResin", "DistillWoodResin", "OxidizeMethanolResin", "MakeHexaResin", "ExtractTarPhenolResin", "AcidifyPhenoxideResin", "SynthesizePhenolResin", "CondensePhenolicResin", "CompoundPhenolicResin", "CurePhenolicResin", "CoagulateMilkResin", "HardenCaseinResin", "TestResinSolvent", "TestResinHeat", "MeasureResinPiece", "ObserveResin"]

var session: RefCounted
var status: Label
# Left: materials and containers
var source_choice: OptionButton
var source_items: Array = []
var container_list: VBoxContainer
# Centre
var _operations_scroll: ScrollContainer
## Container choices by step kind.
var choices := {}
var grams := {}
var ratio: SpinBox
var filler: SpinBox
var catalyst: OptionButton
var temperatures := {}
var cure_pressure: OptionButton
var cure_minutes: OptionButton
var harden_bath: OptionButton
var harden_days: OptionButton
var solvent_choice: OptionButton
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
var target_choice: OptionButton
var records: VBoxContainer

var _working := false
var _preparing: Label
var _shown_results := ""
var _estimated := {}
var _estimating := {}
var _day := 0
var _pending_text := ""
var _target := "gravity"


## A container's name: what the bench says it holds (`code`), else its role,
## numbered 「<name> <number>」 when it was made.
static func container_name(tag: String, number: Variant = null, code: String = "") -> String:
	var key := ""
	if not code.is_empty() and MATERIALS.has(code): key = MATERIALS[code]
	elif KINDS.has(tag): key = KINDS[tag]
	if key.is_empty(): return ""
	var kind := str(TranslationServer.translate(key))
	if number == null: return kind
	return str(TranslationServer.translate("rubber_panel.name.numbered")) % [kind, int(number)]


## A container as the lists and choices show it.
static func listed_name(item: Dictionary) -> String:
	return container_name(str(item.get("tag", "")), item.get("number"), str(item.get("name_code", "")))


## The name of a container ID `resin-<tag>-<step>-<number>` or of a stock
## (the research notebook has only the ID).
static func id_name(id: String) -> String:
	if STOCK_IDS.has(id): return container_name(STOCK_IDS[id])
	var parts := id.split("-")
	if parts.size() == 4 and parts[0] == "resin" and KINDS.has(parts[1]) and parts[3].is_valid_int():
		return container_name(parts[1], int(parts[3]))
	return ""


static func refusal_text(response: Dictionary) -> String:
	var error: Dictionary = response.get("error", {})
	var code := str(error.get("code", ""))
	if str(error.get("kind", "")) == "resin_lab" and REFUSALS.has(code):
		return str(TranslationServer.translate(REFUSALS[code]))
	return Work.ResearchJobs.refusal_text(response)


## What a look, a cure or a trial shows, after the container's name.
static func seen_text(name: String, trial: String, appearance: String, code: String, tag: String = "") -> String:
	var said := ""
	match trial:
		"solvent":
			if SOLVENT_WORDS.has(code): said = str(TranslationServer.translate(SOLVENT_WORDS[code]))
		"heat":
			if HEAT_WORDS.has(code): said = str(TranslationServer.translate(HEAT_WORDS[code]))
		"look", "cure", "harden":
			if appearance == "clear_liquid" and tag == "pyroligneous": said = str(TranslationServer.translate("resin_panel.look.pyroligneous"))
			elif LOOKS.has(appearance): said = str(TranslationServer.translate(LOOKS[appearance]))
	if said.is_empty(): return ""
	return name + "　" + said


## One reading as shown: 「<container>　<reading>」.
static func reading_line(reading: Dictionary, at: String) -> String:
	var elec: GDScript = load("res://scripts/elec_panel.gd")
	var value := float(reading.get("value", 0.0))
	var text := ""
	match str(reading.get("instrument", "")):
		BALANCE:
			text = str(TranslationServer.translate("elec_panel.reading.balance")) % elec._measure_text(reading, 1000.0, 2)
		THERMOMETER:
			text = str(TranslationServer.translate("salt_panel.obs.temperature")) % elec._temp_text(reading)
		ABSORPTION:
			text = str(TranslationServer.translate("resin_panel.reading.absorption")) % ("%.2f" % (value * 100.0))
		TENSILE:
			text = str(TranslationServer.translate("resin_panel.reading.tensile")) % ("%.1f" % (value / 1.0e6))
		DENSITY:
			text = str(TranslationServer.translate("resin_panel.reading.gravity")) % ("%.2f" % (value / 1000.0))
		_:
			text = View.quantity_text(reading)
	var head := id_name(at)
	return text if head.is_empty() else head + "　" + text


func _ready() -> void:
	add_theme_constant_override("separation", 8)
	session = NotebookWorkspace.ensure_resin()
	session.open_bench()
	var body := View.row(self)
	body.size_flags_vertical = Control.SIZE_EXPAND_FILL
	body.add_theme_constant_override("separation", 10)
	_build_samples(body)
	_build_operations(body)
	_build_notebook(body)
	status = View.label("", "DangerLabel", true)
	status.name = "ResinStatus"
	add_child(status)
	SandboxWorkspace.changed.connect(_world_changed)
	refresh()


func _world_changed() -> void:
	if is_inside_tree() and not _working: refresh()


func _limits() -> Dictionary:
	var limits: Variant = session.get_state().get("limits")
	return limits if limits is Dictionary else {}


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


## 「量る量 %s g」 with `value`.
static func grams_text(value: float) -> String:
	return str(TranslationServer.translate("soap_panel.weigh_amount")) % Metallurgy._number_text(value)


## A line 「<what>　量る量 %s g」 following its spin box (grams).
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


## A spin box with its label 「…　%s」: `key` holds the text around %s.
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


func _build_samples(parent: Control) -> void:
	var frame := View.panel(parent, tr("ceramics_panel.column.samples"), 346)
	var scroll := View.scrollbox(frame)
	scroll.name = "ResinSamplesScroll"
	var left := View.column(scroll)
	left.add_theme_constant_override("separation", 5)
	source_choice = _dropdown(left, "ResinSources")
	var row := View.row(left)
	row.add_theme_constant_override("separation", 4)
	View.button(row, tr("ceramics_panel.observe"), _queue_source.bind("observe")).name = "ResinObserve"
	View.button(row, tr("organic_panel.weigh"), _queue_source.bind("weigh")).name = "ResinWeigh"
	left.add_child(HSeparator.new())
	container_list = View.column(left)
	container_list.name = "ResinContainers"
	container_list.add_theme_constant_override("separation", 2)


func _operation(parent: Control, kind: String, text_key: String = "") -> VBoxContainer:
	if parent.get_child_count() > 0: parent.add_child(HSeparator.new())
	var box := View.column(parent)
	box.name = "ResinOp_" + kind
	box.add_theme_constant_override("separation", 4)
	box.add_child(View.label(tr(text_key if not text_key.is_empty() else STEPS[kind][1]), "SectionTitle"))
	return box


func _note(parent: Control, key: String, node_name: String) -> void:
	var note := View.label(tr(key), "MutedLabel", true)
	note.name = node_name
	parent.add_child(note)


func _action_button(parent: Control, text_key: String, node_name: String, action: Callable) -> void:
	View.button(parent, tr(text_key), action).name = node_name


## A temperature choice 「温度 %d ℃」 from the bench's list.
func _temperature_choice(parent: Control, node_name: String, limit_key: String, wanted: float) -> OptionButton:
	var choice := _dropdown(parent, node_name)
	for celsius: Variant in _limits().get(limit_key, []):
		View.add_option(choice, tr("salt_panel.input.temperature") % int(round(float(celsius))), float(celsius))
	View.choose(choice, wanted)
	if choice.selected < 0 and choice.item_count > 0: choice.select(0)
	return choice


func _build_operations(parent: Control) -> void:
	var frame := View.panel(parent, tr("metallurgy_panel.column.operations"), 500)
	frame.get_parent().size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_operations_scroll = View.scrollbox(frame)
	_operations_scroll.name = "ResinOperationsScroll"
	var col := View.column(_operations_scroll)
	col.add_theme_constant_override("separation", 5)
	_note(col, "resin_panel.note.toxic", "ResinNoteToxic")
	var operations := View.column(col)
	operations.add_theme_constant_override("separation", 5)
	var limits := _limits()
	var charge: Array = limits.get("charge_g", [5.0, 10000.0])
	var sample: Array = limits.get("sample_g", [2.0, 2000.0])

	var distill := _operation(operations, "distill")
	_note(distill, "resin_panel.note.conifer", "ResinNoteConifer")
	choices["distill"] = _dropdown(View.row(distill), "ResinDistillSource")
	grams["distill"] = _grams_row(distill, "ResinDistillGrams", float(charge[0]), float(charge[1]), 1.0, 500.0)
	temperatures["distill"] = _temperature_choice(distill, "ResinDistillTemperature", "distill_temperatures_c", 400.0)
	_action_button(distill, STEPS.distill[1], "ResinDistill", _queue_distill)

	var oxidize := _operation(operations, "oxidize")
	choices["oxidize"] = _dropdown(View.row(oxidize), "ResinOxidizeSource")
	grams["oxidize"] = _grams_row(oxidize, "ResinOxidizeGrams", float(charge[0]), float(charge[1]), 1.0, 100.0)
	temperatures["oxidize"] = _temperature_choice(oxidize, "ResinOxidizeTemperature", "oxidize_temperatures_c", 400.0)
	_action_button(oxidize, STEPS.oxidize[1], "ResinOxidize", _queue_oxidize)

	var hexa := _operation(operations, "hexa")
	choices["hexa"] = _dropdown(View.row(hexa), "ResinHexaSource")
	grams["hexa"] = _grams_row(hexa, "ResinHexaGrams", float(charge[0]), float(charge[1]), 1.0, 100.0)
	grams["hexa_ammonia"] = _grams_row(hexa, "ResinHexaAmmoniaGrams", float(charge[0]), float(charge[1]), 1.0, 100.0, tr("fertilizer_panel.name.ammonia_liquor"))
	_action_button(hexa, STEPS.hexa[1], "ResinHexa", _queue_hexa)

	var condense := _operation(operations, "condense")
	choices["condense_phenol"] = _dropdown(View.row(condense), "ResinCondensePhenol")
	grams["condense"] = _grams_row(condense, "ResinCondenseGrams", float(charge[0]), float(charge[1]), 1.0, 100.0)
	choices["condense_formalin"] = _dropdown(View.row(condense), "ResinCondenseFormalin")
	var ratio_range: Dictionary = limits.get("condense_ratio", {"min": 0.5, "max": 2.5, "step": 0.05, "default": 1.25})
	ratio = _labelled_spin(condense, "resin_panel.input.ratio", "ResinRatio", float(ratio_range.min), float(ratio_range.max), float(ratio_range.step), float(ratio_range.default))
	catalyst = View.option(condense, tr("resin_panel.input.catalyst"))
	catalyst.name = "ResinCatalyst"
	View.add_option(catalyst, tr("resin_panel.catalyst.none"), "none")
	View.add_option(catalyst, tr("resin_panel.catalyst.ammonia"), "ammonia")
	View.add_option(catalyst, tr("resin_panel.catalyst.acid"), "acid")
	View.choose(catalyst, "ammonia")
	temperatures["condense"] = _temperature_choice(condense, "ResinCondenseTemperature", "condense_temperatures_c", 90.0)
	_action_button(condense, STEPS.condense[1], "ResinCondense", _queue_condense)

	var compound := _operation(operations, "compound")
	choices["compound"] = _dropdown(View.row(compound), "ResinCompoundSource")
	grams["compound"] = _grams_row(compound, "ResinCompoundGrams", float(sample[0]), float(sample[1]), 1.0, 50.0)
	var filler_range: Dictionary = limits.get("filler_percent", {"min": 0, "max": 60, "step": 5, "default": 45})
	filler = _labelled_spin(compound, "resin_panel.input.filler", "ResinFiller", float(filler_range.min), float(filler_range.max), float(filler_range.step), float(filler_range.default))
	choices["compound_hexa"] = _dropdown(View.row(compound), "ResinCompoundHexa")
	grams["compound_hexa"] = _grams_row(compound, "ResinCompoundHexaGrams", 0.1, 1000.0, 0.1, 5.0, tr("resin_panel.material.hexa"))
	_action_button(compound, STEPS.compound[1], "ResinCompound", _queue_compound)

	var cure := _operation(operations, "cure")
	choices["cure"] = _dropdown(View.row(cure), "ResinCureSource")
	temperatures["cure"] = _temperature_choice(cure, "ResinCureTemperature", "cure_temperatures_c", 130.0)
	cure_pressure = View.option(cure, tr("resin_panel.input.pressure"))
	cure_pressure.name = "ResinCurePressure"
	for atm: Variant in limits.get("cure_pressures_atm", [1.0, 3.0, 5.0, 7.0]):
		var text := tr("resin_panel.pressure.normal") if float(atm) <= 1.0 else tr("resin_panel.pressure.raised") % Metallurgy._number_text(float(atm))
		View.add_option(cure_pressure, text, float(atm))
	View.choose(cure_pressure, 7.0)
	cure_minutes = _dropdown(cure, "ResinCureMinutes")
	for minutes: Variant in limits.get("cure_minutes", [15, 30, 60, 90, 120]):
		View.add_option(cure_minutes, tr("elec_panel.input.minutes") % str(int(round(float(minutes)))), float(minutes))
	View.choose(cure_minutes, 60.0)
	_action_button(cure, STEPS.cure[1], "ResinCure", _queue_cure)

	var milk := _operation(operations, "milk")
	choices["milk"] = _dropdown(View.row(milk), "ResinMilkSource")
	grams["milk"] = _grams_row(milk, "ResinMilkGrams", float(charge[0]), float(charge[1]), 1.0, 1000.0)
	grams["milk_acid"] = _grams_row(milk, "ResinMilkAcidGrams", 0.0, 1000.0, 0.1, float(limits.get("milk_acid_default_g", 3.0)), tr("resin_panel.material.acetic_acid"))
	temperatures["milk"] = _temperature_choice(milk, "ResinMilkTemperature", "milk_temperatures_c", 35.0)
	_action_button(milk, STEPS.milk[1], "ResinMilk", _queue_milk)

	var harden := _operation(operations, "harden")
	_note(harden, "resin_panel.note.casein", "ResinNoteCasein")
	choices["harden"] = _dropdown(View.row(harden), "ResinHardenSource")
	grams["harden"] = _grams_row(harden, "ResinHardenGrams", float(sample[0]) / 1000.0, float(sample[1]), 0.1, 20.0)
	harden_bath = _dropdown(harden, "ResinHardenBath")
	View.add_option(harden_bath, tr("resin_panel.input.bath") % "20", "resin-formalin-20")
	View.add_option(harden_bath, tr("resin_panel.input.bath") % "40", "resin-formalin")
	grams["harden_bath"] = _grams_row(harden, "ResinHardenBathGrams", float(charge[0]), float(charge[1]), 1.0, 400.0, tr("resin_panel.material.formalin_20"))
	harden_days = _dropdown(harden, "ResinHardenDays")
	for days: Variant in limits.get("harden_days", [3, 7, 10, 14, 21]):
		View.add_option(harden_days, tr("resin_panel.input.days") % int(round(float(days))), float(days))
	View.choose(harden_days, 10.0)
	temperatures["harden"] = _temperature_choice(harden, "ResinHardenTemperature", "harden_temperatures_c", 20.0)
	_action_button(harden, STEPS.harden[1], "ResinHarden", _queue_harden)

	var solvent := _operation(operations, "solvent")
	choices["solvent"] = _dropdown(View.row(solvent), "ResinSolventSource")
	solvent_choice = _dropdown(solvent, "ResinSolvent")
	View.add_option(solvent_choice, tr("location_study.material_name.water"), "water")
	View.add_option(solvent_choice, tr("resin_panel.material.methanol"), "alcohol")
	_action_button(solvent, STEPS.solvent[1], "ResinSolventTest", _queue_solvent)

	var heat := _operation(operations, "heat")
	choices["heat"] = _dropdown(View.row(heat), "ResinHeatSource")
	temperatures["heat"] = _temperature_choice(heat, "ResinHeatTemperature", "heat_temperatures_c", 150.0)
	_action_button(heat, STEPS.heat[1], "ResinHeatTest", _queue_heat)

	for view_name: String in ["absorption", "strength", "insulation"]:
		var measure := _operation(operations, "measure_" + view_name, MEASURES[view_name][1])
		if view_name == "strength": _note(measure, "resin_panel.note.density", "ResinNoteDensity")
		choices["measure_" + view_name] = _dropdown(View.row(measure), "ResinMeasureSource_" + view_name)
		_action_button(measure, MEASURES[view_name][1], "ResinMeasure_" + view_name, _queue_measure.bind(view_name))

	col.add_child(HSeparator.new())
	col.add_child(View.label(tr("research_work.draft.title"), "NoteLabel"))
	draft_rows = View.column(col)
	draft_rows.name = "ResinDraftRows"
	draft_rows.add_theme_constant_override("separation", 2)
	draft_estimate = View.label("", "MutedLabel", true)
	draft_estimate.name = "ResinDraftEstimate"
	col.add_child(draft_estimate)
	var actions := View.row(col)
	actions.name = "ResinDraftActions"
	View.button(actions, tr("research_work.draft.request"), request_draft).name = "ResinDraftRequest"
	View.button(actions, tr("research_work.draft.clear"), clear_draft).name = "ResinDraftClear"

	col.add_child(HSeparator.new())
	pending_line = View.label("", "NoteLabel", true)
	pending_line.name = "ResinPending"
	col.add_child(pending_line)
	results = View.column(col)
	results.name = "ResinResults"
	results.add_theme_constant_override("separation", 2)


# --- materials and containers -------------------------------------------------

func _bench() -> Dictionary:
	var bench: Variant = session.get_state().get("bench")
	return bench if bench is Dictionary else {}


static func _made(id: String) -> int:
	var parts := id.split("-")
	return int(parts[2]) if parts.size() == 4 and parts[2].is_valid_int() else 0


## The stocks in their order, then what was made, in the order made; what the
## bench uses by itself is left out.
static func _ordered(entries: Array) -> Array:
	var items: Array = entries.filter(func(item: Dictionary): return not str(item.tag) in HIDDEN)
	items.sort_custom(func(a: Dictionary, b: Dictionary):
		var x := [STOCK_ORDER.find(str(a.tag)) if STOCK_ORDER.has(str(a.tag)) else STOCK_ORDER.size(), _made(str(a.id)), str(a.id)]
		var y := [STOCK_ORDER.find(str(b.tag)) if STOCK_ORDER.has(str(b.tag)) else STOCK_ORDER.size(), _made(str(b.id)), str(b.id)]
		return x < y)
	return items


func _item(id: String) -> Dictionary:
	for item: Dictionary in source_items:
		if str(item.id) == id: return item
	return {}


## The containers with one of `tags` (also the made ones with a role the same
## name), after the `auto` kinds (the newest of a kind when the step runs,
## also one the same work makes first).
func _fill(control: OptionButton, tags: Array, auto: Array = [], first: String = "", none_text: String = "") -> void:
	var previous := str(View.value(control)) if control.item_count > 0 and control.selected >= 0 else ""
	control.clear()
	if not none_text.is_empty(): View.add_option(control, none_text, "")
	for tag: String in auto:
		View.add_option(control, container_name(tag), "auto:" + tag)
	for item: Dictionary in source_items:
		if tags.is_empty() or str(item.tag) in tags:
			View.add_option(control, str(item.name), str(item.id))
	if not previous.is_empty(): View.choose(control, previous)
	elif not first.is_empty(): View.choose(control, first)
	if control.selected < 0 and control.item_count > 0: control.select(0)
	control.tooltip_text = control.get_item_text(control.selected) if control.selected >= 0 else ""


func _render_sources(bench: Dictionary) -> void:
	var items: Array = _ordered(bench.get("lots", []))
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
		var name := View.label(str(item.name), "MutedLabel", true)
		name.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		line.add_child(name)
		if item.get("kg") != null:
			var mass := View.label(Bar.grouped("%.1f" % (float(item.kg) * 1000.0)) + " g", "MonoLabel")
			mass.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
			line.add_child(mass)
	_fill(choices["distill"], ["broadleaf_wood", "conifer_wood"], [], "resin-conifer-wood")
	_fill(choices["oxidize"], ["methanol"], [], "resin-methanol")
	_fill(choices["hexa"], FORMALIN_TAGS, ["formalin_made"], "resin-formalin")
	_fill(choices["condense_phenol"], ["phenol"], [], "resin-phenol")
	_fill(choices["condense_formalin"], FORMALIN_TAGS, ["formalin_made"], "resin-formalin")
	_fill(choices["compound"], RESIN_TAGS, ["resin"], "auto:resin")
	_fill(choices["compound_hexa"], HEXA_TAGS, [], "", tr("resin_panel.catalyst.none"))
	_fill(choices["cure"], RESIN_TAGS, ["resin"], "auto:resin")
	_fill(choices["milk"], ["skim_milk"], [], "resin-skim-milk")
	_fill(choices["harden"], ["casein"], ["casein"], "auto:casein")
	for kind: String in ["solvent", "heat", "measure_absorption", "measure_strength", "measure_insulation"]:
		_fill(choices[kind], ["resin", "plastic", "casein"], ["resin", "plastic"], "auto:resin")


# --- the draft ----------------------------------------------------------------

func _chosen(control: OptionButton) -> Array:
	if control.item_count == 0 or control.selected < 0: return ["", ""]
	var id := str(View.value(control))
	var item := _item(id)
	return [id, str(item.name) if not item.is_empty() else control.get_item_text(control.selected)]


func _queue_source(kind: String) -> void:
	var chosen := _chosen(source_choice)
	add_step({"kind": kind, "name": chosen[1], "lot": chosen[0]})


func _celsius(kind: String) -> float:
	return float(View.value(temperatures[kind]))


func _queue_distill() -> void:
	var chosen := _chosen(choices["distill"])
	add_step({"kind": "distill", "name": chosen[1], "wood": chosen[0], "grams": snappedf(grams["distill"].value, 1.0), "temperature_c": _celsius("distill")})


func _queue_oxidize() -> void:
	var chosen := _chosen(choices["oxidize"])
	add_step({"kind": "oxidize", "name": chosen[1], "methanol": chosen[0], "grams": snappedf(grams["oxidize"].value, 1.0), "temperature_c": _celsius("oxidize")})


func _queue_hexa() -> void:
	var chosen := _chosen(choices["hexa"])
	add_step({"kind": "hexa", "name": chosen[1], "formalin": chosen[0], "grams": snappedf(grams["hexa"].value, 1.0), "ammonia_grams": snappedf(grams["hexa_ammonia"].value, 1.0)})


func _queue_condense() -> void:
	var phenol := _chosen(choices["condense_phenol"])
	var formalin := _chosen(choices["condense_formalin"])
	add_step({"kind": "condense", "name": phenol[1], "phenol": phenol[0], "grams": snappedf(grams["condense"].value, 1.0),
		"formalin": formalin[0], "formalin_name": formalin[1], "ratio": snappedf(ratio.value, 0.01),
		"catalyst": str(View.value(catalyst)), "temperature_c": _celsius("condense")})


func _queue_compound() -> void:
	var chosen := _chosen(choices["compound"])
	var step := {"kind": "compound", "name": chosen[1], "resin": chosen[0], "grams": snappedf(grams["compound"].value, 1.0), "filler_percent": snappedf(filler.value, 0.1)}
	var hexa := _chosen(choices["compound_hexa"])
	if not str(hexa[0]).is_empty():
		step["hexa"] = hexa[0]
		step["hexa_name"] = hexa[1]
		step["hexa_grams"] = snappedf(grams["compound_hexa"].value, 0.1)
	add_step(step)


func _queue_cure() -> void:
	var chosen := _chosen(choices["cure"])
	if cure_pressure.selected < 0 or cure_minutes.selected < 0: return
	add_step({"kind": "cure", "name": chosen[1], "mix": chosen[0], "temperature_c": _celsius("cure"),
		"pressure_atm": float(View.value(cure_pressure)), "minutes": float(View.value(cure_minutes))})


func _queue_milk() -> void:
	var chosen := _chosen(choices["milk"])
	add_step({"kind": "milk", "name": chosen[1], "milk": chosen[0], "grams": snappedf(grams["milk"].value, 1.0),
		"acid_grams": snappedf(grams["milk_acid"].value, 0.1), "temperature_c": _celsius("milk")})


func _queue_harden() -> void:
	var chosen := _chosen(choices["harden"])
	if harden_bath.selected < 0 or harden_days.selected < 0: return
	add_step({"kind": "harden", "name": chosen[1], "casein": chosen[0], "grams": snappedf(grams["harden"].value, 0.1),
		"formalin": str(View.value(harden_bath)), "bath_grams": snappedf(grams["harden_bath"].value, 1.0),
		"days": float(View.value(harden_days)), "temperature_c": _celsius("harden")})


func _queue_solvent() -> void:
	var chosen := _chosen(choices["solvent"])
	add_step({"kind": "solvent", "name": chosen[1], "lot": chosen[0], "solvent": str(View.value(solvent_choice))})


func _queue_heat() -> void:
	var chosen := _chosen(choices["heat"])
	add_step({"kind": "heat", "name": chosen[1], "lot": chosen[0], "temperature_c": _celsius("heat")})


func _queue_measure(view_name: String) -> void:
	var chosen := _chosen(choices["measure_" + view_name])
	add_step({"kind": "measure", "name": chosen[1], "lot": chosen[0], "view": view_name})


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


## The draft as the session reads it.
func _draft_steps() -> Array:
	var steps: Array = []
	for step: Dictionary in draft:
		var copy := step.duplicate(true)
		for extra: String in ["name", "formalin_name", "hexa_name"]:
			copy.erase(extra)
		steps.append(copy)
	return steps


## A step's work key and its name.
static func step_entry(step: Dictionary) -> Array:
	var kind := StudyColumn.kind_of(step)
	if kind == "measure": return MEASURES.get(str(step.get("view", "absorption")), MEASURES.absorption)
	return STEPS[kind]


static func draft_action(steps: Array) -> String:
	for main: String in WORK_ORDER:
		for step: Dictionary in steps:
			if StudyColumn.kind_of(step) == main: return str(step_entry(step)[0])
	return "resin_observe"


func request_draft() -> Dictionary:
	if draft.is_empty(): return {"ok": false}
	var steps := _draft_steps()
	var response := _request(steps, draft_action(steps), find_child("ResinDraftActions", true, false))
	if response.get("ok", false):
		draft.clear()
		_render_draft()
	return response


## 「温度 %d ℃」 and the others a step carries.
static func conditions_text(step: Dictionary) -> String:
	var parts: Array[String] = []
	if step.has("temperature_c"): parts.append(str(TranslationServer.translate("salt_panel.input.temperature")) % int(round(float(step.temperature_c))))
	if step.has("pressure_atm"):
		var atm := float(step.pressure_atm)
		parts.append(str(TranslationServer.translate("resin_panel.pressure.normal")) if atm <= 1.0 else str(TranslationServer.translate("resin_panel.pressure.raised")) % Metallurgy._number_text(atm))
	if step.has("minutes"): parts.append(str(TranslationServer.translate("elec_panel.input.minutes")) % str(int(round(float(step.minutes)))))
	if step.has("days"): parts.append(str(TranslationServer.translate("resin_panel.input.days")) % int(round(float(step.days))))
	return "　".join(PackedStringArray(parts))


func _step_text(step: Dictionary) -> String:
	var kind := str(step.kind)
	var parts: Array[String] = [tr(str(step_entry(step)[1])), str(step.get("name", ""))]
	if step.has("grams"): parts.append(grams_text(float(step.grams)))
	match kind:
		"hexa":
			parts.append(tr("fertilizer_panel.name.ammonia_liquor") + " " + grams_text(float(step.ammonia_grams)))
		"condense":
			parts.append(str(step.get("formalin_name", "")))
			parts.append(tr("resin_panel.input.ratio") % Metallurgy._number_text(float(step.ratio)))
			parts.append(tr("resin_panel.input.catalyst") + " " + tr(CATALYST_KEYS[str(step.catalyst)]))
		"compound":
			parts.append(tr("resin_panel.input.filler") % Metallurgy._number_text(float(step.filler_percent)))
			if step.has("hexa"): parts.append(str(step.get("hexa_name", "")) + " " + grams_text(float(step.hexa_grams)))
		"milk":
			parts.append(tr("resin_panel.material.acetic_acid") + " " + grams_text(float(step.acid_grams)))
		"harden":
			parts.append(tr("resin_panel.input.bath") % ("20" if str(step.formalin) == "resin-formalin-20" else "40") + " " + grams_text(float(step.bath_grams)))
		"solvent":
			parts.append(tr("location_study.material_name.water") if str(step.solvent) == "water" else tr("resin_panel.material.methanol"))
	parts.append(conditions_text(step))
	return "　".join(PackedStringArray(parts.filter(func(p: String): return not p.is_empty())))


func _render_draft() -> void:
	View.clear(draft_rows)
	for index in draft.size():
		var line := View.row(draft_rows)
		line.name = "ResinDraftStep_%d" % (index + 1)
		var text := View.label(tr("research_work.draft.number") % (index + 1) + " " + _step_text(draft[index]), "MonoLabel", true)
		text.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		line.add_child(text)
		View.button(line, tr("research_work.draft.remove"), remove_step.bind(index)).name = "ResinDraftRemove_%d" % (index + 1)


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
	scroll.name = "ResinNotebookScroll"
	var right := View.column(scroll)
	right.add_theme_constant_override("separation", 5)
	study_column = StudyColumn.new(_study_spec())
	study_column.build(right)
	_alias_study_column()
	# Which quantity the prediction names (the bench measures three).
	target_choice = OptionButton.new()
	target_choice.name = "ResinPredictTarget"
	target_choice.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	target_choice.custom_minimum_size = Vector2(100, 28)
	right.add_child(target_choice)
	for target: String in TARGETS:
		View.add_option(target_choice, tr(TARGET_KEYS[target]), target)
	target_choice.item_selected.connect(func(_i: int): select_target(str(View.value(target_choice))))
	right.move_child(target_choice, study_column.predicted_label.get_index())
	right.add_child(HSeparator.new())
	records = View.column(right)
	records.name = "ResinRecords"
	records.add_theme_constant_override("separation", 6)


## The number a prediction of `target` is entered in.
static func number_spec(target: String) -> Dictionary:
	match target:
		"absorption":
			return {"spin": {"min": 0.0, "max": 20.0, "step": 0.01, "suffix": " %", "value": 0.5},
				"tolerance": {"min": 0.01, "max": 5.0, "step": 0.01, "suffix": " %", "value": 0.05},
				"label": func(v: float): return str(TranslationServer.translate("resin_panel.predict.absorption")) % ("%.2f" % v),
				"statement": func(v: float): return SavedText.resin_prediction_absorption(v),
				"unit": func(): return "Fraction", "scale": func(): return 0.01}
		"tensile":
			return {"spin": {"min": 1.0, "max": 120.0, "step": 0.1, "suffix": "", "value": 30.0},
				"tolerance": {"min": 0.1, "max": 20.0, "step": 0.1, "suffix": "", "value": 2.0},
				"label": func(v: float): return str(TranslationServer.translate("resin_panel.predict.tensile")) % ("%.1f" % v),
				"statement": func(v: float): return SavedText.resin_prediction_tensile(v),
				"unit": func(): return "Pascal", "scale": func(): return 1.0e6}
	return {"spin": {"min": 0.5, "max": 2.5, "step": 0.01, "suffix": "", "value": 1.3},
		"tolerance": {"min": 0.01, "max": 0.5, "step": 0.01, "suffix": "", "value": 0.05},
		"label": func(v: float): return str(TranslationServer.translate("resin_panel.predict.gravity")) % ("%.2f" % v),
		"statement": func(v: float): return SavedText.resin_prediction_gravity(v),
		"unit": func(): return "KilogramPerCubicMetre", "scale": func(): return 1000.0}


func select_target(target: String) -> void:
	if target not in TARGETS: return
	_target = target
	View.choose(target_choice, target)
	study_column.spec["number"] = number_spec(target)
	StudyColumn.configure(study_column.predicted, study_column.spec.number.spin)
	StudyColumn.configure(study_column.tolerance, study_column.spec.number.tolerance)
	study_column.render()


## What the shared research column needs of this screen (NOTE2d).
func _study_spec() -> Dictionary:
	return {
		"names": {"claim": "ResinClaim", "add": "ResinAddClaim", "predicted": "ResinPredicted", "tolerance": "ResinTolerance", "predict": "ResinPredict", "role": "ResinEvidenceRole", "link": "ResinEvidence", "stage": "ResinStage", "limits": "ResinLimits"},
		"claim_id": _claim_id,
		"set_claim": func(id: int): session.set_claim(id),
		"result": _notebook_result,
		"own": record_is_resin,
		"source": evidence_source,
		"line": func(measured: Dictionary): return reading_line(measured, str(measured.get("vessel", ""))),
		"number": number_spec("gravity"),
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


func _claim() -> Dictionary:
	return study_column.claim_item()


func _notebook_result(response: Dictionary) -> Dictionary:
	status.text = "" if response.get("ok", false) else str(response.get("error", {}).get("message", ""))
	refresh()
	return response


## A record of this bench: one of its operations.
static func record_is_resin(record: Dictionary) -> bool:
	for step: Dictionary in record.get("steps", []):
		var operation: Variant = step.get("operation")
		if operation is Dictionary and not operation.is_empty() and str(operation.keys()[0]) in OPERATIONS:
			return true
	return false


## The instrument the chosen prediction is read from.
func _target_instrument() -> String:
	match _target:
		"absorption": return ABSORPTION
		"tensile": return TENSILE
	return DENSITY


## The newest record's measurement of the quantity the prediction names.
func evidence_source() -> Dictionary:
	if NotebookWorkspace.notebook == null: return {}
	var listed: Array = NotebookWorkspace.notebook.get_state().get("records", [])
	for index in range(listed.size() - 1, -1, -1):
		var record: Dictionary = listed[index]
		if not record_is_resin(record): continue
		for step_index in range(record.steps.size() - 1, -1, -1):
			var step: Dictionary = record.steps[step_index]
			var operation: Variant = step.operation
			if not operation is Dictionary or not operation.has("MeasureResinPiece"): continue
			var measured: Array = step.report.get("measurements", [])
			for datum in measured.size():
				if str(measured[datum].get("instrument", "")) == _target_instrument():
					return {"source": {"record": record.metadata.id, "step": step_index, "datum": {"Measurement": datum}}, "rationale": SavedText.RESIN_STRENGTH if _target != "absorption" else SavedText.RESIN_ABSORPTION}
	return {}


func _record_dates() -> Dictionary:
	return SandboxWorkspace.session.research_record_dates() if SandboxWorkspace.active and SandboxWorkspace.session != null and SandboxWorkspace.session.has_method("research_record_dates") else {}


func _own_records() -> Array:
	if NotebookWorkspace.notebook == null: return []
	return NotebookWorkspace.notebook.get_state().get("records", []).filter(record_is_resin)


func _render_records() -> void:
	View.clear(records)
	var notebook: RefCounted = NotebookWorkspace.notebook
	if notebook == null: return
	var dates := _record_dates()
	var shown := 0
	var listed: Array = notebook.get_state().get("records", [])
	for index in range(listed.size() - 1, -1, -1):
		var record: Dictionary = listed[index]
		if not record_is_resin(record): continue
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
				box.add_child(View.label(reading_line(reading, str(reading.get("vessel", ""))), "MonoLabel", true))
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
	for _i in range(2): await get_tree().process_frame
	if is_instance_valid(_operations_scroll) and is_instance_valid(results):
		_operations_scroll.scroll_vertical = maxi(0, int(results.position.y) - 8)


func _line(parent: Control, text: String, variation: String, node_name: String) -> void:
	if text.is_empty(): return
	var label := View.label(text, variation, true)
	label.name = node_name
	parent.add_child(label)


## One step of a work: what was done (with its conditions), what was read
## and what was seen.
func _render_entry(group: Control, entry: Dictionary, prefix: String, action: String) -> void:
	var kind := str(entry.get("kind", ""))
	if STEPS.has(kind):
		var op := tr(STEPS[kind][1])
		if kind == "measure":
			for view_name: String in MEASURES:
				if str(MEASURES[view_name][0]) == action: op = tr(MEASURES[view_name][1])
		var set_to: Variant = entry.get("set")
		if set_to is Dictionary: op += "　" + conditions_text(set_to)
		_line(group, op, "MutedLabel", prefix + "Op")
	var number := 0
	for reading: Dictionary in entry.get("readings", []):
		number += 1
		var instrument := str(reading.get("instrument", ""))
		_line(group, reading_line(reading, str(reading.get("at", ""))), "MonoLabel", "%sReading_%d_%s" % [prefix, number, instrument.replace("-", "_")])
	number = 0
	for seen: Dictionary in entry.get("seen", []):
		number += 1
		var vessel: Dictionary = seen.get("vessel", {})
		var name := container_name(str(vessel.get("tag", "")), vessel.get("number"))
		# What a trial shows is its result: in the body font, not as a note.
		_line(group, seen_text(name, str(seen.get("trial", "")), str(seen.get("appearance", "")), str(seen.get("code", "")), str(vessel.get("tag", ""))), "", "%sSeen_%d" % [prefix, number])


## 「%s（第 %d 日）」 with the day the work's record was completed.
func _batch_heading(batch: Dictionary, own: Array, dates: Dictionary) -> String:
	var action := str(batch.get("action", ""))
	var work_name := tr("research_work.job.panel_name") % [tr("polymer_panel.title"), SavedText.action_name(action)]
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
		group.name = "ResinBatch_%d" % index
		group.add_theme_constant_override("separation", 2)
		_line(group, _batch_heading(batches[index], own, dates), "NoteLabel", "ResinBatchHeading_%d" % index)
		var number := 0
		for entry: Dictionary in batches[index].get("steps", []):
			number += 1
			_render_entry(group, entry, "Resin%d_%d_" % [index, number], str(batches[index].get("action", "")))
