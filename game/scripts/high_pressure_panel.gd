extends PanelContainer
## HP1c-1 (docs/design/hp1c-screens.md): the 「高圧の実験」 screen. Three
## columns — materials and containers (left); the operations of the chosen
## tab (原料のガス / 圧縮と合成 / 分析), the draft queue and the results grouped
## by work (centre); the research notebook (right). The native
## HighPressureSession owns the bench and its chemistry and returns only
## gauges, readings and what is seen; this script renders its state and
## drafts. Its research work, estimates and locks use the key
## "high-pressure".

const KEY := "high-pressure"
const View = preload("res://scripts/research_notebook.gd")
const StudyColumn = preload("res://scripts/study_column.gd")
const Work = preload("res://scripts/research_panel_work.gd")
const SavedText = preload("res://scripts/saved_text.gd")
const Metallurgy = preload("res://scripts/metallurgy_panel.gd")
const Bar = preload("res://scripts/sandbox_bar.gd")

const KEEP := ["CloseHpPanel", "TabHpSource", "TabHpSynthesis", "TabHpAnalysis", "HpSamplesScroll", "HpOperationsScroll", "HpNotebookScroll"]
const TABS := ["source", "synthesis", "analysis"]
const NAMES := {
	"electrolytic_hydrogen": "hp_panel.name.electrolytic_hydrogen",
	"air": "sulfuric_panel.parameter_air",
	"water": "location_study.material_name.water",
	"quicklime": "works.item.quicklime",
	"caustic_soda": "hp_panel.name.caustic_soda",
	"fused_catalyst": "hp_panel.name.fused_catalyst",
	"reduced_catalyst": "hp_panel.name.reduced_catalyst",
	"washed": "hp_panel.name.washed",
	"washwater": "hp_panel.name.washwater",
	"deoxidized": "hp_panel.name.deoxidized",
	"deoxwater": "hp_panel.name.deoxwater",
	"burnt": "hp_panel.name.burnt",
	"burnwater": "hp_panel.name.burnwater",
	"mixed": "hp_panel.name.mixed",
	"dried": "hp_panel.name.dried",
	"spent": "hp_panel.name.spent",
	"pressed": "hp_panel.name.pressed",
	"drain": "hp_panel.name.drain",
	"liquid": "hp_panel.name.liquid",
	"offgas": "hp_panel.name.offgas",
}
## Names by ledger material, for a lot of no known kind.
const MATERIAL_NAMES := {
	"material.fused_iron_catalyst": "hp_panel.name.fused_catalyst",
	"material.reduced_iron_catalyst": "hp_panel.material.reduced_iron_catalyst",
	"material.dry_air": "hp_panel.material.dry_air",
	"substance.sodium_hydroxide": "hp_panel.material.sodium_hydroxide",
	"substance.dinitrogen_tetroxide": "hp_panel.material.dinitrogen_tetroxide",
}
const STOCK_ORDER := ["electrolytic_hydrogen", "air", "water", "quicklime", "caustic_soda", "fused_catalyst", "reduced_catalyst"]
## Draft step kinds -> [work action key, name].
const STEPS := {
	"wash": ["hp_wash", "hp_panel.op.wash"],
	"deoxidize": ["hp_deoxidize", "hp_panel.op.deoxidize"],
	"burn": ["hp_burn", "hp_panel.op.burn"],
	"mix": ["hp_mix", "lab_bench.build_bench.button_2"],
	"dry": ["hp_dry", "hp_panel.op.dry"],
	"compress": ["hp_compress", "hp_panel.op.compress"],
	"synthesis": ["hp_synthesis", "hp_panel.op.synthesis"],
	"titrate": ["hp_titrate", "hp_panel.op.titrate"],
	"water": ["hp_water", "hp_panel.op.water"],
	"analyse": ["hp_analyse", "hp_panel.op.analyse"],
	"weigh": ["hp_weigh", "organic_panel.weigh"],
	"observe": ["hp_observe", "ceramics_panel.observe"],
}
## The first of these among the draft's steps names the work (the session
## does the same).
const MAIN_STEPS := ["synthesis", "titrate", "compress", "burn", "analyse"]
## The newest containers a choice can take when the step runs (also ones the
## same work makes first).
const AUTOS := {
	"wash": ["deoxidized", "burnt", "mixed"],
	"deoxidize": ["washed", "burnt", "mixed"],
	"burn": ["washed", "deoxidized", "dried"],
	"mix": ["washed", "deoxidized", "burnt", "dried"],
	"dry": ["burnt", "washed", "deoxidized", "pressed", "mixed"],
	"compress": ["dried", "burnt", "washed", "deoxidized", "mixed"],
	"synthesis": ["dried", "pressed"],
	"titrate": ["offgas"],
	"water": ["burnt", "washed", "dried", "pressed"],
	"analyse": ["dried", "burnt", "deoxidized", "washed"],
}
const GAS_TAGS := ["electrolytic_hydrogen", "air", "washed", "deoxidized", "burnt", "mixed", "dried", "pressed", "offgas"]
const REFUSALS := {
	"input": "hp_panel.refusal.input",
	"pressure_range": "hp_panel.refusal.pressure_range",
	"temperature_range": "hp_panel.refusal.temperature_range",
	"space_velocity_range": "hp_panel.refusal.space_velocity_range",
	"composition_range": "hp_panel.refusal.composition_range",
	"explosive_mixture": "hp_panel.refusal.explosive_mixture",
	"deoxidizer_overheats": "hp_panel.refusal.deoxidizer_overheats",
	"oxygen_left": "hp_panel.refusal.oxygen_left",
	"wash_water_short": "hp_panel.refusal.wash_water_short",
	"desiccant_short": "hp_panel.refusal.desiccant_short",
	"discharge_too_hot": "hp_panel.refusal.discharge_too_hot",
	"stages_range": "hp_panel.refusal.stages_range",
	"ammonia_condenses": "hp_panel.refusal.ammonia_condenses",
	"carbon_dioxide": "hp_panel.refusal.carbon_dioxide",
	"no_gas": "hp_panel.refusal.no_gas",
	"inerts_accumulate": "hp_panel.refusal.inerts_accumulate",
	"unsolved": "hp_panel.refusal.unsolved",
	"occupied": "hp_panel.refusal.occupied",
	"short": "hp_panel.refusal.short",
	"wrong_stock": "hp_panel.refusal.wrong_stock",
	"holder_full": "hp_panel.refusal.holder_full",
	"rig_pressure": "hp_panel.refusal.rig_pressure",
	"not_catalyst": "hp_panel.refusal.not_catalyst",
	"catalyst_amount": "hp_panel.refusal.catalyst_amount",
	"sample_measure": "hp_panel.refusal.sample_measure",
	"acid_measure": "hp_panel.refusal.acid_measure",
	"acid_short": "hp_panel.refusal.acid_short",
	"ammonia_in_sample": "hp_panel.refusal.ammonia_in_sample",
}
## Where a reading was taken (the head of its line).
const PLACES := {
	"hp-acid-charge": "hp_panel.place.acid_charge",
	"hp-alkali-burette": "hp_panel.place.alkali_burette",
	"hp-residue-gas": "hp_panel.name.offgas",
	"hp-off-gas": "hp_panel.place.off_gas",
	"hp-receiver": "hp_panel.place.receiver",
	"hp-synthesis-tube": "hp_panel.place.synthesis_tube",
	"hp-drying-tube-before": "hp_panel.place.drying_tube_before",
	"hp-drying-tube-after": "hp_panel.place.drying_tube_after",
	"hp-sample-gas": "hp_panel.place.sample_gas",
	"hp-hempel-sample": "hp_panel.place.hempel_sample",
	"hp-hempel-after-alkali": "hp_panel.place.hempel_alkali",
	"hp-hempel-after-pyrogallol": "hp_panel.place.hempel_pyrogallol",
	"hp-hempel-after-combustion": "hp_panel.place.hempel_combustion",
	"hp-cooler-drain": "hp_panel.place.cooler_drain",
	"hp-compressor": "hp_panel.place.compressor",
}
## The values worked out from readings.
const DERIVED := {
	"hp-ammonia-fraction": "hp_panel.value.ammonia",
	"hp-water-fraction": "hp_panel.value.water",
	"hp-carbon-dioxide-fraction": "hp_panel.value.carbon_dioxide",
	"hp-oxygen-fraction": "hp_panel.value.oxygen",
	"hp-hydrogen-fraction": "hp_panel.value.hydrogen",
	"hp-residue-fraction": "hp_panel.value.residue",
}
const SEEN := {
	"gas_ammonia_smell": "hp_panel.seen.gas_ammonia_smell",
	"gas_no_smell": "hp_panel.seen.gas_no_smell",
	"liquid_boils_off": "hp_panel.seen.liquid_boils_off",
	"solid": "regional_inventory.phase.solid",
	"drain_water": "hp_panel.seen.drain_water",
}
## The notes under the results; the last only with an extrapolated run.
const NOTES := ["hp_panel.note.equilibrium", "hp_panel.note.rate", "hp_panel.note.residual"]
const EXTRAPOLATED_NOTE := "hp_panel.note.extrapolated"
const SHOWN_BATCHES := 3
## A choice's whole holder: the amount box then shows all of it.
const ALL_MARGIN := 0.0051

