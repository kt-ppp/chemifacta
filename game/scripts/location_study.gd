extends Control
## M12 industry study. Research parameters change physical flows, never bonuses.
const Bar = preload("res://scripts/sandbox_bar.gd")
const View = preload("res://scripts/research_notebook.gd")
const MapView = preload("res://scripts/location_map.gd")
const CostChart = preload("res://scripts/location_cost_chart.gd")
const PriceChart = preload("res://scripts/location_price_chart.gd")
const ContactorPicker = preload("res://scripts/contactor_picker.gd")
const DEMO_SEED := 0x4348454d
var session: RefCounted
var result: Dictionary = {}
var stage_key := "after"
var selected_id := -1
var route: OptionButton
var acid: OptionButton
var disposal: OptionButton
var notebook_source: OptionButton
var recovery_value: Label
var stripper_design: VBoxContainer
var absorber_design: VBoxContainer
var knowledge: CheckBox
var price: SpinBox
var map: Control
var chart: Control
var price_chart: Control
var selected_title: Label
var selected_total: Label
## LOC1: the recovery row of the breakdown (the recorded estimate), or why
## the ammonia process has no cost.
var recovery_note: Label
var energy: Label
var flow_details: Label
var comparison: Label
var explanation: Label
var branches: Label
var status: Label
var map_title: Label
var legend: Label
var stage_buttons: Dictionary = {}
var debounce: Timer
var build_button: Button
var construction_quote: Dictionary = {}
var capacity_factor := 1.0
## OPS1: the chosen water intake (its logistics node; -1: the site's default).
var intake_node := -1
var intake_title: Label
var intake_picker: OptionButton
var intake_note: Label
var _intake_quote: Dictionary = {}
var _source_selection := 0
const CAPACITY_FACTORS := [0.1, 0.25, 0.5, 1.0]
## OPS1 water body codes of the intake choices -> catalog keys.
const INTAKE_KINDS := {"river": "factory_operation.intake.river", "lake": "factory_operation.intake.lake"}

func _ready() -> void:
	session = ClassDB.instantiate("IndustrySession")
	_build_ui()
	SandboxWorkspace.changed.connect(schedule_refresh)
	# Explicit isolated demo: never writes RegionWorkspace or player surveys.
	var started: Dictionary = session.call("start_comparison_known", RegionWorkspace.view_session(), NotebookWorkspace.notebook) if SandboxWorkspace.active else session.start_demo(DEMO_SEED)
	if not started.get("ok", false):
		_show_error(started)
		return
	price.set_value_no_signal(float(started.options.ammonia_price))
	refresh()

func _build_ui() -> void:
	var margin := MarginContainer.new()
	margin.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	for edge in ["left","top","right","bottom"]: margin.add_theme_constant_override("margin_" + edge, 12)
	add_child(margin)
	View.add_sandbox_bar(self, "location_study", margin)
	var shell := View.column(margin)
	shell.add_theme_constant_override("separation", 8)
	var header := View.row(shell)
	# W3: 「CHEMIFACTA／立地比較（{地域名}）」 — the shown region's sites.
	View.screen_title(header, RegionWorkspace.screen_title(tr("location_study.build_ui.label")) if SandboxWorkspace.active else tr("location_study.build_ui.label"))
	var spacer := Control.new()
	spacer.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	header.add_child(spacer)
	var notice := View.label(tr("location_study.build_ui.notice"), "WarningLabel")
	notice.name = "LocationApproximation"
	shell.add_child(notice)
	var body := View.row(shell)
	body.size_flags_vertical = Control.SIZE_EXPAND_FILL
	body.add_theme_constant_override("separation",12)
	_build_controls(body)
	var center := View.column(body)
	center.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	var tabs := View.row(center)
	for entry in [["before",tr("location_study.build_ui.text")],["after",tr("location_study.build_ui.text_2")]]:
		var button := View.button(tabs, entry[1], set_stage.bind(entry[0]))
		button.toggle_mode = true
		button.name = "LocationStage_" + entry[0]
		stage_buttons[entry[0]] = button
	map_title = View.label("", "MonoLabel")
	tabs.add_child(map_title)
	var route_filter := OptionButton.new()
	route_filter.name = "LocationFlowFilter"
	route_filter.custom_minimum_size.x = 128
	for entry in [[tr("location_study.build_ui.text_3"),"all"],[tr("location_study.build_ui.text_4"),"brine"],[tr("location_study.build_ui.text_5"),"limestone"],[tr("location_study.build_ui.text_6"),"sulfur"],[tr("location_study.build_ui.text_7"),"fuel_carbon"]]: View.add_option(route_filter,entry[0],entry[1])
	route_filter.item_selected.connect(func(_index): map.set_flow_filter(str(View.value(route_filter))))
	tabs.add_child(route_filter)
	map = MapView.new()
	map.name = "LocationMap"
	map.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	map.size_flags_vertical = Control.SIZE_EXPAND_FILL
	map.custom_minimum_size = Vector2(380,320)
	center.add_child(map)
	map.candidate_selected.connect(select_candidate)
	legend = View.label("", "NoteLabel", true)
	center.add_child(legend)
	_build_details(body)
	_build_sensitivity(shell)
	status = View.label("", "NoteLabel")
	status.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	shell.add_child(status)
	debounce = Timer.new()
	debounce.one_shot = true
	debounce.wait_time = 0.16
	debounce.timeout.connect(refresh)
	add_child(debounce)

