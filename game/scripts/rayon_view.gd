extends VBoxContainer
## POLY1d-3 (docs/design/pet1-petroleum-polymers.md 「POLY1d-3 の文言」): the
## 「再生セルロース」 tab of the 「高分子の実験」 screen. Three columns as the
## resin tab's — materials and containers (left); cooking wood, purifying
## pulp, carbon disulfide, steeping, xanthation, ripening, spinning rayon,
## casting cellophane, the cuprammonium liquor and the tests, the draft queue
## and the results grouped by work (centre); the research notebook (right,
## the shared `StudyColumn`). The native CelluloseLabSession owns the bench
## and its chemistry and returns only names' codes, readings and what is
## seen; this script renders its state and drafts. Its research work,
## estimates and locks use the key "cellulose".

const KEY := "cellulose"
const View = preload("res://scripts/research_notebook.gd")
const StudyColumn = preload("res://scripts/study_column.gd")
const Work = preload("res://scripts/research_panel_work.gd")
const SavedText = preload("res://scripts/saved_text.gd")
const Metallurgy = preload("res://scripts/metallurgy_panel.gd")
const Bar = preload("res://scripts/sandbox_bar.gd")

const KEEP := ["RayonSamplesScroll", "RayonOperationsScroll", "RayonNotebookScroll"]
## The names of the containers by the role the bench gives them.
const KINDS := {
	"broadleaf_wood": "resin_panel.material.wood_broadleaf",
	"conifer_wood": "resin_panel.material.wood_conifer",
	"charcoal": "resin_panel.material.charcoal",
	"dissolving_pulp": "works.item.dissolving_pulp",
	"cs2": "works.item.carbon_disulfide",
	"pulp": "works.item.unbleached_pulp",
	"dissolving": "works.item.dissolving_pulp",
	"alkali": "rayon_panel.material.alkali_cellulose",
	"xanthate": "rayon_panel.material.xanthate",
	"viscose": "rayon_panel.material.viscose",
	"cuoxam": "rayon_panel.material.cuprammonium_dope",
	"rayon": "works.item.rayon_fiber",
	"film": "works.item.cellophane",
}
## What the lot in a container is, by the code the bench gives.
const MATERIALS := {
	"wood_broadleaf": "resin_panel.material.wood_broadleaf",
	"wood_conifer": "resin_panel.material.wood_conifer",
	"charcoal": "resin_panel.material.charcoal",
	"carbon_disulfide": "works.item.carbon_disulfide",
	"unbleached_pulp": "works.item.unbleached_pulp",
	"dissolving_pulp": "works.item.dissolving_pulp",
	"alkali_cellulose": "rayon_panel.material.alkali_cellulose",
	"xanthate": "rayon_panel.material.xanthate",
	"viscose": "rayon_panel.material.viscose",
	"cuprammonium_dope": "rayon_panel.material.cuprammonium_dope",
	"rayon": "works.item.rayon_fiber",
	"cellophane": "works.item.cellophane",
}
## The bench's stock container IDs.
const STOCK_IDS := {
	"cellulose-broadleaf-wood": "broadleaf_wood",
	"cellulose-conifer-wood": "conifer_wood",
	"cellulose-charcoal": "charcoal",
	"cellulose-dissolving-pulp": "dissolving_pulp",
}
const STOCK_ORDER := ["broadleaf_wood", "conifer_wood", "charcoal", "dissolving_pulp"]
## Containers that hold only gas or a residue: not listed.
const HIDDEN := ["offgas", "residue", "liquor", "press", "bath", "effluent", "recovery", "piece", "received"]
const WOOD_TAGS := ["broadleaf_wood", "conifer_wood"]
const PULP_TAGS := ["pulp", "dissolving_pulp", "dissolving"]
const DISSOLVING_TAGS := ["dissolving_pulp", "dissolving"]
const TEST_TAGS := ["rayon", "film", "viscose", "cuoxam"]
## Draft step kinds -> [work action key, name].
const STEPS := {
	"cook_sulfite": ["cellulose_cook_sulfite", "rayon_panel.op.cook_sulfite"],
	"cook_soda": ["cellulose_cook_soda", "rayon_panel.op.cook_soda"],
	"purify": ["cellulose_purify", "rayon_panel.op.purify_pulp"],
	"cs2_retort": ["cellulose_cs2_retort", "rayon_panel.op.make_cs2_retort"],
	"cs2_electric": ["cellulose_cs2_electric", "rayon_panel.op.make_cs2_electric"],
	"steep": ["cellulose_steep", "rayon_panel.op.steep_and_age"],
	"xanthate": ["cellulose_xanthate", "rayon_panel.op.xanthate"],
	"ripen": ["cellulose_ripen", "rayon_panel.op.dissolve_and_ripen"],
	"spin_viscose": ["cellulose_spin_viscose", "rayon_panel.op.spin_viscose_rayon"],
	"cast": ["cellulose_cast", "rayon_panel.op.cast_cellophane"],
	"cupra": ["cellulose_cupra", "rayon_panel.op.prepare_cuprammonium"],
	"spin_cupra": ["cellulose_spin_cupra", "rayon_panel.op.spin_cuprammonium"],
	"test": ["cellulose_test", "rayon_panel.op.test_properties"],
	"weigh": ["cellulose_weigh", "organic_panel.weigh"],
	"observe": ["cellulose_observe", "ceramics_panel.observe"],
}
## What the session reads for each draft kind (`cook_*` and `cs2_*` are one
## step of the session with a method or a route).
const SESSION_KINDS := {"cook_sulfite": "cook", "cook_soda": "cook", "cs2_retort": "cs2", "cs2_electric": "cs2"}
## The first of these among the draft's steps names the work (the session
## does the same).
const WORK_ORDER := ["spin_viscose", "cast", "spin_cupra", "cupra", "ripen", "xanthate", "steep", "purify", "cook_sulfite", "cook_soda", "cs2_retort", "cs2_electric", "test", "weigh", "observe"]
const REFUSALS := {
	"input": "resin_panel.refusal.input",
	"instrument": "resin_panel.refusal.input",
	"short": "resin_panel.refusal.short",
	"kind": "resin_panel.refusal.kind",
	"container": "resin_panel.refusal.busy",
	"container_busy": "resin_panel.refusal.busy",
	"temperature": "resin_panel.refusal.temperature",
	"gel": "rayon_panel.refusal.gel",
	"unripe": "rayon_panel.refusal.unripe",
	"wood_kind": "rayon_panel.refusal.wood_kind",
}
## What is seen of a lot, by the bench's appearance code.
const LOOKS := {
	"timber_billet": "rayon_panel.look.timber",
	"clear_volatile_liquid": "rayon_panel.look.clear_liquid",
	"sulfite_unbleached_sheet": "rayon_panel.look.brown_pulp",
	"soda_unbleached_sheet": "rayon_panel.look.brown_pulp",
	"white_dissolving_sheet": "rayon_panel.look.white_pulp",
	"alkali_cellulose_crumbs": "rayon_panel.look.alkali_crumbs",
	"orange_xanthate_crumbs": "rayon_panel.look.xanthate_crumbs",
	"amber_viscous_dope": "rayon_panel.look.viscose",
	"gelled_viscose_mass": "rayon_panel.look.gel",
	"deep_blue_cuoxam_dope": "rayon_panel.look.blue_liquid",
	"lustrous_viscose_yarn": "rayon_panel.look.yarn",
	"fine_cuoxam_yarn": "rayon_panel.look.yarn",
	"brittle_clear_film": "rayon_panel.look.brittle_film",
	"flexible_cellophane_film": "rayon_panel.look.flexible_film",
	"spent_liquor": "rayon_panel.look.spent_liquor",
}
## What an identification test shows, by the bench's verdict code.
const VERDICTS := {
	"acid_reddish_brown": "rayon_panel.seen.acid_reddish_brown",
	"acid_yellow_brown": "rayon_panel.seen.acid_yellow_brown",
	"no_specific_color": "rayon_panel.seen.acid_none",
	"insol_120_dissolves_135": "rayon_panel.seen.thiocyanate_dissolves",
	"insoluble_thiocyanate": "rayon_panel.seen.thiocyanate_insoluble",
	"rapid_flame_paper_odor": "rayon_panel.seen.burns_paper",
}
## The trials that are identification tests (their verdict is the result).
const IDENTIFY_TRIALS := ["conc_h2so4", "ca_thiocyanate_70c", "flame_and_odor"]
const BALANCE := "cellulose-balance"
const THERMOMETER := "cellulose-thermometer"
const TENSILE := "cellulose-tensile-tester"
const WET_TENSILE := "cellulose-wet-tensile-tester"
const ELONGATION := "cellulose-elongation-tester"
const SALT := "cellulose-salt-tester"
const DS := "cellulose-ds-meter"
const DENSITY := "cellulose-density-meter"
## Pa per g/denier at the bench's nominal specific gravity 1.50
## (1 gf = 0.00980665 N, 1 denier = 1 g / 9000 m, 1500 kg/m³).
const PA_PER_G_DEN := 1.5 * 1000.0 * 0.00980665 * 9000000.0
const SHOWN_BATCHES := 3
## The two quantities a prediction may name.
const TARGETS := ["wet", "gravity"]
const TARGET_KEYS := {"wet": "rayon_panel.target.wet", "gravity": "rayon_panel.target.gravity"}
const OPERATIONS := ["PourCellulose", "WeighCellulose", "MakeCs2Cellulose", "CookPulpCellulose", "PurifyPulpCellulose", "SteepAgeCellulose", "XanthateCellulose", "DissolveRipenCellulose", "SpinViscoseRayonCellulose", "CastCellophaneCellulose", "PrepareCuprammoniumCellulose", "SpinCuprammoniumCellulose", "MeasureCellulose", "TestCelluloseIdentification", "ObserveCellulose"]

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
var inputs := {}
var temperatures := {}
var hours_choice := {}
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
var _target := "wet"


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


