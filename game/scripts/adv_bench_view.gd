extends VBoxContainer
## ADV1S: one tab of the field-j benches (鉛蓄電池・乾電池・ニッケル・鉄電池 on
## the electricity screen; 写真・ケイ素・ニッケル・銅の酸化物 on the chemistry
## screen).
## Three columns — materials (left); operations, the draft and the results
## (centre); the research notebook (right). The native AdvBenchSession owns the
## bench; this script renders its state and drafts. The nickel furnace and the
## nickel-iron cell are two tabs of one bench (key "nickel").

const View = preload("res://scripts/research_notebook.gd")
const StudyColumn = preload("res://scripts/study_column.gd")
const Work = preload("res://scripts/research_panel_work.gd")
const SavedText = preload("res://scripts/saved_text.gd")
const Metallurgy = preload("res://scripts/metallurgy_panel.gd")
const Words = preload("res://scripts/adv_text.gd")
const Bar = preload("res://scripts/sandbox_bar.gd")

const KEEP := ["AdvSamplesScroll", "AdvOperationsScroll", "AdvNotebookScroll"]
const HOME_REGION := 1
const SHOWN_BATCHES := 3
## Tab -> [research panel key, tab name key, description key].
const TABS := {
	"lead-acid": ["lead-acid", "adv_panel.tab.lead_acid", "adv_panel.description.lead_acid"],
	"dry-cell": ["dry-cell", "adv_panel.tab.dry_cell", "adv_panel.description.dry_cell"],
	"nickel-iron": ["nickel", "adv_panel.tab.nickel_iron", "adv_panel.description.nickel_iron"],
	"photo": ["photo", "adv_panel.tab.photo", "adv_panel.description.photo"],
	"silicon": ["silicon", "adv_panel.tab.silicon", "adv_panel.description.silicon"],
	"nickel": ["nickel", "adv_panel.tab.nickel", "adv_panel.description.nickel"],
	"cuprous": ["cuprous", "adv_panel.tab.cuprous", "adv_panel.description.cuprous"],
	"provisions": ["provisions", "adv_panel.tab.provisions", "adv_panel.description.provisions"],
}
## Prefix of each bench's container IDs (adv_session.rs).
const PREFIXES := {"lead-acid": "la", "dry-cell": "lc", "nickel": "ni", "photo": "ph", "silicon": "si", "cuprous": "cx", "provisions": "pv"}
## FIX5: the benches a lot can be carried to (research panel keys).
const DESTINATIONS := ["lead-acid", "dry-cell", "nickel", "photo", "silicon", "cuprous", "provisions"]
## The record methods each bench writes (besides the work's own name).
const METHODS := {
	"lead-acid": [SavedText.ACCUMULATOR_CHARGE, SavedText.ACCUMULATOR_DISCHARGE, SavedText.ACCUMULATOR_ACID_ASSAY, SavedText.ACCUMULATOR_HYDROMETER],
	"dry-cell": [SavedText.DRY_CELL_DISCHARGE, SavedText.DRY_CELL_REST, SavedText.DRY_CELL_ORE_ASSAY],
	"nickel": [SavedText.NICKEL_ROAST, SavedText.NICKEL_SMELT, SavedText.NICKEL_REFINE, SavedText.NICKEL_DEAD_ROAST, SavedText.NICKEL_REDUCE,
		SavedText.NICKEL_HYDROXIDE, SavedText.NICKEL_IRON_CHARGE, SavedText.NICKEL_IRON_DISCHARGE, SavedText.NICKEL_ASSAY],
	"photo": [SavedText.PHOTO_COAT, SavedText.PHOTO_EXPOSE, SavedText.PHOTO_DEVELOP, SavedText.PHOTO_FIX, SavedText.PHOTO_DENSITY,
		SavedText.SILVER_MIRROR, SavedText.SILVER_RECOVERY, SavedText.BROMINE_STRIP, SavedText.POTASSIUM_BROMIDE, SavedText.BROMIDE_ASSAY,
		SavedText.EMULSION_MAKE, SavedText.EMULSION_RIPEN, SavedText.EMULSION_WASH, SavedText.DRY_PLATE_COAT],
	"silicon": [SavedText.SILICON_FURNACE, SavedText.SILICON_ASSAY, SavedText.SILICON_CHLORINATION, SavedText.SILICON_RECTIFICATION, SavedText.SILICON_ANALYSIS],
	"cuprous": [SavedText.COPPER_PLATE_OXIDATION, SavedText.COPPER_PLATE_POLISH, SavedText.COPPER_SUGAR_REDUCTION, SavedText.COPPER_FILTRATION,
		SavedText.COPPER_TUBE_TEST, SavedText.COPPER_HYDROGEN_ASSAY],
	"provisions": [SavedText.GLUE_STOCK_PREPARATION, SavedText.BONE_LEACHING, SavedText.GLUE_BOILING, SavedText.GLUE_FINISHING,
		SavedText.STARCH_WASHING, SavedText.FOOD_CURING, SavedText.PROVISION_TEST],
}
const REFUSALS := {
	"short": "elec_panel.refusal.short",
	"occupied": "elec_panel.refusal.occupied_or_collector",
	"current_limit": "elec_panel.refusal.current_limit",
	"silver_oxalate": "adv_panel.refusal.silver_oxalate",
	"bromide_bath": "adv_panel.refusal.bromide_bath",
	"wrong_bath": "elec_panel.refusal.invalid_electrolyte",
	"invalid_setting": "elec_panel.refusal.invalid_setting",
	"no_cell": "elec_panel.refusal.invalid_circuit",
	"unsupported": "adv_panel.refusal.unsupported",
	"not_reported": "metallurgy_panel.refusal.not_reported",
	"already_received": "metallurgy_panel.refusal.already_received",
	"at_station": "adv_panel.refusal.at_station",
	"in_transit": "adv_panel.refusal.in_transit",
	"not_at_station": "adv_panel.refusal.not_at_station",
	"water": "metallurgy_panel.refusal.water",
	"nickel_roast_temperature": "adv_panel.refusal.roast_temperature",
	"nickel_over_roasted": "adv_panel.refusal.over_roasted",
	"nickel_no_matte": "adv_panel.refusal.no_matte",
	"nickel_matte_grade": "adv_panel.refusal.matte_grade",
	"nickel_slag_range": "adv_panel.refusal.slag_range",
	"nickel_charge_element": "adv_panel.refusal.charge_element",
	"nickel_refine_grade": "adv_panel.refusal.refine_grade",
	"nickel_nothing_to_refine": "adv_panel.refusal.nothing_to_refine",
	"nickel_dead_roast_temperature": "adv_panel.refusal.dead_roast_temperature",
	"nickel_reduction_temperature": "adv_panel.refusal.reduction_temperature",
	"nickel_reduction_time": "adv_panel.refusal.reduction_time",
	"copper_temperature": "metallurgy_panel.refusal.temperature_range",
	"copper_time": "soap_panel.refusal.time",
	"copper_no_oxide": "adv_panel.refusal.copper_no_oxide",
	"copper_nothing_to_filter": "adv_panel.refusal.copper_nothing_to_filter",
	# FERM3S.
	"pv_wrong_material": "ferm2_panel.refusal.wrong_material",
	"pv_acid_out_of_range": "adv_panel.refusal.pv_acid_out_of_range",
	"pv_already_dry": "adv_panel.refusal.pv_already_dry",
	"pv_already_that_strong": "adv_panel.refusal.pv_already_that_strong",
	"pv_charge_out_of_range": "adv_panel.refusal.pv_charge_out_of_range",
	"pv_days_out_of_range": "adv_panel.refusal.pv_days_out_of_range",
	"pv_empty_lot": "adv_panel.refusal.pv_empty_lot",
	"pv_fineness_out_of_range": "adv_panel.refusal.pv_fineness_out_of_range",
	"pv_hours_out_of_range": "adv_panel.refusal.pv_hours_out_of_range",
	"pv_jelly_melts": "adv_panel.refusal.pv_jelly_melts",
	"pv_meat_is_salted": "adv_panel.refusal.pv_meat_is_salted",
	"pv_no_collagen": "adv_panel.refusal.pv_no_collagen",
	"pv_no_gelatin": "adv_panel.refusal.pv_no_gelatin",
	"pv_no_phosphate": "adv_panel.refusal.pv_no_phosphate",
	"pv_no_preservative": "adv_panel.refusal.pv_no_preservative",
	"pv_no_starch": "adv_panel.refusal.pv_no_starch",
	"pv_no_water": "adv_panel.refusal.pv_no_water",
	"pv_not_enough_reagent": "adv_panel.refusal.pv_not_enough_reagent",
	"pv_not_enough_water": "adv_panel.refusal.pv_not_enough_water",
	"pv_not_water": "adv_panel.refusal.pv_not_water",
	"pv_solids_out_of_range": "adv_panel.refusal.pv_solids_out_of_range",
	"pv_spoiled": "adv_panel.refusal.pv_spoiled",
	"pv_starch_pastes": "adv_panel.refusal.pv_starch_pastes",
	"pv_temperature_out_of_range": "adv_panel.refusal.pv_temperature_out_of_range",
	"pv_thickness_out_of_range": "adv_panel.refusal.pv_thickness_out_of_range",
	"pv_washings_out_of_range": "adv_panel.refusal.pv_washings_out_of_range",
	"pv_will_not_set": "adv_panel.refusal.pv_will_not_set",
	"pv_below_plate_standard": "adv_panel.refusal.pv_below_plate_standard",
	"pv_same_lot": "adv_panel.refusal.pv_same_lot",
}

## A dropdown's entry for the newest sheet, plate or emulsion.
const NEWEST := {"paper": "adv_panel.name.paper", "glass": "adv_panel.name.glass_plate",
	"dry-plate": "adv_panel.name.dry_plate", "emulsion": "adv_panel.name.emulsion"}

## Set before the node enters the tree.
var tab := "lead-acid"
var key := ""
var session: RefCounted
var status: Label
var source_choice: OptionButton
var destination_choice: OptionButton
var transfer_button: Button
var container_list: VBoxContainer
var warehouse_choice: OptionButton
var warehouse_grams: SpinBox
var survey_choice: OptionButton
## RES2: samples taken in the other regions (value: {region, id, place}).
var remote_choice: OptionButton
var remote_receive_button: Button
var remote_ship_button: Button
var draft: Array = []
var draft_rows: VBoxContainer
var draft_estimate: Label
var pending_line: Label
var results: VBoxContainer
var curve_box: VBoxContainer
var records: VBoxContainer
var study_column: RefCounted

var _operations_scroll: ScrollContainer
## [dropdown, fixed entries, made tags, grams spin or null]
var _lot_choices: Array = []
## [dropdown, cell kinds]
var _cell_choices: Array = []
var _bench_lots: Array = []
var _working := false
var _preparing: Label
var _shown_results := ""
var _estimated := {}
var _estimating := {}
var _day := 0
var _pending_text := ""


static func refusal_text(response: Dictionary) -> String:
	var error: Dictionary = response.get("error", {})
	var code := str(error.get("code", ""))
	if str(error.get("kind", "")) in ["adv_bench", "sample"] and REFUSALS.has(code):
		var text := str(TranslationServer.translate(REFUSALS[code]))
		if error.has("low_c"):
			var window := [int(error.low_c), int(error.high_c)]
			return text % (window if text.contains("%d") else [str(window[0]), str(window[1])])
		return text
	return Work.ResearchJobs.refusal_text(response)


func _ready() -> void:
	key = str(TABS[tab][0])
	session = NotebookWorkspace.ensure_adv(key)
	session.open_bench()
	add_theme_constant_override("separation", 8)
	var body := View.row(self)
	body.size_flags_vertical = Control.SIZE_EXPAND_FILL
	body.add_theme_constant_override("separation", 10)
	_build_samples(body)
	_build_operations(body)
	_build_notebook(body)
	status = View.label("", "DangerLabel", true)
	status.name = "AdvStatus"
	add_child(status)
	refresh()


# --- small controls -----------------------------------------------------------

func _dropdown(parent: Control, node_name: String) -> OptionButton:
	var control := OptionButton.new()
	control.name = node_name
	control.fit_to_longest_item = false
	control.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	control.clip_text = true
	control.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	control.custom_minimum_size = Vector2(100, 24)
	control.item_selected.connect(func(_i: int):
		control.tooltip_text = control.get_item_text(control.selected) if control.selected >= 0 else "")
	parent.add_child(control)
	return control


func _spin(parent: Control, node_name: String, minimum: float, maximum: float, step: float, initial: float) -> SpinBox:
	var control := SpinBox.new()
	control.name = node_name
	control.min_value = minimum
	control.max_value = maximum
	control.step = step
	control.value = initial
	control.custom_minimum_size = Vector2(96, 26)
	parent.add_child(control)
	return control


