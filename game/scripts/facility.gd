extends Control
## Facility editor. The only simulation contract lives in facility_data.gd.
const Data = preload("res://scripts/facility_data.gd")
const World = preload("res://scripts/facility_world.gd")
const View = preload("res://scripts/research_notebook.gd")
const SAVE_PATH := "user://facility-layout.json"
const OVERLAYS := {"normal":"通常", "flow":"物質流", "temperature":"温度", "energy":"エネルギー"}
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
var pointer_inside := false
var source_label: Label
var source_note: Label
var right_rows: VBoxContainer

func _ready() -> void:
	data = FacilityWorkspace.ensure_data()
	_build_ui()
	refresh()

func _build_ui() -> void:
	var margin := MarginContainer.new()
	margin.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	for side in ["left","top","right","bottom"]:
		margin.add_theme_constant_override("margin_"+side,12)
	add_child(margin)
	var shell := View.column(margin)
	var header := View.row(shell)
	header.add_child(View.label("CHEMIFACTA", "PanelTitle"))
	header.add_child(View.label(" / 施設", "ScreenTitle"))
	var spacer := Control.new()
	spacer.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	header.add_child(spacer)
	for destination in [["課題","challenge"],["実験台","lab_bench"],["研究ノート","research_notebook"],["化学式ラボ","formula_lab"],["施設","facility"],["タイトル","title"]]:
		var button := View.button(header,destination[0],func(): get_tree().change_scene_to_file("res://scenes/"+str(destination[1])+".tscn"))
		button.disabled = destination[1] == "facility"
	var toolbar := View.row(shell)
	toolbar.add_child(View.label("塩湖岸 / PILOT", "MonoLabel"))
	toolbar.add_child(VSeparator.new())
	for key in OVERLAYS:
		var button := View.button(toolbar,OVERLAYS[key],set_overlay.bind(key))
		button.toggle_mode = true
		button.name = "Overlay_"+key
		overlay_buttons[key] = button
	View.button(toolbar,"斜め",set_camera_view.bind(false))
	View.button(toolbar,"真上",set_camera_view.bind(true))
	var grid_button := View.button(toolbar,"グリッド",func():
		world.show_grid = not world.show_grid
		world.grid.visible = world.show_grid)
	grid_button.toggle_mode = true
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
	var right := View.panel(body,"運転情報",268)
	right.get_parent().custom_minimum_size.x = 268
	right.get_parent().custom_minimum_size.y = 0
	var scroll := View.scrollbox(right)
	scroll.custom_minimum_size.x = 242
	right_rows = View.column(scroll)
	source_label = View.label("", "WarningLabel")
	right_rows.add_child(source_label)
	source_note = View.label("", "NoteLabel",true)
	right_rows.add_child(source_note)
	details = View.column(right_rows)
	right_rows.add_child(HSeparator.new())
	legend = View.column(right_rows)
	var build_panel := View.panel(shell,"配置・接続",0)
	var actions := View.row(build_panel)
	type_select = OptionButton.new()
	type_select.custom_minimum_size.x = 158
	for type in Data.TYPES:
		type_select.add_item(str(Data.TYPES[type].label))
		type_select.set_item_metadata(type_select.item_count-1,type)
	actions.add_child(type_select)
	View.button(actions,"配置",start_placing).name = "PlaceUnit"
	View.button(actions,"選択 / Esc",cancel_tool)
	View.button(actions,"回転 R",rotate_selected)
	View.button(actions,"削除 Del",delete_selected)
	View.button(actions,"配管を接続",start_connection)
	actions.add_child(VSeparator.new())
	View.button(actions,"配置を保存",save_layout)
	View.button(actions,"読込",load_layout)
	metrics = View.label("", "MonoLabel")
	build_panel.add_child(metrics)
	status = View.label("ユニットを選ぶと詳細を表示。ポートを選んで配管を接続できます。", "MutedLabel")
	shell.add_child(status)
	shell.add_child(View.label("WASD / 左・中ドラッグ: 移動   ホイール: ズーム   Q/E / 右ドラッグ: 回転   右ドラッグ上下 / PgUp・PgDn: 傾き   1–4: 表示", "NoteLabel"))

