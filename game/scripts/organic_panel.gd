extends PanelContainer
## ORG1e organic experiment screen (「有機の実験」, docs/design/org1e-screens.md):
## three tabs (タールの分留 / アルコールの分留 / 塔の段数を測る), three columns —
## materials and containers (left); the tab's operations, draft queue, results
## grouped by work and the tab's notes (centre); the research notebook
## (right). The native OrganicSession owns the bench and its chemistry; this
## script renders its state and drafts. A fourth tab, 「染色」 (ORG1d-2), is
## dyeing_view.gd with its own bench, work and notebook column.

const KEY := "organic"
const View = preload("res://scripts/research_notebook.gd")
const StudyColumn = preload("res://scripts/study_column.gd")
const Work = preload("res://scripts/research_panel_work.gd")
const SavedText = preload("res://scripts/saved_text.gd")
const Metallurgy = preload("res://scripts/metallurgy_panel.gd")
const Readings = preload("res://scripts/elec_panel.gd")
const UncertaintyText = preload("res://scripts/uncertainty_text.gd")
const Bar = preload("res://scripts/sandbox_bar.gd")
const DyeView = preload("res://scripts/dyeing_view.gd")

const TABS := ["tar", "spirit", "stages", "dyeing"]
## Kept pressable while the distillation columns are locked.
const KEEP := ["OrganicSamplesScroll", "OrganicOperationsScroll", "OrganicNotebookScroll"]

const NAMES := {
	"retort_tar": "organic_panel.name.retort_tar",
	"ethanol": "organic_panel.name.ethanol",
	"water": "organic_panel.name.water",
	"holdup": "organic_panel.name.holdup",
	"flask": "organic_panel.name.flask",
	"sample": "organic_panel.name.sample",
}
## Products named by their ledger material.
const PRODUCTS := {
	"material.tar_light_oil": "organic_panel.product.light_oil",
	"material.tar_middle_oil": "organic_panel.product.middle_oil",
	"material.tar_heavy_oil": "organic_panel.product.heavy_oil",
	"material.tar_anthracene_oil": "organic_panel.product.anthracene_oil",
	"material.pitch": "organic_panel.product.pitch",
	"material.organic_distillate_cut": "organic_panel.product.joined_cut",
}
## Containers of one kind are told apart by the order they were made in.
const NUMBERED := {
	"flask": "organic_panel.name.flask_numbered",
	"sample": "organic_panel.name.sample_numbered",
}
const STILLS := {"retort": "organic_panel.still.retort", "column": "organic_panel.still.column"}
const NOTES := {
	"tar": ["organic_panel.note.aggregate", "organic_panel.note.measured_cuts", "organic_panel.note.tar_heat"],
	"spirit": ["organic_panel.note.vle", "organic_panel.note.column_stages"],
	"stages": ["organic_panel.note.vle", "organic_panel.note.column_stages"],
}
const REFUSALS := {
	"short": "organic_panel.refusal.short",
	"no_tar": "organic_panel.refusal.no_tar",
	"tar_cut": "organic_panel.refusal.tar_cut",
	"tar_composition": "organic_panel.refusal.tar_composition",
	"charge": "organic_panel.refusal.charge",
	"cut_range": "organic_panel.refusal.cut_range",
	"cut_order": "organic_panel.refusal.cut_order",
	"not_spirit": "organic_panel.refusal.not_spirit",
	"above_azeotrope": "organic_panel.refusal.above_azeotrope",
	"sample": "organic_panel.refusal.sample",
	"reflux_time": "organic_panel.refusal.reflux_time",
	"no_alcohol": "organic_panel.refusal.no_alcohol",
	"not_richer": "organic_panel.refusal.not_richer",
	"too_rich": "organic_panel.refusal.too_rich",
	"strength_edge": "organic_panel.refusal.strength_edge",
	"stage_readings": "organic_panel.refusal.stage_readings",
	"nothing_to_see": "organic_panel.refusal.nothing_to_see",
	"occupied": "organic_panel.refusal.occupied",
	"input": "organic_panel.refusal.input",
}
## Draft step kinds -> [work action key, name].
const STEPS := {
	"pour": ["organic_pour", "organic_panel.weigh"],
	"distill_tar": ["organic_distill", "organic_panel.distill"],
	"distill_spirit": ["organic_distill", "organic_panel.distill"],
	"reflux_sample": ["organic_reflux", "organic_panel.reflux"],
	"strength": ["organic_strength", "organic_panel.measure_strength"],
	"stages": ["organic_stages", "organic_panel.calculate_stages"],
	"observe": ["organic_observe", "ceramics_panel.observe"],
}
## The work's name is its main step's (the Rust session ranks them the same).
const ACTION_RANK := ["organic_distill", "organic_stages", "organic_reflux", "organic_strength", "organic_pour", "organic_observe"]
## Results that begin a block of lines: [work action, its operation's name].
const RUNS := {
	"tar": ["organic_distill", "organic_panel.distill"],
	"spirit": ["organic_distill", "organic_panel.distill"],
	"reflux": ["organic_reflux", "organic_panel.reflux"],
}
const MAXIMUM_SPIRIT_CUTS := 8
const SHOWN_BATCHES := 3