func _number(text_key: String, value: float) -> String:
	var template := tr(text_key)
	return template % (int(round(value)) if template.contains("%d") else Metallurgy._number_text(value))


## A line whose label is the catalog text filled with the spin box's value.
func _value_row(parent: Control, text_key: String, minimum: float, maximum: float, step: float, initial: float, node_name: String) -> SpinBox:
	var line := View.row(parent)
	line.add_theme_constant_override("separation", 6)
	var text := View.label("", "NoteLabel", true)
	text.name = node_name + "Label"
	text.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	line.add_child(text)
	var control := _spin(line, node_name, minimum, maximum, step, initial)
	var render := func(v: float): text.text = _number(text_key, v)
	control.value_changed.connect(render)
	render.call(initial)
	return control


## A material and how much of it: [dropdown, spin]. `fixed` are stock IDs or
## `auto:<tag>`; `made` the tags of bench lots also offered.
func _lot_row(parent: Control, node_name: String, fixed: Array, made: Array, grams: float, maximum: float = 5000.0) -> Array:
	var line := View.row(parent)
	line.add_theme_constant_override("separation", 6)
	var choice := _dropdown(line, node_name)
	var label := View.label("", "NoteLabel")
	label.name = node_name + "GramsLabel"
	line.add_child(label)
	var spin := _spin(line, node_name + "Grams", 0.0, maximum, 0.1, grams)
	var render := func(v: float): label.text = _number("soap_panel.weigh_amount", v)
	spin.value_changed.connect(render)
	render.call(grams)
	_lot_choices.append([choice, fixed, made])
	# A lot already on the bench is offered whole.
	choice.item_selected.connect(func(_i: int):
		for lot: Dictionary in _bench_lots:
			if str(lot.id) == str(View.value(choice)) and not Words.STOCKS.has(str(lot.id)):
				spin.value = floorf(float(lot.kg) * 10000.0) / 10.0)
	return [choice, spin]


## A material with no amount asked (the whole of it is used).
func _lot_only(parent: Control, node_name: String, fixed: Array, made: Array) -> OptionButton:
	var choice := _dropdown(View.row(parent), node_name)
	_lot_choices.append([choice, fixed, made])
	return choice


func _cell_choice(parent: Control, node_name: String, kinds: Array) -> OptionButton:
	var choice := _dropdown(View.row(parent), node_name)
	_cell_choices.append([choice, kinds])
	return choice


func _named_choice(parent: Control, heading_key: String, node_name: String, options: Array) -> OptionButton:
	var line := View.row(parent)
	line.add_theme_constant_override("separation", 6)
	if not heading_key.is_empty():
		line.add_child(View.label(tr(heading_key), "NoteLabel"))
	var choice := _dropdown(line, node_name)
	for option: Array in options:
		View.add_option(choice, tr(option[1]), option[0])
	choice.select(0)
	return choice


func _section(parent: Control, heading: String, node_name: String) -> VBoxContainer:
	parent.add_child(HSeparator.new())
	var box := View.column(parent)
	box.name = node_name
	box.add_theme_constant_override("separation", 5)
	if not heading.is_empty():
		box.add_child(View.label(tr(heading), "SectionTitle"))
	return box


func _note(parent: Control, text_key: String, node_name: String, variation: String = "MutedLabel") -> Label:
	var label := View.label(tr(text_key), variation, true)
	label.name = node_name
	parent.add_child(label)
	return label


func _button(parent: Control, action: String, queue: Callable) -> Button:
	var button := View.button(parent, SavedText.action_name(action), queue)
	button.name = "Adv_" + action
	return button


## [id, name] chosen in a material or cell dropdown.
func _chosen(control: OptionButton) -> Array:
	if control.item_count == 0 or control.selected < 0: return ["", ""]
	var id := str(View.value(control))
	for lot: Dictionary in _bench_lots:
		if str(lot.id) == id: return [id, Words.lot_name(lot)]
	return [id, control.get_item_text(control.selected)]


# --- columns ------------------------------------------------------------------

func _build_samples(parent: Control) -> void:
	var frame := View.panel(parent, tr("ceramics_panel.column.samples"), 320)
	var scroll := View.scrollbox(frame)
	scroll.name = "AdvSamplesScroll"
	var left := View.column(scroll)
	left.add_theme_constant_override("separation", 5)
	var row := View.row(left)
	row.add_theme_constant_override("separation", 4)
	source_choice = _dropdown(row, "AdvSources")
	View.button(row, tr("ceramics_panel.observe"), func(): _queue("observe", {"target": _chosen(source_choice)[0]}, [_chosen(source_choice)[1]])).name = "AdvObserveLot"
	var move := View.row(left)
	move.add_theme_constant_override("separation", 4)
	move.add_child(View.label(tr("adv_panel.transfer.destination"), "NoteLabel"))
	destination_choice = _dropdown(move, "AdvDestination")
	for panel: String in DESTINATIONS:
		if panel != key: View.add_option(destination_choice, tr(str(TABS[panel][1])), panel)
	destination_choice.select(0)
	transfer_button = View.button(left, tr("adv_panel.transfer.button"), transfer)
	transfer_button.name = "AdvTransfer"
	source_choice.item_selected.connect(func(_index: int): _enable_transfer())
	if key in ["dry-cell", "nickel"]:
		left.add_child(HSeparator.new())
		warehouse_choice = _dropdown(View.row(left), "AdvWarehouse")
		warehouse_grams = _value_row(left, "soap_panel.weigh_amount", 1.0, 100000.0, 1.0, 1000.0, "AdvWarehouseGrams")
		View.button(left, tr("adv_panel.receive.warehouse"), receive_warehouse).name = "AdvReceiveWarehouse"
		survey_choice = _dropdown(View.row(left), "AdvSurvey")
		View.button(left, tr("adv_panel.receive.survey"), receive_survey).name = "AdvReceiveSurvey"
		remote_choice = _dropdown(View.row(left), "AdvRemoteSurvey")
		remote_choice.item_selected.connect(func(_i: int): _enable_remote())
		remote_ship_button = View.button(left, tr("adv_panel.remote.ship"), ship_remote)
		remote_ship_button.name = "AdvShipRemote"
		remote_receive_button = View.button(left, tr("adv_panel.receive.remote"), receive_remote)
		remote_receive_button.name = "AdvReceiveRemote"
		_note(left, "adv_panel.receive.note", "AdvReceiveNote")
	left.add_child(HSeparator.new())
	container_list = View.column(left)
	container_list.name = "AdvContainers"
	container_list.add_theme_constant_override("separation", 1)


func _build_operations(parent: Control) -> void:
	var frame := View.panel(parent, tr("metallurgy_panel.column.operations"), 520)
	frame.get_parent().size_flags_horizontal = Control.SIZE_EXPAND_FILL
	if tab == "photo":
		# The danger stays in sight whatever the column scrolls to.
		_note(frame, "adv_panel.warning.ammoniacal_silver", "AdvAmmoniacalWarning", "DangerLabel")
	_operations_scroll = View.scrollbox(frame)
	_operations_scroll.name = "AdvOperationsScroll"
	var col := View.column(_operations_scroll)
	col.add_theme_constant_override("separation", 5)
	_note(col, str(TABS[tab][2]), "AdvDescription", "NoteLabel")
	match tab:
		"lead-acid": _build_lead_acid(col)
		"dry-cell": _build_dry_cell(col)
		"nickel": _build_nickel(col)
		"nickel-iron": _build_nickel_iron(col)
		"photo": _build_photo(col)
		"silicon": _build_silicon(col)
		"cuprous": _build_cuprous(col)
		"provisions": _build_provisions(col)

	col.add_child(HSeparator.new())
	col.add_child(View.label(tr("research_work.draft.title"), "NoteLabel"))
	draft_rows = View.column(col)
	draft_rows.name = "AdvDraftRows"
	draft_rows.add_theme_constant_override("separation", 2)
	draft_estimate = View.label("", "MutedLabel", true)
	draft_estimate.name = "AdvDraftEstimate"
	col.add_child(draft_estimate)
	var actions := View.row(col)
	actions.name = "AdvDraftActions"
	View.button(actions, tr("research_work.draft.request"), request_draft).name = "AdvDraftRequest"
	View.button(actions, tr("research_work.draft.clear"), clear_draft).name = "AdvDraftClear"

	col.add_child(HSeparator.new())
	pending_line = View.label("", "NoteLabel", true)
	pending_line.name = "AdvPending"
	col.add_child(pending_line)
	results = View.column(col)
	results.name = "AdvResults"
	results.add_theme_constant_override("separation", 2)
	match tab:
		"dry-cell": _note(col, "adv_panel.note.recovery_rate", "AdvNote")
		"nickel-iron": _note(col, "adv_panel.note.nickel_emf", "AdvNote")
		"cuprous": _note(col, "adv_panel.note.cuprous", "AdvNote")


func _look_row(parent: Control, cell: bool = true) -> HBoxContainer:
	var row := View.row(parent)
	row.add_theme_constant_override("separation", 6)
	if cell:
		View.button(row, tr("ceramics_panel.observe"), func(): _queue("observe", {"target": "auto:cell"}, [tr(str(TABS[tab][1]))])).name = "AdvObserveCell"
		View.button(row, tr("elec_panel.disassemble"), func(): _queue("disassemble", {"cell": "auto:cell"}, [])).name = "AdvDisassemble"
	return row


## 「充電する」「放電する」 with their settings.
func _run_inputs(box: Control, kind: String, current: float, maximum_a: float, hours: float, voltage: float, voltage_key: String) -> void:
	var amps := _value_row(box, "salt_panel.input.current", 0.01, maximum_a, 0.01, current, "AdvCurrent")
	var time := _value_row(box, "salt_panel.input.hours", 0.1, 200.0, 0.1, hours, "AdvHours")
	var temperature := _value_row(box, "salt_panel.input.temperature", 0, 60, 1, 25, "AdvTemperature")
	var limit := _value_row(box, "adv_panel.input.cutoff", 0.0, 4.0, 0.01, voltage, "AdvCutoff")
	var row := View.row(box)
	row.add_theme_constant_override("separation", 6)
	for charge: bool in [true, false]:
		var action := "adv_charge" if charge else "adv_discharge"
		_button(row, action, func():
			var step := {"charge": charge, "current_a": snappedf(amps.value, 0.01), "hours": snappedf(time.value, 0.1), "temperature_c": temperature.value}
			step[voltage_key] = snappedf(limit.value, 0.01)
			_queue(kind, step, [_number("salt_panel.input.current", amps.value), _number("salt_panel.input.hours", time.value), _number("salt_panel.input.temperature", temperature.value)], action))


func _build_lead_acid(col: Control) -> void:
	var acid := _section(col, "", "AdvAcidSection")
	var gravity := _value_row(acid, "adv_panel.input.gravity", 1.05, 1.35, 0.01, 1.25, "AdvGravity")
	var total := _value_row(acid, "soap_panel.weigh_amount", 10.0, 3000.0, 1.0, 900.0, "AdvAcidGrams")
	_button(acid, "la_acid", func(): _queue("la_acid", {"specific_gravity": snappedf(gravity.value, 0.01), "grams": total.value},
		[_number("adv_panel.input.gravity", gravity.value), _number("soap_panel.weigh_amount", total.value)]))

	var paste := _section(col, "", "AdvPasteSection")
	var grid := _lot_row(paste, "AdvGrid", ["la-lead-sheet"], [], 200.0)
	var litharge := _lot_row(paste, "AdvLitharge", ["la-litharge"], [], 100.0)
	_button(paste, "la_paste", func(): _queue("la_paste",
		{"grid": _chosen(grid[0])[0], "grid_grams": grid[1].value, "litharge": _chosen(litharge[0])[0], "litharge_grams": litharge[1].value},
		[_chosen(grid[0])[1], _chosen(litharge[0])[1]]))

	var assemble := _section(col, "", "AdvAssembleSection")
	assemble.add_child(View.label(tr("elec_panel.obs.cathode"), "NoteLabel"))
	var negative := _lot_row(assemble, "AdvNegative", ["auto:plate", "la-lead-sheet"], ["plate", "negative"], 300.0)
	assemble.add_child(View.label(tr("elec_panel.obs.anode"), "NoteLabel"))
	var positive := _lot_row(assemble, "AdvPositive", ["auto:plate", "la-lead-sheet"], ["plate", "positive"], 300.0)
	var liquid := _lot_row(assemble, "AdvAcid", ["auto:acid"], ["acid"], 600.0)
	var gap := _value_row(assemble, "adv_panel.input.gap", 2.0, 20.0, 0.5, 8.0, "AdvGap")
	_button(assemble, "adv_assemble", func(): _queue("la_assemble",
		{"negative": _chosen(negative[0])[0], "negative_grams": negative[1].value, "positive": _chosen(positive[0])[0], "positive_grams": positive[1].value,
			"acid": _chosen(liquid[0])[0], "acid_grams": liquid[1].value, "gap_mm": gap.value},
		[_chosen(negative[0])[1], _chosen(positive[0])[1], _chosen(liquid[0])[1]], "adv_assemble"))

	var run := _section(col, "", "AdvRunSection")
	_run_inputs(run, "la_run", 2.0, 10.0, 20.0, 0.0, "cutoff_v")
	_look_row(run)

	var test := _section(col, "", "AdvTestSection")
	var target := _dropdown(View.row(test), "AdvHydrometerTarget")
	_lot_choices.append([target, ["auto:cell", "auto:acid"], ["acid"]])
	_button(test, "la_hydrometer", func(): _queue("la_hydrometer", {"target": _chosen(target)[0]}, [_chosen(target)[1]]))
	_note(test, "adv_panel.note.hydrometer", "AdvHydrometerNote")
	var titrate := _lot_row(test, "AdvTitrate", ["auto:acid"], ["acid"], 5.0)
	_button(test, "la_titrate", func(): _queue("la_titrate", {"lot": _chosen(titrate[0])[0], "grams": titrate[1].value}, [_chosen(titrate[0])[1]]))


