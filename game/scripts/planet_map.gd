extends Control
## Flat strategic map of the planet layer (W2). Drawn with Control._draw from
## the native planet DTO only: no images. Drag to pan, wheel to zoom.
signal region_selected(region: int)
const Bar = preload("res://scripts/sandbox_bar.gd")

const BG := Color("11151B")
const LAND := Color("222A35")
const COAST := Color("2E3A48")
const GRID := Color("2E3A48")
const TEXT := Color("E4EAF1")
const MUTED := Color("93A1B0")
const ACCENT := Color("3BC4B0")
const WARNING := Color("F0B44A")
const SEA_ROUTE := Color("5FB4F0")
const RADIUS := 14.0
## Space between a region's circle centre and its label (clear of the ring).
const LABEL_GAP := RADIUS + 12.0
const GRID_KM := 200.0
## Fictional coastline (km, x east / z north) loosely enclosing the regions:
## a gulf opens to the east between the port (2) and the plain (5) and the
## volcanic field (4). Original geography; accuracy is not intended.
const LAND_KM := [
	Vector2(-1080, 180), Vector2(-960, 560), Vector2(-560, 690), Vector2(-120, 640),
	Vector2(320, 720), Vector2(760, 800), Vector2(1120, 760), Vector2(1260, 600),
	Vector2(1180, 470), Vector2(990, 430), Vector2(930, 395), Vector2(860, 410),
	Vector2(760, 360), Vector2(610, 290), Vector2(500, 215), Vector2(445, 150),
	Vector2(380, 90), Vector2(430, 10), Vector2(560, -60), Vector2(760, -110),
	Vector2(900, -200), Vector2(880, -420), Vector2(700, -600), Vector2(420, -720),
	Vector2(60, -760), Vector2(-360, -860), Vector2(-820, -820), Vector2(-1020, -560),
	Vector2(-1100, -180),
]
## Map frame in km: every region and room for the labels to its right.
const FRAME_MIN := Vector2(-980, -720)
const FRAME_MAX := Vector2(1240, 620)

var data: Dictionary = {}
var selected := 0
var zoom := 1.0
var pan := Vector2.ZERO
var _press := Vector2.INF
var _dragged := false


func _ready() -> void:
	clip_contents = true
	mouse_filter = Control.MOUSE_FILTER_STOP
	focus_mode = Control.FOCUS_NONE
	# A non-empty tooltip enables _get_tooltip for the freight markers.
	tooltip_text = " "


func set_data(value: Dictionary, selection: int) -> void:
	data = value
	selected = selection
	queue_redraw()


func _scale() -> float:
	var frame := FRAME_MAX - FRAME_MIN
	return min(size.x / frame.x, size.y / frame.y) * zoom


func to_screen(km: Vector2) -> Vector2:
	var center := (FRAME_MIN + FRAME_MAX) / 2.0
	return size / 2.0 + pan + Vector2(km.x - center.x, center.y - km.y) * _scale()


func region_km(region: Dictionary) -> Vector2:
	return Vector2(float(region.get("x_km", 0)), float(region.get("z_km", 0)))


func _region(number: int) -> Dictionary:
	for region: Dictionary in data.get("regions", []):
		if int(region.region) == number:
			return region
	return {}


func _route(id: int) -> Dictionary:
	for route: Dictionary in data.get("routes", []):
		if int(route.id) == id:
			return route
	return {}


## Points of a route on screen. Sea routes bow southward so a parallel road
## between the same two regions stays readable.
func route_points(route: Dictionary) -> PackedVector2Array:
	var a := to_screen(region_km(_region(int(route.a))))
	var b := to_screen(region_km(_region(int(route.b))))
	var points := PackedVector2Array()
	if route.get("kind") != "sea":
		points.append(a)
		points.append(b)
		return points
	var middle := (a + b) / 2.0
	var normal := (b - a).orthogonal().normalized()
	if normal.y < 0:
		normal = -normal
	var control := middle + normal * a.distance_to(b) * 0.22
	for step in range(25):
		var t := step / 24.0
		points.append(a.lerp(control, t).lerp(control.lerp(b, t), t))
	return points