var session: RefCounted
var status: Label
var active_tab := "source"
var tab_buttons := {}
var sections := {}
# Left: materials and containers
var source_choice: OptionButton
var source_items: Array = []
var holder_items: Array = []
var container_list: VBoxContainer
var weigh_button: Button
# Centre
var _operations_scroll: ScrollContainer
## Gas choices by step kind (mix has two), each with its amount box.
var gas_choices := {}
var amounts := {}
var wash_water_g: SpinBox
var wash_temperature: SpinBox
var bed_deoxidize: SpinBox
var burn_hydrogen_mol: SpinBox
var burn_air_mol: SpinBox
var burn_cooling: SpinBox
var mix_first_mol: SpinBox
var mix_second_mol: SpinBox
var dry_agent: OptionButton
var dry_agent_g: SpinBox
var outlet_atm: SpinBox
var stages: SpinBox
var compress_cooling: SpinBox
var drive_choice: OptionButton
var synthesis_pressure: Label
var catalyst_choice: OptionButton
var catalyst_g: SpinBox
var bed_temperature: SpinBox
var space_velocity: SpinBox
var run_minutes: SpinBox
var cold_temperature: SpinBox
var titrate_sample_ml: SpinBox
var acid_ml: SpinBox
var water_sample_ml: SpinBox
var draft: Array = []
var draft_rows: VBoxContainer
var draft_estimate: Label
var pending_line: Label
var results: VBoxContainer
var extrapolated_note: Label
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
## The holder each amount box was last set from (its id and moles).
var _amount_source := {}
## elec_panel.gd's reading formats.
var _readings: GDScript


static func open(parent: Node, _context: String = "lab") -> Control:
	var panel := new()
	panel.theme = preload("res://themes/instrument.tres")
	panel.name = "HighPressurePanel"
	preload("res://scripts/overlay_panel.gd").mount(parent, panel)
	return panel


## A container's name: its kind, numbered when it was made on the bench.
static func container_name(tag: String, number: Variant = null, material: Variant = null) -> String:
	var kind := tag
	if NAMES.has(tag): kind = str(TranslationServer.translate(NAMES[tag]))
	elif MATERIAL_NAMES.has(str(material)): kind = str(TranslationServer.translate(MATERIAL_NAMES[str(material)]))
	if number == null or STOCK_ORDER.has(tag): return kind
	return str(TranslationServer.translate("hp_panel.name.numbered")) % [kind, int(number)]


## The name of a container ID `hp-<kind>-<step>-<number>` or of a stock
## (the notebook has only the ID).
static func id_name(id: String) -> String:
	for tag: String in STOCK_ORDER:
		if id == "hp-" + tag.replace("_", "-"): return container_name(tag)
	if id == "hp-fused-iron-catalyst": return container_name("fused_catalyst")
	if id == "hp-reduced-iron-catalyst": return container_name("reduced_catalyst")
	var parts := id.split("-")
	if parts.size() == 4 and parts[0] == "hp" and NAMES.has(parts[1]) and parts[3].is_valid_int():
		return container_name(parts[1], int(parts[3]))
	return ""


