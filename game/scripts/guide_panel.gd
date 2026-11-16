extends CanvasLayer
## Non-blocking onboarding handbook overlay opened from the top bar or on first new-game start.

signal closed(still_open: bool)

const InstrumentTheme = preload("res://themes/instrument.tres")

const DIM_COLOR := Color(0.0667, 0.0824, 0.1059, 0.6)
const PANEL_WIDTH := 640.0
const VIEWPORT_MARGIN := 12.0
const SCROLLBAR_WIDTH := 8.0
const SCROLL_RIGHT_PAD := 8.0
const SECTION_COUNT := 6

var dim: ColorRect
var panel: PanelContainer
var outer_box: VBoxContainer
var header_row: HBoxContainer
var title_label: Label
var close_button: Button
var separator: HSeparator
var scroll: ScrollContainer
var scroll_margin: MarginContainer
var sections_box: VBoxContainer
var _body_labels: Array[Label] = []


static func open(parent: Node) -> CanvasLayer:
	if parent == null:
		return null
	var existing := find_in(parent)
	if existing != null:
		existing.place()
		return existing
	var script_res: Script = load("res://scripts/guide_panel.gd")
	var layer: CanvasLayer = script_res.new()
	parent.add_child(layer)
	return layer


static func find_in(parent: Node) -> CanvasLayer:
	if parent == null:
		return null
	for child in parent.get_children():
		if child is CanvasLayer and child.name == "GuidePanelLayer":
			return child
	return null


static func is_open(parent: Node) -> bool:
	return find_in(parent) != null


func _ready() -> void:
	name = "GuidePanelLayer"
	layer = 30
	_build_ui()
	get_viewport().size_changed.connect(_on_viewport_resized)
	place()
	call_deferred("_deferred_place")


func _build_ui() -> void:
	var view: Script = load("res://scripts/research_notebook.gd")
	dim = ColorRect.new()
	dim.name = "GuideDim"
	dim.color = DIM_COLOR
	dim.mouse_filter = Control.MOUSE_FILTER_STOP
	add_child(dim)

	panel = PanelContainer.new()
	panel.name = "GuidePanel"
	panel.theme = InstrumentTheme
	add_child(panel)

	outer_box = view.column(panel)
	outer_box.name = "GuideOuter"
	outer_box.add_theme_constant_override("separation", 8)

	header_row = view.row(outer_box)
	header_row.name = "GuideHeader"
	header_row.alignment = BoxContainer.ALIGNMENT_CENTER

	title_label = view.label(tr("guide_panel.title"), "PanelTitle")
	title_label.name = "GuideTitle"
	title_label.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	header_row.add_child(title_label)

	close_button = view.button(header_row, tr("guide_panel.close"), close)
	close_button.name = "CloseGuidePanel"

	separator = HSeparator.new()
	outer_box.add_child(separator)

	scroll = view.scrollbox(outer_box)
	scroll.name = "GuideScroll"
	scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	scroll.vertical_scroll_mode = ScrollContainer.SCROLL_MODE_AUTO
	scroll.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	_style_scrollbar(scroll.get_v_scroll_bar())

	scroll_margin = MarginContainer.new()
	scroll_margin.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	scroll_margin.add_theme_constant_override("margin_right", int(SCROLL_RIGHT_PAD))
	scroll_margin.add_theme_constant_override("margin_bottom", 4)
	scroll.add_child(scroll_margin)

	sections_box = view.column(scroll_margin)
	sections_box.name = "GuideSections"
	sections_box.add_theme_constant_override("separation", 16)
	sections_box.size_flags_horizontal = Control.SIZE_EXPAND_FILL

	_body_labels.clear()
	for i in range(1, SECTION_COUNT + 1):
		var section: VBoxContainer = view.column(sections_box)
		section.name = "GuideSection_%d" % i
		section.add_theme_constant_override("separation", 4)
		section.size_flags_horizontal = Control.SIZE_EXPAND_FILL

		var heading: Label = view.label(tr("guide_panel.section_%d.heading" % i), "SectionTitle", true)
		heading.name = "GuideHeading_%d" % i
		heading.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		section.add_child(heading)

		var body: Label = view.label(tr("guide_panel.section_%d.body" % i), "", true)
		body.name = "GuideBody_%d" % i
		body.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		section.add_child(body)
		_body_labels.append(body)


func add_extra_section_for_test(heading_text: String, body_text: String) -> void:
	if not is_instance_valid(sections_box):
		return
	var view: Script = load("res://scripts/research_notebook.gd")
	var section: VBoxContainer = view.column(sections_box)
	section.add_theme_constant_override("separation", 4)
	section.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	var heading: Label = view.label(heading_text, "SectionTitle", true)
	heading.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	section.add_child(heading)
	var body: Label = view.label(body_text, "", true)
	body.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	section.add_child(body)
	_body_labels.append(body)
	place()


