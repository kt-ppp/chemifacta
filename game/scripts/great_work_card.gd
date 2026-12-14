extends PanelContainer
## PH1d: the guidance card of the chosen great work
## (docs/design/ph1d-screens.md 3). It stands at the top of the right column of
## the region screens and of 「大事業」; [地図で示す] frames the next thing to do
## with the tutorial's green frame.

const View = preload("res://scripts/research_notebook.gd")
const Bar = preload("res://scripts/sandbox_bar.gd")
const Words = preload("res://scripts/great_works_text.gd")
const Routes = preload("res://scripts/routes_panel.gd")
const Texts = preload("res://scripts/routes_text.gd")
const Overlay = preload("res://scripts/tutorial_overlay.gd")
const PlanetScreen = preload("res://scripts/planet.gd")
const InstrumentTheme = preload("res://themes/instrument.tres")
const TEAL := Color("3BC4B0")
const GREEN := Color("7CDB5A")
const WIDTH := 340.0
## A frame goes away by itself after this long.
const FRAME_SECONDS := 12.0
## The works a build step preselects on the map (the others have their own
## screen or panel).
const FORM_KINDS := ["logging_camp", "charcoal_kiln", "lime_kiln", "starch_sugar_works", "glue_works", "preserving_works"]
## The factories whose site is chosen in the location comparison.
const COMPARED_SITES := ["saltworks", "soda_works", "sulfuric_works"]
## PH3c: steps done on a screen, not at a place: no [地図で示す].
const NO_PLACE := ["experiment", "pilot"]

static var folded := false
## A step to point at once the region screen is up.
static var pending_step: Dictionary = {}

## Hidden while nothing is chosen (「大事業」 has the cards to choose from).
var only_chosen := false
var data: Dictionary = {}
var _title: Label
var _fold: Button
var _body: VBoxContainer
var _deliver: Button
var _show: Button
var _error: Label
var _frame_layer: CanvasLayer
var _frame: Control
var _frame_control: Control
var _frame_point: Variant = null
var _frame_left := 0.0
var _time := 0.0
var _refresh_queued := false


func _ready() -> void:
	name = "GreatWorkCard"
	custom_minimum_size.x = WIDTH
	var shell := View.column(self)
	var head := View.row(shell)
	_title = View.label("", "SectionTitle", true)
	_title.name = "GreatWorkCardTitle"
	head.add_child(_title)
	_fold = View.button(head, "▾", _toggle)
	_fold.name = "GreatWorkCardFold"
	_fold.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
	_body = View.column(shell)
	_body.name = "GreatWorkCardBody"
	_frame_layer = CanvasLayer.new()
	_frame_layer.layer = 41
	add_child(_frame_layer)
	_frame = Overlay.Frame.new()
	_frame.name = "GreatWorkFrame"
	_frame.visible = false
	_frame_layer.add_child(_frame)
	var source := get_node_or_null("/root/SandboxWorkspace")
	if source != null:
		source.changed.connect(queue_refresh)
	refresh()
	if not pending_step.is_empty():
		var step := pending_step
		pending_step = {}
		# After the screen has laid itself out and chosen its mode.
		_point_on_region.call_deferred(step)


static func read(context: Node) -> Dictionary:
	var source := context.get_node_or_null("/root/SandboxWorkspace")
	var regions := context.get_node_or_null("/root/RegionWorkspace")
	if source == null or regions == null or not bool(source.get("active")) or source.get("session") == null:
		return {}
	var response: Dictionary = source.session.call("great_works", regions.session, notebook(context))
	return response if response.get("ok", false) else {}


## PH3c: the research notebook (null without one), which says what was tried.
static func notebook(context: Node) -> RefCounted:
	var research := context.get_node_or_null("/root/NotebookWorkspace")
	if research == null:
		return null
	research.ensure_sessions()
	return research.notebook


## Point at `step` once the region map is up.
static func point_later(step: Dictionary) -> void:
	pending_step = step


## The chosen great work's row of `read`, {} while none is (or it is complete).
static func chosen(read_data: Dictionary) -> Dictionary:
	for work: Dictionary in read_data.get("works", []):
		if bool(work.selected) and work.completed_day == null:
			return work
	return {}