## The name of a container ID `cellulose-<tag>-<step>-<number>` or of a stock
## (the research notebook has only the ID).
static func id_name(id: String) -> String:
	if STOCK_IDS.has(id): return container_name(STOCK_IDS[id])
	var parts := id.split("-")
	if parts.size() == 4 and parts[0] == "cellulose" and KINDS.has(parts[1]) and parts[3].is_valid_int():
		return container_name(parts[1], int(parts[3]))
	return ""


static func refusal_text(response: Dictionary) -> String:
	var error: Dictionary = response.get("error", {})
	var code := str(error.get("code", ""))
	if str(error.get("kind", "")) == "cellulose_lab" and REFUSALS.has(code):
		return str(TranslationServer.translate(REFUSALS[code]))
	return Work.ResearchJobs.refusal_text(response)


## What a look, a test or an identification shows, after the container's name.
static func seen_text(name: String, trial: String, appearance: String, code: String) -> String:
	var said := ""
	if trial in IDENTIFY_TRIALS:
		if VERDICTS.has(code): said = str(TranslationServer.translate(VERDICTS[code]))
	elif LOOKS.has(appearance):
		said = str(TranslationServer.translate(LOOKS[appearance]))
	if said.is_empty(): return ""
	return name + "　" + said


## A tenacity of the bench's reading in Pa as g/denier.
static func tenacity(pascal: float) -> float:
	return pascal / PA_PER_G_DEN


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
		TENSILE:
			text = str(TranslationServer.translate("rayon_panel.reading.dry")) % ("%.2f" % tenacity(value))
		WET_TENSILE:
			text = str(TranslationServer.translate("rayon_panel.reading.wet")) % ("%.2f" % tenacity(value))
		ELONGATION:
			text = str(TranslationServer.translate("rayon_panel.reading.elongation")) % ("%.1f" % (value * 100.0))
		DENSITY:
			text = str(TranslationServer.translate("rayon_panel.reading.gravity")) % ("%.2f" % value)
		DS:
			text = str(TranslationServer.translate("rayon_panel.reading.ds")) % ("%.2f" % value)
		SALT:
			text = str(TranslationServer.translate("rayon_panel.reading.salt")) % ("%.1f" % (value * 100.0))
		_:
			text = View.quantity_text(reading)
	var head := id_name(at)
	return text if head.is_empty() else head + "　" + text


