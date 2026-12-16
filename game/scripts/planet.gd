extends Control
## Planet screen (W2): the planet map, the selected region's panel and the
## freight in transit. Every value comes from the native planet DTO; every
## sentence is a catalog text (docs/design/phase3-planet.md).
const View = preload("res://scripts/research_notebook.gd")
const Bar = preload("res://scripts/sandbox_bar.gd")
const MapView = preload("res://scripts/planet_map.gd")
const RegionMap = preload("res://scripts/region_map.gd")
const WorksPanel = preload("res://scripts/works_panel.gd")
const Overlay = preload("res://scripts/tutorial_overlay.gd")
const GreatWorks = preload("res://scripts/great_works_text.gd")
## LOG1: the 「定期便」 step of the great work card to point at here: the card
## sets it before this screen is up.
static var pending_send: Dictionary = {}
## How long the green frame stays round 「別の地域へ送る」.
const FRAME_SECONDS := 12.0
## The amounts the 定期便 fields start from, kg [暫定].
const STANDING_DEFAULT_KG := {"daily": 100.0, "above": 0.0}
var _frame: Control
var _frame_left := 0.0
## The step pointed at: its destination and good open chosen in the dialog.
var _suggested: Dictionary = {}
const BG := Color("11151B")
const RAISED := Color("222A35")
const BORDER := Color("2E3A48")
const MUTED := Color("93A1B0")
const ACCENT := Color("3BC4B0")
const WARNING := Color("F0B44A")
static var STAGES: Dictionary:
	get:
		return {"rumor": [str(TranslationServer.translate("planet.stage.rumor")), MUTED],
			"surveyed": [str(TranslationServer.translate("planet.stage.surveyed")), WARNING],
			"established": [str(TranslationServer.translate("planet.stage.established")), ACCENT]}
static var CLIMATES: Dictionary:
	get:
		return {"semi_arid": str(TranslationServer.translate("planet.climate.semi_arid")),
			"arid": str(TranslationServer.translate("planet.climate.arid")),
			"dry_subhumid": str(TranslationServer.translate("planet.climate.dry_subhumid")),
			"humid": str(TranslationServer.translate("planet.climate.humid"))}
static var RESOURCES: Dictionary:
	get:
		return {
			"lake_brine": str(TranslationServer.translate("planet.resource.lake_brine")),
			"seawater": str(TranslationServer.translate("planet.resource.seawater")),
			"limestone": str(TranslationServer.translate("planet.resource.limestone")),
			"coal": str(TranslationServer.translate("planet.resource.coal")),
			"native_sulfur": str(TranslationServer.translate("planet.resource.native_sulfur")),
			"hematite": str(TranslationServer.translate("planet.resource.hematite")),
			"pyrite": str(TranslationServer.translate("planet.resource.pyrite")),
			"hot_spring_water": str(TranslationServer.translate("planet.resource.hot_spring_water")),
			"pumice": str(TranslationServer.translate("planet.resource.pumice")),
			"clay": str(TranslationServer.translate("planet.resource.clay")),
			"river_sand": str(TranslationServer.translate("planet.resource.river_sand")),
			"nitratine": str(TranslationServer.translate("planet.resource.nitratine")),
			"borax": str(TranslationServer.translate("planet.resource.borax")),
			"copper_ore": str(TranslationServer.translate("planet.resource.copper_ore")),
			"lead_ore": str(TranslationServer.translate("planet.resource.lead_ore")),
			"uranium_ore": str(TranslationServer.translate("planet.resource.uranium_ore")),
			"thorium_ore": str(TranslationServer.translate("planet.resource.thorium_ore")),
			"manganese_ore": str(TranslationServer.translate("planet.resource.manganese_ore")),
			"nickel_ore": str(TranslationServer.translate("planet.resource.nickel_ore")),
			"aluminium_ore": str(TranslationServer.translate("planet.resource.aluminium_ore")),
			"zinc_ore": str(TranslationServer.translate("planet.resource.zinc_ore")),
			"tin_ore": str(TranslationServer.translate("planet.resource.tin_ore")),
			"mercury_ore": str(TranslationServer.translate("planet.resource.mercury_ore")),
			"silver_ore": str(TranslationServer.translate("planet.resource.silver_ore")),
			"feldspar_ore": str(TranslationServer.translate("planet.resource.feldspar_ore"))}
static var BASES: Dictionary:
	get:
		return {"research_station": [str(TranslationServer.translate("planet.base.research_station")), str(TranslationServer.translate("planet.base.research_station_note"))],
			"pilot_base": [str(TranslationServer.translate("planet.base.pilot_base")), str(TranslationServer.translate("planet.base.pilot_base_note"))],
			"factory_site": [str(TranslationServer.translate("planet.base.factory_site")), str(TranslationServer.translate("planet.base.factory_site_note"))]}
## Text keys of the planet data's region and city names (data/planet/planet.toml).
const NAME_KEYS := ["planet.region.salt_basin", "planet.region.coastal_port", "planet.region.coal_iron_hills",
	"planet.region.volcanic_field", "planet.region.alluvial_plain", "planet.region.arid_plateau",
	"planet.city.salt_basin", "planet.city.coastal_port", "planet.city.coal_iron_hills",
	"planet.city.volcanic_field", "planet.city.alluvial_plain", "planet.city.arid_plateau"]

