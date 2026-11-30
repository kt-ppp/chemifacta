extends VBoxContainer
## POLY1b-2 (docs/design/poly1b2-screens.md): the 「ゴム」 tab of the
## 「高分子の実験」 screen. Three columns — materials and containers (left);
## coagulating, milling, pouring, curing, determining and trying, the draft
## queue and the results grouped by work (centre); the research notebook
## (right). The native RubberLabSession owns the bench and its chemistry and
## returns only material names, readings and what is seen; this script renders
## its state and drafts. Its research work, estimates and locks use the key
## "rubber".

const KEY := "rubber"
const View = preload("res://scripts/research_notebook.gd")
const StudyColumn = preload("res://scripts/study_column.gd")
const Work = preload("res://scripts/research_panel_work.gd")
const SavedText = preload("res://scripts/saved_text.gd")
const Metallurgy = preload("res://scripts/metallurgy_panel.gd")
const Bar = preload("res://scripts/sandbox_bar.gd")

const KEEP := ["RubberSamplesScroll", "RubberOperationsScroll", "RubberNotebookScroll"]
## The stocks' own names, by container tag.
const STOCK_NAMES := {
	"latex_stock": "rubber_panel.name.latex_stock",
	"acid_stock": "rubber_panel.name.acid_stock",
	"sulphur_stock": "rubber_panel.name.sulphur_stock",
}
const STOCK_ORDER := ["latex_stock", "acid_stock", "sulphur_stock"]
## The names of made containers, numbered in the order made.
const KINDS := {
	"raw": "rubber_panel.material.raw_rubber",
	"serum": "rubber_panel.material.latex_serum",
	"mix": "rubber_panel.kind.mix",
	"piece": "rubber_panel.kind.piece",
	"extract": "rubber_panel.kind.extract",
	"received": "rubber_panel.kind.received",
}
## What a lot is made of, by its ledger material. TODO(coordinator): a piece
## of acetic acid has no material name yet.
const MATERIALS := {
	"material.rubber_latex": "rubber_panel.material.rubber_latex",
	"material.latex_serum": "rubber_panel.material.latex_serum",
	"material.raw_rubber": "rubber_panel.material.raw_rubber",
	"material.rubber_sulfur_mix": "rubber_panel.material.rubber_sulfur_mix",
	"material.soft_vulcanized_rubber": "rubber_panel.material.soft_vulcanized_rubber",
	"material.ebonite": "rubber_panel.material.ebonite",
	"material.rubber_acetone_extract": "rubber_panel.material.rubber_acetone_extract",
	"species.legacy_063": "location_study.material_name.sulfur",
}
## Containers whose name does not say what is in them: listed with it.
const SHOWS_MATERIAL := ["mix", "piece", "received"]
## The bench's stock container IDs.
const STOCK_IDS := {
	"rubber-latex": "latex_stock",
	"rubber-acetic-acid": "acid_stock",
	"rubber-sulphur": "sulphur_stock",
}
## Draft step kinds -> [work action key, name].
const STEPS := {
	"coagulate": ["rubber_coagulate", "rubber_panel.op.coagulate"],
	"mill": ["rubber_mill", "rubber_panel.op.mill"],
	"pour": ["rubber_pour", "rubber_panel.op.pour"],
	"cure": ["rubber_cure", "rubber_panel.op.cure"],
	"assay": ["rubber_assay", "rubber_panel.op.assay"],
	"swell": ["rubber_trial", "rubber_panel.op.swell"],
	"stretch": ["rubber_trial", "rubber_panel.op.stretch"],
	"weigh": ["rubber_weigh", "organic_panel.weigh"],
	"observe": ["rubber_observe", "ceramics_panel.observe"],
}
## The first of these among the draft's steps names the work (the session
## does the same).
const WORK_ORDER := ["cure", "assay", "mill", "coagulate", "swell", "stretch", "pour", "weigh", "observe"]
## The containers a rubber piece may be in.
const RUBBER_TAGS := ["mix", "piece", "raw", "received"]
## The newest containers a choice can take when the step runs (also ones the
## same work makes first).
const AUTOS := {
	"mill": ["raw"],
	"cure": ["mix", "piece"],
	"assay": ["mix", "piece"],
	"swell": ["mix", "piece", "raw"],
	"stretch": ["mix", "piece", "raw"],
}
## Materials that may be poured onto more of themselves.
const POURABLE := ["material.rubber_latex", "material.latex_serum", "substance.acetic_acid", "species.legacy_063"]
const REFUSALS := {
	"input": "rubber_panel.refusal.input",
	"short": "rubber_panel.refusal.short",
	"charge_range": "rubber_panel.refusal.charge_range",
	"not_latex": "rubber_panel.refusal.not_latex",
	"not_acid": "rubber_panel.refusal.not_acid",
	"acid_dose": "rubber_panel.refusal.acid_dose",
	"not_raw_rubber": "rubber_panel.refusal.not_raw_rubber",
	"not_sulphur": "rubber_panel.refusal.not_sulphur",
	"not_mix": "rubber_panel.refusal.not_mix",
	"already_cured": "rubber_panel.refusal.already_cured",
	"recipe_unmeasured": "rubber_panel.refusal.recipe_unmeasured",
	"temperature_unmeasured": "rubber_panel.refusal.temperature_unmeasured",
	"time_unmeasured": "rubber_panel.refusal.time_unmeasured",
	"source_conflict": "rubber_panel.refusal.source_conflict",
	"not_rubber": "rubber_panel.refusal.not_rubber",
	"sample_range": "rubber_panel.refusal.sample_range",
	"same_container": "rubber_panel.refusal.same_container",
	"container_busy": "rubber_panel.refusal.container_busy",
	"mix_rubber": "rubber_panel.refusal.mix_rubber",
}
const LOOKS := {
	"latex": "rubber_panel.look.latex",
	"serum": "rubber_panel.look.serum",
	"raw_rubber": "rubber_panel.look.raw_rubber",
	"sulphur_mix": "rubber_panel.look.sulphur_mix",
	"soft_rubber": "rubber_panel.look.soft_rubber",
	"ebonite": "rubber_panel.look.ebonite",
	"acetone_extract": "rubber_panel.look.acetone_extract",
	"acetic_acid": "rubber_panel.look.acetic_acid",
	"sulphur": "rubber_panel.look.sulphur",
	"unknown": "rubber_panel.look.unknown",
}
const SWELLING := {
	"swells_and_dissolves": "rubber_panel.swelling.swells_and_dissolves",
	"swells_undissolved": "rubber_panel.swelling.swells_undissolved",
	"hardly_swells": "rubber_panel.swelling.hardly_swells",
}
const STRETCH := {
	"plastic_tacky": "rubber_panel.stretch.plastic_tacky",
	"weak_stretchy": "rubber_panel.stretch.weak_stretchy",
	"elastic": "rubber_panel.stretch.elastic",
	"stiffer": "rubber_panel.stretch.stiffer",
	"hard": "rubber_panel.stretch.hard",
}
const BALANCE := "rubber-balance"
const THERMOMETER := "rubber-thermometer"
const SULPHUR_ASSAY := "rubber-sulphur-assay"
const SHOWN_BATCHES := 3

