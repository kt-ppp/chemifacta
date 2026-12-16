extends Control
## Facility editor. The only simulation contract lives in facility_data.gd.
const Data = preload("res://scripts/facility_data.gd")
const World = preload("res://scripts/facility_world.gd")
const View = preload("res://scripts/research_notebook.gd")
const Runner = preload("res://scripts/process_runner.gd")
const Bar = preload("res://scripts/sandbox_bar.gd")
const Inventory = preload("res://scripts/regional_inventory.gd")
const SAVE_PATH := "user://facility-layout.json"
static var OVERLAYS: Dictionary:
	get:
		return {"normal":str(TranslationServer.translate("facility.overlays.normal")), "flow":str(TranslationServer.translate("facility.overlays.flow")), "temperature":str(TranslationServer.translate("facility.overlays.temperature")), "energy":str(TranslationServer.translate("facility.overlays.energy"))}
var data: RefCounted
var world: Node3D
var viewport: SubViewport
var surface: SubViewportContainer
var selected := ""
var placing := ""
var placement_rotation := 0
var pending_port: Dictionary = {}
var status: Label
var metrics: Label
var details: VBoxContainer
var legend: VBoxContainer
var type_select: OptionButton
var overlay_buttons: Dictionary = {}
var controls_hint: Label
var pointer_inside := false
var source_label: Label
var source_note: Label
var right_rows: VBoxContainer
var runner: RefCounted
var solving_input := ""
var calculate_button: Button
var record_button: Button
var metric_warning: Label
var scale_label: Label

func _ready() -> void:
	# PERF4b: the parts are added while the screen is hidden (docs/perf/PERF4.md 6).
	View.build_hidden(self, _build_screen)


func _build_screen() -> void:
	data = FacilityWorkspace.ensure_data()
	_build_ui()
	SandboxWorkspace.changed.connect(_market_result)
	refresh()
	if data.results.is_empty():
		call_deferred("calculate_process")

func _exit_tree() -> void:
	if runner != null:
		runner.close()