var session: RefCounted
var status: Label
var active_tab := "tar"
var tab_buttons := {}
var tab_boxes := {}
## The three distillation tabs' columns (locked while their work runs).
var organic_columns: HBoxContainer
var _shell: VBoxContainer
## ORG1d-2: the dyeing tab, made when it is first shown.
var dyeing: DyeView
# Left: materials and containers
var source_choice: OptionButton
var source_items: Array = []
var grams: SpinBox
var pour_button: Button
var container_list: VBoxContainer
# Centre
var _operations_scroll: ScrollContainer
var still_tar: OptionButton
var tar_grams: SpinBox
var tar_cut_rows: VBoxContainer
var tar_cuts: Array = [170.0, 230.0, 270.0, 360.0]
var still_spirit: OptionButton
var spirit_cut_rows: VBoxContainer
var spirit_cuts: Array = [82.0, 95.0]
var strength_targets: Array = []
var still_stages: OptionButton
var reflux_minutes: SpinBox
var sample_grams: SpinBox
var draft: Array = []
var draft_rows: VBoxContainer
var draft_estimate: Label
var pending_line: Label
var results: VBoxContainer
var notes: VBoxContainer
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


static func open(parent: Node, _context: String = "lab") -> Control:
	var panel := new()
	panel.theme = preload("res://themes/instrument.tres")
	panel.name = "OrganicPanel"
	preload("res://scripts/overlay_panel.gd").mount(parent, panel)
	return panel


static func refusal_text(response: Dictionary) -> String:
	var error: Dictionary = response.get("error", {})
	var code := str(error.get("code", ""))
	if str(error.get("kind", "")) == KEY and REFUSALS.has(code):
		return str(TranslationServer.translate(REFUSALS[code]))
	return Work.ResearchJobs.refusal_text(response)


## A container's name: a numbered flask or sample, a stock or vessel by its
## tag, a product by its material (a spirit receiver is 「受け器 k」, and a
## still residue 「蒸留の残り k」, both numbered through every distillation).
static func lot_name(tag: String, material: Variant, number: Variant) -> String:
	if NUMBERED.has(tag) and number != null:
		return str(TranslationServer.translate(NUMBERED[tag])) % int(number)
	if NAMES.has(tag): return str(TranslationServer.translate(NAMES[tag]))
	var mat := str(material)
	if PRODUCTS.has(mat): return str(TranslationServer.translate(PRODUCTS[mat]))
	if tag == "residue":
		# TXT1: a residue saved before numbering has none.
		if number != null:
			return str(TranslationServer.translate("organic_panel.product.residue_numbered")) % int(number)
		return str(TranslationServer.translate("organic_panel.product.residue"))
	if tag == "cut" and number != null:
		return str(TranslationServer.translate("organic_panel.name.receiver")) % int(number)
	return str(TranslationServer.translate("organic_panel.name.retort_tar"))


static func still_name(code: String) -> String:
	return str(TranslationServer.translate(STILLS[code])) if STILLS.has(code) else ""


static func _celsius(value: float) -> String:
	return Metallurgy._number_text(value)


static func _grams_text(reading: Variant) -> String:
	return Readings._measure_text(reading, 1000.0, 2) if reading is Dictionary else "—"


func _ready() -> void:
	session = NotebookWorkspace.ensure_organic()
	session.open_bench()
	var shell := View.column(self)
	_shell = shell
	shell.add_theme_constant_override("separation", 8)
	var header := View.row(shell)
	header.add_theme_constant_override("separation", 10)
	header.add_child(View.label(tr("organic_panel.title"), "PanelTitle"))
	for entry: Array in [["tar", "TabTar", "organic_panel.tab.tar"], ["spirit", "TabSpirit", "organic_panel.tab.spirit"], ["stages", "TabStages", "organic_panel.tab.stages"], ["dyeing", "TabDyeing", "dyeing_panel.tab"]]:
		var button := View.button(header, tr(entry[2]), select_tab.bind(entry[0]))
		button.name = entry[1]
		button.toggle_mode = true
		tab_buttons[entry[0]] = button
	var spacer := Control.new()
	spacer.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	header.add_child(spacer)
	View.button(header, tr("recovery_panel.ready.button"), func():
		var owner_screen := get_parent().get_parent()
		if owner_screen.has_method("refresh"): owner_screen.refresh()
		get_parent().queue_free()).name = "CloseOrganicPanel"

	organic_columns = View.row(shell)
	organic_columns.name = "OrganicColumns"
	organic_columns.size_flags_vertical = Control.SIZE_EXPAND_FILL
	organic_columns.add_theme_constant_override("separation", 10)
	_build_samples(organic_columns)
	_build_operations(organic_columns)
	_build_notebook(organic_columns)
	status = View.label("", "DangerLabel", true)
	status.name = "OrganicStatus"
	shell.add_child(status)
	SandboxWorkspace.changed.connect(_world_changed)
	_sync_tabs()
	refresh()


func _world_changed() -> void:
	if is_inside_tree() and not _working: refresh()


func select_tab(which: String) -> void:
	if which not in TABS: return
	if which != active_tab:
		active_tab = which
		status.text = ""
		if which == "dyeing":
			if dyeing == null:
				dyeing = DyeView.new()
				dyeing.name = "DyeingView"
				dyeing.size_flags_vertical = Control.SIZE_EXPAND_FILL
				_shell.add_child(dyeing)
		else:
			_choose_default_source()
	_sync_tabs()
	refresh()


func _sync_tabs() -> void:
	for key: String in tab_buttons:
		(tab_buttons[key] as Button).set_pressed_no_signal(key == active_tab)
	organic_columns.visible = active_tab != "dyeing"
	status.visible = active_tab != "dyeing"
	if dyeing != null: dyeing.visible = active_tab == "dyeing"
	if active_tab == "dyeing": return
	for key: String in tab_boxes:
		(tab_boxes[key] as Control).visible = key == active_tab