static func place_name(at: String) -> String:
	return str(TranslationServer.translate(PLACES[at])) if PLACES.has(at) else ""


static func refusal_text(response: Dictionary) -> String:
	var error: Dictionary = response.get("error", {})
	var code := str(error.get("code", ""))
	if str(error.get("kind", "")) == "high_pressure" and REFUSALS.has(code):
		return str(TranslationServer.translate(REFUSALS[code]))
	return Work.ResearchJobs.refusal_text(response)


func _ready() -> void:
	_readings = load("res://scripts/elec_panel.gd")
	session = NotebookWorkspace.ensure_high_pressure()
	session.open_bench()
	var shell := View.column(self)
	shell.add_theme_constant_override("separation", 8)
	var header := View.row(shell)
	header.add_theme_constant_override("separation", 10)
	header.add_child(View.label(tr("hp_panel.title"), "PanelTitle"))
	for entry: Array in [["source", "hp_panel.tab.source", "TabHpSource"], ["synthesis", "hp_panel.tab.synthesis", "TabHpSynthesis"], ["analysis", "salt_panel.section.analysis", "TabHpAnalysis"]]:
		var button := View.button(header, tr(entry[1]), select_tab.bind(entry[0]))
		button.name = entry[2]
		button.toggle_mode = true
		tab_buttons[entry[0]] = button
	var spacer := Control.new()
	spacer.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	header.add_child(spacer)
	View.button(header, tr("recovery_panel.ready.button"), func():
		var owner_screen := get_parent().get_parent()
		if owner_screen.has_method("refresh"): owner_screen.refresh()
		get_parent().queue_free()).name = "CloseHpPanel"
	var body := View.row(shell)
	body.size_flags_vertical = Control.SIZE_EXPAND_FILL
	body.add_theme_constant_override("separation", 10)
	_build_samples(body)
	_build_operations(body)
	_build_notebook(body)
	status = View.label("", "DangerLabel", true)
	status.name = "HpStatus"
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
		_operations_scroll.scroll_vertical = 0
	_sync_tabs()


func _sync_tabs() -> void:
	for tab: String in tab_buttons:
		tab_buttons[tab].set_pressed_no_signal(tab == active_tab)
		sections[tab].visible = tab == active_tab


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


## The name of the gas burnt: the chosen one (electrolytic hydrogen before
## the bench is listed).
func _burn_gas_name() -> String:
	if not gas_choices.has("burn") or gas_choices["burn"].item_count == 0 or gas_choices["burn"].selected < 0:
		return tr("hp_panel.name.electrolytic_hydrogen")
	return str(_chosen(gas_choices["burn"])[1])


func _render_burn_amount() -> void:
	if burn_hydrogen_mol == null: return
	var label: Label = burn_hydrogen_mol.get_parent().get_child(0)
	label.text = _burn_gas_name() + "　" + number_text("hp_panel.input.amount", burn_hydrogen_mol.value)


func _selection_changed() -> void:
	_sync_amounts()
	_render_burn_amount()
	_render_synthesis_pressure()
	weigh_button.disabled = _is_holder(str(View.value(source_choice)) if source_choice.item_count > 0 else "")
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


## The catalog text filled with `value` (whole number for %d).
static func number_text(key: String, value: float) -> String:
	var template := str(TranslationServer.translate(key))
	return template % (int(round(value)) if template.contains("%d") else Metallurgy._number_text(value))


## A line whose label is the catalog text filled with the spin box's value,
## after the name `prefix` returns when given.
func _value_row(parent: Control, key: String, minimum: float, maximum: float, step_val: float, initial: float, node_name: String, prefix: Callable = Callable()) -> SpinBox:
	var line := View.row(parent)
	line.add_theme_constant_override("separation", 6)
	var text := View.label("", "NoteLabel", true)
	text.name = node_name + "Label"
	text.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	line.add_child(text)
	var control := _spin(line, node_name, minimum, maximum, step_val, initial)
	var render := func(v: float):
		var filled := number_text(key, v)
		text.text = filled if not prefix.is_valid() else str(prefix.call()) + "　" + filled
		if draft_estimate != null and not draft.is_empty(): _refresh_estimates()
	control.value_changed.connect(render)
	render.call(initial)
	return control


## A dropdown under a name heading.
func _named_choice(parent: Control, heading: String, node_name: String) -> OptionButton:
	var line := View.row(parent)
	line.add_theme_constant_override("separation", 6)
	var text := View.label(heading, "NoteLabel")
	text.name = node_name + "Label"
	line.add_child(text)
	return _dropdown(line, node_name)


## A gas dropdown and its amount box, 「量 %s mol」: all of the chosen holder
## unless reduced; a gas not made yet is taken whole (「—」).
func _gas_choice(parent: Control, key: String, node_name: String) -> OptionButton:
	var choice := _dropdown(View.row(parent), node_name)
	gas_choices[key] = choice
	var line := View.row(parent)
	line.add_theme_constant_override("separation", 6)
	var text := View.label("", "NoteLabel", true)
	text.name = node_name + "AmountLabel"
	text.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	line.add_child(text)
	var amount := _spin(line, node_name + "Amount", 0.0, 2000.0, 0.01, 0.0)
	amounts[key] = amount
	amount.value_changed.connect(func(_v: float):
		_render_amount(key)
		if draft_estimate != null and not draft.is_empty(): _refresh_estimates())
	return choice


func _render_amount(key: String) -> void:
	var amount: SpinBox = amounts[key]
	var label: Label = amount.get_parent().get_child(0)
	var shown := "—" if amount.value <= 0.0 else Metallurgy._number_text(amount.value)
	label.text = str(TranslationServer.translate("hp_panel.input.amount")) % shown


## Each amount box follows its choice's holder: whole unless reduced.
func _sync_amounts() -> void:
	for key: String in amounts:
		var choice: OptionButton = gas_choices[key]
		var amount: SpinBox = amounts[key]
		var id := str(View.value(choice)) if choice.item_count > 0 and choice.selected >= 0 else ""
		var held := _holder_mol(id)
		var previous: Array = _amount_source.get(key, ["", -1.0])
		if previous[0] != id or not is_equal_approx(float(previous[1]), held):
			var was_all: bool = str(previous[0]) != id or amount.value <= 0.0 or amount.value >= float(previous[1]) - ALL_MARGIN
			amount.max_value = snappedf(held, 0.01) if held > 0.0 else 2000.0
			if was_all: amount.set_value_no_signal(amount.max_value if held > 0.0 else 0.0)
			_amount_source[key] = [id, held]
		_render_amount(key)