func _build_ui() -> void:
	var margin := MarginContainer.new()
	margin.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	for side in ["left","top","right","bottom"]:
		margin.add_theme_constant_override("margin_"+side,12)
	add_child(margin)
	View.add_sandbox_bar(self, "facility", margin)
	var shell := View.column(margin)
	var header := View.row(shell)
	View.screen_title(header, tr("facility.build_ui.label"))
	var spacer := Control.new()
	spacer.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	header.add_child(spacer)
	View.button(header, tr("facility.build_ui.button"), func(): load("res://scripts/recovery_panel.gd").open(self, "pilot")).name = "OpenAmmoniaRecovery"
	View.button(header, tr("sulfuric_panel.title"), func(): load("res://scripts/sulfuric_panel.gd").open(self, "pilot")).name = "OpenSulfuricAcid"
	var toolbar := View.row(shell)
	scale_label = View.label(tr("facility.build_ui.scale_label"), "MonoLabel")
	toolbar.add_child(scale_label)
	toolbar.add_child(VSeparator.new())
	for key in OVERLAYS:
		var button := View.button(toolbar,OVERLAYS[key],set_overlay.bind(key))
		button.toggle_mode = true
		button.name = "Overlay_"+key
		overlay_buttons[key] = button
	View.button(toolbar,tr("facility.build_ui.button_2"),set_camera_view.bind(false))
	View.button(toolbar,tr("facility.build_ui.button_3"),set_camera_view.bind(true))
	var grid_button := View.button(toolbar,tr("facility.build_ui.button_4"),func():
		world.show_grid = not world.show_grid
		world.grid.visible = world.show_grid)
	grid_button.toggle_mode = true
	calculate_button = View.button(toolbar,tr("facility.build_ui.button_5"),calculate_process)
	calculate_button.name = "CalculateProcess"
	record_button = View.button(toolbar,tr("facility.build_ui.button_6"),record_process)
	record_button.name = "RecordProcess"
	View.button(toolbar,tr("facility.build_ui.button_7"),restore_standard)
	View.button(toolbar,tr("facility.build_ui.button_8"),show_balances)
	View.button(toolbar,tr("facility.build_ui.button_9"),sell_market).name = "SellMarket"
	var body := View.row(shell)
	body.size_flags_vertical = Control.SIZE_EXPAND_FILL
	body.add_theme_constant_override("separation",12)
	surface = SubViewportContainer.new()
	surface.name = "FacilityViewport"
	surface.stretch = true
	surface.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	surface.size_flags_vertical = Control.SIZE_EXPAND_FILL
	surface.custom_minimum_size = Vector2(620,320)
	body.add_child(surface)
	viewport = SubViewport.new()
	viewport.own_world_3d = true
	viewport.gui_disable_input = true
	viewport.render_target_update_mode = SubViewport.UPDATE_ALWAYS
	viewport.msaa_3d = Viewport.MSAA_2X
	surface.add_child(viewport)
	world = World.new()
	viewport.add_child(world)
	surface.gui_input.connect(_viewport_input)
	surface.mouse_entered.connect(func(): pointer_inside = true)
	surface.mouse_exited.connect(func():
		pointer_inside = false
		world.camera.drag_button = 0
		world.clear(world.preview))
	var right := View.panel(body,tr("facility.build_ui.right"),300)
	right.get_parent().custom_minimum_size.x = 300
	right.get_parent().custom_minimum_size.y = 0
	var scroll := View.scrollbox(right)
	scroll.custom_minimum_size.x = 274
	right_rows = View.column(scroll)
	source_label = View.label("", "WarningLabel")
	right_rows.add_child(source_label)
	source_note = View.label("", "NoteLabel",true)
	right_rows.add_child(source_note)
	details = View.column(right_rows)
	if SandboxWorkspace.active:
		var inventory := Inventory.new()
		inventory.fixed_region = 1
		right_rows.add_child(inventory)
	right_rows.add_child(HSeparator.new())
	legend = View.column(right_rows)
	var build_panel := View.panel(shell,tr("facility.build_ui.build_panel"),0)
	var actions := View.row(build_panel)
	type_select = OptionButton.new()
	type_select.custom_minimum_size.x = 158
	for type in Data.TYPES:
		type_select.add_item(str(Data.TYPES[type].label))
		type_select.set_item_metadata(type_select.item_count-1,type)
	actions.add_child(type_select)
	View.button(actions,tr("facility.build_ui.button_10"),start_placing).name = "PlaceUnit"
	View.button(actions,tr("facility.build_ui.button_11"),cancel_tool)
	View.button(actions,tr("facility.build_ui.button_12"),rotate_selected)
	View.button(actions,tr("facility.build_ui.button_13"),delete_selected)
	View.button(actions,tr("facility.build_ui.button_14"),start_connection)
	actions.add_child(VSeparator.new())
	View.button(actions,tr("facility.build_ui.button_15"),save_layout)
	View.button(actions,tr("facility.build_ui.button_16"),load_layout)
	metrics = View.label("", "MonoLabel", true)
	metrics.add_theme_font_size_override("font_size",12)
	build_panel.add_child(metrics)
	metric_warning = View.label(tr("facility.build_ui.metric_warning"), "WarningLabel", true)
	build_panel.add_child(metric_warning)
	status = View.label(tr("facility.build_ui.status"), "MutedLabel")
	shell.add_child(status)
	controls_hint = View.label(tr("facility.build_ui.label_2"), "NoteLabel")
	controls_hint.name = "ControlsHint"
	shell.add_child(controls_hint)

## UI1: the key and mouse hint is hidden while a tool panel (「アンモニアの回収」
## 「硫酸の製造」) is open: it ran over the panel's 「閉じる」. Called by `overlay_panel.gd`.
func tool_panel_changed(open: bool) -> void:
	if controls_hint != null: controls_hint.visible = not open

func refresh() -> void:
	world.rebuild(data)
	world.select_unit(data.get_unit(selected))
	_render_details()
	_render_legend()
	_render_metrics()
	for key in overlay_buttons:
		overlay_buttons[key].set_pressed_no_signal(data.overlay == key)

func _clear(parent: Node) -> void:
	for child in parent.get_children():
		parent.remove_child(child)
		child.queue_free()

func _render_legend() -> void:
	# PERF4b: parts are added while the box is hidden (docs/perf/PERF4.md 6).
	View.build_hidden(legend, _render_legend_rows)

