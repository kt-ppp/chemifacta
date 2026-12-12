extends PanelContainer
## PET1c-2 (docs/design/pet1c2-screens.md): the 「石油の実験」 screen. Three
## columns — materials and containers (left, with looking, weighing and
## pouring); the tab's operations (「蒸留」「洗浄と蝋」「乾留」「試験」), the draft
## queue and the results grouped by work (centre); the research notebook
## (right). The native PetroleumLabSession owns the bench and its chemistry
## and returns only material names, readings and what is seen; this script
## renders its state and drafts. Its research work, estimates and locks use
## the key "petroleum". Also the 「実験台へ送る」 form of the oil wells, the
## organic pits and the lead-chamber works (open_send_dialog).

const KEY := "petroleum"
const View = preload("res://scripts/research_notebook.gd")
const StudyColumn = preload("res://scripts/study_column.gd")
const Work = preload("res://scripts/research_panel_work.gd")
const SavedText = preload("res://scripts/saved_text.gd")
const Metallurgy = preload("res://scripts/metallurgy_panel.gd")
const Bar = preload("res://scripts/sandbox_bar.gd")
const Uncertainty = preload("res://scripts/uncertainty_text.gd")

const TABS := ["distill", "wash", "retort", "tests"]
const TAB_NAMES := {"distill": "petroleum_lab.tab.distill", "wash": "petroleum_lab.tab.wash",
	"retort": "petroleum_lab.tab.retort", "tests": "petroleum_lab.tab.tests"}
## The refusals of a send to the bench.
const SEND_REFUSALS := {"amount": "petroleum_lab.refusal.amount", "bench": "petroleum_lab.refusal.bench"}
const KEEP := ["PetroleumSamplesScroll", "PetroleumOperationsScroll", "PetroleumNotebookScroll",
	"ClosePetroleumPanel", "TabPetroleum_distill", "TabPetroleum_wash", "TabPetroleum_retort", "TabPetroleum_tests"]
const CELSIUS_ZERO_K := 273.15
## The bench's stock container IDs, by tag (also the display order).
const STOCK_IDS := {
	"petroleum-crude-paraffinic": "crude_paraffinic",
	"petroleum-crude-naphthenic": "crude_naphthenic",
	"petroleum-crude-sour": "crude_sour",
	"petroleum-rock-shale": "rock_shale",
	"petroleum-rock-cannel": "rock_cannel",
	"petroleum-acid": "acid",
	"petroleum-soda": "soda",
	"petroleum-water": "water",
}
## Stocks are named by their own names: the crudes by letter, never by their
## family (the analysis has not been done).
const STOCK_NAMES := {
	"crude_paraffinic": "petroleum_lab.name.crude_paraffinic",
	"crude_naphthenic": "petroleum_lab.name.crude_naphthenic",
	"crude_sour": "petroleum_lab.name.crude_sour",
	"rock_shale": "petroleum_lab.name.rock_shale",
	"rock_cannel": "petroleum_lab.name.rock_cannel",
	"acid": "petroleum_lab.name.acid",
	"soda": "petroleum_lab.name.soda",
	"water": "petroleum_lab.name.water",
}
## Made containers, numbered by kind in the order made.
const KINDS := {
	"flask": "petroleum_lab.name.flask", "field": "petroleum_lab.name.field",
	"cut": "petroleum_lab.name.cut", "residue": "petroleum_lab.name.residue",
	"oil": "petroleum_lab.name.oil", "liquor": "petroleum_lab.name.liquor",
	"spent": "petroleum_lab.name.spent", "sludge": "petroleum_lab.name.sludge",
	"waste": "petroleum_lab.name.waste", "scale": "petroleum_lab.name.scale",
	"pressed": "petroleum_lab.name.pressed",
}
## What a lot or rock is, by its ledger material.
const MATERIALS := {
	"material.petroleum_naphtha": "petroleum_lab.material.petroleum_naphtha",
	"material.petroleum_burning_oil": "petroleum_lab.material.petroleum_burning_oil",
	"material.petroleum_middle_oil": "petroleum_lab.material.petroleum_middle_oil",
	"material.petroleum_heavy_distillate": "petroleum_lab.material.petroleum_heavy_distillate",
	"material.petroleum_fuel_residue": "petroleum_lab.material.petroleum_fuel_residue",
	"material.petroleum_still_coke": "petroleum_lab.material.petroleum_still_coke",
	"material.petroleum_still_residue": "petroleum_lab.material.petroleum_still_residue",
	"material.petroleum_mixed_distillate": "petroleum_lab.material.petroleum_mixed_distillate",
	"material.petroleum_still_loss": "petroleum_lab.material.petroleum_still_loss",
	"material.petroleum_acid_sludge": "petroleum_lab.material.petroleum_acid_sludge",
	"material.petroleum_spent_soda": "petroleum_lab.material.petroleum_spent_soda",
	"material.petroleum_wash_soda": "petroleum_lab.material.petroleum_wash_soda",
	"material.paraffin_scale": "petroleum_lab.material.paraffin_scale",
	"material.pressed_heavy_oil": "petroleum_lab.material.pressed_heavy_oil",
	"material.crude_retort_oil": "petroleum_lab.material.crude_retort_oil",
	"material.shale_retort_gas": "petroleum_lab.material.shale_retort_gas",
	"material.spent_shale": "petroleum_lab.material.spent_shale",
	"material.crude_oil": "petroleum_lab.material.crude_oil",
	"material.retort_liquor": "petroleum_lab.material.retort_liquor",
	"material.sulfuric_acid": "petroleum_lab.name.acid",
	"material.oil_shale": "petroleum_lab.name.rock_shale",
	"material.cannel_coal": "petroleum_lab.name.rock_cannel",
	"species.legacy_001": "petroleum_lab.name.water",
}
## Containers whose name does not say what is in them: listed with it.
const SHOWS_MATERIAL := ["flask", "field", "cut", "residue", "oil"]
const OPS := {
	"receive": "petroleum_lab.op.receive", "pour": "petroleum_lab.op.pour",
	"weigh": "petroleum_lab.op.weigh", "retort": "petroleum_lab.op.retort",
	"distill": "petroleum_lab.op.distill", "wash_acid": "petroleum_lab.op.wash_acid",
	"wash_soda": "petroleum_lab.op.wash_soda", "press": "petroleum_lab.op.press",
	"fire_test": "petroleum_lab.op.fire_test", "gravity": "petroleum_lab.op.gravity",
	"observe": "petroleum_lab.op.observe",
}
## The first of these among the draft's steps names the work (the session
## does the same).
const WORK_ORDER := [["retort", "petroleum_retort"], ["distill", "petroleum_distill"], ["press", "petroleum_press"],
	["wash_acid", "petroleum_wash"], ["wash_soda", "petroleum_wash"], ["fire_test", "petroleum_fire_test"],
	["gravity", "petroleum_gravity"], ["pour", "petroleum_pour"], ["weigh", "petroleum_weigh"], ["observe", "petroleum_observe"]]