var state: Dictionary = {}
var selected := 0
var base_choice := "research_station"
var map: Control
var panel: VBoxContainer
var status: Label
var notices: Label
var transit_rows: VBoxContainer
var dialog: ConfirmationDialog
var _ship: Dictionary = {}


func _ready() -> void:
	# PERF4b: the parts are added while the screen is hidden (docs/perf/PERF4.md 6).
	View.build_hidden(self, _build_screen)


func _build_screen() -> void:
	var margin := MarginContainer.new()
	margin.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	for edge in ["left", "top", "right", "bottom"]:
		margin.add_theme_constant_override("margin_" + edge, 12)
	add_child(margin)
	View.add_sandbox_bar(self, "planet", margin)
	var shell := View.column(margin)
	shell.add_theme_constant_override("separation", 8)
	View.screen_title(shell, tr("planet.screen.title"))
	var body := View.row(shell)
	body.size_flags_vertical = Control.SIZE_EXPAND_FILL
	body.add_theme_constant_override("separation", 16)
	var left := View.column(body)
	left.size_flags_stretch_ratio = 7.0
	left.add_theme_constant_override("separation", 8)
	map = MapView.new()
	map.name = "PlanetMap"
	map.size_flags_vertical = Control.SIZE_EXPAND_FILL
	map.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	map.region_selected.connect(select_region)
	left.add_child(map)
	_build_overlays()
	_build_transit(left)
	var side := PanelContainer.new()
	side.name = "RegionPanel"
	side.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	side.size_flags_stretch_ratio = 3.0
	body.add_child(side)
	var scroll := View.scrollbox(side)
	panel = View.column(scroll)
	panel.name = "RegionPanelContent"
	panel.add_theme_constant_override("separation", 8)
	var source := Bar.workspace(self)
	if source != null and source.has_signal("changed"):
		source.connect("changed", refresh)
	refresh()
	if not pending_send.is_empty():
		show_pending_send.call_deferred()


func _build_overlays() -> void:
	var note := View.label(tr("planet.map.note"), "WarningLabel")
	note.name = "PlanetMapNote"
	note.position = Vector2(12, 8)
	note.mouse_filter = Control.MOUSE_FILTER_IGNORE
	map.add_child(note)
	var legend := PanelContainer.new()
	legend.name = "PlanetLegend"
	legend.mouse_filter = Control.MOUSE_FILTER_IGNORE
	var style := StyleBoxFlat.new()
	style.bg_color = Color("1A2029")
	style.border_color = BORDER
	style.set_border_width_all(1)
	style.set_corner_radius_all(4)
	style.set_content_margin_all(8)
	legend.add_theme_stylebox_override("panel", style)
	map.add_child(legend)
	legend.set_anchors_and_offsets_preset(Control.PRESET_BOTTOM_LEFT)
	legend.grow_vertical = Control.GROW_DIRECTION_BEGIN
	legend.position += Vector2(12, -12)
	var items := VBoxContainer.new()
	items.add_theme_constant_override("separation", 2)
	items.mouse_filter = Control.MOUSE_FILTER_IGNORE
	legend.add_child(items)
	items.add_child(_small(tr("planet.legend.title"), Color("E4EAF1")))
	for entry: Array in [["planet.legend.rumor", MUTED], ["planet.legend.surveyed", WARNING], ["planet.legend.established", ACCENT],
			["planet.legend.road", MUTED], ["planet.legend.sea", MapView.SEA_ROUTE], ["planet.legend.shipment", ACCENT], ["planet.legend.expedition", WARNING]]:
		items.add_child(_small(tr(entry[0]), entry[1]))


func _small(text: String, color: Color) -> Label:
	var label := View.label(text)
	label.add_theme_font_size_override("font_size", 12)
	label.add_theme_color_override("font_color", color)
	label.mouse_filter = Control.MOUSE_FILTER_IGNORE
	return label


const TRANSIT_COLUMNS := [["planet.field.cargo", 120], ["planet.field.amount", 120], ["planet.field.departure", 120],
	["planet.field.destination", 120], ["planet.field.mode", 72], ["planet.field.arrival", 0]]

func _build_transit(parent: Node) -> void:
	var table := PanelContainer.new()
	table.name = "TransitTable"
	table.custom_minimum_size.y = 120
	parent.add_child(table)
	var content := View.column(table)
	content.add_theme_constant_override("separation", 0)
	var heading := View.row(content)
	heading.custom_minimum_size.y = 24
	_cells(heading, TRANSIT_COLUMNS.map(func(c): return tr(c[0])), "MutedLabel")
	var scroll := View.scrollbox(content)
	scroll.custom_minimum_size.y = 84
	transit_rows = View.column(scroll)
	transit_rows.name = "TransitRows"
	transit_rows.add_theme_constant_override("separation", 0)


func _cells(parent: HBoxContainer, texts: Array, variation: String = "") -> void:
	parent.add_theme_constant_override("separation", 12)
	for index in range(texts.size()):
		var cell := View.label(str(texts[index]), variation)
		cell.custom_minimum_size.x = TRANSIT_COLUMNS[index][1]
		cell.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
		cell.clip_text = true
		if TRANSIT_COLUMNS[index][1] == 0:
			cell.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		parent.add_child(cell)