func _ready() -> void:
	add_theme_constant_override("separation", 8)
	session = NotebookWorkspace.ensure_cellulose()
	session.open_bench()
	var body := View.row(self)
	body.size_flags_vertical = Control.SIZE_EXPAND_FILL
	body.add_theme_constant_override("separation", 10)
	_build_samples(body)
	_build_operations(body)
	_build_notebook(body)
	status = View.label("", "DangerLabel", true)
	status.name = "RayonStatus"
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


func _check(parent: Control, key: String, node_name: String, pressed: bool = false) -> CheckBox:
	var box := CheckBox.new()
	box.name = node_name
	box.text = tr(key)
	box.button_pressed = pressed
	box.toggled.connect(func(_on: bool):
		if not draft.is_empty(): _refresh_estimates())
	parent.add_child(box)
	return box


func _build_samples(parent: Control) -> void:
	var frame := View.panel(parent, tr("ceramics_panel.column.samples"), 346)
	var scroll := View.scrollbox(frame)
	scroll.name = "RayonSamplesScroll"
	var left := View.column(scroll)
	left.add_theme_constant_override("separation", 5)
	source_choice = _dropdown(left, "RayonSources")
	var row := View.row(left)
	row.add_theme_constant_override("separation", 4)
	View.button(row, tr("ceramics_panel.observe"), _queue_source.bind("observe")).name = "RayonObserve"
	View.button(row, tr("organic_panel.weigh"), _queue_source.bind("weigh")).name = "RayonWeigh"
	left.add_child(HSeparator.new())
	container_list = View.column(left)
	container_list.name = "RayonContainers"
	container_list.add_theme_constant_override("separation", 2)


func _operation(parent: Control, kind: String) -> VBoxContainer:
	if parent.get_child_count() > 0: parent.add_child(HSeparator.new())
	var box := View.column(parent)
	box.name = "RayonOp_" + kind
	box.add_theme_constant_override("separation", 4)
	box.add_child(View.label(tr(STEPS[kind][1]), "SectionTitle"))
	return box


func _note(parent: Control, key: String, node_name: String) -> void:
	var note := View.label(tr(key), "MutedLabel", true)
	note.name = node_name
	parent.add_child(note)


func _action_button(parent: Control, kind: String, node_name: String, action: Callable) -> void:
	View.button(parent, tr(STEPS[kind][1]), action).name = node_name


## A choice from the bench's list of Celsius degrees with the label `key`.
func _celsius_choice(parent: Control, node_name: String, key: String, limit_key: String, wanted: float) -> OptionButton:
	var choice := _dropdown(parent, node_name)
	for celsius: Variant in _limits().get(limit_key, []):
		View.add_option(choice, tr(key) % int(round(float(celsius))), float(celsius))
	View.choose(choice, wanted)
	if choice.selected < 0 and choice.item_count > 0: choice.select(0)
	return choice


## A choice from the bench's list of hours with the label `key`.
func _hours_choice(parent: Control, node_name: String, key: String, limit_key: String, wanted: float) -> OptionButton:
	var choice := _dropdown(parent, node_name)
	for hours: Variant in _limits().get(limit_key, []):
		View.add_option(choice, tr(key) % int(round(float(hours))), float(hours))
	View.choose(choice, wanted)
	if choice.selected < 0 and choice.item_count > 0: choice.select(0)
	return choice


func _range(key: String) -> Dictionary:
	return _limits().get(key, {"min": 0.0, "max": 100.0, "step": 1.0, "default": 10.0})