func _build_dry_cell(col: Control) -> void:
	var liquid := _section(col, "", "AdvLiquidSection")
	var parts: Array = []
	for entry: Array in [["lc-water", 200.0], ["lc-sal-ammoniac", 50.0], ["lc-zinc-chloride", 20.0]]:
		parts.append(_lot_row(liquid, "AdvPart%d" % parts.size(), [entry[0]], [], entry[1]))
	_button(liquid, "dc_liquid", func(): _queue("dc_liquid", {"parts": _parts(parts)}, _part_names(parts)))

	var assemble := _section(col, "", "AdvAssembleSection")
	var zinc := _lot_row(assemble, "AdvZinc", ["lc-zinc"], ["can"], 100.0)
	var ore := _lot_row(assemble, "AdvOre", ["lc-ore", "lc-ore-ferruginous"], ["received", "field", "usedmix"], 400.0)
	var carbon := _lot_row(assemble, "AdvCarbon", ["lc-carbon"], [], 80.0)
	var electrolyte := _lot_row(assemble, "AdvElectrolyte", ["auto:liquid"], ["liquid", "paste"], 250.0)
	_button(assemble, "adv_assemble", func(): _queue("dc_assemble",
		{"zinc": _chosen(zinc[0])[0], "zinc_grams": zinc[1].value, "ore": _chosen(ore[0])[0], "ore_grams": ore[1].value,
			"carbon": _chosen(carbon[0])[0], "carbon_grams": carbon[1].value, "liquid": _chosen(electrolyte[0])[0], "liquid_grams": electrolyte[1].value},
		[_chosen(ore[0])[1], _chosen(electrolyte[0])[1]], "adv_assemble"))

	var run := _section(col, "", "AdvRunSection")
	var load := _value_row(run, "elec_panel.input.resistance", 0.01, 10000.0, 0.01, 10.0, "AdvLoad")
	var hours := _value_row(run, "salt_panel.input.hours", 0.1, 200.0, 0.1, 2.0, "AdvHours")
	var temperature := _value_row(run, "salt_panel.input.temperature", 0, 45, 1, 20, "AdvTemperature")
	var cutoff := _value_row(run, "adv_panel.input.cutoff", 0.0, 2.0, 0.01, 0.0, "AdvCutoff")
	_button(run, "adv_discharge", func(): _queue("dc_run",
		{"load_ohm": snappedf(load.value, 0.01), "hours": snappedf(hours.value, 0.1), "temperature_c": temperature.value, "cutoff_v": snappedf(cutoff.value, 0.01)},
		[_number("elec_panel.input.resistance", load.value), _number("salt_panel.input.hours", hours.value)], "adv_discharge"))
	var rest := _value_row(run, "adv_panel.input.rest_hours", 0.1, 200.0, 0.1, 12.0, "AdvRestHours")
	_button(run, "dc_rest", func(): _queue("dc_rest", {"hours": snappedf(rest.value, 0.1), "temperature_c": temperature.value},
		[_number("adv_panel.input.rest_hours", rest.value)]))
	_look_row(run)

	var test := _section(col, "", "AdvTestSection")
	var sample := _lot_row(test, "AdvAssay", ["lc-ore", "lc-ore-ferruginous"], ["received", "field", "usedmix"], 5.0, 50.0)
	_button(test, "dc_assay", func(): _queue("dc_assay", {"lot": _chosen(sample[0])[0], "grams": sample[1].value}, [_chosen(sample[0])[1]]))


func _parts(rows: Array) -> Array:
	var parts: Array = []
	for row: Array in rows:
		var id := str(_chosen(row[0])[0])
		if not id.is_empty() and row[1].value > 0.0: parts.append([id, row[1].value])
	return parts


func _part_names(rows: Array) -> Array:
	var names: Array = []
	for row: Array in rows:
		if not str(_chosen(row[0])[0]).is_empty() and row[1].value > 0.0:
			names.append(str(_chosen(row[0])[1]) + " " + _number("soap_panel.weigh_amount", row[1].value))
	return names


## A furnace roast: [lot row, temperature, air, minutes].
func _roast_inputs(box: Control, prefix: String, fixed: Array, made: Array, grams: float, celsius: float, low: float, high: float, air: float, minutes: float) -> Array:
	var lot := _lot_row(box, prefix, fixed, made, grams)
	var temperature := _value_row(box, "metallurgy_panel.lead.roast_temperature", low, high, 1, celsius, prefix + "Temperature")
	var blast := _value_row(box, "metallurgy_panel.lead.air", 0, 200, 5, air, prefix + "Air")
	var hold := _value_row(box, "metallurgy_panel.lead.roast_hold", 1, 1440, 1, minutes, prefix + "Minutes")
	return [lot, temperature, blast, hold]


func _roast_step(inputs: Array) -> Dictionary:
	return {"lot": _chosen(inputs[0][0])[0], "grams": inputs[0][1].value, "temperature_c": inputs[1].value,
		"air_percent": inputs[2].value, "minutes": inputs[3].value}


func _build_nickel(col: Control) -> void:
	var roast := _section(col, "", "AdvRoastSection")
	var roasting := _roast_inputs(roast, "AdvRoast", ["ni-ore"], ["received", "field"], 1000.0, 627.0, 400.0, 900.0, 70.0, 240.0)
	_button(roast, "ni_roast", func(): _queue("ni_roast", _roast_step(roasting), [_chosen(roasting[0][0])[1], _number("metallurgy_panel.lead.roast_temperature", roasting[1].value)]))

	var smelt := _section(col, "", "AdvSmeltSection")
	var calcine := _lot_row(smelt, "AdvCalcine", ["auto:calcine"], ["calcine"], 900.0)
	var fluxes: Array = []
	for entry: Array in [["ni-iron-ore", 1000.0], ["ni-limestone", 450.0], ["ni-charcoal", 60.0]]:
		fluxes.append(_lot_row(smelt, "AdvFlux%d" % fluxes.size(), [entry[0], "ni-silica"], [], entry[1]))
	var hold := _value_row(smelt, "metallurgy_panel.cu.matte.hold", 1, 1440, 1, 120, "AdvSmeltMinutes")
	_button(smelt, "ni_smelt", func(): _queue("ni_smelt",
		{"calcine": _chosen(calcine[0])[0], "grams": calcine[1].value, "fluxes": _parts(fluxes), "minutes": hold.value},
		[_chosen(calcine[0])[1]] + _part_names(fluxes)))

	var refine := _section(col, "", "AdvRefineSection")
	var matte := _lot_row(refine, "AdvMatte", ["auto:matte"], ["matte"], 100.0)
	var silica := _lot_row(refine, "AdvSilica", ["ni-silica"], [], 13.0)
	_button(refine, "ni_refine", func(): _queue("ni_refine",
		{"matte": _chosen(matte[0])[0], "grams": matte[1].value, "fluxes": _parts([silica])},
		[_chosen(matte[0])[1]] + _part_names([silica])))

	var dead := _section(col, "", "AdvDeadSection")
	var dead_roast := _roast_inputs(dead, "AdvDead", ["auto:refined"], ["refined", "matte"], 50.0, 1000.0, 700.0, 1200.0, 150.0, 240.0)
	_button(dead, "ni_dead_roast", func(): _queue("ni_dead_roast", _roast_step(dead_roast), [_chosen(dead_roast[0][0])[1], _number("metallurgy_panel.lead.roast_temperature", dead_roast[1].value)]))

	var reduce := _section(col, "", "AdvReduceSection")
	var oxide := _lot_row(reduce, "AdvOxide", ["auto:oxide"], ["oxide"], 30.0)
	var charcoal := _lot_row(reduce, "AdvCharcoal", ["ni-charcoal"], [], 20.0)
	var temperature := _value_row(reduce, "salt_panel.input.temperature", 800, 1300, 1, 1150, "AdvReduceTemperature")
	var minutes := _value_row(reduce, "elec_panel.input.minutes", 1, 1440, 1, 300, "AdvReduceMinutes")
	_button(reduce, "ni_reduce", func(): _queue("ni_reduce",
		{"oxide": _chosen(oxide[0])[0], "grams": oxide[1].value, "charcoal": _chosen(charcoal[0])[0], "charcoal_grams": charcoal[1].value,
			"temperature_c": temperature.value, "minutes": minutes.value},
		[_chosen(oxide[0])[1], _number("salt_panel.input.temperature", temperature.value)]))

	var wet := _section(col, "", "AdvHydroxideSection")
	var dissolve := _lot_row(wet, "AdvDissolve", ["auto:oxide"], ["oxide"], 20.0)
	var acid := _lot_row(wet, "AdvDilute", ["ni-acid"], [], 300.0)
	var soda := _lot_row(wet, "AdvSoda", ["ni-soda"], [], 300.0)
	_button(wet, "ni_hydroxide", func(): _queue("ni_hydroxide",
		{"oxide": _chosen(dissolve[0])[0], "grams": dissolve[1].value, "acid": _chosen(acid[0])[0], "acid_grams": acid[1].value,
			"soda": _chosen(soda[0])[0], "soda_grams": soda[1].value},
		[_chosen(dissolve[0])[1]]))

	var test := _section(col, "", "AdvTestSection")
	var sample := _lot_row(test, "AdvAssay", ["ni-ore", "auto:matte"],
		["received", "field", "calcine", "matte", "slag", "refined", "rslag", "oxide", "metal", "cake", "residue"], 5.0, 50.0)
	_button(test, "ni_assay", func(): _queue("ni_assay", {"lot": _chosen(sample[0])[0], "grams": sample[1].value}, [_chosen(sample[0])[1]]))


func _build_nickel_iron(col: Control) -> void:
	var assemble := _section(col, "", "AdvAssembleSection")
	var hydroxide := _lot_row(assemble, "AdvHydroxide", ["ni-hydroxide", "auto:cake"], ["cake", "positive"], 20.0)
	var conductor := _lot_row(assemble, "AdvConductor", ["ni-graphite", "ni-flake", "auto:metal"], ["metal"], 5.0)
	var iron := _lot_row(assemble, "AdvIron", ["ni-iron-powder"], ["negative"], 30.0)
	var potash := _lot_row(assemble, "AdvPotash", ["ni-potash"], ["potash"], 200.0)
	_button(assemble, "adv_assemble", func(): _queue("ni_assemble",
		{"hydroxide": _chosen(hydroxide[0])[0], "hydroxide_grams": hydroxide[1].value, "conductor": _chosen(conductor[0])[0], "conductor_grams": conductor[1].value,
			"iron": _chosen(iron[0])[0], "iron_grams": iron[1].value, "liquid": _chosen(potash[0])[0], "liquid_grams": potash[1].value},
		[_chosen(hydroxide[0])[1], _chosen(conductor[0])[1]], "adv_assemble"))
	var run := _section(col, "", "AdvRunSection")
	_run_inputs(run, "ni_run", 0.3, 10.0, 20.0, 0.0, "limit_v")
	_look_row(run)