const CUTS := {"naphtha": "petroleum_lab.cut.naphtha", "kerosene": "petroleum_lab.cut.kerosene",
	"middle": "petroleum_lab.cut.middle", "heavy": "petroleum_lab.cut.heavy"}
const DEFAULT_CUTS := ["naphtha", "kerosene", "heavy"]
## PET1e 「蒸留のしかた」. Slow distillation's cuts are the record's rows.
const METHODS := {"straight": "petroleum_lab.method.straight", "slow": "petroleum_lab.method.slow"}
const SLOW_CUTS := ["naphtha", "kerosene", "heavy"]
const LOOKS := {
	"crude_dark": "petroleum_lab.look.crude_dark", "wax_on_cooling": "petroleum_lab.look.wax_on_cooling",
	"retort_oil_green": "petroleum_lab.look.retort_oil_green", "light_clear_liquid": "petroleum_lab.look.light_clear_liquid",
	"burning_oil_discoloured": "petroleum_lab.look.burning_oil_discoloured", "burning_oil_sour": "petroleum_lab.look.burning_oil_sour",
	"burning_oil_clear_pale": "petroleum_lab.look.burning_oil_clear_pale", "heavy_oil": "petroleum_lab.look.heavy_oil",
	"mixed_distillate": "petroleum_lab.look.mixed_distillate", "black_residue": "petroleum_lab.look.black_residue",
	"still_coke": "petroleum_lab.look.still_coke", "wax_scale": "petroleum_lab.look.wax_scale",
	"pressed_oil": "petroleum_lab.look.pressed_oil", "acid": "petroleum_lab.look.acid",
	"soda": "petroleum_lab.look.soda", "water": "petroleum_lab.look.water",
	"ammonia_liquor": "petroleum_lab.look.ammonia_liquor", "spent_soda": "petroleum_lab.look.spent_soda",
	"acid_tar": "petroleum_lab.look.acid_tar", "oil_shale": "petroleum_lab.look.oil_shale",
	"cannel_coal": "petroleum_lab.look.cannel_coal", "spent_shale": "petroleum_lab.look.spent_shale",
}
const REFUSALS := {
	"input": "petroleum_lab.refusal.input",
	"short": "petroleum_lab.refusal.short",
	"composition": "petroleum_lab.refusal.composition",
	"charge_range": "petroleum_lab.refusal.charge_range",
	"cut_order": "petroleum_lab.refusal.cut_order",
	"cut_absent": "petroleum_lab.refusal.cut_absent",
	"receivers": "petroleum_lab.refusal.receivers",
	"not_oil": "petroleum_lab.refusal.not_oil",
	"not_liquid": "petroleum_lab.refusal.not_liquid",
	"not_rock": "petroleum_lab.refusal.not_rock",
	"rock_yield": "petroleum_lab.refusal.rock_yield",
	"not_water": "petroleum_lab.refusal.not_water",
	"water_short": "petroleum_lab.refusal.water_short",
	"not_distillate": "petroleum_lab.refusal.not_distillate",
	"already_acid_washed": "petroleum_lab.refusal.already_acid_washed",
	"nothing_to_wash": "petroleum_lab.refusal.nothing_to_wash",
	"not_acid": "petroleum_lab.refusal.not_acid",
	"acid_weak": "petroleum_lab.refusal.acid_weak",
	"acid_dose": "petroleum_lab.refusal.acid_dose",
	"acid_first": "petroleum_lab.refusal.acid_first",
	"not_sour": "petroleum_lab.refusal.not_sour",
	"not_soda": "petroleum_lab.refusal.not_soda",
	"soda_dose": "petroleum_lab.refusal.soda_dose",
	"soda_short": "petroleum_lab.refusal.soda_short",
	"press_temperature": "petroleum_lab.refusal.press_temperature",
	"not_wax_stock": "petroleum_lab.refusal.not_wax_stock",
	"no_cracking_record": "petroleum_lab.refusal.no_cracking_record",
	"cracked_wax": "petroleum_lab.refusal.cracked_wax",
	"no_wax": "petroleum_lab.refusal.no_wax",
	"fire_test_range": "petroleum_lab.refusal.fire_test_range",
	"not_lamp_oil": "petroleum_lab.refusal.not_lamp_oil",
	"fire_test_unmeasured": "petroleum_lab.refusal.fire_test_unmeasured",
	"mix_chemicals": "petroleum_lab.refusal.mix_chemicals",
	"mix_unrefined": "petroleum_lab.refusal.mix_unrefined",
	"same_container": "petroleum_lab.refusal.same_container",
	"container_busy": "petroleum_lab.refusal.container_busy",
}
const BALANCE := "petroleum-balance"
const HYDROMETER := "petroleum-hydrometer"
const FIRE_TESTER := "petroleum-fire-tester"
const THERMOMETER := "petroleum-thermometer"
const METERS := {BALANCE: "balance", HYDROMETER: "hydrometer", FIRE_TESTER: "fire_tester", THERMOMETER: "thermometer"}
## Notebook operation names -> step kinds.
const OPERATIONS := {"ReceivePetroleum": "receive", "PourPetroleum": "pour", "WeighPetroleum": "weigh",
	"RetortShale": "retort", "DistillPetroleum": "distill", "WashOilAcid": "wash_acid", "WashOilSoda": "wash_soda",
	"PressParaffin": "press", "FireTestOil": "fire_test", "MeasureOilGravity": "gravity", "ObservePetroleum": "observe"}
const SHOWN_BATCHES := 3
## The study column's prediction by what the claim's baseline reads.
const PREDICTIONS := {
	"fire": {"spin": {"min": 0.0, "max": 150.0, "step": 0.5, "suffix": " ℃", "value": 50.0},
		"tolerance": {"min": 0.5, "max": 40.0, "step": 0.5, "suffix": " ℃", "value": 3.0}},
	"gravity": {"spin": {"min": 0.6, "max": 1.0, "step": 0.001, "suffix": "", "value": 0.8},
		"tolerance": {"min": 0.001, "max": 0.2, "step": 0.001, "suffix": "", "value": 0.01}},
}

var session: RefCounted
var status: Label
var active_tab := "distill"
var tab_buttons := {}
var tab_boxes := {}
# Left
var source_choice: OptionButton
var source_items: Array = []
var container_list: VBoxContainer
var pour_grams: SpinBox
# Centre
var _operations_scroll: ScrollContainer
## Container choices by step kind (`pour_to` is the pour's destination).
var choices := {}
var distill_grams: SpinBox
var cut_rows: VBoxContainer
var distill_method: OptionButton
var _slow_note: Label
var _cut_buttons: Array[Button] = []
## The straight cuts as they were, while slow distillation holds its own.
var _straight_cuts: Array = DEFAULT_CUTS.duplicate()
var rock_grams: SpinBox
var steam_line: Label
var acid_dose: SpinBox
var soda_dose: SpinBox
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
## The prediction the study column's inputs are set up for.
var prediction_kind := "fire"

