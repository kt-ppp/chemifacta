extends PanelContainer
## ELEC1c electrochemistry screen (「電気の実験」): the tabs 電池 / 電気分解,
## three columns — sources, cell feeds and instrument calibration (left);
## solution making, cell operations, draft queue, readings, qualitative notes
## (centre); and the research notebook (right). The native ElecSession owns the
## bench and chemistry; this script renders its state and drafts. ELEC2c adds
## the tab 食塩の電気分解, whose own three columns, bench and research work are
## salt_cell_view.gd.

const KEY := "elec"
const View = preload("res://scripts/research_notebook.gd")
const StudyColumn = preload("res://scripts/study_column.gd")
const Work = preload("res://scripts/research_panel_work.gd")
const SavedText = preload("res://scripts/saved_text.gd")
const Metallurgy = preload("res://scripts/metallurgy_panel.gd")
const UncertaintyText = preload("res://scripts/uncertainty_text.gd")
const SaltView = preload("res://scripts/salt_cell_view.gd")
const CopperView = preload("res://scripts/elec_copper_view.gd")
const AluminiumView = preload("res://scripts/aluminium_view.gd")
const PotMaterialsView = preload("res://scripts/pot_materials_view.gd")

const KEEP := ["CloseElecPanel", "TabBattery", "TabElectrolysis", "TabSalt", "TabCopper", "TabLeadAcid", "TabDryCell", "TabNickelIron", "TabAluminium", "TabPotMaterials", "ElecSamplesScroll", "ElecOperationsScroll", "ElecNotebookScroll"]
const TABS := ["battery", "electrolysis", "salt", "copper", "lead-acid", "dry-cell", "nickel-iron", "aluminium", "pot-materials"]
## Tabs with columns, a bench and research work of their own (ADV_TABS too).
const OWN_TABS := ["salt", "aluminium", "pot-materials"]
## ADV1S: the field-j cells, each a view of its own bench.
const ADV_TABS := {"lead-acid": ["adv_panel.tab.lead_acid", "TabLeadAcid"], "dry-cell": ["adv_panel.tab.dry_cell", "TabDryCell"],
	"nickel-iron": ["adv_panel.tab.nickel_iron", "TabNickelIron"]}
const AdvBenchView = preload("res://scripts/adv_bench_view.gd")

const STOCK_NAMES := {
	"elec-zinc-plate": "elec_panel.name.zinc_plate",
	"elec-copper-plate": "elec_panel.name.copper_plate",
	"elec-platinum-strip": "elec_panel.name.platinum_strip",
	"elec-graphite-rod": "elec_panel.name.graphite_rod",
	"elec-cuso4-1m": "elec_panel.name.cuso4_1m",
	"elec-cuso4-05m": "elec_panel.name.cuso4_05m",
	"elec-cuso4-005m": "elec_panel.name.cuso4_005m",
	"elec-znso4-1m": "elec_panel.name.znso4_1m",
	"elec-h2so4-1m": "elec_panel.name.h2so4_1m",
	"elec-na2so4-05m": "elec_panel.name.na2so4_05m",
	"elec-k2so4-05m": "elec_panel.name.k2so4_05m",
	"elec-kcl-1m": "elec_panel.name.kcl_1m",
	"elec-water": "elec_panel.name.water",
	"elec-chalcanthite": "elec_panel.name.chalcanthite",
	"elec-goslarite": "elec_panel.name.goslarite",
}
const STOCK_ORDER := [
	"elec-zinc-plate", "elec-copper-plate", "elec-platinum-strip", "elec-graphite-rod",
	"elec-cuso4-1m", "elec-cuso4-05m", "elec-cuso4-005m", "elec-znso4-1m",
	"elec-h2so4-1m", "elec-na2so4-05m", "elec-k2so4-05m", "elec-kcl-1m", "elec-water",
	"elec-chalcanthite", "elec-goslarite",
]
const ELECTRODE_STOCKS := ["elec-zinc-plate", "elec-copper-plate", "elec-platinum-strip", "elec-graphite-rod"]
const LIQUID_STOCKS := [
	"elec-cuso4-1m", "elec-cuso4-05m", "elec-cuso4-005m", "elec-znso4-1m",
	"elec-h2so4-1m", "elec-na2so4-05m", "elec-k2so4-05m", "elec-kcl-1m", "elec-water",
]
const SALT_STOCKS := ["elec-chalcanthite", "elec-goslarite"]
const INSTRUMENTS := [
	["elec-voltmeter", "elec_panel.instrument.voltmeter"],
	["elec-ammeter", "elec_panel.instrument.ammeter"],
	["elec-balance", "elec_panel.instrument.balance"],
	["elec-thermometer", "elec_panel.instrument.thermometer"],
	["elec-gas-burette", "elec_panel.instrument.gas_burette"],
]
const USED_ELECTRODES := {
	"material.zinc_electrode": "elec_panel.name.used_zinc_plate",
	"material.copper_electrode": "elec_panel.name.used_copper_plate",
	"material.platinum_electrode": "elec_panel.name.used_platinum_strip",
	"material.graphite_electrode": "elec_panel.name.used_graphite_rod",
}
const PREPARED_LIQUIDS := {
	"material.copper_sulfate_solution": "elec_panel.name.prepared_copper_sulfate",
	"material.zinc_sulfate_solution": "elec_panel.name.prepared_zinc_sulfate",
}
const REFUSALS := {
	"short": "elec_panel.refusal.short",
	"temperature_range": "elec_panel.refusal.temperature_range",
	"pressure_range": "elec_panel.refusal.pressure_range",
	"concentration_range": "elec_panel.refusal.concentration_range",
	"unsupported_chloride": "elec_panel.refusal.unsupported_chloride",
	"invalid_electrode": "elec_panel.refusal.invalid_electrode",
	"invalid_electrolyte": "elec_panel.refusal.invalid_electrolyte",
	"invalid_circuit": "elec_panel.refusal.invalid_circuit",
	"current_limit": "elec_panel.refusal.current_limit",
	"occupied_or_collector": "elec_panel.refusal.occupied_or_collector",
	"invalid_setting": "elec_panel.refusal.invalid_setting",
	"unknown_mode": "elec_panel.refusal.unknown_mode",
}
const STEPS := {
	"prepare_solution": ["prepare_solution", "elec_panel.prepare_solution"],
	"assemble_daniell": ["assemble_daniell", "elec_panel.assemble_daniell"],
	"assemble_electrolysis": ["assemble_electrolysis", "elec_panel.assemble_electrolysis"],
	"measure_voltage": ["measure_voltage", "elec_panel.measure_voltage"],
	"discharge": ["discharge", "elec_panel.discharge"],
	"electrolyze_battery": ["electrolyze_battery", "elec_panel.electrolyze_battery"],
	"electrolyze_supply": ["electrolyze_supply", "elec_panel.electrolyze_supply"],
	"weigh_electrodes": ["weigh_electrodes", "elec_panel.weigh_electrodes"],
	"measure_gas": ["measure_gas", "elec_panel.measure_gas"],
	"disassemble": ["disassemble", "elec_panel.disassemble"],
	"observe": ["observe", "ceramics_panel.observe"],
	"calibrate": ["calibrate", "elec_panel.calibrate"],
}
const MAIN_STEPS := ["electrolyze_battery", "electrolyze_supply", "discharge", "measure_voltage", "weigh_electrodes", "measure_gas"]

