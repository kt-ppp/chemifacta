extends Control
## Region/map are two views onto the same Rust session.
const View = preload("res://scripts/research_notebook.gd")
const World = preload("res://scripts/region_world.gd")
const Map = preload("res://scripts/region_map.gd")
const Inventory = preload("res://scripts/regional_inventory.gd")
const TransportPanel = preload("res://scripts/transport_panel.gd")
const MinePanel = preload("res://scripts/mine_panel.gd")
const WorksPanel = preload("res://scripts/works_panel.gd")
const PetroleumPanel = preload("res://scripts/petroleum_panel.gd")
const GreatWorkCard = preload("res://scripts/great_work_card.gd")
static var MODES: Dictionary:
	get:
		return {"terrain":str(TranslationServer.translate("region.modes.terrain")),"geology":str(TranslationServer.translate("region.modes.geology")),"water":str(TranslationServer.translate("region.modes.water")),"resources":str(TranslationServer.translate("region.modes.resources")),"cities":str(TranslationServer.translate("region.modes.cities")),"environment":str(TranslationServer.translate("region.modes.environment")),"transport":str(TranslationServer.translate("region.modes.transport"))}
static var ENVIRONMENT_MODES: Dictionary:
	get:
		# CH1c-2: the lead chamber's SO2 and NO2, after the HCl of the air.
		return {"water":str(TranslationServer.translate("region.environment_modes.water")), "air":str(TranslationServer.translate("region.environment_modes.air")), "air_so2":str(TranslationServer.translate("region.environment_modes.air_so2")), "air_no2":str(TranslationServer.translate("region.environment_modes.air_no2")), "land":str(TranslationServer.translate("region.environment_modes.land")), "radon":str(TranslationServer.translate("region.environment_modes.radon"))}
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
## T1b: 「交通を建設する」 and the built lines (map, 交通 mode, sandbox only).
var transport: VBoxContainer
var transport_rule: HSeparator
## MINE1b: 「採掘所」 under 「地点と調査」 (the 資源の調査 mode of the map).
## PERF4: the three sections of the 資源の調査 mode are built when first needed
## (the properties below make them on first use), not each time a region screen opens.
var mine_panel: VBoxContainer:
	get:
		if _mine_panel == null: _mine_panel = _section_panel(MinePanel.new(), mine_rule)
		return _mine_panel
var _mine_panel: VBoxContainer
var mine_rule: HSeparator
## MET1d-1: 「施設を建てる」 under the mines' section (the same map mode).
var works_panel: VBoxContainer:
	get:
		if _works_panel == null: _works_panel = _section_panel(WorksPanel.new(), works_rule)
		return _works_panel
var _works_panel: VBoxContainer
var works_rule: HSeparator
## PET1b: the 「油」 section under them (the same map mode).
var petroleum_panel: VBoxContainer:
	get:
		if _petroleum_panel == null: _petroleum_panel = _section_panel(PetroleumPanel.new(), petroleum_rule)
		return _petroleum_panel
var _petroleum_panel: VBoxContainer
var petroleum_rule: HSeparator
var _rows: VBoxContainer
var title_label: Label
var subtitle: Label

func _ready() -> void:
	# PERF4b: the parts are added while the screen is hidden (docs/perf/PERF4.md 6).
	View.build_hidden(self, _build_screen)


func _build_screen() -> void:
	RegionWorkspace.ensure_data()
	_build_ui()
	SandboxWorkspace.changed.connect(_sandbox_changed)
	# PERF4: `set_display` ends in `refresh`; a second one here only repeated it.
	set_display(show_map)
	# MET1d-3.1: 「この場所に高炉を建てる」 of the location comparison.
	if show_map and not RegionWorkspace.pending_works.is_empty():
		var request: Dictionary = RegionWorkspace.pending_works
		RegionWorkspace.pending_works = {}
		set_mode("resources")
		select_position(RegionWorkspace.selected)
		works_panel.apply_request(request)

