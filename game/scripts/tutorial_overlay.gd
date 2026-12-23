extends CanvasLayer
## TUT1: what the tutorial draws (docs/design/tut1-tutorial.md): the green
## frame and balloon, the task card, the middle card, the list of first steps,
## the advisor and the green dots. It dims nothing and takes clicks only on its
## own panels. `tutorial_manager.gd` decides what is up.

const InstrumentTheme = preload("res://themes/instrument.tres")
const GREEN := Color("7CDB5A")
const SURFACE := Color("222A35")
const EDGE := Color("2E3A48")
const TEXT := Color("E4EAF1")
const MUTED := Color("93A1B0")
const BUBBLE_WIDTH := 300.0
const CARD_WIDTH := 420.0
const TASK_WIDTH := 340.0
const LIST_WIDTH := 240.0
const ADVISOR_WIDTH := 360.0
const MARGIN := 12.0
const PADDING := 12.0
const TAIL := 10.0
const PULSE_SECONDS := 0.9
const GROUP_KEYS := {"lab": "tutorial.group.lab", "notebook": "tutorial.group.notebook",
	"works": "tutorial.group.works", "map": "tutorial.group.map", "market": "tutorial.group.market",
	"screen": "tutorial.group.screen"}


class Frame extends Control:
	var box := StyleBoxFlat.new()

	func _init() -> void:
		mouse_filter = Control.MOUSE_FILTER_IGNORE
		box.draw_center = false
		box.border_color = GREEN
		box.set_border_width_all(2)
		box.set_corner_radius_all(4)

	func _draw() -> void:
		draw_style_box(box, Rect2(Vector2.ZERO, size))


## The balloon's point: `base_a`–`base_b` on its edge, `tip` toward the target.
class Tail extends Control:
	var base_a := Vector2.ZERO
	var base_b := Vector2.ZERO
	var tip := Vector2.ZERO

	func _init() -> void:
		mouse_filter = Control.MOUSE_FILTER_IGNORE

	func point(a: Vector2, b: Vector2, c: Vector2) -> void:
		if a != base_a or b != base_b or c != tip:
			base_a = a
			base_b = b
			tip = c
			queue_redraw()

	func _draw() -> void:
		var inward := ((base_a + base_b) * 0.5 - tip).normalized()
		draw_colored_polygon(PackedVector2Array([base_a + inward * 1.5, tip, base_b + inward * 1.5]), SURFACE)
		draw_polyline(PackedVector2Array([base_a, tip, base_b]), GREEN, 1.0, true)


class Dots extends Control:
	var places: Array = []

	func _init() -> void:
		mouse_filter = Control.MOUSE_FILTER_IGNORE

	func show_at(points: Array) -> void:
		if points != places:
			places = points
			queue_redraw()

	func _draw() -> void:
		for place: Vector2 in places:
			draw_circle(place, 5.0, Color("11151B"))
			draw_circle(place, 4.0, GREEN)


var manager: Node
var root: Control
var frame: Frame
var tail: Tail
var dots: Dots
var bubble: PanelContainer
var task_card: PanelContainer
var center_card: PanelContainer
var first_list: PanelContainer
var advisor: PanelContainer
var _bold: FontVariation
var _lock: ImageTexture
var _dot: ImageTexture
var _shown: Dictionary = {}
## The player's own choice to fold or unfold; null: folded only over a target.
var _list_fold: Variant = null
var _card_fold: Variant = null
var _list_height := 0.0
var _card_height := 0.0
var _open_groups: Dictionary = {}
var _time := 0.0