func _build_controls(parent: Node) -> void:
	var panel := View.panel(parent, tr("location_study.build_controls.panel"), 224)
	panel.get_parent().custom_minimum_size.x = 224
	var scroll := View.scrollbox(panel)
	var rows := View.column(scroll)
	route = View.option(rows, tr("location_study.build_controls.option"))
	route.name = "LocationRoute"
	for entry in [[tr("location_study.build_controls.text"),"both"],[tr("location_study.build_controls.text_2"),"leblanc"],[tr("location_study.build_controls.text_3"),"solvay"]]: View.add_option(route,entry[0],entry[1])
	notebook_source = View.option(rows,tr("location_study.build_controls.option_2"))
	notebook_source.name = "LocationNotebookSource"
	var recovery_session: RefCounted = NotebookWorkspace.ensure_recovery()
	var choices: Dictionary = recovery_session.operating_choices(NotebookWorkspace.notebook)
	for entry: Dictionary in choices.get("choices", []):
		View.add_option(notebook_source, str(entry.label), entry.conditions)
	recovery_value = View.label("", "MonoLabel", true)
	rows.add_child(recovery_value)
	rows.add_child(View.label(tr("location_study.build_controls.label"), "SectionTitle"))
	stripper_design = ContactorPicker.new()
	stripper_design.name = "ConstructionStripperDesign"
	rows.add_child(stripper_design)
	stripper_design.changed.connect(schedule_refresh)
	rows.add_child(View.label(tr("location_study.build_controls.label_2"), "SectionTitle"))
	absorber_design = ContactorPicker.new()
	absorber_design.name = "ConstructionAbsorberDesign"
	rows.add_child(absorber_design)
	absorber_design.changed.connect(schedule_refresh)
	stripper_design.load_design(choices.choices[0].conditions.get("contactor"))
	absorber_design.load_design(choices.choices[0].conditions.absorber.get("contactor"))
	notebook_source.item_selected.connect(func(_index):
		var adopted: Dictionary = View.value(notebook_source)
		stripper_design.load_design(adopted.get("contactor"))
		absorber_design.load_design(adopted.absorber.get("contactor"))
		schedule_refresh())
	acid = View.option(rows,tr("location_study.build_controls.option_3"))
	for entry in [[tr("location_study.build_controls.text_4"),"auto"],[tr("location_study.build_controls.text_5"),"purchased"],[tr("location_study.build_controls.text_6"),"onsite"]]: View.add_option(acid,entry[0],entry[1])
	disposal = View.option(rows,tr("location_study.build_controls.option_4"))
	for entry in [[tr("location_study.build_controls.text_7"),"onsite"],[tr("location_study.build_controls.text_8"),"city"]]: View.add_option(disposal,entry[0],entry[1])
	rows.add_child(View.label(tr("location_study.build_controls.label_3"), "SectionTitle"))
	knowledge = CheckBox.new()
	knowledge.name = "LocationKnownLimestone"
	knowledge.text = tr("location_study.build_controls.knowledge_text")
	knowledge.button_pressed = true
	rows.add_child(knowledge)
	rows.add_child(View.label(tr("location_study.build_controls.label_4"), "NoteLabel", true))
	for control: OptionButton in [route,acid,disposal]: control.item_selected.connect(func(_index): schedule_refresh())
	knowledge.toggled.connect(func(_pressed): schedule_refresh())