func _render_legend_rows() -> void:
	_clear(legend)
	legend.add_child(View.label(tr("facility.render_legend.label")+OVERLAYS[data.overlay],"SectionTitle"))
	match data.overlay:
		"normal":
			legend.add_child(View.label(tr("facility.render_legend.label_2"), "NoteLabel",true))
		"flow":
			for item in [["brine",tr("facility.render_legend.text")],["NaCl",tr("facility.render_legend.text_2")],["water",tr("facility.render_legend.text_3")],["bittern",tr("facility.render_legend.text_4")]]:
				var label := View.label("━ "+item[1],"NoteLabel")
				label.modulate = World.FLOW_COLORS[item[0]]
				legend.add_child(label)
			legend.add_child(View.label(tr("facility.render_legend.label_3"), "NoteLabel",true))
		"temperature":
			for t in [293.15,338.15,383.15]:
				var label := View.label("■ %.0f K / %.0f °C" % [t,t-273.15],"MonoLabel")
				label.modulate = world.temperature_color(t)
				legend.add_child(label)
		"energy":
			var label := View.label(tr("facility.render_legend.label_4"),"NoteLabel")
			label.modulate = Color("ffae47")
			legend.add_child(label)
			legend.add_child(View.label(tr("facility.render_legend.label_5"), "NoteLabel",true))

func _render_details() -> void:
	right_rows.move_child(legend, 2 if selected.is_empty() else right_rows.get_child_count()-1)
	View.build_hidden(details, _render_detail_rows)

func _render_detail_rows() -> void:
	_clear(details)
	var unit: Dictionary = data.get_unit(selected)
	if unit.is_empty():
		details.add_child(View.label(tr("facility.render_details.label"), "SectionTitle"))
		details.add_child(View.label(tr("facility.render_details.label_2"), "MutedLabel",true))
		return
	details.add_child(View.label(str(Data.TYPES[unit.type].label),"PanelTitle"))
	_render_operating(unit)
	details.add_child(HSeparator.new())
	details.add_child(View.label(tr("facility.render_details.label_3") % [unit.id,unit.x,unit.z,unit.rotation],"MonoLabel"))
	var state: Dictionary = data.results.get("units",{}).get(unit.id,{})
	details.add_child(View.label(tr("facility.render_details.label_4")+str(state.get("state",tr("facility.render_details.label_5"))),"MutedLabel"))
	if state.has("temperature_k"):
		details.add_child(View.label("%.1f °C ／ %.4f kg/h ／ %.3f kW" % [float(state.temperature_k)-273.15,float(state.get("throughput_kg_s",0))*3600.0,float(state.get("heat_kw",0))],"MonoLabel"))
	details.add_child(HSeparator.new())
	details.add_child(View.label(tr("facility.render_details.label_6"), "SectionTitle"))
	if not pending_port.is_empty():
		details.add_child(View.label(tr("facility.render_details.label_7") % [_unit_name(pending_port.unit),Data.port_name(pending_port.port)],"WarningLabel",true))
	for port in Data.TYPES[unit.type].ports:
		var info: Dictionary = Data.TYPES[unit.type].ports[port]
		var title: String = ("→ " if info.direction == "out" else "← ")+Data.port_name(port)+(tr("facility.render_details.text") if info.kind == "heat" else tr("facility.render_details.text_2"))
		View.button(details,title,port_clicked.bind(selected,port))
	details.add_child(View.label(tr("facility.render_details.label_8"), "SectionTitle"))
	for pipe in data.layout.pipes:
		if pipe.from_unit != selected and pipe.to_unit != selected:
			continue
		var stream: Dictionary = data.results.get("streams",{}).get(pipe.id,{})
		var is_heat: bool = Data.TYPES[data.get_unit(pipe.from_unit).type].ports[pipe.from_port].kind == "heat"
		var text: String = "%s → %s\n" % [pipe.from_unit,pipe.to_unit]
		if stream.is_empty():
			text += tr("facility.render_details.label_5")
		elif is_heat:
			text += "%.1f kW · %.0f K" % [float(stream.heat_kw),float(stream.temperature_k)]
		else:
			text += "%.4f kg/h · %.1f °C" % [float(stream.flow_kg_s)*3600.0,float(stream.temperature_k)-273.15]
		var exact: Dictionary = data.process_report.get("snapshot",{}).get("streams",{}).get(pipe.id,{})
		if not exact.is_empty():
			text += tr("facility.render_details.text_3") + str(exact.main_component)
		details.add_child(View.label(text,"NoteLabel",true))
		View.button(details,tr("facility.render_details.button") % pipe.id,remove_pipe.bind(pipe.id))