var _working := false
var _preparing: Label
var _shown_results := ""
var _estimated := {}
var _estimating := {}
var _day := 0
var _pending_text := ""


static func open(parent: Node, _context: String = "lab") -> Control:
	var panel := new()
	panel.theme = preload("res://themes/instrument.tres")
	panel.name = "PetroleumLabPanel"
	preload("res://scripts/overlay_panel.gd").mount(parent, panel)
	return panel


# --- names --------------------------------------------------------------------

static func _t(key: String) -> String:
	return str(TranslationServer.translate(key))


## A made container's name 「<kind> <number>」, or a stock's own name.
static func container_name(tag: String, number: Variant = null) -> String:
	if STOCK_NAMES.has(tag): return _t(STOCK_NAMES[tag])
	if not KINDS.has(tag) or number == null: return ""
	return _t(KINDS[tag]) % int(number)


static func material_name(material: String) -> String:
	return _t(MATERIALS[material]) if MATERIALS.has(material) else ""


## A container as the lists and choices show it: a received crude by its
## well's place, a received rock by what it is, else its name, followed by
## what is in it when the name does not say.
static func listed_name(item: Dictionary) -> String:
	var tag := str(item.get("tag", ""))
	var material := material_name(str(item.get("material", "")))
	var well: Variant = item.get("well")
	if tag == "field" and well is Dictionary:
		# 「原油（…）」 with the well's place on the map.
		return _t("works.lot_place") % [_t("petroleum_lab.material.crude_oil"),
			"%.2f" % (float(well.x_m) / 1000.0), "%.2f" % (float(well.z_m) / 1000.0)]
	if tag == "field" and str(item.get("form", "")) == "rock":
		return material
	var name := container_name(tag, item.get("number"))
	if tag in SHOWS_MATERIAL and not material.is_empty():
		return name + "　" + material
	return name


## The name of a container ID `petroleum-<tag>-<step>-<number>` or of a stock
## (the research notebook has only the ID).
static func id_name(id: String) -> String:
	if STOCK_IDS.has(id): return container_name(STOCK_IDS[id])
	var parts := id.split("-")
	if parts.size() == 4 and parts[0] == "petroleum" and KINDS.has(parts[1]) and parts[3].is_valid_int():
		return container_name(parts[1], int(parts[3]))
	return ""


static func refusal_text(response: Dictionary) -> String:
	var error: Dictionary = response.get("error", {})
	var code := str(error.get("code", ""))
	if str(error.get("kind", "")) == "petroleum_lab" and REFUSALS.has(code):
		return _t(REFUSALS[code])
	return Work.ResearchJobs.refusal_text(response)


## What a look shows, after the container's name (codes from the bench).
static func seen_text(name: String, codes: Array) -> String:
	var said: PackedStringArray = []
	for code: Variant in codes:
		if LOOKS.has(str(code)): said.append(_t(LOOKS[str(code)]))
	if said.is_empty(): return ""
	return name + "　" + "、".join(said)


## A burning point read in kelvin, in ℃ to the nearest 0.5 ℃.
static func fire_celsius(kelvin: float) -> float:
	return snappedf(kelvin - CELSIUS_ZERO_K, 0.5)


static func _meter(reading: Dictionary) -> String:
	if reading.has("meter"): return str(reading.meter)
	return str(METERS.get(str(reading.get("instrument", "")), ""))


## One reading as shown: 「<container>　<instrument> value unit」.
static func reading_line(reading: Dictionary, at: String) -> String:
	var elec: GDScript = load("res://scripts/elec_panel.gd")
	var text := ""
	match _meter(reading):
		"balance":
			text = _t("petroleum_lab.reading.balance") % elec._measure_text(reading, 1000.0, 2)
		"hydrometer":
			text = _t("petroleum_lab.reading.gravity") % elec._measure_text(reading, 1.0, 3)
		"fire_tester":
			text = _t("petroleum_lab.reading.fire") % ("%.1f ± %s" % [fire_celsius(float(reading.value)),
				Uncertainty.number(float(reading.get("standard_uncertainty", 0.0)), 1)])
		"thermometer":
			text = _t("petroleum_lab.reading.temperature") % elec._temp_text(reading)
		_:
			text = View.quantity_text(reading)
	var head := id_name(at)
	return text if head.is_empty() else head + "　" + text


static func grams_text(value: float) -> String:
	return _t("soap_panel.weigh_amount") % Metallurgy._number_text(value)


# --- the screen ---------------------------------------------------------------

func _ready() -> void:
	session = NotebookWorkspace.ensure_petroleum()
	session.open_bench()
	var shell := View.column(self)
	shell.add_theme_constant_override("separation", 8)
	var header := View.row(shell)
	header.add_theme_constant_override("separation", 10)
	header.add_child(View.label(tr("petroleum_lab.title"), "PanelTitle"))
	for tab: String in TABS:
		var button := View.button(header, tr(TAB_NAMES[tab]), select_tab.bind(tab))
		button.name = "TabPetroleum_" + tab
		button.toggle_mode = true
		tab_buttons[tab] = button
	var spacer := Control.new()
	spacer.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	header.add_child(spacer)
	View.button(header, tr("recovery_panel.ready.button"), func():
		var owner_screen := get_parent().get_parent()
		if owner_screen.has_method("refresh"): owner_screen.refresh()
		get_parent().queue_free()).name = "ClosePetroleumPanel"
	var body := View.row(shell)
	body.size_flags_vertical = Control.SIZE_EXPAND_FILL
	body.add_theme_constant_override("separation", 10)
	_build_samples(body)
	_build_operations(body)
	_build_notebook(body)
	status = View.label("", "DangerLabel", true)
	status.name = "PetroleumStatus"
	shell.add_child(status)
	SandboxWorkspace.changed.connect(_world_changed)
	select_tab(active_tab)
	refresh()


func select_tab(which: String) -> void:
	if which not in TABS: return
	active_tab = which
	for tab: String in tab_buttons:
		tab_buttons[tab].set_pressed_no_signal(tab == which)
		tab_boxes[tab].visible = tab == which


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
	_fill_destinations()
	if not draft.is_empty(): _refresh_estimates()


## A line following its spin box: 「<text with the value>」.
func _spin_row(parent: Control, node_name: String, minimum: float, maximum: float, step_val: float, initial: float, text_of: Callable) -> SpinBox:
	var line := View.row(parent)
	line.add_theme_constant_override("separation", 6)
	var text := View.label("", "NoteLabel", true)
	text.name = node_name + "Label"
	text.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	line.add_child(text)
	var control := SpinBox.new()
	control.name = node_name
	control.min_value = minimum
	control.max_value = maximum
	control.step = step_val
	control.value = initial
	control.custom_minimum_size = Vector2(96, 26)
	line.add_child(control)
	var render := func(v: float):
		text.text = str(text_of.call(v))
		if draft_estimate != null and not draft.is_empty(): _refresh_estimates()
	control.value_changed.connect(render)
	render.call(initial)
	return control


