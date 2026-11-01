extends Control
## Region/map are two views onto the same Rust session.
const View = preload("res://scripts/research_notebook.gd")
const World = preload("res://scripts/region_world.gd")
const Map = preload("res://scripts/region_map.gd")
const Inventory = preload("res://scripts/regional_inventory.gd")
const MODES := {"terrain":"地形","geology":"地質","water":"水系","resources":"資源知識","cities":"都市・需要","environment":"環境"}
const ENVIRONMENT_MODES := {"water":"川の塩化物", "air":"空気の塩化水素", "land":"処分場"}
@export var show_map := false
var world: Node3D
var viewport: SubViewport
var surface: SubViewportContainer
var map: Control
var modes: HBoxContainer
var region_tools: HBoxContainer
var details: Label
var legend: Label
var day_label: Label
var status: Label
var pending: Label
var survey_result: Label
var survey_button: Button
var facility_button: Button
var quality_button: CheckButton
var mode_buttons: Dictionary = {}
var nav_buttons: Dictionary = {}
var lightweight := false
var pointer_inside := false
var environment_tools: HBoxContainer
var environment_mode := "water"
var environment_buttons: Dictionary = {}
var inventory: VBoxContainer

func _ready() -> void:
	RegionWorkspace.ensure_data()
	_build_ui()
	SandboxWorkspace.changed.connect(_sandbox_changed)
	set_display(show_map)
	refresh()

func _build_ui() -> void:
	var margin := MarginContainer.new()
	margin.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	for edge in ["left","top","right","bottom"]: margin.add_theme_constant_override("margin_"+edge,12)
	add_child(margin)
	View.add_sandbox_bar(self, "region_map" if show_map else "region", margin)
	var shell := View.column(margin)
	var header := View.row(shell)
	header.add_child(View.label("CHEMIFACTA", "PanelTitle"))
	header.add_child(View.label(" / 地域", "ScreenTitle"))
	var space := Control.new()
	space.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	header.add_child(space)
	for entry in [["地域",false],["地図",true]]:
		var button := View.button(header,entry[0],set_display.bind(entry[1]))
		button.name = "Nav"+("Map" if entry[1] else "Region")
		nav_buttons[entry[0]] = button
	var toolbar := View.row(shell)
	day_label = View.label("", "MonoLabel")
	toolbar.add_child(day_label)
	View.button(toolbar,"1日進める",advance.bind(1)).name = "AdvanceRegionDay"
	View.button(toolbar,"2日進める",advance.bind(2))
	View.button(toolbar,"地域を保存",save_world).name = "SaveRegion"
	View.button(toolbar,"地域を読込",load_world).name = "LoadRegion"
	var subtitle := View.label("40 × 40 km  /  乾燥盆地", "MutedLabel")
	toolbar.add_child(subtitle)
	modes = View.row(shell)
	for key in MODES:
		var button := View.button(modes,MODES[key],set_mode.bind(key))
		button.toggle_mode = true
		button.name = "MapMode_"+key
		mode_buttons[key] = button
	environment_tools = View.row(shell)
	for key in ENVIRONMENT_MODES:
		var button := View.button(environment_tools, ENVIRONMENT_MODES[key], set_environment_mode.bind(key))
		button.name = "EnvironmentMode_" + key
		button.toggle_mode = true
		environment_buttons[key] = button
	region_tools = View.row(shell)
	View.button(region_tools,"地域全景",overview).name = "RegionOverview"
	View.button(region_tools,"塩湖施設へ",focus_facility).name = "FocusSaltFacility"
	View.button(region_tools,"真上",func():
		world.camera.pitch = deg_to_rad(88)
		world.camera.update_pose())
	quality_button = CheckButton.new()
	quality_button.name = "RegionLightweight"
	quality_button.text = "軽量表示"
	quality_button.set_pressed_no_signal(lightweight)
	quality_button.tooltip_text = "細かい地形を減らす Compatibility / ブラウザ向け設定。世界の状態は同じです。"
	quality_button.toggled.connect(set_lightweight)
	region_tools.add_child(quality_button)
	var body := View.row(shell)
	body.size_flags_vertical = Control.SIZE_EXPAND_FILL
	body.add_theme_constant_override("separation",12)
	var canvas := Control.new()
	canvas.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	canvas.size_flags_vertical = Control.SIZE_EXPAND_FILL
	canvas.custom_minimum_size = Vector2(620,360)
	body.add_child(canvas)
	surface = SubViewportContainer.new()
	surface.name = "RegionViewport"
	surface.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	surface.stretch = true
	canvas.add_child(surface)
	viewport = SubViewport.new()
	viewport.own_world_3d = true
	viewport.gui_disable_input = true
	viewport.msaa_3d = Viewport.MSAA_2X
	surface.add_child(viewport)
	world = World.new()
	viewport.add_child(world)
	surface.gui_input.connect(_viewport_input)
	surface.mouse_entered.connect(func(): pointer_inside = true)
	surface.mouse_exited.connect(func():
		pointer_inside = false
		world.camera.input_enabled = false
		world.camera.drag_button = 0)
	surface.tooltip_text = "WASD / 左・中ドラッグ: 移動  ホイール: ズーム\nQ/E / 右ドラッグ: 回転  PgUp・PgDn: 傾き\nクリック: 地点選択  塩湖施設の表示をクリック: 施設画面"
	map = Map.new()
	map.name = "RegionMap"
	map.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	canvas.add_child(map)
	map.point_selected.connect(select_position)
	map.set_data(RegionWorkspace.dto)
	var panel := View.panel(body,"地点と調査",300)
	panel.get_parent().custom_minimum_size = Vector2(300,0)
	var scroll := View.scrollbox(panel)
	var rows := View.column(scroll)
	details = View.label("", "",true)
	survey_result = View.label("", "", true)
	survey_result.name = "RegionSurveyResult"
	rows.add_child(survey_result)
	rows.add_child(details)
	survey_button = View.button(rows,"試料採取を指示（2日）",survey)
	survey_button.name = "RequestRegionSurvey"
	pending = View.label("", "WarningLabel",true)
	rows.add_child(pending)
	facility_button = View.button(rows,"塩湖施設を開く",open_facility)
	facility_button.name = "OpenSaltFacility"
	rows.add_child(HSeparator.new())
	rows.add_child(View.label("凡例", "SectionTitle"))
	legend = View.label("", "NoteLabel",true)
	rows.add_child(legend)
	rows.add_child(HSeparator.new())
	inventory = Inventory.new()
	rows.add_child(inventory)
	rows.add_child(HSeparator.new())
	rows.add_child(View.label("△ 地理・気候は創作の暫定モデル。\n地質は既存の概略地質図。資源量を示しません。調査の範囲は採取点のみ。", "WarningLabel",true))
	status = View.label("地域の地点を選んで試料採取を指示できます。", "MutedLabel")
	status.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	shell.add_child(status)
	shell.add_child(View.label("地域は画面に関係なく同じ日次更新を使用  /  地形・水系は Rust、細部と LOD は表示のみ", "NoteLabel"))

