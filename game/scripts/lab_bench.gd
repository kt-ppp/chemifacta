extends Control
## M5 presentation/controller. Chemistry and observations belong to LabSession.

const LabView = preload("res://scripts/research_notebook.gd")
const RoutesPanel = preload("res://scripts/routes_panel.gd")
const SAVE_PATH := "user://lab-experiment.json"
const SCENARIO := "free-bench-v1"
const SEED := 12345
const NotebookBench = preload("res://scripts/notebook_bench.gd")
const ResearchJobs = preload("res://scripts/research_jobs.gd")
const SandboxBar = preload("res://scripts/sandbox_bar.gd")
const COLORS := {
	"White": "#E4EAF1", "Colorless": "#93A1B0", "Unspecified": "#93A1B0",
	"Red": "#E3564C", "Orange": "#ED9247", "YellowOrange": "#F0B44A",
	"Yellow": "#E5D65D", "Green": "#6CC96B", "Blue": "#5FB4F0",
	"RedViolet": "#CE6DA6",
}
static var COLOR_NAMES: Dictionary:
	get:
		return {
			"White": str(TranslationServer.translate("lab_bench.color_names.white")), "Colorless": str(TranslationServer.translate("lab_bench.color_names.colorless")), "Unspecified": str(TranslationServer.translate("lab_bench.color_names.unspecified")),
			"Red": str(TranslationServer.translate("lab_bench.color_names.red")), "Orange": str(TranslationServer.translate("lab_bench.color_names.orange")), "YellowOrange": str(TranslationServer.translate("lab_bench.color_names.yellow_orange")),
			"Yellow": str(TranslationServer.translate("lab_bench.color_names.yellow")), "Green": str(TranslationServer.translate("lab_bench.color_names.green")), "Blue": str(TranslationServer.translate("lab_bench.color_names.blue")), "RedViolet": str(TranslationServer.translate("lab_bench.color_names.red_violet")), "Violet": str(TranslationServer.translate("lab_bench.color_names.violet")), "OrangeRed": str(TranslationServer.translate("lab_bench.color_names.orange_red")), "PaleGreen": str(TranslationServer.translate("lab_bench.color_names.pale_green")),
		}
static var NOTICE_TEXT: Dictionary:
	get:
		return {
			"QuantitativeAcidTrapStrippingRecovery": str(TranslationServer.translate("lab_bench.notice_text.quantitative_acid_trap_stripping_recovery")),
			"ApproximateModel": str(TranslationServer.translate("lab_bench.notice_text.approximate_model")),
			"NoKinetics": str(TranslationServer.translate("lab_bench.notice_text.no_kinetics")),
			"GasReactionsNotModeled": str(TranslationServer.translate("lab_bench.notice_text.gas_reactions_not_modeled")),
			"DryResidueUnidentified": str(TranslationServer.translate("lab_bench.notice_text.dry_residue_unidentified")),
			"IdealFilter": str(TranslationServer.translate("lab_bench.notice_text.ideal_filter")),
			"EvaporationApproximation": str(TranslationServer.translate("lab_bench.notice_text.evaporation_approximation")),
			"IndicatorProbeApproximation": str(TranslationServer.translate("lab_bench.notice_text.indicator_probe_approximation")),
			"EquilibriumUnavailable": str(TranslationServer.translate("lab_bench.notice_text.equilibrium_unavailable")),
			"PhUnavailable": str(TranslationServer.translate("lab_bench.notice_text.ph_unavailable")),
			"UncalibratedInstrument": str(TranslationServer.translate("lab_bench.notice_text.uncalibrated_instrument")),
			"ColorModelUnavailable": str(TranslationServer.translate("lab_bench.notice_text.color_model_unavailable")),
			"ReactionHeatUnevaluated": str(TranslationServer.translate("lab_bench.notice_text.reaction_heat_unevaluated")),
			"RetainedMotherLiquorApproximation": str(TranslationServer.translate("lab_bench.notice_text.retained_mother_liquor_approximation")),
			"WashDisplacementApproximation": str(TranslationServer.translate("lab_bench.notice_text.wash_displacement_approximation")),
			"FlameProbeApproximation": str(TranslationServer.translate("lab_bench.notice_text.flame_probe_approximation")),
			"ConcentratedSolutionExtrapolation": str(TranslationServer.translate("lab_bench.notice_text.concentrated_solution_extrapolation")),
		}

# Public integration/capture surface.
var session: RefCounted
var selected_id: String = "beaker-1"
var save_path: String = SAVE_PATH
var error_label: Label
var status_label: Label
var player_state: Dictionary = {}
var last_result: Dictionary = {}

var _vessels: Dictionary = {}
var _reagent_rows: VBoxContainer
var _apparatus_rows: VBoxContainer
var _indicator_rows: VBoxContainer
var _cards: GridContainer
var _selected_label: Label
var _detail_label: Label
var _measurements: VBoxContainer
var _time_label: Label
var _log_rows: VBoxContainer
var _log_scroll: ScrollContainer
var _log_count: Label
var _source: OptionButton
var _destination: OptionButton
var _filtrate: OptionButton
var _selection: OptionButton
var _instrument: OptionButton
var _indicator: OptionButton
var _amount: SpinBox
var _dispensing_tool: OptionButton
var _operation_pages: Array[Control] = []
var _tab_buttons: Array[Button] = []
var _experiment_menu: MenuButton
var _active_tab := 0
var _history_toggle: Button
var _history_scroll: ScrollContainer
var _warning_band: Label
var _expanded_log: Dictionary = {}
var _bath: SpinBox
var _power: SpinBox
var _tare: SpinBox
var _paper: OptionButton
var _filter_mode: OptionButton
var _wash_source: OptionButton
var _wash_waste: OptionButton
var _wash_amount: SpinBox
var _evap_seconds: SpinBox
var _evap_power: SpinBox
var _evap_water: SpinBox
var _heat_mode: OptionButton
var _heat_note: Label
var _bath_actions: HBoxContainer
var _stop_heat: Button
var _hint_band: HBoxContainer
var _actions: Array[Button] = []
var _ready_for_operations := false
var _notebook_forms: Node
## RT1b-2: the research draft (sandbox) and its controls.
var draft: Array = []
var _lab_choice: OptionButton
var _bench_choice: OptionButton
var _draft_rows: VBoxContainer
var _samples: SpinBox
var _estimate_parts: Label
var _estimate_total: Label
var _estimate_note: Label
var _estimate_materials: Label
var _bench_state: Label
var _clear_bench: Button
var _elsewhere: Label
var _transport: Button
var _request: Button
## UI3: the estimate and the request calculated off the main thread.
var _estimating := false
var requesting := false
## 「依頼の準備をしています…」 below the buttons while the start is prepared.
var _preparing: Label


class VesselSketch extends Control:
	var data: Dictionary = {}
	var solid_color := Color("93A1B0")

	func _draw() -> void:
		var outline := Color("93A1B0")
		var rect := Rect2(Vector2(size.x * 0.20, 3), Vector2(size.x * 0.60, size.y - 8))
		var appearance := str(data.get("appearance_kind", "Unobserved"))
		if str(data.get("role", "")) == "paper":
			var points := PackedVector2Array([
				rect.position, Vector2(rect.end.x, rect.position.y),
				Vector2(rect.get_center().x, rect.end.y),
			])
			draw_colored_polygon(points, Color("222A35"))
			points.append(points[0])
			draw_polyline(points, outline, 2, true)
			if appearance == "SolidPresent":
				_grains(Rect2(Vector2(rect.get_center().x - 7, rect.end.y - 20), Vector2(14, 12)))
			return
		var capacity := maxf(float(data.get("capacity_ml", 0)), 0.001)
		var fill := clampf(float(data.get("volume_ml", 0)) / capacity, 0, 1)
		if fill > 0:
			# Height is proportional to capacity; neutral gray denotes a liquid
			# boundary, not an invented color for an unknown solution.
			var height := (rect.size.y - 4) * fill
			var liquid := Rect2(Vector2(rect.position.x + 3, rect.end.y - 2 - height), Vector2(rect.size.x - 6, height))
			draw_rect(liquid, Color(outline, 0.10))
			if appearance == "Turbid":
				draw_rect(liquid, Color(solid_color, 0.38))
			draw_line(liquid.position, liquid.position + Vector2(liquid.size.x, 0), outline, 1.5, true)
		if appearance == "SolidPresent":
			_grains(Rect2(Vector2(rect.position.x + 5, rect.end.y - 10), Vector2(rect.size.x - 10, 7)))
		draw_polyline(PackedVector2Array([
			rect.position, Vector2(rect.position.x, rect.end.y), rect.end,
			Vector2(rect.end.x, rect.position.y),
		]), outline, 2, true)
		for tick in range(1, 5):
			var y := rect.end.y - (rect.size.y - 4) * float(tick) / 5.0
			draw_line(Vector2(rect.end.x - 7, y), Vector2(rect.end.x, y), outline, 1, true)

	func _grains(area: Rect2) -> void:
		# Fixed qualitative marks; no particle size/count or settling prediction.
		for index in range(11):
			var x := area.position.x + area.size.x * (float(index % 6) + 0.5) / 6.0
			var y := area.end.y - 1.5 - float(index / 6) * 4
			draw_circle(Vector2(x, y), 1.5, solid_color, true, -1, true)


func _ready() -> void:
	# PERF4b: the parts are added while the screen is hidden (docs/perf/PERF4.md 6).
	LabView.build_hidden(self, _build_screen)


func _build_screen() -> void:
	_build_ui()
	if not ClassDB.class_exists("LabSession"):
		_show_error(tr("lab_bench.ready.error"))
		_set_actions_enabled(false)
		return
	NotebookWorkspace.ensure_sessions()
	session = NotebookWorkspace.lab
	_notebook_forms = NotebookBench.new()
	_notebook_forms.bench = self
	add_child(_notebook_forms)
	_ready_for_operations = true
	_set_actions_enabled(true)
	if research_mode():
		SandboxWorkspace.session.research_sync_view(session)
		SandboxWorkspace.changed.connect(refresh_state)
	_accept_state(session.get_player_state())
	_set_status(tr("lab_bench.ready.text") if NotebookWorkspace.is_challenge() else tr("lab_bench.ready.text_2"))
	# PH3c: an experiment screen asked for from 「製法」.
	RoutesPanel.open_pending.call_deferred(self)


