extends PanelContainer
## PH3c/PH3f: the screen 「製法」 (docs/design/ph3-routes.md,
## ph3e-recipe-cards.md): the goods on the left, the routes of the chosen one in
## the middle. Each route is a recipe band a facility (materials → product, in
## a day's tonnes), where it suits and does not, the player's own records and,
## folded away, its story and sources. It unlocks nothing.

const View = preload("res://scripts/research_notebook.gd")
const Words = preload("res://scripts/great_works_text.gd")
const Texts = preload("res://scripts/routes_text.gd")
const InstrumentTheme = preload("res://themes/instrument.tres")
const Overlay = preload("res://scripts/overlay_panel.gd")
const LEFT := 240.0
const RECORD_KELVIN := 273.15
const INK := Color("E4EAF1")
const NOTE := Color("93A1B0")
const BAND := Color("D5DBE2")
const SLOT := Color("1E2630")
const EMPTY := Color("E6EAEE")
const EDGE := Color("B5BEC8")
const RAW_LINE := Color("5AA8E6")
const FUEL_LINE := Color("F0B44A")
const TARGET_LINE := Color("3BC4B0")
const BYPRODUCT_LINE := Color("93A1B0")
const ARROW := Color("6B7785")
const DAY := Color("3A4552")
const TAG := Color("F0B44A")
const TAG_TEXT := Color("1A2029")
const STATE_COLOURS := {"untried": Color("6B7785"), "bench": Color("5AA8E6"),
	"pilot": Color("3BC4B0"), "factory": Color("2E9E8C")}
const SLOT_SIZE := 72.0

## An experiment screen to open once the lab bench is up.
static var pending_experiment: Dictionary = {}

var item := ""
var data: Dictionary = {}
var _search: LineEdit
var _goods: VBoxContainer
var _routes: VBoxContainer
var _scroll: ScrollContainer
var _error: Label
## The routes whose 「くわしく」 is open.
var _opened: Dictionary = {}
var _bold: FontVariation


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
	var routes: Array = _entry(item).get("routes", [])
	if not routes.is_empty():
		var note := _label(_routes, tr("routes.recipe.note"), 12, NOTE)
		note.name = "RoutesRecipeNote"
	for route: Dictionary in routes:
		_render_route(route, _entry(item))


func _text(parent: Control, text: String, variation: String = "", size: int = 0) -> Label:
	var label := View.label(text, variation, true)
	label.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	if size > 0:
		label.add_theme_font_size_override("font_size", size)
	parent.add_child(label)
	return label


func _label(parent: Control, text: String, size: int, colour: Color) -> Label:
	var label := View.label(text)
	label.add_theme_font_size_override("font_size", size)
	label.add_theme_color_override("font_color", colour)
	parent.add_child(label)
	return label


func _render_route(route: Dictionary, entry: Dictionary) -> void:
	var key := str(route.key)
	var panel := PanelContainer.new()
	panel.name = "Route_" + key
	_routes.add_child(panel)
	var box := View.column(panel)
	box.add_theme_constant_override("separation", 8)
	var head := View.row(box)
	head.add_theme_constant_override("separation", 12)
	_label(head, Texts.route(key, "name"), 18, INK)
	if bool(route.chosen):
		var tag := _tag(head, tr("routes.recipe.active") + " ▶▶▶", TAG, 8)
		tag.name = "RouteActive_" + key
	var era := Texts.route(key, "era")
	if not era.is_empty():
		_label(head, era, 13, NOTE)
	var spacer := Control.new()
	spacer.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	head.add_child(spacer)
	if bool(route.available):
		_render_choice(head, route, entry)
	var bands := View.column(box)
	bands.name = "RouteBands_" + key
	bands.add_theme_constant_override("separation", 12)
	for index in (route.bands as Array).size():
		_render_band(bands, route, entry, index)
	_render_site(box, key, "good", "routes.site.good", TARGET_LINE)
	_render_site(box, key, "bad", "routes.site.bad", FUEL_LINE)
	if bool(route.available):
		_render_records(box, route)
	_render_details(box, route)


