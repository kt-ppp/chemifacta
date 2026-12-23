extends CanvasLayer
## TXT6: 「計算の前提」, the one page that says on what the numbers rest (docs/design/txt6-cleanup.md 3).
## Opened over the screen from the title's button and from the bottom of the 「？」 list; the
## sections and their sentences are the catalog's `premises.*` keys, in the order of
## `res://text/premises.toml` (no comment lines: ConfigFile reads TOML of this shape only without them). The parts are built while the page is hidden (docs/perf/PERF4.md 6).
const View = preload("res://scripts/research_notebook.gd")
const ORDER_PATH := "res://text/premises.toml"
const WIDTH := 760
const BACKGROUND := Color("12171E")
const HEADING := Color("3BC4B0")
const BODY := Color("E4EAF1")
const LAYER := 128
var root_panel: PanelContainer
var close_button: Button


## Opens the page over `host`'s screen; a second call while it is open does nothing.
static func open(host: Node) -> Node:
	if host == null or host.get_node_or_null("PremisesPanel") != null:
		return null
	var page: Node = (load("res://scripts/premises_panel.gd") as GDScript).new()
	page.name = "PremisesPanel"
	host.add_child(page)
	return page


## The sections in order: [{title, keys}], read from the order file.
static func sections() -> Array:
	var file := ConfigFile.new()
	if file.load(ORDER_PATH) != OK:
		return []
	var result: Array = []
	for id: String in file.get_sections():
		result.append({"id": id, "title": str(file.get_value(id, "title", "")), "keys": file.get_value(id, "keys", [])})
	return result


func _ready() -> void:
	layer = LAYER
	root_panel = PanelContainer.new()
	root_panel.name = "PremisesRoot"
	root_panel.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	root_panel.theme = load("res://themes/instrument.tres")
	var style := StyleBoxFlat.new()
	style.bg_color = BACKGROUND
	root_panel.add_theme_stylebox_override("panel", style)
	add_child(root_panel)
	View.build_hidden(root_panel, _build)
	close_button.grab_focus()


func _build() -> void:
	var margin := MarginContainer.new()
	for side in ["left", "top", "right", "bottom"]:
		margin.add_theme_constant_override("margin_" + side, 24)
	root_panel.add_child(margin)
	var column := VBoxContainer.new()
	column.add_theme_constant_override("separation", 12)
	margin.add_child(column)
	var header := HBoxContainer.new()
	column.add_child(header)
	var title := View.label(tr("premises.title"), "ScreenTitle")
	title.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	header.add_child(title)
	close_button = View.button(header, tr("premises.close"), close)
	close_button.name = "PremisesClose"
	var scroll := ScrollContainer.new()
	scroll.name = "PremisesScroll"
	scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	column.add_child(scroll)
	var center := CenterContainer.new()
	center.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	scroll.add_child(center)
	var page := VBoxContainer.new()
	page.name = "PremisesPage"
	page.custom_minimum_size.x = WIDTH
	page.add_theme_constant_override("separation", 18)
	center.add_child(page)
	for section: Dictionary in sections():
		var block := VBoxContainer.new()
		block.name = "Premises_" + str(section.id)
		block.add_theme_constant_override("separation", 6)
		page.add_child(block)
		var heading := View.label(tr(str(section.title)), "")
		heading.add_theme_font_size_override("font_size", 14)
		heading.add_theme_color_override("font_color", HEADING)
		block.add_child(heading)
		for key: String in section.keys:
			var line := HBoxContainer.new()
			line.add_theme_constant_override("separation", 6)
			block.add_child(line)
			line.add_child(_text("•", false))
			line.add_child(_text(tr(key), true))


func _text(text: String, wrap: bool) -> Label:
	var label := Label.new()
	label.text = text
	label.add_theme_font_size_override("font_size", 13)
	label.add_theme_color_override("font_color", BODY)
	if wrap:
		label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		label.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	else:
		label.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
	return label


func close() -> void:
	queue_free()


func _unhandled_input(event: InputEvent) -> void:
	if event.is_action_pressed("ui_cancel"):
		get_viewport().set_input_as_handled()
		close()