func _build_samples(parent: Control) -> void:
	var frame := View.panel(parent, tr("ceramics_panel.column.samples"), 330)
	var scroll := View.scrollbox(frame)
	scroll.name = "PetroleumSamplesScroll"
	var left := View.column(scroll)
	left.add_theme_constant_override("separation", 5)
	source_choice = _dropdown(left, "PetroleumSources")
	var row := View.row(left)
	row.add_theme_constant_override("separation", 4)
	View.button(row, tr("petroleum_lab.op.observe"), _queue_source.bind("observe")).name = "PetroleumObserveLot"
	View.button(row, tr("petroleum_lab.op.weigh"), _queue_source.bind("weigh")).name = "PetroleumWeigh"
	left.add_child(HSeparator.new())
	left.add_child(View.label(tr("petroleum_lab.op.pour"), "SectionTitle"))
	choices["pour"] = _dropdown(View.row(left), "PetroleumPourFrom")
	var to_line := View.row(left)
	to_line.add_theme_constant_override("separation", 6)
	to_line.add_child(View.label(tr("lab_bench.build_operations.option_2"), "NoteLabel"))
	choices["pour_to"] = _dropdown(to_line, "PetroleumPourTo")
	pour_grams = _spin_row(left, "PetroleumPourGrams", 0.1, 5000.0, 0.1, 100.0, func(v: float): return grams_text(v))
	View.button(left, tr("petroleum_lab.op.pour"), _queue_pour).name = "PetroleumPour"
	left.add_child(HSeparator.new())
	container_list = View.column(left)
	container_list.name = "PetroleumContainers"
	container_list.add_theme_constant_override("separation", 2)


func _operation(parent: Control, kind: String) -> VBoxContainer:
	if parent.get_child_count() > 0: parent.add_child(HSeparator.new())
	var box := View.column(parent)
	box.name = "PetroleumOp_" + kind
	box.add_theme_constant_override("separation", 4)
	box.add_child(View.label(tr(OPS[kind]), "SectionTitle"))
	return box


func _note(parent: Control, key: String, node_name: String) -> void:
	var note := View.label(tr(key), "MutedLabel", true)
	note.name = node_name
	parent.add_child(note)


func _action_button(parent: Control, kind: String, node_name: String, action: Callable) -> void:
	View.button(parent, tr(OPS[kind]), action).name = node_name


func _build_operations(parent: Control) -> void:
	var frame := View.panel(parent, tr("metallurgy_panel.column.operations"), 500)
	frame.get_parent().size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_operations_scroll = View.scrollbox(frame)
	_operations_scroll.name = "PetroleumOperationsScroll"
	var col := View.column(_operations_scroll)
	col.add_theme_constant_override("separation", 5)
	_note(col, "petroleum_lab.note.flammable", "PetroleumNoteFlammable")
	for tab: String in TABS:
		var box := View.column(col)
		box.name = "PetroleumTab_" + tab
		box.add_theme_constant_override("separation", 5)
		tab_boxes[tab] = box
	_build_distill(tab_boxes.distill)
	_build_wash(tab_boxes.wash)
	_build_retort(tab_boxes.retort)
	_build_tests(tab_boxes.tests)

	col.add_child(HSeparator.new())
	col.add_child(View.label(tr("research_work.draft.title"), "NoteLabel"))
	draft_rows = View.column(col)
	draft_rows.name = "PetroleumDraftRows"
	draft_rows.add_theme_constant_override("separation", 2)
	draft_estimate = View.label("", "MutedLabel", true)
	draft_estimate.name = "PetroleumDraftEstimate"
	col.add_child(draft_estimate)
	var actions := View.row(col)
	actions.name = "PetroleumDraftActions"
	View.button(actions, tr("research_work.draft.request"), request_draft).name = "PetroleumDraftRequest"
	View.button(actions, tr("research_work.draft.clear"), clear_draft).name = "PetroleumDraftClear"

	col.add_child(HSeparator.new())
	pending_line = View.label("", "NoteLabel", true)
	pending_line.name = "PetroleumPending"
	col.add_child(pending_line)
	results = View.column(col)
	results.name = "PetroleumResults"
	results.add_theme_constant_override("separation", 2)


func _build_distill(parent: Control) -> void:
	var distill := _operation(parent, "distill")
	_note(distill, "petroleum_lab.note.aggregate", "PetroleumNoteAggregate")
	_note(distill, "petroleum_lab.note.analogy", "PetroleumNoteAnalogy")
	choices["distill"] = _dropdown(View.row(distill), "PetroleumDistillSource")
	var method_line := View.row(distill)
	method_line.add_theme_constant_override("separation", 6)
	method_line.add_child(View.label(tr("petroleum_lab.input.method"), "NoteLabel"))
	distill_method = _dropdown(method_line, "PetroleumDistillMethod")
	for code: String in METHODS:
		View.add_option(distill_method, tr(METHODS[code]), code)
	distill_method.select(0)
	var range_g: Array = _limits().get("still_charge_g", [50.0, 5000.0])
	distill_grams = _spin_row(distill, "PetroleumDistillGrams", float(range_g[0]), float(range_g[1]), 10.0, 1000.0,
		func(v: float): return _t("petroleum_lab.input.charge") % Metallurgy._number_text(v))
	cut_rows = View.column(distill)
	cut_rows.name = "PetroleumCuts"
	cut_rows.add_theme_constant_override("separation", 4)
	set_cuts(DEFAULT_CUTS)
	var cut_buttons := View.row(distill)
	cut_buttons.add_theme_constant_override("separation", 6)
	var add := View.button(cut_buttons, tr("petroleum_lab.button.add_cut"), add_cut)
	add.name = "PetroleumAddCut"
	var remove := View.button(cut_buttons, tr("petroleum_lab.button.remove_cut"), remove_cut)
	remove.name = "PetroleumRemoveCut"
	_cut_buttons = [add, remove]
	_note(distill, "petroleum_lab.note.cuts", "PetroleumNoteCuts")
	_note(distill, "petroleum_lab.note.slow_cuts", "PetroleumNoteSlowCuts")
	_slow_note = distill.get_node("PetroleumNoteSlowCuts") as Label
	_slow_note.visible = false
	distill_method.item_selected.connect(func(_i: int): _method_changed())
	_action_button(distill, "distill", "PetroleumDistill", _queue_distill)