func _holder(id: String) -> Dictionary:
	for item: Dictionary in holder_items:
		if str(item.id) == id: return item
	return {}


func _is_holder(id: String) -> bool:
	return not _holder(id).is_empty()


func _holder_mol(id: String) -> float:
	return float(_holder(id).get("mol", 0.0))


## The step's `mol` when only part of a holder is taken.
func _add_amount(step: Dictionary, key: String) -> void:
	var amount: SpinBox = amounts[key]
	var held := _holder_mol(str(step.get("gas", "")))
	if amount.value <= 0.0 or (held > 0.0 and amount.value >= held - ALL_MARGIN): return
	step["mol"] = snappedf(amount.value, 0.01)


func _build_samples(parent: Control) -> void:
	var frame := View.panel(parent, tr("ceramics_panel.column.samples"), 346)
	var scroll := View.scrollbox(frame)
	scroll.name = "HpSamplesScroll"
	var left := View.column(scroll)
	left.add_theme_constant_override("separation", 5)
	source_choice = _dropdown(left, "HpSources")
	var row := View.row(left)
	row.add_theme_constant_override("separation", 4)
	View.button(row, tr("ceramics_panel.observe"), _queue_observe).name = "HpObserve"
	weigh_button = View.button(row, tr("organic_panel.weigh"), _queue_weigh)
	weigh_button.name = "HpWeigh"
	left.add_child(HSeparator.new())
	container_list = View.column(left)
	container_list.name = "HpContainers"
	container_list.add_theme_constant_override("separation", 2)


func _section(parent: Control, tab: String) -> VBoxContainer:
	var box := View.column(parent)
	box.name = "HpSection_" + tab
	box.add_theme_constant_override("separation", 5)
	sections[tab] = box
	return box


func _operation(parent: Control, key: String) -> VBoxContainer:
	if parent.get_child_count() > 0: parent.add_child(HSeparator.new())
	var box := View.column(parent)
	box.add_theme_constant_override("separation", 4)
	box.add_child(View.label(tr(STEPS[key][1]), "SectionTitle"))
	return box


func _action_button(parent: Control, key: String, node_name: String, action: Callable) -> void:
	View.button(parent, tr(STEPS[key][1]), action).name = node_name


func _build_operations(parent: Control) -> void:
	var frame := View.panel(parent, tr("metallurgy_panel.column.operations"), 500)
	frame.get_parent().size_flags_horizontal = Control.SIZE_EXPAND_FILL
	# The hydrogen warning stays in sight whatever the column scrolls to.
	var warning := View.label(tr("hp_panel.note.flammable"), "MutedLabel", true)
	warning.name = "HpFlammableNote"
	frame.add_child(warning)
	_operations_scroll = View.scrollbox(frame)
	_operations_scroll.name = "HpOperationsScroll"
	var col := View.column(_operations_scroll)
	col.add_theme_constant_override("separation", 5)
	_build_source(_section(col, "source"))
	_build_synthesis(_section(col, "synthesis"))
	_build_analysis(_section(col, "analysis"))

	col.add_child(HSeparator.new())
	col.add_child(View.label(tr("research_work.draft.title"), "NoteLabel"))
	draft_rows = View.column(col)
	draft_rows.name = "HpDraftRows"
	draft_rows.add_theme_constant_override("separation", 2)
	draft_estimate = View.label("", "MutedLabel", true)
	draft_estimate.name = "HpDraftEstimate"
	col.add_child(draft_estimate)
	var actions := View.row(col)
	actions.name = "HpDraftActions"
	View.button(actions, tr("research_work.draft.request"), request_draft).name = "HpDraftRequest"
	View.button(actions, tr("research_work.draft.clear"), clear_draft).name = "HpDraftClear"

	col.add_child(HSeparator.new())
	pending_line = View.label("", "NoteLabel", true)
	pending_line.name = "HpPending"
	col.add_child(pending_line)
	results = View.column(col)
	results.name = "HpResults"
	results.add_theme_constant_override("separation", 2)
	for index in NOTES.size():
		var note := View.label(tr(NOTES[index]), "MutedLabel", true)
		note.name = "HpNote_%d" % (index + 1)
		col.add_child(note)
	extrapolated_note = View.label(tr(EXTRAPOLATED_NOTE), "MutedLabel", true)
	extrapolated_note.name = "HpNoteExtrapolated"
	extrapolated_note.visible = false
	col.add_child(extrapolated_note)


func _build_source(parent: VBoxContainer) -> void:
	var wash := _operation(parent, "wash")
	_gas_choice(wash, "wash", "HpWashGas")
	wash_water_g = _value_row(wash, "salt_panel.input.water", 10.0, 20000.0, 10.0, 5000.0, "HpWashWater")
	wash_temperature = _value_row(wash, "hp_panel.input.cold", -10.0, 100.0, 1.0, 15.0, "HpWashTemperature")
	_action_button(wash, "wash", "HpWash", _queue_wash)

	var deoxidize := _operation(parent, "deoxidize")
	_gas_choice(deoxidize, "deoxidize", "HpDeoxidizeGas")
	bed_deoxidize = _value_row(deoxidize, "salt_panel.input.temperature", 0.0, 1000.0, 1.0, 300.0, "HpDeoxidizeBed")
	_action_button(deoxidize, "deoxidize", "HpDeoxidize", _queue_deoxidize)

	var burn := _operation(parent, "burn")
	gas_choices["burn"] = _dropdown(View.row(burn), "HpBurnGas")
	burn_hydrogen_mol = _value_row(burn, "hp_panel.input.amount", 0.01, 2000.0, 0.01, 34.4, "HpBurnHydrogen", _burn_gas_name)
	burn_air_mol = _value_row(burn, "hp_panel.input.amount", 0.01, 2000.0, 0.01, 12.0, "HpBurnAir", func(): return tr("sulfuric_panel.parameter_air"))
	burn_cooling = _value_row(burn, "hp_panel.input.cold", -10.0, 100.0, 1.0, 15.0, "HpBurnCooling")
	_action_button(burn, "burn", "HpBurn", _queue_burn)

	var mix := _operation(parent, "mix")
	gas_choices["mix_first"] = _dropdown(View.row(mix), "HpMixFirst")
	mix_first_mol = _value_row(mix, "hp_panel.input.amount", 0.01, 2000.0, 0.01, 5.0, "HpMixFirstMol")
	gas_choices["mix_second"] = _dropdown(View.row(mix), "HpMixSecond")
	mix_second_mol = _value_row(mix, "hp_panel.input.amount", 0.01, 2000.0, 0.01, 5.0, "HpMixSecondMol")
	_action_button(mix, "mix", "HpMix", _queue_mix)

	var dry := _operation(parent, "dry")
	_gas_choice(dry, "dry", "HpDryGas")
	dry_agent = _named_choice(dry, tr("hp_panel.input.desiccant"), "HpDryAgent")
	View.add_option(dry_agent, tr("works.item.quicklime"), "quicklime")
	View.add_option(dry_agent, tr("hp_panel.name.caustic_soda"), "caustic_soda")
	dry_agent.select(1)
	dry_agent_g = _value_row(dry, "soap_panel.weigh_amount", 1.0, 2000.0, 1.0, 200.0, "HpDryAgentGrams")
	_action_button(dry, "dry", "HpDry", _queue_dry)


