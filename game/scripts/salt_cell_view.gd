extends VBoxContainer
## ELEC2c (docs/design/elec2c-screens.md): the 「食塩の電気分解」 tab of the
## electricity screen. Three columns — materials and containers (left); the
## salt cell, its analyses and bleaching powder, the draft queue and the
## results grouped by work (centre); the research notebook (right). The native
## ChlorAlkaliSession owns the bench and its chemistry; this script renders
## its state and drafts. Its research work, estimates and locks are its own
## (key "chlor-alkali"), apart from the battery and electrolysis tabs.

const KEY := "chlor-alkali"
const View = preload("res://scripts/research_notebook.gd")
const StudyColumn = preload("res://scripts/study_column.gd")
const Work = preload("res://scripts/research_panel_work.gd")
const SavedText = preload("res://scripts/saved_text.gd")
const Metallurgy = preload("res://scripts/metallurgy_panel.gd")
const Bar = preload("res://scripts/sandbox_bar.gd")

const KEEP := ["SaltSamplesScroll", "SaltOperationsScroll", "SaltNotebookScroll"]
const NAMES := {
	"salt": "salt_panel.name.salt",
	"water": "salt_panel.name.water",
	"slaked_lime": "salt_panel.name.slaked_lime",
	"magnetite_anode": "salt_panel.name.magnetite_anode",
	"carbon_anode": "salt_panel.name.carbon_anode",
	"iron_cathode": "salt_panel.name.iron_cathode",
	"brine": "salt_panel.name.brine",
	"anode": "salt_panel.name.anode",
	"cathode": "salt_panel.name.cathode",
	"anolyte": "salt_panel.name.anolyte",
	"catholyte": "salt_panel.name.catholyte",
	"anodegas": "salt_panel.name.anode_gas",
	"cathodegas": "salt_panel.name.cathode_gas",
	"powder": "salt_panel.name.powder",
	"offgas": "salt_panel.name.off_gas",
}
## Kinds told apart by the order they were made in.
const NUMBERED := {
	"brine": "salt_panel.name.brine_numbered",
	"anodegas": "salt_panel.name.anode_gas_numbered",
	"cathodegas": "salt_panel.name.cathode_gas_numbered",
	"anolyte": "salt_panel.name.anolyte_numbered",
	"catholyte": "salt_panel.name.catholyte_numbered",
	"powder": "salt_panel.name.powder_numbered",
}
const STOCK_ORDER := ["salt", "water", "slaked_lime", "magnetite_anode", "carbon_anode", "iron_cathode"]
const REFUSALS := {
	"short": "salt_panel.refusal.short",
	"input": "salt_panel.refusal.input",
	"current": "salt_panel.refusal.current",
	"temperature_range": "salt_panel.refusal.temperature_range",
	"pressure_range": "salt_panel.refusal.pressure_range",
	"concentration_range": "salt_panel.refusal.concentration_range",
	"activity_range": "salt_panel.refusal.activity_range",
	"boiling": "salt_panel.refusal.boiling",
	"salt_exhausted": "salt_panel.refusal.salt_exhausted",
	"water_exhausted": "salt_panel.refusal.water_exhausted",
	"anode_consumed": "salt_panel.refusal.anode_consumed",
	"unsupported_electrolyte": "salt_panel.refusal.unsupported_electrolyte",
	"invalid_electrode": "salt_panel.refusal.invalid_electrode",
	"not_solid_salt": "salt_panel.refusal.not_solid_salt",
	"not_brine": "salt_panel.refusal.not_brine",
	"not_liquor": "salt_panel.refusal.not_liquor",
	"no_cell": "salt_panel.refusal.no_cell",
	"occupied": "salt_panel.refusal.occupied",
	"no_chlorine": "salt_panel.refusal.no_chlorine",
	"not_chlorine_gas": "salt_panel.refusal.not_chlorine_gas",
	"not_lime": "salt_panel.refusal.not_lime",
	"not_cell_gas": "salt_panel.refusal.not_cell_gas",
	"sample_measure": "salt_panel.refusal.sample_measure",
	"sludge_in_sample": "salt_panel.refusal.sludge_in_sample",
	"time": "salt_panel.refusal.time",
	"unsolved": "salt_panel.refusal.unsolved",
}
## Why a run's supply cut out (the two ranges read the same).
const STOPPED := {
	"AnodeConsumed": "salt_panel.stopped.anode_consumed",
	"SaltExhausted": "salt_panel.stopped.salt_exhausted",
	"WaterExhausted": "salt_panel.stopped.water_exhausted",
	"ConcentrationRange": "salt_panel.stopped.concentration_range",
	"ActivityRange": "salt_panel.stopped.concentration_range",
	"Boiling": "salt_panel.stopped.boiling",
}
## Draft step kinds -> [work action key, name].
const STEPS := {
	"brine": ["salt_brine", "salt_panel.prepare_brine"],
	"assemble": ["salt_assemble", "salt_panel.assemble"],
	"run": ["salt_run", "salt_panel.run"],
	"disassemble": ["salt_disassemble", "elec_panel.disassemble"],
	"analyse_gas": ["salt_gas", "salt_panel.analyse_gas"],
	"titrate_catholyte": ["salt_titrate", "salt_panel.titrate"],
	"weigh_electrode": ["salt_weigh", "elec_panel.weigh_electrodes"],
	"observe": ["salt_observe", "ceramics_panel.observe"],
	"absorb": ["salt_absorb", "salt_panel.absorb"],
	"assay_bleach": ["salt_assay", "salt_panel.assay"],
}
## The first of these in the draft names the work (the session does the same).
const MAIN_STEPS := ["run", "titrate_catholyte", "analyse_gas", "assay_bleach", "absorb"]
const NOTES := ["salt_panel.note.kinetics", "salt_panel.note.conductivity", "salt_panel.note.voltage"]
const SHOWN_BATCHES := 3