var session: RefCounted
var status: Label
# Left: materials and containers
var source_choice: OptionButton
var source_items: Array = []
var container_list: VBoxContainer
# Centre
var _operations_scroll: ScrollContainer
## Container choices by step kind (`pour_to` is the pour's destination).
var choices := {}
var latex_grams: SpinBox
var acid_grams: SpinBox
var mill_grams: SpinBox
var sulphur_grams: SpinBox
var pour_grams: SpinBox
var cure_temperature: OptionButton
var cure_minutes: OptionButton
var assay_grams: SpinBox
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
var records: VBoxContainer

var _working := false
var _preparing: Label
var _shown_results := ""
var _estimated := {}
var _estimating := {}
var _day := 0
var _pending_text := ""


## A made container's name 「<kind> <number>」, or a stock's own name.
static func container_name(tag: String, number: Variant = null) -> String:
	if STOCK_NAMES.has(tag): return str(TranslationServer.translate(STOCK_NAMES[tag]))
	if not KINDS.has(tag): return ""
	var kind := str(TranslationServer.translate(KINDS[tag]))
	if number == null: return kind
	return str(TranslationServer.translate("rubber_panel.name.numbered")) % [kind, int(number)]


static func material_name(material: String) -> String:
	return str(TranslationServer.translate(MATERIALS[material])) if MATERIALS.has(material) else ""


## A container as the lists and choices show it: its name, followed by what
## is in it when the name does not say.
static func listed_name(item: Dictionary) -> String:
	var tag := str(item.get("tag", ""))
	var name := container_name(tag, item.get("number"))
	var material := material_name(str(item.get("material", "")))
	if tag in SHOWS_MATERIAL and not material.is_empty():
		return name + "　" + material
	return name