## One good: its name, the bar, 「6.2 / 12 t」 and the quality condition
## (`below`: the condition on a line of its own).
static func goods_row(parent: Node, good: Dictionary, below: bool = false) -> void:
	var box := View.column(parent)
	box.add_theme_constant_override("separation", 0)
	var line := View.row(box)
	line.add_theme_constant_override("separation", 8)
	var title := View.label(Words.item_name(str(good.item)))
	title.custom_minimum_size.x = 92
	title.add_theme_font_size_override("font_size", 13)
	line.add_child(title)
	var required := float(good.required_kg)
	var delivered := float(good.delivered_kg)
	var bar := ProgressBar.new()
	bar.show_percentage = false
	bar.max_value = required
	bar.step = 0.0
	bar.value = delivered
	bar.custom_minimum_size = Vector2(60, 8)
	bar.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	bar.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	var track := StyleBoxFlat.new()
	track.bg_color = Color("1A2029")
	track.border_color = Color("2E3A48")
	track.set_border_width_all(1)
	var fill := StyleBoxFlat.new()
	fill.bg_color = GREEN if delivered >= required - 0.001 else TEAL
	bar.add_theme_stylebox_override("background", track)
	bar.add_theme_stylebox_override("fill", fill)
	line.add_child(bar)
	var amount := View.label(Words.progress_text(delivered, required), "MonoLabel")
	amount.name = "GreatWorkAmount_" + str(good.item)
	amount.add_theme_font_size_override("font_size", 12)
	line.add_child(amount)
	var condition := Words.quality_condition(str(good.item), good.get("min_fraction"))
	if condition.is_empty():
		return
	var note := View.label(condition, "MutedLabel")
	note.add_theme_font_size_override("font_size", 11)
	if below:
		box.add_child(note)
	else:
		line.add_child(note)


func queue_refresh() -> void:
	if not _refresh_queued:
		_refresh_queued = true
		refresh.call_deferred()


func refresh() -> void:
	_refresh_queued = false
	if not is_inside_tree():
		return
	data = read(self)
	var work := chosen(data)
	visible = not data.is_empty() and not (only_chosen and work.is_empty())
	View.clear(_body)
	_deliver = null
	_show = null
	_error = null
	if not visible:
		return
	if work.is_empty():
		_title.text = tr("great_work.nav")
		_body.add_child(View.label(tr("great_work.guide.none"), "MutedLabel", true))
		var choose := View.button(_body, tr("great_work.guide.choose"), open_list)
		choose.name = "GreatWorkChoose"
		choose.theme_type_variation = "AccentButton"
	else:
		_build_chosen(work)
	_apply_fold()
	reset_size.call_deferred()


func _build_chosen(work: Dictionary) -> void:
	_title.text = tr("great_work.guide.heading") % Words.work_name(str(work.key))
	var guidance: Dictionary = data.guidance if data.get("guidance") is Dictionary else {}
	var made := {}
	for entry: Dictionary in guidance.get("goods", []):
		made[str(entry.item)] = entry
	for good: Dictionary in work.goods:
		goods_row(_body, good, true)
		if float(good.delivered_kg) < float(good.required_kg) - 0.001 and made.has(str(good.item)):
			var rate := View.label(Words.rate_text(made[str(good.item)]), "MutedLabel", true)
			rate.name = "GreatWorkRate_" + str(good.item)
			rate.add_theme_font_size_override("font_size", 11)
			_body.add_child(rate)
	var daily := CheckBox.new()
	daily.name = "GreatWorkDaily"
	daily.text = tr("great_work.guide.daily")
	daily.set_pressed_no_signal(bool(data.get("daily", false)))
	daily.toggled.connect(set_daily)
	_body.add_child(daily)
	_deliver = View.button(_body, tr("great_work.guide.deliver"), deliver)
	_deliver.name = "GreatWorkDeliver"
	_deliver.theme_type_variation = "AccentButton"
	if guidance.get("step") is Dictionary:
		_body.add_child(HSeparator.new())
		_body.add_child(View.label(tr("great_work.guide.next"), "MutedLabel"))
		var line := View.row(_body)
		var mark := View.label("▶")
		mark.add_theme_color_override("font_color", TEAL)
		mark.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
		line.add_child(mark)
		var text := RichTextLabel.new()
		text.name = "GreatWorkNext"
		text.bbcode_enabled = true
		text.fit_content = true
		text.scroll_active = false
		text.autowrap_mode = TextServer.AUTOWRAP_ARBITRARY
		text.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		text.text = Words.step_text(guidance.step)
		line.add_child(text)
		# PH3d: the route is the default one until the player chooses.
		if guidance.step.get("default_route") != null:
			var note := RichTextLabel.new()
			note.name = "GreatWorkRouteNote"
			note.bbcode_enabled = true
			note.fit_content = true
			note.scroll_active = false
			note.autowrap_mode = TextServer.AUTOWRAP_ARBITRARY
			note.text = tr("great_work.guide.default_route") % Texts.route(str(guidance.step.default_route), "name")
			_body.add_child(note)
		if not str(guidance.step.code) in NO_PLACE:
			_show = View.button(_body, tr("great_work.guide.show"), show_on_map)
			_show.name = "GreatWorkShow"
		var about := str(guidance.step.item)
		var routes := View.button(_body, tr("routes.screen.open"), func(): Routes.open(get_tree().current_scene, about))
		routes.name = "GreatWorkRoutes"
	# PH1g: a good to sell while the money runs low.
	if guidance.get("surplus") != null:
		var surplus := View.label(tr("great_work.guide.surplus") % Words.item_name(str(guidance.surplus)), "WarningLabel", true)
		surplus.name = "GreatWorkSurplus"
		_body.add_child(surplus)
	_error = View.label("", "WarningLabel", true)
	_error.name = "GreatWorkError"
	_error.visible = false
	_body.add_child(_error)