func _dropdown(parent: Control, node_name: String) -> OptionButton:
	var control := OptionButton.new()
	control.name = node_name
	control.fit_to_longest_item = false
	control.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	control.clip_text = true
	control.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	control.custom_minimum_size = Vector2(100, 26)
	parent.add_child(control)
	return control


func _spin(parent: Control, node_name: String, minimum: float, maximum: float, step_val: float, initial: float, suffix: String) -> SpinBox:
	var control := SpinBox.new()
	control.name = node_name
	control.min_value = minimum
	control.max_value = maximum
	control.step = step_val
	control.value = initial
	control.suffix = suffix
	control.custom_minimum_size = Vector2(104, 26)
	control.value_changed.connect(func(_v: float):
		if not draft.is_empty(): _refresh_estimates())
	parent.add_child(control)
	return control


## A spin box whose label shows the catalog line filled with its value.
func _formatted_spin(parent: Control, key: String, minimum: float, maximum: float, step_val: float, initial: float, node_name: String) -> SpinBox:
	var line := View.row(parent)
	line.add_theme_constant_override("separation", 6)
	var text := View.label("", "NoteLabel", true)
	text.name = node_name + "Label"
	text.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	line.add_child(text)
	var control := _spin(line, node_name, minimum, maximum, step_val, initial, "")
	var render := func(v: float):
		var template := tr(key)
		text.text = template % (int(round(v)) if template.contains("%d") else Metallurgy._number_text(v))
	control.value_changed.connect(render)
	render.call(initial)
	return control


func _still_choice(parent: Control, node_name: String, initial: String) -> OptionButton:
	var line := View.row(parent)
	line.add_theme_constant_override("separation", 6)
	line.add_child(View.label(tr("organic_panel.still"), "NoteLabel"))
	var control := _dropdown(line, node_name)
	for code: String in ["retort", "column"]:
		View.add_option(control, still_name(code), code)
	View.choose(control, initial)
	control.item_selected.connect(func(_i: int):
		if not draft.is_empty(): _refresh_estimates())
	return control


func _build_samples(parent: Control) -> void:
	var frame := View.panel(parent, tr("ceramics_panel.column.samples"), 346)
	var scroll := View.scrollbox(frame)
	scroll.name = "OrganicSamplesScroll"
	var left := View.column(scroll)
	left.add_theme_constant_override("separation", 5)
	source_choice = _dropdown(left, "OrganicSources")
	source_choice.item_selected.connect(func(_i: int): _sync_source())
	var pour_row := View.row(left)
	pour_row.add_theme_constant_override("separation", 4)
	grams = _spin(pour_row, "OrganicGrams", 0.1, 5000.0, 0.1, 50.0, " g")
	pour_button = View.button(pour_row, tr("organic_panel.weigh"), _queue_pour)
	pour_button.name = "OrganicPour"
	View.button(pour_row, tr("ceramics_panel.observe"), _queue_observe).name = "OrganicObserve"
	left.add_child(HSeparator.new())
	container_list = View.column(left)
	container_list.name = "OrganicContainers"
	container_list.add_theme_constant_override("separation", 1)