func _unit_name(id: String) -> String:
	var unit: Dictionary = data.get_unit(id)
	return str(Data.TYPES[unit.type].label) if not unit.is_empty() and Data.TYPES.has(unit.type) else id

func set_overlay(value: String) -> void:
	if _result(data.set_overlay(value),tr("facility.set_overlay.text")+str(OVERLAYS.get(value,value))):
		refresh()

func set_camera_view(top: bool) -> void:
	world.camera.pitch = deg_to_rad(88 if top else 36)
	world.camera.update_pose()

func apply_results(snapshot: Dictionary) -> Dictionary:
	# M9 adapter calls this with a player-facing process-result DTO.
	var response: Dictionary = data.apply_results(snapshot)
	if response.get("ok",false):
		refresh()
	return response

func _layout_changed() -> void:
	data.invalidate_results()
	refresh()
	status.text = tr("facility.layout_changed.status_text")

func _result(response: Dictionary, success: String) -> bool:
	var ok: bool = response.get("ok",false)
	status.text = success if ok else "⚠ "+str(response.get("reason", response.get("error",tr("facility.result.text"))))
	status.theme_type_variation = "MutedLabel" if ok else "WarningLabel"
	status.tooltip_text = status.text
	return ok

func select_unit(id: String) -> void:
	selected = id
	right_rows.get_parent().scroll_vertical = 0
	world.select_unit(data.get_unit(id))
	_render_details()

func start_placing() -> void:
	placing = str(type_select.get_item_metadata(type_select.selected))
	pending_port = {}
	world.show_grid = true
	world.grid.visible = true
	status.text = str(Data.TYPES[placing].label)+tr("facility.start_placing.text")

func cancel_tool() -> void:
	placing = ""
	pending_port = {}
	world.clear(world.preview)
	_render_details()
	status.text = tr("facility.cancel_tool.status_text")

func rotate_selected() -> void:
	if not placing.is_empty():
		placement_rotation = (placement_rotation + 90) % 360
		status.text = tr("facility.rotate_selected.status_text") % placement_rotation
	elif not selected.is_empty() and _result(data.rotate_unit(selected),tr("facility.rotate_selected.text")):
		_layout_changed()

func delete_selected() -> void:
	if selected.is_empty():
		return
	if _result(data.remove_unit(selected),tr("facility.delete_selected.text")):
		selected = ""
		pending_port = {}
		_layout_changed()

func start_connection() -> void:
	placing = ""
	var unit: Dictionary = data.get_unit(selected)
	if not unit.is_empty():
		for port in Data.TYPES[unit.type].ports:
			if Data.TYPES[unit.type].ports[port].direction == "out":
				port_clicked(selected,port)
				return
	status.text = tr("facility.start_connection.status_text")

func port_clicked(id: String, port: String) -> void:
	var unit: Dictionary = data.get_unit(id)
	var info: Dictionary = Data.TYPES[unit.type].ports[port]
	if info.direction == "out":
		placing = ""
		pending_port = {"unit":id,"port":port}
		status.text = tr("facility.port_clicked.status_text")
		_render_details()
	elif not pending_port.is_empty():
		if _result(data.connect_ports(pending_port.unit,pending_port.port,id,port),tr("facility.port_clicked.text")):
			pending_port = {}
			_layout_changed()
	else:
		status.text = tr("facility.port_clicked.status_text_2")

func remove_pipe(id: String) -> void:
	# The graph is data-owned; restore validates the edited candidate atomically.
	var layout: Dictionary = JSON.parse_string(data.export_json())
	layout.pipes = layout.pipes.filter(func(p): return p.id != id)
	if _result(data.restore_json(JSON.stringify(layout)),tr("facility.remove_pipe.text")):
		_layout_changed()

func save_layout() -> void:
	_result(NotebookWorkspace.save_workspace(),tr("facility.save_layout.text"))