func _build_wash(parent: Control) -> void:
	var limits := _limits()
	var acid := _operation(parent, "wash_acid")
	_note(acid, "petroleum_lab.note.acid_limit", "PetroleumNoteAcid")
	choices["wash_acid"] = _dropdown(View.row(acid), "PetroleumAcidOil")
	var acid_line := View.row(acid)
	acid_line.add_theme_constant_override("separation", 6)
	acid_line.add_child(View.label(tr("petroleum_lab.input.acid"), "NoteLabel"))
	choices["acid"] = _dropdown(acid_line, "PetroleumAcidChoice")
	var acid_range: Array = limits.get("acid_dose_kg_per_l", [0.0257, 0.0534])
	acid_dose = _spin_row(acid, "PetroleumAcidDose", ceilf(float(acid_range[0]) * 10000.0) / 10.0, floorf(float(acid_range[1]) * 10000.0) / 10.0, 0.1, 35.0,
		func(v: float): return _t("petroleum_lab.input.acid_dose") % ("%.1f" % v))
	_action_button(acid, "wash_acid", "PetroleumWashAcid", func(): _queue_wash("wash_acid"))

	var soda := _operation(parent, "wash_soda")
	choices["wash_soda"] = _dropdown(View.row(soda), "PetroleumSodaOil")
	var soda_range: Array = limits.get("soda_dose_kg_per_l", [0.00087, 0.00174])
	soda_dose = _spin_row(soda, "PetroleumSodaDose", ceilf(float(soda_range[0]) * 100000.0) / 100.0, floorf(float(soda_range[1]) * 100000.0) / 100.0, 0.01, 1.30,
		func(v: float): return _t("petroleum_lab.input.soda_dose") % ("%.2f" % v))
	_action_button(soda, "wash_soda", "PetroleumWashSoda", func(): _queue_wash("wash_soda"))

	var press := _operation(parent, "press")
	_note(press, "petroleum_lab.line.press", "PetroleumPressLine")
	choices["press"] = _dropdown(View.row(press), "PetroleumPressOil")
	_action_button(press, "press", "PetroleumPress", func(): _queue_lot("press", {"temperature_c": float(_limits().get("chill_c", -3.33))}))


func _build_retort(parent: Control) -> void:
	var retort := _operation(parent, "retort")
	_note(retort, "petroleum_lab.note.retort", "PetroleumNoteRetort")
	choices["retort"] = _dropdown(View.row(retort), "PetroleumRetortRock")
	var range_g: Array = _limits().get("retort_charge_g", [100.0, 5000.0])
	rock_grams = _spin_row(retort, "PetroleumRetortGrams", float(range_g[0]), float(range_g[1]), 10.0, 1000.0,
		func(v: float): return _t("petroleum_lab.input.rock") % Metallurgy._number_text(v))
	steam_line = View.label("", "NoteLabel", true)
	steam_line.name = "PetroleumSteamLine"
	retort.add_child(steam_line)
	var render_steam := func(v: float):
		var ratio: Variant = _limits().get("steam_g_per_kg_rock")
		steam_line.text = tr("petroleum_lab.input.steam_water") % Metallurgy._number_text(snappedf(float(ratio) * v / 1000.0, 1.0)) if ratio != null else ""
	rock_grams.value_changed.connect(render_steam)
	render_steam.call(rock_grams.value)
	_action_button(retort, "retort", "PetroleumRetort", _queue_retort)


func _build_tests(parent: Control) -> void:
	var fire := _operation(parent, "fire_test")
	_note(fire, "petroleum_lab.note.fire_test", "PetroleumNoteFire")
	_note(fire, "petroleum_lab.line.fire_sample", "PetroleumFireSample")
	choices["fire_test"] = _dropdown(View.row(fire), "PetroleumFireOil")
	_action_button(fire, "fire_test", "PetroleumFireTest", func(): _queue_lot("fire_test", {}))
	var gravity := _operation(parent, "gravity")
	choices["gravity"] = _dropdown(View.row(gravity), "PetroleumGravityOil")
	_action_button(gravity, "gravity", "PetroleumGravity", func(): _queue_lot("gravity", {}))


# --- the still's cuts ----------------------------------------------------------

func cuts() -> Array:
	var chosen: Array = []
	for row: Node in cut_rows.get_children():
		var control := row as OptionButton
		if control != null and control.selected >= 0: chosen.append(str(View.value(control)))
	return chosen


func set_cuts(wanted: Array) -> void:
	View.clear(cut_rows)
	for cut: Variant in wanted:
		_cut_row(str(cut))
	if draft_estimate != null and not draft.is_empty(): _refresh_estimates()


func _cut_row(cut: String) -> void:
	var number := 1
	for row: Node in cut_rows.get_children():
		if not row.is_queued_for_deletion(): number += 1
	var control := _dropdown(cut_rows, "PetroleumCut_%d" % number)
	for code: String in CUTS:
		View.add_option(control, tr("petroleum_lab.input.cut") % [number, tr(CUTS[code])], code)
	View.choose(control, cut)


func add_cut() -> void:
	var chosen := cuts()
	if chosen.size() >= CUTS.size(): return
	var codes: Array = CUTS.keys()
	var next: int = codes.find(chosen.back()) + 1 if not chosen.is_empty() else 0
	chosen.append(codes[mini(next, codes.size() - 1)])
	set_cuts(chosen)


func remove_cut() -> void:
	var chosen := cuts()
	if chosen.size() <= 1: return
	chosen.pop_back()
	set_cuts(chosen)


func slow_chosen() -> bool:
	return distill_method != null and distill_method.selected >= 0 and str(View.value(distill_method)) == "slow"


## 「蒸留のしかた」: slow distillation holds the record's cuts.
func set_method(code: String) -> void:
	View.choose(distill_method, code)
	_method_changed()


func _method_changed() -> void:
	var slow := slow_chosen()
	if slow:
		if not _slow_note.visible: _straight_cuts = cuts()
		set_cuts(SLOW_CUTS)
	elif _slow_note.visible:
		set_cuts(_straight_cuts)
	_slow_note.visible = slow
	for button: Button in _cut_buttons: button.disabled = slow
	for row: Node in cut_rows.get_children():
		if row is OptionButton: (row as OptionButton).disabled = slow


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
	var stocks: Array = STOCK_IDS.keys()
	items.sort_custom(func(a: Dictionary, b: Dictionary):
		var x := [stocks.find(str(a.id)) if stocks.has(str(a.id)) else stocks.size(), _made(str(a.id)), str(a.id)]
		var y := [stocks.find(str(b.id)) if stocks.has(str(b.id)) else stocks.size(), _made(str(b.id)), str(b.id)]
		return x < y)
	return items


func _item(id: String) -> Dictionary:
	for item: Dictionary in source_items:
		if str(item.id) == id: return item
	return {}


## The number the next new container of `tag` gets: the bench's, after those
## the draft makes first.
func _next_number(tag: String) -> int:
	var next: Dictionary = _bench().get("next", {})
	var made := 0
	for step: Dictionary in draft:
		match str(step.kind):
			"distill":
				if tag == "cut": made += (step.cuts as Array).size()
				if tag == "residue": made += 1
			"retort":
				if tag in ["oil", "liquor", "waste"]: made += 1
			"press":
				if tag in ["scale", "pressed"]: made += 1
			"pour":
				if tag == "flask" and not step.has("to"): made += 1
	return int(next.get(tag, 1)) + made