func set_display(value: bool) -> void:
	show_map = value
	map.visible = value
	surface.visible = not value
	modes.visible = value
	region_tools.visible = not value
	viewport.render_target_update_mode = SubViewport.UPDATE_DISABLED if value else SubViewport.UPDATE_ALWAYS
	world.camera.input_enabled = false
	if not value and world.chunks.is_empty():
		world.build(RegionWorkspace.dto,lightweight)
	nav_buttons["地域"].disabled = not value
	nav_buttons["地図"].disabled = value
	var bar := get_node_or_null("SandboxBar")
	if bar != null:
		bar.navigation_buttons["region"].set_pressed_no_signal(not value)
		bar.navigation_buttons["region_map"].set_pressed_no_signal(value)
	refresh()

func set_mode(key: String) -> void:
	map.set_mode(key)
	for item in mode_buttons: mode_buttons[item].set_pressed_no_signal(key==item)
	refresh()

func refresh() -> void:
	if map == null: return
	var dto: Dictionary = RegionWorkspace.dto
	if SandboxWorkspace.active: dto["regional_factories"] = SandboxWorkspace.regional_state().get("factories", [])
	if not world.chunks.is_empty(): world.update_public_state(dto)
	day_label.text = "第 %d 日" % int(dto.day)
	var sandbox := get_node_or_null("/root/SandboxWorkspace")
	day_label.visible = sandbox == null or not bool(sandbox.get("active"))
	map.set_data(dto)
	environment_tools.visible = show_map and map.mode == "environment"
	if map.mode == "environment":
		map.set_environment(SandboxWorkspace.environment_view(environment_mode) if SandboxWorkspace.active else {}, environment_mode)
	for key in environment_buttons: environment_buttons[key].set_pressed_no_signal(key == environment_mode)
	map.select_position(RegionWorkspace.selected)
	details.text = map.location_text(RegionWorkspace.selected)
	survey_result.text = ""
	for report: Dictionary in map._reports_near(RegionWorkspace.selected):
		if not str(report.get("summary", "")).is_empty():
			survey_result.text = str(report.summary)
			break
	legend.text = map.legend_text() if show_map else "40 km 四方 / 北: −Z・東: +X\n白: 塩湖岸の析出帯（表示）\n青緑: 湖・河道\n建物群: 交易都市\n青緑の施設表示: M8/M9 へ\n\nWASD・ドラッグ: 移動\nホイール: ズーム\n右ドラッグ・Q/E: 回転\nPgUp・PgDn: 傾き"
	legend.theme_type_variation = "WarningLabel" if map.mode == "environment" else "NoteLabel"
	details.theme_type_variation = "WarningLabel" if map.mode == "environment" else ""
	inventory.visible = SandboxWorkspace.active
	if SandboxWorkspace.active: inventory.refresh()
	pending.text = ""
	for item in dto.pending_surveys:
		pending.text += "採取・分析中 #%d\n完了: 第%d日（あと%d日）\n" % [item.id,int(item.due_day) + (1 if SandboxWorkspace.active else 0),int(item.due_day)-int(dto.day)]
	survey_button.disabled = dto.pending_surveys.size()>=16
	var p: Vector2 = dto.facility_marker
	find_child("FocusSaltFacility",true,false).disabled = not p.is_finite()
	facility_button.visible = RegionWorkspace.selected.distance_to(p)<800
	for key in mode_buttons: mode_buttons[key].set_pressed_no_signal(map.mode==key)

