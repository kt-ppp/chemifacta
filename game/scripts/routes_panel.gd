extends PanelContainer
## PH3c: the screen 「製法」 (docs/design/ph3-routes.md): the goods on the
## left, the routes of the chosen one in the middle. Each route has its path of
## steps, what it is good and bad at, and the table of conditions and results
## filled from the player's own records. It unlocks nothing.

const View = preload("res://scripts/research_notebook.gd")
const Words = preload("res://scripts/great_works_text.gd")
const Texts = preload("res://scripts/routes_text.gd")
const InstrumentTheme = preload("res://themes/instrument.tres")
const Overlay = preload("res://scripts/overlay_panel.gd")
const TEAL := Color("3BC4B0")
const MUTED := Color("4A5566")
const CHIP := Color("1A2029")
const ON_TEAL := Color("0E1216")
const LEFT := 240.0
const RECORD_KELVIN := 273.15

## An experiment screen to open once the lab bench is up.
static var pending_experiment: Dictionary = {}

var item := ""
var data: Dictionary = {}
var _search: LineEdit
var _goods: VBoxContainer
var _routes: VBoxContainer
var _scroll: ScrollContainer
var _error: Label


static func open(parent: Node, item_code: String = "") -> Control:
	var panel := new()
	panel.theme = InstrumentTheme
	panel.name = "RoutesPanel"
	panel.item = item_code
	Overlay.mount(parent, panel)
	return panel


func _ready() -> void:
	var shell := View.column(self)
	shell.add_theme_constant_override("separation", 8)
	var header := View.row(shell)
	header.add_child(View.label(tr("routes.screen.title"), "PanelTitle"))
	var spacer := Control.new()
	spacer.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	header.add_child(spacer)
	var close := View.button(header, tr("recovery_panel.ready.button"), _close)
	close.name = "CloseRoutesPanel"
	_error = View.label("", "WarningLabel", true)
	_error.name = "RoutesError"
	_error.visible = false
	shell.add_child(_error)
	var body := View.row(shell)
	body.size_flags_vertical = Control.SIZE_EXPAND_FILL
	body.add_theme_constant_override("separation", 12)
	var left := PanelContainer.new()
	left.custom_minimum_size.x = LEFT
	body.add_child(left)
	var left_box := View.column(left)
	_search = LineEdit.new()
	_search.name = "RoutesSearch"
	_search.text_changed.connect(func(_text: String): _render_goods())
	left_box.add_child(_search)
	var goods_scroll := View.scrollbox(left_box)
	_goods = View.column(goods_scroll)
	_goods.name = "RoutesGoods"
	_scroll = View.scrollbox(body)
	_scroll.name = "RoutesScroll"
	_scroll.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_routes = View.column(_scroll)
	_routes.name = "RoutesCards"
	_routes.add_theme_constant_override("separation", 12)
	var note := View.label(tr("routes.screen.note"), "MutedLabel", true)
	note.name = "RoutesNote"
	shell.add_child(note)
	var source := get_node_or_null("/root/SandboxWorkspace")
	if source != null:
		source.changed.connect(refresh)
	refresh()


func _close() -> void:
	get_parent().queue_free()


func _read() -> Dictionary:
	var source := get_node_or_null("/root/SandboxWorkspace")
	var regions := get_node_or_null("/root/RegionWorkspace")
	if source == null or regions == null or not bool(source.get("active")) or source.get("session") == null:
		return {}
	var research := get_node_or_null("/root/NotebookWorkspace")
	research.ensure_sessions()
	var response: Dictionary = source.session.call("great_work_routes", regions.session, research.notebook)
	return response if response.get("ok", false) else {}


func refresh() -> void:
	if not is_inside_tree() or is_queued_for_deletion():
		return
	data = _read()
	if _entry(item).is_empty() and not data.get("goods", []).is_empty():
		item = str(data.goods[0].item)
	_render_goods()
	_render_routes()


func _entry(code: String) -> Dictionary:
	for entry: Dictionary in data.get("goods", []):
		if str(entry.item) == code:
			return entry
	return {}


static func good_name(code: String) -> String:
	return Words.item_name(code) if Words.ITEMS.has(code) else Texts.material(code)


func show_good(code: String) -> void:
	item = code
	_scroll.scroll_vertical = 0
	_render_goods()
	_render_routes()


func _render_goods() -> void:
	View.clear(_goods)
	var wanted := _search.text.strip_edges()
	for great: bool in [true, false]:
		var rows: Array = data.get("goods", []).filter(func(entry):
			return bool(entry.great_work) == great and (wanted.is_empty() or good_name(str(entry.item)).contains(wanted)))
		if rows.is_empty():
			continue
		_goods.add_child(View.label(tr("routes.screen.group_great" if great else "routes.screen.group_other"), "MutedLabel"))
		for entry: Dictionary in rows:
			var code := str(entry.item)
			var button := View.button(_goods, good_name(code), show_good.bind(code))
			button.name = "RoutesGood_" + code
			button.alignment = HORIZONTAL_ALIGNMENT_LEFT
			button.toggle_mode = true
			button.set_pressed_no_signal(code == item)