func _build_ui() -> void:
	var margin := MarginContainer.new()
	margin.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	for edge in ["left","top","right","bottom"]: margin.add_theme_constant_override("margin_"+edge,12)
	add_child(margin)
	View.add_sandbox_bar(self, "region_map" if show_map else "region", margin)
	var shell := View.column(margin)
	var header := View.row(shell)
	title_label = View.screen_title(header, tr("region.build_ui.label")).get_child(1)
	var space := Control.new()
	space.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	header.add_child(space)
	for entry in [[tr("region.build_ui.text"),false],[tr("region.build_ui.text_2"),true]]:
		var button := View.button(header,entry[0],set_display.bind(entry[1]))
		button.name = "Nav"+("Map" if entry[1] else "Region")
		nav_buttons[entry[0]] = button
	var toolbar := View.row(shell)
	day_label = View.label("", "MonoLabel")
	toolbar.add_child(day_label)
	View.button(toolbar,tr("region.build_ui.button"),advance.bind(1)).name = "AdvanceRegionDay"
	View.button(toolbar,tr("region.build_ui.button_2"),advance.bind(2))
	View.button(toolbar,tr("region.build_ui.button_3"),save_world).name = "SaveRegion"
	View.button(toolbar,tr("region.build_ui.button_4"),load_world).name = "LoadRegion"
	# W3.1: 「40 × 40 km ／ {地形}」 of the shown region.
	subtitle = View.label(RegionWorkspace.subtitle(), "MutedLabel")
	subtitle.name = "RegionSubtitle"
	toolbar.add_child(subtitle)
	modes = View.row(shell)
	modes.name = "MapModes"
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
	View.button(region_tools,tr("region.build_ui.button_5"),overview).name = "RegionOverview"
	View.button(region_tools,tr("region.build_ui.button_6"),focus_facility).name = "FocusSaltFacility"
	View.button(region_tools,tr("region.build_ui.button_7"),func():
		world.camera.pitch = deg_to_rad(88)
		world.camera.update_pose())
	quality_button = CheckButton.new()
	quality_button.name = "RegionLightweight"
	quality_button.text = tr("region.build_ui.quality_button_text")
	quality_button.set_pressed_no_signal(lightweight)
	quality_button.tooltip_text = tr("region.build_ui.quality_button_tooltip_text")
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
	surface.tooltip_text = tr("region.build_ui.surface_tooltip_text")
	map = Map.new()
	map.name = "RegionMap"
	map.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	canvas.add_child(map)
	map.point_selected.connect(select_position)
	map.set_data(RegionWorkspace.dto)
	# PH1d: the guidance card of the chosen great work, over the map's corner.
	var guide := GreatWorkCard.new()
	canvas.add_child(guide)
	guide.anchor_left = 1.0
	guide.anchor_right = 1.0
	guide.offset_left = -GreatWorkCard.WIDTH - 8.0
	guide.offset_right = -8.0
	guide.offset_top = 8.0
	guide.grow_horizontal = Control.GROW_DIRECTION_BEGIN
	var panel := View.panel(body,tr("region.build_ui.panel"),300)
	panel.get_parent().custom_minimum_size = Vector2(300,0)
	var scroll := View.scrollbox(panel)
	var rows := View.column(scroll)
	_rows = rows
	details = View.label("", "",true)
	survey_result = View.label("", "", true)
	survey_result.name = "RegionSurveyResult"
	rows.add_child(survey_result)
	rows.add_child(details)
	survey_button = View.button(rows,tr("region.build_ui.button_8") % 2,survey)
	survey_button.name = "RequestRegionSurvey"
	pending = View.label("", "WarningLabel",true)
	rows.add_child(pending)
	facility_button = View.button(rows,tr("region.build_ui.button_9"),open_facility)
	facility_button.name = "OpenSaltFacility"
	# MINE1b: the 「採掘所」 section of a found deposit.
	mine_rule = HSeparator.new()
	rows.add_child(mine_rule)
	works_rule = HSeparator.new()
	rows.add_child(works_rule)
	petroleum_rule = HSeparator.new()
	rows.add_child(petroleum_rule)
	# T1b: the 「交通」 section under 「地点と調査」.
	transport_rule = HSeparator.new()
	rows.add_child(transport_rule)
	transport = TransportPanel.new()
	transport.map = map
	rows.add_child(transport)
	rows.add_child(HSeparator.new())
	rows.add_child(View.label(tr("region.build_ui.label_2"), "SectionTitle"))
	legend = View.label("", "NoteLabel",true)
	legend.name = "RegionLegend"
	rows.add_child(legend)
	rows.add_child(HSeparator.new())
	inventory = Inventory.new()
	inventory.driven = true
	rows.add_child(inventory)
	rows.add_child(HSeparator.new())
	status = View.label(tr("region.build_ui.status"), "MutedLabel")
	status.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	shell.add_child(status)