func _build_details(parent: Node) -> void:
	var panel := View.panel(parent,tr("location_study.build_details.panel"),320)
	panel.get_parent().custom_minimum_size.x = 320
	var scroll := View.scrollbox(panel)
	var rows := View.column(scroll)
	selected_title = View.label("", "", true)
	rows.add_child(selected_title)
	build_button = View.button(rows, tr("location_study.build_details.button"), request_construction)
	build_button.name = "BuildRegionalFactory"
	build_button.visible = SandboxWorkspace.active
	build_button.theme_type_variation = "AccentButton"
	# OPS1: where the factory takes its water (sandbox sites only).
	intake_title = View.label(tr("factory_operation.intake.heading"), "SectionTitle")
	intake_title.name = "LocationIntakeTitle"
	rows.add_child(intake_title)
	intake_picker = OptionButton.new()
	intake_picker.name = "LocationIntake"
	intake_picker.fit_to_longest_item = false
	intake_picker.clip_text = true
	intake_picker.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	intake_picker.item_selected.connect(select_intake)
	rows.add_child(intake_picker)
	intake_note = View.label("", "WarningLabel", true)
	intake_note.name = "LocationIntakeNote"
	rows.add_child(intake_note)
	for control: Control in [intake_title, intake_picker, intake_note]: control.visible = false
	selected_total = View.label("", "PanelTitle")
	selected_total.name = "LocationTotal"
	rows.add_child(selected_total)
	recovery_note = View.label("", "NoteLabel", true)
	recovery_note.name = "LocationRecoveryEstimate"
	recovery_note.visible = false
	rows.add_child(recovery_note)
	chart = CostChart.new()
	chart.name = "LocationCostChart"
	rows.add_child(chart)
	# T1b: the freight of the breakdown runs over the region's actual network.
	var transport_note := View.label(tr("location_study.transport_note"), "MutedLabel", true)
	transport_note.name = "LocationTransportNote"
	transport_note.visible = SandboxWorkspace.active
	rows.add_child(transport_note)
	energy = View.label("", "NoteLabel", true)
	rows.add_child(energy)
	rows.add_child(HSeparator.new())
	comparison = View.label("", "", true)
	comparison.name = "LocationComparison"
	rows.add_child(comparison)
	explanation = View.label("", "NoteLabel", true)
	explanation.name = "LocationExplanation"
	rows.add_child(explanation)
	rows.add_child(HSeparator.new())
	rows.add_child(View.label(tr("location_study.build_details.label"), "SectionTitle"))
	flow_details = View.label("", "NoteLabel", true)
	rows.add_child(flow_details)

func _build_sensitivity(parent: Node) -> void:
	var panel := PanelContainer.new()
	parent.add_child(panel)
	var line := View.row(panel)
	line.add_theme_constant_override("separation",16)
	var controls := View.column(line)
	controls.custom_minimum_size.x = 252
	controls.add_child(View.label(tr("location_study.build_sensitivity.label"), "SectionTitle"))
	price = View.number(controls,tr("location_study.build_sensitivity.price"),0,200,0.5,0)
	price.name = "LocationAmmoniaPrice"
	price.custom_minimum_size.x = 92
	price.value_changed.connect(func(_value): schedule_refresh())
	controls.add_child(View.label(tr("location_study.build_sensitivity.label_2"), "NoteLabel"))
	panel.visible = false
	price_chart = PriceChart.new()
	price_chart.name = "LocationPriceChart"
	price_chart.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	line.add_child(price_chart)
	branches = View.label("", "WarningLabel", true)
	branches.name = "LocationBreakEven"
	branches.custom_minimum_size.x = 286
	branches.size_flags_horizontal = 0
	line.add_child(branches)