func load_layout() -> void:
	if _result(NotebookWorkspace.load_workspace(),tr("facility.load_layout.text")):
		data = FacilityWorkspace.ensure_data()
		selected = ""
		cancel_tool()
		_layout_changed()
		calculate_process()

func _viewport_input(event: InputEvent) -> void:
	world.camera.handle_event(event)
	if event is InputEventMouseMotion and not placing.is_empty():
		var at: Variant = world.ground_at(event.position)
		if at != null:
			at = Vector3(snappedf(at.x,10),0,snappedf(at.z,10))
			var valid: bool = at.x >= -40 and at.x <= 150 and absf(at.z)<=140
			for unit in data.layout.units:
				if maxf(absf(at.x-unit.x),absf(at.z-unit.z))<20:
					valid = false
			world.show_preview(at,valid)
	if event is InputEventMouseButton and event.button_index == MOUSE_BUTTON_LEFT and not event.pressed and world.camera.drag_distance < 5:
		if not placing.is_empty():
			var at: Variant = world.ground_at(event.position)
			if at != null and _result(_place_paid_unit(at),tr("facility.viewport_input.text")):
				_layout_changed()
		else:
			select_unit(world.pick_unit(event.position,data))

func _process(_delta: float) -> void:
	world.camera.input_enabled = pointer_inside and not (get_viewport().gui_get_focus_owner() is LineEdit)
	if runner != null and runner.done():
		var session: RefCounted = runner.session
		var response: Dictionary = runner.finish()
		runner = null
		if solving_input != _calculation_key():
			status.text = tr("facility.process.status_text")
		elif _result(data.accept_process(response),tr("facility.process.text")):
			data.process_session = session
		refresh()

func _unhandled_key_input(event: InputEvent) -> void:
	if not event is InputEventKey or not event.pressed or event.echo:
		return
	match event.physical_keycode:
		KEY_ESCAPE: cancel_tool()
		KEY_R: rotate_selected()
		KEY_DELETE: delete_selected()
		KEY_1: set_overlay("normal")
		KEY_2: set_overlay("flow")
		KEY_3: set_overlay("temperature")
		KEY_4: set_overlay("energy")


func _render_metrics() -> void:
	var mock: bool = data.results.get("source", "") == "mock"
	var calculated: bool = not data.process_report.is_empty()
	source_label.text = tr("facility.render_metrics.source_label_text") if mock else (tr("facility.render_metrics.text") if not data.results.is_empty() else tr("facility.render_metrics.text_2"))
	source_label.theme_type_variation = "WarningLabel" if mock or data.results.is_empty() else "MutedLabel"
	source_note.text = tr("facility.render_metrics.source_note_text") if mock else tr("facility.render_metrics.text_3")
	scale_label.text = tr("facility.render_metrics.scale_label_text") % Data.Conditions.scale_name(data.settings().scale)
	calculate_button.disabled = runner != null
	record_button.disabled = data.process_session == null or not calculated
	if not calculated:
		metrics.text = (tr("facility.render_metrics.text_4") if mock else tr("facility.render_metrics.text_5")) + tr("facility.render_metrics.text_6") % [data.layout.units.size(), data.layout.pipes.size()]
		return
	var totals: Dictionary = data.process_report.snapshot.metrics
	var balance: Dictionary = data.process_report.get("balances", {}).get("overall", {})
	var energy: Variant = totals.get("specific_energy_mj_kg")
	metrics.text = tr("facility.render_metrics.metrics_text") % [totals.product_kg_h, _percent(totals.get("purity")), _percent(totals.get("recovery")), tr("facility.render_metrics.text_7") if balance.get("closes", false) else tr("facility.render_metrics.text_8"), totals.fuel_kg_h, totals.fuel_kw, "—" if energy == null else "%.2f" % float(energy), totals.purge_kg_h, totals.wastewater_kg_h, totals.co2_kg_h, tr("facility.money_text.total") % Bar.grouped("%.1f" % float(totals.equipment_cost)), _money_per_hour(totals.fuel_cost_h), _money_per_hour(totals.get("revenue_h")), _money_per_hour(totals.get("margin_h"))]