func refresh() -> void:
	var workspace := Bar.workspace(self)
	if workspace == null or not workspace.has_method("planet_state"):
		return
	var response: Dictionary = workspace.call("planet_state")
	if not response.get("ok", false):
		status_text(str(response.get("error", {}).get("message", "")), true)
		return
	state = response
	map.set_data(state, selected)
	_render_transit()
	_render_panel()


func region(number: int) -> Dictionary:
	for item: Dictionary in state.get("regions", []):
		if int(item.region) == number:
			return item
	return {}


func region_name(number: int) -> String:
	var item := region(number)
	return tr(str(item.get("name_key", ""))) if not item.is_empty() else ""


func select_region(number: int) -> void:
	selected = number
	_ship = {}
	base_choice = "research_station"
	if status != null:
		status.text = ""
	map.set_data(state, selected)
	_render_panel()


func _render_transit() -> void:
	# PERF4b: rebuilt while these boxes are hidden (docs/perf/PERF4.md 6).
	View.build_hidden([transit_rows], _render_transit_rows)


func _render_transit_rows() -> void:
	View.clear(transit_rows)
	var shipments: Array = state.get("shipments", [])
	if shipments.is_empty():
		var empty := View.label(tr("planet.table.empty"), "MutedLabel")
		empty.name = "TransitEmpty"
		transit_rows.add_child(empty)
		return
	for index in range(shipments.size()):
		var shipment: Dictionary = shipments[index]
		var row := PanelContainer.new()
		row.name = "TransitRow%d" % index
		row.theme_type_variation = "DataRow" if index % 2 == 0 else "DataRowAlt"
		row.custom_minimum_size.y = 28
		transit_rows.add_child(row)
		var line := View.row(row)
		_cells(line, [str(shipment.cargo_label), tr("planet.kg") % MapView.kg_text(float(shipment.kg)),
			region_name(int(shipment.from)), region_name(int(shipment.to)), str(shipment.kind_label),
			tr("planet.day") % int(shipment.arrival_day)])


func _render_panel() -> void:
	# PERF4b: rebuilt while these boxes are hidden (docs/perf/PERF4.md 6).
	View.build_hidden([panel], _render_panel_rows)


func _render_panel_rows() -> void:
	var keep := status.text if status != null else ""
	var keep_danger := status != null and status.theme_type_variation == "DangerLabel"
	View.clear(panel)
	var item := region(selected)
	if item.is_empty():
		panel.add_child(View.label(tr("planet.panel.none"), "MutedLabel", true))
		_render_footer(keep, keep_danger)
		return
	var title := View.label(tr(str(item.name_key)), "PanelTitle")
	title.name = "RegionName"
	panel.add_child(title)
	panel.add_child(View.label(tr("planet.map.city") % [tr(str(item.city_name_key)), int(item.population_ten_thousands)], "MutedLabel"))
	panel.add_child(_badge(str(item.stage)))
	match str(item.stage):
		"rumor": _render_rumor(item)
		"surveyed": _render_surveyed(item)
		_: _render_established(item)
	_render_footer(keep, keep_danger)


func _render_footer(text: String, danger: bool) -> void:
	status = View.label(text, "DangerLabel" if danger else "NoteLabel", true)
	status.name = "PlanetStatus"
	panel.add_child(status)
	notices = View.label("\n".join(notice_lines(true)), "NoteLabel", true)
	notices.name = "PlanetNotices"
	panel.add_child(notices)


func _badge(stage: String) -> Control:
	var entry: Array = STAGES.get(stage, STAGES.rumor)
	var badge := PanelContainer.new()
	badge.name = "StageBadge"
	badge.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
	var style := StyleBoxFlat.new()
	style.bg_color = RAISED
	style.border_color = entry[1]
	style.set_border_width_all(1)
	style.set_corner_radius_all(4)
	style.content_margin_left = 8
	style.content_margin_right = 8
	style.content_margin_top = 2
	style.content_margin_bottom = 2
	badge.add_theme_stylebox_override("panel", style)
	var label := View.label(entry[0])
	label.add_theme_color_override("font_color", entry[1])
	label.add_theme_font_size_override("font_size", 12)
	badge.add_child(label)
	return badge


func _render_rumor(item: Dictionary) -> void:
	panel.add_child(View.label(tr("planet.panel.rumor_note"), "", true))
	if item.get("expedition") is Dictionary:
		var pending := View.label(tr("planet.panel.expedition_pending") % int(item.expedition.arrival_day), "WarningLabel", true)
		pending.name = "ExpeditionPending"
		panel.add_child(pending)
		return
	if item.has("expedition_refusal") and item.get("expedition_phase") != null:
		var closed := View.label(tr("great_work.refusal.region_locked") % int(item.expedition_phase), "MutedLabel", true)
		closed.name = "ExpeditionRefusal"
		panel.add_child(closed)
	var quote: Variant = item.get("expedition_quote")
	if quote is Dictionary:
		var button := View.button(panel, tr("planet.panel.send_expedition") % [Bar.grouped(str(int(quote.cost))), int(quote.days)], send_expedition.bind(int(item.region)))
		button.name = "SendExpedition"
		button.theme_type_variation = "AccentButton"