func _ready() -> void:
	name = "TutorialOverlay"
	layer = 40
	_bold = FontVariation.new()
	_bold.base_font = load("res://assets/fonts/NotoSansJP.ttf")
	_bold.variation_opentype = {2003265652: 700.0}
	_bold.fallbacks = [load("res://assets/fonts/JetBrainsMono.ttf")]
	# The bundled fonts have no lock and no small dot icon: drawn in code.
	_lock = _icon('<path fill="none" stroke="#93A1B0" stroke-width="1.5" d="M4 6V4a3 3 0 0 1 6 0v2"/><rect fill="#93A1B0" x="2.5" y="6" width="9" height="7" rx="1"/>')
	_dot = _icon('<circle fill="#7CDB5A" cx="7" cy="7" r="4"/>')
	root = Control.new()
	root.name = "TutorialRoot"
	root.theme = InstrumentTheme
	root.mouse_filter = Control.MOUSE_FILTER_IGNORE
	add_child(root)
	root.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	dots = Dots.new()
	dots.name = "TutorialDots"
	root.add_child(dots)
	dots.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	frame = Frame.new()
	frame.name = "TutorialFrame"
	root.add_child(frame)
	first_list = _surface("TutorialFirstList", EDGE)
	task_card = _surface("TutorialTaskCard", GREEN)
	center_card = _surface("TutorialCenterCard", GREEN)
	bubble = _surface("TutorialBubble", GREEN)
	tail = Tail.new()
	tail.name = "TutorialTail"
	root.add_child(tail)
	advisor = _surface("TutorialAdvisor", EDGE)
	hide_all()


static func _icon(body: String) -> ImageTexture:
	var image := Image.new()
	image.load_svg_from_string('<svg xmlns="http://www.w3.org/2000/svg" width="14" height="14">%s</svg>' % body)
	return ImageTexture.create_from_image(image)


func _surface(node_name: String, border: Color) -> PanelContainer:
	var panel := PanelContainer.new()
	panel.name = node_name
	var box := StyleBoxFlat.new()
	box.bg_color = SURFACE
	box.border_color = border
	box.set_border_width_all(1)
	box.set_corner_radius_all(6)
	box.set_content_margin_all(PADDING)
	box.shadow_color = Color(0, 0, 0, 0.45)
	box.shadow_size = 8
	box.shadow_offset = Vector2(0, 2)
	panel.add_theme_stylebox_override("panel", box)
	panel.visible = false
	root.add_child(panel)
	return panel


func hide_all() -> void:
	for control: Control in [dots, frame, first_list, task_card, center_card, bubble, tail, advisor]:
		if control != null:
			control.visible = false


func step_changed() -> void:
	_list_fold = null
	_card_fold = null
	_shown.erase("bubble")
	_shown.erase("task")
	_shown.erase("center")


func _process(delta: float) -> void:
	if frame != null and frame.visible:
		_time = fmod(_time + delta, PULSE_SECONDS)
		frame.modulate.a = 0.7 + 0.3 * cos(TAU * _time / PULSE_SECONDS)


func _input(event: InputEvent) -> void:
	if not (event is InputEventKey and event.pressed and not event.echo and event.keycode == KEY_ESCAPE):
		return
	if advisor.visible:
		manager.toggle_advisor()
	elif (bubble.visible or task_card.visible or center_card.visible) and manager.closable():
		manager.close()
	else:
		return
	get_viewport().set_input_as_handled()


## Draw what is up over `scene`; called every frame.
func present(scene: Node) -> void:
	var area := root.get_viewport_rect().size
	var bar := scene.get_node_or_null("SandboxBar") as Control
	var top := (bar.get_global_rect().end.y if bar != null else 36.0) + MARGIN
	var target: Control = manager.target_control()
	var target_rect := _visible_rect(target, area) if target != null else Rect2()
	var framed := target_rect.size.x > 2.0 and target_rect.size.y > 2.0
	var step: Dictionary = manager.current_step()
	var kind := str(step.get("kind", ""))

	frame.visible = framed
	if framed:
		var around := target_rect.grow(3.0).intersection(Rect2(Vector2.ZERO, area))
		frame.position = around.position
		if frame.size != around.size:
			frame.size = around.size
			frame.queue_redraw()

	_present_list(top, framed, target_rect)
	_present_task(kind == "task" and not manager.advisor_open, step, area, top, framed, target_rect)
	_present_center(kind == "center", step, area)
	# A balloon only on its own screen; elsewhere the frame alone marks the way.
	var wanted: String = manager.step_screen(step) if kind == "bubble" else ""
	var on_screen: bool = wanted.is_empty() or wanted == manager.screen_id
	_present_bubble(kind == "bubble" and framed and on_screen and not manager.on_the_way, step, area, top, target_rect)
	_present_advisor(area, top)

	var places: Array = []
	for node_name: String in manager.dot_targets():
		var button: Control = manager.resolve(scene, node_name)
		if button != null:
			var rect := button.get_global_rect()
			places.append(Vector2(rect.end.x - 3.0, rect.position.y + 3.0))
	dots.visible = not places.is_empty()
	dots.show_at(places)