var session: RefCounted
var status: Label
var active_tab := "battery"
var tab_battery: Button
var tab_electrolysis: Button
var tab_salt: Button
var tab_aluminium: Button
## ELEC4S: the aluminium tab, made when it is first shown.
var aluminium: AluminiumView
## ELEC4-5S: the tab 「電解の材料」, made when it is first shown.
var tab_pot_materials: Button
var pot_materials: PotMaterialsView
## MET2S-1: the copper items (the tab 「銅」) and their widgets.
var tab_copper: Button
var copper: CopperView
var copper_left: VBoxContainer
var copper_center: VBoxContainer
## The battery and electrolysis columns (locked by their research work).
var elec_columns: HBoxContainer
## ELEC2c: the salt electrolysis tab, made when it is first shown.
var salt: SaltView
var tab_adv := {}
var adv_views := {}
var _shell: VBoxContainer
# Left: sources, feeds and instrument calibration
var _left_scroll: ScrollContainer
var source_choice: OptionButton
var source_items: Array = []
var prepare_solvent: OptionButton
var prepare_solvent_grams: SpinBox
var prepare_salt: OptionButton
var prepare_salt_grams: SpinBox
var battery_left: VBoxContainer
var daniell_zinc: OptionButton
var daniell_zinc_grams: SpinBox
var daniell_copper: OptionButton
var daniell_copper_grams: SpinBox
var daniell_anolyte: OptionButton
var daniell_anolyte_grams: SpinBox
var daniell_catholyte: OptionButton
var daniell_catholyte_grams: SpinBox
var electrolysis_left: VBoxContainer
var cell_anode: OptionButton
var cell_anode_grams: SpinBox
var cell_cathode: OptionButton
var cell_cathode_grams: SpinBox
var cell_bath: OptionButton
var cell_bath_grams: SpinBox
var instrument_choice: OptionButton
var instrument_status: Label
# Centre: operations, draft queue and results
var _operations_scroll: ScrollContainer
var battery_center: VBoxContainer
var discharge_minutes: SpinBox
var discharge_resistance: SpinBox
var electrolysis_center: VBoxContainer
var battery_count: SpinBox
var battery_wiring: OptionButton
var electrolysis_battery_minutes: SpinBox
var supply_current: SpinBox
var supply_minutes: SpinBox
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

var _working := false
var _preparing: Label
var _shown_results := ""
var _estimated := {}
var _estimating := {}
var _day := 0
var _pending_text := ""
var _known_lots := {}


static func open(parent: Node, _context: String = "lab") -> Control:
	var panel := new()
	panel.theme = preload("res://themes/instrument.tres")
	panel.name = "ElecPanel"
	preload("res://scripts/overlay_panel.gd").mount(parent, panel)
	return panel


static func refusal_text(response: Dictionary) -> String:
	var error: Dictionary = response.get("error", {})
	var code := str(error.get("code", ""))
	if str(error.get("kind", "")) in [KEY, "electro"]:
		var copper_text := CopperView.refusal_text(error)
		if not copper_text.is_empty(): return copper_text
	if str(error.get("kind", "")) in [KEY, "electro"] and REFUSALS.has(code):
		return str(TranslationServer.translate(REFUSALS[code]))
	return Work.ResearchJobs.refusal_text(response)


static func lot_name(id: String, tag: String, material: Variant) -> String:
	if STOCK_NAMES.has(id): return str(TranslationServer.translate(STOCK_NAMES[id]))
	var copper_name := CopperView.lot_name(id, tag)
	if not copper_name.is_empty(): return copper_name
	var mat := str(material)
	match tag:
		"prepared":
			if PREPARED_LIQUIDS.has(mat): return str(TranslationServer.translate(PREPARED_LIQUIDS[mat]))
			return str(TranslationServer.translate("regional_inventory.phase.aqueous"))
		"used_anode", "used_cathode":
			if USED_ELECTRODES.has(mat): return str(TranslationServer.translate(USED_ELECTRODES[mat]))
			return View.elec_vessel(id)
		"used_anolyte", "used_catholyte":
			return str(TranslationServer.translate("elec_panel.name.used_liquid"))
		"cathode_gas":
			return str(TranslationServer.translate("elec_panel.obs.cathode_gas"))
		"anode_gas":
			return str(TranslationServer.translate("elec_panel.obs.anode_gas"))
	var vessel := View.elec_vessel(id)
	return vessel if not vessel.is_empty() else tag


static func _instrument_label(id: String) -> String:
	for entry: Array in INSTRUMENTS:
		if str(entry[0]) == id: return str(TranslationServer.translate(entry[1]))
	return id


static func _item_text(id: String, name: String, kg: float) -> String:
	var shown := Metallurgy._mass_g(kg)
	if STOCK_NAMES.has(id) or CopperView.is_stock(id): return str(TranslationServer.translate("metallurgy_panel.item_standard")) % [name, shown]
	return str(TranslationServer.translate("metallurgy_panel.item_lot")) % [name, shown]


static func _measure_text(reading: Variant, scale: float = 1.0, min_dec: int = 2) -> String:
	if not reading is Dictionary: return ""
	var res := float(reading.get("resolution", 0.001)) * scale
	var val := float(reading.get("value", 0.0)) * scale
	var unc := float(reading.get("standard_uncertainty", 0.0)) * scale
	var dec := clampi(int(ceil(-log(maxf(res, 1e-9)) / log(10.0) - 1e-9)), min_dec, 4)
	return "%.*f ± %s" % [dec, val, UncertaintyText.number(unc, mini(dec, 4))]


## TXT5: an analysis line from its template (「ニッケル %s %%」): the number, or
## 「<name> 検出されず（<limit> <unit> 未満）」 when the reading does not reach
## twice its uncertainty. Display only.
static func _assay_text(template: String, reading: Variant, scale: float, min_dec: int, unit: String) -> String:
	if reading is Dictionary:
		var value := float(reading.get("value", 0.0)) * scale
		var unc := float(reading.get("standard_uncertainty", 0.0)) * scale
		if UncertaintyText.is_below(value, unc):
			var cut := template.find("%s")
			var head := template.substr(0, cut) if cut >= 0 else ""
			return head + UncertaintyText.not_detected(unc, unit)
	return template % _measure_text(reading, scale, min_dec)


static func _temp_text(reading: Variant) -> String:
	if not reading is Dictionary: return "—"
	var res := float(reading.get("resolution", 0.1))
	var val_c := float(reading.get("value", 298.15)) - 273.15
	var unc := float(reading.get("standard_uncertainty", 0.0))
	var dec := clampi(int(ceil(-log(maxf(res, 1e-9)) / log(10.0) - 1e-9)), 1, 4)
	return "%.*f ± %s" % [dec, val_c, UncertaintyText.number(unc, mini(dec, 4))]