func report_rows(item: Dictionary) -> Array:
	var report: Dictionary = item.report
	return [[tr("planet.panel.climate"), climate_name(str(report.climate))],
		[tr("planet.panel.geology"), geology_text(report.geology)],
		[tr("planet.panel.resources"), resource_text(report.resources)]]


func _render_report(item: Dictionary) -> void:
	if not item.get("report") is Dictionary:
		return
	var heading := View.label(tr("planet.panel.report_title") % int(item.report.day), "SectionTitle")
	heading.name = "ReportTitle"
	panel.add_child(heading)
	var grid := GridContainer.new()
	grid.name = "ReportRows"
	grid.columns = 2
	grid.add_theme_constant_override("h_separation", 12)
	grid.add_theme_constant_override("v_separation", 4)
	panel.add_child(grid)
	for row: Array in report_rows(item):
		grid.add_child(View.label(row[0], "MutedLabel"))
		grid.add_child(View.label(row[1], "", true))


func _render_surveyed(item: Dictionary) -> void:
	_render_report(item)
	var group := ButtonGroup.new()
	var cards := View.column(panel)
	cards.name = "BaseCards"
	cards.add_theme_constant_override("separation", 4)
	for quote: Dictionary in item.get("base_quotes", []):
		var kind := str(quote.kind)
		var card := Button.new()
		card.name = "BaseCard_" + kind
		card.toggle_mode = true
		card.button_group = group
		card.button_pressed = kind == base_choice
		card.custom_minimum_size.y = 72
		card.pressed.connect(func(): base_choice = kind)
		cards.add_child(card)
		var lines := VBoxContainer.new()
		lines.mouse_filter = Control.MOUSE_FILTER_IGNORE
		lines.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
		lines.offset_left = 10
		lines.offset_right = -10
		lines.offset_top = 6
		lines.offset_bottom = -6
		lines.add_theme_constant_override("separation", 0)
		card.add_child(lines)
		var entry: Array = BASES.get(kind, [kind, ""])
		var header := HBoxContainer.new()
		header.mouse_filter = Control.MOUSE_FILTER_IGNORE
		lines.add_child(header)
		var name := View.label(entry[0])
		name.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		name.mouse_filter = Control.MOUSE_FILTER_IGNORE
		header.add_child(name)
		var cost := View.label(Bar.money(int(quote.cost)), "MonoLabel")
		cost.mouse_filter = Control.MOUSE_FILTER_IGNORE
		header.add_child(cost)
		var note := View.label(entry[1], "NoteLabel", true)
		note.mouse_filter = Control.MOUSE_FILTER_IGNORE
		lines.add_child(note)
	var button := View.button(panel, tr("planet.panel.establish"), establish.bind(int(item.region)))
	button.name = "EstablishBase"
	button.theme_type_variation = "AccentButton"


func _render_established(item: Dictionary) -> void:
	panel.add_child(View.label(tr("planet.panel.bases"), "SectionTitle"))
	var bases := View.column(panel)
	bases.name = "BaseList"
	if bool(item.get("home", false)):
		bases.add_child(View.label(tr("planet.base.central")))
	for base: Dictionary in item.get("bases", []):
		var line := View.row(bases)
		var name := View.label(BASES.get(str(base.kind), [str(base.kind)])[0])
		name.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		line.add_child(name)
		line.add_child(View.label(tr("planet.day") % int(base.day), "MonoLabel"))
	panel.add_child(View.label(tr("planet.panel.warehouse"), "SectionTitle"))
	var rows := View.column(panel)
	rows.name = "WarehouseRows"
	if item.get("warehouse", []).is_empty():
		rows.add_child(View.label(tr("planet.panel.warehouse_empty"), "MutedLabel"))
	for lot: Dictionary in item.get("warehouse", []):
		var line := View.row(rows)
		var label := View.label(str(lot.label))
		label.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		line.add_child(label)
		line.add_child(View.label(tr("planet.kg") % MapView.kg_text(float(lot.kg)), "MonoLabel"))
	var actions := View.column(panel)
	actions.add_theme_constant_override("separation", 4)
	View.button(actions, tr("planet.panel.view_region"), view_region.bind(int(item.region))).name = "ViewRegion"
	View.button(actions, tr("planet.ship.title"), open_send_dialog.bind(int(item.region))).name = "OpenSendDialog"
	_render_standing(int(item.region))


## LOG1: the standing shipments that leave this region.
func _render_standing(from: int) -> void:
	panel.add_child(View.label(tr("planet.standing.heading"), "SectionTitle"))
	var rows := View.column(panel)
	rows.name = "StandingRows"
	var list: Array = state.get("standing", []).filter(func(s): return int(s.from) == from)
	if list.is_empty():
		var empty := RichTextLabel.new()
		empty.name = "StandingEmpty"
		empty.bbcode_enabled = true
		empty.fit_content = true
		empty.scroll_active = false
		empty.autowrap_mode = TextServer.AUTOWRAP_ARBITRARY
		empty.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		empty.text = tr("planet.standing.empty")
		rows.add_child(empty)
		return
	for item: Dictionary in list:
		var box := View.column(rows)
		box.name = "Standing%d" % int(item.id)
		var line := View.label(tr("planet.standing.row") % [str(item.cargo_label), region_name(int(item.to)),
			standing_rule_text(str(item.rule), float(item.kg), str(item.get("work", ""))), standing_state_text(item)], "", true)
		line.name = "StandingText"
		box.add_child(line)
		var actions := View.row(box)
		var paused := bool(item.paused)
		View.button(actions, tr("planet.standing.resume" if paused else "planet.standing.stop"),
			set_standing_paused.bind(int(item.id), not paused)).name = "StandingToggle"
		View.button(actions, tr("planet.standing.remove"), remove_standing.bind(int(item.id))).name = "StandingRemove"