var session: RefCounted
var status: Label
# Left: materials and containers
var source_choice: OptionButton
var source_items: Array = []
var container_list: VBoxContainer
# Centre
var _operations_scroll: ScrollContainer
var water_grams: SpinBox
var salt_grams: SpinBox
var anode_choice: OptionButton
var cathode_choice: OptionButton
var catholyte_choice: OptionButton
var catholyte_grams: SpinBox
var anolyte_choice: OptionButton
var anolyte_grams: SpinBox
var box_salt_grams: SpinBox
var current_a: SpinBox
var run_hours: SpinBox
var run_temperature: SpinBox
var vent_hydrogen: CheckBox
var gas_choice: OptionButton
var titrate_choice: OptionButton
var titrate_grams: SpinBox
var absorb_gas_choice: OptionButton
var lime_choice: OptionButton
var lime_grams: SpinBox
var absorb_temperature: SpinBox
var absorb_hours: SpinBox
var assay_choice: OptionButton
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
## elec_panel.gd, loaded at run time (it preloads this script).
var _readings: GDScript


## A container's name, numbered when it is one of several of its kind; without
## a number, the kind (the choices that take the newest of it).
static func lot_name(tag: String, number: Variant = null) -> String:
	if NUMBERED.has(tag) and number != null:
		return str(TranslationServer.translate(NUMBERED[tag])) % int(number)
	return str(TranslationServer.translate(NAMES[tag])) if NAMES.has(tag) else tag


static func refusal_text(response: Dictionary) -> String:
	var error: Dictionary = response.get("error", {})
	var code := str(error.get("code", ""))
	if str(error.get("kind", "")) == "salt_cell" and REFUSALS.has(code):
		return str(TranslationServer.translate(REFUSALS[code]))
	return Work.ResearchJobs.refusal_text(response)


func _ready() -> void:
	_readings = load("res://scripts/elec_panel.gd")
	session = NotebookWorkspace.ensure_chlor_alkali()
	session.open_bench()
	add_theme_constant_override("separation", 8)
	var body := View.row(self)
	body.size_flags_vertical = Control.SIZE_EXPAND_FILL
	body.add_theme_constant_override("separation", 10)
	_build_samples(body)
	_build_operations(body)
	_build_notebook(body)
	status = View.label("", "DangerLabel", true)
	status.name = "SaltStatus"
	add_child(status)
	refresh()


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
		if not draft.is_empty(): _refresh_estimates())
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


## A line whose label is the catalog text filled with the spin box's value,
## with `choice` (a dropdown) between them when given.
func _value_row(parent: Control, key: String, minimum: float, maximum: float, step_val: float, initial: float, node_name: String, choice_name: String = "") -> Array:
	var line := View.row(parent)
	line.add_theme_constant_override("separation", 6)
	var text := View.label("", "NoteLabel", choice_name.is_empty())
	text.name = node_name + "Label"
	if choice_name.is_empty(): text.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	line.add_child(text)
	var choice: OptionButton = null
	if not choice_name.is_empty(): choice = _dropdown(line, choice_name)
	var control := _spin(line, node_name, minimum, maximum, step_val, initial)
	var render := func(v: float):
		var template := tr(key)
		text.text = template % (int(round(v)) if template.contains("%d") else Metallurgy._number_text(v))
		if draft_estimate != null and not draft.is_empty(): _refresh_estimates()
	control.value_changed.connect(render)
	render.call(initial)
	return [control, choice]


## A dropdown under a name heading.
func _named_choice(parent: Control, heading: String, node_name: String) -> OptionButton:
	var line := View.row(parent)
	line.add_theme_constant_override("separation", 6)
	var text := View.label(heading, "NoteLabel")
	text.name = node_name + "Label"
	line.add_child(text)
	return _dropdown(line, node_name)