## Process economics are in the game currency (silver; data/process/README.md).
func _money_per_hour(value: Variant) -> String:
	# P4a: amounts per hour with two decimals (「0.11 銀/h」), so amounts under
	# 1 silver stay comparable.
	return tr("facility.value_text.text") if value == null else tr("facility.money_text.per_hour") % Bar.grouped("%.2f" % float(value))


func _percent(value: Variant) -> String:
	return tr("facility.value_text.text") if value == null else "%.3f%%" % (float(value)*100.0)


func _render_operating(unit: Dictionary) -> void:
	details.add_child(HSeparator.new())
	details.add_child(View.label(tr("facility.render_operating.label"), "SectionTitle"))
	var scales := View.option(details,tr("facility.render_operating.option"))
	for key: String in Data.Conditions.SCALES:
		View.add_option(scales,Data.Conditions.scale_name(key),key)
	View.choose(scales,data.settings().scale)
	scales.name = "ProcessScale"
	scales.item_selected.connect(func(index: int):
		if _result(_change_scale(scales.get_item_metadata(index)),tr("facility.render_operating.text")):
			refresh())
	var values: Dictionary = data.unit_settings(unit.id)
	match unit.type:
		"purge":
			_condition_number(unit.id,"purge_fraction",tr("facility.render_operating.text_2"),0,1,0.05,values.purge_fraction)
			_condition_note(tr("facility.render_operating.text_3"))
		"washer":
			_condition_number(unit.id,"wash_water_kg_h",tr("facility.render_operating.text_4"),0,3600,0.0009,values.wash_water_kg_h)
			_condition_note(tr("facility.render_operating.text_5"))
		"evaporator", "dryer":
			_condition_number(unit.id,"area_m2",tr("facility.render_operating.text_6"),0.000001,1000000,0.001,values.area_m2)
			var fuels := View.option(details,tr("facility.render_operating.option_2"))
			for item in [[tr("facility.render_operating.text_7"),"wood"],[tr("facility.render_operating.text_8"),"charcoal"],[tr("facility.render_operating.text_9"),"coal"]]:
				View.add_option(fuels,item[0],item[1])
			View.choose(fuels,values.fuel_id)
			fuels.name = "ProcessFuel"
			fuels.item_selected.connect(func(index: int): _condition_changed(unit.id,"fuel_id",fuels.get_item_metadata(index)))
			_condition_number(unit.id,"fuel_kg_h",tr("facility.render_operating.text_10"),0,1000000,0.0001,values.fuel_kg_h)
			if unit.type == "evaporator":
				_condition_number(unit.id,"water_removal_fraction",tr("facility.render_operating.text_11"),0,1,0.01,values.water_removal_fraction)
		"centrifuge":
			_condition_number(unit.id,"retained_liquid_fraction",tr("facility.render_operating.text_12"),0,1,0.001,values.retained_liquid_fraction)
		"intake":
			_condition_note(tr("facility.render_operating.text_13") % float(data.settings().fresh_water_kg_h))
		_:
			_condition_note(tr("facility.render_operating.text_14"))


func _condition_note(text: String) -> void:
	details.add_child(View.label(text,"NoteLabel",true))


func _condition_number(id: String, key: String, title: String, minimum: float, maximum: float, step: float, initial: float) -> void:
	details.add_child(View.label(title,"NoteLabel"))
	var number := SpinBox.new()
	number.name = "Process_"+key
	number.min_value = minimum
	number.max_value = maximum
	number.step = step
	number.value = initial
	number.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	number.custom_minimum_size.y = 28
	details.add_child(number)
	number.value_changed.connect(func(value: float): _condition_changed(id,key,value))


func _condition_changed(id: String, key: String, value: Variant) -> void:
	var candidate: RefCounted = Data.new()
	candidate.restore_json(data.export_json())
	var checked: Dictionary = candidate.set_condition(id, key, value)
	if checked.get("ok", false):
		checked = SandboxWorkspace.equipment_change(data, candidate)
	if checked.get("ok", false): checked = data.set_condition(id, key, value)
	if _result(checked,tr("facility.condition_changed.text")):
		world.rebuild(data)
		world.select_unit(data.get_unit(selected))
		_render_metrics()