func _render_routes() -> void:
	View.clear(_routes)
	var entry := _entry(item)
	for route: Dictionary in entry.get("routes", []):
		_render_route(route, entry)


func _text(parent: Control, text: String, variation: String = "", size: int = 0) -> Label:
	var label := View.label(text, variation, true)
	label.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	if size > 0:
		label.add_theme_font_size_override("font_size", size)
	parent.add_child(label)
	return label


func _list(parent: Control, heading: String, lines: String) -> void:
	if lines.is_empty():
		return
	_text(parent, heading, "MutedLabel")
	for line: String in lines.split("\n"):
		_text(parent, tr("routes.screen.bullet") % line)


func _render_route(route: Dictionary, entry: Dictionary) -> void:
	var key := str(route.key)
	var panel := PanelContainer.new()
	panel.name = "Route_" + key
	_routes.add_child(panel)
	var box := View.column(panel)
	var head := View.row(box)
	head.add_theme_constant_override("separation", 12)
	var title := View.label(Texts.route(key, "name"))
	title.add_theme_font_size_override("font_size", 18)
	head.add_child(title)
	head.add_child(View.label(Texts.route(key, "era"), "MutedLabel"))
	_text(box, Texts.route(key, "summary"))
	if bool(route.available):
		_render_path(box, route, entry)
	else:
		var none := _text(box, tr("routes.screen.no_facility"), "WarningLabel")
		none.name = "RouteNoFacility_" + key
	if not (route.reactions as Array).is_empty():
		var heading := _text(box, tr("routes.screen.reactions"), "MutedLabel")
		heading.name = "RouteReactions_" + key
	for reaction: Variant in route.reactions:
		_text(box, str(reaction), "MonoLabel")
	_list(box, tr("routes.screen.pros"), Texts.route(key, "pros"))
	_list(box, tr("routes.screen.cons"), Texts.route(key, "cons"))
	_text(box, tr("routes.screen.needs"), "MutedLabel")
	_text(box, Texts.route(key, "needs"))
	if bool(route.available):
		_render_table(box, route)
		_render_choice(box, route, entry)
	var source := Texts.route(key, "source")
	if not source.is_empty():
		var sources := _text(box, tr("routes.screen.source") % source, "MutedLabel", 11)
		sources.name = "RouteSource_" + key
		sources.autowrap_mode = TextServer.AUTOWRAP_ARBITRARY


## 原料 → 工程 → 製品. The raw materials are what no step of the route makes.
func _render_path(parent: Control, route: Dictionary, entry: Dictionary) -> void:
	var made: Array = []
	for step: Dictionary in route.steps:
		made.append_array(step.outputs)
	var raw: Array = []
	for step: Dictionary in route.steps:
		for input: Variant in step.inputs:
			if not input in made and not input in raw:
				raw.append(input)
	var flow := HFlowContainer.new()
	flow.name = "RoutePath_" + str(route.key)
	flow.add_theme_constant_override("h_separation", 8)
	parent.add_child(flow)
	flow.add_child(View.label(Texts.materials(raw), "MutedLabel"))
	for step: Dictionary in route.steps:
		flow.add_child(View.label("→", "MutedLabel"))
		_chip(flow, str(route.key), step)
	flow.add_child(View.label("→", "MutedLabel"))
	flow.add_child(View.label(good_name(str(entry.item))))


func _chip(parent: Control, route: String, step: Dictionary) -> void:
	var state := str(step.state)
	var name_text := Texts.step(str(step.key), "name")
	if state == "pilot":
		name_text += " ✓"
	var button := View.button(parent, name_text + "\n" + tr(Texts.STATES[state]), open_step.bind(step))
	button.name = "RouteStep_%s_%s" % [route, step.key]
	button.add_theme_font_size_override("font_size", 12)
	var style := StyleBoxFlat.new()
	style.bg_color = TEAL if state == "factory" else CHIP
	style.border_color = MUTED if state == "untried" else TEAL
	style.set_border_width_all(1)
	style.set_corner_radius_all(4)
	style.content_margin_left = 10
	style.content_margin_right = 10
	style.content_margin_top = 4
	style.content_margin_bottom = 4
	for which in ["normal", "hover", "pressed"]:
		button.add_theme_stylebox_override(which, style)
	if state == "factory":
		for which in ["font_color", "font_hover_color", "font_pressed_color", "font_focus_color"]:
			button.add_theme_color_override(which, ON_TEAL)


func _render_table(parent: Control, route: Dictionary) -> void:
	_text(parent, tr("routes.table.title"), "MutedLabel")
	var grid := GridContainer.new()
	grid.name = "RouteTable_" + str(route.key)
	grid.columns = 6
	grid.add_theme_constant_override("h_separation", 18)
	parent.add_child(grid)
	for heading: String in ["", tr("routes.table.temperature"), tr("routes.table.ratio"),
			tr("routes.table.yield"), tr("routes.table.purity"), ""]:
		grid.add_child(View.label(heading, "MutedLabel"))
	for row: Dictionary in route.rows:
		var factory := bool(row.get("factory", false))
		var step := str(row.step)
		grid.add_child(View.label(tr("routes.table.factory") if factory else Texts.step(step, "name"),
			"MutedLabel" if factory else ""))
		var cells := [_temperature(row), _ratio(step, row), _yield(row), _percent(row.get("purity"))]
		for index in cells.size():
			var cell := View.label(cells[index], "MonoLabel")
			cell.name = "RouteCell_%s_%s_%d%s" % [route.key, step, index, "_factory" if factory else ""]
			grid.add_child(cell)
		if row.get("record") == null:
			grid.add_child(Control.new())
			continue
		var id := int(row.record)
		var link := View.button(grid, tr("routes.table.record") % id, open_record.bind(id))
		link.name = "RouteRecord_%s_%s" % [route.key, step]
		link.flat = true