## The name of a container ID `rubber-<tag>-<step>-<number>` or of a stock
## (the research notebook has only the ID).
static func id_name(id: String) -> String:
	if STOCK_IDS.has(id): return container_name(STOCK_IDS[id])
	var parts := id.split("-")
	if parts.size() == 4 and parts[0] == "rubber" and KINDS.has(parts[1]) and parts[3].is_valid_int():
		return container_name(parts[1], int(parts[3]))
	return ""


static func refusal_text(response: Dictionary) -> String:
	var error: Dictionary = response.get("error", {})
	var code := str(error.get("code", ""))
	if str(error.get("kind", "")) == "rubber_lab" and REFUSALS.has(code):
		return str(TranslationServer.translate(REFUSALS[code]))
	return Work.ResearchJobs.refusal_text(response)


## What a look or a trial shows, after the container's name.
static func seen_text(name: String, trial: String, code: String) -> String:
	var said := ""
	match trial:
		"look":
			if LOOKS.has(code): said = str(TranslationServer.translate(LOOKS[code]))
		"swelling":
			if SWELLING.has(code): said = str(TranslationServer.translate("rubber_panel.line.swelling")) % str(TranslationServer.translate(SWELLING[code]))
		"stretch":
			if STRETCH.has(code): said = str(TranslationServer.translate("rubber_panel.line.stretch")) % str(TranslationServer.translate(STRETCH[code]))
	if said.is_empty(): return ""
	return name + "　" + said


## One reading as shown: 「<container>　<instrument> value unit」.
static func reading_line(reading: Dictionary, at: String) -> String:
	var elec: GDScript = load("res://scripts/elec_panel.gd")
	var text := ""
	match str(reading.get("instrument", "")):
		BALANCE:
			text = str(TranslationServer.translate("elec_panel.reading.balance")) % elec._measure_text(reading, 1000.0, 2)
		THERMOMETER:
			text = str(TranslationServer.translate("salt_panel.obs.temperature")) % elec._temp_text(reading)
		SULPHUR_ASSAY:
			text = str(TranslationServer.translate("rubber_panel.reading.sulphur")) % elec._measure_text(reading, 100.0, 2)
		_:
			text = View.quantity_text(reading)
	var head := id_name(at)
	return text if head.is_empty() else head + "　" + text


func _ready() -> void:
	add_theme_constant_override("separation", 8)
	session = NotebookWorkspace.ensure_rubber()
	session.open_bench()
	var body := View.row(self)
	body.size_flags_vertical = Control.SIZE_EXPAND_FILL
	body.add_theme_constant_override("separation", 10)
	_build_samples(body)
	_build_operations(body)
	_build_notebook(body)
	status = View.label("", "DangerLabel", true)
	status.name = "RubberStatus"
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
	_fill_destinations()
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


func _build_samples(parent: Control) -> void:
	var frame := View.panel(parent, tr("ceramics_panel.column.samples"), 346)
	var scroll := View.scrollbox(frame)
	scroll.name = "RubberSamplesScroll"
	var left := View.column(scroll)
	left.add_theme_constant_override("separation", 5)
	source_choice = _dropdown(left, "RubberSources")
	var row := View.row(left)
	row.add_theme_constant_override("separation", 4)
	View.button(row, tr("ceramics_panel.observe"), _queue_source.bind("observe")).name = "RubberObserve"
	View.button(row, tr("organic_panel.weigh"), _queue_source.bind("weigh")).name = "RubberWeigh"
	left.add_child(HSeparator.new())
	container_list = View.column(left)
	container_list.name = "RubberContainers"
	container_list.add_theme_constant_override("separation", 2)


func _operation(parent: Control, kind: String) -> VBoxContainer:
	if parent.get_child_count() > 0: parent.add_child(HSeparator.new())
	var box := View.column(parent)
	box.name = "RubberOp_" + kind
	box.add_theme_constant_override("separation", 4)
	box.add_child(View.label(tr(STEPS[kind][1]), "SectionTitle"))
	return box


func _note(parent: Control, key: String, node_name: String) -> void:
	var note := View.label(tr(key), "MutedLabel", true)
	note.name = node_name
	parent.add_child(note)


func _action_button(parent: Control, kind: String, node_name: String, action: Callable) -> void:
	View.button(parent, tr(STEPS[kind][1]), action).name = node_name