func _build_photo(col: Control) -> void:
	var mix := _section(col, "", "AdvMixSection")
	var stocks := ["", "ph-water", "ph-salt", "ph-copperas", "ph-thiosulfate", "ph-ammonia", "ph-lye", "ph-formaldehyde", "ph-sugar", "ph-nitric-acid", "dp-oxalate"]
	var parts: Array = []
	for first: String in ["ph-water", "ph-copperas", ""]:
		var ordered: Array = [first] + stocks.filter(func(s: String): return s != first) + ["auto:nitrate", "auto:mix"]
		parts.append(_lot_row(mix, "AdvPart%d" % parts.size(), ordered, ["mix", "fix", "nitrate", "kbr-salt"], 50.0 if not first.is_empty() else 0.0))
	_button(mix, "ph_mix", func(): _queue("ph_mix", {"parts": _parts(parts)}, _part_names(parts)))

	var dissolve := _section(col, "", "AdvDissolveSection")
	var silver := _lot_row(dissolve, "AdvSilver", ["ph-silver"], [], 40.0)
	var nitric := _lot_row(dissolve, "AdvNitric", ["ph-nitric-acid"], [], 125.0)
	_button(dissolve, "ph_dissolve", func(): _queue("ph_dissolve", {"silver_grams": silver[1].value, "acid_grams": nitric[1].value},
		_part_names([silver, nitric])))

	var coat := _section(col, "", "AdvCoatSection")
	var substrate := _named_choice(coat, "", "AdvSubstrate", [["paper", "adv_panel.name.paper"], ["glass", "adv_panel.name.glass_plate"]])
	var salt := _lot_row(coat, "AdvSalt", ["ph-salt", "auto:mix"], ["mix"], 0.5)
	var nitrate := _lot_row(coat, "AdvNitrate", ["auto:mix", "auto:nitrate"], ["mix", "nitrate"], 2.0)
	_button(coat, "ph_coat", func(): _queue("ph_coat",
		{"substrate": str(View.value(substrate)), "salt": _chosen(salt[0])[0], "salt_grams": salt[1].value,
			"silver": _chosen(nitrate[0])[0], "silver_grams": nitrate[1].value},
		[substrate.get_item_text(substrate.selected), _chosen(salt[0])[1], _chosen(nitrate[0])[1]]))

	_build_dry_plate(col)

	var expose := _section(col, "", "AdvExposeSection")
	var sheet := _cell_choice(expose, "AdvSheet", ["paper", "glass", "dry-plate"])
	var light := _named_choice(expose, "adv_panel.input.light", "AdvLight",
		[["shade", "adv_panel.light.shade"], ["sun", "adv_panel.light.sun"], ["overcast", "adv_panel.light.overcast"], ["candle", "adv_panel.light.candle"]])
	var distance := _value_row(expose, "adv_panel.input.candle", 0.1, 5.0, 0.1, 1.0, "AdvDistance")
	var seconds := _value_row(expose, "adv_panel.input.seconds", 0.1, 3600.0, 0.1, 2.0, "AdvSeconds")
	var wedge := CheckBox.new()
	wedge.name = "AdvWedge"
	wedge.text = tr("adv_panel.input.wedge")
	wedge.button_pressed = true
	expose.add_child(wedge)
	var candle := func(_i: int): distance.get_parent().visible = str(View.value(light)) == "candle"
	light.item_selected.connect(candle)
	candle.call(0)
	_button(expose, "ph_expose", func(): _queue("ph_expose",
		{"sheet": _chosen(sheet)[0], "light": str(View.value(light)), "distance_m": snappedf(distance.value, 0.1),
			"seconds": snappedf(seconds.value, 0.1), "wedge": wedge.button_pressed},
		[_chosen(sheet)[1], light.get_item_text(light.selected), _number("adv_panel.input.seconds", seconds.value)]))

	var immerse := _section(col, "", "AdvImmerseSection")
	var bath_sheet := _cell_choice(immerse, "AdvBathSheet", ["paper", "glass", "dry-plate"])
	var bath_line := View.row(immerse)
	bath_line.add_child(View.label(tr("adv_panel.input.bath"), "NoteLabel"))
	var bath := _dropdown(bath_line, "AdvBath")
	_lot_choices.append([bath, ["auto:mix", "auto:fix", "ph-water", "ph-thiosulfate", "ph-copperas", "ph-salt"], ["mix", "fix"]])
	var minutes := _value_row(immerse, "elec_panel.input.minutes", 0.1, 600.0, 0.1, 5.0, "AdvMinutes")
	var temperature := _value_row(immerse, "salt_panel.input.temperature", 0, 60, 1, 20, "AdvTemperature")
	_button(immerse, "ph_immerse", func(): _queue("ph_immerse",
		{"sheet": _chosen(bath_sheet)[0], "bath": _chosen(bath)[0], "minutes": snappedf(minutes.value, 0.1), "temperature_c": temperature.value},
		[_chosen(bath_sheet)[1], _chosen(bath)[1], _number("elec_panel.input.minutes", minutes.value)]))

	var read := _section(col, "", "AdvReadSection")
	var read_sheet := _cell_choice(read, "AdvReadSheet", ["paper", "glass", "dry-plate"])
	var step := _value_row(read, "adv_panel.input.step", 1, 10, 1, 1, "AdvStep")
	var read_row := View.row(read)
	read_row.add_theme_constant_override("separation", 6)
	_button(read_row, "ph_density", func(): _queue("ph_density", {"sheet": _chosen(read_sheet)[0], "step": int(step.value)},
		[_chosen(read_sheet)[1], _number("adv_panel.input.step", step.value)]))
	_button(read_row, "ph_weigh", func(): _queue("ph_weigh", {"sheet": _chosen(read_sheet)[0]}, [_chosen(read_sheet)[1]]))
	View.button(read_row, tr("ceramics_panel.observe"), func(): _queue("observe", {"target": _chosen(read_sheet)[0]}, [_chosen(read_sheet)[1]])).name = "AdvObserveSheet"

	curve_box = _section(col, "adv_panel.section.curve", "AdvCurveSection")
	var curve_lines := View.column(curve_box)
	curve_lines.name = "AdvCurveLines"
	_note(curve_box, "adv_panel.note.curve", "AdvCurveNote")
	curve_box = curve_lines

	var mirror := _section(col, "", "AdvMirrorSection")
	var liquid := _lot_only(mirror, "AdvMirrorLiquid", ["auto:mix"], ["mix"])
	var reducer := _named_choice(mirror, "", "AdvReducer", [["formaldehyde", "works.item.formalin"], ["sugar", "adv_panel.name.invert_sugar"]])
	var mirror_minutes := _value_row(mirror, "elec_panel.input.minutes", 0.1, 600.0, 0.1, 15.0, "AdvMirrorMinutes")
	var mirror_temperature := _value_row(mirror, "salt_panel.input.temperature", 0, 60, 1, 20, "AdvMirrorTemperature")
	_button(mirror, "ph_mirror", func(): _queue("ph_mirror",
		{"liquid": _chosen(liquid)[0], "reducer": str(View.value(reducer)), "minutes": snappedf(mirror_minutes.value, 0.1), "temperature_c": mirror_temperature.value},
		[_chosen(liquid)[1], reducer.get_item_text(reducer.selected)]))
	var plate := _cell_choice(mirror, "AdvPlate", ["glass"])
	_button(mirror, "ph_read_mirror", func(): _queue("ph_read_mirror", {"plate": _chosen(plate)[0]}, [_chosen(plate)[1]]))
	_note(mirror, "adv_panel.note.reflectometer", "AdvReflectometerNote")

	var recover := _section(col, "", "AdvRecoverSection")
	var used := _lot_only(recover, "AdvRecoverBath", ["auto:fix", "auto:mix"], ["fix", "mix"])
	var iron := _lot_row(recover, "AdvIron", ["ph-iron"], [], 5.0)
	var recover_minutes := _value_row(recover, "elec_panel.input.minutes", 0.1, 1440.0, 0.1, 60.0, "AdvRecoverMinutes")
	_button(recover, "ph_recover", func(): _queue("ph_recover",
		{"bath": _chosen(used)[0], "iron_grams": iron[1].value, "minutes": snappedf(recover_minutes.value, 0.1), "temperature_c": mirror_temperature.value},
		[_chosen(used)[1], _number("elec_panel.input.minutes", recover_minutes.value)]))


## ADV1f-3S: bromine from bittern, the silver bromide emulsion and the dry
## plate. The plate is then exposed, developed and read with the sections below.
func _build_dry_plate(col: Control) -> void:
	var strip := _section(col, "", "AdvStripSection")
	_note(strip, "adv_panel.note.dry_plate", "AdvDryPlateDescription", "NoteLabel")
	var bittern := _lot_row(strip, "AdvBittern", ["dp-bittern"], [], 10000.0, 20000.0)
	var chlorine := _lot_row(strip, "AdvChlorine", ["dp-chlorine"], [], 2.5, 100.0)
	var steam := _lot_row(strip, "AdvSteam", ["ph-water"], [], 2000.0, 20000.0)
	var scrap := _lot_row(strip, "AdvScrap", ["ph-iron"], [], 6.0)
	_button(strip, "dp_strip", func(): _queue("dp_strip",
		{"bittern": _chosen(bittern[0])[0], "bittern_grams": bittern[1].value, "chlorine": _chosen(chlorine[0])[0], "chlorine_grams": chlorine[1].value,
			"water": _chosen(steam[0])[0], "water_grams": steam[1].value, "iron": _chosen(scrap[0])[0], "iron_grams": scrap[1].value},
		_part_names([bittern, chlorine, steam, scrap])))
	_note(strip, "adv_panel.warning.acid_gas", "AdvChlorineWarning", "DangerLabel")

	var salt := _section(col, "", "AdvSaltSection")
	var liquor := _lot_only(salt, "AdvLiquor", ["auto:strip-liquor"], ["strip-liquor"])
	var potash := _lot_only(salt, "AdvPotashSupply", ["dp-potash"], [])
	_button(salt, "dp_salt", func(): _queue("dp_salt", {"liquor": _chosen(liquor)[0], "potash": _chosen(potash)[0]},
		[_chosen(liquor)[1], _chosen(potash)[1]]))
	var sample := _lot_row(salt, "AdvBromideSample", ["auto:kbr-salt"], ["kbr-salt"], 0.5, 5.0)
	_button(salt, "dp_assay", func(): _queue("dp_assay", {"lot": _chosen(sample[0])[0], "grams": sample[1].value}, [_chosen(sample[0])[1]]))

	var emulsify := _section(col, "", "AdvEmulsifySection")
	var gelatin := _lot_row(emulsify, "AdvGelatin", ["dp-gelatin"], ["material:material.photographic_gelatin"], 3.0, 200.0)
	_note(emulsify, "adv_panel.note.gelatin", "AdvGelatinNote")
	var bromide := _lot_row(emulsify, "AdvBromide", ["auto:kbr-salt"], ["kbr-salt"], 3.0)
	var silver := _lot_row(emulsify, "AdvEmulsionSilver", ["auto:nitrate"], ["nitrate"], 10.0)
	var water := _lot_row(emulsify, "AdvEmulsionWater", ["ph-water"], [], 70.0)
	var warmth := _value_row(emulsify, "adv_panel.input.celsius", 0, 100, 1, 45, "AdvEmulsifyTemperature")
	_button(emulsify, "dp_emulsify", func(): _queue("dp_emulsify",
		{"gelatin": _chosen(gelatin[0])[0], "gelatin_grams": gelatin[1].value, "bromide": _chosen(bromide[0])[0], "bromide_grams": bromide[1].value,
			"silver": _chosen(silver[0])[0], "silver_grams": silver[1].value, "water": _chosen(water[0])[0], "water_grams": water[1].value,
			"temperature_c": warmth.value},
		_part_names([gelatin, bromide, silver, water]) + [_number("adv_panel.input.celsius", warmth.value)]))

	var ripen := _section(col, "", "AdvRipenSection")
	var jelly := _cell_choice(ripen, "AdvEmulsion", ["emulsion"])
	var hours := _value_row(ripen, "adv_panel.input.ripen_hours", 0.1, 168.0, 0.05, 0.75, "AdvRipenHours")
	var heat := _value_row(ripen, "adv_panel.input.celsius", 0, 100, 1, 100, "AdvRipenTemperature")
	_button(ripen, "dp_ripen", func(): _queue("dp_ripen",
		{"emulsion": _chosen(jelly)[0], "temperature_c": heat.value, "hours": snappedf(hours.value, 0.05)},
		[_chosen(jelly)[1], _number("adv_panel.input.ripen_hours", hours.value), _number("adv_panel.input.celsius", heat.value)]))
	View.button(ripen, tr("ceramics_panel.observe"), func(): _queue("observe", {"target": _chosen(jelly)[0]}, [_chosen(jelly)[1]])).name = "AdvObserveEmulsion"
	_note(ripen, "adv_panel.note.ripening", "AdvRipeningNote")
	var washing := _lot_row(ripen, "AdvWashWater", ["ph-water"], [], 700.0)
	var minutes := _value_row(ripen, "elec_panel.input.minutes", 1, 1440, 1, 150, "AdvWashMinutes")
	_button(ripen, "dp_wash", func(): _queue("dp_wash",
		{"emulsion": _chosen(jelly)[0], "water": _chosen(washing[0])[0], "water_grams": washing[1].value, "minutes": minutes.value},
		[_chosen(jelly)[1], _number("soap_panel.weigh_amount", washing[1].value), _number("elec_panel.input.minutes", minutes.value)]))

	var pour := _section(col, "", "AdvPourSection")
	var batch := _cell_choice(pour, "AdvPourEmulsion", ["emulsion"])
	var grams := _value_row(pour, "soap_panel.weigh_amount", 0.1, 100.0, 0.1, 2.0, "AdvPourGrams")
	_button(pour, "dp_coat", func(): _queue("dp_coat", {"emulsion": _chosen(batch)[0], "grams": snappedf(grams.value, 0.1)},
		[_chosen(batch)[1], _number("soap_panel.weigh_amount", grams.value)]))