func set_environment_mode(key: String) -> void:
	if not ENVIRONMENT_MODES.has(key): return
	environment_mode = key
	refresh()

func select_position(position_m: Vector2) -> void:
	RegionWorkspace.selected = position_m.clamp(Vector2.ZERO,Vector2.ONE*float(RegionWorkspace.dto.extent_m))
	if SandboxWorkspace.active:
		for factory: Dictionary in SandboxWorkspace.regional_state().get("factories", []):
			if RegionWorkspace.selected.distance_to(Vector2(float(factory.x_m), float(factory.z_m))) < 500:
				inventory.selected_factory = int(factory.id)
	refresh()

func _result(result: Dictionary, message: String) -> void:
	status.text = message if result.get("ok",false) else str(result.get("error",{}).get("message","操作に失敗しました"))
	status.theme_type_variation = "MutedLabel" if result.get("ok",false) else "DangerLabel"
	if result.get("ok",false):
		if not world.chunks.is_empty(): world.update_public_state(RegionWorkspace.dto)
		refresh()

func survey() -> void:
	var at := RegionWorkspace.selected
	_result(RegionWorkspace.survey(at), "東 %.2f km・南 %.2f km で試料を採取します。結果は 2 日後に届きます。" % [at.x / 1000.0, at.y / 1000.0])

func advance(days: int) -> void:
	_result(RegionWorkspace.advance(days),"%d 日進めました。水収支と調査を更新しました。" % days)

func save_world() -> void:
	_result(RegionWorkspace.save_world(),("保存しました（第 %d 日）。" % int(SandboxWorkspace.state().day)) if SandboxWorkspace.active else "地域・調査・採取試料を保存しました。実験・施設の全体保存とは別の保存枠です。")

func load_world() -> void:
	var result: Dictionary = RegionWorkspace.load_world()
	if result.get("ok",false) and not world.chunks.is_empty():
		world.build(RegionWorkspace.dto,lightweight)
	_result(result,("第 %d 日の保存から再開しました。" % int(SandboxWorkspace.state().day)) if SandboxWorkspace.active else "地域と調査を復元しました。")

func _sandbox_changed() -> void:
	if SandboxWorkspace.active and is_inside_tree():
		if not world.chunks.is_empty(): world.update_public_state(RegionWorkspace.dto)
		refresh()

func overview() -> void:
	world.camera.focus = Vector3.ONE*float(RegionWorkspace.dto.extent_m)*0.5
	world.camera.distance = float(RegionWorkspace.dto.extent_m)*1.18
	world.camera.pitch = deg_to_rad(48)
	world.camera.update_pose()
	world.update_lod()

func focus_facility() -> void:
	if not RegionWorkspace.dto.facility_marker.is_finite(): return
	world.focus_facility()
	select_position(RegionWorkspace.dto.facility_marker)

func set_lightweight(enabled: bool) -> void:
	lightweight = enabled
	quality_button.set_pressed_no_signal(enabled)
	var focus: Vector3 = world.camera.focus
	var distance: float = world.camera.distance
	world.build(RegionWorkspace.dto,enabled)
	world.camera.focus = focus
	world.camera.distance = distance
	world.camera.update_pose()
	world.update_lod()

func open_facility() -> void:
	get_tree().change_scene_to_file("res://scenes/facility.tscn")

func _viewport_input(event: InputEvent) -> void:
	world.camera.input_enabled = pointer_inside
	if event is InputEventMouseButton and event.button_index==MOUSE_BUTTON_LEFT and not event.pressed and world.camera.drag_distance<6:
		if world.facility_hit(event.position):
			open_facility()
			return
		var point: Vector2 = world.pick(event.position)
		if point.x>=0: select_position(point)
	world.camera.handle_event(event)
