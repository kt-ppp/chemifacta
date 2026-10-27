extends Control
## Scatter plot of M4 GraphPoints. No interpolation or hidden-value inference.

const SERIES_COLORS := ["3BC4B0", "F0B44A", "8E9CFF", "E3769C", "A8D46F", "5FB4F0"]
const UNITS := {"Kilogram": "kg", "Kelvin": "K", "CubicMetre": "mL", "Ph": "pH",
	"Second": "s", "Watt": "W", "Fraction": "割合", "Percent": "%"}
var points: Array = []
var x_unit := ""
var y_unit := ""
var x_title := "条件"
var y_title := "測定値"
var message := "記録と軸を選ぶと、測定値を比較できます。"
var _hit_points: Array = []
var _font := preload("res://assets/fonts/JetBrainsMono.ttf")


func set_series(series: Dictionary, condition: String) -> void:
	points = series.get("points", [])
	x_unit = str(series.get("x_unit", ""))
	y_unit = str(series.get("y_unit", ""))
	x_title = condition
	y_title = {"Ph": "pH", "Kelvin": "温度", "Kilogram": "質量", "CubicMetre": "体積"}.get(y_unit, "測定値")
	message = ""
	queue_redraw()


func clear_plot(reason: String) -> void:
	points = []
	message = reason
	queue_redraw()


func _draw() -> void:
	_hit_points.clear()
	if size.x < 160 or size.y < 120:
		return
	var plot := Rect2(Vector2(68, 28), Vector2(size.x - 88, size.y - 88))
	var border := Color("2E3A48")
	var muted := Color("93A1B0")
	draw_rect(plot, Color("11151B"))
	if points.is_empty():
		draw_string(get_theme_default_font(), Vector2(16, 52), message, HORIZONTAL_ALIGNMENT_LEFT, size.x - 32, 14, muted)
		return
	var x_min := INF
	var x_max := -INF
	var y_min := INF
	var y_max := -INF
	var records: Array = []
	for point: Dictionary in points:
		var x := display_value(point.x.value, x_unit)
		var y := display_value(point.y.value, y_unit)
		var ux := display_value(point.x.standard_uncertainty, x_unit)
		var uy := display_value(point.y.standard_uncertainty, y_unit)
		if not is_finite(x) or not is_finite(y) or not is_finite(ux) or not is_finite(uy):
			draw_string(get_theme_default_font(), Vector2(16, 52), "数値がグラフの表示範囲を超えています。", HORIZONTAL_ALIGNMENT_LEFT, size.x - 32, 14, Color("F0B44A"))
			return
		x_min = minf(x_min, x - ux)
		x_max = maxf(x_max, x + ux)
		y_min = minf(y_min, y - uy)
		y_max = maxf(y_max, y + uy)
		if not records.has(point.record):
			records.append(point.record)
	var x_pad := maxf((x_max - x_min) * 0.1, maxf(absf(x_max) * 0.001, 0.01))
	var y_pad := maxf((y_max - y_min) * 0.1, maxf(absf(y_max) * 0.001, 0.01))
	x_min -= x_pad
	x_max += x_pad
	y_min -= y_pad
	y_max += y_pad
	if not is_finite(x_max - x_min) or not is_finite(y_max - y_min) or x_max <= x_min or y_max <= y_min:
		draw_string(get_theme_default_font(), Vector2(16, 52), "条件の範囲を絞って表示してください。", HORIZONTAL_ALIGNMENT_LEFT, size.x - 32, 14, Color("F0B44A"))
		return
	for tick in range(5):
		var fraction := float(tick) / 4
		var x := plot.position.x + fraction * plot.size.x
		var y := plot.end.y - fraction * plot.size.y
		draw_line(Vector2(x, plot.position.y), Vector2(x, plot.end.y), border, 1)
		draw_line(Vector2(plot.position.x, y), Vector2(plot.end.x, y), border, 1)
		draw_string(_font, Vector2(x - 30, plot.end.y + 20), "%.2f" % lerpf(x_min, x_max, fraction), HORIZONTAL_ALIGNMENT_CENTER, 60, 12, muted)
		draw_string(_font, Vector2(0, y + 4), "%.2f" % lerpf(y_min, y_max, fraction), HORIZONTAL_ALIGNMENT_RIGHT, 60, 12, muted)
	draw_rect(plot, border, false, 1)
	var y_label := "pH" if y_unit == "Ph" else y_title + " / " + str(UNITS.get(y_unit, y_unit))
	draw_string(get_theme_default_font(), Vector2(plot.position.x, 18), y_label, HORIZONTAL_ALIGNMENT_LEFT, plot.size.x, 14, Color("E4EAF1"))
	draw_string(get_theme_default_font(), Vector2(plot.position.x, size.y - 12), x_title + " / " + str(UNITS.get(x_unit, x_unit)), HORIZONTAL_ALIGNMENT_CENTER, plot.size.x, 14, Color("E4EAF1"))
	for point: Dictionary in points:
		var x := display_value(point.x.value, x_unit)
		var y := display_value(point.y.value, y_unit)
		var center := Vector2(plot.position.x + inverse_lerp(x_min, x_max, x) * plot.size.x,
			plot.end.y - inverse_lerp(y_min, y_max, y) * plot.size.y)
		var ux := display_value(point.x.standard_uncertainty, x_unit) / (x_max - x_min) * plot.size.x
		var uy := display_value(point.y.standard_uncertainty, y_unit) / (y_max - y_min) * plot.size.y
		var color := Color(SERIES_COLORS[records.find(point.record) % SERIES_COLORS.size()])
		for direction in [Vector2(ux, 0), Vector2(0, uy)]:
			draw_line(center - direction, center + direction, color, 1.5, true)
			var cap := Vector2(0, 4) if direction.y == 0 else Vector2(4, 0)
			draw_line(center - direction - cap, center - direction + cap, color, 1.5, true)
			draw_line(center + direction - cap, center + direction + cap, color, 1.5, true)
		draw_circle(center, 4, color, true, -1, true)
		_hit_points.append({"position": center, "point": point})


func _get_tooltip(at_position: Vector2) -> String:
	for hit: Dictionary in _hit_points:
		if at_position.distance_to(hit.position) <= 12:
			var point: Dictionary = hit.point
			return "記録 #%d / 操作 %d\nX %.5f ± %.5f %s\nY %.5f ± %.5f %s\n± は標準不確かさ u。上限誤差とは異なります。" % [
				int(point.record), int(point.step) + 1,
				display_value(point.x.value, x_unit), display_value(point.x.standard_uncertainty, x_unit), UNITS.get(x_unit, ""),
				display_value(point.y.value, y_unit), display_value(point.y.standard_uncertainty, y_unit), UNITS.get(y_unit, "")]
	return "誤差棒：標準不確かさ u。補間・平均化は行いません。"


static func display_value(value: float, unit: String) -> float:
	return value * 1000000.0 if unit == "CubicMetre" else value