static func standing_rule_text(rule: String, kg: float, work: String = "") -> String:
	if rule == "great_work":
		return str(TranslationServer.translate("planet.standing.rule_great_work")) % GreatWorks.work_name(work)
	var key := "planet.standing.rule_daily" if rule == "daily" else "planet.standing.rule_above"
	return str(TranslationServer.translate(key)) % (str(TranslationServer.translate("planet.kg")) % MapView.kg_text(kg))


static func standing_state_text(item: Dictionary) -> String:
	var key := "planet.standing.running"
	if bool(item.get("paused", false)):
		key = "planet.standing.stopped"
	elif str(item.get("blocked", "")) == "no_road":
		key = "planet.standing.no_road"
	elif str(item.get("blocked", "")) == "capacity":
		key = "planet.standing.capacity"
	return str(TranslationServer.translate(key))


func set_standing_paused(id: int, paused: bool) -> Dictionary:
	var response: Dictionary = Bar.invoke(self, "set_standing_paused", [id, paused])
	_result(response)
	return response


func remove_standing(id: int) -> Dictionary:
	var response: Dictionary = Bar.invoke(self, "remove_standing_shipment", [id])
	_result(response)
	return response


## The great work card's [地図で示す]: the region the goods are in, with
## 「別の地域へ送る」 framed.
func show_pending_send() -> void:
	_suggested = pending_send
	pending_send = {}
	if _suggested.is_empty():
		return
	select_region(int(_suggested.region))
	if _frame == null:
		var layer := CanvasLayer.new()
		layer.layer = 41
		add_child(layer)
		_frame = Overlay.Frame.new()
		_frame.name = "StandingGuideFrame"
		_frame.visible = false
		layer.add_child(_frame)
	_frame_left = FRAME_SECONDS


func _process(delta: float) -> void:
	if _frame == null:
		return
	_frame_left -= delta
	var target := panel.find_child("OpenSendDialog", true, false) as Control
	_frame.visible = _frame_left > 0.0 and target != null and target.is_visible_in_tree()
	if not _frame.visible:
		return
	var rect := target.get_global_rect().grow(3.0)
	if _frame.position != rect.position or _frame.size != rect.size:
		_frame.position = rect.position
		_frame.size = rect.size
		_frame.queue_redraw()


static func climate_name(code: String) -> String:
	return str(CLIMATES.get(code, code))


static func geology_text(rows: Array) -> String:
	var parts: Array = []
	for row: Dictionary in rows:
		var code := str(row.code)
		var name := str(RegionMap.GEOLOGY[code][0]) if RegionMap.GEOLOGY.has(code) else code
		parts.append("%s %d%%" % [name, int(row.percent)])
	return str(TranslationServer.translate("planet.list_separator")).join(parts)


static func resource_text(codes: Array) -> String:
	var names: Array = []
	for code: Variant in codes:
		names.append(str(RESOURCES.get(str(code), str(code))))
	return str(TranslationServer.translate("planet.list_separator")).join(names)


## 「{地域名}の踏査：…」 from report codes (the planet panel and the
## research notebook's field records, W3).
static func report_sentence(name_key: String, report: Dictionary) -> String:
	var sentence := str(TranslationServer.translate("planet.notice.surveyed")) % [str(TranslationServer.translate(name_key)), climate_name(str(report.climate)), geology_text(report.geology), resource_text(report.resources)]
	# PET1b: outcrops or seeps seen on the way (nothing is said of what lies below).
	if bool(report.get("oil_signs", false)):
		sentence += "\n" + str(TranslationServer.translate("pet.report.signs"))
	return sentence