func _sync_source() -> void:
	if _source_selection == notebook_source.selected: return
	_source_selection = notebook_source.selected
	var adopted: Dictionary = View.value(notebook_source)
	stripper_design.load_design(adopted.get("contactor"))
	absorber_design.load_design(adopted.absorber.get("contactor"))

func selected_conditions() -> Dictionary:
	_sync_source()
	if stage_key == "before": return _with_design(NotebookWorkspace.ensure_recovery().get_state().default_conditions)
	return _with_design(View.value(notebook_source))

func _with_design(source: Dictionary) -> Dictionary:
	var adopted := source.duplicate(true)
	if stripper_design.design() == null: adopted.erase("contactor")
	else: adopted.contactor = stripper_design.design()
	if absorber_design.design() == null: adopted.absorber.erase("contactor")
	else: adopted.absorber.contactor = absorber_design.design()
	return adopted

func options() -> Dictionary:
	_sync_source()
	var defaults: Dictionary = NotebookWorkspace.ensure_recovery().get_state().default_conditions
	return {"before_conditions":JSON.stringify(_with_design(defaults)),"after_conditions":JSON.stringify(_with_design(View.value(notebook_source))),"route":View.value(route),"acid":View.value(acid),"disposal":View.value(disposal),"ammonia_price":price.value,"known_limestone":knowledge.button_pressed}

func schedule_refresh() -> void:
	if debounce != null: debounce.start()

func refresh() -> void:
	if debounce != null: debounce.stop()
	var started := Time.get_ticks_msec()
	if SandboxWorkspace.active:
		var synchronized: Dictionary = session.synchronize_world(RegionWorkspace.view_session())
		if not synchronized.get("ok", false):
			_show_error(synchronized)
			return
	var next: Dictionary = session.evaluate_known(options(), NotebookWorkspace.notebook)
	if not next.get("ok",false):
		_show_error(next)
		return
	result = next
	recovery_value.text = str(result.get(stage_key, {}).get("prediction", {}).get("text", result.get(stage_key, {}).get("prediction", {}).get("message", tr("location_study.refresh.text"))))
	map.set_data(result.map)
	var stage: Dictionary = result.get(stage_key,{})
	if not _has_candidate(stage,selected_id): selected_id = _best_id(stage)
	_render_stage()
	_render_comparison()
	_render_branches()
	status.text = tr("location_study.refresh.status_text") % [stage.get("candidates",[]).size(),result.map.get("candidates",[]).size(),0.1,Time.get_ticks_msec()-started]
	if not result.get("economics_available", true): status.text = recovery_value.text

func _best_id(stage: Dictionary) -> int:
	return int(stage.best_id) if stage.get("best_id") != null else (int(stage.candidates[0].id) if not stage.get("candidates", []).is_empty() else -1)

func _has_candidate(stage: Dictionary, id: int) -> bool:
	for item: Dictionary in stage.get("candidates",[]):
		if int(item.id) == id: return true
	return false

func set_stage(key: String) -> void:
	stage_key = key
	selected_id = _best_id(result.get(key,{}))
	recovery_value.text = str(result.get(stage_key, {}).get("prediction", {}).get("text", result.get(stage_key, {}).get("prediction", {}).get("message", tr("location_study.refresh.text"))))
	_render_stage()

func select_candidate(id: int) -> void:
	if id != selected_id: intake_node = -1
	selected_id = id
	_render_stage()

func selected() -> Dictionary:
	for item: Dictionary in result.get(stage_key,{}).get("candidates",[]):
		if int(item.id) == selected_id: return item
	return {}