func _temperature(row: Dictionary) -> String:
	if row.get("temperature_k") == null:
		return tr("routes.table.unknown")
	return "%d ℃" % roundi(float(row.temperature_k) - RECORD_KELVIN)


## 「0.9 : 1」, with what the two amounts are under it.
func _ratio(step: String, row: Dictionary) -> String:
	if row.get("ratio") == null:
		return tr("routes.table.unknown")
	return "%s : 1\n%s" % [Words.number(float(row.ratio)), Texts.step(step, "ratio")]


func _yield(row: Dictionary) -> String:
	if row.get("yield_fraction") != null:
		return _percent(row.yield_fraction)
	if row.get("yield_per_kg") != null:
		return tr("routes.table.per_kg") % Words.number(float(row.yield_per_kg))
	return tr("routes.table.unknown")


func _percent(value: Variant) -> String:
	if value == null:
		return tr("routes.table.unknown")
	return "%.1f %%" % (float(value) * 100.0)


func _render_choice(parent: Control, route: Dictionary, entry: Dictionary) -> void:
	if entry.get("work") == null:
		return
	var chosen := bool(route.chosen)
	var button := View.button(parent, tr("routes.screen.selected" if chosen else "routes.screen.select"),
		select.bind(str(entry.work), str(entry.item), str(route.key)))
	button.name = "RouteSelect_" + str(route.key)
	button.disabled = chosen
	button.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
	if not chosen:
		button.theme_type_variation = "AccentButton"


## 「この製法で進める」.
func select(work: String, code: String, route: String) -> void:
	var source := get_node_or_null("/root/SandboxWorkspace")
	var response: Dictionary = source.session.call("select_great_work_route", RegionWorkspace.session, work, code, route)
	_error.visible = not response.get("ok", false)
	if _error.visible:
		_error.text = Words.error_text(response)
		return
	source.changed.emit()


func open_record(id: int) -> void:
	var research := get_node_or_null("/root/NotebookWorkspace")
	research.focus_record = id
	var scene := get_tree().current_scene
	if scene != null and scene.scene_file_path.ends_with("research_notebook.tscn"):
		research.focus_record = 0
		scene.call("select_record", id)
		_close()
		return
	get_tree().change_scene_to_file("res://scenes/research_notebook.tscn")


## A step's chip: a working facility is shown on the map, else the step's
## experiment screen, else where its facility is or would be.
func open_step(step: Dictionary) -> void:
	if str(step.state) != "factory" and step.get("screen") != null:
		_open_experiment(str(step.screen), "" if step.get("tab") == null else str(step.tab))
		return
	var facility: Variant = step.get("facility")
	if facility is Dictionary:
		_show_on_map(facility)
		return
	get_tree().change_scene_to_file("res://scenes/location_study.tscn")


func _show_on_map(facility: Dictionary) -> void:
	var regions := get_node_or_null("/root/RegionWorkspace")
	if int(facility.region) != int(regions.region):
		var shown: Dictionary = regions.set_region(int(facility.region))
		if not shown.get("ok", false):
			return
	load("res://scripts/great_work_card.gd").point_later({"code": "producing", "region": facility.region,
		"facility": facility.code, "x_m": facility.x_m, "z_m": facility.z_m})
	get_tree().change_scene_to_file("res://scenes/region_map.tscn")


func _open_experiment(screen: String, tab: String) -> void:
	pending_experiment = {"screen": screen, "tab": tab}
	var scene := get_tree().current_scene
	if scene != null and scene.scene_file_path.ends_with("lab_bench.tscn"):
		_close()
		open_pending.call_deferred(scene)
		return
	get_tree().change_scene_to_file("res://scenes/lab_bench.tscn")


## Open the experiment screen asked for, over the lab bench `bench`.
static func open_pending(bench: Node) -> void:
	var wanted := pending_experiment
	pending_experiment = {}
	if wanted.is_empty() or not is_instance_valid(bench):
		return
	var script := str(Texts.SCREENS.get(str(wanted.screen), ["", ""])[1])
	if script.is_empty():
		return
	var panel: Control = load(script).open(bench, "lab")
	var tab := str(wanted.tab)
	if tab.is_empty() or panel == null:
		return
	if panel.has_method("select_tab"):
		panel.call("select_tab", tab)
		return
	var button := panel.find_child("CeramicsTab" + tab.capitalize(), true, false) as BaseButton
	if button != null:
		button.pressed.emit()