func point_along(points: PackedVector2Array, fraction: float) -> Vector2:
	var total := 0.0
	for index in range(points.size() - 1):
		total += points[index].distance_to(points[index + 1])
	var target := clampf(fraction, 0.0, 1.0) * total
	for index in range(points.size() - 1):
		var piece := points[index].distance_to(points[index + 1])
		if target <= piece or index == points.size() - 2:
			return points[index].lerp(points[index + 1], 0.0 if piece == 0.0 else clampf(target / piece, 0.0, 1.0))
		target -= piece
	return points[0] if not points.is_empty() else Vector2.ZERO


## A shipment's route oriented from its origin to its destination.
func shipment_points(shipment: Dictionary) -> PackedVector2Array:
	var points := route_points(_route(int(shipment.route)))
	var route := _route(int(shipment.route))
	if int(route.get("a", 0)) != int(shipment.from):
		points.reverse()
	return points


func shipment_position(shipment: Dictionary) -> Vector2:
	var span := float(int(shipment.arrival_day) - int(shipment.departure_day))
	var fraction := 0.0 if span <= 0.0 else (float(data.get("today", 0)) - float(shipment.departure_day)) / span
	var points := shipment_points(shipment)
	# Keep a lot that leaves today (or arrives) visible beside the circles.
	var length := 0.0
	for index in range(points.size() - 1):
		length += points[index].distance_to(points[index + 1])
	var margin := 0.0 if length <= 0.0 else minf(0.5, (RADIUS + 8.0) / length)
	return point_along(points, clampf(fraction, margin, 1.0 - margin))


## Shortest route path from region 1 (distance, then region number), as the
## native expedition quote uses for its distance.
func expedition_path(target: int) -> Array:
	var best := {1: 0.0}
	var previous := {}
	var done := {}
	while true:
		var node := -1
		for candidate: int in best:
			if done.has(candidate): continue
			if node < 0 or best[candidate] < best[node] or (best[candidate] == best[node] and candidate < node):
				node = candidate
		if node < 0: return []
		if node == target: break
		done[node] = true
		for route: Dictionary in data.get("routes", []):
			var other := -1
			if int(route.a) == node: other = int(route.b)
			elif int(route.b) == node: other = int(route.a)
			if other < 0: continue
			var distance: float = best[node] + float(route.distance_km)
			if not best.has(other) or distance < best[other]:
				best[other] = distance
				previous[other] = node
	var path := [target]
	while path[0] != 1:
		path.push_front(previous[path[0]])
	return path


func expedition_position(region: Dictionary) -> Vector2:
	var expedition: Dictionary = region.expedition
	var path := expedition_path(int(region.region))
	var points := PackedVector2Array()
	for number: int in path:
		points.append(to_screen(region_km(_region(number))))
	if points.size() < 2:
		return to_screen(region_km(region))
	var outbound := maxf(1.0, float(expedition.get("outbound_days", 1)))
	var elapsed := float(data.get("today", 0)) - float(expedition.departure_day)
	var back_start := float(int(expedition.arrival_day) - int(expedition.departure_day)) - outbound
	var fraction := elapsed / outbound
	if elapsed >= back_start:
		fraction = 1.0 - (elapsed - back_start) / outbound
	elif elapsed >= outbound:
		fraction = 1.0
	return point_along(points, fraction)


