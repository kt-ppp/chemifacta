extends Control
const Bar = preload("res://scripts/sandbox_bar.gd")
## Additive ledger: five requested categories plus explicit heat/emissions.
const KEYS := ["raw", "fuel", "makeup", "waste", "other", "transport"]
static var NAMES: Array:
	get:
		return [str(TranslationServer.translate("location_cost_chart.names.names")), str(TranslationServer.translate("location_cost_chart.names.names_2")), str(TranslationServer.translate("location_cost_chart.names.names_3")), str(TranslationServer.translate("location_cost_chart.names.names_4")), str(TranslationServer.translate("location_cost_chart.names.names_5")), str(TranslationServer.translate("location_cost_chart.names.names_6"))]
const COLORS := [Color("3BC4B0"), Color("F0B44A"), Color("8E9CFF"), Color("E3769C"), Color("A8D46F"), Color("5FB4F0")]
var groups: Dictionary = {}
var total := 0.0

const FONT_SIZE := 12
const ROW := 24.0
const LEGEND_TOP := 49.0
const SWATCH := 10.0 # swatch 6 px + gap 4 px
const GAP := 8.0 # between a name and its amount

func _ready() -> void:
	custom_minimum_size.y = _height(2)
	resized.connect(_relayout)

func set_costs(item: Dictionary) -> void:
	groups = item.get("cost_groups", {})
	total = float(item.get("total_cost_per_t", 0.0))
	_relayout()

## P4a: the amounts are whole silver per tonne (「1,738」).
func amount_text(index: int) -> String:
	return Bar.grouped(str(roundi(float(groups.get(KEYS[index], 0.0)))))

## Two legend columns when every name and amount fits a half width; one
## column otherwise, so no name is cut (P4a).
func columns() -> int:
	var font := get_theme_default_font()
	if font == null or size.x <= 0.0: return 2
	var widest := 0.0
	for index in range(KEYS.size()):
		widest = maxf(widest, SWATCH + font.get_string_size(NAMES[index], HORIZONTAL_ALIGNMENT_LEFT, -1, FONT_SIZE).x + GAP + font.get_string_size(amount_text(index), HORIZONTAL_ALIGNMENT_LEFT, -1, FONT_SIZE).x)
	return 2 if widest <= size.x * 0.5 - 6 else 1

func _height(count: int) -> float:
	return LEGEND_TOP + ceili(float(KEYS.size()) / count) * ROW - 15.0

func _relayout() -> void:
	var height := _height(columns())
	if not is_equal_approx(custom_minimum_size.y, height):
		custom_minimum_size.y = height
	queue_redraw()

func _draw() -> void:
	var font := get_theme_default_font()
	var x := 0.0
	for index in range(KEYS.size()):
		var amount := float(groups.get(KEYS[index], 0.0))
		var width := amount / maxf(total, 0.000001) * size.x
		if width > 0: draw_rect(Rect2(x, 2, width, 26), COLORS[index])
		x += width
	var count := columns()
	var column_width := size.x / count - (6 if count == 2 else 0)
	for index in range(KEYS.size()):
		var y := LEGEND_TOP + (index / count) * ROW
		var left := (index % count) * (size.x * 0.5 + 2)
		var amount := amount_text(index)
		var amount_width := font.get_string_size(amount, HORIZONTAL_ALIGNMENT_LEFT, -1, FONT_SIZE).x
		draw_rect(Rect2(left, y - 9, 6, 6), COLORS[index])
		draw_string(font, Vector2(left + SWATCH, y), NAMES[index], HORIZONTAL_ALIGNMENT_LEFT, maxf(column_width - SWATCH - GAP - amount_width, 1.0), FONT_SIZE, Color("E4EAF1"))
		draw_string(font, Vector2(left + column_width - amount_width, y), amount, HORIZONTAL_ALIGNMENT_LEFT, -1, FONT_SIZE, Color("E4EAF1"))
