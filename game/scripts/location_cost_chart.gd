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

func _ready() -> void:
	custom_minimum_size.y = 108
	resized.connect(queue_redraw)

func set_costs(item: Dictionary) -> void:
	groups = item.get("cost_groups", {})
	total = float(item.get("total_cost_per_t", 0.0))
	queue_redraw()

func _draw() -> void:
	var font := get_theme_default_font()
	var x := 0.0
	for index in range(KEYS.size()):
		var amount := float(groups.get(KEYS[index], 0.0))
		var width := amount / maxf(total, 0.000001) * size.x
		if width > 0: draw_rect(Rect2(x, 2, width, 26), COLORS[index])
		x += width
	for index in range(KEYS.size()):
		var y := 49.0 + (index / 2) * 24.0
		var left := (index % 2) * (size.x * 0.5 + 2)
		var column_width := size.x * 0.5 - 6
		draw_rect(Rect2(left, y - 9, 6, 6), COLORS[index])
		draw_string(font, Vector2(left + 10, y), NAMES[index], HORIZONTAL_ALIGNMENT_LEFT, 58, 12, Color("E4EAF1"))
		draw_string(font, Vector2(left + 66, y), Bar.grouped("%.2f" % float(groups.get(KEYS[index],0.0))), HORIZONTAL_ALIGNMENT_RIGHT, column_width - 66, 12, Color("E4EAF1"))