func _render_stage() -> void:
	var stage: Dictionary = result.get(stage_key,{})
	for key in stage_buttons: stage_buttons[key].set_pressed_no_signal(key == stage_key)
	map.set_study(stage,selected_id)
	# P4b: the recorded estimate only (R2), never the model's recovery.
	var estimate: Variant = stage.get("prediction", {}).get("fraction")
	map_title.text = tr("location_study.render_stage.map_title_text") % (float(estimate)*100) if estimate != null else ""
	var item := selected()
	build_button.disabled = item.is_empty()
	_render_intakes(item)
	_render_recovery_note(stage, item)
	if item.is_empty():
		selected_title.text = tr("location_study.render_stage.selected_title_text")
		selected_total.text = tr("location_study.render_stage.selected_total_text")
		energy.text = tr("location_study.render_stage.energy_text")
		flow_details.text = tr("location_study.render_stage.flow_details_text")
		chart.set_costs({})
		chart.visible = false
		legend.text = tr("location_study.render_stage.legend_text")
		return
	if not item.has("total_cost_per_t"):
		selected_title.text = tr("location_study.render_stage.selected_title_text_2") % [int(item.id), _route_name(item), float(item.x_m)/1000, float(item.z_m)/1000]
		selected_total.text = ""
		energy.text = ""
		flow_details.text = ""
		legend.text = recovery_value.text
		chart.set_costs({})
		chart.visible = false
		# LOC1: the ammonia process without a recorded recovery: 「？」.
		if item.get("unestimated", false):
			selected_total.text = tr("location_study.render_stage.selected_total_text_2") % "？"
			legend.text = _unestimated_legend(stage, tr("location_study.render_stage.legend_unestimated"))
		return
	selected_title.text = tr("location_study.render_stage.selected_title_text_3") % [int(item.id),_route_name(item),tr("location_study.render_stage.text") if int(item.id)==_best_id(stage) else "",float(item.x_m)/1000,float(item.z_m)/1000]
	selected_total.text = tr("location_study.render_stage.selected_total_text_2") % whole_silver(float(item.total_cost_per_t))
	chart.visible = true
	chart.set_costs(item)
	energy.text = tr("location_study.render_stage.energy_text_2") % [float(item.energy_gj_per_t),float(item.co2_kg_per_t)]
	var lines := PackedStringArray()
	for flow: Dictionary in item.get("flows",[]):
		lines.append(tr("location_study.render_stage.text_2") % [_material_name(str(flow.get("material",""))),Bar.grouped("%.1f" % float(flow.get("kg_per_t",0))),float(flow.get("distance_km",0)),whole_silver(float(flow.get("cost_per_t",0)))])
	flow_details.text = "\n".join(lines)
	legend.text = _unestimated_legend(stage, tr("location_study.render_stage.legend_text_2") % [Bar.grouped("%.0f" % map.minimum_cost),Bar.grouped("%.0f" % map.maximum_cost)])

## LOC1: `text`, and the 「？」 item when a site of `stage` has the ammonia
## process without a recorded recovery.
func _unestimated_legend(stage: Dictionary, text: String) -> String:
	var item := tr("location_study.render_stage.legend_unestimated")
	if text == item: return text
	for candidate: Dictionary in stage.get("candidates", []):
		if not candidate.get("unestimated_routes", []).is_empty(): return text + "\n" + item
	return text

## LOC1: under the total, the ammonia process's recovery: the recorded
## estimate its costs use (「アンモニアの回収率（あなたの記録からの推定）：…」),
## or, without one, why it has no cost. Nothing for the sulfate process alone.
func _render_recovery_note(stage: Dictionary, item: Dictionary) -> void:
	recovery_note.text = ""
	var estimate: Variant = stage.get("recovery_estimate_text")
	if stage.get("unestimated", false) and (item.get("unestimated", false) or not item.get("unestimated_routes", []).is_empty()):
		recovery_note.text = tr("location_study.render_stage.unestimated")
	elif str(item.get("route", "")) == "solvay" and item.has("total_cost_per_t") and estimate != null:
		recovery_note.text = tr("location_study.render_stage.recovery_estimate") % str(estimate)
	recovery_note.visible = not recovery_note.text.is_empty()