## Whether enough of `control` shows to have been looked at.
func in_view(control: Control) -> bool:
	var rect := _visible_rect(control, root.get_viewport_rect().size)
	return rect.size.x > 2.0 and rect.size.y > 2.0


## What of `control` shows inside its scroll areas and the window.
func _visible_rect(control: Control, area: Vector2) -> Rect2:
	var rect := control.get_global_rect().intersection(Rect2(Vector2.ZERO, area))
	var parent := control.get_parent()
	while parent != null:
		if parent is ScrollContainer:
			rect = rect.intersection((parent as Control).get_global_rect())
		parent = parent.get_parent()
	return rect


## True (and the panel emptied) when `model` differs from what `panel` shows.
func _changed(key: String, model: Variant, panel: PanelContainer) -> bool:
	var text := var_to_str(model)
	if _shown.get(key, "") == text:
		return false
	_shown[key] = text
	for child in panel.get_children():
		panel.remove_child(child)
		child.queue_free()
	return true


func _column(parent: Node, separation: int = 8) -> VBoxContainer:
	var column := VBoxContainer.new()
	column.add_theme_constant_override("separation", separation)
	parent.add_child(column)
	return column


func _row(parent: Node, separation: int = 6) -> HBoxContainer:
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", separation)
	parent.add_child(row)
	return row


func _text(parent: Node, text: String, size: int, color: Color = TEXT, bold: bool = false, wrap: bool = true) -> Label:
	var label := Label.new()
	label.text = text
	label.add_theme_font_size_override("font_size", size)
	label.add_theme_color_override("font_color", color)
	if bold:
		label.add_theme_font_override("font", _bold)
	if wrap:
		label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		label.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	parent.add_child(label)
	return label


## Body text: `[b]…[/b]` marks what matters.
func _body(parent: Node, text: String, width: float) -> RichTextLabel:
	var body := RichTextLabel.new()
	body.name = "TutorialBody"
	body.bbcode_enabled = true
	body.fit_content = true
	body.scroll_active = false
	body.mouse_filter = Control.MOUSE_FILTER_IGNORE
	body.custom_minimum_size.x = width
	body.add_theme_font_size_override("normal_font_size", 13)
	body.add_theme_font_size_override("bold_font_size", 13)
	body.add_theme_font_override("bold_font", _bold)
	body.add_theme_color_override("default_color", TEXT)
	body.text = text
	parent.add_child(body)
	return body


func _button(parent: Node, node_name: String, text: String, action: Callable) -> Button:
	var button := Button.new()
	button.name = node_name
	button.text = text
	button.focus_mode = Control.FOCUS_NONE
	button.add_theme_font_size_override("font_size", 12)
	for state in ["normal", "hover", "pressed", "focus", "disabled"]:
		var style: StyleBox = InstrumentTheme.get_stylebox(state, "Button").duplicate()
		style.content_margin_left = 6
		style.content_margin_right = 6
		style.content_margin_top = 1
		style.content_margin_bottom = 1
		button.add_theme_stylebox_override(state, style)
	button.pressed.connect(action)
	parent.add_child(button)
	return button


func _header(parent: Node, title: String, closable: bool) -> HBoxContainer:
	var header := _row(parent)
	_text(header, title, 15, TEXT, true).name = "TutorialTitle"
	if closable:
		_button(header, "TutorialClose", "×", manager.close).size_flags_vertical = Control.SIZE_SHRINK_BEGIN
	return header


## 「◀ 2 / 5 ▶」 and the dots ●○○; 「OK」 for ▶ on a balloon's last step.
func _pages(parent: Node, model: Dictionary, confirm: bool = false) -> void:
	var line := _row(parent, 8)
	line.alignment = BoxContainer.ALIGNMENT_CENTER
	_button(line, "TutorialPrev", "◀", manager.back).disabled = not model.back
	_text(line, "%d / %d" % [int(model.index) + 1, int(model.count)], 12, MUTED, false, false).name = "TutorialPage"
	if confirm:
		_accent(_button(line, "TutorialConfirm", tr("tutorial.ui.understood"), manager.forward))
	elif model.get("last", false):
		var ok := _button(line, "TutorialOk", tr("tutorial.ui.ok"), manager.finish)
		ok.disabled = not model.ok
		_accent(ok)
	else:
		_button(line, "TutorialNext", "▶", manager.forward).disabled = not model.forward
	if int(model.count) > 1:
		var marks := ""
		for index in range(int(model.count)):
			marks += "●" if index == int(model.index) else "○"
		var label := _text(parent, marks, 10, GREEN, false, false)
		label.name = "TutorialMarks"
		label.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER


## PH1d: the two answers of a card with a choice, instead of 「わかった」.
func _choice(parent: Node, model: Dictionary) -> void:
	var line := _row(parent, 8)
	line.alignment = BoxContainer.ALIGNMENT_CENTER
	_button(line, "TutorialPrev", "◀", manager.back).disabled = not model.back
	_accent(_button(line, "TutorialAccept", str(model.accept), manager.accept))
	_button(line, "TutorialDecline", str(model.decline), manager.forward)


## The accent look of the theme, in place of the small button's own.
func _accent(button: Button) -> void:
	button.theme_type_variation = "AccentButton"
	for state in ["normal", "hover", "pressed", "focus"]:
		button.remove_theme_stylebox_override(state)


func _page_model(step: Dictionary) -> Dictionary:
	var body := str(step.get("body", ""))
	return {"id": manager.active_id, "title": tr(str(step.title)), "body": "" if body.is_empty() else tr(body),
		"index": manager.view, "count": (manager.definition(manager.active_id).steps as Array).size(),
		"back": manager.can_back(), "forward": manager.can_forward(), "closable": manager.closable()}


func _fit(panel: Control, width: float) -> void:
	panel.size = Vector2(width, panel.get_combined_minimum_size().y)


func _present_bubble(shown: bool, step: Dictionary, area: Vector2, top: float, target: Rect2) -> void:
	bubble.visible = shown
	tail.visible = shown
	if not shown:
		return
	var model := _page_model(step)
	model["last"] = int(model.index) == int(model.count) - 1
	model["ok"] = manager.can_finish()
	if _changed("bubble", model, bubble):
		var column := _column(bubble, 6)
		column.custom_minimum_size.x = BUBBLE_WIDTH - PADDING * 2.0
		_header(column, model.title, model.closable)
		_body(column, model.body, BUBBLE_WIDTH - PADDING * 2.0)
		_pages(column, model)
	_fit(bubble, BUBBLE_WIDTH)
	_place_bubble(area, top - MARGIN, target.grow(3.0))


## Below, above, right or left of the target, whichever fits first; a target
## filling the window takes the balloon inside its lower right corner.
func _place_bubble(area: Vector2, ceiling: float, target: Rect2) -> void:
	var size := bubble.size
	var gap := TAIL + 1.0
	var center := target.get_center()
	var along_x := clampf(center.x - size.x * 0.5, 8.0, maxf(8.0, area.x - size.x - 8.0))
	var along_y := clampf(center.y - size.y * 0.5, ceiling + 4.0, maxf(ceiling + 4.0, area.y - size.y - 8.0))
	if target.end.y + gap + size.y <= area.y - 4.0:
		bubble.position = Vector2(along_x, target.end.y + gap)
		var x := clampf(center.x, along_x + 16.0, along_x + size.x - 16.0)
		tail.point(Vector2(x - TAIL, bubble.position.y + 0.5), Vector2(x + TAIL, bubble.position.y + 0.5),
			Vector2(x, target.end.y + 1.0))
	elif target.position.y - gap - size.y >= ceiling:
		bubble.position = Vector2(along_x, target.position.y - gap - size.y)
		var x := clampf(center.x, along_x + 16.0, along_x + size.x - 16.0)
		var edge := bubble.position.y + size.y - 0.5
		tail.point(Vector2(x - TAIL, edge), Vector2(x + TAIL, edge), Vector2(x, target.position.y - 1.0))
	elif target.end.x + gap + size.x <= area.x - 4.0:
		bubble.position = Vector2(target.end.x + gap, along_y)
		var y := clampf(center.y, along_y + 16.0, along_y + size.y - 16.0)
		tail.point(Vector2(bubble.position.x + 0.5, y - TAIL), Vector2(bubble.position.x + 0.5, y + TAIL),
			Vector2(target.end.x + 1.0, y))
	elif target.position.x - gap - size.x >= 4.0:
		bubble.position = Vector2(target.position.x - gap - size.x, along_y)
		var y := clampf(center.y, along_y + 16.0, along_y + size.y - 16.0)
		var edge := bubble.position.x + size.x - 0.5
		tail.point(Vector2(edge, y - TAIL), Vector2(edge, y + TAIL), Vector2(target.position.x - 1.0, y))
	else:
		bubble.position = (target.end - size - Vector2(16, 16)).clamp(Vector2(8, ceiling + 4.0), area - size - Vector2(8, 8))
		tail.visible = false