## 「▤ 段の名前　施設の名前」 and under it the band: inputs, a day, outputs and
## the state of the facility's steps.
func _render_band(parent: Control, route: Dictionary, entry: Dictionary, index: int) -> void:
	var key := str(route.key)
	var band: Dictionary = route.bands[index]
	var outer := View.column(parent)
	outer.add_theme_constant_override("separation", 4)
	var heading := View.row(outer)
	heading.add_theme_constant_override("separation", 8)
	var names := PackedStringArray()
	for step: Variant in band.steps:
		names.append(Texts.step(str(step), "name"))
	if names.is_empty():
		names.append(good_name(str(entry.item)))
	var title := _label(heading, "▤ " + tr("routes.recipe.join").join(names), 14, INK)
	title.name = "RouteBandName_%s_%d" % [key, index]
	if bool(route.available):
		var facility := _label(heading, Words.facility_name(str(band.kind)), 12, NOTE)
		facility.name = "RouteBandFacility_%s_%d" % [key, index]
	else:
		var none := _label(heading, tr("routes.screen.no_facility"), 12, FUEL_LINE)
		none.name = "RouteNoFacility_" + key

	# PH3g: one band for each raw material the facility takes, under the one
	# heading: the first is the build form's default one.
	var cards: Array = band.get("cards", [band.card])
	var stack := View.column(outer)
	stack.add_theme_constant_override("separation", 4)
	for alt in cards.size():
		_render_card(stack, route, band, cards[alt], index, alt)


## One band: inputs, a day, outputs and the state of the facility's steps.
## `alt` 0 is the default raw material; the names of the alternatives end in
## `_alt<n>`.
func _render_card(parent: Control, route: Dictionary, band: Dictionary, card: Dictionary, index: int, alt: int) -> void:
	var key := str(route.key)
	var suffix := "" if alt == 0 else "_alt%d" % alt
	var frame := PanelContainer.new()
	frame.name = "RouteBand_%s_%d%s" % [key, index, suffix]
	frame.custom_minimum_size.y = 88
	frame.add_theme_stylebox_override("panel", _box(BAND, 4, 8))
	parent.add_child(frame)
	var line := HBoxContainer.new()
	# Nine squares in and the padded two out must still fit at 1280 px.
	line.add_theme_constant_override("separation", 2)
	frame.add_child(line)
	var numbered := false
	var inputs: Array = []
	for part: String in ["inputs", "fuel"]:
		for entry_item: Dictionary in card[part]:
			inputs.append([entry_item, part])
	for slot in maxi(3, inputs.size()):
		if slot >= inputs.size():
			_empty_slot(line)
			continue
		var fuel: bool = inputs[slot][1] == "fuel"
		# PH3g (user, 2026-12-16): a fuel reads 燃料, not a name. Coke and charcoal stay
		# named: in a furnace they are also the reducing agent the route depends on.
		var reductant: bool = str(inputs[slot][0].key) in REDUCTANTS
		var fuel_name := tr("routes.recipe.fuel") if fuel and not reductant else ""
		_slot(line, inputs[slot][0], FUEL_LINE if fuel else RAW_LINE,
			tr("routes.recipe.fuel") if fuel else "", fuel_name)
		numbered = numbered or inputs[slot][0].amount != null

	var middle := VBoxContainer.new()
	middle.custom_minimum_size.x = 56
	middle.alignment = BoxContainer.ALIGNMENT_CENTER
	line.add_child(middle)
	_label(middle, "▶▶▶", 16, ARROW).horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	var day := _label(middle, "", 13, DAY)
	day.name = "RouteDay_%s_%d%s" % [key, index, suffix]
	day.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER

	var outputs: Array = []
	for part: String in ["targets", "byproducts"]:
		for entry_item: Dictionary in card[part]:
			outputs.append([entry_item, part])
	for slot in maxi(2, outputs.size()):
		if slot >= outputs.size():
			_empty_slot(line)
			continue
		var by: bool = outputs[slot][1] == "byproducts"
		_slot(line, outputs[slot][0], BYPRODUCT_LINE if by else TARGET_LINE,
			tr("routes.recipe.byproduct") if by else "")
		numbered = numbered or outputs[slot][0].amount != null
	day.text = tr("routes.recipe.day" if numbered else "routes.recipe.no_facility")

	_state_box(line, route, band, suffix)