## The containers the draft's steps will make, as choices a later step can
## take: {id: "auto:<tag>:<number>", name}.
func _drafted(tags: Array) -> Array:
	var found: Array = []
	var next: Dictionary = _bench().get("next", {})
	var counts := {}
	var add := func(tag: String):
		var number: int = int(next.get(tag, 1)) + int(counts.get(tag, 0))
		counts[tag] = int(counts.get(tag, 0)) + 1
		if tag in tags: found.append({"id": "auto:%s:%d" % [tag, number], "name": container_name(tag, number)})
	for step: Dictionary in draft:
		match str(step.kind):
			"distill":
				for _cut in (step.cuts as Array): add.call("cut")
			"retort":
				add.call("oil")
			"press":
				add.call("pressed")
	return found


## A choice of the bench's containers that `takes`, after the drafted ones.
func _fill(control: OptionButton, takes: Callable, drafted: Array = [], first: String = "") -> void:
	var previous := str(View.value(control)) if control.item_count > 0 and control.selected >= 0 else ""
	control.clear()
	for item: Dictionary in source_items:
		if takes.call(item): View.add_option(control, str(item.name), str(item.id))
	for item: Dictionary in drafted:
		View.add_option(control, str(item.name), str(item.id))
	if not previous.is_empty(): View.choose(control, previous)
	elif not first.is_empty(): View.choose(control, first)
	if control.selected < 0 and control.item_count > 0: control.select(0)
	control.tooltip_text = control.get_item_text(control.selected) if control.selected >= 0 else ""


func _fill_choices() -> void:
	var oil := func(item: Dictionary): return str(item.form) == "oil"
	var treated := _drafted(["cut", "pressed"])
	var made := _drafted(["oil", "cut", "pressed"])
	_fill(choices["distill"], oil, made, "petroleum-crude-paraffinic")
	for kind: String in ["wash_acid", "wash_soda", "press", "fire_test"]:
		_fill(choices[kind], oil, treated)
	# A gravity can be taken of any oil, the retort's too.
	_fill(choices["gravity"], oil, made)
	_fill(choices["acid"], func(item: Dictionary): return str(item.material) == "material.sulfuric_acid", [], "petroleum-acid")
	_fill(choices["retort"], func(item: Dictionary): return str(item.form) == "rock", [], "petroleum-rock-shale")
	_fill(choices["pour"], func(item: Dictionary): return str(item.form) in ["oil", "chemical"], [], "petroleum-water")
	_fill_destinations()


## A new flask (by the number it will get), then the other liquids it may be
## poured onto.
func _fill_destinations() -> void:
	if not choices.has("pour_to"): return
	var control: OptionButton = choices["pour_to"]
	var previous: Variant = View.value(control) if control.item_count > 0 else null
	control.clear()
	View.add_option(control, container_name("flask", _next_number("flask")), "")
	var from: OptionButton = choices["pour"]
	var source := str(View.value(from)) if from.item_count > 0 and from.selected >= 0 else ""
	for item: Dictionary in source_items:
		if str(item.id) != source and str(item.form) in ["oil", "chemical"]:
			View.add_option(control, str(item.name), str(item.id))
	if previous != null: View.choose(control, previous)
	if control.selected < 0: control.select(0)
	control.tooltip_text = control.get_item_text(control.selected)


func _render_sources(bench: Dictionary) -> void:
	var items: Array = _ordered(bench.get("lots", []))
	for item: Dictionary in items:
		item["name"] = listed_name(item)
	if JSON.stringify(items) == JSON.stringify(source_items):
		_fill_choices()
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
		if item.get("kg") != null:
			var mass := View.label(Bar.grouped("%.1f" % (float(item.kg) * 1000.0)) + " g", "MonoLabel")
			mass.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
			line.add_child(mass)
	_fill_choices()


# --- the draft ----------------------------------------------------------------

func _chosen(control: OptionButton) -> Array:
	if control.item_count == 0 or control.selected < 0: return ["", ""]
	var id := str(View.value(control))
	var item := _item(id)
	return [id, str(item.name) if not item.is_empty() else control.get_item_text(control.selected)]


func _queue_source(kind: String) -> void:
	var chosen := _chosen(source_choice)
	add_step({"kind": kind, "name": chosen[1], "lot": chosen[0]})


## A step on the container its kind's choice holds.
func _queue_lot(kind: String, extra: Dictionary) -> void:
	var chosen := _chosen(choices[kind])
	var step := {"kind": kind, "name": chosen[1]}
	step["lot" if kind == "gravity" else "oil"] = chosen[0]
	step.merge(extra)
	add_step(step)


func _queue_distill() -> void:
	var chosen := _chosen(choices["distill"])
	var step := {"kind": "distill", "name": chosen[1], "source": chosen[0], "grams": snappedf(distill_grams.value, 1.0), "cuts": cuts()}
	if slow_chosen(): step["slow"] = true
	add_step(step)


func _queue_wash(kind: String) -> void:
	var chosen := _chosen(choices[kind])
	var step := {"kind": kind, "name": chosen[1], "oil": chosen[0]}
	if kind == "wash_acid":
		var acid := _chosen(choices["acid"])
		step["dose_g_per_l"] = snappedf(acid_dose.value, 0.1)
		step["acid"] = acid[0]
		step["acid_name"] = acid[1]
	else:
		step["dose_g_per_l"] = snappedf(soda_dose.value, 0.01)
	add_step(step)


func _queue_retort() -> void:
	var chosen := _chosen(choices["retort"])
	add_step({"kind": "retort", "name": chosen[1], "rock": chosen[0], "grams": snappedf(rock_grams.value, 1.0)})


func _queue_pour() -> void:
	var from := _chosen(choices["pour"])
	var to := _chosen(choices["pour_to"])
	var to_name: String = (choices["pour_to"] as OptionButton).get_item_text(choices["pour_to"].selected)
	var step := {"kind": "pour", "name": from[1], "from": from[0], "grams": snappedf(pour_grams.value, 0.1), "to_name": to_name}
	if not str(to[0]).is_empty(): step["to"] = to[0]
	add_step(step)


func add_step(step: Dictionary) -> void:
	draft.append(step)
	_after_draft()


func remove_step(index: int) -> void:
	if index < 0 or index >= draft.size(): return
	draft.remove_at(index)
	_after_draft()


func clear_draft() -> void:
	draft.clear()
	_after_draft()


func _after_draft() -> void:
	_estimated.erase("draft")
	_render_draft()
	_fill_choices()
	_refresh_estimates()


## The draft as the session reads it. A new flask's destination is left out.
func _draft_steps() -> Array:
	var steps: Array = []
	for step: Dictionary in draft:
		var copy := step.duplicate(true)
		for key: String in ["name", "to_name", "acid_name"]: copy.erase(key)
		steps.append(copy)
	return steps


static func draft_action(steps: Array) -> String:
	for entry: Array in WORK_ORDER:
		for step: Dictionary in steps:
			if str(step.kind) == entry[0]: return str(entry[1])
	return "petroleum_observe"


func request_draft() -> Dictionary:
	if draft.is_empty(): return {"ok": false}
	var steps := _draft_steps()
	var response := _request(steps, draft_action(steps), find_child("PetroleumDraftActions", true, false))
	if response.get("ok", false):
		draft.clear()
		_render_draft()
		_fill_choices()
	return response