func _present_task(shown: bool, step: Dictionary, area: Vector2, top: float, framed: bool, target: Rect2) -> void:
	task_card.visible = shown
	if not shown:
		return
	var place := Vector2(area.x - MARGIN - TASK_WIDTH, top)
	var covers := framed and Rect2(place, Vector2(TASK_WIDTH, _card_height)).intersects(target.grow(4.0))
	var folded: bool = bool(_card_fold) if _card_fold != null else covers
	var model := _page_model(step)
	var tasks: Array = []
	for index in range((step.tasks as Array).size()):
		tasks.append([tr(str(step.tasks[index].text)), manager.task_done.has(index)])
	model["tasks"] = tasks
	model["folded"] = folded
	var rebuilt := _changed("task", model, task_card)
	if rebuilt:
		var column := _column(task_card)
		column.custom_minimum_size.x = TASK_WIDTH - PADDING * 2.0
		var header := _header(column, model.title, model.closable)
		_button(header, "TutorialFoldCard", "▸" if folded else "▾", func(): _card_fold = not folded).size_flags_vertical = Control.SIZE_SHRINK_BEGIN
		if not folded:
			if not str(model.body).is_empty():
				_body(column, model.body, TASK_WIDTH - PADDING * 2.0)
			var list := _column(column, 4)
			list.name = "TutorialTasks"
			for index in range(tasks.size()):
				var line := _row(list)
				var done: bool = tasks[index][1]
				var mark := _text(line, "✓" if done else "□", 13, GREEN if done else MUTED, false, false)
				mark.name = "TutorialTaskMark%d" % index
				mark.custom_minimum_size.x = 16
				_text(line, tasks[index][0], 13, MUTED if done else TEXT)
			if int(model.count) > 1:
				_pages(column, model)
	_fit(task_card, TASK_WIDTH)
	task_card.position = place
	# Just rebuilt, wrapped text is not laid out yet and measures far too tall.
	if not folded and not rebuilt:
		_card_height = task_card.size.y


func _present_center(shown: bool, step: Dictionary, area: Vector2) -> void:
	center_card.visible = shown
	if not shown:
		return
	var model := _page_model(step)
	var steps: Array = manager.definition(manager.active_id).steps
	# 「わかった」 ends a run of cards.
	model["confirm"] = manager.view + 1 >= steps.size() or str(steps[manager.view + 1].kind) != "center" \
		or not str(steps[manager.view + 1].get("accept", "")).is_empty()
	var accept := str(step.get("accept", ""))
	model["accept"] = "" if accept.is_empty() else tr(accept)
	model["decline"] = "" if accept.is_empty() else tr(str(step.get("decline", "")))
	if _changed("center", model, center_card):
		var column := _column(center_card, 10)
		column.custom_minimum_size.x = CARD_WIDTH - PADDING * 2.0
		_header(column, model.title, model.closable)
		_body(column, model.body, CARD_WIDTH - PADDING * 2.0)
		if str(model.accept).is_empty():
			_pages(column, model, model.confirm)
		else:
			_choice(column, model)
	_fit(center_card, CARD_WIDTH)
	center_card.position = ((area - center_card.size) * 0.5).round()