func _draw() -> void:
	draw_rect(Rect2(Vector2.ZERO, size), BG)
	var land := PackedVector2Array()
	for point: Vector2 in LAND_KM:
		land.append(to_screen(point))
	draw_colored_polygon(land, LAND)
	var outline := land.duplicate()
	outline.append(land[0])
	draw_polyline(outline, COAST, 1.0)
	_draw_grid()
	var font := get_theme_default_font()
	for route: Dictionary in data.get("routes", []):
		var points := route_points(route)
		if route.get("kind") == "sea":
			for index in range(0, points.size() - 1, 2):
				draw_line(points[index], points[index + 1], SEA_ROUTE, 2.0)
		else:
			draw_polyline(points, MUTED, 2.0)
	# Day labels sit on their route, moved along it off region labels and
	# earlier day labels (the midpoint first).
	var taken := label_rects(font)
	for route: Dictionary in data.get("routes", []):
		var points := route_points(route)
		var label := tr("planet.route.days") % int(route.days)
		var width := font.get_string_size(label, HORIZONTAL_ALIGNMENT_LEFT, -1, 12).x
		var box := Rect2()
		for fraction: float in [0.5, 0.42, 0.58, 0.34, 0.66, 0.26, 0.74, 0.2, 0.8]:
			var at := point_along(points, fraction)
			box = Rect2(at + Vector2(-width / 2.0 - 3, -9), Vector2(width + 6, 16))
			if not taken.any(func(other: Rect2): return other.intersects(box)):
				break
		taken.append(box)
		draw_rect(box, BG)
		draw_string(font, box.position + Vector2(3, 13), label, HORIZONTAL_ALIGNMENT_LEFT, -1, 12, SEA_ROUTE if route.get("kind") == "sea" else MUTED)
	for shipment: Dictionary in data.get("shipments", []):
		var at := shipment_position(shipment)
		var points := shipment_points(shipment)
		var ahead := point_along(points, 1.0) - point_along(points, 0.0)
		var direction := ahead.normalized() if ahead.length() > 0 else Vector2.RIGHT
		var side := direction.orthogonal()
		draw_colored_polygon(PackedVector2Array([at + direction * 8, at - direction * 6 + side * 6, at - direction * 6 - side * 6]), ACCENT)
	for region: Dictionary in data.get("regions", []):
		if region.get("expedition") is Dictionary:
			var at := expedition_position(region)
			draw_colored_polygon(PackedVector2Array([at + Vector2(0, -7), at + Vector2(6, 0), at + Vector2(0, 7), at + Vector2(-6, 0)]), WARNING)
	for region: Dictionary in data.get("regions", []):
		_draw_region(region, font)


## Screen rectangles of every region's circle and two-line label.
func label_rects(font: Font) -> Array:
	var rects: Array = []
	for region: Dictionary in data.get("regions", []):
		var at := to_screen(region_km(region))
		rects.append(Rect2(at - Vector2(RADIUS + 4, RADIUS + 4), Vector2(2 * RADIUS + 8, 2 * RADIUS + 8)))
		var name := font.get_string_size(tr(str(region.name_key)), HORIZONTAL_ALIGNMENT_LEFT, -1, 14).x
		var city := font.get_string_size(_city_line(region), HORIZONTAL_ALIGNMENT_LEFT, -1, 12).x
		rects.append(Rect2(at + Vector2(LABEL_GAP, -16), Vector2(maxf(name, city) + 2, 36)))
	return rects


func _city_line(region: Dictionary) -> String:
	return tr("planet.map.city") % [tr(str(region.city_name_key)), int(region.population_ten_thousands)]


func _draw_grid() -> void:
	var low := FRAME_MIN - Vector2(2000, 2000)
	var high := FRAME_MAX + Vector2(2000, 2000)
	var x := floorf(low.x / GRID_KM) * GRID_KM
	while x <= high.x:
		draw_line(to_screen(Vector2(x, low.y)), to_screen(Vector2(x, high.y)), GRID, 1.0)
		x += GRID_KM
	var z := floorf(low.y / GRID_KM) * GRID_KM
	while z <= high.y:
		draw_line(to_screen(Vector2(low.x, z)), to_screen(Vector2(high.x, z)), GRID, 1.0)
		z += GRID_KM