func _build_operations(parent: Control) -> void:
	var frame := View.panel(parent, tr("metallurgy_panel.column.operations"), 500)
	frame.get_parent().size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_operations_scroll = View.scrollbox(frame)
	_operations_scroll.name = "OrganicOperationsScroll"
	var col := View.column(_operations_scroll)
	col.add_theme_constant_override("separation", 5)

	var tar := View.column(col)
	tar.name = "OrganicTarOps"
	tar.add_theme_constant_override("separation", 4)
	tab_boxes["tar"] = tar
	still_tar = _still_choice(tar, "OrganicTarStill", "retort")
	var charge := View.row(tar)
	charge.add_theme_constant_override("separation", 6)
	var charge_label := View.label("", "NoteLabel")
	charge_label.name = "OrganicTarChargeLabel"
	charge.add_child(charge_label)
	tar_grams = _spin(charge, "OrganicTarGrams", 50.0, 5000.0, 10.0, 1500.0, " g")
	var show_charge := func(v: float): charge_label.text = tr("soap_panel.weigh_amount") % Metallurgy._number_text(v)
	tar_grams.value_changed.connect(show_charge)
	show_charge.call(tar_grams.value)
	tar_cut_rows = View.column(tar)
	tar_cut_rows.name = "OrganicTarCuts"
	tar_cut_rows.add_theme_constant_override("separation", 3)
	_cut_buttons(tar, "Tar", add_tar_cut, remove_tar_cut)
	View.button(tar, tr("organic_panel.distill"), _queue_distill_tar).name = "OrganicDistillTar"

	var spirit := View.column(col)
	spirit.name = "OrganicSpiritOps"
	spirit.add_theme_constant_override("separation", 4)
	tab_boxes["spirit"] = spirit
	still_spirit = _still_choice(spirit, "OrganicSpiritStill", "retort")
	spirit_cut_rows = View.column(spirit)
	spirit_cut_rows.name = "OrganicSpiritCuts"
	spirit_cut_rows.add_theme_constant_override("separation", 3)
	_cut_buttons(spirit, "Spirit", add_spirit_cut, remove_spirit_cut)
	View.button(spirit, tr("organic_panel.distill"), _queue_distill_spirit).name = "OrganicDistillSpirit"
	spirit.add_child(HSeparator.new())
	_strength_row(spirit, "Spirit")

	var stages := View.column(col)
	stages.name = "OrganicStagesOps"
	stages.add_theme_constant_override("separation", 4)
	tab_boxes["stages"] = stages
	_strength_row(stages, "Stages")
	stages.add_child(HSeparator.new())
	still_stages = _still_choice(stages, "OrganicStagesStill", "column")
	reflux_minutes = _formatted_spin(stages, "organic_panel.reflux_minutes", 10, 240, 5, 30, "OrganicRefluxMinutes")
	sample_grams = _formatted_spin(stages, "organic_panel.sample_grams", 0.5, 250.0, 0.5, 10.0, "OrganicSampleGrams")
	var stage_row := View.row(stages)
	stage_row.add_theme_constant_override("separation", 6)
	View.button(stage_row, tr("organic_panel.reflux"), _queue_reflux).name = "OrganicReflux"
	View.button(stage_row, tr("organic_panel.calculate_stages"), func(): add_step({"kind": "stages"})).name = "OrganicStages"

	col.add_child(HSeparator.new())
	col.add_child(View.label(tr("research_work.draft.title"), "NoteLabel"))
	draft_rows = View.column(col)
	draft_rows.name = "OrganicDraftRows"
	draft_rows.add_theme_constant_override("separation", 2)
	draft_estimate = View.label("", "MutedLabel", true)
	draft_estimate.name = "OrganicDraftEstimate"
	col.add_child(draft_estimate)
	var actions := View.row(col)
	actions.name = "OrganicDraftActions"
	View.button(actions, tr("research_work.draft.request"), request_draft).name = "OrganicDraftRequest"
	View.button(actions, tr("research_work.draft.clear"), clear_draft).name = "OrganicDraftClear"

	col.add_child(HSeparator.new())
	pending_line = View.label("", "NoteLabel", true)
	pending_line.name = "OrganicPending"
	col.add_child(pending_line)
	results = View.column(col)
	results.name = "OrganicResults"
	results.add_theme_constant_override("separation", 2)
	notes = View.column(col)
	notes.name = "OrganicNotes"
	notes.add_theme_constant_override("separation", 2)
	_render_cuts()


func _cut_buttons(parent: Control, which: String, add: Callable, remove: Callable) -> void:
	var line := View.row(parent)
	line.add_theme_constant_override("separation", 6)
	View.button(line, tr("organic_panel.add_cut"), add).name = "Organic%sAddCut" % which
	View.button(line, tr("organic_panel.remove_cut"), remove).name = "Organic%sRemoveCut" % which


## 「比重で濃さを測る」 of the flask, the head sample or another liquid.
func _strength_row(parent: Control, which: String) -> void:
	var line := View.row(parent)
	line.add_theme_constant_override("separation", 6)
	var heading := View.label(tr("organic_panel.strength_target"), "NoteLabel")
	heading.name = "Organic%sStrengthTargetLabel" % which
	line.add_child(heading)
	var choice := _dropdown(line, "Organic%sStrengthTarget" % which)
	strength_targets.append(choice)
	View.button(line, tr("organic_panel.measure_strength"), func():
		var target := str(View.value(choice))
		if target.is_empty(): return
		add_step({"kind": "strength", "target": target, "name": choice.get_item_text(choice.selected)})
	).name = "Organic%sStrength" % which


# --- cuts ---------------------------------------------------------------------

func _measured_cuts() -> Array:
	var limits: Variant = session.get_state().get("limits")
	if limits is Dictionary: return limits.get("tar_cuts_c", [])
	return []


func add_tar_cut() -> void:
	var measured := _measured_cuts()
	for value: Variant in measured:
		if float(value) > float(tar_cuts.back()):
			tar_cuts.append(float(value))
			break
	_render_cuts()


func remove_tar_cut() -> void:
	if tar_cuts.size() > 1: tar_cuts.pop_back()
	_render_cuts()


func add_spirit_cut() -> void:
	if spirit_cuts.size() >= MAXIMUM_SPIRIT_CUTS: return
	spirit_cuts.append(minf(float(spirit_cuts.back()) + 3.0, 99.8))
	_render_cuts()


func remove_spirit_cut() -> void:
	if spirit_cuts.size() > 1: spirit_cuts.pop_back()
	_render_cuts()


func _render_cuts() -> void:
	if tar_cut_rows == null or spirit_cut_rows == null: return
	View.clear(tar_cut_rows)
	var measured := _measured_cuts()
	for index in tar_cuts.size():
		var choice := _dropdown(tar_cut_rows, "OrganicTarCut_%d" % (index + 1))
		for value: Variant in measured:
			View.add_option(choice, tr("organic_panel.cut") % [index + 1, _celsius(float(value))], float(value))
		View.choose(choice, float(tar_cuts[index]))
		choice.item_selected.connect(func(_i: int):
			tar_cuts[index] = float(View.value(choice))
			if not draft.is_empty(): _refresh_estimates())
	View.clear(spirit_cut_rows)
	for index in spirit_cuts.size():
		var line := View.row(spirit_cut_rows)
		line.add_theme_constant_override("separation", 6)
		var text := View.label(tr("organic_panel.cut") % [index + 1, _celsius(float(spirit_cuts[index]))], "NoteLabel")
		text.name = "OrganicSpiritCutLabel_%d" % (index + 1)
		text.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		line.add_child(text)
		var value := _spin(line, "OrganicSpiritCut_%d" % (index + 1), 71.9, 99.8, 0.1, float(spirit_cuts[index]), " ℃")
		value.value_changed.connect(func(v: float):
			spirit_cuts[index] = snappedf(v, 0.1)
			text.text = tr("organic_panel.cut") % [index + 1, _celsius(spirit_cuts[index])])