func _build_ui() -> void:
	var margin := MarginContainer.new()
	margin.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	for side in ["left", "top", "right", "bottom"]:
		margin.add_theme_constant_override("margin_" + side, 12)
	add_child(margin)
	preload("res://scripts/sandbox_bar.gd").install(self, "lab_bench", margin)
	var shell := VBoxContainer.new()
	margin.add_child(shell)
	_build_header(shell)
	if NotebookWorkspace.is_challenge() and not NotebookWorkspace.hints_closed:
		_hint_band = HBoxContainer.new()
		shell.add_child(_hint_band)
		var hint := _wrapped(tr("lab_bench.build_ui.hint"), "NoteLabel")
		_hint_band.add_child(hint)
		_compact(_button(_hint_band, tr("lab_bench.build_ui.button"), func():
			NotebookWorkspace.hints_closed = true
			_hint_band.hide()))
	var status_row := HBoxContainer.new()
	status_row.custom_minimum_size.y = 28
	shell.add_child(status_row)
	status_label = _label(tr("lab_bench.build_ui.status_label"), "MutedLabel")
	status_label.custom_minimum_size.x = 184
	status_row.add_child(status_label)
	error_label = _label("", "DangerLabel")
	error_label.name = "ErrorLabel"
	error_label.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	error_label.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	status_row.add_child(error_label)
	var body := HBoxContainer.new()
	body.size_flags_vertical = Control.SIZE_EXPAND_FILL
	# RT1b-3: with the draft column the vessel cards keep two readable columns.
	body.add_theme_constant_override("separation", 12 if _research_layout() else 16)
	if _research_layout():
		# RT1b-3.1: the draft column runs the full height on the right, beside
		# the bench and the notebook log, so its steps have room.
		var main := HBoxContainer.new()
		main.name = "ResearchLayout"
		main.size_flags_vertical = Control.SIZE_EXPAND_FILL
		main.add_theme_constant_override("separation", 12)
		shell.add_child(main)
		var left := VBoxContainer.new()
		left.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		left.size_flags_vertical = Control.SIZE_EXPAND_FILL
		main.add_child(left)
		left.add_child(body)
		_build_library(body)
		_build_bench(body)
		_build_operations(body)
		_build_notebook(left)
		_build_draft(main)
		return
	shell.add_child(body)
	_build_library(body)
	_build_bench(body)
	_build_operations(body)
	_build_notebook(shell)


func _build_header(parent: Control) -> void:
	var row := HBoxContainer.new()
	row.name = "BenchHeader"
	parent.add_child(row)
	NotebookBench.View.screen_title(row, tr("lab_bench.build_header.label"))
	if SandboxWorkspace.active and SandboxWorkspace.research_time:
		_build_research_header(row)
	var spacer := Control.new()
	spacer.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	row.add_child(spacer)
	_build_experiment_menu(row)
	_button(row, tr("lab_bench.build_header.button_3"), func():
		if NotebookWorkspace.is_challenge():
			var result: Dictionary = NotebookWorkspace.save_workspace()
			if result.get("ok", false):
				_set_status(tr("lab_bench.build_header.text"))
			else:
				_show_result_error(result)
		else:
			save_experiment(), false, "SaveExperiment")
	_button(row, tr("lab_bench.build_header.button_4"), func():
		if NotebookWorkspace.is_challenge():
			var result: Dictionary = NotebookWorkspace.load_workspace()
			if result.get("ok", false):
				session = NotebookWorkspace.lab
				_expanded_log.clear()
				refresh_state()
				_set_status(tr("lab_bench.build_header.text_2"))
			else:
				_show_result_error(result)
		else:
			load_experiment(), false, "LoadExperiment")
	_button(row, tr("lab_bench.build_header.button_5"), _reset_experiment, false, "ResetExperiment")


## UI4: the experiment screens, in the order of the former header buttons:
## [item name, catalog key of the item's text, panel script ("" = the formula
## lab scene)]. The item names are the former buttons' node names.
const EXPERIMENT_SCREENS: Array = [
	["OpenAmmoniaRecovery", "lab_bench.build_header.button", "res://scripts/recovery_panel.gd"],
	["OpenSulfuricAcid", "sulfuric_panel.title", "res://scripts/sulfuric_panel.gd"],
	["OpenMetallurgy", "metallurgy_panel.title", "res://scripts/metallurgy_panel.gd"],
	["OpenCeramics", "ceramics_panel.title", "res://scripts/ceramics_panel.gd"],
	["OpenSoap", "soap_panel.title", "res://scripts/soap_panel.gd"],
	["OpenFertilizer", "fertilizer_panel.title", "res://scripts/fertilizer_panel.gd"],
	["OpenWater", "water_panel.title", "res://scripts/water_panel.gd"],
	["OpenElectro", "elec_panel.title", "res://scripts/elec_panel.gd"],
	["OpenOrganic", "organic_panel.title", "res://scripts/organic_panel.gd"],
	["OpenHighPressure", "hp_panel.title", "res://scripts/high_pressure_panel.gd"],
	["OpenPolymer", "polymer_panel.title", "res://scripts/polymer_panel.gd"],
	["OpenPetroleum", "petroleum_lab.title", "res://scripts/petroleum_lab_panel.gd"],
	["OpenFermentation", "ferm_panel.title", "res://scripts/fermentation_panel.gd"],
	["OpenPharma", "ferm2_panel.title.pharma", "res://scripts/ferm2_panel.gd"],
	["OpenFood", "ferm2_panel.title.food", "res://scripts/ferm2_food_panel.gd"],
	["OpenChemistry", "chem_panel.title", "res://scripts/chem_panel.gd"],
	["OpenFormulaLab", "lab_bench.build_header.button_2", ""],
]


## UI4: one 「実験の画面 ▾」 menu instead of a button per screen, so the header
## fits 1280 px at the theme's own sizes. Mouse: click, then the item;
## keyboard: focus, Enter, arrows, Enter.
func _build_experiment_menu(row: HBoxContainer) -> void:
	_experiment_menu = MenuButton.new()
	_experiment_menu.name = "ExperimentScreens"
	_experiment_menu.text = tr("lab_bench.build_header.experiment_screens")
	_experiment_menu.flat = false
	_experiment_menu.focus_mode = Control.FOCUS_ALL
	row.add_child(_experiment_menu)
	var popup := _experiment_menu.get_popup()
	for index in range(EXPERIMENT_SCREENS.size()):
		popup.add_item(tr(EXPERIMENT_SCREENS[index][1]), index)
		popup.set_item_metadata(index, EXPERIMENT_SCREENS[index][0])
	popup.id_pressed.connect(_open_experiment_screen)


func _open_experiment_screen(id: int) -> void:
	if id < 0 or id >= EXPERIMENT_SCREENS.size():
		return
	var script_path: String = EXPERIMENT_SCREENS[id][2]
	if script_path.is_empty():
		get_tree().change_scene_to_file("res://scenes/formula_lab.tscn")
	else:
		load(script_path).open(self, "lab")


func _build_library(parent: Control) -> void:
	var content := _panel(parent, tr("lab_bench.build_library.content"), 210 if _research_layout() else 232)
	content.add_child(_label(tr("lab_bench.build_library.label"), "NoteLabel"))
	var scroll := _scroll(content)
	scroll.name = "ReagentShelfScroll"
	scroll.follow_focus = true
	var rows := _column(scroll)
	rows.add_child(_label(tr("lab_bench.build_library.label_2"), "SectionTitle"))
	_reagent_rows = _column(rows)
	rows.add_child(HSeparator.new())
	rows.add_child(_label(tr("lab_bench.build_library.label_3"), "SectionTitle"))
	_apparatus_rows = _column(rows)
	rows.add_child(HSeparator.new())
	rows.add_child(_label(tr("lab_bench.build_library.label_4"), "SectionTitle"))
	_indicator_rows = _column(rows)
	content.add_child(_wrapped(tr("lab_bench.build_library.text"), "NoteLabel"))


func _build_bench(parent: Control) -> void:
	var content := _panel(parent, tr("lab_bench.build_bench.content"))
	content.add_theme_constant_override("separation", 4)
	content.get_parent().size_flags_horizontal = Control.SIZE_EXPAND_FILL
	var heading: Label = content.get_child(0)
	content.remove_child(heading)
	var controls := HBoxContainer.new()
	content.add_child(controls)
	controls.add_child(heading)
	var spacer := Control.new()
	spacer.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	controls.add_child(spacer)
	_compact(_button(controls, tr("lab_bench.build_bench.button"), func(): _notebook_forms.record_dialog(), true, "RecordNotebook"))
	_compact(_button(controls, tr("lab_bench.build_bench.button_2"), func(): perform({"Mix": {"vessel": selected_id}}), false, "MixButton"))
	_compact(_button(controls, tr("lab_bench.build_bench.button_3"), func(): perform({"Observe": {"vessel": selected_id}}), false, "ObserveButton"))
	var scroll := _scroll(content)
	scroll.name = "VesselScroll"
	_cards = GridContainer.new()
	_cards.name = "VesselCards"
	_cards.columns = 2
	_cards.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	scroll.add_child(_cards)
	content.add_child(_wrapped(tr("lab_bench.build_bench.text"), "NoteLabel"))
	var notebook_tools := HBoxContainer.new()
	content.add_child(notebook_tools)
	_compact(_button(notebook_tools, tr("lab_bench.build_bench.button_4"), func(): _notebook_forms.record_dialog(true), false, "SaveTemplate"))
	_compact(_button(notebook_tools, tr("lab_bench.build_bench.button_5"), func(): _notebook_forms.derive_dialog(), false, "DeriveTemplate"))