## PERF4: add a lazily built section right under its rule, hidden until `refresh` shows it.
func _section_panel(panel: VBoxContainer, rule: HSeparator) -> VBoxContainer:
	panel.visible = false
	_rows.add_child(panel)
	_rows.move_child(panel, rule.get_index() + 1)
	return panel

func set_display(value: bool) -> void:
	show_map = value
	map.visible = value
	surface.visible = not value
	modes.visible = value
	region_tools.visible = not value
	viewport.render_target_update_mode = SubViewport.UPDATE_DISABLED if value else SubViewport.UPDATE_ALWAYS
	world.camera.input_enabled = false
	if not value and world.chunks.is_empty():
		world.build(_with_buildings(RegionWorkspace.dto),lightweight)
	nav_buttons[tr("region.build_ui.text")].disabled = not value
	nav_buttons[tr("region.build_ui.text_2")].disabled = value
	var bar := get_node_or_null("SandboxBar")
	if bar != null:
		bar.navigation_buttons["region"].set_pressed_no_signal(not value)
		bar.navigation_buttons["region_map"].set_pressed_no_signal(value)
		bar.current_screen = "region_map" if value else "region"
	# W3: 「CHEMIFACTA／地域（{地域名}）」「CHEMIFACTA／地図（{地域名}）」.
	var screen := tr("sandbox_bar.navigation.text_2") if value else tr("region.build_ui.label")
	title_label.text = tr("research_notebook.screen_title.separator") + (RegionWorkspace.screen_title(screen) if SandboxWorkspace.active else screen)
	refresh()

func set_mode(key: String) -> void:
	map.set_mode(key)
	for item in mode_buttons: mode_buttons[item].set_pressed_no_signal(key==item)
	refresh()

## MDL1: the mines and works of the region for the 3D view, under their own key:
## `mines` and `works` stay empty outside the 資源の調査 mode of the 2D map.
func _with_buildings(dto: Dictionary) -> Dictionary:
	var standing: Array = []
	if SandboxWorkspace.active:
		for list: String in ["mines", "works"]:
			var read: Dictionary = SandboxWorkspace.session.call(list + "_in", RegionWorkspace.session, RegionWorkspace.region)
			for item: Dictionary in read.get(list, []) if read.get("ok", false) else []:
				standing.append({"kind": "mine" if list == "mines" else str(item.kind), "x_m": float(item.x_m), "z_m": float(item.z_m)})
	dto["standing"] = standing
	return dto