func _build_silicon(col: Control) -> void:
	var furnace := _section(col, "adv_panel.section.charge", "AdvFurnaceSection")
	var quartz := _lot_row(furnace, "AdvQuartz", ["si-quartz", "si-sand"], [], 10000.0, 40000.0)
	var carbon := _lot_row(furnace, "AdvCarbon", ["si-coke", "si-charcoal"], [], 3600.0, 40000.0)
	var power := _value_row(furnace, "adv_panel.input.power", 5.0, 100.0, 1.0, 60.0, "AdvPower")
	var hours := _value_row(furnace, "salt_panel.input.hours", 0.1, 24.0, 0.1, 3.0, "AdvHours")
	var heat := _value_row(furnace, "salt_panel.input.temperature", 1627, 2027, 1, 1977, "AdvFurnaceTemperature")
	_button(furnace, "si_furnace", func(): _queue("si_furnace",
		{"quartz": _chosen(quartz[0])[0], "quartz_grams": quartz[1].value, "carbon": _chosen(carbon[0])[0], "carbon_grams": carbon[1].value,
			"power_kw": power.value, "hours": snappedf(hours.value, 0.1), "temperature_c": heat.value},
		[_chosen(quartz[0])[1], _chosen(carbon[0])[1], _number("adv_panel.input.power", power.value), _number("salt_panel.input.hours", hours.value)]))
	_note(furnace, "adv_panel.warning.monoxide", "AdvMonoxideWarning", "DangerLabel")

	var assay := _section(col, "", "AdvAssaySection")
	var sample := _lot_row(assay, "AdvAssay", ["auto:furnace-metal"], ["furnace-metal", "furnace-carbide"], 5.0)
	var lye := _lot_row(assay, "AdvLye", ["si-lye"], [], 500.0)
	var assay_minutes := _value_row(assay, "elec_panel.input.minutes", 1, 1440, 1, 60, "AdvAssayMinutes")
	var assay_temperature := _value_row(assay, "salt_panel.input.temperature", 25, 99, 1, 90, "AdvAssayTemperature")
	_button(assay, "si_assay", func(): _queue("si_assay",
		{"sample": _chosen(sample[0])[0], "grams": sample[1].value, "lye_grams": lye[1].value, "minutes": assay_minutes.value, "temperature_c": assay_temperature.value},
		[_chosen(sample[0])[1]]))
	_note(assay, "adv_panel.warning.hydrogen", "AdvHydrogenWarning", "DangerLabel")

	var chlorinate := _section(col, "", "AdvChlorinateSection")
	var metal := _lot_row(chlorinate, "AdvMetal", ["auto:furnace-metal"], ["furnace-metal", "furnace-carbide"], 600.0)
	var gas := _value_row(chlorinate, "soap_panel.weigh_amount", 1.0, 20000.0, 1.0, 2400.0, "AdvGasGrams")
	var reactor := _value_row(chlorinate, "salt_panel.input.temperature", 177, 427, 1, 327, "AdvReactorTemperature")
	var duration := _value_row(chlorinate, "elec_panel.input.minutes", 1, 1440, 1, 120, "AdvReactorMinutes")
	var trap := _value_row(chlorinate, "hp_panel.input.cold", -3, 27, 1, 0, "AdvTrapTemperature")
	var row := View.row(chlorinate)
	row.add_theme_constant_override("separation", 6)
	for chlorine: bool in [false, true]:
		var action := "si_chlorine" if chlorine else "si_hcl"
		_button(row, action, func(): _queue("si_chlorinate",
			{"sample": _chosen(metal[0])[0], "grams": metal[1].value, "chlorine": chlorine, "reagent_grams": gas.value,
				"temperature_c": reactor.value, "minutes": duration.value, "trap_c": trap.value},
			[_chosen(metal[0])[1], _number("soap_panel.weigh_amount", gas.value), _number("salt_panel.input.temperature", reactor.value)], action))
	_note(chlorinate, "adv_panel.warning.acid_gas", "AdvAcidGasWarning", "DangerLabel")

	var column := _section(col, "", "AdvRectifySection")
	var feed := _lot_only(column, "AdvFeed", ["auto:chloride"], ["chloride", "column-cut"])
	var stages := _value_row(column, "hp_panel.input.column_stages", 2, 60, 1, 15, "AdvStages")
	var reflux := _value_row(column, "adv_panel.input.reflux", 0.1, 50.0, 0.1, 8.0, "AdvReflux")
	var heater := _value_row(column, "adv_panel.input.power", 0.05, 5.0, 0.05, 0.6, "AdvHeater")
	var condenser := _value_row(column, "hp_panel.input.cold", -3, 27, 1, 2, "AdvCondenser")
	column.add_child(View.label(tr("adv_panel.input.cuts"), "NoteLabel"))
	var first := _value_row(column, "adv_panel.input.cut", -40.0, 200.0, 0.1, 31.0, "AdvCut1")
	var second := _value_row(column, "adv_panel.input.cut", -40.0, 200.0, 0.1, 33.0, "AdvCut2")
	var longest := _value_row(column, "salt_panel.input.hours", 0.1, 48.0, 0.1, 24.0, "AdvColumnHours")
	_button(column, "si_rectify", func(): _queue("si_rectify",
		{"feed": _chosen(feed)[0], "stages": int(stages.value), "reflux": snappedf(reflux.value, 0.1), "power_kw": snappedf(heater.value, 0.05),
			"condenser_c": condenser.value, "head_limits_c": [snappedf(first.value, 0.1), snappedf(second.value, 0.1)], "hours": snappedf(longest.value, 0.1)},
		[_chosen(feed)[1], _number("hp_panel.input.column_stages", stages.value), _number("adv_panel.input.reflux", reflux.value)]))

	var analyse := _section(col, "", "AdvAnalyseSection")
	var cut := _lot_row(analyse, "AdvCut", ["auto:column-cut", "auto:chloride"], ["column-cut", "chloride", "column-pot"], 5.0, 100.0)
	_button(analyse, "si_analyse", func(): _queue("si_analyse", {"lot": _chosen(cut[0])[0], "grams": cut[1].value}, [_chosen(cut[0])[1]]))
	_note(analyse, "adv_panel.warning.chlorosilane", "AdvChlorosilaneWarning", "DangerLabel")


## ADV1f-4: cuprous oxide, by firing a copper plate or by reducing Fehling's
## solution with sugar, and the tests that tell what was made.
func _build_cuprous(col: Control) -> void:
	var made := ["skin", "red", "filter-solid", "filter-filtrate", "tube", "boat"]
	var powders := ["filter-solid", "skin", "boat"]
	var weigh := _section(col, "", "AdvWeighSection")
	var weighed := _lot_only(weigh, "AdvWeighLot", ["cx-plate"], made)
	_button(weigh, "cx_weigh", func(): _queue("cx_weigh", {"lot": _chosen(weighed)[0]}, [_chosen(weighed)[1]]))

	var fire := _section(col, "", "AdvOxidizeSection")
	var plate := _lot_only(fire, "AdvCopperPlate", ["cx-plate"], [])
	var heat := _value_row(fire, "salt_panel.input.temperature", 200, 1100, 1, 1000, "AdvOxidizeTemperature")
	var minutes := _value_row(fire, "elec_panel.input.minutes", 1, 300, 1, 10, "AdvOxidizeMinutes")
	var quench := CheckBox.new()
	quench.name = "AdvQuench"
	quench.text = tr("adv_panel.input.quench")
	quench.button_pressed = true
	fire.add_child(quench)
	_button(fire, "cx_oxidize", func(): _queue("cx_oxidize",
		{"plate": _chosen(plate)[0], "temperature_c": heat.value, "minutes": minutes.value, "quench": quench.button_pressed},
		[_number("salt_panel.input.temperature", heat.value), _number("elec_panel.input.minutes", minutes.value),
			quench.text if quench.button_pressed else ""]))
	_note(fire, "adv_panel.warning.cuprous_furnace", "AdvFurnaceWarning", "DangerLabel")
	_button(fire, "cx_polish", func(): _queue("cx_polish", {"plate": _chosen(plate)[0]}, [_chosen(plate)[1]]))

	var mix := _section(col, "", "AdvReduceSection")
	var vitriol := _value_row(mix, "adv_panel.input.vitriol_ml", 0, 500, 1, 50, "AdvVitriol")
	var rochelle := _value_row(mix, "adv_panel.input.rochelle_ml", 0, 500, 1, 20, "AdvRochelle")
	var lye := _value_row(mix, "adv_panel.input.lye_ml", 0, 500, 1, 20, "AdvLye")
	var sugar := _value_row(mix, "adv_panel.input.sugar_ml", 0, 200, 1, 10, "AdvSugar")
	var warmth := _value_row(mix, "salt_panel.input.temperature", 0, 120, 1, 80, "AdvReduceTemperature")
	var held := _value_row(mix, "elec_panel.input.minutes", 0, 150, 1, 10, "AdvReduceMinutes")
	_button(mix, "cx_reduce", func(): _queue("cx_reduce",
		{"vitriol_ml": vitriol.value, "rochelle_ml": rochelle.value, "lye_ml": lye.value, "sugar_ml": sugar.value,
			"temperature_c": warmth.value, "minutes": held.value},
		[_number("adv_panel.input.vitriol_ml", vitriol.value), _number("adv_panel.input.sugar_ml", sugar.value),
			_number("salt_panel.input.temperature", warmth.value), _number("elec_panel.input.minutes", held.value)]))
	_note(mix, "adv_panel.warning.cuprous_lye", "AdvLyeWarning", "DangerLabel")
	var slurry := _lot_only(mix, "AdvSlurry", ["auto:red"], ["red"])
	_button(mix, "cx_filter", func(): _queue("cx_filter", {"slurry": _chosen(slurry)[0]}, [_chosen(slurry)[1]]))

	var tube := _section(col, "", "AdvTubeSection")
	var pinch := _lot_only(tube, "AdvTestSample", ["auto:filter-solid", "auto:skin"], powders)
	var reagent := _named_choice(tube, "adv_panel.input.reagent", "AdvReagent",
		[["cx-sulfuric", "adv_panel.name.dilute_sulfuric"], ["cx-hydrochloric", "adv_panel.name.hydrochloric"],
			["cx-ammonia", "fertilizer_panel.name.ammonia_liquor"]])
	var dilution := _value_row(tube, "adv_panel.input.dilution_ml", 0, 500, 1, 0, "AdvDilution")
	_button(tube, "cx_test", func(): _queue("cx_test",
		{"sample": _chosen(pinch)[0], "reagent": str(View.value(reagent)), "water_ml": dilution.value},
		[_chosen(pinch)[1], reagent.get_item_text(reagent.selected), _number("adv_panel.input.dilution_ml", dilution.value)]))
	_note(tube, "adv_panel.warning.cuprous_vapour", "AdvVapourWarning", "DangerLabel")

	var boat := _section(col, "", "AdvHydrogenSection")
	var charge := _lot_row(boat, "AdvBoatSample", ["auto:filter-solid", "auto:skin"], powders, 0.5, 50.0)
	var glow := _value_row(boat, "salt_panel.input.temperature", 100, 900, 1, 450, "AdvHydrogenTemperature")
	_button(boat, "cx_hydrogen", func(): _queue("cx_hydrogen",
		{"sample": _chosen(charge[0])[0], "grams": snappedf(charge[1].value, 0.1), "temperature_c": glow.value},
		[_chosen(charge[0])[1], _number("soap_panel.weigh_amount", charge[1].value), _number("salt_panel.input.temperature", glow.value)]))
	_note(boat, "adv_panel.warning.cuprous_hydrogen", "AdvHydrogenWarning", "DangerLabel")