## Folded to the heading: the player's own choice, and always while the
## tutorial's task card is up.
func _task_card_up() -> bool:
	var tutorial := get_node_or_null("/root/Tutorial")
	if tutorial == null:
		return false
	var overlay: Variant = tutorial.get("overlay")
	return overlay != null and overlay.task_card != null and overlay.task_card.visible


func _apply_fold() -> void:
	var shut := folded or _task_card_up()
	if _body.visible == not shut and _fold.text == ("▸" if shut else "▾"):
		return
	_body.visible = not shut
	_fold.text = "▸" if shut else "▾"
	# Over the map no container shrinks it: take the new height.
	reset_size.call_deferred()


func _toggle() -> void:
	folded = not folded
	_apply_fold()


func _fail(message: String) -> void:
	if _error != null:
		_error.text = message
		_error.visible = not message.is_empty()


func _changed() -> void:
	var source := get_node_or_null("/root/SandboxWorkspace")
	if source != null:
		source.changed.emit()


func open_list() -> void:
	get_tree().change_scene_to_file("res://scenes/great_works.tscn")


func set_daily(on: bool) -> void:
	var source := get_node_or_null("/root/SandboxWorkspace")
	var regions := get_node_or_null("/root/RegionWorkspace")
	var response: Dictionary = source.session.call("set_great_work_daily", regions.session, on)
	if not response.get("ok", false):
		_fail(Words.error_text(response))
		return
	_changed()


## 「いま納める」: everything in the warehouse the work still asks for, after
## the amounts, the freight and the days are confirmed.
func deliver() -> ConfirmationDialog:
	var work := chosen(data)
	if work.is_empty():
		return null
	var source := get_node_or_null("/root/SandboxWorkspace")
	var regions := get_node_or_null("/root/RegionWorkspace")
	var lines: PackedStringArray = []
	var items: Array[String] = []
	var refused := ""
	for good: Dictionary in work.goods:
		if float(good.required_kg) - float(good.delivered_kg) - float(good.in_transit_kg) < 0.001:
			continue
		var quote: Dictionary = source.session.call("quote_great_work_delivery", regions.session, str(work.key), str(good.item), 1.0e12)
		if quote.get("ok", false):
			items.append(str(good.item))
			lines.append(tr("great_work.guide.deliver_confirm") % [Words.item_name(str(good.item)), Words.amount(float(quote.kg)),
				Bar.grouped(str(int(quote.freight))), int(quote.arrival_day) - int(quote.departure_day)])
		elif refused.is_empty() or refused == tr("great_work.refusal.nothing_held"):
			# A reason other than an empty warehouse says more.
			refused = Words.error_text(quote)
	if items.is_empty():
		_fail(refused if not refused.is_empty() else tr("great_work.refusal.nothing_remaining"))
		return null
	var dialog := ConfirmationDialog.new()
	dialog.name = "GreatWorkDeliverConfirmation"
	dialog.title = tr("great_work.guide.deliver")
	dialog.dialog_autowrap = true
	dialog.max_size = Vector2i(760, 480)
	dialog.dialog_text = "\n".join(lines)
	dialog.get_ok_button().text = tr("great_work.guide.deliver")
	dialog.get_cancel_button().text = tr("mine.panel.cancel")
	View.style_dialog(dialog, InstrumentTheme)
	dialog.confirmed.connect(func():
		send(str(work.key), items)
		dialog.queue_free())
	dialog.canceled.connect(dialog.queue_free)
	add_child(dialog)
	dialog.popup_centered(Vector2i(560, 180))
	return dialog


func send(work: String, items: Array) -> void:
	var source := get_node_or_null("/root/SandboxWorkspace")
	var regions := get_node_or_null("/root/RegionWorkspace")
	var failed := ""
	for item: String in items:
		var response: Dictionary = source.session.call("deliver_great_work", regions.session, work, item, 1.0e12)
		if not response.get("ok", false):
			failed = Words.error_text(response)
	_changed()
	if not failed.is_empty():
		# After the rebuild of `changed`.
		_fail.call_deferred(failed)