func _change_scale(scale: String) -> Dictionary:
	var candidate: RefCounted = Data.new()
	candidate.restore_json(data.export_json())
	var checked: Dictionary = candidate.set_scale(scale)
	if not checked.get("ok", false): return checked
	checked = SandboxWorkspace.equipment_change(data, candidate)
	if not checked.get("ok", false):
		return {"ok": false, "error": checked.get("error", {}).get("message", "")}
	return data.set_scale(scale)


func calculate_process() -> void:
	if runner != null:
		return
	runner = Runner.new()
	solving_input = _calculation_key()
	var started: Dictionary = runner.start(JSON.stringify(data.layout),JSON.stringify(data.settings()))
	if not started.ok:
		runner = null
		_result(started,"")
	else:
		status.text = tr("facility.calculate_process.status_text")
	_render_metrics()


func record_process() -> void:
	_result(NotebookWorkspace.record_process(data),tr("facility.record_process.text"))


func restore_standard() -> void:
	if SandboxWorkspace.active:
		var saved: Dictionary = SandboxWorkspace.session.export_json()
		for index in range(11):
			var paid: Dictionary = SandboxWorkspace.construction("PILOT")
			if not paid.get("ok", false):
				SandboxWorkspace.session.restore_json(saved.json)
				SandboxWorkspace.changed.emit()
				status.text = str(paid.get("error", {}).get("message", ""))
				return
	data.create_standard()
	selected = ""
	pending_port = {}
	placing = ""
	refresh()
	calculate_process()

func _place_paid_unit(at: Vector3) -> Dictionary:
	var candidate: RefCounted = Data.new()
	candidate.restore_json(data.export_json())
	var checked: Dictionary = candidate.add_unit(placing, at.x, at.z, placement_rotation)
	if not checked.get("ok", false): return checked
	var paid: Dictionary = SandboxWorkspace.construction(str(data.settings().scale))
	if not paid.get("ok", false):
		return {"ok": false, "error": paid.get("error", {}).get("message", "")}
	return data.add_unit(placing, at.x, at.z, placement_rotation)

func sell_market() -> void:
	SandboxWorkspace.ensure_session()
	var quote: Dictionary = SandboxWorkspace.session.market_quote()
	if not quote.get("ok", false):
		status.text = str(quote.get("error", {}).get("message", ""))
		return
	var dialog := ConfirmationDialog.new()
	dialog.title = tr("facility.build_ui.button_9")
	# The pilot facility is the central laboratory's, in region 1 (W3).
	dialog.dialog_text = tr("facility.sell_market.dialog_dialog_text") % [quote.component, Bar.mass_text(float(quote.mass_kg.value)), RegionWorkspace.city_name(1), Bar.money(int(quote.amount)), "%.2f%%" % (float(quote.purity.value) * 100), int(quote.transport_days)]
	dialog.get_ok_button().text = tr("facility.build_ui.button_9")
	dialog.get_cancel_button().text = tr("facility.sell_market.button")
	View.style_dialog(dialog, theme)
	dialog.confirmed.connect(func():
		var sale: Dictionary = SandboxWorkspace.session.sell_market()
		if not sale.get("ok", false):
			status.text = str(sale.get("error", {}).get("message", ""))
		SandboxWorkspace.changed.emit())
	dialog.canceled.connect(dialog.queue_free)
	add_child(dialog)
	dialog.popup_centered()

func _market_result() -> void:
	var sale: Variant = SandboxWorkspace.state().get("latest_market_sale")
	if sale is Dictionary:
		status.text = tr("facility.market_result.status_text") % [sale.component, Bar.mass_text(float(sale.mass_kg)), Bar.money(int(sale.amount))]