## P4a: amounts of silver on this screen are whole numbers with digit groups
## (「1,738 銀/t」); `signed` keeps the sign of a difference (「+12」).
static func whole_silver(value: float, signed: bool = false) -> String:
	return Bar.grouped(str(roundi(value)), signed)

func _route_name(item: Dictionary) -> String:
	return tr("location_study.build_controls.text_2") if item.get("route", View.value(route)) == "leblanc" else tr("location_study.build_controls.text_3")

func _render_comparison() -> void:
	var before: Dictionary = result.get("before",{}).get("best",{}) if result.get("before",{}).get("best") != null else {}
	var after: Dictionary = result.get("after",{}).get("best",{}) if result.get("after",{}).get("best") != null else {}
	if before.is_empty() or after.is_empty():
		comparison.text = tr("location_study.render_comparison.comparison_text")
	else:
		comparison.text = tr("location_study.render_comparison.comparison_text_2") % [before.id,after.id,_route_name(before),_route_name(after),whole_silver(float(before.total_cost_per_t)),whole_silver(float(after.total_cost_per_t)),whole_silver(float(after.total_cost_per_t)-float(before.total_cost_per_t), true)]
	explanation.text = str(result.get("explanation",tr("location_study.render_comparison.text")))

func _render_branches() -> void:
	var items: Array = result.get("break_even",[])
	price_chart.set_sensitivity(items,price.value)
	var lines := PackedStringArray()
	for item: Dictionary in items:
		var threshold: Variant = item.get("ammonia_price_per_kg")
		# P4b: the recorded estimate only (R2), never the model's or the M12c
		# recovery; without one the row does not state a recovery.
		var recovery: Variant = item.get("recovery_estimate_text")
		if recovery == null:
			lines.append(tr("location_study.render_branches.unmeasured"))
			continue
		lines.append(tr("location_study.render_branches.text") % [str(recovery),whole_silver(float(threshold)) if threshold != null else tr("location_study.render_branches.text_2")])
	if lines.is_empty(): lines.append(tr("location_study.render_branches.text_3"))
	lines.append(tr("location_study.render_branches.text_4"))
	branches.text = "\n".join(lines)

func _show_error(value: Dictionary) -> void:
	status.text = str(value.get("error",{}).get("message",tr("location_study.show_error.text")))
	status.theme_type_variation = "DangerLabel"

func _material_name(key: String) -> String:
	return str({"salt":tr("location_study.material_name.salt"),"brine":tr("location_study.material_name.brine"),"limestone":tr("location_study.material_name.limestone"),"fuel_carbon":tr("location_study.material_name.fuel_carbon"),"reducing_carbon":tr("location_study.material_name.reducing_carbon"),"sulfur":tr("location_study.material_name.sulfur"),"ammonia":tr("location_study.material_name.ammonia"),"water":tr("location_study.material_name.water"),"product":tr("location_study.material_name.product"),"sulfuric_acid":tr("location_study.material_name.sulfuric_acid"),"solid_waste":tr("location_study.material_name.solid_waste"),"liquid_waste":tr("location_study.material_name.liquid_waste"),"recovered_acid":tr("location_study.material_name.recovered_acid"),"carbon_dioxide":"CO₂"}.get(key,key))

## OPS1: the selected site's water intake choices, quoted for the shown
## method, conditions and design factor.
func _render_intakes(item: Dictionary) -> void:
	_intake_quote = {}
	for control: Control in [intake_title, intake_picker, intake_note]: control.visible = false
	if item.is_empty() or not SandboxWorkspace.active: return
	var quote := quote_intake(selected_id, capacity_factor)
	intake_title.visible = true
	if not quote.get("ok", false):
		intake_note.text = str(quote.get("error", {}).get("message", ""))
		intake_note.visible = not intake_note.text.is_empty()
		return
	_intake_quote = quote
	fill_intakes(intake_picker, quote)
	intake_picker.visible = intake_picker.item_count > 0
	intake_note.text = intake_warning(quote, intake_picker.selected)
	intake_note.visible = not intake_note.text.is_empty()