func _build_operations(parent: Control) -> void:
	var content := _panel(parent, tr("lab_bench.build_operations.content"), 330 if _research_layout() else 344)
	content.add_theme_constant_override("separation", 4)
	var heading: Label = content.get_child(0)
	_selected_label = heading
	_selected_label.name = "SelectedVessel"
	_detail_label = _wrapped("—", "MonoLabel")
	_detail_label.add_theme_font_size_override("font_size", 12)
	content.add_child(_detail_label)
	var tabs := HBoxContainer.new()
	tabs.name = "OperationTabs"
	tabs.add_theme_constant_override("separation", 4)
	content.add_child(tabs)
	for index in range(3):
		var button := _button(tabs, [tr("lab_bench.build_operations.button"), tr("lab_bench.build_operations.button_2"), tr("lab_bench.build_operations.button_3")][index], _show_operation_tab.bind(index))
		_compact(button)
		button.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		button.toggle_mode = true
		_tab_buttons.append(button)
	var pages := VBoxContainer.new()
	pages.size_flags_vertical = Control.SIZE_EXPAND_FILL
	content.add_child(pages)
	var transfer := _operation_page(pages, "TransferPage")
	_source = _option(transfer, tr("lab_bench.build_operations.option"), "SourceVessel")
	_destination = _option(transfer, tr("lab_bench.build_operations.option_2"), "DestinationVessel")
	_selection = _option(transfer, tr("lab_bench.build_operations.option_3"), "TransferSelection")
	for entry in [[tr("lab_bench.build_operations.text"), "Liquid"], [tr("lab_bench.build_operations.text_2"), "Solid"], [tr("lab_bench.build_operations.text_3"), "Suspension"]]:
		_add_option(_selection, entry[0], entry[1])
	_dispensing_tool = _option(transfer, tr("lab_bench.build_operations.option_4"), "DispensingTool")
	for entry in [[tr("lab_bench.build_operations.text_4"), "cylinder"], [tr("lab_bench.build_operations.text_5"), "pipette"], [tr("lab_bench.build_operations.text_6"), "dropper"], [tr("lab_bench.build_operations.text_7"), "mass"]]:
		_add_option(_dispensing_tool, entry[0], entry[1])
	_dispensing_tool.tooltip_text = tr("lab_bench.build_operations.dispensing_tool_tooltip_text")
	_amount = _spin(transfer, tr("lab_bench.build_operations.amount"), "mL", 0.01, 100, 0.01, 10, "TransferAmount")
	_dispensing_tool.item_selected.connect(func(_index: int): _sync_dispensing_tool())
	var filter_fields := _column(transfer)
	filter_fields.name = "FilterFields"
	filter_fields.visible = false
	filter_fields.add_theme_constant_override("separation", 4)
	_filtrate = _option(filter_fields, tr("lab_bench.build_operations.option_5"), "FiltrateVessel")
	_paper = _option(filter_fields, tr("lab_bench.build_operations.option_6"), "FilterPaper")
	_filter_mode = _option(filter_fields, tr("lab_bench.build_operations.option_7"), "FilterMode")
	_add_option(_filter_mode, tr("lab_bench.build_operations.option_8"), "wet")
	_add_option(_filter_mode, tr("lab_bench.build_operations.option_9"), "ideal")
	if not NotebookWorkspace.is_challenge():
		_filter_mode.select(1)
	_compact(_button(filter_fields, tr("lab_bench.build_operations.button_4"), _filter, false, "FilterButton"))
	filter_fields.add_child(_wrapped(tr("lab_bench.build_operations.text_8"), "WarningLabel"))
	filter_fields.add_child(_wrapped(tr("lab_bench.build_operations.text_9"), "NoteLabel"))
	_wash_source = _option(filter_fields, tr("lab_bench.build_operations.option_10"), "WashSource")
	_wash_waste = _option(filter_fields, tr("lab_bench.build_operations.option_11"), "WashWaste")
	_wash_amount = _spin(filter_fields, tr("lab_bench.build_operations.wash_amount"), "mL", 0.01, 100, 0.01, 4, "WashAmount")
	_compact(_button(filter_fields, tr("lab_bench.build_operations.button_5"), _wash, false, "WashCrystalsButton"))
	var transfer_actions := HBoxContainer.new()
	_operation_pages[0].add_child(transfer_actions)
	var transfer_button := _button(transfer_actions, tr("lab_bench.build_operations.button_6"), _transfer, true, "TransferButton")
	transfer_button.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_compact(transfer_button)
	_compact(_button(transfer_actions, tr("lab_bench.build_operations.button_7"), _toggle_filter, false, "FilterToggle"))
	var heat := _operation_page(pages, "HeatingPage")
	_heat_mode = _option(heat, tr("lab_bench.build_operations.option_12"), "HeatingMode")
	for entry in [[tr("lab_bench.build_operations.text_10"), "heater"], [tr("lab_bench.build_operations.text_11"), "evaporate"], [tr("lab_bench.build_operations.text_12"), "evaporate_amount"], [tr("lab_bench.build_operations.text_13"), "dry"]]:
		_add_option(_heat_mode, entry[0], entry[1])
	_heat_mode.item_selected.connect(func(_index: int): _sync_heat_mode())
	_evap_water = _spin(heat, tr("lab_bench.build_operations.evap_water"), "mL", 0.01, 5000, 0.01, 10, "EvaporationWater")
	_evap_seconds = _spin(heat, tr("lab_bench.build_operations.evap_seconds"), "s", 0.01, 86400, 1, 60, "EvaporationSeconds")
	_evap_power = _spin(heat, tr("lab_bench.build_operations.evap_power"), "W", 0.01, 100000, 1, 1000, "EvaporationPower")
	_bath = _spin(heat, tr("lab_bench.build_operations.bath"), "°C", 15, 35, 0.1, 25, "BathTemperature")
	var bath_row := HBoxContainer.new()
	_bath_actions = bath_row
	heat.add_child(bath_row)
	_compact(_button(bath_row, tr("lab_bench.build_operations.button_8"), func(): perform({"SetBath": {"vessel": selected_id, "temperature_k": _bath.value + 273.15}})))
	_compact(_button(bath_row, tr("lab_bench.build_operations.button_9"), func(): perform({"SetBath": {"vessel": selected_id, "temperature_k": null}})))
	_power = _spin(heat, tr("lab_bench.build_operations.power"), "W", 0, 100, 1, 10, "HeaterPower")
	_heat_note = _wrapped("", "NoteLabel")
	heat.add_child(_heat_note)
	var heat_row := HBoxContainer.new()
	_operation_pages[1].add_child(heat_row)
	_compact(_button(heat_row, tr("lab_bench.build_operations.button_10"), _heat_action, true, "SetHeaterButton"))
	_stop_heat = _button(heat_row, tr("lab_bench.build_operations.button_11"), func(): _set_heater(0), false, "StopHeaterButton")
	_compact(_stop_heat)
	_sync_heat_mode()
	var measure := _operation_page(pages, "MeasurementPage")
	_instrument = _option(measure, tr("lab_bench.build_operations.option_13"), "Instrument")
	_tare = _spin(measure, tr("lab_bench.build_operations.tare"), "g", 0, 10000, 0.01, 0, "MeasurementTare")
	_instrument.item_selected.connect(func(_index: int): _sync_tare())
	_indicator = _option(measure, tr("lab_bench.build_library.label_4"), "Indicator")
	_compact(_button(measure, tr("lab_bench.build_operations.button_12"), _indicate, false, "IndicateButton"))
	_compact(_button(measure, tr("lab_bench.build_operations.button_13"), func(): perform({"FlameTest": {"vessel": selected_id}}), false, "FlameTestButton"))
	# Keep the explanation outside the scrolling fields so it stays fully readable.
	var indicator_note := _wrapped(tr("lab_bench.build_operations.indicator_note"), "WarningLabel")
	indicator_note.name = "IndicatorProbeNote"
	_operation_pages[2].add_child(indicator_note)
	_compact(_button(_operation_pages[2], tr("lab_bench.build_operations.button_14"), _measure, true, "MeasureButton"))
	_history_toggle = _button(content, tr("lab_bench.build_operations.button_15"), _toggle_history, false, "MeasurementHistoryToggle")
	_compact(_history_toggle)
	_history_toggle.tooltip_text = tr("lab_bench.build_operations.history_toggle_tooltip_text")
	_history_scroll = _scroll(content)
	_history_scroll.custom_minimum_size.y = 76
	_history_scroll.size_flags_vertical = Control.SIZE_FILL
	_history_scroll.visible = false
	_measurements = _column(_history_scroll)
	_measurements.add_theme_constant_override("separation", 4)
	_show_operation_tab(0)


func _operation_page(parent: Control, node_name: String) -> VBoxContainer:
	var page := _column(parent)
	page.name = node_name
	page.size_flags_vertical = Control.SIZE_EXPAND_FILL
	page.add_theme_constant_override("separation", 4)
	_operation_pages.append(page)
	var scroll := _scroll(page)
	scroll.follow_focus = true
	var fields := _column(scroll)
	fields.add_theme_constant_override("separation", 4)
	return fields


func _show_operation_tab(index: int) -> void:
	_active_tab = index
	for page in range(_operation_pages.size()):
		_operation_pages[page].visible = page == index
	for button in range(_tab_buttons.size()):
		_tab_buttons[button].set_pressed_no_signal(button == index)


func _toggle_history() -> void:
	_history_scroll.visible = not _history_scroll.visible
	_update_history_heading()


func _update_history_heading() -> void:
	var count := int(_measurements.get_meta("reading_count", 0))
	_history_toggle.text = ("▾" if _history_scroll.visible else "▸") + tr("lab_bench.update_history_heading.text") % count


func _toggle_filter() -> void:
	var fields: Control = _filtrate.get_parent().get_parent()
	fields.visible = not fields.visible
	var toggle: Button = find_child("FilterToggle", true, false)
	toggle.text = tr("lab_bench.toggle_filter.toggle_text") if fields.visible else tr("lab_bench.build_operations.button_7")
	if fields.visible:
		_reveal_filter.call_deferred(fields)


func _reveal_filter(fields: Control) -> void:
	if not is_inside_tree():
		return
	var tree := get_tree()
	await tree.process_frame
	await tree.process_frame
	if not is_inside_tree() or not is_instance_valid(fields):
		return
	var scroll: ScrollContainer = fields.get_parent().get_parent()
	scroll.ensure_control_visible(find_child("FilterButton", true, false))


func _build_notebook(parent: Control) -> void:
	var panel := PanelContainer.new()
	panel.custom_minimum_size.y = 236
	parent.add_child(panel)
	var rows := VBoxContainer.new()
	rows.add_theme_constant_override("separation", 4)
	panel.add_child(rows)
	var header := HBoxContainer.new()
	rows.add_child(header)
	header.add_child(_label(tr("lab_bench.build_notebook.label"), "SectionTitle"))
	_log_count = _label(tr("lab_bench.build_notebook.log_count"), "NoteLabel")
	header.add_child(_log_count)
	var spacer := Control.new()
	spacer.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	header.add_child(spacer)
	_time_label = _label("t = 0 s", "MonoLabel")
	_time_label.name = "ElapsedTime"
	header.add_child(_time_label)
	header.add_child(_label(tr("lab_bench.build_notebook.label_2"), "NoteLabel"))
	for seconds: int in [1, 10, 60, 600]:
		_compact(_button(header, "+%d s" % seconds, _advance.bind(seconds), false, "Advance%d" % seconds))
	_log_scroll = _scroll(rows)
	_log_scroll.name = "ChronologicalLog"
	_log_scroll.follow_focus = true
	_log_rows = _column(_log_scroll)
	_log_rows.add_theme_constant_override("separation", 0)
	_warning_band = _label("", "WarningLabel")
	_warning_band.name = "ModelWarningBand"
	_warning_band.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	rows.add_child(_warning_band)