## Planet events of the day (arrivals, expedition reports) as sentences.
func notice_lines(today_only: bool = false) -> Array:
	var lines: Array = []
	for notice: Dictionary in state.get("notices", []):
		if today_only and int(notice.get("day", 0)) != int(state.get("today", 0)):
			continue
		if notice.kind == "arrived":
			lines.append(tr("planet.notice.arrived") % [region_name(int(notice.from)), str(notice.cargo_label), MapView.kg_text(float(notice.kg))])
		elif notice.kind == "camp_moved":
			lines.append(WorksPanel.camp_moved_text(float(notice.distance_m), int(notice.days)))
		elif notice.kind == "surveyed":
			lines.append(survey_sentence(region(int(notice.region))))
		elif notice.kind == "standing_unpaid":
			lines.append(tr("planet.notice.standing_unpaid") % str(notice.cargo_label))
		elif notice.kind == "standing_met":
			lines.append(tr("planet.notice.standing_met") % [GreatWorks.work_name(str(notice.work)), str(notice.cargo_label)])
		elif notice.kind in ["soap_feed_short", "fertilizer_feed_short", "rubber_feed_short"]:
			lines.append(tr("works.feed.notice_short") % [str(notice.cargo_label), ("%.2f" % (float(notice.bought_kg) / 1000.0)).trim_suffix("0").trim_suffix(".")])
		elif notice.kind in ["soap_feed_no_funds", "fertilizer_feed_no_funds", "rubber_feed_no_funds"]:
			lines.append(tr("factory_operation.reason.purchase_funds") % [str(notice.cargo_label), region_name(int(notice.region))])
		elif notice.kind == "incident":
			const CAUSE_KEYS := {
				"equipment_failure": "incident.cause.equipment_failure",
				"external_fire": "incident.cause.external_fire",
				"transport_accident": "incident.cause.transport_accident",
			}
			var reg := region_name(int(notice.region))
			var cause := tr(str(CAUSE_KEYS.get(str(notice.get("cause", "equipment_failure")), "incident.cause.equipment_failure")))
			var head := ""
			var fkind := str(notice.get("facility_kind", ""))
			if fkind == "magazine":
				head = tr("planet.notice.incident_magazine") % [int(notice.get("day", 0)), reg, cause, MapView.kg_text(float(notice.get("lost_kg", 0.0)))]
			elif fkind == "refinery":
				head = tr("planet.notice.incident_refinery") % [int(notice.get("day", 0)), reg, cause]
			elif fkind == "distillery":
				head = tr("planet.notice.incident_distillery") % [int(notice.get("day", 0)), reg, cause]
			elif fkind == "cs2_works":
				head = tr("planet.notice.incident_cs2_works") % [int(notice.get("day", 0)), reg, cause]
			elif fkind == "radioactive_spill":
				head = tr("planet.notice.incident_radioactive_spill") % [int(notice.get("day", 0)), reg, cause]
			elif fkind == "radioactive_dust":
				head = tr("planet.notice.incident_radioactive_dust") % [int(notice.get("day", 0)), reg, cause]
			elif fkind == "chlorosilane_leak":
				head = tr("planet.notice.incident_chlorosilane_leak") % [int(notice.get("day", 0)), reg, cause]
			elif fkind == "fluoride_leak":
				head = tr("planet.notice.incident_fluoride_leak") % [int(notice.get("day", 0)), reg, cause]
			else:
				head = tr("planet.notice.incident_mine") % [int(notice.get("day", 0)), reg, cause]
			var parts: Array[String] = [head]
			var nearby := int(notice.get("nearby_damaged", 0))
			if nearby > 0:
				parts.append(tr("planet.notice.incident_nearby") % nearby)
			var comp := int(notice.get("city_compensation_silver", 0))
			if comp > 0:
				parts.append(tr("planet.notice.incident_compensation") % Bar.grouped(str(comp)))
			lines.append(" ".join(parts))
	return lines


func survey_sentence(item: Dictionary) -> String:
	if not item.get("report") is Dictionary:
		return ""
	return report_sentence(str(item.name_key), item.report)


func status_text(text: String, danger: bool = false) -> void:
	if status == null:
		return
	status.text = text
	status.theme_type_variation = "DangerLabel" if danger else "NoteLabel"


func _result(response: Dictionary) -> bool:
	if response.get("ok", false):
		return true
	status_text(str(response.get("error", {}).get("message", "")), true)
	return false


func send_expedition(number: int) -> Dictionary:
	var response: Dictionary = Bar.invoke(self, "send_expedition", [number])
	if _result(response):
		status_text(tr("planet.panel.expedition_pending") % int(response.arrival_day))
	return response


func establish(number: int) -> Dictionary:
	var kind := base_choice
	var response: Dictionary = Bar.invoke(self, "establish_base", [number, kind])
	if _result(response):
		status_text(tr("planet.notice.established") % [region_name(number), BASES[kind][0], int(response.day)])
	return response


func view_region(number: int) -> Dictionary:
	var item := region(number)
	if not bool(item.get("can_view", false)):
		status_text(tr("planet.panel.cannot_open"), true)
		return {"ok": false}
	# W3: the regional screens show this region from now on.
	var shown: Dictionary = RegionWorkspace.set_region(number)
	if not shown.get("ok", false):
		status_text(str(shown.get("error", {}).get("message", tr("planet.panel.cannot_open"))), true)
		return shown
	get_tree().change_scene_to_file("res://scenes/region.tscn")
	return {"ok": true}