func show_balances() -> void:
	var dialog := AcceptDialog.new()
	dialog.title = tr("facility.show_balances.dialog_title")
	View.style_dialog(dialog, theme)
	var text := tr("facility.show_balances.text")
	if not data.process_report.is_empty():
		var report: Dictionary = data.process_report
		text = tr("facility.show_balances.text_2") % [report.get("iterations",0),_scientific(float(report.get("residual",0)))]
		var balance: Dictionary = report.get("balances",{}).get("overall",{})
		text += tr("facility.show_balances.text_3") + (tr("facility.show_balances.text_4") if balance.get("closes",false) else tr("facility.show_balances.text_5")) + "\n"
		text += tr("facility.show_balances.text_6") % [_scientific(float(balance.get("mass_residual_kg_s",0))),_scientific(float(balance.get("energy_residual_w",0))),_scientific(float(balance.get("charge_residual_c_s",0))),_element_residuals(balance.get("element_residual_mol_s",{}))]
		text += tr("facility.show_balances.text_7")
		for id: String in report.get("balances",{}).get("units",{}):
			var row: Dictionary = report.balances.units[id]
			text += "%s   %s   %s   %s\n" % [_balance_unit_name(id),tr("facility.show_balances.unit_closes") if row.get("closes",false) else tr("facility.show_balances.unit_open"),_scientific(float(row.get("mass_residual_kg_s",0))),_scientific(float(row.get("energy_residual_w",0)))]
		text += tr("facility.show_balances.text_8")
		for id: String in report.get("boundary_streams",{}):
			var stream: Dictionary = report.boundary_streams[id]
			text += "%s %s [%s]   %.6f   %.1f\n" % [_balance_unit_name(str(stream.get("unit_id",""))),_role_name(str(stream.get("role",""))),Data.port_name(stream.get("direction","")),float(stream.get("flow_kg_s",0))*3600,float(stream.get("temperature_k",273.15))-273.15]
		text += "\n"
		# The calculation's warnings are English diagnostics: the log keeps them.
		var shown: Array[String] = []
		var diagnostics := false
		for warning: Variant in report.get("warnings",[]):
			if str(warning) == tr("RUST_PROCESS_WARNING_UNCONFIRMED"):
				shown.append(str(warning))
			else:
				diagnostics = true
				push_warning("Process balance warning: " + str(warning))
		if diagnostics:
			shown.append(tr("facility.show_balances.warning"))
		text += tr("facility.show_balances.text_9") + "\n".join(shown)
	var scroll := ScrollContainer.new()
	scroll.custom_minimum_size = Vector2(720,420)
	dialog.add_child(scroll)
	var report_label := View.label(text,"MonoLabel",true)
	report_label.custom_minimum_size.x = 680
	scroll.add_child(report_label)
	add_child(dialog)
	dialog.confirmed.connect(dialog.queue_free)
	dialog.canceled.connect(dialog.queue_free)
	dialog.popup_centered(Vector2i(760,480))


## Boundary-stream roles of the process calculation -> catalog keys.
const ROLE_KEYS := {
	"fresh": "facility.show_balances.role.fresh", "wash_water": "facility.show_balances.role.wash_water",
	"sludge": "facility.show_balances.role.sludge", "early_solids": "facility.show_balances.role.early_solids",
	"vapor": "facility_data.port_name.vapor", "wash_effluent": "facility.show_balances.role.wash_effluent",
	"bittern": "facility.show_balances.role.bittern", "product": "facility_data.port_name.product",
	"fuel_and_oxygen": "facility.show_balances.role.fuel_and_oxygen", "flue": "facility.show_balances.role.flue",
	"unprocessed_feed": "facility.show_balances.role.unprocessed_feed",
}


## "蒸発缶 2": the unit's 3D label and its place among the units of that type
## (in layout order), instead of the internal ID.
func _balance_unit_name(id: String) -> String:
	var unit: Dictionary = data.get_unit(id)
	if unit.is_empty() or not Data.TYPES.has(unit.type):
		return id
	var number := 0
	for other: Dictionary in data.layout.units:
		if other.type == unit.type:
			number += 1
		if other.id == id:
			break
	return tr("facility.show_balances.unit_name") % [tr("facility_world.build_unit." + str(unit.type)), number]


func _role_name(role: String) -> String:
	return tr(ROLE_KEYS[role]) if ROLE_KEYS.has(role) else role


func _calculation_key() -> String:
	# Camera/overlay preferences do not change process inputs.
	return JSON.stringify({"layout": data.layout, "conditions": data.settings()})


func _scientific(value: float) -> String:
	var parts := String.num_scientific(value).split("e")
	return "%.3f" % float(parts[0]) + "e" + parts[1] if parts.size() == 2 else "%.6f" % value


func _element_residuals(elements: Dictionary) -> String:
	var labels: Array[String] = []
	for key: String in elements:
		labels.append(key + " " + _scientific(float(elements[key])))
	return " ／ ".join(labels)
