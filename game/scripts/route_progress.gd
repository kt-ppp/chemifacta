extends Button
## PH3h (docs/design/ph3h-mass-flow.md 3): how far a stage has been checked:
## bench, pilot, factory as three circles joined by thin lines, filled up to
## the state reached, with the state in words to the right. The whole thing
## is one button.

const DONE := Color("3BC4B0")
const PENDING := Color("4A5768")
const INK := Color("E4EAF1")
const NOTE := Color("93A1B0")
const RADIUS := 4.0
const LINK := 14.0
const MARKS_W := 3.0 * 2.0 * RADIUS + 2.0 * LINK
const TEXT_GAP := 8.0
const FONT_SIZE := 12

var reached := 0


## `reached` is how many of the three circles are filled; `untried` greys the words.
func setup(count: int, words: String, untried: bool) -> void:
	reached = count
	flat = true
	focus_mode = Control.FOCUS_ALL
	alignment = HORIZONTAL_ALIGNMENT_LEFT
	custom_minimum_size = Vector2(0.0, 24.0)
	var colour := NOTE if untried else INK
	add_theme_font_size_override("font_size", FONT_SIZE)
	for which in ["font_color", "font_hover_color", "font_pressed_color", "font_focus_color", "font_hover_pressed_color"]:
		add_theme_color_override(which, colour)
	var plain := StyleBoxEmpty.new()
	plain.content_margin_left = MARKS_W + TEXT_GAP
	plain.content_margin_right = 4.0
	plain.content_margin_top = 2.0
	plain.content_margin_bottom = 2.0
	for which in ["normal", "hover", "pressed", "hover_pressed", "disabled"]:
		add_theme_stylebox_override(which, plain)
	var focus := StyleBoxFlat.new()
	focus.bg_color = Color.TRANSPARENT
	focus.border_color = INK
	focus.set_border_width_all(1)
	focus.set_corner_radius_all(4)
	focus.content_margin_left = MARKS_W + TEXT_GAP
	focus.content_margin_right = 4.0
	focus.content_margin_top = 2.0
	focus.content_margin_bottom = 2.0
	add_theme_stylebox_override("focus", focus)
	text = words
	mouse_entered.connect(queue_redraw)
	mouse_exited.connect(queue_redraw)
	draw.connect(_paint)


func _paint() -> void:
	var middle := size.y / 2.0
	for index in 3:
		var x := RADIUS + index * (2.0 * RADIUS + LINK)
		if index > 0:
			var from := x - RADIUS - LINK
			draw_line(Vector2(from, middle), Vector2(x - RADIUS, middle), DONE if index < reached else PENDING, 1.0)
		if index < reached:
			draw_circle(Vector2(x, middle), RADIUS, DONE)
		else:
			draw_arc(Vector2(x, middle), RADIUS - 0.5, 0.0, TAU, 24, PENDING, 1.0, true)
	if is_hovered():
		var font := get_theme_default_font()
		var width := font.get_string_size(text, HORIZONTAL_ALIGNMENT_LEFT, -1, FONT_SIZE).x
		var top := (size.y - font.get_height(FONT_SIZE)) / 2.0
		var y := top + font.get_ascent(FONT_SIZE) + 2.0
		var x0 := MARKS_W + TEXT_GAP
		var colour := get_theme_color("font_hover_color")
		draw_line(Vector2(x0, y), Vector2(x0 + width, y), colour, 1.0)