# --- materials and containers -------------------------------------------------

func _bench() -> Dictionary:
	var bench: Variant = session.get_state().get("bench")
	return bench if bench is Dictionary else {}


static func _made(id: String) -> int:
	for part: String in id.split("-"):
		if part.is_valid_int(): return int(part)
	return 0


## The retort tar, the two stocks, then what was made, in the order made.
func _containers(bench: Dictionary) -> Array:
	var items: Array = []
	for tar: Dictionary in bench.get("tars", []):
		var name := lot_name(str(tar.tag), tar.get("material"), null)
		items.append({"id": str(tar.id), "tag": str(tar.tag), "name": name, "kg": float(tar.get("tar_kg", 0.0)), "is_tar": true})
	var lots: Array = bench.get("lots", []).duplicate()
	var order := {"ethanol": 0, "water": 1}
	lots.sort_custom(func(a: Dictionary, b: Dictionary):
		var x := [order.get(str(a.tag), 2), _made(str(a.id)), str(a.id)]
		var y := [order.get(str(b.tag), 2), _made(str(b.id)), str(b.id)]
		return x < y)
	for lot: Dictionary in lots:
		var name := lot_name(str(lot.tag), lot.get("material"), lot.get("number"))
		items.append({"id": str(lot.id), "tag": str(lot.tag), "name": name, "kg": float(lot.get("kg", 0.0)), "is_tar": false})
	return items


## The mass left in a container, to 0.1 g (a bench state, not a reading).
static func _held_g(kg: float) -> String:
	return Bar.grouped("%.1f" % (kg * 1000.0))


func _item_text(item: Dictionary) -> String:
	return tr("metallurgy_panel.item_lot") % [str(item.name), _held_g(float(item.kg))]


func _choose_default_source() -> void:
	if source_choice == null or source_choice.item_count == 0: return
	var wanted := "organic-retort-tar" if active_tab == "tar" else "organic-ethanol"
	View.choose(source_choice, wanted)
	if source_choice.selected < 0: source_choice.select(0)
	_sync_source()


func _selected_item() -> Dictionary:
	var id := str(View.value(source_choice)) if source_choice.item_count > 0 else ""
	for item: Dictionary in source_items:
		if str(item.id) == id: return item
	return {}


func _sync_source() -> void:
	var item := _selected_item()
	pour_button.disabled = item.is_empty() or bool(item.get("is_tar", false)) or _working or not Work.pending(KEY).is_empty()
	source_choice.tooltip_text = source_choice.get_item_text(source_choice.selected) if source_choice.selected >= 0 else ""


func _render_sources(bench: Dictionary) -> void:
	var items := _containers(bench)
	if JSON.stringify(items) != JSON.stringify(source_items):
		var chosen: Variant = View.value(source_choice) if source_choice.item_count > 0 else null
		source_items = items
		source_choice.clear()
		for item: Dictionary in items:
			View.add_option(source_choice, _item_text(item), str(item.id))
		if chosen != null: View.choose(source_choice, chosen)
		if source_choice.selected < 0: _choose_default_source()
		View.clear(container_list)
		for item: Dictionary in items:
			var line := View.row(container_list)
			line.add_theme_constant_override("separation", 8)
			var name := View.label(str(item.name), "MutedLabel", true)
			name.size_flags_horizontal = Control.SIZE_EXPAND_FILL
			line.add_child(name)
			var mass := View.label(_held_g(float(item.kg)) + " g", "MonoLabel")
			mass.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
			line.add_child(mass)
		_render_strength_targets(items)
	_sync_source()


func _render_strength_targets(items: Array) -> void:
	for choice: OptionButton in strength_targets:
		var previous: Variant = View.value(choice) if choice.item_count > 0 else "auto:flask"
		choice.clear()
		View.add_option(choice, tr("organic_panel.name.flask"), "auto:flask")
		View.add_option(choice, tr("organic_panel.name.sample"), "auto:sample")
		for item: Dictionary in items:
			if not bool(item.is_tar) and str(item.tag) not in ["flask", "sample"]:
				View.add_option(choice, str(item.name), str(item.id))
		View.choose(choice, previous)
		if choice.selected < 0: choice.select(0)


# --- the draft ----------------------------------------------------------------

func _queue_pour() -> void:
	var item := _selected_item()
	if item.is_empty() or bool(item.is_tar): return
	add_step({"kind": "pour", "from": str(item.id), "grams": snappedf(grams.value, 0.1), "name": str(item.name)})


func _queue_observe() -> void:
	var item := _selected_item()
	if item.is_empty(): return
	add_step({"kind": "observe", "target": str(item.id), "name": str(item.name)})


func _queue_distill_tar() -> void:
	var source := "organic-retort-tar"
	var item := _selected_item()
	if bool(item.get("is_tar", false)): source = str(item.id)
	add_step({"kind": "distill_tar", "source": source, "still": str(View.value(still_tar)), "grams": snappedf(tar_grams.value, 0.1), "cuts_c": tar_cuts.duplicate()})


func _queue_distill_spirit() -> void:
	add_step({"kind": "distill_spirit", "still": str(View.value(still_spirit)), "cuts_c": spirit_cuts.duplicate()})