## What a step was set to: the cuts, the charge or dose, the destination.
static func step_text(step: Dictionary) -> String:
	var kind := str(step.kind)
	var parts: Array[String] = [_t(str(OPS.get(kind, ""))), str(step.get("name", ""))]
	match kind:
		"distill":
			if bool(step.get("slow", false)): parts.append(_t(METHODS.slow))
			parts.append(_t("petroleum_lab.input.charge") % Metallurgy._number_text(float(step.grams)))
			var named: PackedStringArray = []
			for index in (step.cuts as Array).size():
				named.append(_t("petroleum_lab.input.cut") % [index + 1, _t(str(CUTS.get(str(step.cuts[index]), "")))])
			parts.append("　".join(named))
		"retort":
			parts.append(_t("petroleum_lab.input.rock") % Metallurgy._number_text(float(step.grams)))
		"wash_acid":
			parts.append(str(step.get("acid_name", "")))
			parts.append(_t("petroleum_lab.input.acid_dose") % ("%.1f" % float(step.dose_g_per_l)))
		"wash_soda":
			parts.append(_t("petroleum_lab.input.soda_dose") % ("%.2f" % float(step.dose_g_per_l)))
		"pour":
			parts.append(grams_text(float(step.grams)))
			parts.append(_t("lab_bench.build_operations.option_2") + " " + str(step.get("to_name", "")))
	return "　".join(PackedStringArray(parts.filter(func(p: String): return not p.is_empty())))


func _render_draft() -> void:
	View.clear(draft_rows)
	for index in draft.size():
		var line := View.row(draft_rows)
		line.name = "PetroleumDraftStep_%d" % (index + 1)
		var text := View.label(tr("research_work.draft.number") % (index + 1) + " " + step_text(draft[index]), "MonoLabel", true)
		text.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		line.add_child(text)
		View.button(line, tr("research_work.draft.remove"), remove_step.bind(index)).name = "PetroleumDraftRemove_%d" % (index + 1)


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
	scroll.name = "PetroleumNotebookScroll"
	var right := View.column(scroll)
	right.add_theme_constant_override("separation", 5)
	study_column = StudyColumn.new(_study_spec())
	study_column.build(right)
	_alias_study_column()
	right.add_child(HSeparator.new())
	records = View.column(right)
	records.name = "PetroleumRecords"
	records.add_theme_constant_override("separation", 6)


## What the shared research column needs of this screen (NOTE2d). The
## prediction is a burning point in ℃ (stored in kelvin) or a specific
## gravity, after what the claim's baseline read.
func _study_spec() -> Dictionary:
	var start: Dictionary = PREDICTIONS[prediction_kind]
	return {
		"names": {"claim": "PetroleumClaim", "add": "PetroleumAddClaim", "predicted": "PetroleumPredicted", "tolerance": "PetroleumTolerance", "predict": "PetroleumPredict", "role": "PetroleumEvidenceRole", "link": "PetroleumEvidence", "stage": "PetroleumStage", "limits": "PetroleumLimits"},
		"claim_id": _claim_id,
		"set_claim": func(id: int): session.set_claim(id),
		"result": _notebook_result,
		"own": record_is_petroleum,
		"source": evidence_source,
		"line": func(measured: Dictionary): return reading_line(measured, str(measured.get("vessel", ""))),
		"celsius": true,
		"number": {"spin": start.spin, "tolerance": start.tolerance,
			"label": func(v: float): return tr("petroleum_lab.predict_gravity") % ("%.3f" % v) if prediction_kind == "gravity" else tr("petroleum_lab.predict_fire") % ("%.1f" % v),
			"statement": func(v: float): return SavedText.petroleum_prediction_gravity(v) if prediction_kind == "gravity" else SavedText.petroleum_prediction_fire(v),
			"unit": func(): return "SpecificGravity" if prediction_kind == "gravity" else "Kelvin",
			"scale": func(): return 1.0,
			"offset": func(): return 0.0 if prediction_kind == "gravity" else CELSIUS_ZERO_K},
	}


func _alias_study_column() -> void:
	claim = study_column.claim
	role = study_column.role
	study_line = study_column.study_line
	study_limits = study_column.study_limits
	predicted_label = study_column.predicted_label
	predicted = study_column.predicted
	tolerance = study_column.tolerance


## The inputs for what the claim's baseline (else the screen's reading)
## measured, set up again when that changes.
func _sync_prediction_kind() -> void:
	var found: Variant = StudyColumn.datum_of(study_column._baseline_source())
	var kind := prediction_kind
	if found is Dictionary and found.has("Measurement"):
		kind = "gravity" if str(found.Measurement.get("instrument", "")) == HYDROMETER else "fire"
	if kind == prediction_kind: return
	prediction_kind = kind
	var range_spec: Dictionary = PREDICTIONS[kind]
	StudyColumn.configure(predicted, range_spec.spin)
	StudyColumn.configure(tolerance, range_spec.tolerance)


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
static func record_is_petroleum(record: Dictionary) -> bool:
	for step: Dictionary in record.get("steps", []):
		var operation: Variant = step.get("operation")
		if operation is Dictionary and not operation.is_empty() and OPERATIONS.has(str(operation.keys()[0])):
			return true
	return false


## The newest record's fire test or gravity reading.
func evidence_source() -> Dictionary:
	if NotebookWorkspace.notebook == null: return {}
	var listed: Array = NotebookWorkspace.notebook.get_state().get("records", [])
	for index in range(listed.size() - 1, -1, -1):
		var record: Dictionary = listed[index]
		if not record_is_petroleum(record): continue
		for step_index in range(record.steps.size() - 1, -1, -1):
			var step: Dictionary = record.steps[step_index]
			var operation: Variant = step.operation
			if not operation is Dictionary: continue
			var wanted := FIRE_TESTER if operation.has("FireTestOil") else (HYDROMETER if operation.has("MeasureOilGravity") else "")
			if wanted.is_empty(): continue
			var measured: Array = step.report.get("measurements", [])
			for datum in measured.size():
				if str(measured[datum].get("instrument", "")) == wanted:
					return {"source": {"record": record.metadata.id, "step": step_index, "datum": {"Measurement": datum}},
						"rationale": SavedText.PETROLEUM_FIRE_TEST if wanted == FIRE_TESTER else SavedText.ORGANIC_GRAVITY}
	return {}


func _record_dates() -> Dictionary:
	return SandboxWorkspace.session.research_record_dates() if SandboxWorkspace.active and SandboxWorkspace.session != null and SandboxWorkspace.session.has_method("research_record_dates") else {}


func _own_records() -> Array:
	if NotebookWorkspace.notebook == null: return []
	return NotebookWorkspace.notebook.get_state().get("records", []).filter(record_is_petroleum)


func _render_records() -> void:
	View.clear(records)
	var notebook: RefCounted = NotebookWorkspace.notebook
	if notebook == null: return
	var dates := _record_dates()
	var shown := 0
	var listed: Array = notebook.get_state().get("records", [])
	for index in range(listed.size() - 1, -1, -1):
		var record: Dictionary = listed[index]
		if not record_is_petroleum(record): continue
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
	_sync_prediction_kind()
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