## 別の地域へ送る: destination, then mode, then cargo (the source warehouse
## only), then amount; the quote below updates with every change.
func open_send_dialog(from: int) -> ConfirmationDialog:
	if dialog != null:
		dialog.queue_free()
	var destinations: Array = []
	for item: Dictionary in state.get("regions", []):
		if str(item.stage) == "established" and int(item.region) != from:
			destinations.append(int(item.region))
	var sources: Array = region(from).get("sources", []).duplicate(true)
	# PET1d-2: a well's crude tank is named as the refinery's source is.
	for source: Dictionary in sources:
		if source.has("tank_x_m"):
			source["label"] = tr("works.refinery.source_tank") % WorksPanel.place_text(float(source.tank_x_m), float(source.tank_z_m))
	dialog = ConfirmationDialog.new()
	dialog.name = "SendDialog"
	dialog.title = tr("planet.ship.title")
	dialog.get_ok_button().text = tr("planet.ship.send")
	dialog.get_cancel_button().text = tr("planet.ship.cancel")
	View.style_dialog(dialog, theme)
	var form := VBoxContainer.new()
	form.add_theme_constant_override("separation", 8)
	dialog.add_child(form)
	var grid := GridContainer.new()
	grid.columns = 2
	grid.add_theme_constant_override("h_separation", 12)
	grid.add_theme_constant_override("v_separation", 8)
	form.add_child(grid)
	var destination := _field(grid, tr("planet.field.destination"), OptionButton.new()) as OptionButton
	destination.name = "ShipDestination"
	for number: int in destinations:
		destination.add_item(region_name(number), number)
	var mode := _field(grid, tr("planet.field.mode"), OptionButton.new()) as OptionButton
	mode.name = "ShipMode"
	for code: String in ["road", "sea"]:
		mode.add_item(_route_label(code))
		mode.set_item_metadata(mode.item_count - 1, code)
	var cargo := _field(grid, tr("planet.field.cargo"), OptionButton.new()) as OptionButton
	cargo.name = "ShipCargo"
	var labels := {}
	for source: Dictionary in sources:
		labels[str(source.label)] = int(labels.get(str(source.label), 0)) + 1
	for source: Dictionary in sources:
		var text := str(source.label)
		if int(labels[text]) > 1 and source.get("factory") != null:
			text += tr("planet.ship.factory_suffix") % int(source.factory)
		# MET1d-3.1 (design 「MET1d-3 の文言とデザイン」5): a lot by its place.
		elif int(labels[text]) > 1 and source.has("x_m"):
			text = tr("works.lot_place") % [text, "%.2f" % (float(source.x_m) / 1000.0), "%.2f" % (float(source.z_m) / 1000.0)]
		cargo.add_item(text)
		cargo.set_item_metadata(cargo.item_count - 1, source)
	var amount := SpinBox.new()
	amount.name = "ShipAmount"
	amount.min_value = 0.001
	amount.max_value = 1e12
	amount.step = 0.001
	amount.allow_greater = true
	amount.suffix = "kg"
	amount.custom_minimum_size.x = 200
	_field(grid, tr("planet.field.amount"), amount)
	var quote := View.label("", "", true)
	quote.name = "ShipQuote"
	quote.custom_minimum_size.x = 420
	form.add_child(quote)
	# LOG1: 定期便 (the good and the destination chosen above).
	form.add_child(HSeparator.new())
	form.add_child(View.label(tr("planet.standing.heading"), "SectionTitle"))
	var rule := OptionButton.new()
	rule.name = "StandingRule"
	for code: String in ["daily", "above"]:
		rule.add_item(standing_rule_text(code, STANDING_DEFAULT_KG[code]))
		rule.set_item_metadata(rule.item_count - 1, code)
	form.add_child(rule)
	var standing_grid := GridContainer.new()
	standing_grid.columns = 2
	standing_grid.add_theme_constant_override("h_separation", 12)
	form.add_child(standing_grid)
	var standing_amount := SpinBox.new()
	standing_amount.name = "StandingAmount"
	standing_amount.min_value = 0.0
	standing_amount.max_value = 1e12
	standing_amount.step = 0.001
	standing_amount.allow_greater = true
	standing_amount.suffix = "kg"
	standing_amount.custom_minimum_size.x = 200
	standing_amount.value = STANDING_DEFAULT_KG.daily
	_field(standing_grid, tr("planet.field.amount"), standing_amount)
	var standing_make := dialog.add_button(tr("planet.standing.make"), false, "standing")
	standing_make.name = "StandingMake"
	standing_make.disabled = destinations.is_empty() or sources.is_empty()
	var amounts := STANDING_DEFAULT_KG.duplicate()
	standing_amount.value_changed.connect(func(value):
		var code := str(rule.get_item_metadata(rule.selected))
		if code == "great_work":
			return
		amounts[code] = value
		rule.set_item_text(rule.selected, standing_rule_text(code, value)))
	rule.item_selected.connect(func(index):
		var code := str(rule.get_item_metadata(index))
		standing_amount.editable = code != "great_work"
		if code != "great_work":
			standing_amount.set_value_no_signal(amounts[code]))
	dialog.custom_action.connect(func(action):
		if action == "standing":
			make_standing())
	if destinations.is_empty() or sources.is_empty():
		quote.text = tr("planet.ship.no_destination") if destinations.is_empty() else tr("planet.panel.warehouse_empty")
		quote.theme_type_variation = "DangerLabel"
	_ship = {"from": from, "destination": destination, "mode": mode, "cargo": cargo, "amount": amount, "quote": quote,
		"rule": rule, "standing_amount": standing_amount}
	if not _suggested.is_empty() and int(_suggested.region) == from:
		_choose_suggested()
	_offer_great_work_rule()
	# The card's standing shipment for a good of the work: that rule first.
	if not _suggested.is_empty() and int(_suggested.region) == from and _suggested.get("need") == null:
		_choose_rule("great_work")
	_frame_left = 0.0
	cargo.item_selected.connect(func(_index): _fill_amount(); update_quote(); _offer_great_work_rule())
	destination.item_selected.connect(func(_index): update_quote(); _offer_great_work_rule())
	mode.item_selected.connect(func(_index): update_quote())
	amount.value_changed.connect(func(_value): update_quote())
	_fill_amount()
	update_quote()
	dialog.confirmed.connect(send_shipment)
	dialog.canceled.connect(func(): _ship = {})
	add_child(dialog)
	dialog.popup_centered(Vector2i(560, 460))
	return dialog