## FERM3S: glue and gelatin from hide pieces and bones, tuber starch, and
## salting and pickling. The stock jar of hide pieces or bones is itself the
## charge; what a step draws off or makes goes into a new container.
func _build_provisions(col: Control) -> void:
	var charges := ["pv-hide", "pv-bone"]
	var stock := _section(col, "", "AdvPvStockSection")
	var washed := _lot_only(stock, "AdvPvStock", charges, [])
	var wash_water := _value_row(stock, "adv_panel.input.pv_water", 0, 2000000, 100, 200000, "AdvPvWashWater")
	_button(stock, "pv_wash", func(): _queue("pv_wash", {"stock": _chosen(washed)[0], "water_grams": wash_water.value},
		[_chosen(washed)[1], _number("adv_panel.input.pv_water", wash_water.value)]))
	var lime := _lot_row(stock, "AdvPvLime", ["pv-lime"], [], 2000.0, 10000.0)
	var lime_water := _value_row(stock, "adv_panel.input.pv_water", 0, 2000000, 100, 60000, "AdvPvLimeWater")
	var lime_temperature := _value_row(stock, "adv_panel.input.pv_temperature", 0, 100, 1, 10, "AdvPvLimeTemperature")
	var lime_days := _value_row(stock, "adv_panel.input.pv_days", 0, 200, 1, 60, "AdvPvLimeDays")
	_button(stock, "pv_lime", func(): _queue("pv_lime",
		{"stock": _chosen(washed)[0], "lime": _chosen(lime[0])[0], "lime_grams": lime[1].value, "water_grams": lime_water.value,
			"temperature_c": lime_temperature.value, "days": lime_days.value},
		[_chosen(washed)[1], _number("adv_panel.input.pv_days", lime_days.value)]))
	var delime := _lot_row(stock, "AdvPvDelimeAcid", ["pv-acid"], [], 4000.0, 60000.0)
	var delime_water := _value_row(stock, "adv_panel.input.pv_water", 0, 2000000, 100, 400000, "AdvPvDelimeWater")
	_button(stock, "pv_delime", func(): _queue("pv_delime",
		{"stock": _chosen(washed)[0], "acid": _chosen(delime[0])[0], "acid_grams": delime[1].value, "water_grams": delime_water.value},
		[_chosen(washed)[1]]))

	var bones := _section(col, "", "AdvPvBoneSection")
	var bone := _lot_only(bones, "AdvPvBone", ["pv-bone"], [])
	var acid := _lot_row(bones, "AdvPvBoneAcid", ["pv-acid"], [], 21000.0, 60000.0)
	var acid_water := _value_row(bones, "adv_panel.input.pv_water", 0, 2000000, 100, 130000, "AdvPvBoneWater")
	var acid_temperature := _value_row(bones, "adv_panel.input.pv_temperature", 0, 100, 1, 15, "AdvPvBoneTemperature")
	var acid_days := _value_row(bones, "adv_panel.input.pv_days", 0, 200, 1, 21, "AdvPvBoneDays")
	_button(bones, "pv_demineralise", func(): _queue("pv_demineralise",
		{"bone": _chosen(bone)[0], "acid": _chosen(acid[0])[0], "acid_grams": acid[1].value, "water_grams": acid_water.value,
			"temperature_c": acid_temperature.value, "days": acid_days.value},
		[_chosen(bone)[1], _number("adv_panel.input.pv_days", acid_days.value)]))
	var leach := _lot_only(bones, "AdvPvLeach", ["auto:leach"], ["leach"])
	var phosphate_lime := _lot_row(bones, "AdvPvPhosphateLime", ["pv-lime"], [], 3000.0, 10000.0)
	_button(bones, "pv_phosphate", func(): _queue("pv_phosphate",
		{"leach": _chosen(leach)[0], "lime": _chosen(phosphate_lime[0])[0], "lime_grams": phosphate_lime[1].value},
		[_chosen(leach)[1]]))

	var boil := _section(col, "", "AdvPvBoilSection")
	var boiled := _lot_only(boil, "AdvPvBoilStock", charges, [])
	var boil_water := _value_row(boil, "adv_panel.input.pv_water", 0, 2000000, 100, 50000, "AdvPvBoilWater")
	var boil_temperature := _value_row(boil, "adv_panel.input.pv_temperature", 0, 150, 1, 60, "AdvPvBoilTemperature")
	var boil_hours := _value_row(boil, "adv_panel.input.pv_hours", 0, 60, 0.25, 6, "AdvPvBoilHours")
	_button(boil, "pv_boil", func(): _queue("pv_boil",
		{"stock": _chosen(boiled)[0], "water_grams": boil_water.value, "temperature_c": boil_temperature.value, "hours": boil_hours.value},
		[_chosen(boiled)[1], _number("adv_panel.input.pv_temperature", boil_temperature.value), _number("adv_panel.input.pv_hours", boil_hours.value)]))
	var first := _lot_only(boil, "AdvPvBlendFirst", ["auto:liquor"], ["liquor"])
	var second := _lot_only(boil, "AdvPvBlendSecond", [], ["liquor"])
	_button(boil, "pv_blend", func(): _queue("pv_blend", {"first": _chosen(first)[0], "second": _chosen(second)[0]},
		[_chosen(first)[1], _chosen(second)[1]]))

	var finish := _section(col, "", "AdvPvFinishSection")
	var liquor := _lot_only(finish, "AdvPvLiquor", ["auto:liquor"], ["liquor"])
	var phosphoric := _lot_row(finish, "AdvPvPhosphoric", ["pv-phosphoric"], [], 0.0, 2000.0)
	_button(finish, "pv_clarify", func(): _queue("pv_clarify",
		{"liquor": _chosen(liquor)[0], "acid": _chosen(phosphoric[0])[0], "acid_grams": phosphoric[1].value},
		[_chosen(liquor)[1]]))
	var solids := _value_row(finish, "adv_panel.input.pv_solids", 0, 100, 1, 30, "AdvPvSolids")
	var pan := _value_row(finish, "adv_panel.input.pv_temperature", 0, 100, 1, 55, "AdvPvPanTemperature")
	_button(finish, "pv_evaporate", func(): _queue("pv_evaporate",
		{"liquor": _chosen(liquor)[0], "solids_percent": solids.value, "temperature_c": pan.value},
		[_chosen(liquor)[1], _number("adv_panel.input.pv_solids", solids.value)]))
	var air := _value_row(finish, "adv_panel.input.pv_temperature", 0, 100, 1, 18, "AdvPvAirTemperature")
	_button(finish, "pv_dry_gelatin", func(): _queue("pv_dry_gelatin", {"jelly": _chosen(liquor)[0], "temperature_c": air.value},
		[_chosen(liquor)[1], _number("adv_panel.input.pv_temperature", air.value)]))
	_button(finish, "pv_pack", func(): _queue("pv_pack", {"sheets": _chosen(liquor)[0]}, [_chosen(liquor)[1]]))

	var starch := _section(col, "", "AdvPvStarchSection")
	var tuber := _lot_row(starch, "AdvPvTuber", ["pv-tuber"], [], 20000.0, 50000.0)
	var rasp_water := _value_row(starch, "adv_panel.input.pv_water", 0, 2000000, 100, 40000, "AdvPvRaspWater")
	var fineness := _value_row(starch, "adv_panel.input.pv_fineness", 0, 1, 0.05, 0.7, "AdvPvFineness")
	_button(starch, "pv_rasp", func(): _queue("pv_rasp",
		{"tuber": _chosen(tuber[0])[0], "tuber_grams": tuber[1].value, "water_grams": rasp_water.value, "fineness": snappedf(fineness.value, 0.05)},
		_part_names([tuber])))
	var milk := _lot_only(starch, "AdvPvMilk", ["auto:rasp-milk"], ["rasp-milk"])
	var settle_water := _value_row(starch, "adv_panel.input.pv_water", 0, 2000000, 100, 60000, "AdvPvSettleWater")
	var settle_hours := _value_row(starch, "adv_panel.input.pv_hours", 0, 60, 0.25, 4, "AdvPvSettleHours")
	var washings := _value_row(starch, "adv_panel.input.pv_washings", 0, 10, 1, 2, "AdvPvWashings")
	_button(starch, "pv_settle", func(): _queue("pv_settle",
		{"milk": _chosen(milk)[0], "water_grams": settle_water.value, "hours": settle_hours.value, "washings": int(washings.value)},
		[_chosen(milk)[1], _number("adv_panel.input.pv_washings", washings.value)]))
	var starch_air := _value_row(starch, "adv_panel.input.pv_temperature", 0, 100, 1, 40, "AdvPvStarchTemperature")
	_button(starch, "pv_dry_starch", func(): _queue("pv_dry_starch", {"cake": _chosen(milk)[0], "temperature_c": starch_air.value},
		[_chosen(milk)[1], _number("adv_panel.input.pv_temperature", starch_air.value)]))

	var cure := _section(col, "", "AdvPvCureSection")
	var food := _lot_row(cure, "AdvPvFood", ["pv-meat", "pv-tuber", "pv-root"], [], 5000.0, 50000.0)
	var salt := _poured_row(cure, "AdvPvSalt", [["pv-common-salt", "adv_panel.input.pv_salt"], ["pv-pure-salt", "adv_panel.input.pv_salt"]], 2500.0)
	var bath := _poured_row(cure, "AdvPvBath", [["pv-vinegar", "adv_panel.input.pv_vinegar"], ["pv-water", "adv_panel.input.pv_water"]], 0.0)
	var thickness := _value_row(cure, "adv_panel.input.pv_thickness", 1, 300, 1, 50, "AdvPvThickness")
	var cure_temperature := _value_row(cure, "adv_panel.input.pv_temperature", 0, 100, 1, 15, "AdvPvCureTemperature")
	var cure_days := _value_row(cure, "adv_panel.input.pv_days", 0, 200, 0.5, 20, "AdvPvCureDays")
	_button(cure, "pv_cure", func(): _queue("pv_cure",
		{"food": _chosen(food[0])[0], "food_grams": food[1].value, "salt": str(View.value(salt[0])), "salt_grams": salt[1].value,
			"liquid": str(View.value(bath[0])), "liquid_grams": bath[1].value, "thickness_mm": thickness.value,
			"temperature_c": cure_temperature.value, "days": cure_days.value},
		_part_names([food]) + [_poured_text(salt), _poured_text(bath), _number("adv_panel.input.pv_days", cure_days.value)]))
	_note(cure, "adv_panel.note.pv_keeping", "AdvPvKeepingNote")

	var test := _section(col, "", "AdvPvTestSection")
	var sample := _lot_only(test, "AdvPvSample", ["auto:liquor", "auto:cured", "auto:rasp-milk"] + charges,
		["liquor", "cured", "cured-liquor", "rasp-milk", "rasp-pulp", "leach", "phosphate", "cake", "gelatin", "washings", "limeliquor", "delimed", "settled"])
	var which := _named_choice(test, "", "AdvPvTest", [["look", "adv_panel.test.pv_look"], ["jelly", "adv_panel.test.pv_jelly"],
		["ash", "adv_panel.test.pv_ash"], ["moisture", "adv_panel.test.pv_moisture"], ["iodine", "adv_panel.test.pv_iodine"],
		["salt", "adv_panel.test.pv_salt"], ["water_activity", "adv_panel.test.pv_water_activity"], ["acidity", "adv_panel.test.pv_acidity"]])
	_button(test, "pv_examine", func(): _queue("pv_examine", {"lot": _chosen(sample)[0], "test": str(View.value(which))},
		[_chosen(sample)[1], which.get_item_text(which.selected)]))
	_note(test, "adv_panel.note.pv_grade", "AdvPvGradeNote")


## Salt or a liquid for curing: [dropdown, spin, entries]; the line's wording
## follows the one chosen. Nothing (0 g) leaves it out.
func _poured_row(parent: Control, node_name: String, entries: Array, grams: float) -> Array:
	var line := View.row(parent)
	line.add_theme_constant_override("separation", 6)
	var choice := _dropdown(line, node_name)
	for entry: Array in entries:
		View.add_option(choice, tr(Words.STOCKS[entry[0]]), entry[0])
	choice.select(0)
	var label := View.label("", "NoteLabel")
	line.add_child(label)
	var spin := _spin(line, node_name + "Grams", 0.0, 100000.0, 100.0, grams)
	var row := [choice, spin, entries, label]
	var render := func(_x: Variant): label.text = _poured_text(row)
	spin.value_changed.connect(render)
	choice.item_selected.connect(render)
	render.call(0)
	return row