func _ready() -> void:
	session = NotebookWorkspace.ensure_elec()
	session.open_bench()
	var shell := View.column(self)
	shell.add_theme_constant_override("separation", 8)
	var header := View.row(shell)
	header.add_theme_constant_override("separation", 10)
	header.add_child(View.label(tr("elec_panel.title"), "PanelTitle"))
	tab_battery = View.button(header, tr("elec_panel.tab.battery"), select_tab.bind("battery"))
	tab_battery.name = "TabBattery"
	tab_battery.toggle_mode = true
	tab_electrolysis = View.button(header, tr("elec_panel.tab.electrolysis"), select_tab.bind("electrolysis"))
	tab_electrolysis.name = "TabElectrolysis"
	tab_electrolysis.toggle_mode = true
	tab_salt = View.button(header, tr("salt_panel.tab"), select_tab.bind("salt"))
	tab_salt.name = "TabSalt"
	tab_salt.toggle_mode = true
	tab_copper = View.button(header, tr("elec_panel.tab.copper"), select_tab.bind("copper"))
	tab_copper.name = "TabCopper"
	tab_copper.toggle_mode = true
	for which: String in ADV_TABS:
		var button := View.button(header, tr(ADV_TABS[which][0]), select_tab.bind(which))
		button.name = ADV_TABS[which][1]
		button.toggle_mode = true
		tab_adv[which] = button
	tab_aluminium = View.button(header, tr("al_panel.tab"), select_tab.bind("aluminium"))
	tab_aluminium.name = "TabAluminium"
	tab_aluminium.toggle_mode = true
	tab_pot_materials = View.button(header, tr("potm_panel.tab"), select_tab.bind("pot-materials"))
	tab_pot_materials.name = "TabPotMaterials"
	tab_pot_materials.toggle_mode = true
	var spacer := Control.new()
	spacer.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	header.add_child(spacer)
	View.button(header, tr("recovery_panel.ready.button"), func():
		var owner_screen := get_parent().get_parent()
		if owner_screen.has_method("refresh"): owner_screen.refresh()
		get_parent().queue_free()).name = "CloseElecPanel"

	_shell = shell
	elec_columns = View.row(shell)
	elec_columns.name = "ElecColumns"
	elec_columns.size_flags_vertical = Control.SIZE_EXPAND_FILL
	elec_columns.add_theme_constant_override("separation", 10)
	_build_samples(elec_columns)
	_build_operations(elec_columns)
	_build_notebook(elec_columns)
	status = View.label("", "DangerLabel", true)
	status.name = "ElecStatus"
	shell.add_child(status)
	SandboxWorkspace.changed.connect(_world_changed)
	_sync_tabs()
	refresh()


func _world_changed() -> void:
	if is_inside_tree() and not _working: refresh()


func select_tab(which: String) -> void:
	if which not in TABS or which == active_tab: return
	active_tab = which
	status.text = ""
	if which == "salt" and salt == null:
		salt = SaltView.new()
		salt.name = "SaltCellView"
		salt.size_flags_vertical = Control.SIZE_EXPAND_FILL
		_shell.add_child(salt)
	if ADV_TABS.has(which) and not adv_views.has(which):
		var view := AdvBenchView.new()
		view.tab = which
		view.name = str(ADV_TABS[which][1]) + "View"
		view.size_flags_vertical = Control.SIZE_EXPAND_FILL
		adv_views[which] = view
		_shell.add_child(view)
	if which == "aluminium" and aluminium == null:
		aluminium = AluminiumView.new()
		aluminium.name = "AluminiumView"
		aluminium.size_flags_vertical = Control.SIZE_EXPAND_FILL
		_shell.add_child(aluminium)
	if which == "pot-materials" and pot_materials == null:
		pot_materials = PotMaterialsView.new()
		pot_materials.name = "PotMaterialsView"
		pot_materials.size_flags_vertical = Control.SIZE_EXPAND_FILL
		_shell.add_child(pot_materials)
	_sync_tabs()
	refresh()


func _sync_tabs() -> void:
	if tab_battery == null: return
	tab_battery.set_pressed_no_signal(active_tab == "battery")
	tab_electrolysis.set_pressed_no_signal(active_tab == "electrolysis")
	tab_salt.set_pressed_no_signal(active_tab == "salt")
	tab_copper.set_pressed_no_signal(active_tab == "copper")
	tab_aluminium.set_pressed_no_signal(active_tab == "aluminium")
	tab_pot_materials.set_pressed_no_signal(active_tab == "pot-materials")
	for which: String in tab_adv:
		tab_adv[which].set_pressed_no_signal(active_tab == which)
	var own_view := active_tab in OWN_TABS or ADV_TABS.has(active_tab)
	elec_columns.visible = not own_view
	status.visible = not own_view
	if salt != null: salt.visible = active_tab == "salt"
	if aluminium != null: aluminium.visible = active_tab == "aluminium"
	if pot_materials != null: pot_materials.visible = active_tab == "pot-materials"
	for which: String in adv_views:
		adv_views[which].visible = active_tab == which
	if own_view: return
	battery_left.visible = active_tab == "battery"
	electrolysis_left.visible = active_tab == "electrolysis"
	battery_center.visible = active_tab == "battery"
	electrolysis_center.visible = active_tab == "electrolysis"
	copper_left.visible = active_tab == "copper"
	copper_center.visible = active_tab == "copper"


func _dropdown(parent: Control, node_name: String) -> OptionButton:
	var control := OptionButton.new()
	control.name = node_name
	control.fit_to_longest_item = false
	control.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	control.clip_text = true
	control.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	control.custom_minimum_size = Vector2(100, 24)
	parent.add_child(control)
	return control


func _grams_spin(parent: Control, node_name: String, initial: float, maximum: float = 5000.0) -> SpinBox:
	var control := SpinBox.new()
	control.name = node_name
	control.min_value = 0.1
	control.max_value = maximum
	control.step = 0.1
	control.value = initial
	control.suffix = " g"
	control.custom_minimum_size = Vector2(88, 24)
	control.value_changed.connect(func(_v: float):
		if not draft.is_empty(): _refresh_estimates())
	parent.add_child(control)
	return control


func _feed_row(parent: Control, prefix: String, label_key: String, initial_g: float, inline_label: bool = false) -> Array:
	var line := View.row(parent)
	line.add_theme_constant_override("separation", 4)
	if not label_key.is_empty():
		var head := View.label(tr(label_key), "MutedLabel", not inline_label)
		head.name = prefix + "Label"
		if inline_label: line.add_child(head)
		else:
			parent.add_child(head)
			parent.move_child(head, line.get_index())
	var pick := _dropdown(line, prefix)
	var grams := _grams_spin(line, prefix + "Grams", initial_g)
	return [pick, grams]


func _formatted_spin(parent: Control, key: String, minimum: float, maximum: float, step_val: float, initial: float, node_name: String) -> SpinBox:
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
	control.custom_minimum_size = Vector2(110, 28)
	line.add_child(control)
	var render := func(v: float):
		var tmpl := tr(key)
		text.text = tmpl % (int(round(v)) if tmpl.contains("%d") else Metallurgy._number_text(v))
		if not draft.is_empty(): _refresh_estimates()
	control.value_changed.connect(render)
	render.call(initial)
	return control