func _style_scrollbar(bar: VScrollBar) -> void:
	if bar == null:
		return
	bar.custom_minimum_size.x = SCROLLBAR_WIDTH
	var track := StyleBoxFlat.new()
	track.bg_color = Color(0.08, 0.10, 0.13, 0.5)
	track.corner_radius_top_left = 4
	track.corner_radius_top_right = 4
	track.corner_radius_bottom_left = 4
	track.corner_radius_bottom_right = 4
	track.content_margin_left = 3.0
	track.content_margin_right = 3.0
	var grabber := StyleBoxFlat.new()
	grabber.bg_color = Color(0.32, 0.37, 0.44, 0.9)
	grabber.corner_radius_top_left = 4
	grabber.corner_radius_top_right = 4
	grabber.corner_radius_bottom_left = 4
	grabber.corner_radius_bottom_right = 4
	var grabber_hi := grabber.duplicate()
	grabber_hi.bg_color = Color(0.45, 0.51, 0.59, 0.95)
	bar.add_theme_stylebox_override("scroll", track)
	bar.add_theme_stylebox_override("grabber", grabber)
	bar.add_theme_stylebox_override("grabber_highlight", grabber_hi)
	bar.add_theme_stylebox_override("grabber_pressed", grabber_hi)


func _on_viewport_resized() -> void:
	if is_inside_tree():
		place()
		call_deferred("_deferred_place")


func _deferred_place() -> void:
	if is_inside_tree():
		await get_tree().process_frame
		if is_inside_tree():
			place()


func _find_sandbox_bar(root: Node, depth: int = 0) -> Control:
	if root == null or depth > 3:
		return null
	for child in root.get_children():
		if child == self:
			continue
		if child is Control:
			var scr: Variant = child.get_script()
			if scr is Script and str((scr as Script).resource_path).ends_with("sandbox_bar.gd"):
				return child as Control
		var nested := _find_sandbox_bar(child, depth + 1)
		if nested != null:
			return nested
	return null


func _bar_bottom() -> float:
	var bar := _find_sandbox_bar(get_parent())
	if bar != null:
		return maxf(bar.get_rect().end.y, 36.0)
	return 0.0


func _apply_label_width(content_w: float) -> void:
	for body in _body_labels:
		if is_instance_valid(body):
			body.custom_minimum_size.x = content_w
	for sec in sections_box.get_children():
		if sec is VBoxContainer and sec.get_child_count() > 0:
			var heading := sec.get_child(0)
			if heading is Label:
				(heading as Label).custom_minimum_size.x = content_w


func place() -> void:
	if not is_inside_tree() or not is_instance_valid(panel):
		return
	var area := get_viewport().get_visible_rect().size
	if area.x <= 0.0 or area.y <= 0.0:
		return

	var top_bar := _bar_bottom()
	dim.position = Vector2(0.0, top_bar)
	dim.size = Vector2(area.x, maxf(0.0, area.y - top_bar))

	var style: StyleBox = panel.get_theme_stylebox("panel", "PanelContainer")
	var pad_x := 24.0
	var pad_y := 24.0
	if style != null:
		pad_x = maxf(0.0, style.get_margin(SIDE_LEFT)) + maxf(0.0, style.get_margin(SIDE_RIGHT))
		pad_y = maxf(0.0, style.get_margin(SIDE_TOP)) + maxf(0.0, style.get_margin(SIDE_BOTTOM))

	var panel_width := clampf(PANEL_WIDTH, 240.0, maxf(240.0, area.x - VIEWPORT_MARGIN * 2.0))
	var available_h := maxf(180.0, area.y - top_bar - VIEWPORT_MARGIN * 2.0)

	var header_h := maxf(header_row.get_combined_minimum_size().y, close_button.get_combined_minimum_size().y)
	var sep_h := maxf(separator.get_combined_minimum_size().y, 2.0)
	var outer_sep := float(outer_box.get_theme_constant("separation")) * 2.0
	var chrome_h := pad_y + header_h + sep_h + outer_sep
	var max_scroll_h := maxf(80.0, available_h - chrome_h)

	scroll_margin.add_theme_constant_override("margin_right", 0)
	_apply_label_width(maxf(160.0, panel_width - pad_x))
	var sections_h := scroll_margin.get_combined_minimum_size().y
	if sections_h > max_scroll_h:
		scroll_margin.add_theme_constant_override("margin_right", int(SCROLL_RIGHT_PAD))
		_apply_label_width(maxf(160.0, panel_width - pad_x - SCROLLBAR_WIDTH - SCROLL_RIGHT_PAD))
		sections_h = scroll_margin.get_combined_minimum_size().y

	var scroll_h := minf(sections_h, max_scroll_h)
	scroll.custom_minimum_size = Vector2(panel_width - pad_x, scroll_h)
	panel.custom_minimum_size = Vector2(panel_width, 0.0)
	var target_h := minf(available_h, chrome_h + scroll_h)
	panel.size = Vector2(panel_width, target_h)
	panel.position = Vector2(
		roundf((area.x - panel.size.x) * 0.5),
		roundf(top_bar + VIEWPORT_MARGIN + maxf(0.0, (available_h - panel.size.y) * 0.5))
	)


func _input(event: InputEvent) -> void:
	if not is_inside_tree():
		return
	if event is InputEventKey and event.pressed and not event.echo:
		var key_event := event as InputEventKey
		if key_event.keycode == KEY_ESCAPE or key_event.physical_keycode == KEY_ESCAPE:
			get_viewport().set_input_as_handled()
			close()


func close() -> void:
	if not is_inside_tree():
		return
	closed.emit(false)
	name = "GuidePanelLayerClosing"
	queue_free()