func _build_synthesis(parent: VBoxContainer) -> void:
	var compress := _operation(parent, "compress")
	_gas_choice(compress, "compress", "HpCompressGas")
	outlet_atm = _value_row(compress, "hp_panel.input.outlet_pressure", 2.0, 700.0, 1.0, 100.0, "HpOutlet")
	stages = _value_row(compress, "hp_panel.input.stages", 1.0, 10.0, 1.0, 5.0, "HpStages")
	compress_cooling = _value_row(compress, "hp_panel.input.cooling_water", -10.0, 80.0, 1.0, 20.0, "HpCompressCooling")
	drive_choice = _dropdown(View.row(compress), "HpDrive")
	View.add_option(drive_choice, tr("hp_panel.drive.electric"), "electric")
	View.add_option(drive_choice, tr("hp_panel.drive.steam"), "steam")
	drive_choice.select(0)
	_action_button(compress, "compress", "HpCompress", _queue_compress)

	var synthesis := _operation(parent, "synthesis")
	gas_choices["synthesis"] = _dropdown(View.row(synthesis), "HpSynthesisGas")
	synthesis_pressure = View.label("", "NoteLabel", true)
	synthesis_pressure.name = "HpSynthesisPressure"
	synthesis.add_child(synthesis_pressure)
	catalyst_choice = _named_choice(synthesis, tr("hp_panel.input.catalyst"), "HpCatalyst")
	View.add_option(catalyst_choice, tr("hp_panel.name.fused_catalyst"), "fused")
	View.add_option(catalyst_choice, tr("hp_panel.name.reduced_catalyst"), "reduced")
	catalyst_choice.select(0)
	catalyst_g = _value_row(synthesis, "soap_panel.weigh_amount", 0.1, 500.0, 0.1, 20.0, "HpCatalystGrams")
	bed_temperature = _value_row(synthesis, "salt_panel.input.temperature", 0.0, 1000.0, 1.0, 450.0, "HpBed")
	space_velocity = _value_row(synthesis, "hp_panel.input.space_velocity", 10.0, 1000000.0, 10.0, 5000.0, "HpSpaceVelocity")
	run_minutes = _value_row(synthesis, "elec_panel.input.minutes", 1.0, 10080.0, 1.0, 180.0, "HpMinutes")
	cold_temperature = _value_row(synthesis, "hp_panel.input.cold", -100.0, 100.0, 1.0, -20.0, "HpCold")
	_action_button(synthesis, "synthesis", "HpSynthesis", _queue_synthesis)


func _build_analysis(parent: VBoxContainer) -> void:
	var titrate := _operation(parent, "titrate")
	gas_choices["titrate"] = _dropdown(View.row(titrate), "HpTitrateGas")
	titrate_sample_ml = _value_row(titrate, "hp_panel.input.sample", 10.0, 200000.0, 10.0, 3000.0, "HpTitrateSample")
	acid_ml = _value_row(titrate, "hp_panel.input.acid", 0.1, 2000.0, 0.1, 10.0, "HpAcid")
	_action_button(titrate, "titrate", "HpTitrate", _queue_titrate)

	var water := _operation(parent, "water")
	gas_choices["water"] = _dropdown(View.row(water), "HpWaterGas")
	water_sample_ml = _value_row(water, "hp_panel.input.sample", 10.0, 200000.0, 10.0, 5000.0, "HpWaterSample")
	_action_button(water, "water", "HpWater", _queue_water)

	var analyse := _operation(parent, "analyse")
	gas_choices["analyse"] = _dropdown(View.row(analyse), "HpAnalyseGas")
	_action_button(analyse, "analyse", "HpAnalyse", func(): _queue_choice("analyse", "gas", gas_choices["analyse"]))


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


static func _held_g(kg: float) -> String:
	return Bar.grouped("%.1f" % (kg * 1000.0))