func refresh() -> void:
	if map == null: return
	var dto: Dictionary = RegionWorkspace.dto
	if SandboxWorkspace.active: dto["regional_factories"] = SandboxWorkspace.regional_state().get("factories", [])
	# MINE1b: the mines' points (◇ with a green frame) in the 資源の調査 mode.
	dto["mines"] = []
	var mines_shown: bool = SandboxWorkspace.active and show_map and map.mode == "resources"
	# MET1d-1.1: the works' marks (△ 伐採所, □ 炭焼き窯, ◆ コークス炉) in the same mode.
	dto["works"] = []
	# PET1b: what is known of the region's oil, for its marks in the same mode.
	dto["oil"] = {}
	if mines_shown:
		var mines_read: Dictionary = SandboxWorkspace.session.call("mines_in", RegionWorkspace.session, RegionWorkspace.region)
		if mines_read.get("ok", false): dto["mines"] = mines_read.get("mines", [])
		var works_read: Dictionary = SandboxWorkspace.session.call("works_in", RegionWorkspace.session, RegionWorkspace.region)
		if works_read.get("ok", false): dto["works"] = works_read.get("works", [])
		var oil_read: Dictionary = SandboxWorkspace.session.call("petroleum_in", RegionWorkspace.session, RegionWorkspace.region)
		if oil_read.get("ok", false): dto["oil"] = oil_read
	if not world.chunks.is_empty(): world.update_public_state(_with_buildings(dto))
	day_label.text = tr("region.refresh.day_label_text") % int(dto.day)
	var sandbox := get_node_or_null("/root/SandboxWorkspace")
	day_label.visible = sandbox == null or not bool(sandbox.get("active"))
	map.set_data(dto)
	environment_tools.visible = show_map and map.mode == "environment"
	if map.mode == "environment":
		map.set_environment(SandboxWorkspace.environment_view(environment_mode) if SandboxWorkspace.active else {}, environment_mode)
	for key in environment_buttons: environment_buttons[key].set_pressed_no_signal(key == environment_mode)
	# ENV2S: the radon mode only where the environment has received radon (an old save has none).
	if environment_buttons.has("radon"): environment_buttons["radon"].visible = bool(map.environment_data.get("has_radon", false))
	map.select_position(RegionWorkspace.selected)
	details.text = map.location_text(RegionWorkspace.selected)
	survey_result.text = ""
	for report: Dictionary in map._reports_near(RegionWorkspace.selected):
		if not str(report.get("summary", "")).is_empty():
			# FIX13: what the field party saw around the sampling point.
			var said: PackedStringArray = [str(report.summary)]
			for sign_seen: Dictionary in report.get("signs", []):
				said.append(str(sign_seen.text))
			survey_result.text = "\n".join(said)
			break
	subtitle.text = RegionWorkspace.subtitle()
	legend.text = map.legend_text() if show_map else legend_text(dto)
	legend.theme_type_variation = "WarningLabel" if map.mode == "environment" else "NoteLabel"
	details.theme_type_variation = "WarningLabel" if map.mode == "environment" else ""
	inventory.visible = SandboxWorkspace.active
	if SandboxWorkspace.active: inventory.refresh()
	# PERF4: a section not yet built stays unbuilt while it is hidden.
	var mines_section: VBoxContainer = mine_panel if mines_shown else _mine_panel
	if mines_section != null: mines_section.visible = mines_shown
	mine_rule.visible = mines_shown
	if mines_shown: mines_section.refresh()
	var works_section: VBoxContainer = works_panel if mines_shown else _works_panel
	if works_section != null: works_section.visible = mines_shown
	works_rule.visible = mines_shown
	if mines_shown: works_section.refresh()
	var petroleum_section: VBoxContainer = petroleum_panel if mines_shown else _petroleum_panel
	if petroleum_section != null: petroleum_section.visible = mines_shown
	petroleum_rule.visible = mines_shown
	if mines_shown: petroleum_section.refresh()
	var transport_shown: bool = show_map and map.mode == "transport" and SandboxWorkspace.active
	transport.visible = transport_shown
	transport_rule.visible = transport_shown
	if transport_shown: transport.refresh()
	pending.text = ""
	for item in dto.pending_surveys:
		pending.text += tr("region.refresh.pending_text") % [item.id,int(item.due_day) + (1 if SandboxWorkspace.active else 0),int(item.due_day)-int(dto.day)]
	survey_button.disabled = dto.pending_surveys.size()>=16
	# W3: days to the result in the shown region (12 without a research station in the port).
	survey_button.text = tr("region.build_ui.button_8") % (int(RegionWorkspace.region_info().get("analysis_days", 2)) if SandboxWorkspace.active else 2)
	var p: Vector2 = dto.facility_marker
	# P4a: only regions with the clickable salt-lake facility show 「塩湖施設へ」.
	find_child("FocusSaltFacility",true,false).visible = p.is_finite()
	facility_button.visible = RegionWorkspace.selected.distance_to(p)<800
	for key in mode_buttons: mode_buttons[key].set_pressed_no_signal(map.mode==key)