func _build_operations(parent: Control) -> void:
	var frame := View.panel(parent, tr("metallurgy_panel.column.operations"), 500)
	frame.get_parent().size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_operations_scroll = View.scrollbox(frame)
	_operations_scroll.name = "RubberOperationsScroll"
	var col := View.column(_operations_scroll)
	col.add_theme_constant_override("separation", 5)
	var operations := View.column(col)
	operations.add_theme_constant_override("separation", 5)

	var coagulate := _operation(operations, "coagulate")
	latex_grams = _grams_row(coagulate, "RubberLatexGrams", 50.0, 2000.0, 1.0, 200.0, container_name("latex_stock"))
	acid_grams = _grams_row(coagulate, "RubberAcidGrams", 0.1, 50.0, 0.1, 1.0, container_name("acid_stock"))
	_action_button(coagulate, "coagulate", "RubberCoagulate", _queue_coagulate)

	var mill := _operation(operations, "mill")
	choices["mill"] = _dropdown(View.row(mill), "RubberMillSource")
	mill_grams = _grams_row(mill, "RubberMillGrams", 5.0, 1000.0, 0.1, 50.0)
	sulphur_grams = _grams_row(mill, "RubberSulphurGrams", 0.1, 500.0, 0.1, 5.0, container_name("sulphur_stock"))
	_action_button(mill, "mill", "RubberMill", _queue_mill)

	var pour := _operation(operations, "pour")
	choices["pour"] = _dropdown(View.row(pour), "RubberPourFrom")
	var to_line := View.row(pour)
	to_line.add_theme_constant_override("separation", 6)
	var to_label := View.label(tr("lab_bench.build_operations.option_2"), "NoteLabel")
	to_label.name = "RubberPourToLabel"
	to_line.add_child(to_label)
	choices["pour_to"] = _dropdown(to_line, "RubberPourTo")
	pour_grams = _grams_row(pour, "RubberPourGrams", 0.1, 2000.0, 0.1, 20.0)
	_action_button(pour, "pour", "RubberPour", _queue_pour)

	var cure := _operation(operations, "cure")
	_note(cure, "rubber_panel.note.cure", "RubberNoteCure")
	choices["cure"] = _dropdown(View.row(cure), "RubberCureSource")
	var conditions := View.row(cure)
	conditions.add_theme_constant_override("separation", 6)
	cure_temperature = _dropdown(conditions, "RubberCureTemperature")
	cure_minutes = _dropdown(conditions, "RubberCureMinutes")
	cure_temperature.item_selected.connect(func(_i: int): _fill_minutes())
	_fill_temperatures()
	_action_button(cure, "cure", "RubberCure", _queue_cure)

	var assay := _operation(operations, "assay")
	_note(assay, "rubber_panel.note.assay", "RubberNoteAssay")
	choices["assay"] = _dropdown(View.row(assay), "RubberAssaySource")
	var limits := _limits()
	var range_g: Array = limits.get("assay_sample_g", [0.8, 1.2])
	assay_grams = _grams_row(assay, "RubberAssayGrams", float(range_g[0]), float(range_g[1]), 0.01, float(limits.get("assay_default_g", 1.0)))
	_action_button(assay, "assay", "RubberAssay", func(): _queue_lot("assay", {"grams": snappedf(assay_grams.value, 0.01)}))

	var swell := _operation(operations, "swell")
	_note(swell, "rubber_panel.note.trial", "RubberNoteTrial")
	choices["swell"] = _dropdown(View.row(swell), "RubberSwellSource")
	_action_button(swell, "swell", "RubberSwell", func(): _queue_lot("swell", {}))

	var stretch := _operation(operations, "stretch")
	choices["stretch"] = _dropdown(View.row(stretch), "RubberStretchSource")
	_action_button(stretch, "stretch", "RubberStretch", func(): _queue_lot("stretch", {}))

	col.add_child(HSeparator.new())
	col.add_child(View.label(tr("research_work.draft.title"), "NoteLabel"))
	draft_rows = View.column(col)
	draft_rows.name = "RubberDraftRows"
	draft_rows.add_theme_constant_override("separation", 2)
	draft_estimate = View.label("", "MutedLabel", true)
	draft_estimate.name = "RubberDraftEstimate"
	col.add_child(draft_estimate)
	var actions := View.row(col)
	actions.name = "RubberDraftActions"
	View.button(actions, tr("research_work.draft.request"), request_draft).name = "RubberDraftRequest"
	View.button(actions, tr("research_work.draft.clear"), clear_draft).name = "RubberDraftClear"

	col.add_child(HSeparator.new())
	pending_line = View.label("", "NoteLabel", true)
	pending_line.name = "RubberPending"
	col.add_child(pending_line)
	results = View.column(col)
	results.name = "RubberResults"
	results.add_theme_constant_override("separation", 2)


# --- the cure's conditions ------------------------------------------------------

func _conditions() -> Array:
	var conditions: Variant = _limits().get("cure_conditions")
	return conditions if conditions is Array else []