func _queue_reflux() -> void:
	add_step({"kind": "reflux_sample", "still": str(View.value(still_stages)), "grams": snappedf(sample_grams.value, 0.1), "reflux_minutes": reflux_minutes.value})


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
		copy.erase("name")
		steps.append(copy)
	return steps


static func draft_action(steps: Array) -> String:
	var best := ACTION_RANK.size() - 1
	for step: Dictionary in steps:
		best = mini(best, ACTION_RANK.find(str(STEPS[str(step.kind)][0])))
	return ACTION_RANK[best]


func request_draft() -> Dictionary:
	if draft.is_empty(): return {"ok": false}
	var steps := _draft_steps()
	var response := _request(steps, draft_action(steps), find_child("OrganicDraftActions", true, false))
	if response.get("ok", false):
		draft.clear()
		_render_draft()
	return response


func _step_text(step: Dictionary) -> String:
	var kind := str(step.kind)
	var parts: Array[String] = [tr(str(STEPS[kind][1]))]
	match kind:
		"pour":
			parts.append(str(step.get("name", "")))
			parts.append(tr("soap_panel.weigh_amount") % Metallurgy._number_text(float(step.grams)))
		"distill_tar", "distill_spirit":
			parts.append(still_name(str(step.still)))
			if kind == "distill_tar":
				parts.append(tr("soap_panel.weigh_amount") % Metallurgy._number_text(float(step.grams)))
			var index := 0
			for value: Variant in step.cuts_c:
				index += 1
				parts.append(tr("organic_panel.cut") % [index, _celsius(float(value))])
		"reflux_sample":
			parts.append(still_name(str(step.still)))
			parts.append(tr("organic_panel.reflux_minutes") % int(round(float(step.reflux_minutes))))
			parts.append(tr("organic_panel.sample_grams") % Metallurgy._number_text(float(step.grams)))
		"strength", "observe":
			parts.append(str(step.get("name", "")))
	return "　".join(PackedStringArray(parts))


func _render_draft() -> void:
	View.clear(draft_rows)
	for index in draft.size():
		var line := View.row(draft_rows)
		line.name = "OrganicDraftStep_%d" % (index + 1)
		var text := View.label(tr("research_work.draft.number") % (index + 1) + " " + _step_text(draft[index]), "MonoLabel", true)
		text.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		line.add_child(text)
		View.button(line, tr("research_work.draft.remove"), remove_step.bind(index)).name = "OrganicDraftRemove_%d" % (index + 1)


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
			Work.lock(organic_columns, false, KEEP)
			_worked(response))
		if begun.get("ok", false):
			_working = true
			Work.lock(organic_columns, true, KEEP)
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
	scroll.name = "OrganicNotebookScroll"
	var right := View.column(scroll)
	right.add_theme_constant_override("separation", 5)
	claim = LineEdit.new()
	claim.name = "OrganicClaim"
	claim.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	right.add_child(claim)
	View.button(right, tr("recovery_panel.ready.button_7"), create_claim).name = "OrganicAddClaim"
	predicted_label = View.label("", "NoteLabel", true)
	predicted_label.name = "OrganicPredictedLabel"
	right.add_child(predicted_label)
	var unit := " " + tr("notebook_graph.units.theoretical_stages")
	predicted = SpinBox.new()
	predicted.name = "OrganicPredicted"
	predicted.min_value = 0.0
	predicted.max_value = 20.0
	predicted.step = 0.1
	predicted.suffix = unit
	predicted.value = 3.0
	predicted.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	predicted.value_changed.connect(func(_v: float): _render_prediction_label())
	right.add_child(predicted)
	right.add_child(View.label(tr("recovery_panel.ready.tolerance"), "NoteLabel", true))
	tolerance = SpinBox.new()
	tolerance.name = "OrganicTolerance"
	tolerance.min_value = 0.05
	tolerance.max_value = 10.0
	tolerance.step = 0.05
	tolerance.suffix = unit
	tolerance.value = 0.5
	tolerance.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	right.add_child(tolerance)
	View.button(right, tr("recovery_panel.ready.button_8"), predict).name = "OrganicPredict"
	role = View.option(right, tr("recovery_panel.ready.option"))
	role.name = "OrganicEvidenceRole"
	for entry in [[tr("recovery_panel.ready.text_3"), "observation"], [tr("recovery_panel.ready.text_4"), "validation"], [tr("recovery_panel.ready.text_5"), "reproduction"]]:
		View.add_option(role, entry[0], entry[1])
	View.button(right, tr("recovery_panel.ready.button_9"), link_evidence).name = "OrganicEvidence"
	study_line = View.label("", "NoteLabel", true)
	study_line.name = "OrganicStage"
	right.add_child(study_line)
	study_limits = StudyColumn.limits_label(right, "OrganicLimits")
	right.add_child(HSeparator.new())
	records = View.column(right)
	records.name = "OrganicRecords"
	records.add_theme_constant_override("separation", 6)
	_render_prediction_label()


func _render_prediction_label() -> void:
	if predicted_label == null or predicted == null: return
	predicted_label.text = tr("organic_panel.predict_stages") % ("%.1f" % predicted.value)