func perform(operation: Dictionary) -> Dictionary:
	if session == null or not _ready_for_operations:
		return _failure(tr("lab_bench.perform.error"))
	if research_mode():
		return add_draft(operation)
	last_result = SandboxWorkspace.perform_lab(operation)
	if not last_result.get("ok", false):
		_show_result_error(last_result)
		return last_result
	_accept_state(last_result)
	_set_status(tr("lab_bench.perform.text"))
	_scroll_log_to_end.call_deferred()
	return last_result


func _scroll_log_to_end() -> void:
	# The player can navigate away before the deferred layout pass runs.
	if not is_inside_tree():
		return
	var tree := get_tree()
	await tree.process_frame
	await tree.process_frame
	if is_inside_tree() and is_instance_valid(_log_scroll):
		_log_scroll.scroll_vertical = int(_log_scroll.get_v_scroll_bar().max_value)


func refresh_state() -> void:
	if session == null:
		return
	if research_mode():
		SandboxWorkspace.session.research_sync_view(session)
	var response: Dictionary = session.get_player_state()
	if not response.get("ok", false):
		_show_result_error(response)
		return
	_accept_state(response)


func select_vessel(id: String) -> void:
	if not _vessels.has(id):
		return
	selected_id = id
	_render_selection()
	for button: Button in _cards.get_children():
		button.set_pressed_no_signal(str(button.get_meta("vessel_id", "")) == id)
	for button: Button in _reagent_rows.get_children():
		button.set_pressed_no_signal(str(button.get_meta("vessel_id", "")) == id)
	_select_option(_destination, id)
	if str(_vessels[id].get("role", "")) == "reagent":
		_select_option(_source, id)
		_select_option(_destination, "beaker" if NotebookWorkspace.is_challenge() else "beaker-1")


## TUT3 (docs/design/ph3i-materials-and-tut3.md 3): what the tutorial's checks
## read of the bench. A sample is a vessel of the shelf named 「試料…」; an empty
## beaker is a beaker of the bench with nothing in it.
func tutorial_check(check_name: String) -> bool:
	match check_name:
		"bench_source_sample":
			return _is_sample(_option_value(_source))
		"bench_destination_empty":
			return _is_empty_beaker(_option_value(_destination))
		"bench_observe_drafted":
			return draft.any(func(operation: Dictionary) -> bool:
				return operation.has("Observe") and _is_sample(str(operation.Observe.get("vessel", ""))))
		"bench_transfer_drafted":
			return draft.any(func(operation: Dictionary) -> bool:
				for key: String in ["Transfer", "WeighAdd"]:
					if operation.has(key):
						return _is_sample(str(operation[key].get("from", ""))) and _is_empty_beaker(str(operation[key].get("to", "")))
				return false)
	return false


func _is_sample(id: String) -> bool:
	return _vessels.has(id) and str(_vessels[id].get("role", "")) == "reagent" and id.begins_with("unknown-")


func _is_empty_beaker(id: String) -> bool:
	return _vessels.has(id) and str(_vessels[id].get("role", "")) == "bench" and id.begins_with("beaker") \
		and float(_vessels[id].get("volume_ml", 0.0)) <= 1e-9


func save_experiment() -> Dictionary:
	if session == null or not _ready_for_operations:
		return _failure(tr("lab_bench.save_experiment.error"))
	var response: Dictionary = session.export_record_json()
	if not response.get("ok", false):
		_show_result_error(response)
		return response
	var record: String = str(response.get("json", ""))
	if record.is_empty():
		return _failure(tr("lab_bench.save_experiment.error_2"))
	var file := FileAccess.open(save_path, FileAccess.WRITE)
	if file == null:
		return _failure(tr("lab_bench.save_experiment.error_3"))
	file.store_string(record)
	file.flush()
	var write_error := file.get_error()
	file.close()
	if write_error != OK:
		return _failure(tr("lab_bench.save_experiment.error_4"))
	_set_status(tr("lab_bench.save_experiment.text"))
	return {"ok": true, "path": save_path}


func load_experiment() -> Dictionary:
	if session == null:
		return _failure(tr("lab_bench.perform.error"))
	if not FileAccess.file_exists(save_path):
		return _failure(tr("lab_bench.load_experiment.error"))
	var file := FileAccess.open(save_path, FileAccess.READ)
	if file == null:
		return _failure(tr("lab_bench.load_experiment.error_2"))
	var record := file.get_as_text()
	var read_error := file.get_error()
	file.close()
	if read_error != OK and read_error != ERR_FILE_EOF:
		return _failure(tr("lab_bench.load_experiment.error_3"))
	_expanded_log.clear()
	last_result = session.replay_record_json(record)
	if not last_result.get("ok", false):
		_show_result_error(last_result)
		return last_result
	_ready_for_operations = true
	_set_actions_enabled(true)
	_accept_state(last_result)
	NotebookWorkspace.active_template = 0
	_set_status(tr("lab_bench.load_experiment.text"))
	return last_result


func _reset_experiment() -> void:
	if session == null:
		return
	var scenario_id: String = "sandbox-lab-v1" if SandboxWorkspace.active else ("salt-lake-v1" if NotebookWorkspace.is_challenge() else SCENARIO)
	# NOTE2d: a reset is the bench's next experiment (its next number), so
	# the same steps again are another sample.
	last_result = session.reset_scenario(scenario_id, SEED)
	if not last_result.get("ok", false):
		_show_result_error(last_result)
		_set_actions_enabled(false)
		return
	selected_id = "unknown-a" if NotebookWorkspace.is_challenge() else "beaker-1"
	NotebookWorkspace.active_template = 0
	_expanded_log.clear()
	_ready_for_operations = true
	_set_actions_enabled(true)
	_accept_state(last_result)
	_set_status("" if SandboxWorkspace.active else (tr("lab_bench.ready.text") if NotebookWorkspace.is_challenge() else tr("lab_bench.ready.text_2")))


func _accept_state(response: Dictionary) -> void:
	var state: Dictionary = response.get("state", response)
	if not state.has("vessels"):
		_show_error(tr("lab_bench.accept_state.error"))
		return
	player_state = state
	var heaters: Array = state.get("heaters", [])
	if not heaters.is_empty():
		_power.max_value = float(heaters[0].maximum_power_w)
	_vessels.clear()
	for vessel: Dictionary in state.get("vessels", []):
		_vessels[str(vessel.id)] = vessel
	if not _vessels.has(selected_id):
		selected_id = "unknown-a" if _vessels.has("unknown-a") else "beaker-1"
	# PERF4b: the boxes these rebuild are hidden meanwhile (docs/perf/PERF4.md 6).
	LabView.build_hidden([_reagent_rows, _apparatus_rows, _indicator_rows, _cards, _measurements, _log_rows], _render_state)
	_time_label.text = "t = %.0f s" % float(state.get("elapsed_s", 0))
	_render_research()


func _render_state() -> void:
	_render_library()
	_render_cards()
	_render_options()
	_render_selection()
	_render_log()


func _render_library() -> void:
	_clear(_reagent_rows)
	_clear(_apparatus_rows)
	_clear(_indicator_rows)
	for vessel: Dictionary in player_state.get("vessels", []):
		if str(vessel.get("role", "")) != "reagent":
			continue
		var id := str(vessel.id)
		var button := Button.new()
		var reagent_text := "%s\n%.1f mL" % [str(vessel.label), float(vessel.get("volume_ml", 0))]
		button.name = "Reagent_" + id
		button.alignment = HORIZONTAL_ALIGNMENT_LEFT
		button.custom_minimum_size.y = 68
		button.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		# Long reagent names wrap onto a second line instead of being trimmed.
		button.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		button.toggle_mode = true
		button.set_pressed_no_signal(id == selected_id)
		button.set_meta("vessel_id", id)
		button.tooltip_text = str(vessel.label) + "\n" + str(vessel.get("appearance", ""))
		button.pressed.connect(select_vessel.bind(id))
		_reagent_rows.add_child(button)
		button.text = reagent_text
	for instrument: Dictionary in player_state.get("instruments", []):
		_apparatus_rows.add_child(_label(tr("lab_bench.render_library.instrument_item") % str(instrument.label), "MutedLabel"))
	_apparatus_rows.add_child(_label(tr("lab_bench.render_library.label"), "MutedLabel"))
	_apparatus_rows.add_child(_label(tr("lab_bench.render_library.label_2"), "MutedLabel"))
	for indicator: Dictionary in player_state.get("indicators", []):
		var button := Button.new()
		button.alignment = HORIZONTAL_ALIGNMENT_LEFT
		button.pressed.connect(_choose_indicator.bind(str(indicator.id)))
		_indicator_rows.add_child(button)
		button.text = str(indicator.label)


func _render_cards() -> void:
	_clear(_cards)
	for vessel: Dictionary in player_state.get("vessels", []):
		if str(vessel.get("role", "")) == "reagent":
			continue
		var id := str(vessel.id)
		var button := Button.new()
		button.name = "Vessel_" + id
		button.custom_minimum_size = Vector2(0, 128)
		button.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		button.toggle_mode = true
		button.set_pressed_no_signal(id == selected_id)
		button.set_meta("vessel_id", id)
		button.tooltip_text = "%s：%s" % [str(vessel.label), str(vessel.get("appearance", ""))]
		button.pressed.connect(select_vessel.bind(id))
		_cards.add_child(button)
		var margin := MarginContainer.new()
		margin.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
		for side in ["left", "right", "top", "bottom"]:
			margin.add_theme_constant_override("margin_" + side, 8)
		button.add_child(margin)
		var rows := VBoxContainer.new()
		rows.add_theme_constant_override("separation", 4)
		margin.add_child(rows)
		var header := HBoxContainer.new()
		rows.add_child(header)
		var title := _label(str(vessel.label), "SectionTitle")
		title.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		title.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
		header.add_child(title)
		var sketch := VesselSketch.new()
		sketch.data = vessel
		sketch.custom_minimum_size = Vector2(64 if _research_layout() else 80, 60)
		sketch.solid_color = _color(str(vessel.get("appearance_color", "Unspecified")))
		var middle := HBoxContainer.new()
		rows.add_child(middle)
		middle.add_child(sketch)
		var values := _column(middle)
		values.add_theme_constant_override("separation", 0)
		var volume := _label("≈ %.1f mL" % _clean_zero(float(vessel.get("volume_ml", 0))), "MonoLabel")
		volume.add_theme_font_size_override("font_size", 16)
		values.add_child(volume)
		volume.tooltip_text = tr("lab_bench.render_cards.volume_tooltip_text") % float(vessel.get("capacity_ml", 0))
		values.add_child(_label("≈ %.1f °C" % (float(vessel.get("temperature_k", 273.15)) - 273.15), "MonoLabel"))
		var bath := tr("lab_bench.render_cards.bath")
		if vessel.get("bath_k") != null:
			bath = tr("lab_bench.render_cards.bath_2") % (float(vessel.bath_k) - 273.15)
		var heating := _label("%s ／ %.0f W" % [bath, _clean_zero(float(vessel.get("heater_w", 0)))], "MonoLabel")
		heating.add_theme_font_size_override("font_size", 11 if _research_layout() else 12)
		values.add_child(heating)
		var appearance_text := str(vessel.get("appearance", tr("lab_bench.render_cards.appearance_text")))
		var appearance_color := str(vessel.get("appearance_color", "Unspecified"))
		if appearance_color != "Unspecified":
			appearance_text += " ／ " + _color_name(appearance_color)
		if vessel.get("indicator_color") != null:
			appearance_text += tr("lab_bench.render_cards.text") + _color_name(str(vessel.indicator_color))
		var appearance := _label(appearance_text, "NoteLabel")
		appearance.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
		rows.add_child(appearance)
		button.tooltip_text += "\n" + appearance_text + "\n" + heating.text
		_mouse_passthrough(margin)