func _present_list(top: float, framed: bool, target: Rect2) -> void:
	var shown: bool = manager.enabled and not manager.next_first().is_empty()
	first_list.visible = shown
	if not shown:
		return
	var place := Vector2(MARGIN, top)
	var covers := framed and Rect2(place, Vector2(LIST_WIDTH, _list_height)).intersects(target.grow(4.0))
	var folded: bool = bool(_list_fold) if _list_fold != null else covers
	var next: String = manager.next_first()
	var items: Array = []
	for tutorial: Dictionary in manager.first_list():
		var state := "done" if manager.done.has(tutorial.id) else ("open" if tutorial.id == next else "locked")
		items.append([tutorial.id, tr(str(tutorial.title)), state])
	if _changed("list", [items, folded], first_list):
		var column := _column(first_list, 6)
		column.custom_minimum_size.x = LIST_WIDTH - PADDING * 2.0
		var header := _row(column)
		_text(header, tr("tutorial.ui.first_steps"), 14, TEXT, true)
		_button(header, "TutorialFoldList", "▸" if folded else "▾", func(): _list_fold = not folded)
		if not folded:
			for index in range(items.size()):
				var id: String = items[index][0]
				var state: String = items[index][2]
				var line := _row(column)
				line.name = "TutorialRow_" + id
				_text(line, "%d. %s" % [index + 1, items[index][1]], 12, MUTED if state != "open" else TEXT)
				if state == "locked":
					var lock := TextureRect.new()
					lock.name = "TutorialLock"
					lock.texture = _lock
					lock.stretch_mode = TextureRect.STRETCH_KEEP_CENTERED
					line.add_child(lock)
				else:
					var item := _button(line, "TutorialItem_" + id, tr("tutorial.ui.start") if state == "open" else "✓",
						manager.replay_tutorial.bind(id))
					item.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
					if state == "done":
						item.add_theme_color_override("font_color", GREEN)
	_fit(first_list, LIST_WIDTH)
	first_list.position = place
	if not folded:
		_list_height = first_list.size.y


func _present_advisor(area: Vector2, top: float) -> void:
	var shown: bool = manager.advisor_open
	advisor.visible = shown
	if not shown:
		return
	var groups: Array = manager.advisor_groups()
	if _changed("advisor", [groups, _open_groups], advisor):
		var outer := _column(advisor)
		var header := _row(outer)
		_text(header, tr("tutorial.ui.advisor"), 15, TEXT, true)
		_button(header, "CloseAdvisor", "×", manager.toggle_advisor)
		var scroll := ScrollContainer.new()
		scroll.name = "AdvisorScroll"
		scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
		scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
		outer.add_child(scroll)
		var rows := _column(scroll, 4)
		rows.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		for group: Dictionary in groups:
			var id: String = group.id
			var open: bool = _open_groups.get(id, true)
			var title := _button(rows, "AdvisorGroup_" + id, ("▾ " if open else "▸ ") + tr(GROUP_KEYS[id]),
				func(): _open_groups[id] = not open)
			title.alignment = HORIZONTAL_ALIGNMENT_LEFT
			title.add_theme_font_override("font", _bold)
			if not open:
				continue
			for item: Dictionary in group.items:
				_advisor_item(rows, item)
		_button(outer, "AdvisorPremises", tr("premises.title"), _open_premises)
	advisor.position = Vector2(area.x - MARGIN - ADVISOR_WIDTH, top)
	advisor.size = Vector2(ADVISOR_WIDTH, area.y - top - MARGIN)


## TXT6: 「計算の前提」, the last button of the list.
func _open_premises() -> void:
	if manager.advisor_open:
		manager.toggle_advisor()
	var Premises: GDScript = load("res://scripts/premises_panel.gd")
	Premises.open(get_tree().current_scene)


## A finished or open tutorial: its name from the start, a dot from that step.
func _advisor_item(parent: Node, item: Dictionary) -> void:
	var column := _column(parent, 0)
	var line := _row(column)
	var name_button := _button(line, "AdvisorItem_" + item.id, tr(str(item.title)), manager.replay_tutorial.bind(item.id))
	name_button.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	name_button.alignment = HORIZONTAL_ALIGNMENT_LEFT
	name_button.flat = true
	if item.done:
		_text(line, "✓", 13, GREEN, false, false).name = "AdvisorDone_" + item.id
	elif item.unread:
		var unread := TextureRect.new()
		unread.name = "AdvisorUnread_" + item.id
		unread.texture = _dot
		unread.stretch_mode = TextureRect.STRETCH_KEEP_CENTERED
		line.add_child(unread)
	if int(item.steps) > 1:
		var steps := _row(column, 2)
		var indent := Control.new()
		indent.custom_minimum_size.x = 12
		steps.add_child(indent)
		for index in range(int(item.steps)):
			var dot := _button(steps, "AdvisorDot_%s_%d" % [item.id, index], "●", manager.replay_tutorial.bind(item.id, index))
			dot.flat = true
			dot.add_theme_color_override("font_color", GREEN)
			dot.add_theme_font_size_override("font_size", 10)