func _build_samples(parent: Control) -> void:
	var frame := View.panel(parent, tr("ceramics_panel.column.samples"), 385)
	_left_scroll = View.scrollbox(frame)
	_left_scroll.name = "ElecSamplesScroll"
	var left := View.column(_left_scroll)
	left.add_theme_constant_override("separation", 1)

	var src_row := View.row(left)
	src_row.add_theme_constant_override("separation", 4)
	source_choice = _dropdown(src_row, "ElecSources")
	source_choice.item_selected.connect(func(_i: int):
		source_choice.tooltip_text = source_choice.get_item_text(source_choice.selected) if source_choice.selected >= 0 else "")
	View.button(src_row, tr("ceramics_panel.observe"), _queue_observe_lot).name = "ObserveLot"

	left.add_child(View.label(tr("elec_panel.prepare_solution"), "NoteLabel"))
	var sol_pair := _feed_row(left, "PrepareSolvent", "elec_panel.prepare_solvent", 100.0, true)
	prepare_solvent = sol_pair[0]
	prepare_solvent_grams = sol_pair[1]
	var salt_pair := _feed_row(left, "PrepareSalt", "elec_panel.prepare_salt", 10.0, true)
	prepare_salt = salt_pair[0]
	prepare_salt_grams = salt_pair[1]

	battery_left = View.column(left)
	battery_left.name = "ElecBatteryLeft"
	battery_left.add_theme_constant_override("separation", 1)
	var z_pair := _feed_row(battery_left, "DaniellZinc", "elec_panel.obs.anode", 40.0, true)
	daniell_zinc = z_pair[0]
	daniell_zinc_grams = z_pair[1]
	var c_pair := _feed_row(battery_left, "DaniellCopper", "elec_panel.obs.cathode", 40.0, true)
	daniell_copper = c_pair[0]
	daniell_copper_grams = c_pair[1]
	var a_pair := _feed_row(battery_left, "DaniellAnolyte", "elec_panel.obs.anolyte", 200.0)
	daniell_anolyte = a_pair[0]
	daniell_anolyte_grams = a_pair[1]
	var ca_pair := _feed_row(battery_left, "DaniellCatholyte", "elec_panel.obs.catholyte", 200.0)
	daniell_catholyte = ca_pair[0]
	daniell_catholyte_grams = ca_pair[1]

	electrolysis_left = View.column(left)
	electrolysis_left.name = "ElecElectrolysisLeft"
	electrolysis_left.add_theme_constant_override("separation", 3)
	var ea_pair := _feed_row(electrolysis_left, "ElectrolysisAnode", "elec_panel.obs.anode", 15.0, true)
	cell_anode = ea_pair[0]
	cell_anode_grams = ea_pair[1]
	var ec_pair := _feed_row(electrolysis_left, "ElectrolysisCathode", "elec_panel.obs.cathode", 15.0, true)
	cell_cathode = ec_pair[0]
	cell_cathode_grams = ec_pair[1]
	var eb_pair := _feed_row(electrolysis_left, "ElectrolysisBath", "elec_panel.bath_liquid", 200.0, true)
	cell_bath = eb_pair[0]
	cell_bath_grams = eb_pair[1]

	copper_left = View.column(left)
	copper = CopperView.new(self)
	copper.build_left(copper_left)

	left.add_child(HSeparator.new())
	var cal_head := View.row(left)
	cal_head.add_theme_constant_override("separation", 6)
	cal_head.add_child(View.label(tr("elec_panel.instrument_section"), "NoteLabel"))
	instrument_status = View.label("", "MutedLabel")
	instrument_status.name = "ElecInstrumentStatus"
	cal_head.add_child(instrument_status)
	var inst_row := View.row(left)
	inst_row.add_theme_constant_override("separation", 4)
	instrument_choice = _dropdown(inst_row, "ElecInstrument")
	for entry: Array in INSTRUMENTS:
		View.add_option(instrument_choice, tr(entry[1]), entry[0])
	instrument_choice.item_selected.connect(func(_i: int): _render_instruments(_bench()))
	View.button(inst_row, tr("elec_panel.calibrate"), _queue_calibrate).name = "ElecCalibrate"
	left.add_child(View.label(tr("elec_panel.note.uncalibrated_meters"), "MutedLabel", true))


func _build_operations(parent: Control) -> void:
	var frame := View.panel(parent, tr("metallurgy_panel.column.operations"), 470)
	frame.get_parent().size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_operations_scroll = View.scrollbox(frame)
	_operations_scroll.name = "ElecOperationsScroll"
	var col := View.column(_operations_scroll)
	col.add_theme_constant_override("separation", 5)

	View.button(col, tr("elec_panel.prepare_solution"), _queue_prepare_solution).name = "PrepareSolution"
	col.add_child(HSeparator.new())

	battery_center = View.column(col)
	battery_center.name = "ElecBatteryOps"
	battery_center.add_theme_constant_override("separation", 5)
	var bat_top := View.row(battery_center)
	bat_top.add_theme_constant_override("separation", 6)
	View.button(bat_top, tr("elec_panel.assemble_daniell"), _queue_assemble_daniell).name = "AssembleDaniell"
	View.button(bat_top, tr("elec_panel.measure_voltage"), func(): add_step({"kind": "measure_voltage"})).name = "MeasureVoltage"
	battery_center.add_child(HSeparator.new())
	discharge_minutes = _formatted_spin(battery_center, "elec_panel.input.minutes", 0.1, 1440.0, 0.1, 5.0, "DischargeMinutes")
	discharge_resistance = _formatted_spin(battery_center, "elec_panel.input.resistance", 0.0, 10000.0, 0.5, 10.0, "DischargeResistance")
	View.button(battery_center, tr("elec_panel.discharge"), func():
		add_step({"kind": "discharge", "minutes": discharge_minutes.value, "resistance_ohm": discharge_resistance.value})).name = "DischargeBattery"
	battery_center.add_child(HSeparator.new())
	var bat_look := View.row(battery_center)
	bat_look.add_theme_constant_override("separation", 6)
	View.button(bat_look, tr("elec_panel.weigh_electrodes"), func(): add_step({"kind": "weigh_electrodes", "cell": "auto:battery"})).name = "WeighBattery"
	View.button(bat_look, tr("ceramics_panel.observe"), func(): add_step({"kind": "observe", "target": "auto:battery"})).name = "ObserveBattery"
	View.button(bat_look, tr("elec_panel.disassemble"), func(): add_step({"kind": "disassemble", "cell": "auto:battery"})).name = "DisassembleBattery"

	electrolysis_center = View.column(col)
	electrolysis_center.name = "ElecElectrolysisOps"
	electrolysis_center.add_theme_constant_override("separation", 5)
	View.button(electrolysis_center, tr("elec_panel.assemble_electrolysis"), _queue_assemble_electrolysis).name = "AssembleElectrolysis"
	electrolysis_center.add_child(HSeparator.new())
	battery_count = _formatted_spin(electrolysis_center, "elec_panel.input.battery_count", 1, 12, 1, 3, "ElectrolysisBatteryCount")
	var bat_cfg := View.row(electrolysis_center)
	bat_cfg.add_theme_constant_override("separation", 6)
	battery_wiring = _dropdown(bat_cfg, "ElectrolysisWiring")
	View.add_option(battery_wiring, tr("elec_panel.wiring.series"), true)
	View.add_option(battery_wiring, tr("elec_panel.wiring.parallel"), false)
	electrolysis_battery_minutes = _formatted_spin(electrolysis_center, "elec_panel.input.minutes", 0.1, 1440.0, 0.1, 10.0, "ElectrolysisBatteryMinutes")
	View.button(electrolysis_center, tr("elec_panel.electrolyze_battery"), func():
		add_step({"kind": "electrolyze_battery", "cells": int(round(battery_count.value)), "series": bool(View.value(battery_wiring)), "minutes": electrolysis_battery_minutes.value})).name = "ElectrolyzeBattery"
	electrolysis_center.add_child(HSeparator.new())
	supply_current = _formatted_spin(electrolysis_center, "elec_panel.input.current", 0.01, 10.0, 0.01, 0.10, "ElectrolysisSupplyCurrent")
	supply_minutes = _formatted_spin(electrolysis_center, "elec_panel.input.minutes", 0.1, 1440.0, 0.1, 30.0, "ElectrolysisSupplyMinutes")
	View.button(electrolysis_center, tr("elec_panel.electrolyze_supply"), func():
		add_step({"kind": "electrolyze_supply", "current_a": supply_current.value, "minutes": supply_minutes.value})).name = "ElectrolyzeSupply"
	var supply_note := View.label(tr("elec_panel.note.power_supply"), "MutedLabel", true)
	supply_note.name = "ElecSupplyNote"
	electrolysis_center.add_child(supply_note)
	electrolysis_center.add_child(HSeparator.new())
	var el_look := View.row(electrolysis_center)
	el_look.add_theme_constant_override("separation", 6)
	View.button(el_look, tr("elec_panel.weigh_electrodes"), func(): add_step({"kind": "weigh_electrodes", "cell": "auto:electrolysis"})).name = "WeighElectrolysis"
	View.button(el_look, tr("elec_panel.measure_gas"), func(): add_step({"kind": "measure_gas"})).name = "MeasureGas"
	View.button(el_look, tr("ceramics_panel.observe"), func(): add_step({"kind": "observe", "target": "auto:electrolysis"})).name = "ObserveElectrolysis"
	View.button(el_look, tr("elec_panel.disassemble"), func(): add_step({"kind": "disassemble", "cell": "auto:electrolysis"})).name = "DisassembleElectrolysis"

	copper_center = View.column(col)
	copper.build_center(copper_center)

	col.add_child(HSeparator.new())
	col.add_child(View.label(tr("research_work.draft.title"), "NoteLabel"))
	draft_rows = View.column(col)
	draft_rows.name = "ElecDraftRows"
	draft_rows.add_theme_constant_override("separation", 2)
	draft_estimate = View.label("", "MutedLabel", true)
	draft_estimate.name = "ElecDraftEstimate"
	col.add_child(draft_estimate)
	var actions := View.row(col)
	actions.name = "ElecDraftActions"
	View.button(actions, tr("research_work.draft.request"), request_draft).name = "ElecDraftRequest"
	View.button(actions, tr("research_work.draft.clear"), clear_draft).name = "ElecDraftClear"

	col.add_child(HSeparator.new())
	pending_line = View.label("", "NoteLabel", true)
	pending_line.name = "ElecPending"
	col.add_child(pending_line)
	results = View.column(col)
	results.name = "ElecResults"
	results.add_theme_constant_override("separation", 2)