static func holder_row(item: Dictionary, name: String) -> String:
	var pressure := float(item.get("pressure_atm", 0.0))
	return str(TranslationServer.translate("hp_panel.holder_row")) % [name, View.significant(pressure, 3), "%.1f" % float(item.get("temperature_c", 0.0)), Bar.grouped("%.1f" % float(item.get("litres_stp", 0.0)))]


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
	holder_items = _ordered(bench.get("holders", []))
	var items: Array = []
	for item: Dictionary in holder_items:
		item["name"] = container_name(str(item.tag), item.get("number"))
		items.append(item)
	for lot: Dictionary in _ordered(bench.get("lots", [])):
		lot["name"] = container_name(str(lot.tag), lot.get("number"), lot.get("material"))
		items.append(lot)
	if JSON.stringify(items) == JSON.stringify(source_items):
		_sync_amounts()
		_render_synthesis_pressure()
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
		var text: String = holder_row(item, str(item.name)) if item.has("litres_stp") else str(item.name)
		var name := View.label(text, "MutedLabel", true)
		name.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		line.add_child(name)
		if item.has("kg") and item.kg != null:
			var mass := View.label(_held_g(float(item.kg)) + " g", "MonoLabel")
			mass.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
			line.add_child(mass)
	var hydrogen := "hp-electrolytic-hydrogen"
	_fill(gas_choices["wash"], GAS_TAGS, AUTOS.wash, hydrogen)
	_fill(gas_choices["deoxidize"], GAS_TAGS, AUTOS.deoxidize, hydrogen)
	_fill(gas_choices["burn"], GAS_TAGS, AUTOS.burn, hydrogen)
	_fill(gas_choices["mix_first"], GAS_TAGS, AUTOS.mix, hydrogen)
	_fill(gas_choices["mix_second"], GAS_TAGS, AUTOS.mix, "hp-air")
	_fill(gas_choices["dry"], GAS_TAGS, AUTOS.dry, "auto:burnt")
	_fill(gas_choices["compress"], GAS_TAGS, AUTOS.compress, "auto:dried")
	_fill(gas_choices["synthesis"], GAS_TAGS, AUTOS.synthesis, "auto:dried")
	_fill(gas_choices["titrate"], GAS_TAGS, AUTOS.titrate, "auto:offgas")
	_fill(gas_choices["water"], GAS_TAGS, AUTOS.water, "auto:burnt")
	_fill(gas_choices["analyse"], GAS_TAGS, AUTOS.analyse, "auto:dried")
	_sync_amounts()
	_render_burn_amount()
	_render_synthesis_pressure()
	weigh_button.disabled = _is_holder(str(View.value(source_choice)) if source_choice.item_count > 0 else "")


## The pressure the tube would run at: the chosen cylinder's. 「—」 when the
## draft makes a newer gas of the chosen kind first.
func _render_synthesis_pressure() -> void:
	if synthesis_pressure == null or not gas_choices.has("synthesis"): return
	var choice: OptionButton = gas_choices["synthesis"]
	var id := str(View.value(choice)) if choice.item_count > 0 and choice.selected >= 0 else ""
	var holder := _holder(id)
	if id.begins_with("auto:"):
		var tag := id.trim_prefix("auto:")
		var made_first := draft.any(func(step: Dictionary): return _makes(step, tag))
		if not made_first:
			for item: Dictionary in holder_items:
				if str(item.tag) == tag: holder = item
	var shown := "—" if holder.is_empty() else View.significant(float(holder.pressure_atm), 3)
	synthesis_pressure.text = tr("hp_panel.input.cylinder_pressure") % shown


static func _makes(step: Dictionary, tag: String) -> bool:
	return {"dry": "dried", "compress": "pressed"}.get(str(step.kind), "") == tag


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


func _queue_observe() -> void:
	_queue_choice("observe", "target", source_choice)


func _queue_weigh() -> void:
	_queue_choice("weigh", "lot", source_choice)


func _queue_gas(kind: String, extra: Dictionary) -> void:
	var chosen := _chosen(gas_choices[kind])
	var step := {"kind": kind, "name": chosen[1], "gas": chosen[0]}
	step.merge(extra)
	_add_amount(step, kind)
	add_step(step)


func _queue_wash() -> void:
	_queue_gas("wash", {"water_kg": snappedf(wash_water_g.value, 1.0) / 1000.0, "water_c": wash_temperature.value})


func _queue_deoxidize() -> void:
	_queue_gas("deoxidize", {"bed_c": bed_deoxidize.value})


func _queue_burn() -> void:
	var hydrogen := _chosen(gas_choices["burn"])
	add_step({"kind": "burn", "name": hydrogen[1], "gas": hydrogen[0], "hydrogen_mol": snappedf(burn_hydrogen_mol.value, 0.01),
		"air_mol": snappedf(burn_air_mol.value, 0.01), "cooling_c": burn_cooling.value})


func _queue_mix() -> void:
	var first := _chosen(gas_choices["mix_first"])
	var second := _chosen(gas_choices["mix_second"])
	add_step({"kind": "mix", "first": first[0], "first_mol": snappedf(mix_first_mol.value, 0.01),
		"second": second[0], "second_mol": snappedf(mix_second_mol.value, 0.01), "names": [first[1], second[1]]})


func _queue_dry() -> void:
	_queue_gas("dry", {"agent": str(View.value(dry_agent)), "agent_g": snappedf(dry_agent_g.value, 1.0)})


func _queue_compress() -> void:
	_queue_gas("compress", {"outlet_atm": outlet_atm.value, "stages": int(stages.value), "cooling_c": compress_cooling.value, "drive": str(View.value(drive_choice))})


func _queue_synthesis() -> void:
	var cylinder := _chosen(gas_choices["synthesis"])
	add_step({"kind": "synthesis", "name": cylinder[1], "gas": cylinder[0], "catalyst": str(View.value(catalyst_choice)),
		"catalyst_g": snappedf(catalyst_g.value, 0.1), "bed_c": bed_temperature.value, "space_velocity": space_velocity.value,
		"hours": run_minutes.value / 60.0, "condenser_c": cold_temperature.value})


func _queue_titrate() -> void:
	_queue_choice("titrate", "gas", gas_choices["titrate"], {"sample_l": titrate_sample_ml.value / 1000.0, "acid_ml": snappedf(acid_ml.value, 0.1)})


func _queue_water() -> void:
	_queue_choice("water", "gas", gas_choices["water"], {"sample_l": water_sample_ml.value / 1000.0})


func add_step(step: Dictionary) -> void:
	draft.append(step)
	_estimated.erase("draft")
	_render_draft()
	_render_synthesis_pressure()
	_refresh_estimates()


func remove_step(index: int) -> void:
	if index < 0 or index >= draft.size(): return
	draft.remove_at(index)
	_estimated.erase("draft")
	_render_draft()
	_render_synthesis_pressure()
	_refresh_estimates()


func clear_draft() -> void:
	draft.clear()
	_estimated.erase("draft")
	_render_draft()
	_render_synthesis_pressure()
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
	for main: String in MAIN_STEPS:
		for step: Dictionary in steps:
			if str(step.kind) == main: return str(STEPS[main][0])
	return str(STEPS[str(steps[0].kind)][0]) if not steps.is_empty() else "hp_observe"