func _build_operations(parent: Control) -> void:
	var frame := View.panel(parent, tr("metallurgy_panel.column.operations"), 500)
	frame.get_parent().size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_operations_scroll = View.scrollbox(frame)
	_operations_scroll.name = "RayonOperationsScroll"
	var col := View.column(_operations_scroll)
	col.add_theme_constant_override("separation", 5)
	var operations := View.column(col)
	operations.add_theme_constant_override("separation", 5)
	var limits := _limits()
	var charge: Array = limits.get("charge_g", [5.0, 10000.0])
	var sample: Array = limits.get("sample_g", [2.0, 2000.0])

	var cook_sulfite := _operation(operations, "cook_sulfite")
	choices["cook_sulfite"] = _dropdown(_labelled_row(cook_sulfite, "rayon_panel.input.wood_lot"), "RayonCookSulfiteWood")
	grams["cook_sulfite"] = _grams_row(cook_sulfite, "RayonCookSulfiteGrams", float(charge[0]), float(charge[1]), 1.0, 1000.0)
	var liquor := _range("liquor_kg")
	inputs["liquor"] = _labelled_spin(cook_sulfite, "rayon_panel.input.sulfite_acid", "RayonLiquor", float(liquor.min), float(liquor.max), float(liquor.step), float(liquor.default))
	var limestone := _range("limestone_g")
	inputs["limestone"] = _labelled_spin(cook_sulfite, "rayon_panel.input.limestone", "RayonLimestone", float(limestone.min), float(limestone.max), float(limestone.step), float(limestone.default))
	temperatures["cook_sulfite"] = _celsius_choice(cook_sulfite, "RayonCookSulfiteTemperature", "salt_panel.input.temperature", "cook_temperatures_c", 140.0)
	hours_choice["cook_sulfite"] = _hours_choice(cook_sulfite, "RayonCookSulfiteHours", "rayon_panel.input.cook_hours", "cook_hours", 8.0)
	_action_button(cook_sulfite, "cook_sulfite", "RayonCookSulfite", _queue_cook.bind("sulfite"))

	var cook_soda := _operation(operations, "cook_soda")
	choices["cook_soda"] = _dropdown(_labelled_row(cook_soda, "rayon_panel.input.wood_lot"), "RayonCookSodaWood")
	grams["cook_soda"] = _grams_row(cook_soda, "RayonCookSodaGrams", float(charge[0]), float(charge[1]), 1.0, 1000.0)
	var soda := _range("soda_percent")
	inputs["soda"] = _labelled_spin(cook_soda, "rayon_panel.input.naoh_wt_pct", "RayonSodaPercent", float(soda.min), float(soda.max), float(soda.step), float(soda.default))
	temperatures["cook_soda"] = _celsius_choice(cook_soda, "RayonCookSodaTemperature", "salt_panel.input.temperature", "cook_temperatures_c", 170.0)
	hours_choice["cook_soda"] = _hours_choice(cook_soda, "RayonCookSodaHours", "rayon_panel.input.cook_hours", "cook_hours", 6.0)
	_action_button(cook_soda, "cook_soda", "RayonCookSoda", _queue_cook.bind("soda"))

	var purify := _operation(operations, "purify")
	choices["purify"] = _dropdown(View.row(purify), "RayonPurifySource")
	grams["purify"] = _grams_row(purify, "RayonPurifyGrams", float(sample[0]), float(charge[1]), 1.0, 300.0)
	_action_button(purify, "purify", "RayonPurify", _queue_purify)

	var cs2 := _operation(operations, "cs2_retort")
	cs2.get_child(0).text = tr("rayon_panel.op.make_cs2_retort") + " / " + tr("rayon_panel.op.make_cs2_electric")
	_note(cs2, "rayon_panel.note.cs2", "RayonNoteCs2")
	choices["cs2"] = _dropdown(View.row(cs2), "RayonCs2Source")
	grams["cs2"] = _grams_row(cs2, "RayonCs2Grams", float(charge[0]), float(charge[1]), 1.0, 425.0)
	temperatures["cs2"] = _celsius_choice(cs2, "RayonCs2Temperature", "salt_panel.input.temperature", "cs2_temperatures_c", 850.0)
	_action_button(cs2, "cs2_retort", "RayonCs2Retort", _queue_cs2.bind("retort"))
	_action_button(cs2, "cs2_electric", "RayonCs2Electric", _queue_cs2.bind("electric"))

	var steep := _operation(operations, "steep")
	choices["steep"] = _dropdown(View.row(steep), "RayonSteepSource")
	grams["steep"] = _grams_row(steep, "RayonSteepGrams", float(sample[0]), float(charge[1]), 1.0, 350.0)
	var steep_percent := _range("steep_percent")
	inputs["steep_percent"] = _labelled_spin(steep, "rayon_panel.input.naoh_wt_pct", "RayonSteepPercent", float(steep_percent.min), float(steep_percent.max), float(steep_percent.step), float(steep_percent.default))
	temperatures["steep"] = _celsius_choice(steep, "RayonSteepTemperature", "rayon_panel.input.steep_temp_c", "steep_temperatures_c", 22.0)
	hours_choice["steep"] = _hours_choice(steep, "RayonSteepHours", "rayon_panel.input.aging_hours", "aging_hours", 48.0)
	_action_button(steep, "steep", "RayonSteep", _queue_steep)

	var xanthate := _operation(operations, "xanthate")
	_note(xanthate, "rayon_panel.note.cs2", "RayonNoteCs2Xanthate")
	choices["xanthate"] = _dropdown(View.row(xanthate), "RayonXanthateSource")
	grams["xanthate"] = _grams_row(xanthate, "RayonXanthateGrams", float(sample[0]), float(charge[1]), 1.0, 900.0)
	choices["xanthate_cs2"] = _dropdown(View.row(xanthate), "RayonXanthateCs2")
	var charge_percent := _range("cs2_percent")
	inputs["cs2_percent"] = _labelled_spin(xanthate, "rayon_panel.input.cs2_charge_pct", "RayonCs2Percent", float(charge_percent.min), float(charge_percent.max), float(charge_percent.step), float(charge_percent.default))
	_action_button(xanthate, "xanthate", "RayonXanthate", _queue_xanthate)

	var ripen := _operation(operations, "ripen")
	choices["ripen"] = _dropdown(View.row(ripen), "RayonRipenSource")
	grams["ripen"] = _grams_row(ripen, "RayonRipenGrams", float(sample[0]), float(charge[1]), 1.0, 450.0)
	var ripen_hours := _range("ripen_hours")
	inputs["ripen_hours"] = _labelled_spin(ripen, "rayon_panel.input.ripen_hours", "RayonRipenHours", float(ripen_hours.min), float(ripen_hours.max), float(ripen_hours.step), float(ripen_hours.default))
	_action_button(ripen, "ripen", "RayonRipen", _queue_ripen)

	var spin_viscose := _operation(operations, "spin_viscose")
	choices["spin_viscose"] = _dropdown(View.row(spin_viscose), "RayonSpinViscoseSource")
	grams["spin_viscose"] = _grams_row(spin_viscose, "RayonSpinViscoseGrams", float(sample[0]), float(charge[1]), 1.0, 1000.0)
	var stretch := _range("stretch_percent")
	inputs["stretch"] = _labelled_spin(spin_viscose, "rayon_panel.input.stretch_pct", "RayonStretch", float(stretch.min), float(stretch.max), float(stretch.step), float(stretch.default))
	_action_button(spin_viscose, "spin_viscose", "RayonSpinViscose", _queue_spin_viscose)

	var cast := _operation(operations, "cast")
	choices["cast"] = _dropdown(View.row(cast), "RayonCastSource")
	grams["cast"] = _grams_row(cast, "RayonCastGrams", float(sample[0]), float(charge[1]), 1.0, 700.0)
	inputs["glycerin"] = _check(cast, "rayon_panel.input.glycerin_bath", "RayonGlycerin", true)
	_action_button(cast, "cast", "RayonCast", _queue_cast)

	var cupra := _operation(operations, "cupra")
	choices["cupra"] = _dropdown(View.row(cupra), "RayonCupraSource")
	grams["cupra"] = _grams_row(cupra, "RayonCupraGrams", float(sample[0]), float(charge[1]), 1.0, 500.0)
	_action_button(cupra, "cupra", "RayonCupra", _queue_cupra)

	var spin_cupra := _operation(operations, "spin_cupra")
	_note(spin_cupra, "rayon_panel.note.cupra", "RayonNoteCupra")
	choices["spin_cupra"] = _dropdown(View.row(spin_cupra), "RayonSpinCupraSource")
	grams["spin_cupra"] = _grams_row(spin_cupra, "RayonSpinCupraGrams", float(sample[0]), float(charge[1]), 1.0, 1000.0)
	var cupra_stretch := _range("cupra_stretch_percent")
	inputs["cupra_stretch"] = _labelled_spin(spin_cupra, "rayon_panel.input.stretch_pct", "RayonCupraStretch", float(cupra_stretch.min), float(cupra_stretch.max), float(cupra_stretch.step), float(cupra_stretch.default))
	inputs["vats"] = _check(spin_cupra, "rayon_panel.input.extra_recovery_vats", "RayonVats")
	temperatures["spin_cupra"] = _celsius_choice(spin_cupra, "RayonWashTemperature", "rayon_panel.input.wash_temp_c", "wash_temperatures_c", 55.0)
	_action_button(spin_cupra, "spin_cupra", "RayonSpinCupra", _queue_spin_cupra)

	var test := _operation(operations, "test")
	choices["test"] = _dropdown(View.row(test), "RayonTestSource")
	inputs["wet"] = _check(test, "rayon_panel.input.wet_test", "RayonWet")
	_action_button(test, "test", "RayonTest", _queue_test)

	col.add_child(HSeparator.new())
	col.add_child(View.label(tr("research_work.draft.title"), "NoteLabel"))
	draft_rows = View.column(col)
	draft_rows.name = "RayonDraftRows"
	draft_rows.add_theme_constant_override("separation", 2)
	draft_estimate = View.label("", "MutedLabel", true)
	draft_estimate.name = "RayonDraftEstimate"
	col.add_child(draft_estimate)
	var actions := View.row(col)
	actions.name = "RayonDraftActions"
	View.button(actions, tr("research_work.draft.request"), request_draft).name = "RayonDraftRequest"
	View.button(actions, tr("research_work.draft.clear"), clear_draft).name = "RayonDraftClear"

	col.add_child(HSeparator.new())
	pending_line = View.label("", "NoteLabel", true)
	pending_line.name = "RayonPending"
	col.add_child(pending_line)
	results = View.column(col)
	results.name = "RayonResults"
	results.add_theme_constant_override("separation", 2)