func _build_samples(parent: Control) -> void:
	var frame := View.panel(parent, tr("ceramics_panel.column.samples"), 346)
	var scroll := View.scrollbox(frame)
	scroll.name = "SaltSamplesScroll"
	var left := View.column(scroll)
	left.add_theme_constant_override("separation", 5)
	var row := View.row(left)
	row.add_theme_constant_override("separation", 4)
	source_choice = _dropdown(row, "SaltSources")
	View.button(row, tr("ceramics_panel.observe"), _queue_observe_lot).name = "SaltObserveLot"
	left.add_child(HSeparator.new())
	container_list = View.column(left)
	container_list.name = "SaltContainers"
	container_list.add_theme_constant_override("separation", 1)


func _build_operations(parent: Control) -> void:
	var frame := View.panel(parent, tr("metallurgy_panel.column.operations"), 500)
	frame.get_parent().size_flags_horizontal = Control.SIZE_EXPAND_FILL
	# The chlorine warning stays in sight whatever the column scrolls to.
	var warning := View.label(tr("salt_panel.note.chlorine"), "MutedLabel", true)
	warning.name = "SaltChlorineNote"
	frame.add_child(warning)
	_operations_scroll = View.scrollbox(frame)
	_operations_scroll.name = "SaltOperationsScroll"
	var col := View.column(_operations_scroll)
	col.add_theme_constant_override("separation", 5)

	var cell := _section(col, "salt_panel.section.cell", "SaltCellSection")
	water_grams = _value_row(cell, "salt_panel.input.water", 1.0, 3000.0, 0.1, 550.0, "SaltWaterGrams")[0]
	salt_grams = _value_row(cell, "salt_panel.input.salt", 0.5, 2000.0, 0.1, 104.5, "SaltSaltGrams")[0]
	View.button(cell, tr("salt_panel.prepare_brine"), _queue_brine).name = "SaltPrepareBrine"
	cell.add_child(HSeparator.new())
	anode_choice = _named_choice(cell, tr("salt_panel.name.anode"), "SaltAnode")
	cathode_choice = _named_choice(cell, tr("salt_panel.name.cathode"), "SaltCathode")
	var catholyte := _value_row(cell, "salt_panel.input.catholyte", 1.0, 3000.0, 0.1, 600.0, "SaltCatholyteGrams", "SaltCatholyte")
	catholyte_grams = catholyte[0]
	catholyte_choice = catholyte[1]
	var anolyte := _value_row(cell, "salt_panel.input.anolyte", 1.0, 3000.0, 0.1, 500.0, "SaltAnolyteGrams", "SaltAnolyte")
	anolyte_grams = anolyte[0]
	anolyte_choice = anolyte[1]
	box_salt_grams = _value_row(cell, "salt_panel.input.box_salt", 0.0, 2000.0, 0.1, 400.0, "SaltBoxSaltGrams")[0]
	View.button(cell, tr("salt_panel.assemble"), _queue_assemble).name = "SaltAssemble"
	var partition := View.label(tr("salt_panel.note.partition"), "MutedLabel", true)
	partition.name = "SaltPartitionNote"
	cell.add_child(partition)
	cell.add_child(HSeparator.new())
	current_a = _value_row(cell, "salt_panel.input.current", 0.05, 10.0, 0.05, 1.5, "SaltCurrent")[0]
	run_hours = _value_row(cell, "salt_panel.input.hours", 0.1, 720.0, 0.1, 20.0, "SaltRunHours")[0]
	run_temperature = _value_row(cell, "salt_panel.input.temperature", -10, 150, 1, 85, "SaltRunTemperature")[0]
	vent_hydrogen = CheckBox.new()
	vent_hydrogen.name = "SaltVentHydrogen"
	vent_hydrogen.text = tr("salt_panel.vent_hydrogen")
	cell.add_child(vent_hydrogen)
	var run_row := View.row(cell)
	run_row.add_theme_constant_override("separation", 6)
	View.button(run_row, tr("salt_panel.run"), _queue_run).name = "SaltRun"
	View.button(run_row, tr("elec_panel.disassemble"), func(): add_step({"kind": "disassemble"})).name = "SaltDisassemble"

	var analysis := _section(col, "salt_panel.section.analysis", "SaltAnalysisSection")
	var gas_row := View.row(analysis)
	gas_row.add_theme_constant_override("separation", 6)
	gas_choice = _dropdown(gas_row, "SaltGas")
	View.button(gas_row, tr("salt_panel.analyse_gas"), func(): _queue_choice("analyse_gas", "lot", gas_choice)).name = "SaltAnalyseGas"
	var titrate := _value_row(analysis, "soap_panel.weigh_amount", 0.5, 100.0, 0.1, 10.0, "SaltTitrateGrams", "SaltTitrateLot")
	titrate_grams = titrate[0]
	titrate_choice = titrate[1]
	View.button(analysis, tr("salt_panel.titrate"), func(): _queue_choice("titrate_catholyte", "lot", titrate_choice, {"grams": snappedf(titrate_grams.value, 0.1)})).name = "SaltTitrate"
	var look_row := View.row(analysis)
	look_row.add_theme_constant_override("separation", 6)
	View.button(look_row, tr("elec_panel.weigh_electrodes"), _queue_weigh_electrodes).name = "SaltWeighElectrodes"
	View.button(look_row, tr("ceramics_panel.observe"), func(): add_step({"kind": "observe", "name": tr("salt_panel.section.cell")})).name = "SaltObserveCell"

	var bleach := _section(col, "salt_panel.section.bleach", "SaltBleachSection")
	absorb_gas_choice = _dropdown(View.row(bleach), "SaltAbsorbGas")
	var lime := _value_row(bleach, "salt_panel.input.lime", 1.0, 500.0, 0.1, 40.0, "SaltLimeGrams", "SaltLime")
	lime_grams = lime[0]
	lime_choice = lime[1]
	absorb_temperature = _value_row(bleach, "salt_panel.input.temperature", -10, 150, 1, 35, "SaltAbsorbTemperature")[0]
	absorb_hours = _value_row(bleach, "salt_panel.input.hours", 0.0, 720.0, 0.5, 4.0, "SaltAbsorbHours")[0]
	View.button(bleach, tr("salt_panel.absorb"), _queue_absorb).name = "SaltAbsorb"
	bleach.add_child(HSeparator.new())
	var assay := _value_row(bleach, "soap_panel.weigh_amount", 0.5, 100.0, 0.1, 5.0, "SaltAssayGrams", "SaltAssayLot")
	assay_grams = assay[0]
	assay_choice = assay[1]
	View.button(bleach, tr("salt_panel.assay"), func(): _queue_choice("assay_bleach", "lot", assay_choice, {"grams": snappedf(assay_grams.value, 0.1)})).name = "SaltAssay"
	var strength := View.label(tr("salt_panel.note.strength"), "MutedLabel", true)
	strength.name = "SaltStrengthNote"
	bleach.add_child(strength)

	col.add_child(HSeparator.new())
	col.add_child(View.label(tr("research_work.draft.title"), "NoteLabel"))
	draft_rows = View.column(col)
	draft_rows.name = "SaltDraftRows"
	draft_rows.add_theme_constant_override("separation", 2)
	draft_estimate = View.label("", "MutedLabel", true)
	draft_estimate.name = "SaltDraftEstimate"
	col.add_child(draft_estimate)
	var actions := View.row(col)
	actions.name = "SaltDraftActions"
	View.button(actions, tr("research_work.draft.request"), request_draft).name = "SaltDraftRequest"
	View.button(actions, tr("research_work.draft.clear"), clear_draft).name = "SaltDraftClear"

	col.add_child(HSeparator.new())
	pending_line = View.label("", "NoteLabel", true)
	pending_line.name = "SaltPending"
	col.add_child(pending_line)
	results = View.column(col)
	results.name = "SaltResults"
	results.add_theme_constant_override("separation", 2)
	for index in NOTES.size():
		var note := View.label(tr(NOTES[index]), "MutedLabel", true)
		note.name = "SaltNote_%d" % (index + 1)
		col.add_child(note)