func _render_options() -> void:
	var previous_source := _option_value(_source)
	var previous_destination := _option_value(_destination)
	var previous_filtrate := _option_value(_filtrate)
	_source.clear()
	_destination.clear()
	_filtrate.clear()
	for vessel: Dictionary in player_state.get("vessels", []):
		var id := str(vessel.id)
		if str(vessel.get("role", "")) == "paper":
			continue
		_add_option(_source, str(vessel.label), id)
		_add_option(_destination, str(vessel.label), id)
		if str(vessel.get("role", "")) == "bench":
			_add_option(_filtrate, str(vessel.label), id)
	_select_option(_source, previous_source if not previous_source.is_empty() else "silver")
	_select_option(_destination, previous_destination if not previous_destination.is_empty() else "beaker-1")
	_select_option(_filtrate, previous_filtrate if not previous_filtrate.is_empty() else "beaker-2")
	for pair in [[_paper, "paper", "paper"], [_wash_source, "reagent", "saturated-brine"], [_wash_waste, "bench", "waste"]]:
		var option: OptionButton = pair[0]
		var previous := _option_value(option)
		option.clear()
		for vessel: Dictionary in player_state.get("vessels", []):
			if str(vessel.get("role", "")) == pair[1] or (option == _wash_source and str(vessel.get("role", "")) == "bench"):
				_add_option(option, str(vessel.label), str(vessel.id))
		_select_option(option, previous if not previous.is_empty() else pair[2])
	var previous_instrument := _option_value(_instrument)
	_instrument.clear()
	for instrument: Dictionary in player_state.get("instruments", []):
		_add_option(_instrument, str(instrument.label), str(instrument.id))
	_select_option(_instrument, previous_instrument)
	_sync_tare()
	var previous_indicator := _option_value(_indicator)
	_indicator.clear()
	for indicator: Dictionary in player_state.get("indicators", []):
		_add_option(_indicator, str(indicator.label), str(indicator.id))
	_select_option(_indicator, previous_indicator)


func _render_selection() -> void:
	if not _vessels.has(selected_id):
		return
	var vessel: Dictionary = _vessels[selected_id]
	_selected_label.text = str(vessel.label)
	_selected_label.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	var bath := tr("lab_bench.render_cards.bath")
	if vessel.get("bath_k") != null:
		bath = tr("lab_bench.render_cards.bath_2") % (float(vessel.bath_k) - 273.15)
	_detail_label.text = "≈ %.1f / %.0f mL · ≈ %.1f °C\n%s · %.0f W · %s" % [
		_clean_zero(float(vessel.get("volume_ml", 0))), float(vessel.get("capacity_ml", 0)),
		float(vessel.get("temperature_k", 273.15)) - 273.15, bath,
		_clean_zero(float(vessel.get("heater_w", 0))), str(vessel.get("appearance", tr("lab_bench.render_cards.appearance_text"))),
	]
	_detail_label.tooltip_text = _detail_label.text + tr("lab_bench.render_selection.tooltip")
	_clear(_measurements)
	var count := 0
	var log_entries: Array = player_state.get("log", [])
	for index in range(log_entries.size() - 1, -1, -1):
		var report: Dictionary = log_entries[index].get("report", {})
		for reading: Dictionary in report.get("measurements", []):
			if str(reading.get("vessel", "")) == selected_id and count < 3:
				var label := _wrapped(_measurement_text(reading), "MonoLabel")
				label.add_theme_font_size_override("font_size", 12)
				label.tooltip_text = _measurement_tooltip(reading)
				_measurements.add_child(label)
				count += 1
	if count == 0:
		_measurements.add_child(_label(tr("lab_bench.render_selection.label"), "NoteLabel"))
	_measurements.set_meta("reading_count", count)
	_update_history_heading()


func _entry_notices(entry: Dictionary) -> Array:
	var notices: Array = entry.get("report", {}).get("notices", []).duplicate(true)
	var operation: Dictionary = entry.get("operation", {})
	if operation.has("Transfer") or operation.has("WeighAdd"):
		notices.append("IdealDispensingUI")
	return notices


func _notice_key(notice: Variant) -> String:
	return JSON.stringify(notice)


func _render_log() -> void:
	_clear(_log_rows)
	var entries: Array = player_state.get("log", [])
	_log_count.text = tr("lab_bench.render_log.log_count_text") % entries.size()
	var seen: Dictionary = {}
	var warnings: Array[String] = []
	for index in range(entries.size()):
		var entry: Dictionary = entries[index]
		var report: Dictionary = entry.get("report", {})
		var notices := _entry_notices(entry)
		var first_notices: Array[String] = []
		var distinct: Dictionary = {}
		for notice: Variant in notices:
			var key := _notice_key(notice)
			if distinct.has(key):
				continue
			distinct[key] = true
			if not seen.has(key):
				seen[key] = true
				var text := _notice_text(notice)
				first_notices.append(tr("lab_bench.render_log.text") + text)
				warnings.append(text)
		var row := _column(_log_rows)
		row.add_theme_constant_override("separation", 0)
		var button := Button.new()
		button.name = "LogEntry%d" % index
		button.set_meta("entry_index", index)
		button.text = "%s [%03d]  t = %.0f s   %s%s" % [
			"▾" if _expanded_log.has(index) else "▸", index + 1, float(report.get("time_s", 0)),
			_entry_summary(entry), "  △ %d" % distinct.size() if not distinct.is_empty() else "",
		]
		button.alignment = HORIZONTAL_ALIGNMENT_LEFT
		button.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
		button.add_theme_font_override("font", theme.get_font("font", "MonoLabel"))
		_compact(button)
		button.custom_minimum_size.y = 26
		for state: String in ["normal", "disabled"]:
			var style := theme.get_stylebox("panel", "DataRow" if index % 2 == 0 else "DataRowAlt")
			button.add_theme_stylebox_override(state, style)
		button.pressed.connect(_toggle_log_entry.bind(index))
		row.add_child(button)
		var details := _column(row)
		details.name = "Details"
		details.visible = _expanded_log.has(index)
		var lines: Array[String] = [_operation_text(entry.get("operation", {}), entry.get("transfer_volume_ml"))]
		for observation: Dictionary in report.get("observations", []):
			lines.append(tr("lab_bench.render_log.text_2") + _observation_text(observation))
		for reading: Dictionary in report.get("measurements", []):
			lines.append(_measurement_text(reading))
			lines.append(_measurement_tooltip(reading))
		if report.get("indicator") is Dictionary:
			var reading: Dictionary = report.indicator
			lines.append(tr("lab_bench.render_log.text_3") % [_indicator_name(str(reading.get("indicator", ""))), _color_name(str(reading.get("color", "Unspecified")))])
		for line: String in lines:
			details.add_child(_wrapped(line, "NoteLabel"))
		for text: String in first_notices:
			details.add_child(_wrapped(text, "WarningLabel"))
		button.tooltip_text = "\n".join(lines + first_notices)
	if entries.is_empty():
		_log_rows.add_child(_label(tr("lab_bench.render_log.label"), "MutedLabel"))
	_warning_band.text = tr("lab_bench.render_log.warning_band_text") % warnings.size()
	_warning_band.tooltip_text = tr("lab_bench.render_log.warning_band_tooltip_text") + "\n".join(warnings)


func _toggle_log_entry(index: int) -> void:
	if _expanded_log.has(index):
		_expanded_log.erase(index)
	else:
		_expanded_log[index] = true
	var scroll_position := _log_scroll.scroll_vertical
	_render_log()
	_log_scroll.set_deferred("scroll_vertical", scroll_position)
	if _expanded_log.has(index):
		_reveal_log_heading.call_deferred(index)


func _reveal_log_heading(index: int) -> void:
	if not is_inside_tree():
		return
	var tree := get_tree()
	await tree.process_frame
	await tree.process_frame
	if not is_inside_tree():
		return
	var heading := find_child("LogEntry%d" % index, true, false) as Button
	if is_instance_valid(heading) and _expanded_log.has(index):
		_log_scroll.ensure_control_visible(heading)


func _entry_summary(entry: Dictionary) -> String:
	var report: Dictionary = entry.get("report", {})
	var text := _operation_text(entry.get("operation", {}), entry.get("transfer_volume_ml"))
	var readings: Array = report.get("measurements", [])
	if not readings.is_empty():
		text += " → " + _measurement_value(readings[0])
	elif report.get("indicator") is Dictionary:
		text += " → " + _color_name(str(report.indicator.get("color", "Unspecified")))
	elif not report.get("observations", []).is_empty():
		text += " → " + _observation_text(report.observations[0]).get_slice(" ／ ", 1)
	return text


func _sync_dispensing_tool() -> void:
	var tool := _option_value(_dispensing_tool)
	var mass := tool == "mass"
	_amount.suffix = "g" if mass else "mL"
	_amount.max_value = 10000 if mass else (5 if tool == "dropper" else 100)
	_amount.editable = tool != "pipette"
	if tool == "pipette":
		_amount.value = 10


func _transfer() -> void:
	if _option_value(_dispensing_tool) == "mass":
		_weigh_add()
		return
	if _option_value(_selection) == "Solid":
		_failure(tr("lab_bench.transfer.error"))
		return
	var source: Dictionary = _vessels.get(_option_value(_source), {})
	var available := float(source.get("volume_ml", 0))
	if available <= 0 or _amount.value > available + 1e-9:
		_failure(tr("lab_bench.transfer.error_2"))
		return
	perform({"Transfer": {"from": _option_value(_source), "to": _option_value(_destination), "fraction": minf(_amount.value / available, 1.0), "selection": _option_value(_selection)}})