func _fill_temperatures() -> void:
	cure_temperature.clear()
	var seen: Array = []
	for condition: Dictionary in _conditions():
		var celsius := float(condition.temperature_c)
		if seen.has(celsius): continue
		seen.append(celsius)
		View.add_option(cure_temperature, tr("salt_panel.input.temperature") % int(round(celsius)), celsius)
	View.choose(cure_temperature, 135.0)
	if cure_temperature.selected < 0 and cure_temperature.item_count > 0: cure_temperature.select(0)
	_fill_minutes(90.0)


## The times measured at the chosen temperature (keeping the chosen one).
func _fill_minutes(wanted: float = -1.0) -> void:
	var previous: Variant = View.value(cure_minutes) if cure_minutes.item_count > 0 else null
	if wanted < 0.0 and previous != null: wanted = float(previous)
	cure_minutes.clear()
	var celsius: Variant = View.value(cure_temperature) if cure_temperature.item_count > 0 else null
	if celsius == null: return
	for condition: Dictionary in _conditions():
		if not is_equal_approx(float(condition.temperature_c), float(celsius)): continue
		var minutes := float(condition.minutes)
		View.add_option(cure_minutes, tr("elec_panel.input.minutes") % str(int(round(minutes))), minutes)
	View.choose(cure_minutes, wanted)
	if cure_minutes.selected < 0 and cure_minutes.item_count > 0: cure_minutes.select(0)
	if draft_estimate != null and not draft.is_empty(): _refresh_estimates()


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


func _item(id: String) -> Dictionary:
	for item: Dictionary in source_items:
		if str(item.id) == id: return item
	return {}


## The containers with one of `tags`, after the `auto` kinds (the newest of
## a kind when the step runs, also one the same work makes first).
func _fill(control: OptionButton, tags: Array, auto: Array = [], first: String = "") -> void:
	var previous := str(View.value(control)) if control.item_count > 0 and control.selected >= 0 else ""
	control.clear()
	for tag: String in auto:
		View.add_option(control, container_name(tag), "auto:" + tag)
	for item: Dictionary in source_items:
		if tags.is_empty() or str(item.tag) in tags:
			View.add_option(control, str(item.name), str(item.id))
	if not previous.is_empty(): View.choose(control, previous)
	elif not first.is_empty(): View.choose(control, first)
	if control.selected < 0 and control.item_count > 0: control.select(0)
	control.tooltip_text = control.get_item_text(control.selected) if control.selected >= 0 else ""


## The number the next new piece gets: the bench's, after the new pieces the
## draft makes first.
func _next_piece() -> int:
	var drafted := draft.filter(func(step: Dictionary): return str(step.kind) == "pour" and not step.has("to")).size()
	return int(_bench().get("next_piece", 1)) + drafted


## A new piece (by the number it will get), then the containers the chosen
## source may be poured onto: more of the same liquid or powder.
func _fill_destinations() -> void:
	if not choices.has("pour_to"): return
	var control: OptionButton = choices["pour_to"]
	var previous: Variant = View.value(control) if control.item_count > 0 else null
	control.clear()
	View.add_option(control, container_name("piece", _next_piece()), "")
	var from: OptionButton = choices["pour"]
	var source := _item(str(View.value(from))) if from.item_count > 0 and from.selected >= 0 else {}
	if str(source.get("material", "")) in POURABLE:
		for item: Dictionary in source_items:
			if str(item.id) != str(source.id) and str(item.material) == str(source.material):
				View.add_option(control, str(item.name), str(item.id))
	if previous != null: View.choose(control, previous)
	if control.selected < 0: control.select(0)
	control.tooltip_text = control.get_item_text(control.selected)


func _render_sources(bench: Dictionary) -> void:
	var items: Array = _ordered(bench.get("lots", []))
	for item: Dictionary in items:
		item["name"] = listed_name(item)
	if JSON.stringify(items) == JSON.stringify(source_items):
		_fill_destinations()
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
	_fill(choices["mill"], ["raw", "piece", "received"], AUTOS.mill, "auto:raw")
	_fill(choices["pour"], [], [], "rubber-latex")
	for kind: String in ["cure", "assay", "swell", "stretch"]:
		_fill(choices[kind], RUBBER_TAGS, AUTOS[kind], "auto:mix")
	_fill_destinations()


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
	var step := {"kind": kind, "name": chosen[1], "lot": chosen[0]}
	step.merge(extra)
	add_step(step)


func _queue_coagulate() -> void:
	add_step({"kind": "coagulate", "grams": snappedf(latex_grams.value, 1.0), "acid_grams": snappedf(acid_grams.value, 0.1)})