func _build_notebook(parent: Control) -> void:
	var frame := View.panel(parent, tr("recovery_panel.ready.label_10"), 310)
	var scroll := View.scrollbox(frame)
	scroll.name = "ElecNotebookScroll"
	var right := View.column(scroll)
	right.add_theme_constant_override("separation", 5)

	study_column = StudyColumn.new(_study_spec())
	study_column.build(right)
	_alias_study_column()
	right.add_child(HSeparator.new())
	records = View.column(right)
	records.name = "ElecRecords"
	records.add_theme_constant_override("separation", 6)


## What the shared research column needs of this screen (NOTE2d).
func _study_spec() -> Dictionary:
	return {
		"names": {"claim": "ElecClaim", "add": "ElecAddClaim", "predicted": "ElecPredicted", "tolerance": "ElecTolerance", "predict": "ElecPredict", "role": "ElecEvidenceRole", "link": "ElecEvidence", "stage": "ElecStage", "limits": "ElecLimits"},
		"claim_id": _claim_id,
		"set_claim": func(id: int): session.set_claim(id),
		"result": _notebook_result,
		"own": record_is_elec,
		"source": evidence_source,
		"number": {"spin": PREDICT_SPECS.emf.spin, "tolerance": PREDICT_SPECS.emf.tolerance,
			"label": func(v: float): return _predict_label(v),
			"statement": func(v: float): return _predict_statement(v),
			"unit": func(): return str(PREDICT_SPECS[_prediction_target()].unit),
			"scale": func(): return float(PREDICT_SPECS[_prediction_target()].scale)},
	}


## MET2S-1: what the prediction is of: the reading the claim is compared with
## (a liquid's g/L or a fraction of an analysis of the copper items), else the
## open-circuit voltage (as MET3S.1's lead and silver fractions).
const PREDICT_SPECS := {
	"emf": {"unit": "Volt", "scale": 1.0,
		"spin": {"min": 0.0, "max": 20.0, "step": 0.01, "suffix": " V", "value": 1.1},
		"tolerance": {"min": 0.01, "max": 10.0, "step": 0.01, "suffix": " V", "value": 0.02}},
	"liquor": {"unit": "KilogramPerCubicMetre", "scale": 1.0,
		"spin": {"min": 0.0, "max": 400.0, "step": 0.01, "suffix": " g/L", "value": 10.0},
		"tolerance": {"min": 0.01, "max": 200.0, "step": 0.01, "suffix": " g/L", "value": 1.0}},
	"grams": {"unit": "Kilogram", "scale": 0.001,
		"spin": {"min": 0.0, "max": 2000.0, "step": 0.001, "suffix": " g", "value": 1.0},
		"tolerance": {"min": 0.001, "max": 500.0, "step": 0.001, "suffix": " g", "value": 0.05}},
	"percent": {"unit": "Fraction", "scale": 0.01,
		"spin": {"min": 0.0, "max": 100.0, "step": 0.001, "suffix": " %", "value": 50.0},
		"tolerance": {"min": 0.001, "max": 50.0, "step": 0.001, "suffix": " %", "value": 1.0}},
}
var _prediction_shown := "emf"


func _prediction_target() -> String:
	if study_column == null: return "emf"
	var found: Variant = StudyColumn.datum_of(study_column._baseline_source())
	if found is Dictionary and found.has("Measurement"):
		var instrument := str(found.Measurement.get("instrument", ""))
		if CopperView.is_analysis(instrument):
			if CopperView.is_mass_reading(instrument): return "grams"
			return "liquor" if CopperView.is_liquid_reading(instrument) else "percent"
	return "emf"


func _predict_label(v: float) -> String:
	match _prediction_target():
		"liquor": return tr("elec_panel.copper.predict_liquor") % Metallurgy._number_text(v)
		"percent": return tr("elec_panel.copper.predict_percent") % Metallurgy._number_text(v)
		"grams": return tr("elec_panel.copper.predict_grams") % Metallurgy._number_text(v, 3)
	return tr("elec_panel.predict_emf") % ("%.2f" % v)


func _predict_statement(v: float) -> String:
	match _prediction_target():
		"liquor": return SavedText.elec_prediction_liquor(v)
		"percent": return SavedText.elec_prediction_percent(v)
		"grams": return SavedText.elec_prediction_grams(v)
	return SavedText.elec_prediction_emf(v)


## The prediction's input follows the reading it is compared with.
func _sync_prediction_target() -> void:
	if study_column == null: return
	var target := _prediction_target()
	if target == _prediction_shown: return
	_prediction_shown = target
	StudyColumn.configure(study_column.predicted, PREDICT_SPECS[target].spin)
	StudyColumn.configure(study_column.tolerance, PREDICT_SPECS[target].tolerance)
	study_column._render_prediction()