func request_draft() -> Dictionary:
	if draft.is_empty(): return {"ok": false}
	var steps := _draft_steps()
	var response := _request(steps, draft_action(steps), find_child("HpDraftActions", true, false))
	if response.get("ok", false):
		draft.clear()
		_render_draft()
		_render_synthesis_pressure()
	return response


static func _amount_text(step: Dictionary) -> String:
	return number_text("hp_panel.input.amount", float(step.mol)) if step.has("mol") else ""


func _step_text(step: Dictionary) -> String:
	var kind := str(step.kind)
	var parts: Array[String] = [tr(str(STEPS[kind][1])), str(step.get("name", ""))]
	parts.append(_amount_text(step))
	match kind:
		"wash":
			parts.append(number_text("salt_panel.input.water", float(step.water_kg) * 1000.0))
			parts.append(number_text("hp_panel.input.cold", float(step.water_c)))
		"deoxidize":
			parts.append(number_text("salt_panel.input.temperature", float(step.bed_c)))
		"burn":
			parts.append(number_text("hp_panel.input.amount", float(step.hydrogen_mol)))
			parts.append(tr("sulfuric_panel.parameter_air") + " " + number_text("hp_panel.input.amount", float(step.air_mol)))
			parts.append(number_text("hp_panel.input.cold", float(step.cooling_c)))
		"mix":
			var names: Array = step.get("names", ["", ""])
			parts.append(str(names[0]) + " " + number_text("hp_panel.input.amount", float(step.first_mol)))
			parts.append(str(names[1]) + " " + number_text("hp_panel.input.amount", float(step.second_mol)))
		"dry":
			parts.append(tr("works.item.quicklime" if str(step.agent) == "quicklime" else "hp_panel.name.caustic_soda"))
			parts.append(number_text("soap_panel.weigh_amount", float(step.agent_g)))
		"compress":
			parts.append(number_text("hp_panel.input.outlet_pressure", float(step.outlet_atm)))
			parts.append(number_text("hp_panel.input.stages", float(step.stages)))
			parts.append(number_text("hp_panel.input.cooling_water", float(step.cooling_c)))
			parts.append(tr("hp_panel.drive." + str(step.drive)))
		"synthesis":
			parts.append(tr("hp_panel.name.fused_catalyst" if str(step.catalyst) == "fused" else "hp_panel.name.reduced_catalyst"))
			parts.append(number_text("soap_panel.weigh_amount", float(step.catalyst_g)))
			parts.append(number_text("salt_panel.input.temperature", float(step.bed_c)))
			parts.append(number_text("hp_panel.input.space_velocity", float(step.space_velocity)))
			parts.append(number_text("elec_panel.input.minutes", float(step.hours) * 60.0))
			parts.append(number_text("hp_panel.input.cold", float(step.condenser_c)))
		"titrate":
			parts.append(number_text("hp_panel.input.sample", float(step.sample_l) * 1000.0))
			parts.append(number_text("hp_panel.input.acid", float(step.acid_ml)))
		"water":
			parts.append(number_text("hp_panel.input.sample", float(step.sample_l) * 1000.0))
	return "　".join(PackedStringArray(parts.filter(func(p: String): return not p.is_empty())))


func _render_draft() -> void:
	View.clear(draft_rows)
	for index in draft.size():
		var line := View.row(draft_rows)
		line.name = "HpDraftStep_%d" % (index + 1)
		var text := View.label(tr("research_work.draft.number") % (index + 1) + " " + _step_text(draft[index]), "MonoLabel", true)
		text.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		line.add_child(text)
		View.button(line, tr("research_work.draft.remove"), remove_step.bind(index)).name = "HpDraftRemove_%d" % (index + 1)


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
	scroll.name = "HpNotebookScroll"
	var right := View.column(scroll)
	right.add_theme_constant_override("separation", 5)
	claim = LineEdit.new()
	claim.name = "HpClaim"
	claim.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	right.add_child(claim)
	View.button(right, tr("recovery_panel.ready.button_7"), create_claim).name = "HpAddClaim"
	predicted_label = View.label("", "NoteLabel", true)
	predicted_label.name = "HpPredictedLabel"
	right.add_child(predicted_label)
	predicted = SpinBox.new()
	predicted.name = "HpPredicted"
	predicted.min_value = 0.0
	predicted.max_value = 100.0
	predicted.step = 0.1
	predicted.suffix = " %"
	predicted.value = 3.0
	predicted.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	predicted.value_changed.connect(func(_v: float): _render_prediction_label())
	right.add_child(predicted)
	right.add_child(View.label(tr("recovery_panel.ready.tolerance"), "NoteLabel", true))
	tolerance = SpinBox.new()
	tolerance.name = "HpTolerance"
	tolerance.min_value = 0.1
	tolerance.max_value = 50.0
	tolerance.step = 0.1
	tolerance.suffix = " %"
	tolerance.value = 1.0
	tolerance.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	right.add_child(tolerance)
	View.button(right, tr("recovery_panel.ready.button_8"), predict).name = "HpPredict"
	role = View.option(right, tr("recovery_panel.ready.option"))
	role.name = "HpEvidenceRole"
	for entry in [[tr("recovery_panel.ready.text_3"), "observation"], [tr("recovery_panel.ready.text_4"), "validation"], [tr("recovery_panel.ready.text_5"), "reproduction"]]:
		View.add_option(role, entry[0], entry[1])
	View.button(right, tr("recovery_panel.ready.button_9"), link_evidence).name = "HpEvidence"
	study_line = View.label("", "NoteLabel", true)
	study_line.name = "HpStage"
	right.add_child(study_line)
	study_limits = StudyColumn.limits_label(right, "HpLimits")
	right.add_child(HSeparator.new())
	records = View.column(right)
	records.name = "HpRecords"
	records.add_theme_constant_override("separation", 6)
	_render_prediction_label()


func _render_prediction_label() -> void:
	if predicted_label == null or predicted == null: return
	predicted_label.text = tr("hp_panel.predict_ammonia") % ("%.1f" % predicted.value)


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
	var statement := SavedText.hp_prediction_ammonia(predicted.value)
	var expected := View.quantity(predicted.value / 100.0, "Fraction", 0, tolerance.value / 100.0)
	return _notebook_result(NotebookWorkspace.notebook.register_prediction(int(item.id), {
		"id": NotebookWorkspace.next_id(predictions), "statement": statement, "expected": {"Measurement": expected}}))