func _queue_mill() -> void:
	var chosen := _chosen(choices["mill"])
	add_step({"kind": "mill", "name": chosen[1], "rubber": chosen[0], "grams": snappedf(mill_grams.value, 0.1),
		"sulphur_grams": snappedf(sulphur_grams.value, 0.1)})


func _queue_pour() -> void:
	var from := _chosen(choices["pour"])
	var to := _chosen(choices["pour_to"])
	var to_name: String = (choices["pour_to"] as OptionButton).get_item_text(choices["pour_to"].selected)
	var step := {"kind": "pour", "name": from[1], "from": from[0], "grams": snappedf(pour_grams.value, 0.1), "to_name": to_name}
	if not str(to[0]).is_empty(): step["to"] = to[0]
	add_step(step)


func _queue_cure() -> void:
	var chosen := _chosen(choices["cure"])
	if cure_temperature.selected < 0 or cure_minutes.selected < 0: return
	add_step({"kind": "cure", "name": chosen[1], "mix": chosen[0], "temperature_c": float(View.value(cure_temperature)),
		"minutes": float(View.value(cure_minutes))})


func add_step(step: Dictionary) -> void:
	draft.append(step)
	_estimated.erase("draft")
	_render_draft()
	_fill_destinations()
	_refresh_estimates()


func remove_step(index: int) -> void:
	if index < 0 or index >= draft.size(): return
	draft.remove_at(index)
	_estimated.erase("draft")
	_render_draft()
	_fill_destinations()
	_refresh_estimates()


func clear_draft() -> void:
	draft.clear()
	_estimated.erase("draft")
	_render_draft()
	_fill_destinations()
	_refresh_estimates()


## The draft as the session reads it. A new piece's destination is left out.
func _draft_steps() -> Array:
	var steps: Array = []
	for step: Dictionary in draft:
		var copy := step.duplicate(true)
		copy.erase("name")
		copy.erase("to_name")
		steps.append(copy)
	return steps


static func draft_action(steps: Array) -> String:
	for main: String in WORK_ORDER:
		for step: Dictionary in steps:
			if str(step.kind) == main: return str(STEPS[main][0])
	return "rubber_observe"


func request_draft() -> Dictionary:
	if draft.is_empty(): return {"ok": false}
	var steps := _draft_steps()
	var response := _request(steps, draft_action(steps), find_child("RubberDraftActions", true, false))
	if response.get("ok", false):
		draft.clear()
		_render_draft()
		_fill_destinations()
	return response


## 「温度 %d ℃　時間 %d 分」.
static func cure_conditions_text(celsius: float, minutes: float) -> String:
	return str(TranslationServer.translate("salt_panel.input.temperature")) % int(round(celsius)) + "　" + str(TranslationServer.translate("elec_panel.input.minutes")) % str(int(round(minutes)))


func _step_text(step: Dictionary) -> String:
	var kind := str(step.kind)
	var parts: Array[String] = [tr(str(STEPS[kind][1])), str(step.get("name", ""))]
	match kind:
		"coagulate":
			parts.append(container_name("latex_stock") + " " + grams_text(float(step.grams)))
			parts.append(container_name("acid_stock") + " " + grams_text(float(step.acid_grams)))
		"mill":
			parts.append(grams_text(float(step.grams)))
			parts.append(container_name("sulphur_stock") + " " + grams_text(float(step.sulphur_grams)))
		"pour":
			parts.append(grams_text(float(step.grams)))
			parts.append(tr("lab_bench.build_operations.option_2") + " " + str(step.get("to_name", "")))
		"cure":
			parts.append(cure_conditions_text(float(step.temperature_c), float(step.minutes)))
		"assay":
			parts.append(grams_text(float(step.grams)))
	return "　".join(PackedStringArray(parts.filter(func(p: String): return not p.is_empty())))