func _alias_study_column() -> void:
	claim = study_column.claim
	role = study_column.role
	study_line = study_column.study_line
	study_limits = study_column.study_limits
	predicted_label = study_column.predicted_label
	predicted = study_column.predicted
	tolerance = study_column.tolerance


# --- sources & feeds ----------------------------------------------------------

func _bench() -> Dictionary:
	var bench: Variant = session.get_state().get("bench")
	return bench if bench is Dictionary else {}


func _lots_ordered() -> Array:
	var lots: Array = _bench().get("lots", [])
	var by_id := {}
	for lot: Dictionary in lots:
		by_id[str(lot.id)] = lot
	var ordered: Array = []
	for id: String in STOCK_ORDER:
		if by_id.has(id): ordered.append(by_id[id])
	for lot: Dictionary in lots:
		if not STOCK_ORDER.has(str(lot.id)): ordered.append(lot)
	return ordered


func _fill_dropdown(control: OptionButton, entries: Array, default_id: String) -> void:
	var prev := str(View.value(control)) if control.item_count > 0 else default_id
	control.clear()
	for entry: Dictionary in entries:
		View.add_option(control, str(entry.name), str(entry.id))
	if not prev.is_empty(): View.choose(control, prev)
	if control.selected < 0 and not default_id.is_empty(): View.choose(control, default_id)
	if control.selected < 0 and control.item_count > 0: control.select(0)
	control.tooltip_text = control.get_item_text(control.selected) if control.selected >= 0 else ""


func _render_sources() -> void:
	var ordered := _lots_ordered()
	var fresh := ""
	var now_ids := {}
	var items: Array = []
	var electrodes: Array = []
	var liquids: Array = []
	var salts: Array = []
	for lot: Dictionary in ordered:
		var id := str(lot.id)
		var tag := str(lot.tag)
		var name := lot_name(id, tag, lot.get("material"))
		var text := _item_text(id, name, float(lot.get("kg", 0.0)))
		items.append({"id": id, "tag": tag, "name": name, "text": text})
		now_ids[id] = true
		if not _known_lots.is_empty() and not _known_lots.has(id) and tag in ["prepared", "used_anode", "used_cathode", "used_anolyte", "used_catholyte", "cathode_gas", "anode_gas"]:
			fresh = id
		if id in ELECTRODE_STOCKS or tag in ["used_anode", "used_cathode"]:
			electrodes.append({"id": id, "name": name})
		elif id in LIQUID_STOCKS or tag in ["prepared", "used_anolyte", "used_catholyte"]:
			liquids.append({"id": id, "name": name})
		elif id in SALT_STOCKS:
			salts.append({"id": id, "name": name})
	_known_lots = now_ids
	if JSON.stringify(items) != JSON.stringify(source_items):
		var chosen: Variant = View.value(source_choice) if source_choice.item_count > 0 else null
		source_items = items
		source_choice.clear()
		for item: Dictionary in items:
			View.add_option(source_choice, str(item.text), str(item.id))
		if chosen != null: View.choose(source_choice, chosen)
		_fill_dropdown(prepare_solvent, liquids, "elec-water")
		_fill_dropdown(prepare_salt, salts, "elec-chalcanthite")
		_fill_dropdown(daniell_zinc, electrodes, "elec-zinc-plate")
		_fill_dropdown(daniell_copper, electrodes, "elec-copper-plate")
		_fill_dropdown(daniell_anolyte, liquids, "elec-znso4-1m")
		_fill_dropdown(daniell_catholyte, liquids, "elec-cuso4-1m")
		_fill_dropdown(cell_anode, electrodes, "elec-platinum-strip")
		_fill_dropdown(cell_cathode, electrodes, "elec-platinum-strip")
		_fill_dropdown(cell_bath, liquids, "elec-h2so4-1m")
		copper.render_sources(ordered)
	if not fresh.is_empty():
		View.choose(source_choice, fresh)
	source_choice.tooltip_text = source_choice.get_item_text(source_choice.selected) if source_choice.selected >= 0 else ""


func _render_instruments(bench: Dictionary) -> void:
	if instrument_status == null or instrument_choice == null: return
	var cal: Dictionary = bench.get("calibrated", {})
	var id := str(View.value(instrument_choice))
	var ok := bool(cal.get(id, false))
	instrument_status.text = tr("lab_bench.measurement_parts.calibration" if ok else "lab_bench.measurement_parts.text")


func _lot_display(id: String) -> String:
	for item: Dictionary in source_items:
		if str(item.id) == id: return str(item.name)
	return lot_name(id, "", null)


func _queue_observe_lot() -> void:
	var id := str(View.value(source_choice))
	if id.is_empty(): return
	add_step({"kind": "observe", "target": id, "name": _lot_display(id)})


func _queue_prepare_solution() -> void:
	var sol := str(View.value(prepare_solvent))
	var salt := str(View.value(prepare_salt))
	add_step({
		"kind": "prepare_solution",
		"solvent": sol,
		"solvent_grams": prepare_solvent_grams.value,
		"salt": salt,
		"salt_grams": prepare_salt_grams.value,
		"name": _lot_display(sol) + " + " + _lot_display(salt),
	})


func _queue_assemble_daniell() -> void:
	add_step({
		"kind": "assemble_daniell",
		"zinc": str(View.value(daniell_zinc)),
		"zinc_grams": daniell_zinc_grams.value,
		"copper": str(View.value(daniell_copper)),
		"copper_grams": daniell_copper_grams.value,
		"anolyte": str(View.value(daniell_anolyte)),
		"anolyte_grams": daniell_anolyte_grams.value,
		"catholyte": str(View.value(daniell_catholyte)),
		"catholyte_grams": daniell_catholyte_grams.value,
	})


func _queue_assemble_electrolysis() -> void:
	add_step({
		"kind": "assemble_electrolysis",
		"anode": str(View.value(cell_anode)),
		"anode_grams": cell_anode_grams.value,
		"cathode": str(View.value(cell_cathode)),
		"cathode_grams": cell_cathode_grams.value,
		"bath": str(View.value(cell_bath)),
		"bath_grams": cell_bath_grams.value,
	})


func _queue_calibrate() -> void:
	var id := str(View.value(instrument_choice))
	add_step({"kind": "calibrate", "instrument": id, "name": _instrument_label(id)})


# --- the draft ----------------------------------------------------------------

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


static func _action_of(step: Dictionary) -> String:
	if CopperView.STEPS.has(str(step.kind)): return CopperView.action_of(step)
	return str(STEPS[str(step.kind)][0])


static func draft_action(steps: Array) -> String:
	# MET2S-1: a copper item's main step names the work before the plain weighings do.
	for step: Dictionary in steps:
		if str(step.kind) in CopperView.MAIN_STEPS: return _action_of(step)
	for step: Dictionary in steps:
		if str(step.kind) in MAIN_STEPS or str(step.kind) in CopperView.MAIN_STEPS: return _action_of(step)
	return _action_of(steps[0]) if not steps.is_empty() else "prepare_solution"


func request_draft() -> Dictionary:
	if draft.is_empty(): return {"ok": false}
	var steps := _draft_steps()
	var response := _request(steps, draft_action(steps), find_child("ElecDraftActions", true, false))
	if response.get("ok", false):
		draft.clear()
		_render_draft()
	return response