## One step of a work: what was done (to what, and the still's receivers),
## what was read, the burner's heat and what was seen.
func _render_entry(group: Control, entry: Dictionary, prefix: String) -> void:
	var kind := str(entry.get("kind", ""))
	if OPS.has(kind):
		var op := tr(OPS[kind])
		var from: PackedStringArray = []
		for input: Dictionary in entry.get("inputs", []):
			from.append(container_name(str(input.tag), input.get("number")))
		if not from.is_empty(): op += "　" + "　".join(from)
		_line(group, op, "MutedLabel", prefix + "Op")
	var number := 0
	for receiver: Dictionary in entry.get("cuts", []):
		number += 1
		var code := str(receiver.get("upper", ""))
		_line(group, tr("petroleum_lab.input.cut") % [number, tr(str(CUTS.get(code, "")))] + "　" + id_name(str(receiver.id)), "MonoLabel", "%sCut_%d" % [prefix, number])
	number = 0
	for reading: Dictionary in entry.get("readings", []):
		number += 1
		_line(group, reading_line(reading, str(reading.get("vessel", ""))), "MonoLabel", "%sReading_%d_%s" % [prefix, number, str(reading.get("meter", ""))])
	var heat: Variant = entry.get("heat_kj")
	if heat != null:
		_line(group, tr("petroleum_lab.reading.heat") % Bar.grouped("%.0f" % float(heat)), "MonoLabel", prefix + "Heat")
	number = 0
	for seen: Dictionary in entry.get("seen", []):
		number += 1
		var vessel: Dictionary = seen.get("vessel", {})
		_line(group, seen_text(container_name(str(vessel.get("tag", "")), vessel.get("number")), seen.get("codes", [])), "", "%sSeen_%d" % [prefix, number])


## 「%s（第 %d 日）」 with the day the work's record was completed.
func _batch_heading(batch: Dictionary, own: Array, dates: Dictionary) -> String:
	var action := str(batch.get("action", ""))
	var work_name := tr("research_work.job.panel_name") % [tr("petroleum_lab.title"), SavedText.action_name(action)]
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
		group.name = "PetroleumBatch_%d" % index
		group.add_theme_constant_override("separation", 2)
		_line(group, _batch_heading(batches[index], own, dates), "NoteLabel", "PetroleumBatchHeading_%d" % index)
		var number := 0
		for entry: Dictionary in batches[index].get("steps", []):
			number += 1
			_render_entry(group, entry, "Petroleum%d_%d_" % [index, number])


# --- 「実験台へ送る」 ------------------------------------------------------------

## Why the petroleum bench cannot take a sample now ("" when it can): a
## pending work is delivered only onto the bench as it was.
static func send_refusal() -> String:
	return _t(SEND_REFUSALS.bench) if not Work.pending(KEY).is_empty() else ""


## 「%s %s g を実験台へ送りました。」: the sample by the name the bench lists
## it by.
static func sent_text(reply: Dictionary) -> String:
	var container := str(reply.get("container", ""))
	var name := id_name(container)
	var bench: Variant = NotebookWorkspace.ensure_petroleum().get_state().get("bench")
	if bench is Dictionary:
		for lot: Dictionary in bench.get("lots", []):
			if str(lot.id) == container: name = listed_name(lot)
	return _t("petroleum_lab.sent") % [name, Bar.grouped(str(int(reply.get("grams", 0))))]


## The catalog sentence of a refused send.
static func send_error_text(response: Dictionary) -> String:
	var error: Dictionary = response.get("error", {})
	var code := str(error.get("code", ""))
	if SEND_REFUSALS.has(code): return _t(SEND_REFUSALS[code])
	var petroleum: GDScript = load("res://scripts/petroleum_panel.gd")
	return str(petroleum.error_text(response))


## The amount to send (g) of `held_kg` of the stock `kind` (`crude`: well
## `id`'s tank; `rock`: pit `id`'s pile; `acid`: lead-chamber works `id`'s
## warehouse) of `region`. `done` takes the reply.
static func open_send_dialog(host: Node, region: int, kind: String, id: int, held_kg: float, done: Callable) -> ConfirmationDialog:
	return open_amount_dialog(host, held_kg, send_refusal(),
		func(grams: int) -> Dictionary: return send_to_bench(region, kind, id, grams), done)


## 「実験台へ送る」: the amount (g) of `held_kg` to send. `refusal` is why the
## bench cannot take a sample now ("" when it can); `send` carries the grams
## and `done` takes its reply. Also used by the dyeing bench's paste
## (ORG1f-2).
static func open_amount_dialog(host: Node, held_kg: float, refusal: String, send: Callable, done: Callable) -> ConfirmationDialog:
	var dialog := ConfirmationDialog.new()
	dialog.name = "SendToBenchDialog"
	dialog.title = _t("petroleum_lab.send")
	dialog.get_ok_button().text = _t("planet.ship.send")
	dialog.get_cancel_button().text = _t("planet.ship.cancel")
	View.style_dialog(dialog, preload("res://themes/instrument.tres"))
	var form := VBoxContainer.new()
	form.add_theme_constant_override("separation", 8)
	dialog.add_child(form)
	var row := View.row(form)
	row.add_theme_constant_override("separation", 12)
	row.add_child(View.label(_t("planet.field.amount"), "MutedLabel"))
	var amount := SpinBox.new()
	amount.name = "SendToBenchAmount"
	amount.min_value = 1
	amount.max_value = maxf(1.0, floorf(held_kg * 1000.0))
	amount.step = 1
	amount.allow_greater = true
	amount.suffix = "g"
	amount.value = minf(500.0, amount.max_value)
	amount.custom_minimum_size.x = 200
	row.add_child(amount)
	var refused := View.label(refusal, "DangerLabel", true)
	refused.name = "SendToBenchRefusal"
	refused.custom_minimum_size.x = 360
	refused.visible = not refused.text.is_empty()
	form.add_child(refused)
	dialog.get_ok_button().disabled = refused.visible
	dialog.confirmed.connect(func():
		done.call(send.call(int(round(amount.value))))
		dialog.queue_free())
	dialog.canceled.connect(dialog.queue_free)
	host.add_child(dialog)
	dialog.popup_centered(Vector2i(440, 180))
	return dialog


## Carries `grams` to the bench; the world's stock is drawn only if the bench
## takes it.
static func send_to_bench(region: int, kind: String, id: int, grams: int) -> Dictionary:
	var refused := send_refusal()
	if not refused.is_empty():
		return {"ok": false, "error": {"kind": "petroleum", "code": "bench"}}
	var reply: Dictionary = SandboxWorkspace.session.send_petroleum_to_bench_in(
		RegionWorkspace.session, region, kind, id, grams, NotebookWorkspace.ensure_petroleum())
	if reply.get("ok", false):
		RegionWorkspace.refresh_view()
		SandboxWorkspace.changed.emit()
	return reply