## A construction quote with the chosen intake; when that intake is not one
## of this site's choices (another site or design factor), the default.
func quote_intake(candidate: int, factor: float) -> Dictionary:
	var method := str(selected().get("route", "leblanc" if View.value(route) == "leblanc" else "solvay"))
	var quote: Dictionary = SandboxWorkspace.quote_factory_conditions(candidate, method, selected_conditions(), factor, -1)
	if intake_node >= 0 and quote.get("ok", false) and intake_node != _default_node(quote):
		for intake: Dictionary in quote.get("intakes", []):
			if int(intake.node) == intake_node:
				return SandboxWorkspace.quote_factory_conditions(candidate, method, selected_conditions(), factor, intake_node)
	return quote

func select_intake(index: int) -> void:
	intake_node = int(intake_picker.get_item_metadata(index))
	intake_note.text = intake_warning(_intake_quote, index)
	intake_note.visible = not intake_note.text.is_empty()

static func _default_node(quote: Dictionary) -> int:
	var intakes: Array = quote.get("intakes", [])
	var index: Variant = quote.get("intake_index")
	return int(intakes[int(index)].node) if index != null and int(index) < intakes.size() else -1

## Fill `picker` with the quote's intakes (nearest first) and select the
## quoted one.
static func fill_intakes(picker: OptionButton, quote: Dictionary) -> void:
	picker.clear()
	var chosen: Variant = quote.get("intake_index")
	for intake: Dictionary in quote.get("intakes", []):
		var index := picker.item_count
		picker.add_item(intake_text(intake))
		picker.set_item_metadata(index, int(intake.node))
		if chosen != null and int(chosen) == index: picker.select(index)

## 「川 東 %.2f km・南 %.2f km（流量 %s m³/日）」.
static func intake_text(intake: Dictionary) -> String:
	var kind := str(TranslationServer.translate(INTAKE_KINDS.get(str(intake.get("kind", "")), "factory_operation.intake.river")))
	var flow_text := Bar.grouped("%.1f" % float(intake.get("flow_m3_per_day", 0.0)))
	return str(TranslationServer.translate("factory_operation.intake.option")) % [kind, float(intake.get("x_m", 0)) / 1000.0, float(intake.get("z_m", 0)) / 1000.0, flow_text]

## The warning under an intake whose flow is under the default ratio of the
## withdrawal (others may draw from it too); "" otherwise.
static func intake_warning(quote: Dictionary, index: int) -> String:
	var intakes: Array = quote.get("intakes", [])
	if index < 0 or index >= intakes.size(): return ""
	var ratio: Variant = intakes[index].get("flow_ratio")
	if ratio == null or float(ratio) >= float(quote.get("intake_default_flow_ratio", 10)): return ""
	return str(TranslationServer.translate("factory_operation.intake.low_flow")) % ("%.1f" % float(ratio))