func _poured_text(row: Array) -> String:
	return _number(str(row[2][maxi(0, row[0].selected)][1]), row[1].value)


# --- materials and containers -------------------------------------------------

func _bench() -> Dictionary:
	var bench: Variant = session.get_state().get("bench")
	return bench if bench is Dictionary else {}


## Stocks first (by ID), then what was made, in the order made.
func _sorted_lots(bench: Dictionary) -> Array:
	var lots: Array = bench.get("lots", []).duplicate()
	lots.sort_custom(func(a: Dictionary, b: Dictionary):
		return [int(a.number), str(a.id)] < [int(b.number), str(b.id)])
	return lots


static func _held_g(kg: float) -> String:
	return Bar.grouped("%.1f" % (kg * 1000.0))


func _item_text(lot: Dictionary) -> String:
	return tr("metallurgy_panel.item_lot") % [Words.lot_name(lot), _held_g(float(lot.kg))]


func _auto_text(entry: String) -> String:
	var tag := entry.trim_prefix("auto:")
	if tag == "cell": return tr(str(TABS[tab][1]))
	var made := Words.made_name(PREFIXES[key], tag)
	# The precipitate and the skin share a name: say which work it comes from.
	var from := {"red": "cx_reduce", "filter-solid": "cx_filter", "skin": "cx_polish"}
	if key == "cuprous" and from.has(tag):
		return tr("research_work.job.panel_name") % [SavedText.action_name(from[tag]), made]
	return made


func _fill_lot_choice(control: OptionButton, fixed: Array, made: Array) -> void:
	var had := control.item_count > 0 and control.selected >= 0
	var previous := str(View.value(control)) if had else ""
	control.clear()
	var listed: Array[String] = []
	for entry: String in fixed:
		if entry.is_empty():
			View.add_option(control, "—", "")
		elif entry.begins_with("auto:"):
			View.add_option(control, _auto_text(entry), entry)
		else:
			for lot: Dictionary in _bench_lots:
				if str(lot.id) == entry:
					View.add_option(control, _item_text(lot), entry)
					listed.append(entry)
	for lot: Dictionary in _bench_lots:
		# "material:..." offers a lot of that material carried from another bench.
		if int(lot.number) > 0 and (str(lot.tag) in made or (str(lot.tag) == "moved" and "material:" + str(lot.material) in made)) and not str(lot.id) in listed:
			View.add_option(control, _item_text(lot), str(lot.id))
	if control.item_count > 0:
		control.select(0)
		if had: View.choose(control, previous)
	control.tooltip_text = control.get_item_text(control.selected) if control.selected >= 0 else ""


func _cell_name(cell: Dictionary) -> String:
	var kind := str(cell.kind)
	var name := tr({"paper": "adv_panel.name.paper", "glass": "adv_panel.name.glass_plate", "accumulator": "adv_panel.tab.lead_acid",
		"emulsion": "adv_panel.name.emulsion_vessel", "dry-plate": "adv_panel.name.dry_plate",
		"dry-cell": "adv_panel.tab.dry_cell", "nickel-iron": "adv_panel.tab.nickel_iron"}[kind])
	return "%s %d" % [name, int(cell.number)]


func _render_sources(bench: Dictionary) -> void:
	var lots := _sorted_lots(bench)
	var cells: Array = bench.get("cells", [])
	var snapshot := JSON.stringify([lots, cells])
	if container_list.get_meta("shown", "") == snapshot: return
	container_list.set_meta("shown", snapshot)
	_bench_lots = lots
	var chosen: Variant = View.value(source_choice) if source_choice.item_count > 0 else null
	source_choice.clear()
	for lot: Dictionary in lots:
		View.add_option(source_choice, _item_text(lot), str(lot.id))
	if chosen != null: View.choose(source_choice, chosen)
	if source_choice.selected < 0 and source_choice.item_count > 0: source_choice.select(0)
	View.clear(container_list)
	for lot: Dictionary in lots:
		var line := View.row(container_list)
		line.add_theme_constant_override("separation", 8)
		var name := View.label(Words.lot_name(lot), "MutedLabel", true)
		name.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		line.add_child(name)
		var mass := View.label(_held_g(float(lot.kg)) + " g", "MonoLabel")
		mass.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
		line.add_child(mass)
	for entry: Array in _lot_choices:
		_fill_lot_choice(entry[0], entry[1], entry[2])
	for entry: Array in _cell_choices:
		var control: OptionButton = entry[0]
		var previous := str(View.value(control)) if control.item_count > 0 else ""
		control.clear()
		# The newest of a kind, also one the same work makes.
		for kind: String in entry[1]:
			if kind == str(entry[1][0]) or kind == "dry-plate":
				View.add_option(control, tr(NEWEST[kind]), "auto:" + kind)
		for cell: Dictionary in cells:
			if str(cell.kind) in entry[1]: View.add_option(control, _cell_name(cell), str(cell.id))
		if not previous.is_empty(): View.choose(control, previous)
		if control.selected < 0: control.select(0)


## Ore lying in the warehouse and survey samples not yet taken.
func _render_ore() -> void:
	if warehouse_choice == null: return
	var ore := "material.manganese_ore" if key == "dry-cell" else "material.nickel_sulfide_ore"
	var name := tr("planet.resource.manganese_ore" if key == "dry-cell" else "planet.resource.nickel_ore")
	var world: Variant = RegionWorkspace.session
	warehouse_choice.clear()
	survey_choice.clear()
	if SandboxWorkspace.active and SandboxWorkspace.session != null and world != null:
		var stored: Dictionary = SandboxWorkspace.session.warehouse_lots_in(world, HOME_REGION)
		for lot: Dictionary in stored.get("lots", []):
			if str(lot.get("material", "")) == ore:
				View.add_option(warehouse_choice, tr("metallurgy_panel.sample_warehouse") % [name, Metallurgy._kg_text(float(lot.kg))], str(lot.key))
	if SandboxWorkspace.active and world != null and world.has_method("metallurgy_samples"):
		var surveyed: Dictionary = world.metallurgy_samples()
		for sample: Dictionary in surveyed.get("samples", []):
			if bool(sample.get("reported", false)) and bool(sample.get("land", false)):
				View.add_option(survey_choice, tr("metallurgy_panel.sample_survey") % [tr("metallurgy_panel.name.field_sample"), RegionWorkspace.region_name(HOME_REGION), int(sample.day)], str(int(sample.id)))
	remote_choice.clear()
	if SandboxWorkspace.active and SandboxWorkspace.session != null:
		var elsewhere: Dictionary = SandboxWorkspace.session.remote_bench_samples()
		for sample: Dictionary in elsewhere.get("samples", []):
			if not bool(sample.get("reported", false)): continue
			View.add_option(remote_choice, tr("adv_panel.remote.sample") % [tr("metallurgy_panel.name.field_sample"), RegionWorkspace.region_name(int(sample.region)), int(sample.day), _remote_place_text(sample)], {"region": int(sample.region), "id": int(sample.id), "place": str(sample.place)})
	for control: OptionButton in [warehouse_choice, survey_choice, remote_choice]:
		if control.item_count > 0: control.select(maxi(0, control.selected))
	_enable_remote()
	var receive_warehouse_button := find_child("AdvReceiveWarehouse", true, false) as Button
	var receive_survey_button := find_child("AdvReceiveSurvey", true, false) as Button
	if receive_warehouse_button != null and not _working: receive_warehouse_button.disabled = warehouse_choice.item_count == 0
	if receive_survey_button != null and not _working: receive_survey_button.disabled = survey_choice.item_count == 0


func _remote_place_text(sample: Dictionary) -> String:
	match str(sample.place):
		"center": return tr("adv_panel.remote.place.center")
		"transit": return tr("adv_panel.remote.place.transit") % int(sample.arrive_day)
	return tr("adv_panel.remote.place.station")


## RES2: a sample at a station can be sent (with its days and freight), one at
## the central laboratory can be taken onto the bench; one on the road, neither.
func _enable_remote() -> void:
	if remote_choice == null or remote_ship_button == null: return
	var chosen: Variant = View.value(remote_choice)
	var place := str(chosen.place) if chosen is Dictionary else ""
	remote_ship_button.text = tr("adv_panel.remote.ship")
	if place == "station" and SandboxWorkspace.session != null:
		var quote: Dictionary = SandboxWorkspace.session.quote_sample_shipment(int(chosen.region))
		if quote.get("ok", false): remote_ship_button.text = tr("adv_panel.remote.ship_quote") % [int(quote.days), int(quote.silver)]
	remote_ship_button.disabled = _working or place != "station"
	remote_receive_button.disabled = _working or place != "center"


func ship_remote() -> Dictionary:
	var chosen: Variant = View.value(remote_choice)
	if not chosen is Dictionary or not Work.pending(key).is_empty(): return {"ok": false}
	var response: Dictionary = SandboxWorkspace.session.ship_remote_sample(int(chosen.region), int(chosen.id))
	_worked(response)
	return response


func receive_remote() -> Dictionary:
	var chosen: Variant = View.value(remote_choice)
	if not chosen is Dictionary or not Work.pending(key).is_empty(): return {"ok": false}
	var response: Dictionary = session.receive_remote_sample(SandboxWorkspace.session, int(chosen.region), int(chosen.id))
	_worked(response)
	return response


func receive_warehouse() -> Dictionary:
	if warehouse_choice.selected < 0 or not Work.pending(key).is_empty(): return {"ok": false}
	var response: Dictionary = session.receive_warehouse_lot(SandboxWorkspace.session, RegionWorkspace.session, HOME_REGION, str(View.value(warehouse_choice)), warehouse_grams.value)
	_worked(response)
	return response


func receive_survey() -> Dictionary:
	if survey_choice.selected < 0 or not Work.pending(key).is_empty(): return {"ok": false}
	var response: Dictionary = session.receive_survey_sample(RegionWorkspace.session, int(str(View.value(survey_choice))))
	_worked(response)
	return response


# --- carrying a lot to another bench ------------------------------------------

## The supply jars stay where they are; what was made or taken in can go.
func _enable_transfer() -> void:
	var movable := false
	for lot: Dictionary in _bench_lots:
		if str(lot.id) == _chosen(source_choice)[0]: movable = int(lot.number) > 0
	if not _working and Work.pending(key).is_empty(): transfer_button.disabled = not movable


## FIX5: carry the chosen lot to the chosen bench of the laboratory. In the
## sandbox it is research work that both benches wait for.
func transfer() -> Dictionary:
	var panel := str(View.value(destination_choice))
	var destination: RefCounted = NotebookWorkspace.ensure_adv(panel)
	if not Work.pending(key).is_empty() or not Work.pending(panel).is_empty():
		var busy := {"ok": false, "error": {"message": tr("research_work.refusal.panel_busy")}}
		status.text = str(busy.error.message)
		return busy
	var carried: Dictionary = session.transfer_now(str(_chosen(source_choice)[0]), destination)
	if not carried.get("ok", false):
		_worked(carried)
		return carried
	var response: Dictionary
	if not Work.active():
		response = session.restore_json(str(carried.stages.back()), NotebookWorkspace.notebook)
		if response.get("ok", false):
			response = destination.restore_json(str(carried.peer_after), NotebookWorkspace.notebook)
	else:
		response = SandboxWorkspace.research_request_transfer(key, str(carried.before), carried.stages, "bench_transfer",
			panel, str(carried.peer_before), str(carried.peer_after))
		if not response.get("ok", false):
			response["error"] = response.get("error", {})
			response.error["message"] = Work.ResearchJobs.refusal_text(response)
	_worked(response)
	return response


# --- the draft ----------------------------------------------------------------

## `parts` are the words of the draft line after the operation's name.
func _queue(kind: String, fields: Dictionary, parts: Array, action: String = "") -> void:
	var step := {"kind": kind}
	step.merge(fields)
	var shown := action if not action.is_empty() else {"observe": "adv_observe", "disassemble": "adv_disassemble"}.get(kind, kind) as String
	var words: Array = [SavedText.action_name(shown)] + parts
	step["name"] = "　".join(PackedStringArray(words.filter(func(w: Variant): return not str(w).is_empty())))
	add_step(step)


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