func _render_draft() -> void:
	View.clear(draft_rows)
	for index in draft.size():
		var line := View.row(draft_rows)
		line.name = "RubberDraftStep_%d" % (index + 1)
		var text := View.label(tr("research_work.draft.number") % (index + 1) + " " + _step_text(draft[index]), "MonoLabel", true)
		text.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		line.add_child(text)
		View.button(line, tr("research_work.draft.remove"), remove_step.bind(index)).name = "RubberDraftRemove_%d" % (index + 1)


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
	scroll.name = "RubberNotebookScroll"
	var right := View.column(scroll)
	right.add_theme_constant_override("separation", 5)
	claim = LineEdit.new()
	claim.name = "RubberClaim"
	claim.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	right.add_child(claim)
	View.button(right, tr("recovery_panel.ready.button_7"), create_claim).name = "RubberAddClaim"
	predicted_label = View.label("", "NoteLabel", true)
	predicted_label.name = "RubberPredictedLabel"
	right.add_child(predicted_label)
	predicted = SpinBox.new()
	predicted.name = "RubberPredicted"
	predicted.min_value = 0.0
	predicted.max_value = 50.0
	predicted.step = 0.01
	predicted.suffix = " %"
	predicted.value = 2.0
	predicted.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	predicted.value_changed.connect(func(_v: float): _render_prediction_label())
	right.add_child(predicted)
	right.add_child(View.label(tr("recovery_panel.ready.tolerance"), "NoteLabel", true))
	tolerance = SpinBox.new()
	tolerance.name = "RubberTolerance"
	tolerance.min_value = 0.05
	tolerance.max_value = 10.0
	tolerance.step = 0.05
	tolerance.suffix = " %"
	tolerance.value = 0.3
	tolerance.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	right.add_child(tolerance)
	View.button(right, tr("recovery_panel.ready.button_8"), predict).name = "RubberPredict"
	role = View.option(right, tr("recovery_panel.ready.option"))
	role.name = "RubberEvidenceRole"
	for entry in [[tr("recovery_panel.ready.text_3"), "observation"], [tr("recovery_panel.ready.text_4"), "validation"], [tr("recovery_panel.ready.text_5"), "reproduction"]]:
		View.add_option(role, entry[0], entry[1])
	View.button(right, tr("recovery_panel.ready.button_9"), link_evidence).name = "RubberEvidence"
	study_line = View.label("", "NoteLabel", true)
	study_line.name = "RubberStage"
	right.add_child(study_line)
	study_limits = StudyColumn.limits_label(right, "RubberLimits")
	right.add_child(HSeparator.new())
	records = View.column(right)
	records.name = "RubberRecords"
	records.add_theme_constant_override("separation", 6)
	_render_prediction_label()


func _render_prediction_label() -> void:
	if predicted_label == null or predicted == null: return
	predicted_label.text = tr("rubber_panel.predict_sulphur") % ("%.2f" % predicted.value)


func create_claim() -> Dictionary:
	var notebook: RefCounted = NotebookWorkspace.notebook
	if notebook == null or claim.text.strip_edges().is_empty(): return {"ok": false}
	var id := NotebookWorkspace.next_id(notebook.get_state().get("claims", []))
	var response: Dictionary = StudyColumn.add_claim(notebook, id, claim.text)
	if response.get("ok", false):
		claim.text = ""
		session.set_claim(id)
	refresh()
	return response


func _claim_id() -> int:
	var id: Variant = session.get_state().get("claim")
	return int(id) if id != null else 0


func _claim() -> Dictionary:
	var id := _claim_id()
	if id == 0 or NotebookWorkspace.notebook == null: return {}
	for item: Dictionary in NotebookWorkspace.notebook.get_state().get("claims", []):
		if int(item.id) == id: return item
	return {}


func _notebook_result(response: Dictionary) -> Dictionary:
	status.text = "" if response.get("ok", false) else str(response.get("error", {}).get("message", ""))
	refresh()
	return response


func predict() -> Dictionary:
	var item := _claim()
	if item.is_empty(): return _notebook_result(NotebookWorkspace.failure(tr("research_notebook.prediction_dialog.error")))
	var predictions: Array = []
	for registered: Dictionary in item.get("predictions", {}).values():
		predictions.append(registered.prediction)
	var statement := SavedText.rubber_prediction_sulphur(predicted.value)
	var expected := View.quantity(predicted.value / 100.0, "Fraction", 0, tolerance.value / 100.0)
	return _notebook_result(NotebookWorkspace.notebook.register_prediction(int(item.id), {
		"id": NotebookWorkspace.next_id(predictions), "statement": statement, "expected": {"Measurement": expected}}))


## A record of this bench: one of its operations.
static func record_is_rubber(record: Dictionary) -> bool:
	var operations := ["PourRubber", "WeighRubber", "CoagulateLatex", "MillSulphur", "CureRubber", "AssayCombinedSulphur", "SwellRubber", "StretchRubber", "ObserveRubber"]
	for step: Dictionary in record.get("steps", []):
		var operation: Variant = step.get("operation")
		if operation is Dictionary and not operation.is_empty() and str(operation.keys()[0]) in operations:
			return true
	return false