## A line 「<label>」 over a choice's row.
func _labelled_row(parent: Control, key: String) -> HBoxContainer:
	parent.add_child(View.label(tr(key), "NoteLabel", true))
	var line := View.row(parent)
	line.add_theme_constant_override("separation", 6)
	return line


# --- materials and containers -------------------------------------------------

func _bench() -> Dictionary:
	var bench: Variant = session.get_state().get("bench")
	return bench if bench is Dictionary else {}


static func _made(id: String) -> int:
	var parts := id.split("-")
	return int(parts[2]) if parts.size() == 4 and parts[2].is_valid_int() else 0


## The stocks in their order, then what was made, in the order made; what
## holds only gas is left out.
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


## The containers with one of `tags`, after the `auto` kinds (the newest of a
## kind when the step runs, also one the same work makes first).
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
	_fill(choices["cook_sulfite"], WOOD_TAGS, [], "cellulose-conifer-wood")
	_fill(choices["cook_soda"], WOOD_TAGS, [], "cellulose-broadleaf-wood")
	_fill(choices["purify"], ["pulp"], ["pulp"], "auto:pulp")
	_fill(choices["cs2"], ["charcoal"], [], "cellulose-charcoal")
	_fill(choices["steep"], DISSOLVING_TAGS, ["dissolving"], "cellulose-dissolving-pulp")
	_fill(choices["xanthate"], ["alkali"], ["alkali"], "auto:alkali")
	_fill(choices["xanthate_cs2"], ["cs2"], ["cs2"], "auto:cs2")
	_fill(choices["ripen"], ["xanthate"], ["xanthate"], "auto:xanthate")
	_fill(choices["spin_viscose"], ["viscose"], ["viscose"], "auto:viscose")
	_fill(choices["cast"], ["viscose"], ["viscose"], "auto:viscose")
	_fill(choices["cupra"], DISSOLVING_TAGS, ["dissolving"], "cellulose-dissolving-pulp")
	_fill(choices["spin_cupra"], ["cuoxam"], ["cuoxam"], "auto:cuoxam")
	_fill(choices["test"], TEST_TAGS, ["rayon", "film"], "auto:rayon")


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