## A record of this bench: one of its operations (their keys start "Hp").
static func record_is_high_pressure(record: Dictionary) -> bool:
	for step: Dictionary in record.get("steps", []):
		var operation: Variant = step.get("operation")
		if operation is Dictionary and not operation.is_empty() and str(operation.keys()[0]).begins_with("Hp"):
			return true
	return false


static func _measurement_index(step: Dictionary, instrument: String) -> int:
	var measured: Array = step.report.get("measurements", [])
	for index in measured.size():
		if str(measured[index].get("instrument", "")) == instrument: return index
	return -1


## The newest record's titrated ammonia, else its gas analysis's hydrogen.
func evidence_source() -> Dictionary:
	if NotebookWorkspace.notebook == null: return {}
	var wanted := [
		["HpTitrateAmmonia", "hp-ammonia-fraction", SavedText.HP_TITRATE],
		["HpAnalyseGas", "hp-hydrogen-fraction", SavedText.HP_ANALYSE],
	]
	var listed: Array = NotebookWorkspace.notebook.get_state().get("records", [])
	for index in range(listed.size() - 1, -1, -1):
		var record: Dictionary = listed[index]
		if not record_is_high_pressure(record): continue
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


func _own_records() -> Array:
	if NotebookWorkspace.notebook == null: return []
	return NotebookWorkspace.notebook.get_state().get("records", []).filter(record_is_high_pressure)


func _render_records() -> void:
	View.clear(records)
	var notebook: RefCounted = NotebookWorkspace.notebook
	if notebook == null: return
	var dates := _record_dates()
	var shown := 0
	var listed: Array = notebook.get_state().get("records", [])
	for index in range(listed.size() - 1, -1, -1):
		var record: Dictionary = listed[index]
		if not record_is_high_pressure(record): continue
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
				var line := reading_line(reading, reading.get("vessel", ""), null)
				box.add_child(View.label(line, "MonoLabel", true))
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


## One reading as shown: 「<place or container>　<instrument> value unit」, a
## meter's own sentence, or a value worked out from readings.
static func reading_line(reading: Dictionary, at: String, container: Variant) -> String:
	var elec: GDScript = load("res://scripts/elec_panel.gd")
	var instrument := str(reading.get("instrument", ""))
	var head := place_name(at)
	if head.is_empty() and container is Dictionary:
		head = container_name(str(container.get("tag", "")), container.get("number"))
	if head.is_empty(): head = id_name(at)
	var text := ""
	if DERIVED.has(instrument):
		text = str(TranslationServer.translate(DERIVED[instrument])) % elec._measure_text(reading, 100.0, 2)
	else:
		match instrument:
			"hp-electricity-meter":
				return str(TranslationServer.translate("hp_panel.reading.electricity")) % elec._measure_text(reading, 1.0, 3)
			"hp-steam-meter":
				return str(TranslationServer.translate("hp_panel.reading.steam")) % elec._measure_text(reading, 1.0, 2)
			"hp-balance":
				text = str(TranslationServer.translate("elec_panel.reading.balance")) % elec._measure_text(reading, 1000.0, 2)
			"hp-analytical-balance":
				text = str(TranslationServer.translate("elec_panel.reading.balance")) % elec._measure_text(reading, 1000.0, 4)
			"hp-thermometer":
				text = str(TranslationServer.translate("salt_panel.obs.temperature")) % elec._temp_text(reading)
			"hp-burette":
				text = str(TranslationServer.translate("soap_panel.reading.burette")) % elec._measure_text(reading, 1.0e6, 2)
			"hp-gas-meter":
				text = str(TranslationServer.translate("hp_panel.instrument.gas_meter")) + " " + elec._measure_text(reading, 1000.0, 3) + " L"
			_:
				text = View.quantity_text(reading)
	return text if head.is_empty() else head + "　" + text


func _render_entry(group: Control, entry: Dictionary, prefix: String) -> void:
	var kind := str(entry.get("kind", ""))
	if STEPS.has(kind):
		_line(group, tr(STEPS[kind][1]), "MutedLabel", prefix + "Op")
	if entry.get("pressure_atm") != null:
		_line(group, tr("hp_panel.input.cylinder_pressure") % View.significant(float(entry.pressure_atm), 3), "NoteLabel", prefix + "Pressure")
	var number := 0
	for reading: Dictionary in entry.get("readings", []):
		number += 1
		var instrument := str(reading.get("instrument", ""))
		_line(group, reading_line(reading, str(reading.get("at", "")), reading.get("container")), "MonoLabel", "%sReading_%d_%s" % [prefix, number, instrument.replace("-", "_")])
	var seen := str(entry.get("seen", "")) if entry.get("seen") != null else ""
	if SEEN.has(seen):
		var target: Variant = entry.get("target")
		var name := container_name(str(target.tag), target.get("number")) if target is Dictionary else ""
		_line(group, name + "　" + tr(SEEN[seen]), "NoteLabel", prefix + "Seen")


## 「%s（第 %d 日）」 with the day the work's record was completed.
func _batch_heading(batch: Dictionary, own: Array, dates: Dictionary) -> String:
	var action := str(batch.get("action", ""))
	var work_name := tr("research_work.job.panel_name") % [tr("hp_panel.title"), SavedText.action_name(action)]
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
	var extrapolated := false
	var batches: Array = bench.get("batches", [])
	if not batches.is_empty():
		var own := _own_records()
		var dates := _record_dates()
		for index in mini(SHOWN_BATCHES, batches.size()):
			if index > 0: results.add_child(HSeparator.new())
			var group := View.column(results)
			group.name = "HpBatch_%d" % index
			group.add_theme_constant_override("separation", 2)
			_line(group, _batch_heading(batches[index], own, dates), "NoteLabel", "HpBatchHeading_%d" % index)
			var number := 0
			for entry: Dictionary in batches[index].get("entries", []):
				number += 1
				if bool(entry.get("extrapolated", false)): extrapolated = true
				_render_entry(group, entry, "Hp%d_%d_" % [index, number])
	extrapolated_note.visible = extrapolated