## The first run, furnace or analysis names the work (the session does too).
static func draft_action(steps: Array) -> String:
	var preparations := ["observe", "disassemble", "la_acid", "la_paste", "la_assemble", "dc_liquid", "dc_assemble", "ni_assemble", "ph_mix", "ph_dissolve", "ph_weigh", "cx_weigh", "pv_examine"]
	var chosen: Dictionary = steps[0] if not steps.is_empty() else {}
	for step: Dictionary in steps:
		if not str(step.kind) in preparations:
			chosen = step
			break
	var kind := str(chosen.get("kind", "observe"))
	match kind:
		"observe": return "adv_observe"
		"disassemble": return "adv_disassemble"
		"la_assemble", "dc_assemble", "ni_assemble": return "adv_assemble"
		"la_run", "ni_run": return "adv_charge" if bool(chosen.get("charge", false)) else "adv_discharge"
		"dc_run": return "adv_discharge"
		"si_chlorinate": return "si_chlorine" if bool(chosen.get("chlorine", false)) else "si_hcl"
	return kind


func request_draft() -> Dictionary:
	if draft.is_empty(): return {"ok": false}
	var steps := _draft_steps()
	var response := _request(steps, draft_action(steps), find_child("AdvDraftActions", true, false))
	if response.get("ok", false):
		draft.clear()
		_render_draft()
	return response


func _render_draft() -> void:
	View.clear(draft_rows)
	for index in draft.size():
		var line := View.row(draft_rows)
		line.name = "AdvDraftStep_%d" % (index + 1)
		var text := View.label(tr("research_work.draft.number") % (index + 1) + " " + str(draft[index].get("name", "")), "MonoLabel", true)
		text.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		line.add_child(text)
		View.button(line, tr("research_work.draft.remove"), remove_step.bind(index)).name = "AdvDraftRemove_%d" % (index + 1)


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
		var begun := Work.start_request(session, key, "steps", [text], action, 1, func(response: Dictionary) -> void:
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
	var requested := SandboxWorkspace.research_request_panel(key, str(worked.before), worked.stages, action)
	if not requested.get("ok", false):
		requested["error"] = requested.get("error", {})
		requested.error["message"] = Work.ResearchJobs.refusal_text(requested)
	_worked(requested)
	return requested


func _worked(response: Dictionary) -> void:
	_estimated.clear()
	refresh()
	status.text = "" if response.get("ok", false) else refusal_text(response)


func _estimate(name: String, steps: Array) -> String:
	if steps.is_empty():
		_discard_estimate(name)
		return ""
	var stamp := JSON.stringify(steps) + str(session.export_json().length()) + "@" + str(_day)
	if _estimated.has(name) and _estimated[name][0] == stamp: return _estimated[name][1]
	if SandboxWorkspace.background_compute and SandboxWorkspace.session != null:
		if str(_estimating.get(name, {}).get("key", "")) == stamp: return ""
		_discard_estimate(name)
		var begun: Dictionary = session.start_estimate(JSON.stringify(steps))
		if begun.get("ok", false):
			_estimating[name] = {"key": stamp, "stage": "steps", "ticket": int(begun.ticket)}
			set_process(true)
		return ""
	var text := ""
	var worked: Dictionary = session.work_now(JSON.stringify(steps))
	if worked.get("ok", false):
		text = Work.estimate_text(SandboxWorkspace.research_estimate_panel(key, str(worked.before), worked.stages))
	_estimated[name] = [stamp, text]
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
			var begun: Dictionary = SandboxWorkspace.session.start_research_estimate_panel(key, 1, str(worked.get("before", "")), JSON.stringify(worked.get("stages", []))) if worked.get("ok", false) else {}
			if not begun.get("ok", false):
				_estimated_done(name, str(running.key), "")
				continue
			running["stage"] = "research"
			running["ticket"] = int(begun.ticket)
		else:
			var estimate: Dictionary = SandboxWorkspace.session.poll_research_estimate_panel(int(running.ticket))
			if estimate.get("pending", false): continue
			_estimated_done(name, str(running.key), Work.estimate_text(estimate))


func _estimated_done(name: String, stamp: String, text: String) -> void:
	_estimating.erase(name)
	_estimated[name] = [stamp, text]
	if name == "draft" and Work.pending(key).is_empty() and not _working:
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
	var shown := Work.active() and Work.pending(key).is_empty() and not _working
	draft_estimate.text = _estimate("draft", _draft_steps()) if shown else ""
	draft_estimate.visible = shown and not draft_estimate.text.is_empty()


# --- the notebook -------------------------------------------------------------

func _build_notebook(parent: Control) -> void:
	var frame := View.panel(parent, tr("recovery_panel.ready.label_10"), 280)
	var scroll := View.scrollbox(frame)
	scroll.name = "AdvNotebookScroll"
	var right := View.column(scroll)
	right.add_theme_constant_override("separation", 5)
	study_column = StudyColumn.new({
		"names": {"claim": "AdvClaim", "add": "AdvAddClaim", "predicted": "AdvPredicted", "tolerance": "AdvTolerance", "predict": "AdvPredict", "role": "AdvEvidenceRole", "link": "AdvEvidence", "stage": "AdvStage", "limits": "AdvLimits"},
		"claim_id": func() -> int:
			var id: Variant = session.get_state().get("claim")
			return int(id) if id != null else 0,
		"set_claim": func(id: int): session.set_claim(id),
		"result": func(response: Dictionary) -> Dictionary:
			status.text = "" if response.get("ok", false) else str(response.get("error", {}).get("message", ""))
			refresh()
			return response,
		"own": func(record: Dictionary) -> bool: return record_is(key, record),
		"source": evidence_source,
	})
	study_column.build(right)
	right.add_child(HSeparator.new())
	records = View.column(right)
	records.name = "AdvRecords"
	records.add_theme_constant_override("separation", 6)


static func record_is(bench: String, record: Dictionary) -> bool:
	var method := str(record.metadata.get("method", ""))
	# FIX5: a transfer belongs to the bench the lot left (its container's ID).
	if method == SavedText.BENCH_TRANSFER:
		return record.get("steps", []).any(func(step: Dictionary):
			var operation: Variant = step.get("operation")
			return operation is Dictionary and operation.has("HandOverLot") and str(operation.HandOverLot.from).begins_with(str(PREFIXES[bench]) + "-"))
	return method.begins_with(SavedText.WORK_PANEL_NAME.format({"panel": bench, "action": ""})) or method in METHODS[bench]


## The newest own record's last reading other than a weighing, else its last.
func evidence_source() -> Dictionary:
	if NotebookWorkspace.notebook == null: return {}
	var listed: Array = NotebookWorkspace.notebook.get_state().get("records", [])
	for index in range(listed.size() - 1, -1, -1):
		var record: Dictionary = listed[index]
		if not record_is(key, record): continue
		for analysed: bool in [true, false]:
			for step_index in range(record.steps.size() - 1, -1, -1):
				var measured: Array = record.steps[step_index].report.get("measurements", [])
				for datum in range(measured.size() - 1, -1, -1):
					if analysed and not Words.INSTRUMENTS.has(str(measured[datum].get("instrument", ""))): continue
					return {"source": {"record": record.metadata.id, "step": step_index, "datum": {"Measurement": datum}},
						"rationale": str(record.metadata.get("method", ""))}
	return {}


func _record_dates() -> Dictionary:
	return SandboxWorkspace.session.research_record_dates() if SandboxWorkspace.active and SandboxWorkspace.session != null and SandboxWorkspace.session.has_method("research_record_dates") else {}


func _own_records() -> Array:
	if NotebookWorkspace.notebook == null: return []
	return NotebookWorkspace.notebook.get_state().get("records", []).filter(func(record: Dictionary): return record_is(key, record))


func _render_records() -> void:
	View.clear(records)
	if NotebookWorkspace.notebook == null: return
	var dates := _record_dates()
	var listed := _own_records()
	for index in range(listed.size() - 1, maxi(-1, listed.size() - 7), -1):
		var record: Dictionary = listed[index]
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
	study_column.render()


# --- the bench and results ----------------------------------------------------

func refresh() -> void:
	if session == null or status == null: return
	if SandboxWorkspace.active: _day = int(SandboxWorkspace.state().get("day", 0))
	var job := Work.pending(key)
	Work.lock(self, not job.is_empty() or _working, KEEP)
	pending_line.text = Work.pending_text(job) if not job.is_empty() else ""
	pending_line.visible = not pending_line.text.is_empty()
	if not job.is_empty(): status.text = pending_line.text
	elif status.text == _pending_text: status.text = ""
	_pending_text = pending_line.text
	var bench := _bench()
	_render_sources(bench)
	_enable_transfer()
	if job.is_empty(): _render_ore()
	_render_results(bench)
	_render_curve(bench)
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


## 「%s（第 %d 日）」 with the day the work's record was completed.
func _batch_heading(batch: Dictionary, own: Array, dates: Dictionary) -> String:
	var work_name := tr("research_work.job.panel_name") % [tr(str(TABS[tab][1])), SavedText.action_name(str(batch.get("action", "")))]
	var day := _day
	var index := int(batch.get("batch_index", -1))
	var count := int(batch.get("batch_count", 0))
	if index >= 0 and count > 0 and own.size() >= count:
		var record: Dictionary = own[own.size() - count + index]
		var span: Variant = dates.get("records", {}).get(str(int(record.metadata.id)))
		if span is Dictionary: day = int(span.completed_day)
	return tr("elec_panel.result_group") % [work_name, day]


func _entry_name(entry: Dictionary) -> String:
	var target := str(entry.get("target", ""))
	for lot: Dictionary in _bench_lots:
		if str(lot.id) == target: return Words.lot_name(lot)
	var name := Words.vessel_name(target)
	return name if not name.is_empty() else tr(str(TABS[tab][1]))


func _render_results(bench: Dictionary) -> void:
	View.clear(results)
	var batches: Array = bench.get("batches", [])
	var own := _own_records()
	var dates := _record_dates()
	for index in mini(SHOWN_BATCHES, batches.size()):
		if index > 0: results.add_child(HSeparator.new())
		var group := View.column(results)
		group.name = "AdvBatch_%d" % index
		group.add_theme_constant_override("separation", 2)
		_line(group, _batch_heading(batches[index], own, dates), "NoteLabel", "AdvBatchHeading_%d" % index)
		var number := 0
		for entry: Dictionary in batches[index].get("entries", []):
			number += 1
			var prefix := "Adv%d_%d_" % [index, number]
			var name := _entry_name(entry)
			var readings: Array = entry.get("readings", [])
			var seen: Array = entry.get("seen", [])
			if readings.is_empty() and seen.is_empty(): continue
			_line(group, tr("research_work.job.panel_name") % [SavedText.action_name(str(entry.action)), name], "MutedLabel", prefix + "Operation")
			for reading_index in readings.size():
				_line(group, Words.reading_line(readings[reading_index]), "MonoLabel", prefix + "Reading_%d" % reading_index)
			for seen_index in seen.size():
				var view: Dictionary = seen[seen_index].view
				var lines := Words.observation_lines(name, view)
				var warning := view.has("AccumulatorEvent") or view.has("DryCellEvent") or view.has("NickelEvent") or str(view.get("PhotoEvent", "")) == "AmmoniacalSilverStoodLong"
				for line_index in lines.size():
					_line(group, lines[line_index], "WarningLabel" if warning else "NoteLabel", prefix + "Seen_%d_%d" % [seen_index, line_index])
			var verdict: Variant = entry.get("verdict")
			if verdict != null:
				_line(group, Words.verdict_line(name, verdict), "NoteLabel", prefix + "Verdict")
			var ending: Variant = entry.get("ending")
			if ending != null and Words.ENDINGS.has(str(ending)):
				_line(group, tr(Words.ENDINGS[str(ending)]), "WarningLabel", prefix + "Ending")


## 「特性曲線」: what the readings of the newest wedge sheet give.
func _render_curve(bench: Dictionary) -> void:
	if tab != "photo" or curve_box == null: return
	View.clear(curve_box)
	var curve: Variant = bench.get("curve")
	if not curve is Dictionary: return
	if bool(curve.get("dry_plate", false)):
		var note := View.label(tr("adv_panel.note.dry_plate_speed"), "MutedLabel", true)
		note.name = "AdvDryPlateSpeedNote"
		curve_box.add_child(note)
	var rows := [["adv_panel.curve.fog", curve.get("fog"), "Fog"], ["adv_panel.curve.maximum", curve.get("d_max"), "Maximum"],
		["adv_panel.curve.gamma", curve.get("gamma"), "Gamma"], ["adv_panel.curve.speed", curve.get("speed_log_e"), "Speed"]]
	for row: Array in rows:
		if row[1] != null:
			_line(curve_box, tr(row[0]) % ("%.2f" % float(row[1])), "MonoLabel", "AdvCurve" + str(row[2]))