func _box(colour: Color, radius: int, margin: int, edge: Color = Color.TRANSPARENT) -> StyleBoxFlat:
	var style := StyleBoxFlat.new()
	style.bg_color = colour
	style.set_corner_radius_all(radius)
	style.set_content_margin_all(margin)
	if edge.a > 0.0:
		style.border_color = edge
		style.set_border_width_all(1)
	return style


func _tag(parent: Control, text: String, colour: Color, radius: int) -> PanelContainer:
	var tag := PanelContainer.new()
	var style := _box(colour, radius, 2)
	style.content_margin_left = 8
	style.content_margin_right = 8
	tag.add_theme_stylebox_override("panel", style)
	tag.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	tag.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
	parent.add_child(tag)
	_label(tag, text, 12, TAG_TEXT)
	return tag


## A 72 px square: the item's name, its day's tonnes and its colour line.
const REDUCTANTS := ["coke", "charcoal"]


func _slot(parent: Control, entry_item: Dictionary, line: Color, role: String, called: String = "") -> void:
	var full := called if not called.is_empty() else good_name(str(entry_item.key))
	var slot := Panel.new()
	slot.name = "RouteSlot_" + str(entry_item.key)
	slot.custom_minimum_size = Vector2(SLOT_SIZE, SLOT_SIZE)
	slot.add_theme_stylebox_override("panel", _box(SLOT, 3, 0))
	slot.tooltip_text = full if role.is_empty() else "%s（%s）" % [full, role]
	if not called.is_empty():
		slot.tooltip_text = tr("routes.recipe.fuel_default") % good_name(str(entry_item.key))
	parent.add_child(slot)
	var short := full.get_slice("（", 0) if full.length() > 8 else full
	var name_label := _label(slot, short, 12, INK)
	name_label.name = "SlotName"
	name_label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	name_label.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	name_label.add_theme_constant_override("line_spacing", -2)
	name_label.max_lines_visible = 2
	name_label.set_anchors_and_offsets_preset(Control.PRESET_TOP_WIDE)
	name_label.offset_left = 0
	name_label.offset_right = 0
	name_label.offset_top = 3
	name_label.offset_bottom = 40
	if entry_item.amount != null:
		var number := HBoxContainer.new()
		number.alignment = BoxContainer.ALIGNMENT_CENTER
		number.add_theme_constant_override("separation", 2)
		number.mouse_filter = Control.MOUSE_FILTER_IGNORE
		slot.add_child(number)
		number.set_anchors_and_offsets_preset(Control.PRESET_BOTTOM_WIDE)
		number.offset_top = -27
		number.offset_bottom = -5
		var value := _label(number, str(entry_item.amount), 16, Color.WHITE)
		value.name = "SlotAmount"
		value.add_theme_font_override("font", _bold_font())
		var unit := _label(number, "t", 12, INK)
		unit.size_flags_vertical = Control.SIZE_SHRINK_END
	var mark := ColorRect.new()
	mark.color = line
	mark.mouse_filter = Control.MOUSE_FILTER_IGNORE
	slot.add_child(mark)
	mark.set_anchors_and_offsets_preset(Control.PRESET_BOTTOM_WIDE)
	mark.offset_top = -3


func _bold_font() -> FontVariation:
	if _bold == null:
		_bold = FontVariation.new()
		_bold.base_font = get_theme_default_font()
		_bold.variation_embolden = 0.8
	return _bold


## An unused square, with a line from the lower left to the upper right.
func _empty_slot(parent: Control) -> void:
	var slot := Panel.new()
	slot.custom_minimum_size = Vector2(SLOT_SIZE, SLOT_SIZE)
	slot.add_theme_stylebox_override("panel", _box(EMPTY, 3, 0, EDGE))
	parent.add_child(slot)
	slot.draw.connect(func():
		slot.draw_line(Vector2(1, slot.size.y - 1), Vector2(slot.size.x - 1, 1), EDGE, 1.0, true))