func _hours(kind: String) -> float:
	return float(View.value(hours_choice[kind]))


func _queue_cook(method: String) -> void:
	var kind := "cook_" + method
	var chosen := _chosen(choices[kind])
	var step := {"kind": kind, "name": chosen[1], "wood": chosen[0], "grams": snappedf(grams[kind].value, 1.0), "method": method, "temperature_c": _celsius(kind), "hours": _hours(kind)}
	if method == "sulfite":
		step["liquor_kg"] = snappedf(inputs.liquor.value, 0.1)
		step["limestone_grams"] = snappedf(inputs.limestone.value, 1.0)
	else:
		step["naoh_percent"] = snappedf(inputs.soda.value, 0.1)
	add_step(step)


func _queue_purify() -> void:
	var chosen := _chosen(choices["purify"])
	add_step({"kind": "purify", "name": chosen[1], "pulp": chosen[0], "grams": snappedf(grams["purify"].value, 1.0)})


func _queue_cs2(route: String) -> void:
	var chosen := _chosen(choices["cs2"])
	add_step({"kind": "cs2_" + route, "name": chosen[1], "charcoal": chosen[0], "grams": snappedf(grams["cs2"].value, 1.0), "route": route, "temperature_c": _celsius("cs2")})


func _queue_steep() -> void:
	var chosen := _chosen(choices["steep"])
	add_step({"kind": "steep", "name": chosen[1], "pulp": chosen[0], "grams": snappedf(grams["steep"].value, 1.0), "naoh_percent": snappedf(inputs.steep_percent.value, 0.1), "temperature_c": _celsius("steep"), "hours": _hours("steep")})


func _queue_xanthate() -> void:
	var chosen := _chosen(choices["xanthate"])
	var cs2 := _chosen(choices["xanthate_cs2"])
	var step := {"kind": "xanthate", "name": chosen[1], "alkali": chosen[0], "grams": snappedf(grams["xanthate"].value, 1.0), "cs2_percent": snappedf(inputs.cs2_percent.value, 0.1)}
	if not str(cs2[0]).is_empty():
		step["cs2"] = cs2[0]
		step["cs2_name"] = cs2[1]
	add_step(step)


func _queue_ripen() -> void:
	var chosen := _chosen(choices["ripen"])
	add_step({"kind": "ripen", "name": chosen[1], "xanthate": chosen[0], "grams": snappedf(grams["ripen"].value, 1.0), "hours": snappedf(inputs.ripen_hours.value, 1.0)})


func _queue_spin_viscose() -> void:
	var chosen := _chosen(choices["spin_viscose"])
	add_step({"kind": "spin_viscose", "name": chosen[1], "viscose": chosen[0], "grams": snappedf(grams["spin_viscose"].value, 1.0), "stretch_percent": snappedf(inputs.stretch.value, 0.1)})


func _queue_cast() -> void:
	var chosen := _chosen(choices["cast"])
	add_step({"kind": "cast", "name": chosen[1], "viscose": chosen[0], "grams": snappedf(grams["cast"].value, 1.0), "glycerin": (inputs.glycerin as CheckBox).button_pressed})


func _queue_cupra() -> void:
	var chosen := _chosen(choices["cupra"])
	add_step({"kind": "cupra", "name": chosen[1], "pulp": chosen[0], "grams": snappedf(grams["cupra"].value, 1.0)})


func _queue_spin_cupra() -> void:
	var chosen := _chosen(choices["spin_cupra"])
	add_step({"kind": "spin_cupra", "name": chosen[1], "cuoxam": chosen[0], "grams": snappedf(grams["spin_cupra"].value, 1.0), "stretch_percent": snappedf(inputs.cupra_stretch.value, 0.1), "extra_vats": (inputs.vats as CheckBox).button_pressed, "wash_temperature_c": _celsius("spin_cupra")})


func _queue_test() -> void:
	var chosen := _chosen(choices["test"])
	add_step({"kind": "test", "name": chosen[1], "lot": chosen[0], "wet": (inputs.wet as CheckBox).button_pressed})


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
		for extra: String in ["name", "cs2_name"]:
			copy.erase(extra)
		copy["kind"] = SESSION_KINDS.get(str(step.kind), str(step.kind))
		steps.append(copy)
	return steps