func _weigh_add() -> void:
	perform({"WeighAdd": {"from": _option_value(_source), "to": _option_value(_destination), "mass_kg": _amount.value / 1000.0, "selection": _option_value(_selection)}})


func _set_heater(power: float) -> void:
	var heaters: Array = player_state.get("heaters", [])
	var heater_id: String = str(heaters[0].id) if not heaters.is_empty() else "heater-1"
	perform({"SetHeater": {"heater": heater_id, "vessel": selected_id, "power_w": power, "evaporation_fraction": 0.0}})


func _advance(seconds: int) -> void:
	perform({"Advance": {"seconds": seconds}})


func _filter() -> void:
	var fields := {"from": selected_id, "filtrate": _option_value(_filtrate), "paper": _option_value(_paper)}
	if _option_value(_filter_mode) == "wet":
		fields["retained_liquid_fraction"] = 0.05
		perform({"FilterWet": fields})
	else:
		perform({"Filter": fields})


func _wash() -> void:
	perform({"WashCrystals": {"paper": _option_value(_paper), "wash": _option_value(_wash_source), "waste": _option_value(_wash_waste), "wash_water_kg": _wash_amount.value / 1000.0, "displacement_fraction": 0.98}})


func _heat_action() -> void:
	match _option_value(_heat_mode):
		"evaporate": perform({"EvaporateFor": {"vessel": selected_id, "seconds": _evap_seconds.value, "power_w": _evap_power.value}})
		"evaporate_amount": perform({"Evaporate": {"vessel": selected_id, "water_kg": _evap_water.value / 1000.0}})
		"dry": perform({"Dry": {"vessel": selected_id}})
		_: _set_heater(_power.value)


func _sync_heat_mode() -> void:
	var mode := _option_value(_heat_mode)
	_evap_water.get_parent().visible = mode == "evaporate_amount"
	_evap_seconds.get_parent().visible = mode == "evaporate"
	_evap_power.get_parent().visible = mode == "evaporate"
	_bath.get_parent().visible = mode == "heater"
	_power.get_parent().visible = mode == "heater"
	_bath_actions.visible = mode == "heater"
	_stop_heat.visible = mode == "heater"
	_heat_note.theme_type_variation = "NoteLabel" if mode == "heater" else "WarningLabel"
	_heat_note.text = {
		"heater": tr("lab_bench.sync_heat_mode.heater"),
		"evaporate": tr("lab_bench.sync_heat_mode.evaporate"),
		"evaporate_amount": tr("lab_bench.sync_heat_mode.evaporate_amount"),
		"dry": tr("lab_bench.sync_heat_mode.dry"),
	}.get(mode, "")
	var execute: Button = find_child("SetHeaterButton", true, false)
	if execute != null:
		execute.text = {"heater": tr("lab_bench.build_operations.button_10"), "evaporate": tr("lab_bench.sync_heat_mode.evaporate_2"), "evaporate_amount": tr("lab_bench.sync_heat_mode.evaporate_amount_2"), "dry": tr("lab_bench.sync_heat_mode.dry_2")}.get(mode, tr("lab_bench.sync_heat_mode.text"))


func _measure() -> void:
	var instrument := _option_value(_instrument)
	var tare_kg := _tare.value / 1000.0 if instrument == "balance" else 0.0
	perform({"Measure": {"vessel": selected_id, "instrument": instrument, "tare_kg": tare_kg}})


func _sync_tare() -> void:
	_tare.editable = _option_value(_instrument) == "balance"
	_tare.get_parent().visible = _tare.editable


func _choose_indicator(id: String) -> void:
	_select_option(_indicator, id)
	_show_operation_tab(2)
	_set_status(tr("lab_bench.choose_indicator.text"))


func _indicate() -> void:
	perform({"Indicate": {"vessel": selected_id, "indicator": _option_value(_indicator)}})


func _operation_text(operation: Dictionary, transfer_volume: Variant = null) -> String:
	if operation.is_empty():
		return tr("lab_bench.build_operations.option_12")
	var kind := str(operation.keys()[0])
	var data: Dictionary = operation[kind]
	var vessel := _vessel_name(str(data.get("vessel", "")))
	match kind:
		"Transfer":
			var quantity := "≈ %.2f mL" % float(transfer_volume) if transfer_volume != null else tr("lab_bench.operation_text.text")
			return tr("lab_bench.operation_text.text_2") % [_vessel_name(str(data.get("from", ""))), _vessel_name(str(data.get("to", ""))), quantity]
		"WeighAdd":
			return tr("lab_bench.operation_text.text_3") % [_vessel_name(str(data.get("from", ""))), _vessel_name(str(data.get("to", ""))), float(data.get("mass_kg", 0)) * 1000]
		"Mix":
			return vessel + tr("lab_bench.operation_text.text_4")
		"Observe":
			return vessel + tr("lab_bench.operation_text.text_5")
		"SetBath":
			return vessel + (tr("lab_bench.operation_text.text_6") if data.get("temperature_k") == null else tr("lab_bench.operation_text.text_7") % (float(data.temperature_k) - 273.15))
		"SetHeater":
			return tr("lab_bench.operation_text.text_8") % [vessel, float(data.get("power_w", 0))]
		"Advance":
			return tr("lab_bench.operation_text.text_9") % float(data.get("seconds", 0))
		"Filter":
			return tr("lab_bench.operation_text.text_10") % [_vessel_name(str(data.get("from", ""))), _vessel_name(str(data.get("filtrate", "")))]
		"Measure":
			return vessel + " ／ " + _instrument_name(str(data.get("instrument", "")))
		"FlameTest":
			return vessel + tr("lab_bench.operation_text.text_11")
		"FilterWet":
			return _vessel_name(str(data.get("from", ""))) + tr("lab_bench.operation_text.text_12")
		"WashCrystals":
			return tr("lab_bench.operation_text.text_13") % [_vessel_name(str(data.get("paper", ""))), _vessel_name(str(data.get("wash", ""))), float(data.get("wash_water_kg", 0)) * 1000]
		"EvaporateFor":
			return tr("lab_bench.operation_text.text_14") % [vessel, float(data.get("seconds", 0)), float(data.get("power_w", 0))]
		"Evaporate":
			return tr("lab_bench.operation_text.text_15") % [vessel, float(data.get("water_kg", 0)) * 1000]
		"Dry":
			return vessel + tr("lab_bench.operation_text.text_16")
		"Indicate":
			return vessel + " ／ " + _indicator_name(str(data.get("indicator", "")))
	return tr("lab_bench.operation_text.text_17")


func _measurement_parts(reading: Dictionary) -> Dictionary:
	var factor := 1.0
	var offset := 0.0
	var unit := "pH"
	match str(reading.get("unit", "")):
		"Kilogram":
			factor = 1000.0
			unit = "g"
		"Kelvin":
			offset = -273.15
			unit = "°C"
		"CubicMetre":
			factor = 1000000.0
			unit = "mL"
	return {
		"unit": unit, "factor": factor,
		"value": float(reading.get("value", 0)) * factor + offset,
		"resolution": float(reading.get("resolution", 0)) * factor,
		"uncertainty": float(reading.get("standard_uncertainty", 0)) * factor,
		"bound": float(reading.get("maximum_error", 0)) * factor,
		"calibration": tr("lab_bench.measurement_parts.calibration") if str(reading.get("calibration", "")) == "Calibrated" else tr("lab_bench.measurement_parts.text"),
	}


func _measurement_value(reading: Dictionary) -> String:
	var parts := _measurement_parts(reading)
	return "%s%s ±%s%s" % [
		"pH " if parts.unit == "pH" else "", _number(parts.value, parts.resolution),
		_number(parts.uncertainty, parts.resolution * 0.1), "" if parts.unit == "pH" else " " + parts.unit,
	]


func _measurement_text(reading: Dictionary) -> String:
	var parts := _measurement_parts(reading)
	return tr("lab_bench.measurement_text.text") % [
		_instrument_name(str(reading.get("instrument", ""))), _measurement_value(reading),
		_number(parts.resolution, parts.resolution), parts.calibration, float(reading.get("time_s", 0)),
	]


func _measurement_tooltip(reading: Dictionary) -> String:
	var parts := _measurement_parts(reading)
	return tr("lab_bench.measurement_tooltip.text") % [
		_number(parts.bound, parts.resolution * 0.1), parts.unit,
		_number(parts.resolution, parts.resolution), parts.unit, parts.calibration, float(reading.get("time_s", 0)),
	]


func _observation_text(observation: Dictionary) -> String:
	var kind: Variant = observation.get("kind", "NoVisibleChange")
	var name := str(kind)
	var details: Dictionary = {}
	if kind is Dictionary and not kind.is_empty():
		name = str(kind.keys()[0])
		if kind[name] is Dictionary:
			details = kind[name]
	var text := tr("lab_bench.observation_text.text")
	match name:
		"PungentGasEvolving": text = tr("lab_bench.observation_text.text_2")
		"GasEvolutionStopped": text = tr("lab_bench.observation_text.text_3")
		"NoVisibleChange": text = tr("lab_bench.observation_text.text_4")
		"PrecipitateAppeared": text = tr("lab_bench.observation_text.text_5") % _color_name(str(details.get("color", "Unspecified")))
		"SolidDisappeared": text = tr("lab_bench.observation_text.text_6")
		"Turbid": text = tr("lab_bench.observation_text.text_7") % _color_name(str(details.get("color", "Unspecified")))
		"SolidPresent": text = tr("lab_bench.observation_text.text_8") % _color_name(str(details.get("color", "Unspecified")))
		"SolventLevelFell": text = tr("lab_bench.observation_text.text_9")
		"FlameColor": text = tr("lab_bench.observation_text.text_10") + _color_name(str(details.get("color", "Unspecified")))
		"FlameMasked": text = tr("lab_bench.observation_text.text_11")
	return _vessel_name(str(observation.get("vessel", ""))) + " ／ " + text


func _notice_text(notice: Variant) -> String:
	if notice is String and notice == "IdealDispensingUI":
		return tr("lab_bench.notice_text.text")
	if notice is Dictionary and not notice.is_empty():
		var key := str(notice.keys()[0])
		var details: Dictionary = notice[key] if notice[key] is Dictionary else {}
		return _vessel_name(str(details.get("vessel", ""))) + " ／ " + str(NOTICE_TEXT.get(key, tr("lab_bench.notice_text.text_2")))
	return str(NOTICE_TEXT.get(str(notice), tr("lab_bench.notice_text.text_2")))