func _section(parent: Control, key: String, node_name: String) -> VBoxContainer:
	if parent.get_child_count() > 0: parent.add_child(HSeparator.new())
	var box := View.column(parent)
	box.name = node_name
	box.add_theme_constant_override("separation", 5)
	var heading := View.label(tr(key), "SectionTitle")
	heading.name = node_name + "Title"
	box.add_child(heading)
	return box


# --- materials and containers -------------------------------------------------

func _bench() -> Dictionary:
	var bench: Variant = session.get_state().get("bench")
	return bench if bench is Dictionary else {}


static func _made(id: String) -> int:
	for part: String in id.split("-"):
		if part.is_valid_int(): return int(part)
	return 0


## The stocks in their order, then what was made, in the order made.
func _containers(bench: Dictionary) -> Array:
	var lots: Array = bench.get("lots", []).duplicate()
	lots.sort_custom(func(a: Dictionary, b: Dictionary):
		var x := [STOCK_ORDER.find(str(a.tag)) if STOCK_ORDER.has(str(a.tag)) else STOCK_ORDER.size(), _made(str(a.id)), str(a.id)]
		var y := [STOCK_ORDER.find(str(b.tag)) if STOCK_ORDER.has(str(b.tag)) else STOCK_ORDER.size(), _made(str(b.id)), str(b.id)]
		return x < y)
	var items: Array = []
	for lot: Dictionary in lots:
		items.append({"id": str(lot.id), "tag": str(lot.tag), "name": lot_name(str(lot.tag), lot.get("number")), "kg": float(lot.get("kg", 0.0))})
	return items


static func _held_g(kg: float) -> String:
	return Bar.grouped("%.1f" % (kg * 1000.0))


func _item_text(item: Dictionary) -> String:
	return tr("metallurgy_panel.item_lot") % [str(item.name), _held_g(float(item.kg))]