## W3.1: the 3D view's legend lists only what the shown region has.
func legend_text(dto: Dictionary) -> String:
	var water: Dictionary = dto.get("water_body", {})
	var sea := bool(water.get("sea", false))
	var lines: Array[String] = [tr("region.legend.extent") % RegionWorkspace.extent_km()]
	if bool(water.get("salt_lake", false)):
		lines.append(tr("region.legend.salt_shore"))
	if sea:
		lines.append(tr("region.legend.sand_shore"))
	if not dto.get("rivers", []).is_empty() or (not sea and not dto.get("lakes", []).is_empty()):
		lines.append(tr("region.legend.water"))
	if sea:
		lines.append(tr("region.legend.sea"))
	if not dto.get("cities", []).is_empty():
		lines.append(tr("region.legend.city"))
	if not dto.get("intake", {}).is_empty():
		lines.append(tr("region_map.legend_text.town_intake"))
	var marker: Variant = dto.get("facility_marker", Vector2.INF)
	if marker is Vector2 and (marker as Vector2).is_finite():
		lines.append(tr("region.legend.facility"))
	if not (dto.get("forest", PackedByteArray()) as PackedByteArray).is_empty():
		lines.append(tr("region.legend.forest"))
	return "\n".join(lines) + "\n\n" + tr("region.legend.controls")

func set_environment_mode(key: String) -> void:
	if not ENVIRONMENT_MODES.has(key): return
	environment_mode = key
	refresh()

func select_position(position_m: Vector2) -> void:
	# T1b: while 「始点を選ぶ」/「終点を選ぶ」, a map click chooses that end.
	if show_map and map.mode == "transport" and transport.visible and transport.pick(position_m):
		return
	RegionWorkspace.selected = position_m.clamp(Vector2.ZERO,Vector2.ONE*float(RegionWorkspace.dto.extent_m))
	if SandboxWorkspace.active:
		for factory: Dictionary in SandboxWorkspace.regional_state().get("factories", []):
			if RegionWorkspace.selected.distance_to(Vector2(float(factory.x_m), float(factory.z_m))) < 500:
				inventory.selected_factory = int(factory.id)
	refresh()

func _result(result: Dictionary, message: String) -> void:
	status.text = message if result.get("ok",false) else str(result.get("error",{}).get("message",tr("region.result.text")))
	status.theme_type_variation = "MutedLabel" if result.get("ok",false) else "DangerLabel"
	if result.get("ok",false):
		if not world.chunks.is_empty(): world.update_public_state(RegionWorkspace.dto)
		refresh()

func survey() -> void:
	var at := RegionWorkspace.selected
	var result: Dictionary = RegionWorkspace.survey(at)
	# W3: without a research station the sample travels to the central laboratory.
	if result.get("ok", false) and int(result.get("analysis_days", 2)) > 2:
		_result(result, tr("region.survey.remote_text") % [at.x / 1000.0, at.y / 1000.0, int(result.due_day) + 1])
		return
	_result(result, tr("region.survey.text") % [at.x / 1000.0, at.y / 1000.0])

func advance(days: int) -> void:
	# UI3: the days are calculated off the main thread; the message follows
	# when they are done.
	if SandboxWorkspace.active and SandboxWorkspace.background_compute:
		var message := tr("region.advance.text") % days
		var requested: Dictionary = SandboxWorkspace.request_days(days, func(result: Dictionary) -> void:
			if is_inside_tree(): _result(RegionWorkspace.refresh_view() if result.get("ok", false) else result, message))
		if not requested.get("ok", false): _result(requested, message)
		return
	_result(RegionWorkspace.advance(days),tr("region.advance.text") % days)

func save_world() -> void:
	_result(RegionWorkspace.save_world(),(tr("region.save_world.text") % int(SandboxWorkspace.state().day)) if SandboxWorkspace.active else tr("region.save_world.text_2"))

func load_world() -> void:
	var result: Dictionary = RegionWorkspace.load_world()
	if result.get("ok",false) and not world.chunks.is_empty():
		world.build(_with_buildings(RegionWorkspace.dto),lightweight)
	_result(result,(tr("region.load_world.text") % int(SandboxWorkspace.state().day)) if SandboxWorkspace.active else tr("region.load_world.text_2"))

func _sandbox_changed() -> void:
	if SandboxWorkspace.active and is_inside_tree():
		if not world.chunks.is_empty(): world.update_public_state(RegionWorkspace.dto)
		refresh()
	elif is_inside_tree() and inventory != null:
		# PERF4: the panel no longer listens itself; it still clears when the sandbox ends.
		inventory.refresh()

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
	world.build(_with_buildings(RegionWorkspace.dto),enabled)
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
		# FIX14: a click on the intake's mark picks the intake itself.
		if world.intake_hit(event.position): point = world.data.intake.position
		if point.x>=0: select_position(point)
	world.camera.handle_event(event)