## At the pin's place: the state of the facility's least advanced step, which
## the box opens.
func _state_box(parent: Control, route: Dictionary, band: Dictionary, suffix: String = "") -> void:
	var style := _box(EMPTY, 3, 2, EDGE)
	if not bool(route.available):
		var none := PanelContainer.new()
		none.size_flags_horizontal = Control.SIZE_SHRINK_END | Control.SIZE_EXPAND
		none.custom_minimum_size = Vector2(64, SLOT_SIZE)
		none.add_theme_stylebox_override("panel", style)
		parent.add_child(none)
		var dash := _label(none, tr("routes.recipe.no_facility"), 12, STATE_COLOURS.untried)
		dash.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
		return
	var state := str(band.state)
	var step: Dictionary = {}
	for candidate: Dictionary in route.steps:
		if str(candidate.key) == str(band.step):
			step = candidate
	var button := View.button(parent, tr(Texts.STATES[state]), open_step.bind(step))
	button.name = "RouteStep_%s_%s%s" % [route.key, band.step, suffix]
	button.custom_minimum_size = Vector2(64, SLOT_SIZE)
	button.size_flags_horizontal = Control.SIZE_SHRINK_END | Control.SIZE_EXPAND
	button.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	button.add_theme_font_size_override("font_size", 12)
	for which in ["normal", "hover", "pressed"]:
		button.add_theme_stylebox_override(which, style)
	for which in ["font_color", "font_hover_color", "font_pressed_color", "font_focus_color"]:
		button.add_theme_color_override(which, STATE_COLOURS[state])


## 「向く」「向かない」: a tag and a line.
func _render_site(parent: Control, key: String, side: String, tag_key: String, colour: Color) -> void:
	var row := View.row(parent)
	row.add_theme_constant_override("separation", 8)
	var tag := _tag(row, tr(tag_key), colour, 4)
	tag.custom_minimum_size.x = 68
	(tag.get_child(0) as Label).horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	var text := _text(row, Texts.route(key, side + "_site"))
	text.name = "RouteSite_%s_%s" % [key, side]


## The table once something is recorded or running, else one line.
func _render_records(parent: Control, route: Dictionary) -> void:
	var recorded: bool = (route.rows as Array).any(func(row):
		return row.get("record") != null or bool(row.get("factory", false)))
	if not recorded:
		var empty := _text(parent, tr("routes.records.empty"), "MutedLabel")
		empty.name = "RouteNoRecord_" + str(route.key)
		return
	_render_table(parent, route)


## 「くわしく」, closed until pressed: the story, the reactions and the source.
func _render_details(parent: Control, route: Dictionary) -> void:
	var key := str(route.key)
	var shown := bool(_opened.get(key, false))
	var more := View.button(parent, "", func(): pass)
	more.name = "RouteMore_" + key
	more.flat = true
	more.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
	var details := View.column(parent)
	details.name = "RouteDetails_" + key
	var show := func(open_now: bool):
		details.visible = open_now
		more.text = ("▼ " if open_now else "▶ ") + tr("routes.more")
	show.call(shown)
	more.pressed.connect(func():
		_opened[key] = not details.visible
		show.call(_opened[key]))
	_text(details, Texts.route(key, "summary"))
	if not (route.reactions as Array).is_empty():
		var heading := _text(details, tr("routes.screen.reactions"), "MutedLabel")
		heading.name = "RouteReactions_" + key
	for reaction: Variant in route.reactions:
		_text(details, str(reaction), "MonoLabel")
	var source := Texts.route(key, "source")
	if not source.is_empty():
		var sources := _text(details, tr("routes.screen.source") % source, "MutedLabel", 11)
		sources.name = "RouteSource_" + key
		sources.autowrap_mode = TextServer.AUTOWRAP_ARBITRARY


func _render_table(parent: Control, route: Dictionary) -> void:
	var title := _text(parent, tr("routes.records.title"), "MutedLabel")
	title.name = "RouteRecordsTitle_" + str(route.key)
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
	button.size_flags_horizontal = Control.SIZE_SHRINK_END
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


## A band's state box: a working facility is shown on the map, else the step's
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
