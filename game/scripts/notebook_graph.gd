extends Control
## Scatter plot of M4 GraphPoints. No interpolation or hidden-value inference.

const SERIES_COLORS := ["3BC4B0", "F0B44A", "8E9CFF", "E3769C", "A8D46F", "5FB4F0"]
static var UNITS: Dictionary:
	get:
		return {"Count": "", "Kilogram": "kg", "Kelvin": "K", "CubicMetre": "mL", "Ph": "pH",
			"Second": "s", "Pascal": "Pa", "Newton": "N", "MolPerKilogramWater": "mol/kg-water", "Metre": "m", "Watt": "W", "Fraction": str(TranslationServer.translate("notebook_graph.units.fraction")), "Percent": "%",
			"KilogramPerDay": str(TranslationServer.translate("notebook_graph.units.kilogram_per_day")), "ChamberCubicMetre": "m³", "KilogramPerCubicMetre": "g/L", "KilogramPerTonne": "kg/t", "MilligramKohPerGram": "mg KOH/g", "GramPerKilogramLiquor": str(TranslationServer.translate("notebook_graph.units.gram_per_kg_liquor")),
			"Volt": "V", "Ampere": "A", "Coulomb": "C", "Joule": "J", "Ohm": "Ω",
			"TheoreticalStages": str(TranslationServer.translate("notebook_graph.units.theoretical_stages")), "SpecificGravity": "", "MolPerLitre": "mol/L", "KilowattHour": "kWh", "OpticalDensity": "", "Ratio": "",
			"PerSecond": str(TranslationServer.translate("nuc_panel.unit.per_second")), "VoltPerSecond": str(TranslationServer.translate("nuc_panel.unit.volt_per_second"))}
var points: Array = []
var x_unit := ""
var y_unit := ""
var x_title := tr("notebook_graph.x_title.x_title")
var y_title := tr("notebook_graph.y_title.y_title")
var message := tr("notebook_graph.message.message")
var _hit_points: Array = []
var _font := preload("res://assets/fonts/JetBrainsMono.ttf")


func set_series(series: Dictionary, condition: String) -> void:
	points = series.get("points", [])
	x_unit = str(series.get("x_unit", ""))
	y_unit = str(series.get("y_unit", ""))
	x_title = condition
	y_title = {"Ph": "pH", "Kelvin": tr("notebook_graph.set_series.kelvin"), "Kilogram": tr("notebook_graph.set_series.kilogram"), "CubicMetre": tr("notebook_graph.set_series.cubic_metre")}.get(y_unit, tr("notebook_graph.y_title.y_title"))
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
			draw_string(get_theme_default_font(), Vector2(16, 52), tr("notebook_graph.draw.legend"), HORIZONTAL_ALIGNMENT_LEFT, size.x - 32, 14, Color("F0B44A"))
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
		draw_string(get_theme_default_font(), Vector2(16, 52), tr("notebook_graph.draw.legend_2"), HORIZONTAL_ALIGNMENT_LEFT, size.x - 32, 14, Color("F0B44A"))
		return
	var x_axis := nice_axis(x_min, x_max)
	var y_axis := nice_axis(y_min, y_max)
	if x_axis.is_empty() or y_axis.is_empty():
		draw_string(get_theme_default_font(), Vector2(16, 52), tr("notebook_graph.draw.legend_2"), HORIZONTAL_ALIGNMENT_LEFT, size.x - 32, 14, Color("F0B44A"))
		return
	x_min = x_axis.minimum
	x_max = x_axis.maximum
	y_min = y_axis.minimum
	y_max = y_axis.maximum
	for tick in range(x_axis.intervals + 1):
		var value: float = x_min + tick * x_axis.step
		var x := plot.position.x + inverse_lerp(x_min, x_max, value) * plot.size.x
		draw_line(Vector2(x, plot.position.y), Vector2(x, plot.end.y), border, 1)
		draw_string(_font, Vector2(x - 30, plot.end.y + 20), tick_label(value, x_axis.step), HORIZONTAL_ALIGNMENT_CENTER, 60, 12, muted)
	for tick in range(y_axis.intervals + 1):
		var value: float = y_min + tick * y_axis.step
		var y := plot.end.y - inverse_lerp(y_min, y_max, value) * plot.size.y
		draw_line(Vector2(plot.position.x, y), Vector2(plot.end.x, y), border, 1)
		draw_string(_font, Vector2(0, y + 4), tick_label(value, y_axis.step), HORIZONTAL_ALIGNMENT_RIGHT, 60, 12, muted)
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
			return tr("notebook_graph.get_tooltip.text") % [
				int(point.record), int(point.step) + 1,
				display_value(point.x.value, x_unit), display_value(point.x.standard_uncertainty, x_unit), UNITS.get(x_unit, ""),
				display_value(point.y.value, y_unit), display_value(point.y.standard_uncertainty, y_unit), UNITS.get(y_unit, "")]
	return tr("notebook_graph.get_tooltip.text_2")


static func display_value(value: float, unit: String) -> float:
	return value * 1000000.0 if unit == "CubicMetre" else value


static func nice_axis(minimum: float, maximum: float) -> Dictionary:
	# Expand the padded range outwards; never crop measurements or error bars.
	var raw_step := (maximum - minimum) / 4.0
	if not is_finite(raw_step) or raw_step <= 0.0:
		return {}
	var magnitude := pow(10.0, floorf(log(raw_step) / log(10.0)))
	if magnitude <= 0.0 or not is_finite(magnitude):
		return {}
	var fraction := raw_step / magnitude
	var multiple := 10.0
	for candidate: float in [1.0, 2.0, 5.0]:
		if fraction <= candidate or is_equal_approx(fraction, candidate):
			multiple = candidate
			break
	var step := multiple * magnitude
	var lower := floorf(minimum / step) * step
	var upper := ceilf(maximum / step) * step
	var span := upper - lower
	if not is_finite(lower) or not is_finite(upper) or not is_finite(span) or span <= 0.0:
		return {}
	return {"minimum": lower, "maximum": upper, "step": step, "intervals": int(round(span / step))}


static func tick_label(value: float, step: float) -> String:
	# Decimal precision follows the interval so fractional ticks remain distinct.
	if absf(value) < step * 0.001:
		return "0"
	var decimals := clampi(-int(floor(log(step) / log(10.0))), 0, 14)
	return String.num(value, decimals)