## The containers with one of `tags`; `auto` names, when given, offer the
## newest of a kind (also one the same work will make) first.
func _fill(control: OptionButton, items: Array, tags: Array, auto: Array = []) -> void:
	var previous := str(View.value(control)) if control.item_count > 0 else ""
	control.clear()
	for tag: String in auto:
		View.add_option(control, lot_name(tag), "auto:" + tag)
	for item: Dictionary in items:
		if str(item.tag) in tags:
			View.add_option(control, _item_text(item), str(item.id))
	if not previous.is_empty(): View.choose(control, previous)
	if control.selected < 0 and control.item_count > 0: control.select(0)
	control.tooltip_text = control.get_item_text(control.selected) if control.selected >= 0 else ""


func _render_sources(bench: Dictionary) -> void:
	var items := _containers(bench)
	if JSON.stringify(items) == JSON.stringify(source_items): return
	var chosen: Variant = View.value(source_choice) if source_choice.item_count > 0 else null
	source_items = items
	source_choice.clear()
	for item: Dictionary in items:
		View.add_option(source_choice, _item_text(item), str(item.id))
	if chosen != null: View.choose(source_choice, chosen)
	if source_choice.selected < 0 and source_choice.item_count > 0: source_choice.select(0)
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
	_fill(anode_choice, items, ["magnetite_anode", "carbon_anode", "anode"])
	_fill(cathode_choice, items, ["iron_cathode", "cathode"])
	var liquors := ["brine", "catholyte", "anolyte"]
	# The anolyte starts on the newest brine, the catholyte on the oldest.
	var first_fill := catholyte_choice.item_count == 0
	_fill(catholyte_choice, items, liquors)
	_fill(anolyte_choice, items, liquors)
	if first_fill and anolyte_choice.item_count > 1: anolyte_choice.select(1)
	_fill(gas_choice, items, ["anodegas", "cathodegas"], ["anodegas", "cathodegas"])
	_fill(titrate_choice, items, ["catholyte"], ["catholyte"])
	_fill(absorb_gas_choice, items, ["anodegas"], ["anodegas"])
	_fill(lime_choice, items, ["slaked_lime", "powder"])
	_fill(assay_choice, items, ["powder"], ["powder"])


# --- the draft ----------------------------------------------------------------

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


func _queue_observe_lot() -> void:
	_queue_choice("observe", "target", source_choice)


func _queue_brine() -> void:
	add_step({"kind": "brine", "water_g": snappedf(water_grams.value, 0.1), "salt_g": snappedf(salt_grams.value, 0.1)})


func _queue_assemble() -> void:
	var anode := _chosen(anode_choice)
	var cathode := _chosen(cathode_choice)
	var catholyte := _chosen(catholyte_choice)
	var anolyte := _chosen(anolyte_choice)
	add_step({
		"kind": "assemble",
		"anode": anode[0], "cathode": cathode[0],
		"catholyte": catholyte[0], "catholyte_g": snappedf(catholyte_grams.value, 0.1),
		"anolyte": anolyte[0], "anolyte_g": snappedf(anolyte_grams.value, 0.1),
		"box_salt_g": snappedf(box_salt_grams.value, 0.1),
		"names": [anode[1], cathode[1], catholyte[1], anolyte[1]],
	})


func _queue_run() -> void:
	add_step({"kind": "run", "current_a": snappedf(current_a.value, 0.01), "hours": snappedf(run_hours.value, 0.1),
		"temperature_c": run_temperature.value, "vent_hydrogen": vent_hydrogen.button_pressed})


func _queue_weigh_electrodes() -> void:
	for side: String in ["anode", "cathode"]:
		add_step({"kind": "weigh_electrode", "side": side})


func _queue_absorb() -> void:
	var gas := _chosen(absorb_gas_choice)
	var lime := _chosen(lime_choice)
	add_step({"kind": "absorb", "gas": gas[0], "lime": lime[0], "lime_g": snappedf(lime_grams.value, 0.1),
		"temperature_c": absorb_temperature.value, "hours": snappedf(absorb_hours.value, 0.1), "names": [gas[1], lime[1]]})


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
		copy.erase("names")
		steps.append(copy)
	return steps


static func draft_action(steps: Array) -> String:
	for step: Dictionary in steps:
		if str(step.kind) in MAIN_STEPS: return str(STEPS[str(step.kind)][0])
	return str(STEPS[str(steps[0].kind)][0]) if not steps.is_empty() else "salt_observe"


func request_draft() -> Dictionary:
	if draft.is_empty(): return {"ok": false}
	var steps := _draft_steps()
	var response := _request(steps, draft_action(steps), find_child("SaltDraftActions", true, false))
	if response.get("ok", false):
		draft.clear()
		_render_draft()
	return response


func _number(key: String, value: float) -> String:
	var template := tr(key)
	return template % (int(round(value)) if template.contains("%d") else Metallurgy._number_text(value))