## A step's work key and its name.
static func step_entry(step: Dictionary) -> Array:
	return STEPS[StudyColumn.kind_of(step)]


static func draft_action(steps: Array) -> String:
	for main: String in WORK_ORDER:
		for step: Dictionary in steps:
			if StudyColumn.kind_of(step) == main: return str(step_entry(step)[0])
	return "cellulose_observe"


func request_draft() -> Dictionary:
	if draft.is_empty(): return {"ok": false}
	var action := draft_action(draft)
	var steps := _draft_steps()
	var response := _request(steps, action, find_child("RayonDraftActions", true, false))
	if response.get("ok", false):
		draft.clear()
		_render_draft()
	return response


## 「温度 %d ℃」 and the others a step carries.
static func conditions_text(step: Dictionary, kind: String = "") -> String:
	var parts: Array[String] = []
	var hours_key := {"steep": "rayon_panel.input.aging_hours", "ripen": "rayon_panel.input.ripen_hours"}.get(kind, "rayon_panel.input.cook_hours") as String
	var temperature_key := "rayon_panel.input.steep_temp_c" if kind == "steep" else "salt_panel.input.temperature"
	if step.has("temperature_c"): parts.append(str(TranslationServer.translate(temperature_key)) % int(round(float(step.temperature_c))))
	if step.has("hours"): parts.append(str(TranslationServer.translate(hours_key)) % int(round(float(step.hours))))
	if step.has("wash_temperature_c"): parts.append(str(TranslationServer.translate("rayon_panel.input.wash_temp_c")) % int(round(float(step.wash_temperature_c))))
	return "　".join(PackedStringArray(parts))


func _step_text(step: Dictionary) -> String:
	var kind := str(step.kind)
	var parts: Array[String] = [tr(str(step_entry(step)[1])), str(step.get("name", ""))]
	if step.has("grams"): parts.append(grams_text(float(step.grams)))
	match kind:
		"cook_sulfite":
			parts.append(tr("rayon_panel.input.sulfite_acid") % Metallurgy._number_text(float(step.liquor_kg)))
			parts.append(tr("rayon_panel.input.limestone") % Metallurgy._number_text(float(step.limestone_grams)))
		"cook_soda":
			parts.append(tr("rayon_panel.input.naoh_wt_pct") % Metallurgy._number_text(float(step.naoh_percent)))
		"steep":
			parts.append(tr("rayon_panel.input.naoh_wt_pct") % Metallurgy._number_text(float(step.naoh_percent)))
		"xanthate":
			parts.append(str(step.get("cs2_name", "")))
			parts.append(tr("rayon_panel.input.cs2_charge_pct") % Metallurgy._number_text(float(step.cs2_percent)))
		"ripen":
			parts.append(tr("rayon_panel.input.ripen_hours") % int(round(float(step.hours))))
		"spin_viscose":
			parts.append(tr("rayon_panel.input.stretch_pct") % Metallurgy._number_text(float(step.stretch_percent)))
		"cast":
			if bool(step.get("glycerin", false)): parts.append(tr("rayon_panel.input.glycerin_bath"))
		"spin_cupra":
			parts.append(tr("rayon_panel.input.stretch_pct") % Metallurgy._number_text(float(step.stretch_percent)))
			if bool(step.get("extra_vats", false)): parts.append(tr("rayon_panel.input.extra_recovery_vats"))
		"test":
			if bool(step.get("wet", false)): parts.append(tr("rayon_panel.input.wet_test"))
	if kind == "steep":
		parts.append(tr("rayon_panel.input.steep_temp_c") % int(round(float(step.temperature_c))))
		parts.append(tr("rayon_panel.input.aging_hours") % int(round(float(step.hours))))
	elif kind != "ripen" and kind != "spin_cupra":
		parts.append(conditions_text(step))
	elif kind == "spin_cupra":
		parts.append(conditions_text(step))
	return "　".join(PackedStringArray(parts.filter(func(p: String): return not p.is_empty())))


func _render_draft() -> void:
	View.clear(draft_rows)
	for index in draft.size():
		var line := View.row(draft_rows)
		line.name = "RayonDraftStep_%d" % (index + 1)
		var text := View.label(tr("research_work.draft.number") % (index + 1) + " " + _step_text(draft[index]), "MonoLabel", true)
		text.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		line.add_child(text)
		View.button(line, tr("research_work.draft.remove"), remove_step.bind(index)).name = "RayonDraftRemove_%d" % (index + 1)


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
	scroll.name = "RayonNotebookScroll"
	var right := View.column(scroll)
	right.add_theme_constant_override("separation", 5)
	study_column = StudyColumn.new(_study_spec())
	study_column.build(right)
	_alias_study_column()
	# Which quantity the prediction names (the bench measures two it predicts).
	target_choice = OptionButton.new()
	target_choice.name = "RayonPredictTarget"
	target_choice.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	target_choice.custom_minimum_size = Vector2(100, 28)
	right.add_child(target_choice)
	for target: String in TARGETS:
		View.add_option(target_choice, tr(TARGET_KEYS[target]), target)
	target_choice.item_selected.connect(func(_i: int): select_target(str(View.value(target_choice))))
	right.move_child(target_choice, study_column.predicted_label.get_index())
	right.add_child(HSeparator.new())
	records = View.column(right)
	records.name = "RayonRecords"
	records.add_theme_constant_override("separation", 6)