func _step_text(step: Dictionary) -> String:
	var kind := str(step.kind)
	if CopperView.STEPS.has(kind): return CopperView.step_text(step)
	var parts: Array[String] = [tr(str(STEPS[kind][1]))]
	match kind:
		"prepare_solution", "observe", "calibrate":
			if not str(step.get("name", "")).is_empty(): parts.append(str(step.name))
		"discharge":
			parts.append(tr("elec_panel.input.minutes") % Metallurgy._number_text(float(step.minutes)))
			parts.append(tr("elec_panel.input.resistance") % Metallurgy._number_text(float(step.resistance_ohm)))
		"electrolyze_battery":
			parts.append(tr("elec_panel.input.battery_count") % int(step.cells))
			parts.append(tr("elec_panel.wiring.series" if bool(step.series) else "elec_panel.wiring.parallel"))
			parts.append(tr("elec_panel.input.minutes") % Metallurgy._number_text(float(step.minutes)))
		"electrolyze_supply":
			parts.append(tr("elec_panel.input.current") % Metallurgy._number_text(float(step.current_a)))
			parts.append(tr("elec_panel.input.minutes") % Metallurgy._number_text(float(step.minutes)))
	return "　".join(PackedStringArray(parts))


func _render_draft() -> void:
	View.clear(draft_rows)
	for index in draft.size():
		var line := View.row(draft_rows)
		line.name = "ElecDraftStep_%d" % (index + 1)
		var text := View.label(tr("research_work.draft.number") % (index + 1) + " " + _step_text(draft[index]), "MonoLabel", true)
		text.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		line.add_child(text)
		var remove := View.button(line, tr("research_work.draft.remove"), remove_step.bind(index))
		remove.name = "ElecDraftRemove_%d" % (index + 1)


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
			Work.lock(elec_columns, false, KEEP)
			_worked(response))
		if begun.get("ok", false):
			_working = true
			Work.lock(elec_columns, true, KEEP)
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


static func record_is_elec(record: Dictionary) -> bool:
	var method := str(record.metadata.get("method", ""))
	var panel_name := SavedText.WORK_PANEL_NAME.format({"panel": KEY, "action": ""})
	if method.begins_with(panel_name) or method in [SavedText.ELEC_EMF, SavedText.ELEC_DISCHARGE, SavedText.ELEC_WEIGH, SavedText.ELEC_GAS_VOLUME]:
		return true
	return method.begins_with(SavedText.ELEC_ELECTROLYSIS.split("{")[0])


func evidence_source() -> Dictionary:
	if NotebookWorkspace.notebook == null: return {}
	var listed: Array = NotebookWorkspace.notebook.get_state().get("records", [])
	for index in range(listed.size() - 1, -1, -1):
		var record: Dictionary = listed[index]
		if not record_is_elec(record): continue
		var emf_found := {}
		var gas_found := {}
		var weigh_found := {}
		var assay_found := {}
		for step_index in range(record.steps.size() - 1, -1, -1):
			var step: Dictionary = record.steps[step_index]
			var operation: Variant = step.operation
			if not operation is Dictionary: continue
			var source := {"record": record.metadata.id, "step": step_index}
			var measured: Array = step.report.get("measurements", [])
			if emf_found.is_empty() and operation.has("MeasureOpenCircuitVoltage") and not measured.is_empty():
				emf_found = {"source": source.merged({"datum": {"Measurement": 0}}), "rationale": SavedText.ELEC_EMF}
			elif gas_found.is_empty() and operation.has("MeasureElectroGasVolume") and not measured.is_empty():
				gas_found = {"source": source.merged({"datum": {"Measurement": 0}}), "rationale": SavedText.ELEC_GAS_VOLUME}
			elif weigh_found.is_empty() and operation.has("WeighElectroElectrode") and not measured.is_empty():
				weigh_found = {"source": source.merged({"datum": {"Measurement": 0}}), "rationale": SavedText.ELEC_WEIGH}
			elif assay_found.is_empty():
				# MET2S-1: the first reading of an analysis of the copper items.
				for datum in measured.size():
					if CopperView.is_analysis(str(measured[datum].get("instrument", ""))):
						assay_found = {"source": source.merged({"datum": {"Measurement": datum}}), "rationale": SavedText.ELEC_COPPER_ASSAY}
						break
		if not emf_found.is_empty(): return emf_found
		if not gas_found.is_empty(): return gas_found
		# MET2S-1.1: a run's worked readings (the anode's loss, the cathode's gain,
		# the current efficiency) are better evidence than its bare weighings.
		if not assay_found.is_empty(): return assay_found
		if not weigh_found.is_empty(): return weigh_found
	return {}


func _render_records() -> void:
	View.clear(records)
	var notebook: RefCounted = NotebookWorkspace.notebook
	if notebook == null: return
	var dates: Dictionary = SandboxWorkspace.session.research_record_dates() if SandboxWorkspace.active and SandboxWorkspace.session != null and SandboxWorkspace.session.has_method("research_record_dates") else {}
	var shown := 0
	var listed: Array = notebook.get_state().get("records", [])
	for index in range(listed.size() - 1, -1, -1):
		var record: Dictionary = listed[index]
		if not record_is_elec(record): continue
		var box := View.column(records)
		box.add_theme_constant_override("separation", 2)
		var id := int(record.metadata.id)
		var method_text := SavedText.display(record.metadata.get("method", ""))
		box.add_child(View.label("#%d  %s" % [id, method_text], "NoteLabel", true))
		var span: Variant = dates.get("records", {}).get(str(id))
		if span is Dictionary:
			box.add_child(View.label(tr("research_work.notebook.dates") % [int(span.started_day), int(span.completed_day)], "MutedLabel"))
		for step: Dictionary in record.steps:
			var op_line := View.operation_text(step.operation)
			if not op_line.is_empty(): box.add_child(View.label(op_line, "MutedLabel", true))
			for notice in step.report.get("notices", []):
				if notice is String and notice == "UncalibratedInstrument":
					box.add_child(View.label(tr("research_notebook.notice_text.uncalibrated_instrument"), "WarningLabel", true))
			for reading: Dictionary in step.report.get("measurements", []):
				box.add_child(View.label(View.quantity_text(reading), "MonoLabel", true))
			for seen: Dictionary in step.report.get("observations", []):
				var line := View.observation_text(seen.kind, str(seen.vessel))
				if not line.is_empty(): box.add_child(View.label(line, "NoteLabel", true))
		shown += 1
		if shown >= 6: break
	study_column.render()


# --- the bench ----------------------------------------------------------------

func refresh() -> void:
	if session == null or status == null: return
	if SandboxWorkspace.active: _day = int(SandboxWorkspace.state().get("day", 0))
	if salt != null and salt.visible: salt.refresh()
	if aluminium != null and aluminium.visible: aluminium.refresh()
	for view: Control in adv_views.values():
		if view.visible: view.refresh()
	var job := Work.pending(KEY)
	Work.lock(elec_columns, not job.is_empty() or _working, KEEP)
	pending_line.text = Work.pending_text(job) if not job.is_empty() else ""
	pending_line.visible = not pending_line.text.is_empty()
	if not job.is_empty(): status.text = pending_line.text
	elif status.text == _pending_text: status.text = ""
	_pending_text = pending_line.text
	var bench := _bench()
	_render_sources()
	_render_instruments(bench)
	_render_results(bench)
	var snapshot := JSON.stringify([active_tab, bench.get("batches"), bench.get("voltage"), bench.get("discharge"), bench.get("electrolysis"), bench.get("weighed"), bench.get("gas"), bench.get("seen")])
	if snapshot != _shown_results and not _shown_results.is_empty():
		_scroll_to_results.call_deferred()
	_shown_results = snapshot
	_render_records()
	_sync_prediction_target()
	_refresh_estimates()