func _step_text(step: Dictionary) -> String:
	var kind := str(step.kind)
	var parts: Array[String] = [tr(str(STEPS[kind][1]))]
	match kind:
		"brine":
			parts.append(_number("salt_panel.input.water", float(step.water_g)))
			parts.append(_number("salt_panel.input.salt", float(step.salt_g)))
		"assemble":
			var names: Array = step.get("names", ["", "", "", ""])
			parts.append(str(names[0]))
			parts.append(str(names[1]))
			parts.append(_number("salt_panel.input.catholyte", float(step.catholyte_g)) + " " + str(names[2]))
			parts.append(_number("salt_panel.input.anolyte", float(step.anolyte_g)) + " " + str(names[3]))
			parts.append(_number("salt_panel.input.box_salt", float(step.box_salt_g)))
		"run":
			parts.append(_number("salt_panel.input.current", float(step.current_a)))
			parts.append(_number("salt_panel.input.hours", float(step.hours)))
			parts.append(_number("salt_panel.input.temperature", float(step.temperature_c)))
			if bool(step.vent_hydrogen): parts.append(tr("salt_panel.vent_hydrogen"))
		"weigh_electrode":
			parts.append(lot_name(str(step.side)))
		"observe", "analyse_gas":
			parts.append(str(step.get("name", "")))
		"titrate_catholyte", "assay_bleach":
			parts.append(str(step.get("name", "")))
			parts.append(_number("soap_panel.weigh_amount", float(step.grams)))
		"absorb":
			var names: Array = step.get("names", ["", ""])
			parts.append(str(names[0]))
			parts.append(str(names[1]))
			parts.append(_number("salt_panel.input.lime", float(step.lime_g)))
			parts.append(_number("salt_panel.input.temperature", float(step.temperature_c)))
			parts.append(_number("salt_panel.input.hours", float(step.hours)))
	return "　".join(PackedStringArray(parts))


func _render_draft() -> void:
	View.clear(draft_rows)
	for index in draft.size():
		var line := View.row(draft_rows)
		line.name = "SaltDraftStep_%d" % (index + 1)
		var text := View.label(tr("research_work.draft.number") % (index + 1) + " " + _step_text(draft[index]), "MonoLabel", true)
		text.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		line.add_child(text)
		View.button(line, tr("research_work.draft.remove"), remove_step.bind(index)).name = "SaltDraftRemove_%d" % (index + 1)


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
	scroll.name = "SaltNotebookScroll"
	var right := View.column(scroll)
	right.add_theme_constant_override("separation", 5)
	claim = LineEdit.new()
	claim.name = "SaltClaim"
	claim.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	right.add_child(claim)
	View.button(right, tr("recovery_panel.ready.button_7"), create_claim).name = "SaltAddClaim"
	predicted_label = View.label("", "NoteLabel", true)
	predicted_label.name = "SaltPredictedLabel"
	right.add_child(predicted_label)
	predicted = SpinBox.new()
	predicted.name = "SaltPredicted"
	predicted.min_value = 0.0
	predicted.max_value = 110.0
	predicted.step = 0.1
	predicted.suffix = " %"
	predicted.value = 70.0
	predicted.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	predicted.value_changed.connect(func(_v: float): _render_prediction_label())
	right.add_child(predicted)
	right.add_child(View.label(tr("recovery_panel.ready.tolerance"), "NoteLabel", true))
	tolerance = SpinBox.new()
	tolerance.name = "SaltTolerance"
	tolerance.min_value = 0.1
	tolerance.max_value = 50.0
	tolerance.step = 0.1
	tolerance.suffix = " %"
	tolerance.value = 5.0
	tolerance.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	right.add_child(tolerance)
	View.button(right, tr("recovery_panel.ready.button_8"), predict).name = "SaltPredict"
	role = View.option(right, tr("recovery_panel.ready.option"))
	role.name = "SaltEvidenceRole"
	for entry in [[tr("recovery_panel.ready.text_3"), "observation"], [tr("recovery_panel.ready.text_4"), "validation"], [tr("recovery_panel.ready.text_5"), "reproduction"]]:
		View.add_option(role, entry[0], entry[1])
	View.button(right, tr("recovery_panel.ready.button_9"), link_evidence).name = "SaltEvidence"
	study_line = View.label("", "NoteLabel", true)
	study_line.name = "SaltStage"
	right.add_child(study_line)
	study_limits = StudyColumn.limits_label(right, "SaltLimits")
	right.add_child(HSeparator.new())
	records = View.column(right)
	records.name = "SaltRecords"
	records.add_theme_constant_override("separation", 6)
	_render_prediction_label()


func _render_prediction_label() -> void:
	if predicted_label == null or predicted == null: return
	predicted_label.text = tr("salt_panel.predict_efficiency") % ("%.1f" % predicted.value)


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
	var statement := SavedText.salt_prediction_efficiency(predicted.value)
	var expected := View.quantity(predicted.value / 100.0, "Fraction", 0, tolerance.value / 100.0)
	return _notebook_result(NotebookWorkspace.notebook.register_prediction(int(item.id), {
		"id": NotebookWorkspace.next_id(predictions), "statement": statement, "expected": {"Measurement": expected}}))