func create_claim() -> Dictionary:
	var notebook: RefCounted = NotebookWorkspace.notebook
	if notebook == null or claim.text.strip_edges().is_empty(): return {"ok": false}
	var id := NotebookWorkspace.next_id(notebook.get_state().get("claims", []))
	var response: Dictionary = notebook.add_claim(id, claim.text)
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
	var statement := SavedText.organic_prediction_stages(predicted.value)
	var expected := View.quantity(predicted.value, "TheoreticalStages", 0, tolerance.value)
	return _notebook_result(NotebookWorkspace.notebook.register_prediction(int(item.id), {
		"id": NotebookWorkspace.next_id(predictions), "statement": statement, "expected": {"Measurement": expected}}))


static func record_is_organic(record: Dictionary) -> bool:
	var method := str(record.metadata.get("method", ""))
	var panel_name := SavedText.WORK_PANEL_NAME.format({"panel": KEY, "action": ""})
	if method.begins_with(panel_name) or method in [SavedText.ORGANIC_SPIRIT, SavedText.ORGANIC_STAGES, SavedText.ORGANIC_GRAVITY]:
		return true
	return method.begins_with(SavedText.ORGANIC_TAR.split("{")[0])


static func _measurement_index(step: Dictionary, instrument: String) -> int:
	var measured: Array = step.report.get("measurements", [])
	for index in measured.size():
		if str(measured[index].get("instrument", "")) == instrument: return index
	return -1


## The newest record's stage calculation, else its strength by gravity.
func evidence_source() -> Dictionary:
	if NotebookWorkspace.notebook == null: return {}
	var listed: Array = NotebookWorkspace.notebook.get_state().get("records", [])
	for index in range(listed.size() - 1, -1, -1):
		var record: Dictionary = listed[index]
		if not record_is_organic(record): continue
		var strength := {}
		for step_index in range(record.steps.size() - 1, -1, -1):
			var step: Dictionary = record.steps[step_index]
			var operation: Variant = step.operation
			if not operation is Dictionary: continue
			var datum := -1
			var rationale := ""
			if operation.has("CalculateStillStages"):
				datum = _measurement_index(step, "organic-still-stages")
				rationale = SavedText.ORGANIC_STAGES
			elif strength.is_empty() and operation.has("MeasureSpiritStrength"):
				datum = _measurement_index(step, "organic-ethanol-fraction")
				rationale = SavedText.ORGANIC_GRAVITY
			if datum < 0: continue
			var found := {"source": {"record": record.metadata.id, "step": step_index, "datum": {"Measurement": datum}}, "rationale": rationale}
			if rationale == SavedText.ORGANIC_STAGES: return found
			strength = found
		if not strength.is_empty(): return strength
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


func _render_records() -> void:
	View.clear(records)
	var notebook: RefCounted = NotebookWorkspace.notebook
	if notebook == null: return
	var dates := _record_dates()
	var shown := 0
	var listed: Array = notebook.get_state().get("records", [])
	for index in range(listed.size() - 1, -1, -1):
		var record: Dictionary = listed[index]
		if not record_is_organic(record): continue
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
				box.add_child(View.label(View.quantity_text(reading), "MonoLabel", true))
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


# --- results ------------------------------------------------------------------

func refresh() -> void:
	if session == null or status == null: return
	if SandboxWorkspace.active: _day = int(SandboxWorkspace.state().get("day", 0))
	if dyeing != null and dyeing.visible: dyeing.refresh()
	var job := Work.pending(KEY)
	Work.lock(organic_columns, not job.is_empty() or _working, KEEP)
	pending_line.text = Work.pending_text(job) if not job.is_empty() else ""
	pending_line.visible = not pending_line.text.is_empty()
	if not job.is_empty(): status.text = pending_line.text
	elif status.text == _pending_text: status.text = ""
	_pending_text = pending_line.text
	var bench := _bench()
	_render_sources(bench)
	_render_results(bench)
	_render_notes()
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


func _render_notes() -> void:
	if not NOTES.has(active_tab): return
	View.clear(notes)
	for index in NOTES[active_tab].size():
		var line := View.label(tr(NOTES[active_tab][index]), "MutedLabel", true)
		line.name = "OrganicNote_%d" % (index + 1)
		notes.add_child(line)


func _record_dates() -> Dictionary:
	return SandboxWorkspace.session.research_record_dates() if SandboxWorkspace.active and SandboxWorkspace.session != null and SandboxWorkspace.session.has_method("research_record_dates") else {}


func _organic_records() -> Array:
	if NotebookWorkspace.notebook == null: return []
	return NotebookWorkspace.notebook.get_state().get("records", []).filter(record_is_organic)


## 「%s（第 %d 日）」 with the day the work's record was completed.
func _batch_heading(batch: Dictionary, own: Array, dates: Dictionary) -> String:
	var action := str(batch.get("action", ""))
	var work_name := tr("research_work.job.panel_name") % [tr("organic_panel.title"), SavedText.action_name(action)]
	var day := _day
	var index := int(batch.get("batch_index", -1))
	var count := int(batch.get("batch_count", 0))
	if index >= 0 and count > 0 and own.size() >= count:
		var record: Dictionary = own[own.size() - count + index]
		var span: Variant = dates.get("records", {}).get(str(int(record.metadata.id)))
		if span is Dictionary: day = int(span.completed_day)
	return tr("elec_panel.result_group") % [work_name, day]


func _line(parent: Control, text: String, variation: String, node_name: String) -> void:
	if text.is_empty(): return
	var label := View.label(text, variation, true)
	label.name = node_name
	parent.add_child(label)