func refresh() -> void:
	world.rebuild(data)
	world.select_unit(data.get_unit(selected))
	_render_details()
	_render_legend()
	var mock: bool = data.results.get("source", "mock") == "mock"
	source_label.text = "△ 表示検証用モック" if mock else "工程計算結果 / 受信済み"
	source_label.theme_type_variation = "WarningLabel" if mock else "MutedLabel"
	source_note.text = "流量・温度・指標は仮の表示値です。\n実際の物質・熱収支は未計算です。" if mock else "受信したスナップショットを表示。\n未受信の設備値は未確認です。"
	var totals: Dictionary = data.results.get("metrics",{})
	metrics.text = ("△ 仮指標" if mock else "工程指標") + "  |  製品 %.1f kg/h   燃料 %.1f kW   パージ %.1f kg/h  |  %d 設備 / %d 配管" % [float(totals.get("product_kg_h",0)),float(totals.get("fuel_kw",0)),float(totals.get("purge_kg_h",0)),data.layout.units.size(),data.layout.pipes.size()]
	for key in overlay_buttons:
		overlay_buttons[key].set_pressed_no_signal(data.overlay == key)

func _clear(parent: Node) -> void:
	for child in parent.get_children():
		parent.remove_child(child)
		child.queue_free()

func _render_legend() -> void:
	_clear(legend)
	legend.add_child(View.label("凡例 / "+OVERLAYS[data.overlay],"SectionTitle"))
	match data.overlay:
		"normal":
			legend.add_child(View.label("形状で工程を識別\n青緑: 入口 / 黄緑: 出口\n橙: 仮の燃料・熱ポート", "NoteLabel",true))
		"flow":
			for item in [["brine","鹹水"],["NaCl","塩結晶"],["water","水"],["bittern","母液・にがり"]]:
				var label := View.label("━ "+item[1],"NoteLabel")
				label.modulate = World.FLOW_COLORS[item[0]]
				legend.add_child(label)
			legend.add_child(View.label("太さ ∝ √流量 (kg/s)\n矢印: 出口 → 入口", "NoteLabel",true))
		"temperature":
			for t in [293.15,338.15,383.15]:
				var label := View.label("■ %.0f K / %.0f °C" % [t,t-273.15],"MonoLabel")
				label.modulate = world.temperature_color(t)
				legend.add_child(label)
		"energy":
			var label := View.label("━▶ 燃料・熱 (kW)","NoteLabel")
			label.modulate = Color("ffae47")
			legend.add_child(label)
			legend.add_child(View.label("橙の線: 仮の熱供給\n橙の設備: 熱利用あり\n取水側の熱源は表示用の仮設です。", "NoteLabel",true))

func _render_details() -> void:
	right_rows.move_child(legend, 2 if selected.is_empty() else right_rows.get_child_count()-1)
	_clear(details)
	var unit: Dictionary = data.get_unit(selected)
	if unit.is_empty():
		details.add_child(View.label("ユニット未選択", "SectionTitle"))
		details.add_child(View.label("現場の設備をクリック。\n下の一覧から8種類の工程を配置できます。\n\n区画: 210 × 300 m\nグリッド: 10 m\n\n配置は湖と遠景を避けた平地に限定しています。", "MutedLabel",true))
		return
	details.add_child(View.label(str(Data.TYPES[unit.type].label),"PanelTitle"))
	details.add_child(View.label("%s  /  %.0f, %.0f m\n方向: %d°" % [unit.id,unit.x,unit.z,unit.rotation],"MonoLabel"))
	var state: Dictionary = data.results.get("units",{}).get(unit.id,{})
	details.add_child(View.label("状態: "+str(state.get("state","未受信")),"MutedLabel"))
	if state.has("temperature_k"):
		details.add_child(View.label("温度  %.1f K\n通過量  %.2f kg/s\n熱入力  %.1f kW" % [float(state.temperature_k),float(state.get("throughput_kg_s",0)),float(state.get("heat_kw",0))],"MonoLabel"))
	details.add_child(HSeparator.new())
	details.add_child(View.label("ポート / 方向と媒体", "SectionTitle"))
	if not pending_port.is_empty():
		details.add_child(View.label("接続元: %s.%s\n入口を押すと接続します" % [pending_port.unit,pending_port.port],"WarningLabel",true))
	for port in Data.TYPES[unit.type].ports:
		var info: Dictionary = Data.TYPES[unit.type].ports[port]
		var title: String = ("→ " if info.direction == "out" else "← ")+port+(" [熱]" if info.kind == "heat" else " [物質]")
		View.button(details,title,port_clicked.bind(selected,port))
	details.add_child(View.label("接続中の配管", "SectionTitle"))
	for pipe in data.layout.pipes:
		if pipe.from_unit != selected and pipe.to_unit != selected:
			continue
		var stream: Dictionary = data.results.get("streams",{}).get(pipe.id,{})
		var is_heat: bool = Data.TYPES[data.get_unit(pipe.from_unit).type].ports[pipe.from_port].kind == "heat"
		var text: String = "%s → %s\n" % [pipe.from_unit,pipe.to_unit]
		if stream.is_empty():
			text += "未受信"
		elif is_heat:
			text += "%.1f kW · %.0f K" % [float(stream.heat_kw),float(stream.temperature_k)]
		else:
			text += "%.2f kg/s · %.0f K" % [float(stream.flow_kg_s),float(stream.temperature_k)]
		details.add_child(View.label(text,"NoteLabel"))
		View.button(details,"配管 %s を外す" % pipe.id,remove_pipe.bind(pipe.id))