static func record_is_salt(record: Dictionary) -> bool:
	# HP1c: the high-pressure bench shares the gas analysis method's name.
	if load("res://scripts/high_pressure_panel.gd").record_is_high_pressure(record): return false
	var method := str(record.metadata.get("method", ""))
	var panel_name := SavedText.WORK_PANEL_NAME.format({"panel": KEY, "action": ""})
	if method.begins_with(panel_name) or method in [SavedText.SALT_GAS, SavedText.SALT_CATHOLYTE, SavedText.SALT_BLEACH, SavedText.SALT_CHLORINE]:
		return true
	return method.begins_with(SavedText.SALT_ELECTROLYSIS.split("{")[0])


static func _measurement_index(step: Dictionary, instrument: String) -> int:
	var measured: Array = step.report.get("measurements", [])
	for index in measured.size():
		if str(measured[index].get("instrument", "")) == instrument: return index
	return -1


## The newest salt record's current efficiency, else its catholyte's caustic
## soda, its anode gas's chlorine or its powder's available chlorine.
func evidence_source() -> Dictionary:
	if NotebookWorkspace.notebook == null: return {}
	var wanted := [
		["TitrateCatholyte", "ca-current-efficiency", SavedText.SALT_CATHOLYTE],
		["TitrateCatholyte", "ca-sodium-hydroxide-fraction", SavedText.SALT_CATHOLYTE],
		["AnalyseCellGas", "ca-gas-chlorine-share", SavedText.SALT_GAS],
		["AssayAvailableChlorine", "ca-available-chlorine", SavedText.SALT_CHLORINE],
	]
	var listed: Array = NotebookWorkspace.notebook.get_state().get("records", [])
	for index in range(listed.size() - 1, -1, -1):
		var record: Dictionary = listed[index]
		if not record_is_salt(record): continue
		for entry: Array in wanted:
			for step_index in range(record.steps.size() - 1, -1, -1):
				var step: Dictionary = record.steps[step_index]
				var operation: Variant = step.operation
				if not operation is Dictionary or not operation.has(entry[0]): continue
				var datum := _measurement_index(step, entry[1])
				if datum >= 0:
					return {"source": {"record": record.metadata.id, "step": step_index, "datum": {"Measurement": datum}}, "rationale": entry[2]}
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


func _salt_records() -> Array:
	if NotebookWorkspace.notebook == null: return []
	return NotebookWorkspace.notebook.get_state().get("records", []).filter(record_is_salt)


func _render_records() -> void:
	View.clear(records)
	var notebook: RefCounted = NotebookWorkspace.notebook
	if notebook == null: return
	var dates := _record_dates()
	var shown := 0
	var listed: Array = notebook.get_state().get("records", [])
	for index in range(listed.size() - 1, -1, -1):
		var record: Dictionary = listed[index]
		if not record_is_salt(record): continue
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


func _reading(reading: Variant, scale: float = 1.0, minimum_decimals: int = 2) -> String:
	return _readings._measure_text(reading, scale, minimum_decimals) if reading is Dictionary else "—"


func _temperature(reading: Variant) -> String:
	return _readings._temp_text(reading)


func _balance_line(name: String, reading: Variant) -> String:
	return name + "　" + (tr("elec_panel.reading.balance") % _reading(reading, 1000.0, 2))


## 「%s：%s。%s。」 and the like for a look (a salt lot, an ELEC1c lot) or
## the cell's own lines.
func _render_seen(group: Control, data: Dictionary, prefix: String) -> void:
	var seen: Variant = data.get("seen")
	if not seen is Dictionary: return
	if seen.has("DiaphragmCell"):
		_line(group, tr("salt_panel.section.cell"), "MutedLabel", prefix + "CellTitle")
		var number := 0
		for line: String in View.salt_cell_lines(seen.DiaphragmCell, data.get("charge_c")):
			number += 1
			_line(group, line, "NoteLabel", "%sCell_%d" % [prefix, number])
		return
	_line(group, View.salt_observation_text(lot_name(str(data.get("tag", "")), data.get("number")), seen), "NoteLabel", prefix + "Lot")


func _render_run(group: Control, run: Dictionary, prefix: String) -> void:
	var start: Variant = run.get("voltage_start")
	var end: Variant = run.get("voltage_end")
	if start is Dictionary and end is Dictionary:
		_line(group, tr("salt_panel.reading.voltage_range") % [_reading(start, 1.0, 3), _reading(end, 1.0, 3)], "MonoLabel", prefix + "Voltage")
	elif start is Dictionary:
		_line(group, tr("elec_panel.reading.voltage") % _reading(start, 1.0, 3), "MonoLabel", prefix + "Voltage")
	if run.get("current") is Dictionary:
		_line(group, tr("elec_panel.reading.current") % _reading(run.current, 1.0, 3), "MonoLabel", prefix + "Current")
	if run.get("charge_c") != null:
		_line(group, tr("elec_panel.reading.charge") % View.significant(float(run.charge_c), 4), "MonoLabel", prefix + "Charge")
	if run.get("temperature_k") is Dictionary:
		_line(group, tr("salt_panel.obs.temperature") % _temperature(run.temperature_k), "MonoLabel", prefix + "Temperature")
	var stopped := str(run.get("stopped", "")) if run.get("stopped") != null else ""
	if STOPPED.has(stopped):
		_line(group, tr(STOPPED[stopped]), "WarningLabel", prefix + "Stopped")