func _instrument_name(id: String) -> String:
	for item: Dictionary in player_state.get("instruments", []):
		if str(item.id) == id:
			return str(item.label)
	return tr("lab_bench.build_operations.option_13")


func _indicator_name(id: String) -> String:
	for item: Dictionary in player_state.get("indicators", []):
		if str(item.id) == id:
			return str(item.label)
	return tr("lab_bench.build_library.label_4")


func _vessel_name(id: String) -> String:
	return str(_vessels[id].get("label", tr("lab_bench.vessel_name.text"))) if _vessels.has(id) else tr("lab_bench.vessel_name.text")


func _color(value: String) -> Color:
	return Color.from_string(str(COLORS.get(value, value)), Color("93A1B0"))


func _color_name(value: String) -> String:
	return str(COLOR_NAMES.get(value, value))


func _number(value: float, resolution: float) -> String:
	var digits := 3
	if resolution > 0:
		digits = clampi(int(ceil(-log(resolution) / log(10.0))), 0, 6)
	return ("%.*f" % [digits, _clean_zero(value)])


func _clean_zero(value: float) -> float:
	return 0.0 if value == 0.0 else value


func _set_status(message: String) -> void:
	status_label.text = message
	status_label.theme_type_variation = "SuccessLabel"
	error_label.text = ""
	error_label.tooltip_text = ""


func _show_error(message: String) -> void:
	status_label.text = tr("lab_bench.show_error.status_label_text")
	status_label.theme_type_variation = "DangerLabel"
	error_label.text = message
	error_label.tooltip_text = message


func _show_result_error(response: Dictionary) -> void:
	var error: Dictionary = response.get("error", {})
	_show_error(str(error.get("message", tr("lab_bench.show_result_error.error"))))


func _failure(message: String) -> Dictionary:
	_show_error(message)
	return {"ok": false, "error": {"kind": "UiError", "message": message}}


func _set_actions_enabled(enabled: bool) -> void:
	for button: Button in _actions:
		button.disabled = not enabled
	# The experiment panels need the session; the formula lab does not.
	if _experiment_menu != null:
		var popup := _experiment_menu.get_popup()
		for index in range(popup.item_count):
			popup.set_item_disabled(index, not enabled and not str(EXPERIMENT_SCREENS[index][2]).is_empty())


func _panel(parent: Control, title: String, width: int = 0) -> VBoxContainer:
	var panel := PanelContainer.new()
	panel.custom_minimum_size.x = width
	parent.add_child(panel)
	var content := _column(panel)
	content.add_child(_label(title, "PanelTitle"))
	return content


func _compact(control: Control) -> void:
	for state: String in ["normal", "hover", "pressed", "disabled", "focus"]:
		var base := "LineEdit" if control is LineEdit else "Button"
		if not theme.has_stylebox(state, base):
			continue
		var source_state := "pressed" if state == "normal" and control.theme_type_variation == "AccentButton" else state
		var style: StyleBox = theme.get_stylebox(source_state, base).duplicate()
		style.content_margin_top = 3
		style.content_margin_bottom = 3
		control.add_theme_stylebox_override(state, style)
	control.custom_minimum_size.y = 28


func _column(parent: Node) -> VBoxContainer:
	var column := VBoxContainer.new()
	column.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	parent.add_child(column)
	return column


func _scroll(parent: Control) -> ScrollContainer:
	var scroll := ScrollContainer.new()
	scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	scroll.vertical_scroll_mode = ScrollContainer.SCROLL_MODE_SHOW_ALWAYS
	scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	var bar := scroll.get_v_scroll_bar()
	bar.custom_minimum_size.x = 8
	for state: String in ["scroll", "grabber", "grabber_highlight", "grabber_pressed"]:
		var style: StyleBoxFlat = theme.get_stylebox(state, "VScrollBar").duplicate()
		style.content_margin_left = 4
		style.content_margin_right = 4
		bar.add_theme_stylebox_override(state, style)
	parent.add_child(scroll)
	return scroll


func _label(value: String, variant: String = "") -> Label:
	var label := Label.new()
	label.text = value
	label.theme_type_variation = variant
	return label


func _wrapped(value: String, variant: String = "") -> Label:
	var label := _label(value, variant)
	label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	label.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	return label


func _section(parent: Control, title: String) -> void:
	parent.add_child(HSeparator.new())
	parent.add_child(_label(title, "SectionTitle"))


func _button(parent: Control, text: String, action: Callable, accent: bool = false, node_name: String = "") -> Button:
	var button := Button.new()
	if not node_name.is_empty():
		button.name = node_name
	if accent:
		button.theme_type_variation = "AccentButton"
	button.pressed.connect(action)
	parent.add_child(button)
	# PERF4b: the text after the button is in the tree (docs/perf/PERF4.md 6.1).
	button.text = text
	_actions.append(button)
	return button


func _option(parent: Control, title: String, node_name: String) -> OptionButton:
	var row := HBoxContainer.new()
	parent.add_child(row)
	var label := _label(title, "MutedLabel")
	label.custom_minimum_size.x = 88
	row.add_child(label)
	var option := OptionButton.new()
	option.name = node_name
	option.fit_to_longest_item = false
	option.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	option.add_theme_stylebox_override("normal", theme.get_stylebox("normal", "Button"))
	option.add_theme_stylebox_override("hover", theme.get_stylebox("hover", "Button"))
	option.add_theme_stylebox_override("pressed", theme.get_stylebox("pressed", "Button"))
	option.add_theme_stylebox_override("focus", theme.get_stylebox("focus", "Button"))
	row.add_child(option)
	_compact(option)
	return option


func _spin(parent: Control, title: String, unit: String, minimum: float, maximum: float, step: float, initial: float, node_name: String) -> SpinBox:
	var row := HBoxContainer.new()
	parent.add_child(row)
	var label := _label(title, "MutedLabel")
	label.custom_minimum_size.x = 100
	row.add_child(label)
	var spin := SpinBox.new()
	spin.name = node_name
	spin.min_value = minimum
	spin.max_value = maximum
	spin.step = step
	spin.value = initial
	spin.suffix = unit
	spin.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	spin.get_line_edit().add_theme_font_override("font", theme.get_font("font", "MonoLabel"))
	row.add_child(spin)
	_compact(spin.get_line_edit())
	return spin


func _add_option(option: OptionButton, label: String, value: String) -> void:
	option.add_item(label)
	option.set_item_metadata(option.item_count - 1, value)


func _select_option(option: OptionButton, value: String) -> void:
	for index in range(option.item_count):
		if str(option.get_item_metadata(index)) == value:
			option.select(index)
			return


func _option_value(option: OptionButton) -> String:
	return str(option.get_item_metadata(option.selected)) if option.selected >= 0 else ""


func _mouse_passthrough(node: Control) -> void:
	node.mouse_filter = Control.MOUSE_FILTER_IGNORE
	for child: Control in node.get_children():
		_mouse_passthrough(child)


func _clear(parent: Node) -> void:
	for child in parent.get_children():
		parent.remove_child(child)
		child.queue_free()


# --- RT1b-2 research drafts (docs/design/rt1c-screens.md 「実験台」) --------
# In the sandbox the operation buttons write a draft; 「依頼する」 sends it to
# the research queue, which carries it out on the bench's specimen from the
# day the work starts. The bench shows the specimen as the last finished
# work left it (never a prediction).

## The research layout (draft column) of the sandbox bench.
func _research_layout() -> bool:
	return SandboxWorkspace.active and SandboxWorkspace.research_time


func research_mode() -> bool:
	return SandboxWorkspace.active and SandboxWorkspace.research_time and session != null and session.has_method("research_specimen")


func _build_research_header(row: HBoxContainer) -> void:
	# UI4: a clear gap between the title and 「研究所」.
	var gap := Control.new()
	gap.custom_minimum_size.x = 8
	row.add_child(gap)
	row.add_child(_label(tr("research_work.bench.laboratory"), "NoteLabel"))
	_lab_choice = OptionButton.new()
	_lab_choice.name = "ResearchLaboratory"
	_lab_choice.item_selected.connect(func(_index: int): _show_bench())
	row.add_child(_lab_choice)
	row.add_child(_label(tr("research_work.bench.bench"), "NoteLabel"))
	_bench_choice = OptionButton.new()
	_bench_choice.name = "ResearchBench"
	_bench_choice.item_selected.connect(func(_index: int): _show_bench())
	row.add_child(_bench_choice)


func _build_draft(parent: Control) -> void:
	var content := _panel(parent, tr("research_work.draft.title"), 240)
	content.name = "ResearchDraft"
	content.add_theme_constant_override("separation", 4)
	_bench_state = _wrapped("", "NoteLabel")
	_bench_state.name = "ResearchBenchState"
	content.add_child(_bench_state)
	var bench_actions := HBoxContainer.new()
	content.add_child(bench_actions)
	_clear_bench = _button(bench_actions, tr("research_work.bench.clear"), _clear_research_bench, false, "ResearchClearBench")
	_compact(_clear_bench)
	_elsewhere = _wrapped("", "NoteLabel")
	_elsewhere.name = "ResearchElsewhere"
	content.add_child(_elsewhere)
	_transport = _button(content, tr("research_work.bench.transport"), _transport_specimen, false, "ResearchTransport")
	_compact(_transport)
	_elsewhere.visible = false
	_transport.visible = false
	_bench_state.visible = false
	var scroll := _scroll(content)
	scroll.name = "ResearchDraftScroll"
	scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	scroll.custom_minimum_size.y = 96
	_draft_rows = _column(scroll)
	_draft_rows.name = "ResearchDraftRows"
	_draft_rows.add_theme_constant_override("separation", 2)
	content.add_child(_label(tr("research_work.draft.samples"), "NoteLabel"))
	_samples = SpinBox.new()
	_samples.name = "ResearchSamples"
	_samples.min_value = 1
	_samples.max_value = 1
	_samples.value_changed.connect(func(_value: float): _update_estimate())
	content.add_child(_samples)
	_estimate_parts = _wrapped("", "MutedLabel")
	_estimate_parts.name = "ResearchEstimateParts"
	content.add_child(_estimate_parts)
	_estimate_total = _wrapped("", "MutedLabel")
	_estimate_total.name = "ResearchEstimateTotal"
	content.add_child(_estimate_total)
	_estimate_materials = _wrapped("", "MutedLabel")
	_estimate_materials.name = "ResearchEstimateMaterials"
	content.add_child(_estimate_materials)
	_estimate_note = _wrapped(tr("research_work.estimate.hidden_note"), "MutedLabel")
	_estimate_note.name = "ResearchEstimateNote"
	_estimate_note.visible = false
	content.add_child(_estimate_note)
	var buttons := HBoxContainer.new()
	content.add_child(buttons)
	_request = _button(buttons, tr("research_work.draft.request"), request_draft, true, "ResearchRequest")
	_compact(_request)
	_compact(_button(buttons, tr("research_work.draft.clear"), clear_draft, false, "ResearchClearDraft"))