func _render_run(group: Control, run: Dictionary, spirit: bool, prefix: String) -> void:
	if spirit and run.get("first_drop") is Dictionary:
		_line(group, tr("organic_panel.reading.head") % Readings._temp_text(run.first_drop), "MonoLabel", prefix + "FirstDrop")
	for cut: Dictionary in run.get("cuts", []):
		var index := int(cut.index)
		var mass := "—" if bool(cut.get("empty", false)) else _grams_text(cut.get("balance"))
		var text := tr("organic_panel.reading.cut") % [index, _celsius(float(cut.upper_c)), mass]
		var material := str(cut.get("material"))
		if PRODUCTS.has(material): text += "　" + tr(PRODUCTS[material])
		_line(group, text, "MonoLabel", "%sCut_%d" % [prefix, index])
	var residue: Dictionary = run.get("residue", {})
	if residue.get("balance") is Dictionary:
		var name := lot_name("residue", residue.get("material"), residue.get("number"))
		_line(group, tr("metallurgy_panel.item_lot") % [name, _grams_text(residue.balance)], "MonoLabel", prefix + "Residue")
	_line(group, tr("organic_panel.reading.heat") % ("%.0f" % float(run.get("heat_kj", 0.0))), "MonoLabel", prefix + "Heat")


## One work: its heading, then what was done, in the order it was done.
func _render_batch(group: Control, batch: Dictionary, index: int, own: Array, dates: Dictionary) -> void:
	var prefix := "Organic%d" % index
	_line(group, _batch_heading(batch, own, dates), "NoteLabel", "OrganicBatchHeading_%d" % index)
	var entries: Array = []
	for kind: String in ["tar", "spirit", "reflux", "stages"]:
		if batch.get(kind) is Dictionary: entries.append([int(batch[kind].get("at", 0)), kind, batch[kind], 0])
	for kind: String in ["pours", "strengths", "seen"]:
		var number := 0
		for data: Dictionary in batch.get(kind, []):
			number += 1
			entries.append([int(data.get("at", 0)), kind, data, number])
	entries.sort_custom(func(a: Array, b: Array): return a[0] < b[0])
	var runs := entries.filter(func(e: Array): return RUNS.has(e[1])).size()
	for entry: Array in entries:
		var kind := str(entry[1])
		# A run is named when the work's name does not already say which it is.
		if RUNS.has(kind) and (runs > 1 or str(batch.get("action", "")) != str(RUNS[kind][0])):
			_line(group, tr(str(RUNS[kind][1])), "MutedLabel", prefix + kind.capitalize() + "Step")
		_render_entry(group, kind, entry[2], int(entry[3]), prefix)


func _render_entry(group: Control, kind: String, data: Dictionary, number: int, prefix: String) -> void:
	match kind:
		"tar":
			_render_run(group, data, false, prefix + "Tar")
		"spirit":
			_render_run(group, data, true, prefix + "Spirit")
		"reflux":
			if data.get("head") is Dictionary:
				_line(group, tr("organic_panel.reading.head") % Readings._temp_text(data.head), "MonoLabel", prefix + "RefluxHead")
			if data.get("balance") is Dictionary:
				_line(group, tr("metallurgy_panel.item_lot") % [lot_name("sample", null, data.get("number")), _grams_text(data.balance)], "MonoLabel", prefix + "RefluxSample")
			if data.get("heat_kj") != null:
				_line(group, tr("organic_panel.reading.heat") % ("%.0f" % float(data.heat_kj)), "MonoLabel", prefix + "RefluxHeat")
		"stages":
			_line(group, tr("organic_panel.reading.stages") % ["%.2f" % float(data.value), UncertaintyText.number(float(data.standard_uncertainty), 2)], "MonoLabel", prefix + "Stages")
		"pours":
			# The balance weighs what was poured: named by where it came from.
			var from: Dictionary = data.get("from", {})
			if data.get("balance") is Dictionary:
				var name := lot_name(str(from.get("tag", "")), from.get("material"), from.get("number"))
				_line(group, name + "　" + tr("elec_panel.reading.balance") % _grams_text(data.balance), "MonoLabel", "%sPour_%d" % [prefix, number])
		"strengths":
			var name := lot_name(str(data.tag), data.get("material"), data.get("number"))
			if data.get("gravity") is Dictionary:
				_line(group, name + "　" + tr("organic_panel.reading.gravity") % [Readings._measure_text(data.gravity, 1.0, 4), _celsius(float(data.get("temperature_c", 15.0)))], "MonoLabel", "%sGravity_%d" % [prefix, number])
			if data.get("fraction") is Dictionary:
				_line(group, name + "　" + tr("organic_panel.reading.ethanol") % Readings._measure_text(data.fraction, 100.0, 1), "MonoLabel", "%sEthanol_%d" % [prefix, number])
		"seen":
			var name := lot_name(str(data.tag), data.get("material"), data.get("number"))
			if data.get("kind") is Dictionary:
				_line(group, View.organic_observation_text(name, data.kind), "NoteLabel", "%sSeen_%d" % [prefix, number])


func _render_results(bench: Dictionary) -> void:
	View.clear(results)
	var batches: Array = bench.get("batches", [])
	if batches.is_empty(): return
	var own := _organic_records()
	var dates := _record_dates()
	for index in mini(SHOWN_BATCHES, batches.size()):
		if index > 0: results.add_child(HSeparator.new())
		var group := View.column(results)
		group.name = "OrganicBatch_%d" % index
		group.add_theme_constant_override("separation", 2)
		_render_batch(group, batches[index], index, own, dates)
