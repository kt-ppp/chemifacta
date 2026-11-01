extends Control
## Facility editor. The only simulation contract lives in facility_data.gd.
const Data = preload("res://scripts/facility_data.gd")
const World = preload("res://scripts/facility_world.gd")
const View = preload("res://scripts/research_notebook.gd")
const Runner = preload("res://scripts/process_runner.gd")
const Bar = preload("res://scripts/sandbox_bar.gd")
const Inventory = preload("res://scripts/regional_inventory.gd")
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
var runner: RefCounted
var solving_input := ""
var calculate_button: Button
var record_button: Button
var metric_warning: Label
var scale_label: Label

func _ready() -> void:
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
	header.add_child(View.label("CHEMIFACTA", "PanelTitle"))
	header.add_child(View.label(" / 施設", "ScreenTitle"))
	var spacer := Control.new()
	spacer.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	header.add_child(spacer)
	View.button(header, "アンモニアの回収", func(): load("res://scripts/recovery_panel.gd").open(self, "pilot")).name = "OpenAmmoniaRecovery"
	var toolbar := View.row(shell)
	scale_label = View.label("塩湖岸 / PILOT", "MonoLabel")
	toolbar.add_child(scale_label)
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
	calculate_button = View.button(toolbar,"計算",calculate_process)
	calculate_button.name = "CalculateProcess"
	record_button = View.button(toolbar,"ノートへ記録",record_process)
	record_button.name = "RecordProcess"
	View.button(toolbar,"標準配置",restore_standard)
	View.button(toolbar,"収支",show_balances)
	View.button(toolbar,"市場で売る",sell_market).name = "SellMarket"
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
	var right := View.panel(body,"運転情報",300)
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
		right_rows.add_child(Inventory.new())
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
	View.button(actions,"全体を保存",save_layout)
	View.button(actions,"読込",load_layout)
	metrics = View.label("", "MonoLabel", true)
	metrics.add_theme_font_size_override("font_size",12)
	build_panel.add_child(metrics)
	metric_warning = View.label("△ 熱物性・設備係数・経済は未校正の近似。実工場の性能保証ではありません。", "WarningLabel", true)
	build_panel.add_child(metric_warning)
	status = View.label("ユニットを選ぶと詳細を表示。ポートを選んで配管を接続できます。", "MutedLabel")
	shell.add_child(status)
	shell.add_child(View.label("WASD / 左・中ドラッグ: 移動   ホイール: ズーム   Q/E / 右ドラッグ: 回転   右ドラッグ上下 / PgUp・PgDn: 傾き   1–4: 表示", "NoteLabel"))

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
	_clear(legend)
	legend.add_child(View.label("凡例 / "+OVERLAYS[data.overlay],"SectionTitle"))
	match data.overlay:
		"normal":
			legend.add_child(View.label("形状で工程を識別\n青緑: 入口 / 黄緑: 出口\n橙: 燃料は運転条件で設定", "NoteLabel",true))
		"flow":
			for item in [["brine","鹹水"],["NaCl","塩結晶"],["water","水"],["bittern","母液・にがり"]]:
				var label := View.label("━ "+item[1],"NoteLabel")
				label.modulate = World.FLOW_COLORS[item[0]]
				legend.add_child(label)
			legend.add_child(View.label("太さは相対流量（最大値基準）\n破線＝流量 0／未受信\n色: 工程流の分類\n主成分は配管欄 / 矢印: 流れ", "NoteLabel",true))
		"temperature":
			for t in [293.15,338.15,383.15]:
				var label := View.label("■ %.0f K / %.0f °C" % [t,t-273.15],"MonoLabel")
				label.modulate = world.temperature_color(t)
				legend.add_child(label)
		"energy":
			var label := View.label("━▶ 燃料・熱 (kW)","NoteLabel")
			label.modulate = Color("ffae47")
			legend.add_child(label)
			legend.add_child(View.label("橙の設備: 燃料による熱入力\n燃焼排気・廃熱も収支に含みます。\n熱配管は未対応です。", "NoteLabel",true))