func _scroll_to_results() -> void:
	for _i in range(2):
		if not is_inside_tree(): return
		await get_tree().process_frame
	if is_instance_valid(_operations_scroll) and is_instance_valid(results):
		_operations_scroll.scroll_vertical = maxi(0, int(results.position.y) - 8)


func _group_result(parent: Control, text: String, variation: String, node_name: String) -> void:
	if text.is_empty(): return
	var line := View.label(text, variation, true)
	line.name = node_name
	parent.add_child(line)


func _render_run_readings(parent: Control, run: Dictionary, prefix: String) -> void:
	if run.get("voltage") is Dictionary:
		_group_result(parent, tr("elec_panel.reading.voltage") % _measure_text(run.voltage, 1.0, 3), "MonoLabel", prefix + "Voltage")
	if run.get("current") is Dictionary:
		_group_result(parent, tr("elec_panel.reading.current") % _measure_text(run.current, 1.0, 3), "MonoLabel", prefix + "Current")
	if run.get("charge_c") != null:
		_group_result(parent, tr("elec_panel.reading.charge") % View.significant(float(run.charge_c), 4), "MonoLabel", prefix + "Charge")
	if run.get("temperature") is Dictionary:
		_group_result(parent, tr("elec_panel.reading.temperature") % _temp_text(run.temperature), "MonoLabel", prefix + "Temperature")


func _elec_records() -> Array:
	if NotebookWorkspace.notebook == null: return []
	var out: Array = []
	for record: Dictionary in NotebookWorkspace.notebook.get_state().get("records", []):
		if record_is_elec(record):
			out.append(record)
	return out


func _batch_heading(batch: Dictionary, elec_records: Array, dates: Dictionary) -> String:
	var action := str(batch.get("action", ""))
	var work_name := str(tr("research_work.job.panel_name") % [tr("elec_panel.title"), SavedText.action_name(action)]) if not action.is_empty() else str(tr("elec_panel.title"))
	var day := _day
	var b_idx := int(batch.get("batch_index", -1))
	var b_cnt := int(batch.get("batch_count", 0))
	if b_idx >= 0 and b_cnt > 0 and elec_records.size() >= b_cnt:
		var record: Dictionary = elec_records[elec_records.size() - b_cnt + b_idx]
		var span: Variant = dates.get("records", {}).get(str(int(record.metadata.id)))
		if span is Dictionary:
			day = int(span.completed_day)
	elif SandboxWorkspace.active:
		day = int(SandboxWorkspace.state().get("day", _day))
	return tr("elec_panel.result_group") % [work_name, day]


func _render_batch(group: Control, batch: Dictionary, idx: int, elec_records: Array, dates: Dictionary) -> void:
	var prefix := "Elec" if idx == 0 else ("ElecBatch_%d_" % idx)
	_group_result(group, _batch_heading(batch, elec_records, dates), "NoteLabel", "ElecBatchHeading_%d" % idx)
	if batch.get("voltage") is Dictionary:
		_group_result(group, tr("elec_panel.reading.voltage") % _measure_text(batch.voltage, 1.0, 3), "MonoLabel", prefix + "Voltage")
	var discharge: Variant = batch.get("discharge")
	if discharge is Dictionary:
		_render_run_readings(group, discharge, prefix + "Discharge")
	var electrolysis: Variant = batch.get("electrolysis")
	if electrolysis is Dictionary:
		_render_run_readings(group, electrolysis, prefix + "Electrolysis")
	for tag: String in ["cathode_gas", "anode_gas"]:
		for gas: Dictionary in batch.get("gas", []):
			if str(gas.get("tag", "")) == tag and gas.get("volume") is Dictionary:
				var vol := _measure_text(gas.volume, 1e6, 1)
				var temp := _temp_text(gas.get("temperature"))
				var kpa := "%.1f" % float(gas.get("pressure_kpa", 101.325))
				_group_result(group, tr("elec_panel.obs." + tag) + "　" + (tr("elec_panel.reading.gas") % [vol, temp, kpa]), "MonoLabel", prefix + "Gas_" + tag)
	var weighed: Array = batch.get("weighed", [])
	for side_key: String in ["cathode", "anode"]:
		for item: Dictionary in weighed:
			if str(item.get("side", "")) == side_key and item.get("reading") is Dictionary:
				_group_result(group, tr("elec_panel.obs." + side_key) + "　" + (tr("elec_panel.reading.balance") % _measure_text(item.reading, 1000.0, 3)), "MonoLabel", prefix + "Weigh_" + side_key)
	var cal_idx := 0
	for inst_id: Variant in batch.get("calibrated", []):
		cal_idx += 1
		_group_result(group, _instrument_label(str(inst_id)) + "　" + tr("lab_bench.measurement_parts.calibration"), "NoteLabel", "%sCalibrated_%d" % [prefix, cal_idx])
	var seen_index := 0
	for entry: Dictionary in batch.get("seen", []):
		var key := str(entry.get("key", ""))
		var view: Variant = entry.get("view")
		if not view is Dictionary: continue
		if view.has("cell"):
			for line: String in View.elec_cell_lines(view.cell):
				seen_index += 1
				_group_result(group, line, "NoteLabel", "%sCellObs_%d" % [prefix, seen_index])
		elif view.has("lot"):
			var lot_label := lot_name(str(entry.get("target", "")), key, entry.get("material"))
			seen_index += 1
			_group_result(group, View.elec_observation_text(lot_label, view), "NoteLabel", "%sLotObs_%d" % [prefix, seen_index])
		elif CopperView.handles(view):
			for line: String in copper.view_lines(view):
				seen_index += 1
				_group_result(group, line, "NoteLabel", "%sCopperObs_%d" % [prefix, seen_index])
	copper.render_batch(group, batch, prefix)
	var has_run := discharge is Dictionary or electrolysis is Dictionary
	if has_run:
		_group_result(group, tr("elec_panel.note.exchange_current"), "MutedLabel", prefix + "NoteExchange")
	if bool(batch.get("viscosity_warning", false)):
		_group_result(group, tr("elec_panel.note.viscosity"), "MutedLabel", prefix + "NoteViscosity")
	if has_run:
		_group_result(group, tr("elec_panel.note.heat_capacity"), "MutedLabel", prefix + "NoteHeat")


func _render_results(bench: Dictionary) -> void:
	View.clear(results)
	var batches: Array = bench.get("batches", [])
	if batches.is_empty(): return
	var elec_records := _elec_records()
	var dates: Dictionary = SandboxWorkspace.session.research_record_dates() if SandboxWorkspace.active and SandboxWorkspace.session != null and SandboxWorkspace.session.has_method("research_record_dates") else {}
	var count := mini(3, batches.size())
	for idx in count:
		if idx > 0:
			results.add_child(HSeparator.new())
		var group := View.column(results)
		group.name = "ElecBatch_%d" % idx
		group.add_theme_constant_override("separation", 2)
		_render_batch(group, batches[idx], idx, elec_records, dates)