## The number a prediction of `target` is entered in: the wet strength in
## g/denier (stored in Pa at the bench's nominal specific gravity), the specific
## gravity as it is.
static func number_spec(target: String) -> Dictionary:
	if target == "gravity":
		return {"spin": {"min": 1.0, "max": 2.0, "step": 0.01, "suffix": "", "value": 1.5},
			"tolerance": {"min": 0.01, "max": 0.2, "step": 0.01, "suffix": "", "value": 0.03},
			"label": func(v: float): return str(TranslationServer.translate("rayon_panel.predict.gravity")) % ("%.2f" % v),
			"statement": func(v: float): return SavedText.rayon_prediction_gravity(v),
			"unit": func(): return "SpecificGravity", "scale": func(): return 1.0}
	return {"spin": {"min": 0.2, "max": 4.0, "step": 0.01, "suffix": "", "value": 1.2},
		"tolerance": {"min": 0.01, "max": 1.0, "step": 0.01, "suffix": "", "value": 0.1},
		"label": func(v: float): return str(TranslationServer.translate("rayon_panel.predict.wet")) % ("%.2f" % v),
		"statement": func(v: float): return SavedText.rayon_prediction_wet(v),
		"unit": func(): return "Pascal", "scale": func(): return PA_PER_G_DEN}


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
		"names": {"claim": "RayonClaim", "add": "RayonAddClaim", "predicted": "RayonPredicted", "tolerance": "RayonTolerance", "predict": "RayonPredict", "role": "RayonEvidenceRole", "link": "RayonEvidence", "stage": "RayonStage", "limits": "RayonLimits"},
		"claim_id": _claim_id,
		"set_claim": func(id: int): session.set_claim(id),
		"result": _notebook_result,
		"own": record_is_rayon,
		"source": evidence_source,
		"line": func(measured: Dictionary): return reading_line(measured, str(measured.get("vessel", ""))),
		"number": number_spec("wet"),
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
static func record_is_rayon(record: Dictionary) -> bool:
	for step: Dictionary in record.get("steps", []):
		var operation: Variant = step.get("operation")
		if operation is Dictionary and not operation.is_empty() and str(operation.keys()[0]) in OPERATIONS:
			return true
	return false


## The instrument the chosen prediction is read from, and whether the test
## that gives it is the wet one.
func _target_instrument() -> String:
	return WET_TENSILE if _target == "wet" else DENSITY


## The newest record's measurement of the quantity the prediction names.
func evidence_source() -> Dictionary:
	if NotebookWorkspace.notebook == null: return {}
	var listed: Array = NotebookWorkspace.notebook.get_state().get("records", [])
	for index in range(listed.size() - 1, -1, -1):
		var record: Dictionary = listed[index]
		if not record_is_rayon(record): continue
		for step_index in range(record.steps.size() - 1, -1, -1):
			var step: Dictionary = record.steps[step_index]
			var operation: Variant = step.operation
			if not operation is Dictionary or not operation.has("MeasureCellulose"): continue
			var measured: Array = step.report.get("measurements", [])
			for datum in measured.size():
				if str(measured[datum].get("instrument", "")) == _target_instrument():
					return {"source": {"record": record.metadata.id, "step": step_index, "datum": {"Measurement": datum}}, "rationale": SavedText.RAYON_TEST}
	return {}


func _record_dates() -> Dictionary:
	return SandboxWorkspace.session.research_record_dates() if SandboxWorkspace.active and SandboxWorkspace.session != null and SandboxWorkspace.session.has_method("research_record_dates") else {}


func _own_records() -> Array:
	if NotebookWorkspace.notebook == null: return []
	return NotebookWorkspace.notebook.get_state().get("records", []).filter(record_is_rayon)


func _render_records() -> void:
	View.clear(records)
	var notebook: RefCounted = NotebookWorkspace.notebook
	if notebook == null: return
	var dates := _record_dates()
	var shown := 0
	var listed: Array = notebook.get_state().get("records", [])
	for index in range(listed.size() - 1, -1, -1):
		var record: Dictionary = listed[index]
		if not record_is_rayon(record): continue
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


## The name key of a recorded step's kind (the session's kinds: a cook and the
## carbon disulfide work are told by their method).
static func entry_key(kind: String) -> String:
	return kind


## One step of a work: what was done (with its conditions), what was read
## and what was seen.
func _render_entry(group: Control, entry: Dictionary, prefix: String) -> void:
	var kind := str(entry.get("kind", ""))
	var name_key := ""
	match kind:
		"pour": name_key = "rubber_panel.op.pour"
		"cs2_retort", "cs2_electric", "cook_sulfite", "cook_soda", "purify", "steep", "xanthate", "ripen", "spin_viscose", "cast", "cupra", "spin_cupra", "test", "weigh", "observe":
			name_key = str(STEPS[kind][1])
	if not name_key.is_empty():
		var op := tr(name_key)
		var set_to: Variant = entry.get("set")
		if set_to is Dictionary:
			var conditions := conditions_text(set_to, kind)
			if not conditions.is_empty(): op += "　" + conditions
			if bool(set_to.get("wet", false)): op += "　" + tr("rayon_panel.input.wet_test")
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
		_line(group, seen_text(name, str(seen.get("trial", "")), str(seen.get("appearance", "")), str(seen.get("code", ""))), "", "%sSeen_%d" % [prefix, number])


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
		group.name = "RayonBatch_%d" % index
		group.add_theme_constant_override("separation", 2)
		_line(group, _batch_heading(batches[index], own, dates), "NoteLabel", "RayonBatchHeading_%d" % index)
		var number := 0
		for entry: Dictionary in batches[index].get("steps", []):
			number += 1
			_render_entry(group, entry, "Rayon%d_%d_" % [index, number])