func _render_details() -> void:
	right_rows.move_child(legend, 2 if selected.is_empty() else right_rows.get_child_count()-1)
	_clear(details)
	var unit: Dictionary = data.get_unit(selected)
	if unit.is_empty():
		details.add_child(View.label("ユニット未選択", "SectionTitle"))
		details.add_child(View.label("現場の設備をクリック。\n下の一覧から工程を配置できます。
標準配置は前処理を含む11設備です。\n\n区画: 210 × 300 m\nグリッド: 10 m\n\n配置は湖と遠景を避けた平地に限定しています。", "MutedLabel",true))
		return
	details.add_child(View.label(str(Data.TYPES[unit.type].label),"PanelTitle"))
	_render_operating(unit)
	details.add_child(HSeparator.new())
	details.add_child(View.label("%s  /  %.0f, %.0f m\n方向: %d°" % [unit.id,unit.x,unit.z,unit.rotation],"MonoLabel"))
	var state: Dictionary = data.results.get("units",{}).get(unit.id,{})
	details.add_child(View.label("状態: "+str(state.get("state","未受信")),"MutedLabel"))
	if state.has("temperature_k"):
		details.add_child(View.label("%.1f °C / %.4f kg/h / %.3f kW" % [float(state.temperature_k)-273.15,float(state.get("throughput_kg_s",0))*3600.0,float(state.get("heat_kw",0))],"MonoLabel"))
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
			text += "%.4f kg/h · %.1f °C" % [float(stream.flow_kg_s)*3600.0,float(stream.temperature_k)-273.15]
		var exact: Dictionary = data.process_report.get("snapshot",{}).get("streams",{}).get(pipe.id,{})
		if not exact.is_empty():
			text += "\n主成分: " + str(exact.main_component)
		details.add_child(View.label(text,"NoteLabel",true))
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
	data.invalidate_results()
	refresh()
	status.text = "配置を変更しました。「計算」で工程を再計算してください。"

func _result(response: Dictionary, success: String) -> bool:
	var ok: bool = response.get("ok",false)
	status.text = success if ok else "⚠ "+str(response.get("reason", response.get("error","操作を完了できません")))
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
	_result(NotebookWorkspace.save_workspace(),"✓ 実験・研究ノート・施設配置・運転条件を一括保存しました")

func load_layout() -> void:
	if _result(NotebookWorkspace.load_workspace(),"✓ 全体を復元しました"):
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
			if at != null and _result(_place_paid_unit(at),"ユニットを配置しました"):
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
			status.text = "計算中に条件が変わりました。再計算してください。"
		elif _result(data.accept_process(response),"✓ 定常解を計算しました"):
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
	source_label.text = "△ 表示検証用モック" if mock else ("工程計算結果 / 受信済み" if not data.results.is_empty() else "未計算 / 条件を確認")
	source_label.theme_type_variation = "WarningLabel" if mock or data.results.is_empty() else "MutedLabel"
	source_note.text = "流量・温度・指標は仮の表示値です。\n実際の物質・熱収支は未計算です。" if mock else "M7 / Pitzer + 代理熱モデル\n表示値は計算結果。実測ではありません。"
	scale_label.text = "塩湖岸 / " + str(data.settings().scale)
	calculate_button.disabled = runner != null
	record_button.disabled = data.process_session == null or not calculated
	if not calculated:
		metrics.text = ("△ 表示用モック" if mock else "未計算") + "  |  %d 設備 / %d 配管  |  配置・条件変更後は「計算」" % [data.layout.units.size(), data.layout.pipes.size()]
		return
	var totals: Dictionary = data.process_report.snapshot.metrics
	var balance: Dictionary = data.process_report.get("balances", {}).get("overall", {})
	var energy: Variant = totals.get("specific_energy_mj_kg")
	metrics.text = "製品 %.4f kg/h  NaCl規約純度 %s  収率 %s  | %s  燃料 %.4f kg/h・%.2f kW  比エネ %s MJ/kg\n排出 kg/h: にがり %.4f / 排水 %.4f / CO₂ %.4f  | △ 暫定経済: 設備 %s  燃料 %s/h  売上 %s/h  差引 %s/h（償却なし）" % [totals.product_kg_h, _percent(totals.get("purity")), _percent(totals.get("recovery")), "収支 OK（代理モデル）" if balance.get("closes", false) else "収支未確認", totals.fuel_kg_h, totals.fuel_kw, "—" if energy == null else "%.2f" % float(energy), totals.purge_kg_h, totals.wastewater_kg_h, totals.co2_kg_h, Bar.grouped("%.1f" % float(totals.equipment_cost)), Bar.grouped("%.4f" % float(totals.fuel_cost_h)), _value_text(totals.get("revenue_h")), _value_text(totals.get("margin_h"))]


func _value_text(value: Variant) -> String:
	return "未確定" if value == null else Bar.grouped("%.4f" % float(value))


func _percent(value: Variant) -> String:
	return "未確定" if value == null else "%.3f%%" % (float(value)*100.0)


func _render_operating(unit: Dictionary) -> void:
	details.add_child(HSeparator.new())
	details.add_child(View.label("運転条件 / 変更後に計算", "SectionTitle"))
	var scales := View.option(details,"規模プリセット（全設備）")
	for key: String in Data.Conditions.SCALES:
		View.add_option(scales,key,key)
	View.choose(scales,data.settings().scale)
	scales.name = "ProcessScale"
	scales.item_selected.connect(func(index: int):
		if _result(_change_scale(scales.get_item_metadata(index)),"規模と面積・供給・燃料を寸法則で変更しました。再計算してください。"):
			refresh())
	var values: Dictionary = data.unit_settings(unit.id)
	match unit.type:
		"purge":
			_condition_number(unit.id,"purge_fraction","母液のパージ率",0,1,0.05,values.purge_fraction)
			_condition_note("out は循環。にがりは系外へ。増やすと純度と回収率が変わります。")
		"washer":
			_condition_number(unit.id,"wash_water_kg_h","洗浄水 (kg/h)",0,3600,0.0009,values.wash_water_kg_h)
			_condition_note("接触・溶解を計算。洗浄水も排液も系外収支へ含みます。")
		"evaporator", "dryer":
			_condition_number(unit.id,"area_m2","伝熱面積 (m²)",0.000001,1000000,0.001,values.area_m2)
			var fuels := View.option(details,"燃料（完全燃焼の代理組成）")
			for item in [["薪","wood"],["木炭","charcoal"],["石炭","coal"]]:
				View.add_option(fuels,item[0],item[1])
			View.choose(fuels,values.fuel_id)
			fuels.name = "ProcessFuel"
			fuels.item_selected.connect(func(index: int): _condition_changed(unit.id,"fuel_id",fuels.get_item_metadata(index)))
			_condition_number(unit.id,"fuel_kg_h","燃料投入 (kg/h)",0,1000000,0.0001,values.fuel_kg_h)
			if unit.type == "evaporator":
				_condition_number(unit.id,"water_removal_fraction","水の除去割合上限",0,1,0.01,values.water_removal_fraction)
		"centrifuge":
			_condition_number(unit.id,"retained_liquid_fraction","元母液の付着割合",0,1,0.001,values.retained_liquid_fraction)
		"intake":
			_condition_note("標準鹹水の溶媒水基準: %.4f kg/h\n組成はM7の縮約標準海水。異星の実測値ではありません。" % float(data.settings().fresh_water_kg_h))
		_:
			_condition_note("温度25 °Cの標準設定。核生成・粒径・沈降係数等は未校正です。")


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
	if _result(checked,"条件を変更しました。「計算」で比較してください。"):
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
		status.text = "定常解を計算中…（操作は継続できます）"
	_render_metrics()


func record_process() -> void:
	_result(NotebookWorkspace.record_process(data),"✓ 公開した計算結果を研究ノートへ記録しました（実測・校正なし）")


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
	dialog.title = "市場で売る"
	dialog.dialog_text = "%s %s を交易都市の市場で売ります。推定価格 %s（品質 %s）。輸送に %d 日かかります。" % [quote.component, "%.3f kg" % float(quote.mass_kg.value), Bar.money(int(quote.amount)), "%.2f%%" % (float(quote.purity.value) * 100), int(quote.transport_days)]
	dialog.get_ok_button().text = "市場で売る"
	dialog.get_cancel_button().text = "閉じる"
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
		status.text = "%s %s を %sで売りました。" % [sale.component, "%.3f kg" % float(sale.mass_kg), Bar.money(int(sale.amount))]


func show_balances() -> void:
	var dialog := AcceptDialog.new()
	dialog.title = "工程収支 / 数値モデル内の検査"
	View.style_dialog(dialog, theme)
	var text := "未計算です。配置と条件を確認し、計算してください。"
	if not data.process_report.is_empty():
		var report: Dictionary = data.process_report
		text = "定常反復: %d / 規格化残差: %s（≤1で収束）\n" % [report.get("iterations",0),_scientific(float(report.get("residual",0)))]
		var balance: Dictionary = report.get("balances",{}).get("overall",{})
		text += "全系: " + ("収支 OK（代理熱モデル）" if balance.get("closes",false) else "未確認") + "\n"
		text += "Δ質量 %s kg/s   Δ熱 %s W   Δ電荷 %s C/s\n元素残差 (mol/s): %s\n\n" % [_scientific(float(balance.get("mass_residual_kg_s",0))),_scientific(float(balance.get("energy_residual_w",0))),_scientific(float(balance.get("charge_residual_c_s",0))),_element_residuals(balance.get("element_residual_mol_s",{}))]
		text += "設備別 / 質量 kg/s / 熱 W\n"
		for id: String in report.get("balances",{}).get("units",{}):
			var row: Dictionary = report.balances.units[id]
			text += "%s   %s   %s   %s\n" % [id,"OK" if row.get("closes",false) else "未確認",_scientific(float(row.get("mass_residual_kg_s",0))),_scientific(float(row.get("energy_residual_w",0)))]
		text += "\n境界流（燃焼・洗浄水も含む） / kg/h / °C\n"
		for id: String in report.get("boundary_streams",{}):
			var stream: Dictionary = report.boundary_streams[id]
			text += "%s %s [%s]   %.6f   %.1f\n" % [stream.get("unit_id",""),stream.get("role",""),stream.get("direction",""),float(stream.get("flow_kg_s",0))*3600,float(stream.get("temperature_k",273.15))-273.15]
		text += "\n"
		text += "近似と制限:\n" + "\n".join(report.get("warnings",[]))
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
	return "  /  ".join(labels)