## The newest record's combined-sulphur determination.
func evidence_source() -> Dictionary:
	if NotebookWorkspace.notebook == null: return {}
	var listed: Array = NotebookWorkspace.notebook.get_state().get("records", [])
	for index in range(listed.size() - 1, -1, -1):
		var record: Dictionary = listed[index]
		if not record_is_rubber(record): continue
		for step_index in range(record.steps.size() - 1, -1, -1):
			var step: Dictionary = record.steps[step_index]
			var operation: Variant = step.operation
			if not operation is Dictionary or not operation.has("AssayCombinedSulphur"): continue
			var measured: Array = step.report.get("measurements", [])
			for datum in measured.size():
				if str(measured[datum].get("instrument", "")) == SULPHUR_ASSAY:
					return {"source": {"record": record.metadata.id, "step": step_index, "datum": {"Measurement": datum}}, "rationale": SavedText.RUBBER_ASSAY}
	return {}


func link_evidence() -> Dictionary:
	var item := _claim()
	var source := evidence_source()
	if item.is_empty() or source.is_empty(): return _notebook_result(NotebookWorkspace.failure(tr("research_notebook.link_selected_evidence.error")))
	var evidence: Array = item.get("evidence", {}).values()
	var first: Variant = null
	for linked: Dictionary in evidence:
		if first == null or int(linked.id) < int(first): first = int(linked.id)
	var latest: Variant = null
	for registered: Dictionary in item.get("predictions", {}).values():
		if latest == null or int(registered.prediction.id) > int(latest): latest = int(registered.prediction.id)
	var chosen: Variant = "Observation"
	match str(View.value(role)):
		"validation":
			if first == null or latest == null: return _notebook_result(NotebookWorkspace.failure(tr("research_notebook.link_selected_evidence.error_2")))
			chosen = {"Validation": {"prediction": latest, "baseline": first, "control": null}}
		"reproduction":
			if first == null: return _notebook_result(NotebookWorkspace.failure(tr("research_notebook.link_selected_evidence.error_3")))
			chosen = {"Reproduction": {"baseline": StudyColumn.reproduction_baseline(NotebookWorkspace.notebook, item)}}
	return _notebook_result(NotebookWorkspace.notebook.link_evidence(int(item.id), {
		"id": NotebookWorkspace.next_id(evidence), "source": source.source, "stance": "Supports",
		"rationale": source.rationale, "role": chosen}))


func _record_dates() -> Dictionary:
	return SandboxWorkspace.session.research_record_dates() if SandboxWorkspace.active and SandboxWorkspace.session != null and SandboxWorkspace.session.has_method("research_record_dates") else {}


func _own_records() -> Array:
	if NotebookWorkspace.notebook == null: return []
	return NotebookWorkspace.notebook.get_state().get("records", []).filter(record_is_rubber)


func _render_records() -> void:
	View.clear(records)
	var notebook: RefCounted = NotebookWorkspace.notebook
	if notebook == null: return
	var dates := _record_dates()
	var shown := 0
	var listed: Array = notebook.get_state().get("records", [])
	for index in range(listed.size() - 1, -1, -1):
		var record: Dictionary = listed[index]
		if not record_is_rubber(record): continue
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
	var item := _claim()
	study_line.text = ""
	if not item.is_empty():
		var assessed: Dictionary = notebook.assess_claim(int(item.id))
		var stage := str(assessed.get("assessment", {}).get("stage", "Unobserved"))
		study_line.text = str(View.STAGES.get(stage, "")) + "\n" + str(item.statement)
	study_line.visible = not study_line.text.is_empty()
	StudyColumn.render_limits(study_limits, notebook, item)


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


## One step of a work: what was done (a cure with its conditions), what was
## read and what was seen.
func _render_entry(group: Control, entry: Dictionary, prefix: String) -> void:
	var kind := str(entry.get("kind", ""))
	if STEPS.has(kind):
		var op := tr(STEPS[kind][1])
		var set_to: Variant = entry.get("set")
		if set_to is Dictionary:
			op += "　" + cure_conditions_text(float(set_to.temperature_c), float(set_to.minutes))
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
		# What a trial shows is its result: in the body font, not as a note.
		_line(group, seen_text(container_name(str(vessel.get("tag", "")), vessel.get("number")), str(seen.get("trial", "")), str(seen.get("code", ""))), "", "%sSeen_%d" % [prefix, number])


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
		group.name = "RubberBatch_%d" % index
		group.add_theme_constant_override("separation", 2)
		_line(group, _batch_heading(batches[index], own, dates), "NoteLabel", "RubberBatchHeading_%d" % index)
		var number := 0
		for entry: Dictionary in batches[index].get("steps", []):
			number += 1
			_render_entry(group, entry, "Rubber%d_%d_" % [index, number])
