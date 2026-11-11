extends Control
const Bar = preload("res://scripts/sandbox_bar.gd")
## Fixed quantities/routes: intersection of affine cost lines, not market data.
var branches: Array = []
var current_price := 0.0
var x_max := 100.0
var y_max := 1000.0

func _ready() -> void:
	custom_minimum_size = Vector2(300, 84)
	resized.connect(queue_redraw)

func set_sensitivity(items: Array, price: float) -> void:
	branches = items
	current_price = price
	x_max = maxf(10.0, price * 1.2)
	for branch: Dictionary in branches:
		var crossing: Variant = branch.get("ammonia_price_per_kg")
		if crossing != null and float(crossing) > 0: x_max = maxf(x_max, float(crossing) * 1.2)
	y_max = 1.0
	for branch: Dictionary in branches:
		y_max = maxf(y_max, float(branch.leblanc_cost_per_t) * 1.2)
	# Keep both intersections legible; high-cost lines may leave the plot.
	queue_redraw()

func plot() -> Rect2:
	var left := 48.0
	if not branches.is_empty():
		var label := Bar.grouped("%.0f" % float(branches[0].leblanc_cost_per_t))
		left = maxf(left, get_theme_default_font().get_string_size(label, HORIZONTAL_ALIGNMENT_LEFT, -1, 12).x + 6)
	return Rect2(left, 10, maxf(size.x - left - 16, 1), maxf(size.y - 38, 1))

func _point(price: float, cost: float) -> Vector2:
	var box := plot()
	return Vector2(box.position.x + price / x_max * box.size.x, box.end.y - clampf(cost / y_max, 0, 1) * box.size.y)

func _draw() -> void:
	var box := plot()
	var font := get_theme_default_font()
	draw_string(font, Vector2(0, 9), tr("location_price_chart.draw.legend"), HORIZONTAL_ALIGNMENT_LEFT, 46, 12, Color("93A1B0"))
	draw_rect(box, Color("11151B"))
	for index in range(6):
		var price := x_max * index / 5.0
		var x := _point(price, 0).x
		draw_line(Vector2(x,box.position.y), Vector2(x,box.end.y), Color("2E3A48"))
		var label := Bar.grouped("%.0f" % price)
		var width := maxf(28, font.get_string_size(label, HORIZONTAL_ALIGNMENT_LEFT, -1, 12).x)
		draw_string(font, Vector2(x-width/2,box.end.y+17), label, HORIZONTAL_ALIGNMENT_CENTER, width, 12, Color("93A1B0"))
	for index in range(branches.size()):
		var branch: Dictionary = branches[index]
		var color := Color("8E9CFF") if index == 0 else Color("3BC4B0")
		# LOC1: no ammonia-process line without a recorded recovery.
		if branch.get("solvay_cost_without_ammonia") == null: continue
		var intercept := float(branch.solvay_cost_without_ammonia)
		var slope := float(branch.ammonia_kg_per_t)
		var end_price := minf(x_max, maxf((y_max - intercept) / maxf(slope, 0.000001), 0))
		draw_line(_point(0,intercept),_point(end_price,intercept+slope*end_price),color,2,true)
		var crossing: Variant = branch.get("ammonia_price_per_kg")
		if crossing != null and float(crossing) >= 0 and float(crossing) <= x_max:
			draw_circle(_point(float(crossing),float(branch.leblanc_cost_per_t)),4,color,true,-1,true)
	if not branches.is_empty():
		var old_cost := float(branches[0].leblanc_cost_per_t)
		draw_line(_point(0,old_cost),_point(x_max,old_cost),Color("F0B44A"),2,true)
		draw_string(font, Vector2(0,_point(0,old_cost).y+4), Bar.grouped("%.0f" % old_cost), HORIZONTAL_ALIGNMENT_RIGHT, box.position.x - 6,12,Color("F0B44A"))
	var x := _point(current_price,0).x
	draw_dashed_line(Vector2(x,box.position.y),Vector2(x,box.end.y),Color("E4EAF1"),1,3)