func set_overlay(value: String) -> void:
	if _result(data.set_overlay(value),"表示: "+str(OVERLAYS.get(value,value))):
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
	data.apply_results(data.mock_results())
	refresh()

func _result(response: Dictionary, success: String) -> bool:
	var ok: bool = response.get("ok",false)
	status.text = success if ok else "⚠ "+str(response.get("error","操作を完了できません"))
	status.theme_type_variation = "MutedLabel" if ok else "WarningLabel"
	return ok

func select_unit(id: String) -> void:
	selected = id
	world.select_unit(data.get_unit(id))
	_render_details()

func start_placing() -> void:
	placing = str(type_select.get_item_metadata(type_select.selected))
	pending_port = {}
	world.show_grid = true
	world.grid.visible = true
	status.text = str(Data.TYPES[placing].label)+"を配置: 平地をクリック / Rで回転 / Escで終了"

func cancel_tool() -> void:
	placing = ""
	pending_port = {}
	world.clear(world.preview)
	_render_details()
	status.text = "選択モード"

func rotate_selected() -> void:
	if not placing.is_empty():
		placement_rotation = (placement_rotation + 90) % 360
		status.text = "配置方向: %d°" % placement_rotation
	elif not selected.is_empty() and _result(data.rotate_unit(selected),"設備を90°回転しました"):
		_layout_changed()

func delete_selected() -> void:
	if selected.is_empty():
		return
	if _result(data.remove_unit(selected),"設備と接続配管を削除しました"):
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
	status.text = "接続元の設備を選び、右パネルの出口ポートを押してください"

func port_clicked(id: String, port: String) -> void:
	var unit: Dictionary = data.get_unit(id)
	var info: Dictionary = Data.TYPES[unit.type].ports[port]
	if info.direction == "out":
		placing = ""
		pending_port = {"unit":id,"port":port}
		status.text = "接続先の設備を選び、入口ポートを押してください"
		_render_details()
	elif not pending_port.is_empty():
		if _result(data.connect_ports(pending_port.unit,pending_port.port,id,port),"出口 → 入口を接続しました"):
			pending_port = {}
			_layout_changed()
	else:
		status.text = "先に接続元の出口ポートを選んでください"

func remove_pipe(id: String) -> void:
	# The graph is data-owned; restore validates the edited candidate atomically.
	var layout: Dictionary = JSON.parse_string(data.export_json())
	layout.pipes = layout.pipes.filter(func(p): return p.id != id)
	if _result(data.restore_json(JSON.stringify(layout)),"配管を外しました"):
		_layout_changed()

func save_layout() -> void:
	_result(data.save_layout(SAVE_PATH),"✓ 配置・配管・表示を保存しました（研究ノートの保存とは別枠）")

func load_layout() -> void:
	if _result(data.load_layout(SAVE_PATH),"✓ 施設の配置を復元しました"):
		selected = ""
		cancel_tool()
		_layout_changed()
		status.text = "✓ 施設の配置を復元しました"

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
			if at != null and _result(data.add_unit(placing,at.x,at.z,placement_rotation),"ユニットを配置しました"):
				_layout_changed()
		else:
			select_unit(world.pick_unit(event.position,data))

func _process(_delta: float) -> void:
	world.camera.input_enabled = pointer_inside and not (get_viewport().gui_get_focus_owner() is LineEdit)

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