func _draw_region(region: Dictionary, font: Font) -> void:
	var at := to_screen(region_km(region))
	var stage := str(region.get("stage", "rumor"))
	var symbol := "？"
	var symbol_color := MUTED
	if stage == "established":
		draw_circle(at, RADIUS, ACCENT)
		symbol = "□"
		symbol_color = BG
	else:
		draw_circle(at, RADIUS, BG)
		draw_arc(at, RADIUS, 0, TAU, 40, WARNING if stage == "surveyed" else MUTED, 2.0)
		if stage == "surveyed":
			symbol = "◇"
			symbol_color = WARNING
	if int(region.region) == selected:
		draw_arc(at, RADIUS + 4, 0, TAU, 44, ACCENT, 2.0)
	var glyph := font.get_string_size(symbol, HORIZONTAL_ALIGNMENT_LEFT, -1, 14)
	draw_string(font, at + Vector2(-glyph.x / 2.0, 5), symbol, HORIZONTAL_ALIGNMENT_LEFT, -1, 14, symbol_color)
	var name := tr(str(region.name_key))
	var city := _city_line(region)
	var origin := at + Vector2(LABEL_GAP, -2)
	# A dark backing keeps route lines from striking through the label.
	var width := maxf(font.get_string_size(name, HORIZONTAL_ALIGNMENT_LEFT, -1, 14).x, font.get_string_size(city, HORIZONTAL_ALIGNMENT_LEFT, -1, 12).x)
	draw_rect(Rect2(origin + Vector2(-4, -15), Vector2(width + 8, 36)), Color(BG, 0.82))
	draw_string_outline(font, origin, name, HORIZONTAL_ALIGNMENT_LEFT, -1, 14, 4, BG)
	draw_string(font, origin, name, HORIZONTAL_ALIGNMENT_LEFT, -1, 14, TEXT)
	draw_string_outline(font, origin + Vector2(0, 16), city, HORIZONTAL_ALIGNMENT_LEFT, -1, 12, 4, BG)
	draw_string(font, origin + Vector2(0, 16), city, HORIZONTAL_ALIGNMENT_LEFT, -1, 12, MUTED)


func region_at(position: Vector2) -> int:
	var best := 0
	var nearest := RADIUS + 6.0
	for region: Dictionary in data.get("regions", []):
		var gap := to_screen(region_km(region)).distance_to(position)
		if gap <= nearest:
			nearest = gap
			best = int(region.region)
	return best


func _gui_input(event: InputEvent) -> void:
	if event is InputEventMouseButton:
		var button := event as InputEventMouseButton
		if button.button_index in [MOUSE_BUTTON_WHEEL_UP, MOUSE_BUTTON_WHEEL_DOWN] and button.pressed:
			zoom_at(button.position, 1.15 if button.button_index == MOUSE_BUTTON_WHEEL_UP else 1.0 / 1.15)
			accept_event()
		elif button.button_index == MOUSE_BUTTON_LEFT:
			if button.pressed:
				_press = button.position
				_dragged = false
			else:
				if not _dragged:
					var region := region_at(button.position)
					if region > 0:
						region_selected.emit(region)
				_press = Vector2.INF
			accept_event()
	elif event is InputEventMouseMotion and _press != Vector2.INF:
		var motion := event as InputEventMouseMotion
		if _dragged or motion.position.distance_to(_press) > 4.0:
			_dragged = true
			pan += motion.relative
			queue_redraw()
		accept_event()


func zoom_at(position: Vector2, factor: float) -> void:
	var next := clampf(zoom * factor, 0.6, 4.0)
	# Keep the point under the cursor fixed while zooming.
	pan = position - size / 2.0 - (position - size / 2.0 - pan) * (next / zoom)
	zoom = next
	queue_redraw()


func _get_tooltip(at_position: Vector2) -> String:
	for shipment: Dictionary in data.get("shipments", []):
		if shipment_position(shipment).distance_to(at_position) <= 10.0:
			var destination := _region(int(shipment.to))
			return tr("planet.map.shipment_tooltip") % [str(shipment.cargo_label), kg_text(float(shipment.kg)), tr(str(destination.get("name_key", ""))), int(shipment.arrival_day)]
	for region: Dictionary in data.get("regions", []):
		if region.get("expedition") is Dictionary and expedition_position(region).distance_to(at_position) <= 10.0:
			return tr("planet.panel.expedition_pending") % int(region.expedition.arrival_day)
	return ""


## Mass for the planet screens: whole kg from 10 kg, two decimals below, digits grouped.
static func kg_text(value: float) -> String:
	return Bar.mass_number(value)