## The destination and the good of the step the card pointed at.
func _choose_suggested() -> void:
	var destination: OptionButton = _ship.destination
	var cargo: OptionButton = _ship.cargo
	var wanted: Variant = _suggested.get("need")
	var code := str(_suggested.item) if wanted == null else str(wanted)
	var to := destination.get_item_index(int(_suggested.to))
	if to >= 0:
		destination.select(to)
	for index in range(cargo.item_count):
		if str(cargo.get_item_metadata(index).cargo) == code:
			cargo.select(index)
			break


## LOG1b: 「大事業「%s」に要る分だけ送る」 is a choice while the destination
## and the good are those of the chosen great work.
func _offer_great_work_rule() -> void:
	var rule: OptionButton = _ship.rule
	var work: Variant = state.get("great_work")
	var offered := false
	if work != null and _ship.destination.selected >= 0 and _ship.cargo.selected >= 0:
		var cargo := str(_ship.cargo.get_item_metadata(_ship.cargo.selected).cargo)
		offered = _ship.destination.get_item_id(_ship.destination.selected) == int(work.region) and work.goods.has(cargo)
	var at := -1
	for index in range(rule.item_count):
		if str(rule.get_item_metadata(index)) == "great_work":
			at = index
	if offered and at < 0:
		rule.add_item(standing_rule_text("great_work", 0.0, str(work.work)))
		rule.set_item_metadata(rule.item_count - 1, "great_work")
	elif not offered and at >= 0:
		if rule.selected == at:
			_choose_rule("daily")
		rule.remove_item(at)


func _choose_rule(code: String) -> void:
	var rule: OptionButton = _ship.rule
	for index in range(rule.item_count):
		if str(rule.get_item_metadata(index)) == code:
			rule.select(index)
			rule.item_selected.emit(index)


## 「定期便にする」
func make_standing() -> Dictionary:
	var request := ship_request()
	if request.is_empty():
		return {"ok": false}
	var rule: OptionButton = _ship.rule
	var response: Dictionary = Bar.invoke(self, "add_standing_shipment", [request.from, request.to, request.mode, request.source,
		str(rule.get_item_metadata(rule.selected)), float(_ship.standing_amount.value)])
	if response.get("ok", false):
		_ship = {}
		dialog.hide()
	else:
		var label: Label = _ship.quote
		label.text = str(response.get("error", {}).get("message", ""))
		label.theme_type_variation = "DangerLabel"
	return response


func _route_label(code: String) -> String:
	for route: Dictionary in state.get("routes", []):
		if route.kind == code:
			return str(route.label)
	return code


func _field(grid: GridContainer, title: String, control: Control) -> Control:
	grid.add_child(View.label(title, "MutedLabel"))
	control.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	grid.add_child(control)
	return control


func _fill_amount() -> void:
	var cargo: OptionButton = _ship.cargo
	if cargo.selected < 0:
		return
	var source: Dictionary = cargo.get_item_metadata(cargo.selected)
	_ship.amount.set_value_no_signal(snappedf(float(source.kg), 0.001))


## Current dialog request, or {} when it cannot be sent.
func ship_request() -> Dictionary:
	if _ship.is_empty() or _ship.destination.selected < 0 or _ship.cargo.selected < 0:
		return {}
	var source: Dictionary = _ship.cargo.get_item_metadata(_ship.cargo.selected)
	return {"from": int(_ship.from), "to": _ship.destination.get_item_id(_ship.destination.selected),
		"mode": str(_ship.mode.get_item_metadata(_ship.mode.selected)), "source": str(source.source),
		"kg": float(_ship.amount.value)}


func update_quote() -> Dictionary:
	var request := ship_request()
	if request.is_empty():
		dialog.get_ok_button().disabled = true
		return {"ok": false}
	var response: Dictionary = Bar.invoke(self, "quote_shipment", [request.from, request.to, request.mode, request.source, request.kg])
	var label: Label = _ship.quote
	if response.get("ok", false):
		label.text = tr("planet.ship.quote") % [int(response.days), Bar.grouped(str(int(response.cost)))]
		label.theme_type_variation = ""
	else:
		label.text = str(response.get("error", {}).get("message", ""))
		label.theme_type_variation = "DangerLabel"
	dialog.get_ok_button().disabled = not response.get("ok", false)
	return response


func send_shipment() -> Dictionary:
	var request := ship_request()
	if request.is_empty():
		return {"ok": false}
	var response: Dictionary = Bar.invoke(self, "send_shipment", [request.from, request.to, request.mode, request.source, request.kg])
	_ship = {}
	if _result(response):
		status_text(tr("planet.notice.sent") % [str(response.cargo_label), MapView.kg_text(float(response.kg)), region_name(int(response.to)), int(response.arrival_day)])
	return response