## [地図で示す]: the button or the place of the next thing to do.
func show_on_map() -> void:
	var guidance: Dictionary = data.guidance if data.get("guidance") is Dictionary else {}
	if not guidance.get("step") is Dictionary:
		return
	var step: Dictionary = guidance.step
	match str(step.code):
		"deliver":
			_point_at(_deliver)
		"funds":
			_point_named("SandboxNav_ledger")
		"find_resource":
			_on_region(step)
		"ship_standing":
			# LOG1: the planet screen, at the region the goods are in.
			PlanetScreen.pending_send = step
			var scene := get_tree().current_scene
			if scene != null and scene.scene_file_path.ends_with("planet.tscn"):
				scene.call("show_pending_send")
			else:
				get_tree().change_scene_to_file("res://scenes/planet.tscn")
		"order":
			# The orders stand in the warehouse of the region screen.
			_point_named("SandboxNav_region")
		"build":
			# The site of a factory is chosen in the location comparison.
			if str(step.facility) in COMPARED_SITES:
				_point_named("SandboxNav_location_study")
			else:
				_on_region(step)
		_:
			_on_region(step)


## Show the region map of the step's region and point there.
func _on_region(step: Dictionary) -> void:
	var regions := get_node_or_null("/root/RegionWorkspace")
	var scene := get_tree().current_scene
	var on_map := scene != null and scene.scene_file_path.ends_with("region_map.tscn")
	if int(step.region) != int(regions.region):
		var shown: Dictionary = regions.set_region(int(step.region))
		if not shown.get("ok", false):
			return
		on_map = false
	if on_map:
		_point_on_region(step)
		return
	pending_step = step
	get_tree().change_scene_to_file("res://scenes/region_map.tscn")


func _point_on_region(step: Dictionary) -> void:
	var screen := get_tree().current_scene
	if screen == null or screen.get("works_panel") == null:
		return
	if str(step.code) == "find_resource":
		var survey: Control = screen.get("survey_button")
		if survey != null:
			var scroll := survey.get_parent()
			while scroll != null and not scroll is ScrollContainer:
				scroll = scroll.get_parent()
			if scroll != null:
				(scroll as ScrollContainer).ensure_control_visible.call_deferred(survey)
			_point_at(survey)
		return
	if step.get("x_m") == null:
		return
	var at := Vector2(float(step.x_m), float(step.z_m))
	screen.call("set_display", true)
	screen.call("set_mode", "resources")
	screen.call("select_position", at)
	var kind := ""
	if str(step.code) == "build":
		kind = str(step.facility)
	elif str(step.code) in ["short", "add_facility"] and step.get("supplier") != null:
		kind = str(step.supplier)
	if kind in FORM_KINDS:
		var request := {"kind": kind}
		if kind == "starch_sugar_works": request["method"] = "starch_extraction"
		if kind == "glue_works": request["target"] = "glue"
		screen.get("works_panel").apply_request(request)
	# Folded, so the card does not cover the place.
	folded = true
	_apply_fold()
	_frame_point = at
	_frame_control = null
	_frame_left = FRAME_SECONDS


func _point_named(node_name: String) -> void:
	var scene := get_tree().current_scene
	if scene != null:
		_point_at(scene.find_child(node_name, true, false) as Control)


func _point_at(target: Control) -> void:
	if target == null:
		return
	_frame_control = target
	_frame_point = null
	_frame_left = FRAME_SECONDS
	if target is Button and not target.pressed.is_connected(_drop_frame):
		target.pressed.connect(_drop_frame, CONNECT_ONE_SHOT)


func _drop_frame() -> void:
	_frame_left = 0.0


func _process(delta: float) -> void:
	_apply_fold()
	if _frame_left <= 0.0:
		_frame.visible = false
		return
	_frame_left -= delta
	var rect := Rect2()
	if _frame_control != null and is_instance_valid(_frame_control) and _frame_control.is_visible_in_tree():
		rect = _frame_control.get_global_rect().grow(3.0)
	elif _frame_point != null:
		var screen := get_tree().current_scene
		var map: Control = screen.get("map") if screen != null else null
		if map != null and map.is_visible_in_tree():
			var centre: Vector2 = map.global_position + map.call("_screen", _frame_point)
			rect = Rect2(centre - Vector2(16, 16), Vector2(32, 32))
	_frame.visible = rect.size.x > 0.0
	if not _frame.visible:
		return
	if _frame.position != rect.position or _frame.size != rect.size:
		_frame.position = rect.position
		_frame.size = rect.size
		_frame.queue_redraw()
	_time = fmod(_time + delta, 0.9)
	_frame.modulate.a = 0.7 + 0.3 * cos(TAU * _time / 0.9)