## The operation goes into the draft (nothing is carried out yet).
func add_draft(operation: Dictionary) -> Dictionary:
	draft.append(operation.duplicate(true))
	_render_draft()
	_update_estimate()
	return {"ok": true, "draft": true}


## Replace the draft (e.g. a template's procedure, 「条件を 1 つ変えて再実験」).
func set_draft(operations: Array) -> void:
	draft = operations.duplicate(true)
	_render_draft()
	_update_estimate()


func clear_draft() -> void:
	draft.clear()
	_render_draft()
	_update_estimate()


func remove_draft(index: int) -> void:
	if index >= 0 and index < draft.size():
		draft.remove_at(index)
	_render_draft()
	_update_estimate()


func _render_draft() -> void:
	if _draft_rows == null:
		return
	for child in _draft_rows.get_children():
		# Out of the tree at once, so the new rows keep their names.
		_draft_rows.remove_child(child)
		child.queue_free()
	for index in range(draft.size()):
		var line := HBoxContainer.new()
		line.name = "ResearchDraftStep_%d" % (index + 1)
		_draft_rows.add_child(line)
		var text := _wrapped(tr("research_work.draft.number") % (index + 1) + " " + _operation_text(draft[index]), "MonoLabel")
		text.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		line.add_child(text)
		_compact(_button(line, tr("research_work.draft.remove"), remove_draft.bind(index), false, "ResearchDraftRemove_%d" % (index + 1)))
	var samples := draft_sample_choices()
	_samples.max_value = maxf(1.0, float(samples.size()))
	_samples.editable = samples.size() > 1
	_request.disabled = draft.is_empty() or requesting


## Sample vessels the draft could be given to: the first sample vessel the
## draft names, then the following ones, up to the bench's glassware.
func draft_sample_choices() -> Array:
	var ids: Array = []
	for vessel: Dictionary in player_state.get("vessels", []):
		if str(vessel.id).begins_with("unknown-"):
			ids.append(str(vessel.id))
	var text := JSON.stringify(draft)
	var first := -1
	for index in range(ids.size()):
		if text.contains('"%s"' % ids[index]):
			first = index
			break
	if first < 0:
		return []
	var research := SandboxWorkspace.research_state()
	var limit := int(research.get("instruments_per_bench", 1))
	return ids.slice(first, mini(ids.size(), first + limit))


func _draft_payload() -> Dictionary:
	var samples: Array = draft_sample_choices().slice(0, int(_samples.value)) if _samples != null else []
	var choices := draft_sample_choices()
	var payload := {"laboratory": selected_laboratory(), "bench": selected_bench(), "samples": samples if samples.size() > 1 else [],
		"operations": draft, "purpose": "", "method": ""}
	if samples.size() <= 1 and not choices.is_empty():
		payload["sample"] = choices[0]
	return payload


func _update_estimate() -> void:
	if _estimate_parts == null:
		return
	_estimate_parts.text = ""
	_estimate_total.text = ""
	_estimate_materials.text = ""
	_estimate_note.visible = false
	if _request != null:
		_request.text = tr("research_work.draft.request")
	if draft.is_empty() or not research_mode():
		_estimating = false
		return
	# UI3: off the main thread (the lines follow when it is calculated).
	if SandboxWorkspace.background_compute:
		var begun := SandboxWorkspace.start_research_estimate(_draft_payload(), session)
		_estimating = begun.get("ok", false)
		if not _estimating: _show_estimate(begun)
		return
	_show_estimate(SandboxWorkspace.research_estimate(_draft_payload(), session))


func _process(_delta: float) -> void:
	if not _estimating: return
	var polled := SandboxWorkspace.poll_research_estimate()
	if polled.get("pending", false): return
	_estimating = false
	_show_estimate(polled)


func _show_estimate(estimate: Dictionary) -> void:
	if not estimate.get("ok", false):
		_estimate_total.text = ResearchJobs.refusal_text(estimate)
		return
	var t: Dictionary = estimate.timing
	var operating := float(t.physical_seconds) + float(t.handling_seconds) + float(t.startup_seconds)
	_estimate_parts.text = tr("research_work.estimate.parts") % [ResearchJobs.time_text(float(t.prepare_seconds)), ResearchJobs.time_text(operating), ResearchJobs.time_text(float(t.analysis_seconds)), ResearchJobs.time_text(float(t.cleanup_seconds))]
	var total := float(t.prepare_seconds) + operating + float(t.analysis_seconds) + float(t.cleanup_seconds)
	# RT1b-3.1: three lines (parts, total and day, reagents and fuel).
	var key := "research_work.estimate.total_line_minimum" if bool(estimate.get("minimum", false)) else "research_work.estimate.total_line"
	_estimate_total.text = tr(key) % [ResearchJobs.time_text(total), int(estimate.result_day)]
	_estimate_materials.text = tr("research_work.estimate.materials") % SandboxBar.grouped(str(int(estimate.cost)))
	_estimate_note.visible = bool(estimate.get("minimum", false))
	_request.text = _request_text(estimate)


## RT2 (docs/design/rt2-bench-time.md): 「実行する」 when the draft is done on
## the spot, 「依頼する」 with the days when it goes into the queue.
func _request_text(estimate: Dictionary) -> String:
	if not bool(estimate.get("at_hand", false)):
		return tr("research_work.draft.request")
	var days := int(estimate.get("days", 0))
	if days == 0:
		return tr("research_work.draft.execute")
	var key := "research_work.draft.request_days_minimum" if bool(estimate.get("minimum", false)) else "research_work.draft.request_days"
	return tr(key) % days


func request_draft() -> Dictionary:
	if draft.is_empty() or requesting:
		return {"ok": false}
	# UI3: the start (the procedure carried out) is prepared off the main
	# thread; 「依頼する」 stays off until the request is made.
	if SandboxWorkspace.background_compute:
		var begun := SandboxWorkspace.start_research_enqueue(_draft_payload(), session, _request_finished)
		if not begun.get("ok", false):
			_show_error(ResearchJobs.refusal_text(begun))
			return begun
		requesting = true
		_request.disabled = true
		_preparing = ResearchJobs.preparing_label(_request.get_parent())
		return begun
	return _request_finished(SandboxWorkspace.research_enqueue(_draft_payload(), session))


func _request_finished(result: Dictionary) -> Dictionary:
	requesting = false
	if is_instance_valid(_preparing): _preparing.queue_free()
	_preparing = null
	if not is_inside_tree():
		return result
	_request.disabled = draft.is_empty()
	if not result.get("ok", false):
		_show_error(ResearchJobs.refusal_text(result))
		return result
	draft.clear()
	_render_draft()
	_update_estimate()
	refresh_state()
	return result


func selected_laboratory() -> int:
	if _lab_choice == null or _lab_choice.selected < 0:
		return 1
	return _lab_choice.get_item_id(_lab_choice.selected)


func selected_bench() -> int:
	if _bench_choice == null or _bench_choice.selected < 0:
		return 1
	return _bench_choice.get_item_id(_bench_choice.selected)


## Laboratory and bench choices, the selected bench's state and where the
## bench's specimen is.
func _render_research() -> void:
	if _lab_choice == null or not research_mode():
		return
	var research := SandboxWorkspace.research_state()
	if not research.get("ok", false):
		return
	var lab_id := selected_laboratory()
	var bench_id := selected_bench()
	_lab_choice.clear()
	for lab: Dictionary in research.laboratories:
		_lab_choice.add_item(ResearchJobs.lab_name(lab), int(lab.id))
	var lab_index := _lab_choice.get_item_index(lab_id)
	_lab_choice.select(lab_index if lab_index >= 0 else 0)
	var lab := ResearchJobs.laboratory(research, selected_laboratory())
	_bench_choice.clear()
	for bench: Dictionary in lab.get("benches", {}).values():
		var key := "research_work.bench.free"
		if bench.running != null:
			key = "research_work.bench.running"
		elif not bench.specimens.is_empty():
			key = "research_work.bench.occupied"
		_bench_choice.add_item(tr(key) % int(bench.id), int(bench.id))
	var bench_index := _bench_choice.get_item_index(bench_id)
	_bench_choice.select(bench_index if bench_index >= 0 else 0)
	var selected: Dictionary = lab.get("benches", {}).get(str(selected_bench()), {})
	_bench_state.text = ""
	if selected.get("running") != null:
		for job: Dictionary in research.jobs:
			if int(job.id) == int(selected.running):
				_bench_state.text = tr("research_work.bench.running_until") % int(job.expected_day)
	_bench_state.visible = not _bench_state.text.is_empty()
	_clear_bench.visible = selected.get("running") == null and not selected.get("specimens", []).is_empty()
	var specimen := int(session.research_specimen())
	var where: Dictionary = {}
	for view: Dictionary in research.get("specimens", []):
		if int(view.id) == specimen:
			where = view
	var away: bool = not where.is_empty() and where.get("transit_to") == null and int(where.region) != int(lab.get("region", 1))
	_elsewhere.visible = away
	_transport.visible = away
	if away:
		var quote: Dictionary = SandboxWorkspace.session.research_transport_quote(specimen, selected_laboratory())
		_elsewhere.text = tr("research_work.bench.elsewhere") % [RegionWorkspace.region_name(int(where.region)), int(quote.get("arrival_day", 0))]


func _clear_research_bench() -> void:
	var result := SandboxWorkspace.research_command("clear", selected_laboratory(), selected_bench())
	if not result.get("ok", false):
		_show_error(ResearchJobs.refusal_text(result))
	_render_research()


## RT1b-3: show the chosen bench: its specimen (a read-only copy), or the
## bench session still holding material, or a fresh bench for an empty one.
func _show_bench() -> void:
	if not research_mode():
		return
	var chosen := NotebookWorkspace.bench_session(selected_laboratory(), selected_bench())
	if chosen != null and chosen != session:
		session = chosen
		draft.clear()
		_render_draft()
		_expanded_log.clear()
	refresh_state()
	_update_estimate()


func _transport_specimen() -> void:
	var result: Dictionary = SandboxWorkspace.session.research_transport(int(session.research_specimen()), selected_laboratory())
	if not result.get("ok", false):
		_show_error(ResearchJobs.refusal_text(result))
	SandboxWorkspace.changed.emit()
	_render_research()