func _render_entry(group: Control, kind: String, data: Dictionary, prefix: String) -> void:
	match kind:
		"brine":
			if data.get("balance") is Dictionary:
				_line(group, _balance_line(lot_name("brine", data.get("number")), data.balance), "MonoLabel", prefix + "Brine")
		"run":
			_render_run(group, data, prefix + "Run")
		"gas":
			var rows: Array = []
			if str(data.get("tag", "")) == "anodegas":
				rows = [["chlorine_share", "salt_panel.reading.chlorine", "Chlorine"], ["oxygen_share", "salt_panel.reading.oxygen", "Oxygen"], ["carbon_dioxide_share", "salt_panel.reading.carbon_dioxide", "CarbonDioxide"]]
			elif bool(data.get("residue_burns", false)):
				rows = [["residue_share", "salt_panel.reading.hydrogen", "Hydrogen"]]
			for row: Array in rows:
				if data.get(row[0]) is Dictionary:
					_line(group, tr(row[1]) % _reading(data[row[0]], 100.0, 1), "MonoLabel", prefix + str(row[2]))
			if data.get("residue_burns") != null:
				_line(group, tr("salt_panel.obs.gas_burns" if bool(data.residue_burns) else "salt_panel.obs.gas_not_burns"), "NoteLabel", prefix + "Residue")
		"catholyte":
			if bool(data.get("titrated_at_once", false)):
				_line(group, tr("salt_panel.obs.titrated_at_once"), "NoteLabel", prefix + "AtOnce")
			if data.get("naoh_concentration") is Dictionary:
				_line(group, tr("salt_panel.reading.sodium_hydroxide") % _reading(data.naoh_concentration), "MonoLabel", prefix + "SodiumHydroxide")
			if data.get("nacl_concentration") is Dictionary:
				_line(group, tr("salt_panel.reading.sodium_chloride") % _reading(data.nacl_concentration, 1.0, 1), "MonoLabel", prefix + "SodiumChloride")
			if data.get("current_efficiency") is Dictionary:
				_line(group, tr("salt_panel.reading.current_efficiency") % _reading(data.current_efficiency, 100.0, 1), "MonoLabel", prefix + "Efficiency")
		"absorb":
			if data.get("product_balance") is Dictionary:
				_line(group, _balance_line(lot_name("powder", data.get("product_number")), data.product_balance), "MonoLabel", prefix + "Powder")
			if data.get("temperature_k") is Dictionary:
				_line(group, tr("salt_panel.obs.temperature") % _temperature(data.temperature_k), "MonoLabel", prefix + "PowderTemperature")
		"assay":
			if bool(data.get("titrated_at_once", false)):
				_line(group, tr("salt_panel.obs.titrated_at_once"), "NoteLabel", prefix + "AtOnce")
			if data.get("available_chlorine") is Dictionary:
				_line(group, tr("salt_panel.reading.available_chlorine") % _reading(data.available_chlorine, 100.0, 1), "MonoLabel", prefix + "AvailableChlorine")
		"weigh":
			var target: Dictionary = data.get("target", {})
			if data.get("reading") is Dictionary:
				var tag := str(target.get("side", target.get("tag", "")))
				_line(group, _balance_line(lot_name(tag, target.get("number")), data.reading), "MonoLabel", prefix + "Weigh_" + tag)
		"seen":
			_render_seen(group, data, prefix)


## 「%s（第 %d 日）」 with the day the work's record was completed.
func _batch_heading(batch: Dictionary, own: Array, dates: Dictionary) -> String:
	var action := str(batch.get("action", ""))
	var work_name := tr("research_work.job.panel_name") % [tr("elec_panel.title"), SavedText.action_name(action)]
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
	var own := _salt_records()
	var dates := _record_dates()
	for index in mini(SHOWN_BATCHES, batches.size()):
		if index > 0: results.add_child(HSeparator.new())
		var group := View.column(results)
		group.name = "SaltBatch_%d" % index
		group.add_theme_constant_override("separation", 2)
		_line(group, _batch_heading(batches[index], own, dates), "NoteLabel", "SaltBatchHeading_%d" % index)
		var number := 0
		for entry: Dictionary in batches[index].get("entries", []):
			number += 1
			_render_entry(group, str(entry.get("kind", "")), entry.get("data", {}), "Salt%d_%d_" % [index, number])