func request_construction() -> Dictionary:
	var item := selected()
	if item.is_empty(): return {"ok": false}
	var method := str(item.get("route", "leblanc" if View.value(route) == "leblanc" else "solvay"))
	var adopted := selected_conditions()
	construction_quote = quote_intake(selected_id, capacity_factor)
	if not construction_quote.get("ok", false):
		_show_error(construction_quote)
		return construction_quote
	var quote := construction_quote
	quote["prediction_text"] = recovery_value.text
	var dialog := ConfirmationDialog.new()
	dialog.name = "FactoryConstructionConfirmation"
	dialog.title = tr("location_study.build_details.button")
	dialog.dialog_autowrap = true
	dialog.max_size = Vector2i(760, 480)
	# Keep dialog_text for accessibility, while the custom column adds a scale
	# selector below the same approved confirmation text.
	dialog.get_label().hide()
	var content := View.column(dialog)
	content.custom_minimum_size = Vector2(600, 240)
	var message := View.label("", "", true)
	content.add_child(message)
	message.size_flags_vertical = Control.SIZE_EXPAND_FILL
	var picker := OptionButton.new()
	picker.name = "FactoryCapacity"
	picker.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	content.add_child(picker)
	for factor: float in CAPACITY_FACTORS:
		var variant: Dictionary = SandboxWorkspace.quote_factory_conditions(selected_id, method, adopted, factor)
		if not variant.get("ok", false):
			dialog.queue_free()
			_show_error(variant)
			return variant
		var index := picker.item_count
		picker.add_item(tr("location_study.request_construction.text") % [str(factor), Bar.grouped("%.1f" % float(variant.product_kg_per_day))])
		picker.set_item_metadata(index, factor)
		if is_equal_approx(factor, capacity_factor): picker.select(index)
	# OPS1: the water intake, below the scale (the quote for the chosen scale).
	var intake_heading := View.label(tr("factory_operation.intake.heading"), "SectionTitle")
	content.add_child(intake_heading)
	var intakes := OptionButton.new()
	intakes.name = "FactoryIntake"
	intakes.clip_text = true
	intakes.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	content.add_child(intakes)
	var intake_warning_label := View.label("", "WarningLabel", true)
	intake_warning_label.name = "FactoryIntakeNote"
	content.add_child(intake_warning_label)
	var show_quote := func():
		dialog.get_ok_button().disabled = not construction_quote.get("ok", false)
		if not construction_quote.get("ok", false):
			_show_error(construction_quote)
			return
		fill_intakes(intakes, construction_quote)
		intake_warning_label.text = intake_warning(construction_quote, intakes.selected)
		intake_warning_label.visible = not intake_warning_label.text.is_empty()
		dialog.dialog_text = _construction_text(item, construction_quote) + tr("location_study.request_construction.dialog_text") + ContactorPicker.design_text(adopted.get("contactor")) + tr("location_study.request_construction.dialog_text_2") + ContactorPicker.design_text(adopted.absorber.get("contactor"))
		message.text = dialog.dialog_text + "\n" + recovery_value.text
	var update_quote := func(index: int):
		capacity_factor = float(picker.get_item_metadata(index))
		construction_quote = quote_intake(selected_id, capacity_factor)
		show_quote.call()
	var update_intake := func(index: int):
		intake_node = int(intakes.get_item_metadata(index))
		construction_quote = quote_intake(selected_id, capacity_factor)
		show_quote.call()
	picker.item_selected.connect(update_quote)
	intakes.item_selected.connect(update_intake)
	update_quote.call(picker.selected)
	dialog.get_ok_button().text = tr("location_study.build_details.button")
	dialog.get_cancel_button().text = tr("location_study.request_construction.button")
	View.style_dialog(dialog, theme)
	var candidate := selected_id
	dialog.confirmed.connect(func():
		var chosen_intake := int(intakes.get_item_metadata(intakes.selected)) if intakes.selected >= 0 else -1
		var built := SandboxWorkspace.build_factory_conditions(candidate, method, adopted, float(picker.get_item_metadata(picker.selected)), chosen_intake)
		if built.get("ok", false):
			status.text = tr("location_study.request_construction.status_text") % [_route_name(item), int(built.get("start_day", SandboxWorkspace.state().day + 1))]
		else: _show_error(built)
		dialog.queue_free())
	dialog.canceled.connect(dialog.queue_free)
	add_child(dialog)
	dialog.popup_centered(Vector2i(640, 440))
	return quote

func _construction_text(item: Dictionary, quote: Dictionary) -> String:
	var sources: Dictionary = {}
	for source: Variant in quote.get("sources", []):
		if not source is Dictionary: continue
		var material := str(source.get("material", ""))
		var coordinates := tr("location_study.construction_text.coordinates") % [float(source.get("x_m", 0))/1000.0, float(source.get("z_m", 0))/1000.0]
		if not sources.has(material): sources[material] = []
		if coordinates not in sources[material]: sources[material].append(coordinates)
	var source_lines := PackedStringArray([tr("location_study.construction_text.source_lines")]) if not sources.is_empty() else PackedStringArray()
	for material: String in sources:
		source_lines.append(material + "：" + "、".join(sources[material]))
	return tr("location_study.construction_text.text") % [_route_name(item), float(quote.get("x_m", item.x_m))/1000.0, float(quote.get("z_m", item.z_m))/1000.0, Bar.money(int(quote.get("construction_cost", 0))), "\n".join(source_lines)]
