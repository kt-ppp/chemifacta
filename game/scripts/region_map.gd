extends Control
## M10 map presentation only. Coordinates are metres: +x east, +z south.
## Terrain is row-major (z * side + x); resource overlays read reports only.

signal point_selected(position: Vector2)

const MODES := ["terrain", "geology", "water", "resources", "cities", "environment", "transport"]
## CH1c-2: the air modes of the lead chamber's gases -> [the point's
## sentence, the sentence without an estimate].
const AIR_GASES := {"air_so2": ["region_map.environment_text.so2", "region_map.environment_text.so2_unavailable"], "air_no2": ["region_map.environment_text.no2", "region_map.environment_text.no2_unavailable"]}
static var ENVIRONMENT_NOTE: String:
	get:
		return str(TranslationServer.translate("region_map.environment_note.environment_note"))
const Formula = preload("res://scripts/formula_display.gd")
const Bar = preload("res://scripts/sandbox_bar.gd")
static var SITE_NAMES: Dictionary:
	get:
		return {"CentralLaboratory":str(TranslationServer.translate("region_map.site_names.central_laboratory")),"FieldStation":str(TranslationServer.translate("region_map.site_names.field_station")),"PilotPlant":str(TranslationServer.translate("region_map.site_names.pilot_plant")),"IndustrialPlant":str(TranslationServer.translate("region_map.site_names.industrial_plant"))}
static var GEOLOGY: Dictionary:
	get:
		return {
			"Evaporite": [str(TranslationServer.translate("region_map.geology.text")), Color("C6BE9A")],
			"Alluvium": [str(TranslationServer.translate("region_map.geology.text_2")), Color("8F9A72")],
			"CarbonateHills": [str(TranslationServer.translate("region_map.geology.text_3")), Color("AAB6AB")],
			"CoalBearingSediments": [str(TranslationServer.translate("region_map.geology.text_4")), Color("817461")],
			"Sandstone": [str(TranslationServer.translate("region_map.geology.text_5")), Color("BA946B")],
			"Volcanic": [str(TranslationServer.translate("region_map.geology.text_6")), Color("817D8F")],
			"Granite": [str(TranslationServer.translate("region_map.geology.text_7")), Color("C9A9A6")],
		}
const TEXT := Color("E4EAF1")
const MUTED := Color("93A1B0")
const ACCENT := Color("3BC4B0")
const WARNING := Color("F0B44A")
## PET1b: the brown of the anticline and outcrop marks.
const OIL_BROWN := Color("C8935A")
const WATER := Color("5FB4F0")
## FIX14: the town's water intake (docs/design/fix14-town-intake.md): a blue
## dot of 8 px beside the river, with a short line to it.
const INTAKE := Color("5AA8E6")
const INTAKE_OFFSET := 12.0
const UNKNOWN := Color("51575E")
## FIX13: woodland, channels and the outcrop mark of the 資源の調査 mode.
const FOREST := Color("5CB86A")
const SURVEY_RIVER := Color("6B8C9E")
const OUTCROP := Color("F2E3B3")
## FIX13: [length px, opacity] of a sign's bearing line by its strength.
const SIGN_LINES := {"outcrop": [26.0, 1.0], "near": [22.0, 0.9], "river": [18.0, 0.8], "far": [14.0, 0.6]}
## T1b 交通 (docs/design/transport-infrastructure.md 3): built lines and the
## day's freight. Colours and widths are the design's.
const PIPELINE := Color("5FB4F0")
const WAGONWAY := WARNING
const LINE_WIDTH := 3.0
const FLOW := Color(0.231, 0.769, 0.69, 0.7)
## Rivers stay in the 交通 mode as a muted base, so the blue pipes read apart.
const TRANSPORT_RIVER := Color("56656D")

var mode: String = "terrain":
	set(value):
		if value in MODES:
			mode = value
			queue_redraw()

var _data: Dictionary = {}
var _side := 0
var _spacing := 1.0
var _extent := 0.0
var _elevations := PackedFloat32Array()
var _geology := PackedStringArray()
var _minimum := 0.0
var _maximum := 0.0
var _lake_level := NAN
var _has_lake := false
var _terrain_texture: ImageTexture
var _geology_texture: ImageTexture
var _lake_texture: ImageTexture
var _forest := PackedByteArray()
var _forest_texture: ImageTexture
var _raster_heights := PackedFloat32Array()
var _raster_side := 0
var _selection := Vector2.INF
var _label_boxes: Array[Rect2] = []
var environment_data: Dictionary = {}
var environment_mode := "water"
var water_scale_max := 250.0
## T1b: {lines, flows, ends, quote, start, end} of the shown region.
var transport_data: Dictionary = {}


func _ready() -> void:
	mouse_filter = Control.MOUSE_FILTER_STOP
	texture_filter = CanvasItem.TEXTURE_FILTER_LINEAR
	clip_contents = true
	resized.connect(queue_redraw)


func set_data(dto: Dictionary) -> void:
	# Keep a snapshot: parent refreshes cannot mutate a cached map behind our back.
	_data = dto.duplicate(true)
	var next_side := int(dto.get("side", 0))
	var next_spacing := float(dto.get("spacing_m", 0.0))
	var next_extent := float(dto.get("extent_m", 0.0))
	var heights := PackedFloat32Array(dto.get("elevations_m", []))
	var rocks := PackedStringArray(dto.get("geology", []))
	if next_side < 2 or next_side > 2048 or heights.size() != next_side * next_side \
			or not is_finite(next_spacing) or next_spacing <= 0.0 \
			or not is_finite(next_extent) or next_extent <= 0.0:
		_clear_map()
		return
	for height in heights:
		if not is_finite(height):
			_clear_map()
			return
	var terrain_changed := next_side != _side or next_spacing != _spacing \
		or next_extent != _extent or heights != _elevations
	var geology_changed := terrain_changed or rocks != _geology
	_side = next_side
	_spacing = next_spacing
	_extent = next_extent
	_elevations = heights
	_geology = rocks
	if terrain_changed:
		_build_relief()
	if geology_changed:
		_build_geology()
	var next_level := float(dto.get("lake_level_m", NAN))
	var next_has_lake: bool = not dto.get("lakes", []).is_empty()
	if terrain_changed or next_level != _lake_level or next_has_lake != _has_lake:
		_lake_level = next_level
		_has_lake = next_has_lake
		_build_lake()
	var forest: PackedByteArray = dto.get("forest", PackedByteArray())
	if terrain_changed or forest != _forest:
		_forest = forest
		_forest_texture = forest_texture(forest, _side)
	if _selection.is_finite():
		_selection = _clamp_position(_selection)
	queue_redraw()


func set_mode(next_mode: String) -> void:
	mode = next_mode

func set_environment(dto: Dictionary, key: String) -> void:
	environment_data = dto.duplicate(true)
	environment_mode = key
	water_scale_max = 250.0
	for point: Dictionary in environment_data.get("points", []):
		if not point.get("is_lake", false) and point.get("chloride_mg_l") != null:
			water_scale_max = maxf(water_scale_max, float(point.chloride_mg_l))
	queue_redraw()


## T1b: built lines (`lines_in`), the day's freight per link (regional and
## market lots summed), the points a line may end at, the estimate being
## shown and the chosen ends (Vector2.INF when none).
func set_transport(lines: Array, flows: Array, ends: Array, quote: Dictionary, start: Vector2, end: Vector2) -> void:
	transport_data = {"lines": lines.duplicate(true), "flows": flows.duplicate(true), "ends": ends.duplicate(true),
		"quote": quote.duplicate(true), "start": start, "end": end}
	queue_redraw()


func select_position(pos: Vector2) -> void:
	_selection = _clamp_position(pos) if pos.is_finite() and _extent > 0.0 else Vector2.INF
	queue_redraw()


func legend_text() -> String:
	var text := _mode_legend_text()
	if intake_position().is_finite():
		text += "\n" + tr("region_map.legend_text.town_intake")
	return text


func _mode_legend_text() -> String:
	match mode:
		"environment":
			return (tr("region_map.legend_text.text") if environment_mode == "land" else "") + ENVIRONMENT_NOTE + radon_legend()
		"geology":
			return tr("region_map.legend_text.text_2")
		"water":
			return tr("region_map.legend_text.text_3")
		"resources":
			# MET1d-1.1 / MET1d-2 / CER1d: 「△ 伐採所　□ 炭焼き窯　◆ コークス炉　▲ 高炉
			# ◎ ガラス工房　▽ 石灰窯」.
			return "\n".join([tr("region_map.legend_text.text_4"), tr("region_map.legend_text.forest"),
				tr("region_map.legend_text.signs"), tr("works.legend"), tr("pet.map.legend")])
		"cities":
			return tr("region_map.legend_text.text_5")
		"transport":
			return "\n".join([tr("transport.legend.pipeline"), tr("transport.legend.wagonway"),
				tr("transport.legend.flow"), tr("transport.legend.roads")])
	return tr("region_map.legend_text.text_6") % [_minimum, _maximum]


func location_text(pos: Vector2) -> String:
	if _side < 2 or not pos.is_finite():
		return tr("region_map.location_text.text")
	if not Rect2(Vector2.ZERO, Vector2.ONE * _extent).has_point(pos) \
			and pos != _clamp_position(pos):
		return tr("region_map.location_text.text_2")
	var lines := PackedStringArray([tr("region_map.location_text.lines") % [pos.x / 1000.0, pos.y / 1000.0]])
	if _near_position(pos, intake_position()):
		lines.append(tr("region_map.location_text.town_intake") % RegionWorkspace.city_name())
	if mode == "environment":
		var point := environment_point(pos)
		if point.is_empty():
			lines.append(tr("region_map.location_text.text_3"))
		else:
			lines.append(environment_text(point))
		return "\n".join(lines)
	if mode == "resources":
		var reports := _reports_near(pos)
		if reports.is_empty():
			lines.append(tr("region_map.location_text.text_4"))
			lines.append(tr("region_map.location_text.text_5"))
		for report: Dictionary in reports:
			lines.append(_report_text(report))
		if reports.is_empty():
			for outcrop: Dictionary in _outcrops():
				if _near_position(pos, _position(outcrop)):
					lines.append(tr("region_map.location_text.outcrop"))
					break
		for pending: Variant in _data.get("pending_surveys", []):
			if _near_position(pos, _position(pending)):
				lines.append(tr("region_map.location_text.text_6"))
		return "\n".join(lines)
	var height := _height_at(pos)
	lines.append(tr("region_map.location_text.text_7") % height)
	if mode == "geology":
		lines.append(tr("region_map.location_text.text_8") + _geology_name(_rock_at(pos)))
		lines.append(tr("region_map.location_text.text_9"))
	if mode == "water":
		if is_finite(_lake_level) and height <= _lake_level:
			lines.append(tr("region_map.location_text.text_10") % [_lake_level, _lake_level - height])
		else:
			lines.append(tr("region_map.location_text.text_11"))
		lines.append(tr("region_map.location_text.text_12"))
	for city: Dictionary in _data.get("cities", []):
		if _near_position(pos, _position(city)):
			lines.append(_city_text(city))
	for site: Dictionary in _data.get("sites", []):
		if _regional_factory_at(_position(site)): continue
		if _near_position(pos, _position(site)):
			lines.append(tr("region_map.location_text.text_13") % [str(site.get("id", "—")), str(SITE_NAMES.get(site.get("kind", ""),tr("region_map.location_text.text_14")))])
	for facility: Variant in _data.get("facilities", []):
		if _regional_factory_at(_position(facility)): continue
		if _near_position(pos, _position(facility)):
			lines.append(tr("region_map.location_text.text_15"))
	if _near_position(pos, _position(_data.get("facility_marker"))):
		lines.append(tr("region_map.location_text.text_16"))
	return "\n".join(lines)


func _clear_map() -> void:
	_side = 0
	_extent = 0.0
	_has_lake = false
	_terrain_texture = null
	_geology_texture = null
	_lake_texture = null
	_forest = PackedByteArray()
	_forest_texture = null
	_raster_heights.clear()
	_selection = Vector2.INF
	queue_redraw()


## PERF4: the shaded relief is a function of the height grid and its spacing only;
## it is kept by those (the grid itself is compared, the hash only finds the entry)
## and reused when a map is made again. At most RELIEF_CACHE_LIMIT entries,
## the oldest used dropped.
const RELIEF_CACHE_LIMIT := 3
static var _relief_cache: Dictionary = {}


func _build_relief() -> void:
	var key := "%d|%s|%d" % [_side, _spacing, hash(_elevations)]
	var kept: Dictionary = _relief_cache.get(key, {})
	if not kept.is_empty() and kept.elevations == _elevations:
		_relief_cache.erase(key)
		_relief_cache[key] = kept
		_minimum = kept.minimum
		_maximum = kept.maximum
		_raster_side = kept.raster_side
		_raster_heights = kept.raster_heights
		_terrain_texture = kept.texture
		return
	_make_relief()
	_relief_cache.erase(key)
	_relief_cache[key] = {"elevations": _elevations.duplicate(), "minimum": _minimum, "maximum": _maximum,
		"raster_side": _raster_side, "raster_heights": _raster_heights.duplicate(), "texture": _terrain_texture}
	while _relief_cache.size() > RELIEF_CACHE_LIMIT:
		_relief_cache.erase(_relief_cache.keys()[0])


func _make_relief() -> void:
	_minimum = _elevations[0]
	_maximum = _minimum
	var shades := PackedFloat32Array()
	shades.resize(_elevations.size())
	var light := Vector3(-0.6, -0.7, 1.0).normalized()
	for z in range(_side):
		for x in range(_side):
			var index := z * _side + x
			_minimum = minf(_minimum, _elevations[index])
			_maximum = maxf(_maximum, _elevations[index])
			var west := maxi(0, x - 1)
			var east := mini(_side - 1, x + 1)
			var north := maxi(0, z - 1)
			var south := mini(_side - 1, z + 1)
			var dx := (_elevations[z * _side + east] - _elevations[z * _side + west]) / ((east - west) * _spacing)
			var dz := (_elevations[south * _side + x] - _elevations[north * _side + x]) / ((south - north) * _spacing)
			# Cartographic exaggeration changes light only, never the terrain data.
			shades[index] = clampf(0.54 + Vector3(-dx * 8.0, -dz * 8.0, 1.0).normalized().dot(light) * 0.54, 0.40, 1.08)
	_raster_side = clampi((_side - 1) * 2 + 1, 129, 513)
	_raster_heights.resize(_raster_side * _raster_side)
	var image := Image.create(_raster_side, _raster_side, false, Image.FORMAT_RGB8)
	var span := maxf(_maximum - _minimum, 1.0)
	for y in range(_raster_side):
		for x in range(_raster_side):
			var grid := Vector2(x, y) * float(_side - 1) / float(_raster_side - 1)
			var height := _interpolate(_elevations, grid)
			_raster_heights[y * _raster_side + x] = height
			var color := _hypsometric((height - _minimum) / span)
			var shade := _interpolate(shades, grid)
			image.set_pixel(x, y, Color(color.r * shade, color.g * shade, color.b * shade))
	_terrain_texture = ImageTexture.create_from_image(image)


func _build_geology() -> void:
	var image := Image.create(_side, _side, false, Image.FORMAT_RGB8)
	# PERF4: GEOLOGY is a getter that builds its translated table on every call;
	# take it once, not once per pixel.
	var geology := GEOLOGY
	for z in range(_side):
		for x in range(_side):
			var index := z * _side + x
			var rock := _geology[index] if index < _geology.size() else ""
			var color: Color = geology[rock][1] if geology.has(rock) else UNKNOWN
			image.set_pixel(x, z, color)
	_geology_texture = ImageTexture.create_from_image(image)


func _build_lake() -> void:
	_lake_texture = null
	if not is_finite(_lake_level) or _data.get("lakes", []).is_empty() or _raster_heights.is_empty():
		return
	# M10 is one closed basin, with a scalar current lake level. This mask is a
	# visual interpolation, not a replacement for Rust's cell-volume accounting.
	var image := Image.create(_raster_side, _raster_side, false, Image.FORMAT_RGBA8)
	for y in range(_raster_side):
		for x in range(_raster_side):
			var depth := _lake_level - _raster_heights[y * _raster_side + x]
			if depth >= 0.0:
				var color := Color("6CA5AF").lerp(Color("294F67"), clampf(depth / 40.0, 0.0, 1.0))
				image.set_pixel(x, y, color)
	_lake_texture = ImageTexture.create_from_image(image)


## FIX13: one pixel per terrain cell (the cell at x, z covers [x, x+1) × [z, z+1)
## grid steps), more opaque with more woodland. Null without data.
static func forest_texture(shares: PackedByteArray, side: int) -> ImageTexture:
	if side < 2 or shares.size() != side * side:
		return null
	var image := Image.create(side - 1, side - 1, false, Image.FORMAT_RGBA8)
	for z in range(side - 1):
		for x in range(side - 1):
			var share := shares[z * side + x]
			if share > 0:
				image.set_pixel(x, z, Color(FOREST, clampf(0.45 + share / 100.0, 0.0, 0.9)))
	return ImageTexture.create_from_image(image)


func _hypsometric(t: float) -> Color:
	if t < 0.18:
		return Color("ADB59A").lerp(Color("C0B894"), t / 0.18)
	if t < 0.52:
		return Color("C0B894").lerp(Color("B69D78"), (t - 0.18) / 0.34)
	if t < 0.80:
		return Color("B69D78").lerp(Color("92846E"), (t - 0.52) / 0.28)
	return Color("92846E").lerp(Color("C0BFB4"), (t - 0.80) / 0.20)


func _interpolate(values: PackedFloat32Array, grid: Vector2) -> float:
	var x := clampi(int(grid.x), 0, _side - 2)
	var z := clampi(int(grid.y), 0, _side - 2)
	var tx := clampf(grid.x - x, 0.0, 1.0)
	var tz := clampf(grid.y - z, 0.0, 1.0)
	return lerpf(lerpf(values[z * _side + x], values[z * _side + x + 1], tx),
		lerpf(values[(z + 1) * _side + x], values[(z + 1) * _side + x + 1], tx), tz)


func _height_at(pos: Vector2) -> float:
	return _interpolate(_elevations, _clamp_position(pos) / _extent * float(_side - 1))


func _rock_at(pos: Vector2) -> String:
	var grid := _clamp_position(pos) / _extent * float(_side - 1)
	var index := clampi(roundi(grid.y), 0, _side - 1) * _side + clampi(roundi(grid.x), 0, _side - 1)
	return _geology[index] if index < _geology.size() else ""


func _geology_name(rock: String) -> String:
	return str(GEOLOGY[rock][0]) if GEOLOGY.has(rock) else tr("region_map.geology_name.text")


func _map_rect() -> Rect2:
	var available := Vector2(maxf(size.x - 76.0, 0.0), maxf(size.y - 92.0, 0.0))
	var edge := minf(available.x, available.y)
	return Rect2(Vector2(52.0, 32.0) + (available - Vector2.ONE * edge) * 0.5, Vector2.ONE * edge)


func _screen(pos: Vector2) -> Vector2:
	var map := _map_rect()
	return map.position + pos / _extent * map.size


func _clamp_position(pos: Vector2) -> Vector2:
	return Vector2(clampf(pos.x, 0.0, _extent), clampf(pos.y, 0.0, _extent))


func _position(value: Variant) -> Vector2:
	if value is Vector2:
		return value
	if value is Dictionary:
		if value.has("x_m") and value.has("z_m"):
			return Vector2(float(value.x_m), float(value.z_m))
		if value.has("position"):
			return _position(value.position)
	return Vector2.INF


func _on_map(pos: Vector2) -> bool:
	return pos.is_finite() and pos.x >= 0.0 and pos.y >= 0.0 and pos.x <= _extent and pos.y <= _extent


func _near_position(pos: Vector2, other: Vector2) -> bool:
	return other.is_finite() and pos.distance_to(other) <= maxf(_extent / maxf(_map_rect().size.x, 1.0) * 12.0, 0.01)


func _draw() -> void:
	draw_rect(Rect2(Vector2.ZERO, size), Color("11151B"))
	_label_boxes.clear()
	if _side < 2 or _map_rect().size.x < 64.0:
		draw_string(get_theme_default_font(), Vector2(16, 32), tr("region_map.draw.legend"), HORIZONTAL_ALIGNMENT_LEFT, maxf(size.x - 32, 0), 14, MUTED)
		return
	var map := _map_rect()
	if mode == "resources":
		draw_rect(map, UNKNOWN)
		# FIX13: woodland and water are public cartography, not survey results.
		if _forest_texture != null:
			draw_texture_rect(_forest_texture, map, false)
		_draw_rivers()
		if _lake_texture != null:
			draw_texture_rect(_lake_texture, map, false, Color(1, 1, 1, 0.75))
	else:
		var base: ImageTexture = _geology_texture if mode == "geology" else _terrain_texture
		if base != null:
			draw_texture_rect(base, map, false, Color("87959D") if mode in ["water", "transport"] else Color.WHITE)
		_draw_rivers()
		if _lake_texture != null:
			draw_texture_rect(_lake_texture, map, false)
	_draw_grid(map)
	_label_boxes.append(Rect2(map.position + Vector2(map.size.x - 43, 14), Vector2(30, 55)))
	if mode == "transport": _draw_transport()
	# The labels keep clear of the intake's dot.
	if _on_map(intake_position()):
		_label_boxes.append(Rect2(intake_mark() - Vector2(6, 6), Vector2(12, 12)))
	if mode == "resources":
		_draw_reports()
	else:
		_draw_settlements()
	_draw_intake()
	if mode == "transport": _draw_line_ends()
	if mode == "environment": _draw_environment()
	_draw_selection()
	_draw_frame(map)


func _draw_grid(map: Rect2) -> void:
	var step := _nice_step(_extent / 5.0)
	var distance := 0.0
	while distance <= _extent + 0.001:
		var fraction := distance / _extent
		var x := map.position.x + map.size.x * fraction
		var y := map.position.y + map.size.y * fraction
		var grid_color := Color(0.08, 0.12, 0.16, 0.22)
		draw_line(Vector2(x, map.position.y), Vector2(x, map.end.y), grid_color, 1.0)
		draw_line(Vector2(map.position.x, y), Vector2(map.end.x, y), grid_color, 1.0)
		var text := String.num(distance / 1000.0, 1).trim_suffix(".0")
		draw_string(get_theme_default_font(), Vector2(x - 20, map.position.y - 10), text, HORIZONTAL_ALIGNMENT_CENTER, 40, 12, MUTED)
		draw_string(get_theme_default_font(), Vector2(map.position.x - 48, y + 4), text, HORIZONTAL_ALIGNMENT_RIGHT, 36, 12, MUTED)
		distance += step


func _draw_rivers() -> void:
	for river: Dictionary in _data.get("rivers", []):
		var points := PackedVector2Array()
		for raw: Variant in river.get("path", []):
			var pos := _position(raw)
			if _on_map(pos):
				points.append(_screen(pos))
		if points.size() < 2:
			continue
		if mode == "transport":
			draw_polyline(points, TRANSPORT_RIVER, 1.5, true)
			continue
		if mode == "resources":
			draw_polyline(points, SURVEY_RIVER, 1.0, true)
			continue
		draw_polyline(points, Color("244457"), 4.0, true)
		draw_polyline(points, WATER if mode == "water" else Color("7DB2C3"), 2.0, true)
		if mode == "water":
			var travelled := 0.0
			for index in range(1, points.size()):
				var delta := points[index] - points[index - 1]
				travelled += delta.length()
				if travelled >= 60.0 and delta.length() > 0.1:
					var tip := points[index]
					var direction := delta.normalized()
					var wing := direction.orthogonal() * 4.0
					draw_line(tip, tip - direction * 8.0 + wing, TEXT, 1.5, true)
					draw_line(tip, tip - direction * 8.0 - wing, TEXT, 1.5, true)
					travelled = 0.0


func _draw_settlements() -> void:
	var facility_marker := _position(_data.get("facility_marker"))
	if _on_map(facility_marker):
		_draw_diamond(_screen(facility_marker), ACCENT)
		_place_label(_screen(facility_marker), tr("region_map.draw_settlements.label"), ACCENT)
	for city: Dictionary in _data.get("cities", []):
		var pos := _position(city)
		if not _on_map(pos):
			continue
		var center := _screen(pos)
		draw_circle(center, 7, Color("11151B"), true, -1, true)
		draw_circle(center, 5, WARNING, false, 2.0, true)
		var label := tr("region_map.draw_settlements.label_2") % str(city.get("id", "—"))
		if mode == "cities":
			label += tr("region_map.draw_settlements.text") % Bar.grouped(str(int(city.get("population", 0))))
		_place_label(center, label, WARNING)
	for site: Dictionary in _data.get("sites", []):
		var pos := _position(site)
		if _regional_factory_at(pos): continue
		if pos == facility_marker:
			continue
		if not _on_map(pos):
			continue
		var center := _screen(pos)
		draw_rect(Rect2(center - Vector2(6, 6), Vector2(12, 12)), Color("11151B"))
		draw_rect(Rect2(center - Vector2(4, 4), Vector2(8, 8)), ACCENT, false, 2.0)
		_place_label(center, tr("region_map.draw_settlements.label_3") % str(site.get("id", "—")), ACCENT)
	for facility: Variant in _data.get("facilities", []):
		var pos := _position(facility)
		if _regional_factory_at(pos): continue
		if pos == facility_marker:
			continue
		if _on_map(pos):
			_draw_diamond(_screen(pos), TEXT)
			if mode == "cities": _place_label(_screen(pos), tr("region_map.draw_settlements.label_4"), TEXT)
	for factory: Dictionary in _data.get("regional_factories", []):
		var pos := _position(factory)
		if _on_map(pos):
			_draw_diamond(_screen(pos), ACCENT)
			_place_label(_screen(pos), tr("region_map.draw_settlements.label_5") + factory_method_name(factory), ACCENT)


## FIX14: the town's intake on the river, or Vector2.INF.
func intake_position() -> Vector2:
	return _position(_data.get("intake", {}))


## Screen centre of the intake's dot: beside the river, on the town's side.
func intake_mark() -> Vector2:
	var at := _screen(intake_position())
	var flow := _screen(_position(_data.intake.get("downstream"))) - at
	var side := flow.orthogonal().normalized() if flow.length() > 0.01 else Vector2.UP
	var cities: Array = _data.get("cities", [])
	if not cities.is_empty() and side.dot(_screen(_position(cities[0])) - at) < 0.0:
		side = -side
	return at + side * INTAKE_OFFSET


func _draw_intake() -> void:
	if not _on_map(intake_position()):
		return
	var at := _screen(intake_position())
	var center := intake_mark()
	draw_line(center, at, Color("11151B"), 4.0, true)
	draw_line(center, at, INTAKE, 2.0, true)
	draw_circle(center, 5.5, Color("11151B"), true, -1, true)
	draw_circle(center, 4.0, INTAKE, true, -1, true)


## FIX13: the outcrops the reports have seen, one per point.
func _outcrops() -> Array:
	var result: Array = []
	for report: Dictionary in _data.get("knowledge", []):
		for sign_seen: Dictionary in report.get("signs", []):
			var outcrop: Variant = sign_seen.get("outcrop")
			if outcrop is Dictionary and not result.has(outcrop):
				result.append(outcrop)
	return result


## FIX13: a short line from each sampling point towards each sign, and a × at
## each outcrop.
func _draw_signs() -> void:
	for report: Dictionary in _data.get("knowledge", []):
		var pos := _position(report)
		if not _on_map(pos):
			continue
		var center := _screen(pos)
		for sign_seen: Dictionary in report.get("signs", []):
			var style: Array = SIGN_LINES.get(str(sign_seen.get("level", "")), SIGN_LINES.far)
			# Bearings are eighths of a turn clockwise from north (map up).
			var direction := Vector2.from_angle(TAU * int(sign_seen.get("bearing", 0)) / 8.0 - PI * 0.5)
			var tip := center + direction * float(style[0])
			var color := Color(TEXT, float(style[1]))
			var wing := direction.orthogonal() * 3.5
			draw_line(center + direction * 5.0, tip, Color("11151B"), 4.0, true)
			draw_line(center + direction * 5.0, tip, color, 2.0, true)
			draw_line(tip, tip - direction * 6.0 + wing, color, 2.0, true)
			draw_line(tip, tip - direction * 6.0 - wing, color, 2.0, true)
	for outcrop: Dictionary in _outcrops():
		var pos := _position(outcrop)
		if not _on_map(pos):
			continue
		var center := _screen(pos)
		for diagonal: Vector2 in [Vector2(5, 5), Vector2(5, -5)]:
			draw_line(center - diagonal, center + diagonal, Color("11151B"), 5.0, true)
			draw_line(center - diagonal, center + diagonal, OUTCROP, 2.0, true)


func _draw_reports() -> void:
	_draw_signs()
	for report: Dictionary in _data.get("knowledge", []):
		var pos := _position(report)
		if not _on_map(pos):
			continue
		var center := _screen(pos)
		var radius := maxf(float(report.get("radius_m", 0.0)), 0.0)
		if radius > 0.0:
			# An outline shows the explicit report area, never an invented deposit.
			var screen_radius := radius / _extent * _map_rect().size.x
			for index in range(64):
				var start := center + Vector2.from_angle(TAU * index / 64.0) * screen_radius
				var end := center + Vector2.from_angle(TAU * (index + 1) / 64.0) * screen_radius
				if _map_rect().has_point(start) and _map_rect().has_point(end):
					draw_line(start, end, Color(0.23, 0.77, 0.69, 0.6), 1.0, true)
		draw_circle(center, 7, Color("11151B"), true, -1, true)
		draw_circle(center, 4, ACCENT, true, -1, true)
		var label := tr("region_map.draw_reports.label") % [str(report.get("id", "—")), _number(radius)]
		var measurements: Array = report.get("measurements", [])
		if not measurements.is_empty():
			label += "\n" + _measurement_text(measurements[0])
		_place_label(center, label, ACCENT)
	for pending: Variant in _data.get("pending_surveys", []):
		var pos := _position(pending)
		if _on_map(pos):
			_draw_diamond(_screen(pos), WARNING)
			_place_label(_screen(pos), tr("region_map.draw_reports.label_2"), WARNING)
	# MINE1b: a mine is the facility's ◇ with the accent (green) frame.
	for mine: Variant in _data.get("mines", []):
		var pos := _position(mine)
		if _on_map(pos):
			var center := _screen(pos)
			draw_colored_polygon(PackedVector2Array([center + Vector2(0, -8), center + Vector2(8, 0), center + Vector2(0, 8), center + Vector2(-8, 0)]), Color("11151B"))
			_draw_diamond(center, ACCENT)
	for works: Variant in _data.get("works", []):
		var pos := _position(works)
		if _on_map(pos):
			var kind := str((works as Dictionary).get("kind", ""))
			# ELEC2d: a power house stands in its loads' cell: its ☆ moves
			# aside so both marks show. HP1d: an ammonia works stands in its
			# electrolysis works' cell: its ◩ moves to the other side.
			var shift := Vector2(-15, -9) if kind == "power_house" and _shares_point(pos) else Vector2.ZERO
			if kind == "ammonia_works" and _shares_cell(pos, "chlor_alkali_works"): shift = Vector2(15, -9)
			# HP1e-2: a nitric works beside the ammonia or electrolysis works
			# of its cell shows its ■ below them.
			if kind == "nitric_works" and (_shares_cell(pos, "ammonia_works") or _shares_cell(pos, "chlor_alkali_works")): shift = Vector2(0, 15)
			# PET1d: a retort works at its pit (or a refinery at a well) shows
			# its mark beside the pit's or well's; the two together, apart.
			if kind in ["shale_retort_works", "refinery"] and _shares_oil_mark(pos): shift = Vector2(15, -9)
			if kind == "refinery" and _shares_cell(pos, "shale_retort_works"): shift += Vector2(0, 15)
			# ORG1f-2: a tar distillery beside its coke ovens shows its ▼ aside,
			# an alizarin works beside either its ✚ below.
			if kind == "tar_distillery" and _shares_cell(pos, "coke_ovens"): shift = Vector2(15, -9)
			if kind == "alizarin_works" and (_shares_cell(pos, "tar_distillery") or _shares_cell(pos, "coke_ovens")): shift = Vector2(0, 15)
			_draw_works_mark(_screen(pos) + shift, kind)
	_draw_petroleum()


## PET1b (docs/design/pet1b-screens.md): what the player knows of the
## region's oil (a `petroleum_in` reply) as map marks, in drawing order: the
## anticlines of every map in hand (each with its estimated radius), the
## outcrops of beds without a pit, boreholes without a well, wells and pits.
static func petroleum_marks(oil: Dictionary) -> Array:
	var marks: Array = []
	var known: Dictionary = oil.get("known", {})
	var drawn := {}
	for sheet: Dictionary in known.get("maps", []):
		var found: Variant = sheet.get("result")
		if not found is Dictionary: continue
		for fold: Dictionary in found.get("anticlines", []):
			var at := _mark_position(fold)
			# The same map drawn again gives the same estimate: draw it once.
			var key := "%s %d" % [str(at), int(fold.radius_m)]
			if drawn.has(key): continue
			drawn[key] = true
			marks.append({"kind": "anticline", "position": at, "radius_m": float(fold.radius_m)})
	for bed: Dictionary in known.get("beds", []):
		if bed.get("pit_id") == null:
			marks.append({"kind": "outcrop", "position": _mark_position(bed)})
	for hole: Dictionary in known.get("holes", []):
		if hole.get("well_id") == null:
			marks.append({"kind": "hole", "position": _mark_position(hole)})
	for well: Dictionary in oil.get("wells", []):
		marks.append({"kind": "well", "position": _mark_position(well)})
	for pit: Dictionary in oil.get("pits", []):
		marks.append({"kind": "pit", "position": _mark_position(pit)})
	return marks


static func _mark_position(item: Dictionary) -> Vector2:
	var p: Dictionary = item.get("position", {})
	return Vector2(float(p.get("x_m", 0)), float(p.get("z_m", 0)))


func _draw_petroleum() -> void:
	var marks := petroleum_marks(_data.get("oil", {}))
	var others: Array[Vector2] = []
	for mark: Dictionary in marks:
		if str(mark.kind) != "anticline" and _on_map(mark.position):
			others.append(_screen(mark.position))
	for mark: Dictionary in marks:
		var pos: Vector2 = mark.position
		if not _on_map(pos): continue
		var center := _screen(pos)
		if str(mark.kind) == "anticline":
			_draw_estimate_circle(center, float(mark.radius_m) / _extent * _map_rect().size.x)
			center = arch_position(center, others)
		_draw_oil_mark(center, str(mark.kind))


## Where the ∩ of an anticline estimated at `anchor` (px) is drawn: under a
## borehole, well, pit or outcrop it moves aside to 17 px from the nearest
## one (as the ☆ power house does); the dashed circle stays at the estimate.
static func arch_position(anchor: Vector2, others: Array[Vector2]) -> Vector2:
	var nearest := Vector2.INF
	for other: Vector2 in others:
		if anchor.distance_to(other) < anchor.distance_to(nearest):
			nearest = other
	if not nearest.is_finite() or anchor.distance_to(nearest) >= 15.0:
		return anchor
	var away := anchor - nearest
	var direction := away.normalized() if away.length() > 0.5 else Vector2(-15, -9).normalized()
	return nearest + direction * 17.0


## An anticline's estimated range: a dashed circle.
func _draw_estimate_circle(center: Vector2, radius: float) -> void:
	var count := maxi(8, roundi(TAU * radius / 9.0))
	var map := _map_rect()
	for index in range(count):
		var from := TAU * index / count
		var to := from + TAU * 0.55 / count
		if not map.has_point(center + Vector2.from_angle((from + to) * 0.5) * radius): continue
		draw_arc(center, radius, from, to, 4, Color("11151B"), 3.5, true)
		draw_arc(center, radius, from, to, 4, OIL_BROWN, 1.5, true)


## 「∩ 背斜」「≡ 露頭」 in brown; 「⊙ 試掘の穴」「⊕ 油井」「▣ 採掘場」 in the
## accent colour of the player's works; each on a dark edge as the ◇.
func _draw_oil_mark(center: Vector2, kind: String) -> void:
	var edge := Color("11151B")
	match kind:
		"anticline":
			var arch := PackedVector2Array([center + Vector2(-5, 6)])
			for index in range(9):
				arch.append(center + Vector2(0, -1) + Vector2.from_angle(PI + PI * index / 8.0) * 5.0)
			arch.append(center + Vector2(5, 6))
			draw_polyline(arch, edge, 5.0, true)
			draw_polyline(arch, OIL_BROWN, 2.0, true)
		"outcrop":
			for y: float in [-4.0, 0.0, 4.0]:
				draw_line(center + Vector2(-7, y), center + Vector2(7, y), edge, 4.0, true)
			for y: float in [-4.0, 0.0, 4.0]:
				draw_line(center + Vector2(-6, y), center + Vector2(6, y), OIL_BROWN, 1.8, true)
		"hole":
			draw_arc(center, 6.0, 0.0, TAU, 24, edge, 5.0, true)
			draw_arc(center, 6.0, 0.0, TAU, 24, ACCENT, 1.6, true)
			draw_circle(center, 3.2, edge, true, -1, true)
			draw_circle(center, 2.0, ACCENT, true, -1, true)
		"well":
			draw_circle(center, 9.0, edge, true, -1, true)
			draw_arc(center, 7.0, 0.0, TAU, 28, ACCENT, 1.6, true)
			draw_line(center + Vector2(-7, 0), center + Vector2(7, 0), ACCENT, 1.6, true)
			draw_line(center + Vector2(0, -7), center + Vector2(0, 7), ACCENT, 1.6, true)
		"pit":
			draw_rect(Rect2(center - Vector2(8, 8), Vector2(16, 16)), edge)
			draw_rect(Rect2(center - Vector2(6, 6), Vector2(12, 12)), ACCENT, false, 1.6)
			draw_rect(Rect2(center - Vector2(3, 3), Vector2(6, 6)), ACCENT)


## Whether another works than a power house lies within a terrain cell of `pos`.
func _shares_point(pos: Vector2) -> bool:
	for works: Variant in _data.get("works", []):
		if str((works as Dictionary).get("kind", "")) != "power_house" and _position(works).distance_to(pos) < 250.0:
			return true
	return false


## HP1d: a works of `kind` within a 250 m terrain cell of `pos` (at most
## the cell's diagonal away).
func _shares_cell(pos: Vector2, kind: String) -> bool:
	for works: Variant in _data.get("works", []):
		if str((works as Dictionary).get("kind", "")) == kind and _position(works).distance_to(pos) < 354.0:
			return true
	return false


## PET1d: a borehole, well or pit within a 250 m cell of `pos`.
func _shares_oil_mark(pos: Vector2) -> bool:
	for mark: Dictionary in petroleum_marks(_data.get("oil", {})):
		if str(mark.kind) in ["hole", "well", "pit"] and (mark.position as Vector2).distance_to(pos) < 354.0:
			return true
	return false


## MET1d-1.1: a works' mark beside the mines' ◇: △ logging camp, □ charcoal
## kiln, ◆ coke ovens, ▲ blast furnace (MET1d-2) (accent colour, dark edge as
## the ◇).
func _draw_works_mark(center: Vector2, kind: String) -> void:
	var points: PackedVector2Array
	match kind:
		"logging_camp":
			points = PackedVector2Array([center + Vector2(0, -7), center + Vector2(7, 5), center + Vector2(-7, 5), center + Vector2(0, -7)])
		"charcoal_kiln":
			points = PackedVector2Array([center + Vector2(-6, -6), center + Vector2(6, -6), center + Vector2(6, 6), center + Vector2(-6, 6), center + Vector2(-6, -6)])
		"lime_kiln":
			# CER1d: ▽ lime kiln (as the camp's △, upside down).
			points = PackedVector2Array([center + Vector2(0, 7), center + Vector2(7, -5), center + Vector2(-7, -5), center + Vector2(0, 7)])
		"porcelain_kiln":
			# GEO1d-5: ☖ the porcelain kiln (the aluminium works' ☗, in outline).
			points = PackedVector2Array([center + Vector2(0, -8), center + Vector2(5.5, -4), center + Vector2(7.5, 7), center + Vector2(-7.5, 7), center + Vector2(-5.5, -4), center + Vector2(0, -8)])
		"superphosphate_works":
			# ACID2d-1: ◁ superphosphate works.
			points = PackedVector2Array([center + Vector2(-7, 0), center + Vector2(6, -6), center + Vector2(6, 6), center + Vector2(-7, 0)])
		"ammonium_sulfate_works":
			# ACID2d-2: ▷ ammonium sulfate works.
			points = PackedVector2Array([center + Vector2(7, 0), center + Vector2(-6, -6), center + Vector2(-6, 6), center + Vector2(7, 0)])
		_:
			points = PackedVector2Array([center + Vector2(0, -7), center + Vector2(7, 0), center + Vector2(0, 7), center + Vector2(-7, 0), center + Vector2(0, -7)])
	if kind == "accumulator_works" or kind == "chlorosilane_works":
		# ADV1S: ∥ accumulator works (two plates), ⊖ chlorosilane works (a ring and a
		# level bar). ⊕ is the oil well's mark.
		if kind == "accumulator_works":
			draw_rect(Rect2(center - Vector2(7.5, 8.5), Vector2(15, 17)), Color("11151B"))
			for side in [-3.0, 3.0]:
				draw_line(center + Vector2(side, -6.5), center + Vector2(side, 6.5), ACCENT, 2.2, true)
			return
		draw_circle(center, 8.5, Color("11151B"))
		draw_arc(center, 6.5, 0.0, TAU, 24, ACCENT, 1.6, true)
		draw_line(center + Vector2(-6.5, 0), center + Vector2(6.5, 0), ACCENT, 1.4, true)
		return
	if kind == "photo_works":
		# ADV1S: ▱ photographic paper works (a leaning sheet).
		draw_colored_polygon(PackedVector2Array([center + Vector2(-6, -8), center + Vector2(11, -8), center + Vector2(6, 8), center + Vector2(-11, 8)]), Color("11151B"))
		draw_polyline(PackedVector2Array([center + Vector2(-4.5, -6), center + Vector2(8.5, -6), center + Vector2(4.5, 6), center + Vector2(-8.5, 6), center + Vector2(-4.5, -6)]), ACCENT, 1.6, true)
		return
	if kind == "silicon_furnace_works":
		# ADV1S: ⬚ silicon furnace (a dashed square). ▣ is the oil field's quarry.
		draw_rect(Rect2(center - Vector2(8.5, 8.5), Vector2(17, 17)), Color("11151B"))
		var corners := [Vector2(-6.5, -6.5), Vector2(6.5, -6.5), Vector2(6.5, 6.5), Vector2(-6.5, 6.5)]
		for index in range(4):
			draw_dashed_line(center + corners[index], center + corners[(index + 1) % 4], ACCENT, 1.8, 3.2)
		return
	if kind == "power_house":
		# ELEC2d: ☆ power house.
		var star := PackedVector2Array()
		for index in range(11):
			var radius := 9.0 if index % 2 == 0 else 3.8
			star.append(center + Vector2.from_angle(-PI / 2.0 + PI * index / 5.0) * radius)
		draw_polyline(star, Color("11151B"), 4.5, true)
		draw_polyline(star, ACCENT, 1.6, true)
		return
	if kind == "powder_magazine":
		# ACID2e: ★ powder magazine (filled 5-point star matching power_house's ☆).
		var outer := PackedVector2Array()
		var inner := PackedVector2Array()
		for index in range(10):
			var angle := -PI / 2.0 + PI * index / 5.0
			var r_in := 7.8 if index % 2 == 0 else 3.4
			var r_out := 9.5 if index % 2 == 0 else 4.3
			inner.append(center + Vector2.from_angle(angle) * r_in)
			outer.append(center + Vector2.from_angle(angle) * r_out)
		draw_colored_polygon(outer, Color("11151B"))
		draw_colored_polygon(inner, ACCENT)
		return
	if kind == "ammonia_works":
		# HP1d, TXT2: ◩ ammonia synthesis works (a square with its upper-left
		# half filled; it was a hexagon, which the bundled fonts lack).
		draw_rect(Rect2(center - Vector2(8.5, 8.5), Vector2(17, 17)), Color("11151B"))
		draw_rect(Rect2(center - Vector2(6.5, 6.5), Vector2(13, 13)), ACCENT, false, 1.6)
		draw_colored_polygon(PackedVector2Array([center + Vector2(-6.5, -6.5), center + Vector2(6.5, -6.5), center + Vector2(-6.5, 6.5)]), ACCENT)
		return
	if kind == "refinery":
		# PET1d: ▦ refinery (a square divided into nine).
		draw_rect(Rect2(center - Vector2(8.5, 8.5), Vector2(17, 17)), Color("11151B"))
		draw_rect(Rect2(center - Vector2(6.5, 6.5), Vector2(13, 13)), ACCENT, false, 1.6)
		for at: float in [-2.2, 2.2]:
			draw_line(center + Vector2(at, -6.5), center + Vector2(at, 6.5), ACCENT, 1.4, true)
			draw_line(center + Vector2(-6.5, at), center + Vector2(6.5, at), ACCENT, 1.4, true)
		return
	# NUC1S / ELEC4S: ▶ uranium works, ◀ monazite works (filled triangles),
	# ◌ radium room (a dashed ring), ☗ aluminium works, ◥ alumina works.
	if kind == "uranium_works" or kind == "monazite_works":
		var side := 1.0 if kind == "uranium_works" else -1.0
		draw_colored_polygon(PackedVector2Array([center + Vector2(9.5 * side, 0), center + Vector2(-7.5 * side, -9), center + Vector2(-7.5 * side, 9)]), Color("11151B"))
		draw_colored_polygon(PackedVector2Array([center + Vector2(7 * side, 0), center + Vector2(-6 * side, -6.5), center + Vector2(-6 * side, 6.5)]), ACCENT)
		return
	if kind == "radium_room":
		draw_circle(center, 8.5, Color("11151B"))
		for index in range(6):
			draw_arc(center, 6.5, TAU * index / 6.0, TAU * index / 6.0 + TAU / 11.0, 6, ACCENT, 1.8, true)
		return
	if kind == "aluminium_works":
		draw_colored_polygon(PackedVector2Array([center + Vector2(0, -10.5), center + Vector2(7.5, -5.5), center + Vector2(10, 9), center + Vector2(-10, 9), center + Vector2(-7.5, -5.5)]), Color("11151B"))
		draw_colored_polygon(PackedVector2Array([center + Vector2(0, -8), center + Vector2(5.5, -4), center + Vector2(7.5, 7), center + Vector2(-7.5, 7), center + Vector2(-5.5, -4)]), ACCENT)
		return
	# ELEC4-5S: ⊥ anode works (a stem on a block), ✽ fluoride works (six spokes
	# with a dot at each end).
	if kind == "anode_works":
		draw_rect(Rect2(center - Vector2(9.5, 10), Vector2(19, 20)), Color("11151B"))
		draw_line(center + Vector2(0, -8), center + Vector2(0, 6), ACCENT, 2.4, true)
		draw_line(center + Vector2(-7.5, 6.5), center + Vector2(7.5, 6.5), ACCENT, 3.0, true)
		return
	if kind == "fluoride_works":
		draw_circle(center, 9.5, Color("11151B"))
		for index in range(6):
			var tip := center + Vector2.from_angle(TAU * index / 6.0 - PI / 2.0) * 6.5
			draw_line(center, tip, ACCENT, 1.4, true)
			draw_circle(tip, 2.0, ACCENT)
		return
	if kind == "alumina_works":
		draw_colored_polygon(PackedVector2Array([center + Vector2(-11, -8.5), center + Vector2(8.5, -8.5), center + Vector2(8.5, 11)]), Color("11151B"))
		draw_colored_polygon(PackedVector2Array([center + Vector2(-6.5, -6.5), center + Vector2(6.5, -6.5), center + Vector2(6.5, 6.5)]), ACCENT)
		return
	# POLY1c-3: the six resin works' marks (all in the bundled font, none used before).
	if kind == "wood_distillery":
		# ◇ wood distillery (a diamond outline).
		var diamond := PackedVector2Array([center + Vector2(0, -9), center + Vector2(9, 0), center + Vector2(0, 9), center + Vector2(-9, 0)])
		draw_colored_polygon(diamond, Color("11151B"))
		var inner_diamond := PackedVector2Array([center + Vector2(0, -7), center + Vector2(7, 0), center + Vector2(0, 7), center + Vector2(-7, 0), center + Vector2(0, -7)])
		draw_polyline(inner_diamond, ACCENT, 1.6, true)
		return
	if kind == "formalin_works" or kind == "synthetic_phenol_works" or kind == "casein_plastic_works":
		# ◉ formalin works (a ring and a dot), ⊗ synthetic phenol works (a ring
		# and a diagonal cross), ⊘ casein plastic works (a ring and a slash).
		draw_circle(center, 8.5, Color("11151B"))
		draw_arc(center, 6.5, 0.0, TAU, 24, ACCENT, 1.6, true)
		if kind == "formalin_works":
			draw_circle(center, 3.0, ACCENT)
		else:
			draw_line(center + Vector2(-4.6, -4.6), center + Vector2(4.6, 4.6), ACCENT, 1.4, true)
			if kind == "synthetic_phenol_works": draw_line(center + Vector2(-4.6, 4.6), center + Vector2(4.6, -4.6), ACCENT, 1.4, true)
		return
	if kind == "tar_phenol_works" or kind == "phenolic_resin_works":
		# ▨ tar acid works (a square with diagonal lines), ▥ phenolic resin works
		# (a square with vertical lines).
		draw_rect(Rect2(center - Vector2(8.5, 8.5), Vector2(17, 17)), Color("11151B"))
		draw_rect(Rect2(center - Vector2(6.5, 6.5), Vector2(13, 13)), ACCENT, false, 1.6)
		if kind == "phenolic_resin_works":
			for at: float in [-3.0, 0.0, 3.0]:
				draw_line(center + Vector2(at, -6.5), center + Vector2(at, 6.5), ACCENT, 1.4, true)
		else:
			for line: Array in [[Vector2(-6.5, 6.5), Vector2(6.5, -6.5)], [Vector2(-2.0, 6.5), Vector2(6.5, -2.0)], [Vector2(-6.5, 2.0), Vector2(2.0, -6.5)]]:
				draw_line(center + line[0], center + line[1], ACCENT, 1.2, true)
		return
	if kind == "rubber_works":
		# POLY1e: ◐ rubber works (a ring with its left half filled).
		draw_circle(center, 8.5, Color("11151B"))
		draw_arc(center, 6.5, 0.0, TAU, 24, ACCENT, 1.6, true)
		var half := PackedVector2Array([center])
		for index in range(13):
			half.append(center + Vector2.from_angle(PI / 2.0 + PI * index / 12.0) * 6.5)
		draw_colored_polygon(half, ACCENT)
		return
	if kind == "lead_reverberatory_works" or kind == "lead_blast_furnace_works":
		# MET3S: ◔ lead reverberatory works (a ring with its upper-right quarter
		# filled), ◕ lead blast furnace works (a ring with three quarters filled).
		draw_circle(center, 8.5, Color("11151B"))
		draw_arc(center, 6.5, 0.0, TAU, 24, ACCENT, 1.6, true)
		var quarters := 1 if kind == "lead_reverberatory_works" else 3
		var lead_part := PackedVector2Array([center])
		for index in range(6 * quarters + 1):
			lead_part.append(center + Vector2.from_angle(-PI / 2.0 + (PI / 2.0) * index / 6.0) * 6.5)
		draw_colored_polygon(lead_part, ACCENT)
		return
	if kind == "zinc_smelter_works":
		# MET4S: ♣ zinc smelter (a club: three discs on a stem).
		draw_circle(center, 9.5, Color("11151B"))
		for at: Vector2 in [Vector2(0, -3.8), Vector2(-3.8, 1.4), Vector2(3.8, 1.4)]:
			draw_circle(center + at, 3.2, ACCENT)
		draw_line(center + Vector2(0, -1.0), center + Vector2(0, 7.5), ACCENT, 1.8)
		return
	if kind == "tin_smelter_works":
		# MET5S: ♠ tin smelter (a spade: a point over two lobes, on a stem).
		draw_circle(center, 9.5, Color("11151B"))
		draw_colored_polygon(PackedVector2Array([center + Vector2(0, -7.5), center + Vector2(6.5, 0.5), center + Vector2(-6.5, 0.5)]), ACCENT)
		for at: Vector2 in [Vector2(-3.2, 1.2), Vector2(3.2, 1.2)]:
			draw_circle(center + at, 3.1, ACCENT)
		draw_line(center + Vector2(0, 0.0), center + Vector2(0, 7.5), ACCENT, 1.8)
		return
	if kind == "bronze_foundry":
		# MET5S: ⌘ bronze foundry (a small square with a ring at each corner).
		draw_circle(center, 9.5, Color("11151B"))
		draw_rect(Rect2(center - Vector2(3.4, 3.4), Vector2(6.8, 6.8)), ACCENT, false, 1.6)
		for corner: Vector2 in [Vector2(-3.4, -3.4), Vector2(3.4, -3.4), Vector2(-3.4, 3.4), Vector2(3.4, 3.4)]:
			draw_arc(center + corner * 1.45, 2.2, 0.0, TAU, 12, ACCENT, 1.4, true)
			draw_line(center + corner, center + corner * 1.45, ACCENT, 1.2)
		return
	if kind == "tinplate_works":
		# MET5S: ♁ tinplate works (a ring with a short cross on top).
		draw_circle(center, 9.5, Color("11151B"))
		draw_arc(center + Vector2(0, 2.0), 5.5, 0.0, TAU, 24, ACCENT, 1.8, true)
		draw_line(center + Vector2(0, -3.5), center + Vector2(0, -8.0), ACCENT, 1.6)
		draw_line(center + Vector2(-2.6, -6.0), center + Vector2(2.6, -6.0), ACCENT, 1.6)
		return
	if kind == "mercury_works":
		# MET5S: ♂ mercury works (a ring with an arrow to the upper right).
		draw_circle(center, 9.5, Color("11151B"))
		draw_arc(center + Vector2(-1.8, 1.8), 4.6, 0.0, TAU, 24, ACCENT, 1.8, true)
		draw_line(center + Vector2(1.4, -1.4), center + Vector2(7.0, -7.0), ACCENT, 1.8)
		draw_line(center + Vector2(7.0, -7.0), center + Vector2(2.4, -7.0), ACCENT, 1.8)
		draw_line(center + Vector2(7.0, -7.0), center + Vector2(7.0, -2.4), ACCENT, 1.8)
		return
	if kind == "silver_patio_works":
		# MET6S: a silver patio works (a ring with a cross inside, for the heap of ore and salt).
		draw_circle(center, 9.5, Color("11151B"))
		draw_arc(center, 6.0, 0.0, TAU, 24, ACCENT, 1.8, true)
		draw_line(center + Vector2(-3.5, 0), center + Vector2(3.5, 0), ACCENT, 1.6)
		draw_line(center + Vector2(0, -3.5), center + Vector2(0, 3.5), ACCENT, 1.6)
		return
	if kind == "silver_refinery":
		# MET3S-2: ▧ silver refinery (a square hatched with diagonal lines).
		draw_rect(Rect2(center - Vector2(8.5, 8.5), Vector2(17, 17)), Color("11151B"))
		draw_rect(Rect2(center - Vector2(6.5, 6.5), Vector2(13, 13)), ACCENT, false, 1.8)
		for offset: float in [-4.0, 0.0, 4.0]:
			draw_line(center + Vector2(-6.5 + maxf(offset, 0.0) * 1.0, -6.5 - minf(offset, 0.0)), center + Vector2(6.5 + minf(offset, 0.0), 6.5 - maxf(offset, 0.0) * 1.0), ACCENT, 1.4)
		return
	if kind in ["wet_copper_works", "fire_refinery", "electrolytic_refinery", "copper_smelter_works"]:
		# MET2S-2: ▢ wet copper works (a square), ◫ fire refinery (a square split by a line),
		# ⊠ electrolytic refinery (a square crossed), ◊ copper smelter (a diamond).
		if kind == "copper_smelter_works":
			var diamond := PackedVector2Array([center + Vector2(0, -9.5), center + Vector2(9.5, 0), center + Vector2(0, 9.5), center + Vector2(-9.5, 0)])
			draw_colored_polygon(diamond, Color("11151B"))
			draw_polyline(PackedVector2Array([diamond[0], diamond[1], diamond[2], diamond[3], diamond[0]]), ACCENT, 1.8)
			return
		draw_rect(Rect2(center - Vector2(8.5, 8.5), Vector2(17, 17)), Color("11151B"))
		draw_rect(Rect2(center - Vector2(6.5, 6.5), Vector2(13, 13)), ACCENT, false, 1.8)
		if kind == "fire_refinery":
			draw_line(center + Vector2(0, -6.5), center + Vector2(0, 6.5), ACCENT, 1.6)
		elif kind == "electrolytic_refinery":
			draw_line(center + Vector2(-6.5, -6.5), center + Vector2(6.5, 6.5), ACCENT, 1.6)
			draw_line(center + Vector2(-6.5, 6.5), center + Vector2(6.5, -6.5), ACCENT, 1.6)
		return
	if kind == "glue_works":
		# FERM3S: ♨ glue and gelatin works (steam over a pan).
		draw_circle(center, 9.5, Color("11151B"))
		draw_arc(center + Vector2(0, 0.5), 7.0, 0.15, PI - 0.15, 20, ACCENT, 1.8, true)
		for x: float in [-3.5, 0.0, 3.5]:
			draw_polyline(PackedVector2Array([center + Vector2(x, 2.5), center + Vector2(x - 1.3, -0.7), center + Vector2(x + 1.3, -3.9), center + Vector2(x, -7.0)]), ACCENT, 1.4, true)
		return
	if kind == "preserving_works":
		# FERM3S: ⌂ preserving works (a store house).
		var house := PackedVector2Array([center + Vector2(-6.5, 7.0), center + Vector2(-6.5, -1.0), center + Vector2(0, -8.0), center + Vector2(6.5, -1.0), center + Vector2(6.5, 7.0)])
		draw_rect(Rect2(center - Vector2(8.5, 8.5), Vector2(17, 17)), Color("11151B"))
		draw_polyline(PackedVector2Array([house[0], house[1], house[2], house[3], house[4], house[0]]), ACCENT, 1.8, true)
		return
	if kind == "starch_sugar_works":
		# FERM1-3: ◧ starch/sugar pre-treatment works (left half filled).
		draw_rect(Rect2(center - Vector2(8.5, 8.5), Vector2(17, 17)), Color("11151B"))
		draw_rect(Rect2(center - Vector2(6.5, 6.5), Vector2(13, 13)), ACCENT, false, 1.6)
		draw_rect(Rect2(center - Vector2(6.5, 6.5), Vector2(6.5, 13)), ACCENT)
		return
	if kind == "alcohol_distillery":
		# FERM1-3: ◨ alcohol distillery (right half filled).
		draw_rect(Rect2(center - Vector2(8.5, 8.5), Vector2(17, 17)), Color("11151B"))
		draw_rect(Rect2(center - Vector2(6.5, 6.5), Vector2(13, 13)), ACCENT, false, 1.6)
		draw_rect(Rect2(center - Vector2(0.0, 6.5), Vector2(6.5, 13)), ACCENT)
		return
	if kind == "vinegar_works":
		# FERM1-3: ◪ vinegar works (lower-right diagonal half filled).
		draw_rect(Rect2(center - Vector2(8.5, 8.5), Vector2(17, 17)), Color("11151B"))
		draw_rect(Rect2(center - Vector2(6.5, 6.5), Vector2(13, 13)), ACCENT, false, 1.6)
		draw_colored_polygon(PackedVector2Array([center + Vector2(6.5, -6.5), center + Vector2(6.5, 6.5), center + Vector2(-6.5, 6.5)]), ACCENT)
		return
	if kind == "pharma_works" or kind == "solvent_works" or kind == "sugar_refinery":
		# FERM2-4: ◢ pharmaceutical works (lower-right triangle filled), ◣ solvent
		# works (lower-left), ◤ sugar refinery (upper-left).
		draw_rect(Rect2(center - Vector2(8.5, 8.5), Vector2(17, 17)), Color("11151B"))
		draw_rect(Rect2(center - Vector2(6.5, 6.5), Vector2(13, 13)), ACCENT, false, 1.6)
		var tl := center + Vector2(-6.5, -6.5)
		var tr_ := center + Vector2(6.5, -6.5)
		var bl := center + Vector2(-6.5, 6.5)
		var br := center + Vector2(6.5, 6.5)
		var corners := {"pharma_works": [tr_, br, bl], "solvent_works": [tl, br, bl], "sugar_refinery": [tl, tr_, bl]}[kind] as Array
		draw_colored_polygon(PackedVector2Array(corners), ACCENT)
		return
	# POLY1d-3: the four regenerated-cellulose works' marks (all in the bundled
	# font, none used before): ◑ pulp mill (right half filled), ◒ carbon
	# disulfide works (lower half), ◓ viscose works (upper half), ▩ cuprammonium
	# works (a square of a grid).
	if kind == "pulp_mill" or kind == "carbon_disulfide_works" or kind == "viscose_works":
		draw_circle(center, 8.5, Color("11151B"))
		draw_arc(center, 6.5, 0.0, TAU, 24, ACCENT, 1.6, true)
		var turn := {"pulp_mill": -PI / 2.0, "carbon_disulfide_works": 0.0, "viscose_works": PI}[kind] as float
		var cellulose_half := PackedVector2Array([center])
		for index in range(13):
			cellulose_half.append(center + Vector2.from_angle(turn + PI * index / 12.0) * 6.5)
		draw_colored_polygon(cellulose_half, ACCENT)
		return
	if kind == "cuprammonium_works":
		draw_rect(Rect2(center - Vector2(8.5, 8.5), Vector2(17, 17)), Color("11151B"))
		draw_rect(Rect2(center - Vector2(6.5, 6.5), Vector2(13, 13)), ACCENT, false, 1.6)
		for at: float in [-2.2, 2.2]:
			draw_line(center + Vector2(at, -6.5), center + Vector2(at, 6.5), ACCENT, 1.4, true)
			draw_line(center + Vector2(-6.5, at), center + Vector2(6.5, at), ACCENT, 1.4, true)
		draw_line(center + Vector2(-6.5, -6.5), center + Vector2(6.5, 6.5), ACCENT, 1.2, true)
		return
	if kind == "shale_retort_works":
		# PET1d: ▤ shale retort works (a square of layers).
		draw_rect(Rect2(center - Vector2(8.5, 8.5), Vector2(17, 17)), Color("11151B"))
		draw_rect(Rect2(center - Vector2(6.5, 6.5), Vector2(13, 13)), ACCENT, false, 1.6)
		for at: float in [-2.2, 2.2]:
			draw_line(center + Vector2(-6.5, at), center + Vector2(6.5, at), ACCENT, 1.6, true)
		return
	if kind == "tar_distillery":
		# ORG1f-2: a filled ▼ tar distillery on a dark backing (the lime
		# kiln's ▽ is only its outline, as △ and ▲).
		draw_colored_polygon(PackedVector2Array([center + Vector2(0, 10), center + Vector2(-9, -7), center + Vector2(9, -7)]), Color("11151B"))
		draw_colored_polygon(PackedVector2Array([center + Vector2(0, 7), center + Vector2(-7, -5), center + Vector2(7, -5)]), ACCENT)
		return
	if kind == "alizarin_works":
		# ORG1f-2: ✚ synthetic alizarin works (a heavy cross).
		for pass_: Array in [[4.0, 9.0, Color("11151B")], [2.4, 7.5, ACCENT]]:
			var arm := float(pass_[0])
			var reach := float(pass_[1])
			draw_rect(Rect2(center - Vector2(reach, arm), Vector2(reach * 2.0, arm * 2.0)), pass_[2])
			draw_rect(Rect2(center - Vector2(arm, reach), Vector2(arm * 2.0, reach * 2.0)), pass_[2])
		return
	if kind == "nitric_works":
		# HP1e-2, TXT2: ■ nitric acid works (a filled square on a dark backing;
		# it was a filled hexagon): the ◩ ammonia works filled in.
		draw_rect(Rect2(center - Vector2(8.5, 8.5), Vector2(17, 17)), Color("11151B"))
		draw_rect(Rect2(center - Vector2(6.5, 6.5), Vector2(13, 13)), ACCENT)
		return
	if kind == "chlor_alkali_works":
		# ELEC2d, TXT2: ❖ salt electrolysis works (four small ◆ round a point;
		# it was a ◇ around a small ◆, a glyph the bundled fonts lack; ◇ alone
		# is a planned survey).
		var tips := [Vector2(0, -4.5), Vector2(4.5, 0), Vector2(0, 4.5), Vector2(-4.5, 0)]
		for radius: float in [4.5, 3.0]:
			for tip: Vector2 in tips:
				var diamond := PackedVector2Array([center + tip + Vector2(0, -radius), center + tip + Vector2(radius, 0), center + tip + Vector2(0, radius), center + tip + Vector2(-radius, 0)])
				draw_colored_polygon(diamond, Color("11151B") if radius > 4.0 else ACCENT)
		return
	if kind == "glassworks":
		# CER1d: ◎ glassworks (two rings, dark edge as the ◇).
		for radius: float in [7.0, 3.0]:
			draw_arc(center, radius, 0.0, TAU, 24, Color("11151B"), 4.0, true)
			draw_arc(center, radius, 0.0, TAU, 24, ACCENT, 1.6, true)
		return
	if kind == "soap_works":
		# FAT1d: ○ soap works (single ring with dark edge as ◇).
		draw_arc(center, 6.0, 0.0, TAU, 24, Color("11151B"), 5.0, true)
		draw_arc(center, 6.0, 0.0, TAU, 24, ACCENT, 2.0, true)
		return
	if kind == "blast_furnace":
		# MET1d-2: a filled ▲ on a dark backing (as the ◆).
		draw_colored_polygon(PackedVector2Array([center + Vector2(0, -10), center + Vector2(9, 7), center + Vector2(-9, 7)]), Color("11151B"))
		draw_colored_polygon(PackedVector2Array([center + Vector2(0, -7), center + Vector2(7, 5), center + Vector2(-7, 5)]), ACCENT)
		return
	if kind == "coke_ovens":
		# A filled ◆ on a dark backing (an outline over the fill would read as a mine's ◇ or a survey).
		draw_colored_polygon(PackedVector2Array([center + Vector2(0, -9), center + Vector2(9, 0), center + Vector2(0, 9), center + Vector2(-9, 0)]), Color("11151B"))
		draw_colored_polygon(points.slice(0, 4), ACCENT)
		return
	draw_polyline(points, Color("11151B"), 5.0, true)
	draw_polyline(points, ACCENT, 2.0, true)


func _draw_diamond(center: Vector2, color: Color) -> void:
	var points := PackedVector2Array([center + Vector2(0, -6), center + Vector2(6, 0),
		center + Vector2(0, 6), center + Vector2(-6, 0), center + Vector2(0, -6)])
	draw_polyline(points, Color("11151B"), 5.0, true)
	draw_polyline(points, color, 2.0, true)


func _place_label(center: Vector2, text: String, color: Color) -> void:
	var font := get_theme_default_font()
	var lines := text.split("\n")
	var width := 0.0
	for line in lines:
		width = maxf(width, font.get_string_size(line, HORIZONTAL_ALIGNMENT_LEFT, -1, 12).x)
	width = minf(width + 12, _map_rect().size.x - 8)
	var box_size := Vector2(width, 18 * lines.size() + 8)
	var offsets := [Vector2(12, -box_size.y * 0.5), Vector2(-width - 12, -box_size.y * 0.5),
		Vector2(12, 12), Vector2(-width - 12, -box_size.y - 12)]
	for offset: Vector2 in offsets:
		var box := Rect2(center + offset, box_size)
		var map := _map_rect().grow(-3)
		if not map.encloses(box):
			continue
		var collision := false
		for previous in _label_boxes:
			if previous.grow(4).intersects(box):
				collision = true
				break
		if collision:
			continue
		_label_boxes.append(box)
		draw_rect(box, Color(0.067, 0.082, 0.106, 0.94))
		draw_line(box.position, box.position + Vector2(0, box.size.y), color, 2.0)
		for index in range(lines.size()):
			draw_string(font, box.position + Vector2(6, 17 + 18 * index), lines[index], HORIZONTAL_ALIGNMENT_LEFT, box.size.x - 12, 12, TEXT)
		return


func _draw_selection() -> void:
	if not _on_map(_selection):
		return
	var center := _screen(_selection)
	draw_arc(center, 12.0, 0, TAU, 48, Color("11151B"), 4.0, true)
	draw_arc(center, 12.0, 0, TAU, 48, ACCENT, 2.0, true)
	for offset: Vector2 in [Vector2(1, 0), Vector2(-1, 0), Vector2(0, 1), Vector2(0, -1)]:
		draw_line(center + offset * 15, center + offset * 21, ACCENT, 2.0, true)


func _draw_frame(map: Rect2) -> void:
	draw_rect(map.grow(4), Color("56616B"), false, 1.0)
	draw_rect(map, Color("A0A8AA"), false, 1.0)
	var font := get_theme_default_font()
	draw_string(font, Vector2(map.position.x - 46, map.position.y - 10), "km", HORIZONTAL_ALIGNMENT_LEFT, 40, 12, MUTED)
	var north := map.position + Vector2(map.size.x - 28, 44)
	draw_rect(Rect2(north - Vector2(15, 30), Vector2(30, 55)), Color(0.067, 0.082, 0.106, 0.88))
	draw_string(font, north + Vector2(-10, -10), "N", HORIZONTAL_ALIGNMENT_CENTER, 20, 14, TEXT)
	draw_line(north + Vector2(0, 16), north + Vector2(0, -4), TEXT, 2.0, true)
	draw_colored_polygon(PackedVector2Array([north + Vector2(0, -7), north + Vector2(-4, 2), north + Vector2(4, 2)]), TEXT)
	var scale_m := _nice_step(_extent / 5.0)
	var scale_width := scale_m / _extent * map.size.x
	var origin := map.position + Vector2(0, map.size.y + 28)
	draw_line(origin, origin + Vector2(scale_width, 0), TEXT, 2.0)
	for x: float in [0.0, scale_width * 0.5, scale_width]:
		draw_line(origin + Vector2(x, -4), origin + Vector2(x, 4), TEXT, 1.0)
	draw_string(font, origin + Vector2(-4, 21), "0", HORIZONTAL_ALIGNMENT_LEFT, 20, 12, MUTED)
	draw_string(font, origin + Vector2(scale_width - 32, 21), "%s km" % _number(scale_m / 1000.0), HORIZONTAL_ALIGNMENT_CENTER, 64, 12, MUTED)
	draw_string(font, Vector2(map.end.x - 160, origin.y + 4), tr("region_map.draw_frame.legend"), HORIZONTAL_ALIGNMENT_RIGHT, 160, 12, MUTED)


func _nice_step(value: float) -> float:
	var magnitude := pow(10.0, floorf(log(maxf(value, 0.001)) / log(10.0)))
	for multiple: float in [1.0, 2.0, 5.0, 10.0]:
		if value <= magnitude * multiple:
			return magnitude * multiple
	return magnitude * 10.0


func _gui_input(event: InputEvent) -> void:
	if not event is InputEventMouseButton or not event.pressed or event.button_index != MOUSE_BUTTON_LEFT:
		return
	var mouse := event as InputEventMouseButton
	var map := _map_rect()
	if _side < 2 or map.size.x < 64 or not map.has_point(mouse.position):
		return
	select_position(_pick_position(mouse.position))
	point_selected.emit(_selection)
	accept_event()


func _pick_position(screen_pos: Vector2) -> Vector2:
	var map := _map_rect()
	var pos := (screen_pos - map.position) / map.size * _extent
	# Clicking a visible marker selects its actual point, not a surrounding area.
	var candidates: Array = []
	if mode == "resources":
		candidates.append_array(_data.get("knowledge", []))
		candidates.append_array(_data.get("pending_surveys", []))
		candidates.append_array(_outcrops())
	else:
		candidates.append_array(_data.get("cities", []))
		candidates.append_array(_data.get("sites", []))
		candidates.append_array(_data.get("facilities", []))
		candidates.append(_data.get("facility_marker"))
	var closest := 12.0
	if mode == "environment": candidates.append_array(environment_data.get("points", []))
	for candidate: Variant in candidates:
		var candidate_pos := _position(candidate)
		if not _on_map(candidate_pos):
			continue
		var distance := screen_pos.distance_to(_screen(candidate_pos))
		if distance <= closest:
			closest = distance
			pos = candidate_pos
	# FIX14: the intake's dot and the end of its line both pick the intake.
	if _on_map(intake_position()) and minf(screen_pos.distance_to(intake_mark()), screen_pos.distance_to(_screen(intake_position()))) <= closest:
		pos = intake_position()
	return pos


func _get_tooltip(at_position: Vector2) -> String:
	var map := _map_rect()
	if _side < 2 or map.size.x < 64 or not map.has_point(at_position):
		return ""
	if mode == "transport":
		var line := transport_tooltip(at_position)
		if not line.is_empty(): return line
	return location_text(_pick_position(at_position))


## T1b: 「{種類} {長さ} km ／ 今日 {量} t（1 日に運べる量 {容量} t）」 of the
## built line (else the cart road with freight today) under the cursor.
func transport_tooltip(at_position: Vector2) -> String:
	for line: Dictionary in transport_data.get("lines", []):
		if _near_polyline(at_position, line.get("points", [])):
			return tr("transport.tooltip") % [kind_name(str(line.get("kind", ""))), _km(float(line.get("length_km", 0))),
				_tonnes(float(line.get("today_t", 0))), _tonnes(float(line.get("cargo_capacity_t_per_day", line.get("capacity_t_per_day", 0))))]
	for flow: Dictionary in transport_data.get("flows", []):
		if flow.get("line") == null and _near_polyline(at_position, flow.get("points", [])):
			return tr("transport.tooltip") % [kind_name(str(flow.get("mode", ""))), _km(float(flow.get("length_km", 0))),
				_tonnes(float(flow.get("today_t", 0))), _tonnes(float(flow.get("capacity_t_per_day", 0)))]
	return ""


static func kind_name(kind: String) -> String:
	match kind:
		"pipeline": return str(TranslationServer.translate("transport.kind.pipeline"))
		"wagonway": return str(TranslationServer.translate("transport.kind.wagonway"))
	return str(TranslationServer.translate("transport.kind.road"))


static func _km(value: float) -> String:
	return "%.1f" % value


static func _tonnes(value: float) -> String:
	return Bar.grouped("%d" % roundi(value)) if value >= 100.0 else "%.1f" % value


func _near_polyline(at_position: Vector2, raw: Array) -> bool:
	var points := _screen_points(raw)
	for index in range(1, points.size()):
		if Geometry2D.get_closest_point_to_segment(at_position, points[index - 1], points[index]).distance_to(at_position) <= 6.0:
			return true
	return false


func _screen_points(raw: Array) -> PackedVector2Array:
	var points := PackedVector2Array()
	for value: Variant in raw:
		var pos := _position(value)
		if pos.is_finite(): points.append(_screen(pos))
	return points


## Width of the day's freight on a link: 1 px, up to 6 px at 25 t/day
## (a factory's daily lot is a few tonnes; square root so small lots show).
static func flow_width(tonnes: float) -> float:
	return 1.0 + 5.0 * clampf(sqrt(maxf(tonnes, 0.0) / 25.0), 0.0, 1.0)


func _draw_transport() -> void:
	for line: Dictionary in transport_data.get("lines", []):
		var points := _screen_points(line.get("points", []))
		if points.size() < 2: continue
		if str(line.get("kind", "")) == "wagonway":
			draw_polyline(points, WAGONWAY, LINE_WIDTH, true)
			_draw_sleepers(points)
		else:
			draw_polyline(points, PIPELINE, LINE_WIDTH, true)
	for flow: Dictionary in transport_data.get("flows", []):
		var points := _screen_points(flow.get("points", []))
		if points.size() < 2: continue
		var width := flow_width(float(flow.get("today_t", 0)))
		# On a built line the day's freight runs beside it, so both show.
		if flow.get("line") != null:
			points = _offset(points, LINE_WIDTH * 0.5 + width * 0.5 + 1.0)
		draw_polyline(points, FLOW, width, true)
	var quote: Dictionary = transport_data.get("quote", {})
	var route := _screen_points(quote.get("points", []))
	var color := WAGONWAY if str(quote.get("kind", "")) == "wagonway" else PIPELINE
	_draw_dotted(route, color)


## The estimate's route: 6 px dashes and 5 px gaps, the pattern running on
## across the grid steps (each step is only a few pixels long).
func _draw_dotted(points: PackedVector2Array, color: Color) -> void:
	var phase := 0.0
	for index in range(1, points.size()):
		var a := points[index - 1]
		var b := points[index]
		var length := a.distance_to(b)
		if length < 0.01: continue
		var direction := (b - a) / length
		var at := 0.0
		while at < length:
			var period := fmod(phase + at, 11.0)
			var step := minf((6.0 - period) if period < 6.0 else (11.0 - period), length - at)
			if period < 6.0:
				draw_line(a + direction * at, a + direction * (at + step), color, LINE_WIDTH, true)
			at += maxf(step, 0.001)
		phase = fmod(phase + length, 11.0)


## `points` moved sideways by `distance` px (left of the direction of travel).
static func _offset(points: PackedVector2Array, distance: float) -> PackedVector2Array:
	var result := PackedVector2Array()
	for index in range(points.size()):
		var before := points[maxi(index - 1, 0)]
		var after := points[mini(index + 1, points.size() - 1)]
		var direction := (after - before).normalized()
		result.append(points[index] + direction.orthogonal() * distance)
	return result


## The wagonway's short cross bars (sleepers), every 12 px along the line.
func _draw_sleepers(points: PackedVector2Array) -> void:
	var travelled := 6.0
	for index in range(1, points.size()):
		var a := points[index - 1]
		var b := points[index]
		var length := a.distance_to(b)
		if length < 0.01: continue
		var direction := (b - a) / length
		var across := direction.orthogonal() * 4.0
		while travelled <= length:
			var at := a + direction * travelled
			draw_line(at - across, at + across, WAGONWAY, 1.5, true)
			travelled += 12.0
		travelled -= length


func _draw_line_ends() -> void:
	for key: String in ["start", "end"]:
		var pos: Vector2 = transport_data.get(key, Vector2.INF)
		if not _on_map(pos): continue
		var center := _screen(pos)
		draw_circle(center, 7, Color("11151B"), true, -1, true)
		draw_arc(center, 7.0, 0, TAU, 32, ACCENT, 2.0, true)
		if key == "end": draw_circle(center, 3, ACCENT, true, -1, true)


## T1b: the point a line may end at nearest to `pos` (metres), or INF.
func nearest_line_end(pos: Vector2) -> Dictionary:
	var best: Dictionary = {}
	var gap := INF
	for item: Dictionary in transport_data.get("ends", []):
		var at := _position(item)
		var distance := pos.distance_to(at)
		if at.is_finite() and distance < gap:
			gap = distance
			best = item
	return best


func _reports_near(pos: Vector2) -> Array:
	var result: Array = []
	for report: Dictionary in _data.get("knowledge", []):
		var center := _position(report)
		var radius := maxf(float(report.get("radius_m", 0.0)), 0.0)
		# Marker picking may snap to this point, but nearby unsampled coordinates
		# remain unknown. In particular, a zero-radius sample creates no coverage.
		if center.is_finite() and pos.distance_to(center) <= maxf(radius, 0.001):
			result.append(report)
	# Preserve every observation; newest first, without averaging conflicting data.
	result.sort_custom(func(a: Dictionary, b: Dictionary) -> bool:
		if int(a.get("day", 0)) != int(b.get("day", 0)):
			return int(a.get("day", 0)) > int(b.get("day", 0))
		return int(a.get("id", 0)) > int(b.get("id", 0)))
	return result


func _report_text(report: Dictionary) -> String:
	var center := _position(report)
	var lines := PackedStringArray([tr("region_map.report_text.lines") % [
		str(report.get("id", "—")), str(report.get("day", 0)), _number(float(report.get("radius_m", 0.0)))],
		tr("region_map.report_text.text") % [center.x / 1000.0, center.y / 1000.0]])
	for measurement: Dictionary in report.get("measurements", []):
		if str(measurement.get("property", "")) == "dissolved_salt_mg_per_water_liter": continue
		lines.append(_measurement_text(measurement))
	lines.append(tr("region_map.report_text.text_2"))
	return "\n".join(lines)


func _measurement_text(measurement: Dictionary) -> String:
	var property := str(measurement.get("property", tr("region_map.measurement_text.property")))
	if property == "dissolved_component_mg_per_water_liter":
		return "%s %s mg/L（±%s）" % [Formula.format_formula(str(measurement.get("substance", "")), 0), _number(float(measurement.get("value", 0))), _number(float(measurement.get("uncertainty", 0)))]
	property = str({"mass_fraction_ppm": tr("region_map.measurement_text.mass_fraction_ppm"), "bulk_salt_mg_per_water_liter": tr("region_map.measurement_text.bulk_salt_mg_per_water_liter"),
		"depth_mm": tr("region_map.measurement_text.depth_mm"), "resource_mass_grams": tr("region_map.measurement_text.resource_mass_grams"), "elevation_mm": tr("region_map.measurement_text.elevation_mm")}.get(property, property))
	property = property.replace("BulkSaltMgPerWaterLiter", tr("region_map.measurement_text.bulk_salt_mg_per_water_liter"))
	property = property.replace("ResourceMassGrams", tr("region_map.measurement_text.resource_mass_grams"))
	property = property.replace("DepthMm", tr("region_map.measurement_text.depth_mm")).replace("ElevationMm", tr("region_map.measurement_text.elevation_mm"))
	property = property.replace("MassFractionPpm", tr("region_map.measurement_text.mass_fraction_ppm"))
	var substance := str(measurement.get("substance", ""))
	if not substance.is_empty():
		property += " (" + Formula.format_formula(substance,0) + ")"
	var unit := str(measurement.get("unit", "")).replace("mg/L solvent water", tr("region_map.measurement_text.unit"))
	return "%s：%s ± %s %s" % [property, _number(float(measurement.get("value", 0.0))),
		_number(float(measurement.get("uncertainty", 0.0))), unit]


func _city_text(city: Dictionary) -> String:
	var lines := PackedStringArray([tr("region_map.city_text.lines") % [str(city.get("id", "—")), Bar.grouped(str(int(city.get("population", 0))))]])
	var demand: Dictionary = city.get("demand", {})
	var formulas := demand.keys()
	formulas.sort()
	for formula: Variant in formulas:
		lines.append(tr("region_map.city_text.text") % [Formula.format_formula(str(formula),0), Bar.mass_number(float(demand[formula]) / 1000.0)])
	return "\n".join(lines)


func _number(value: float) -> String:
	if not is_finite(value):
		return tr("region_map.number.text")
	if value == 0.0:
		return "0"
	# CH1c-2: GDScript's format has no %e (it failed for small values such
	# as the SO2 far from a works): large values in full, small ones to
	# three significant digits.
	if absf(value) >= 1000000.0:
		return Bar.grouped("%.0f" % value)
	if absf(value) < 0.01:
		var decimals := clampi(2 - int(floor(log(absf(value)) / log(10.0))), 3, 15)
		return ("%.*f" % [decimals, value]).rstrip("0")
	return Bar.grouped(("%.2f" % value).trim_suffix("0").trim_suffix("0").trim_suffix("."))

func environment_point(pos: Vector2) -> Dictionary:
	var closest: Dictionary = {}
	var distance := INF
	# Select only a displayed model sample/cell; never invent a value by interpolation.
	for point: Dictionary in environment_data.get("points", []):
		var at := _position(point)
		var gap := pos.distance_to(at)
		if at.is_finite() and gap < distance:
			distance = gap
			closest = point
	return closest if distance <= maxf(_spacing, 1.0) * 0.75 else {}

func _regional_factory_at(pos: Vector2) -> bool:
	for factory: Dictionary in _data.get("regional_factories", []):
		if pos.distance_to(_position(factory)) < 1.0: return true
	return false

## A regional factory's method on the map: the same names as the factory
## list (TXT1: a salt works is 「製塩所」, not 「硫酸塩法」).
func factory_method_name(factory: Dictionary) -> String:
	var inventory := load("res://scripts/regional_inventory.gd")
	return inventory.method_name(str(factory.get("method_code", factory.get("method"))))

## ENV2S 「ラドン」: the radon ledger of the region (empty where there is none).
func radon_legend() -> String:
	var radon: Variant = environment_data.get("radon")
	if environment_mode != "radon" or not radon is Dictionary: return ""
	return "\n\n" + "\n".join([
		tr("region_map.radon.heading"),
		tr("region_map.radon.received") % _number(float(radon.get("received_bq", 0.0))),
		tr("region_map.radon.decayed") % _number(float(radon.get("decayed_bq", 0.0))),
		tr("region_map.radon.exported") % _number(float(radon.get("exported_bq", 0.0))),
		tr("region_map.radon.note"),
	])

func environment_text(point: Dictionary) -> String:
	var lines := PackedStringArray()
	if environment_mode == "water":
		var chloride: Variant = point.get("chloride_mg_l")
		var is_lake := bool(point.get("is_lake", false))
		if is_lake:
			lines.append(tr("region_map.environment_text.text"))
		if chloride == null:
			lines.append(tr("region_map.environment_text.text_2"))
		elif is_lake:
			lines.append(tr("region_map.environment_text.text_3") % _number(float(chloride)))
		else: lines.append(tr("region_map.environment_text.text_4") % _number(float(chloride)))
		var ph: Variant = point.get("ph")
		lines.append("pH %s" % _number(float(ph)) if ph != null else tr("region_map.environment_text.text_5"))
		if not is_lake and chloride != null and float(chloride) > 250.0: lines.append(tr("region_map.environment_text.text_6"))
	elif environment_mode == "air":
		var hcl: Variant = point.get("hcl_ug_m3")
		lines.append(tr("region_map.environment_text.text_7") % _number(float(hcl)) if hcl != null else tr("region_map.environment_text.text_8"))
		if hcl != null and float(hcl) > 20.0: lines.append(tr("region_map.environment_text.text_6"))
	elif environment_mode in AIR_GASES:
		# CH1c-2: 「二酸化硫黄 {値} µg/m³（目安 {値}）」 (WHO 2021, 24 時間値).
		var keys: Array = AIR_GASES[environment_mode]
		var value: Variant = point.get("ug_m3")
		var reference: Variant = point.get("reference_ug_m3")
		var guide := "%s µg/m³" % _number(float(reference)) if reference != null else "？"
		lines.append(tr(keys[0]) % [_number(float(value)), guide] if value != null else tr(keys[1]))
		if value != null and reference != null and float(value) > float(reference): lines.append(tr("region_map.environment_text.text_6"))
	elif environment_mode == "radon":
		var bq: Variant = point.get("bq_m3")
		lines.append(tr("region_map.radon.ground") % _number(float(bq)) if bq != null else tr("region_map.radon.unavailable"))
	else:
		lines.append(tr("region_map.environment_text.text_9") % Bar.mass_number(float(point.get("mass_kg", 0))))
	return "\n".join(lines)

func _draw_environment() -> void:
	if environment_mode == "water":
		_draw_water_environment()
		return
	for point: Dictionary in environment_data.get("points", []):
		var pos := _position(point)
		if not _on_map(pos): continue
		var value: Variant = point.get("chloride_mg_l") if environment_mode == "water" else point.get("hcl_ug_m3")
		var threshold := 250.0 if environment_mode == "water" else 20.0
		if environment_mode in AIR_GASES:
			value = point.get("ug_m3")
			threshold = float(point.get("reference_ug_m3", 0.0)) if point.get("reference_ug_m3") != null else INF
		var color := UNKNOWN
		if environment_mode == "radon":
			color = ACCENT if point.get("bq_m3") != null else UNKNOWN
		elif environment_mode == "land":
			if float(point.get("mass_kg", 0)) <= 0: continue
			color = WARNING
		elif value != null:
			color = ACCENT if float(value) <= threshold else WARNING
		draw_circle(_screen(pos), 3.0 if environment_mode == "water" else 5.0, color, true, -1, true)

func _water_color(value: float) -> Color:
	# One continuous sequential scale, shared by every river and the legend.
	return Color("5FB4F0").lerp(Color("A8D46F"), clampf(value / water_scale_max, 0.0, 1.0))

func _draw_water_environment() -> void:
	var by_position: Dictionary = {}
	for point: Dictionary in environment_data.get("points", []): by_position[_position(point)] = point
	var river_positions: Dictionary = {}
	for river: Dictionary in _data.get("rivers", []):
		var path: Array = river.get("path", [])
		for index in range(1, path.size()):
			var a := _position(path[index - 1])
			var b := _position(path[index])
			if not by_position.has(a) or not by_position.has(b): continue
			var upstream: Dictionary = by_position[a]
			var downstream: Dictionary = by_position[b]
			if upstream.get("is_lake", false) or downstream.get("is_lake", false): continue
			river_positions[a] = true
			river_positions[b] = true
			var ca: Variant = upstream.get("chloride_mg_l")
			var cb: Variant = downstream.get("chloride_mg_l")
			if ca == null or cb == null:
				draw_line(_screen(a), _screen(b), UNKNOWN, 3.0, true)
				continue
			if maxf(float(ca), float(cb)) > 250.0:
				draw_line(_screen(a), _screen(b), WARNING, 7.0, true)
			draw_line(_screen(a), _screen(b), _water_color((float(ca) + float(cb)) * 0.5), 3.0, true)
	for point: Dictionary in environment_data.get("points", []):
		var at := _position(point)
		if not _on_map(at) or river_positions.has(at): continue
		var chloride: Variant = point.get("chloride_mg_l")
		var is_lake := bool(point.get("is_lake", false))
		var color := WATER if is_lake else (_water_color(float(chloride)) if chloride != null else UNKNOWN)
		if not is_lake and chloride != null and float(chloride) > 250.0:
			draw_circle(_screen(at), 5, WARNING, false, 2.0, true)
		draw_circle(_screen(at), 3, color, true, -1, true)
	_draw_water_legend()

func _draw_water_legend() -> void:
	var map := _map_rect()
	var bar := Rect2(map.position + Vector2(12, map.size.y - 34), Vector2(minf(180, map.size.x - 24), 8))
	draw_rect(Rect2(bar.position - Vector2(6, 19), bar.size + Vector2(12, 39)), Color("1A2029"))
	for index in range(128):
		var t := float(index) / 127.0
		draw_rect(Rect2(bar.position + Vector2(bar.size.x * t, 0), Vector2(bar.size.x / 127.0 + 1, bar.size.y)), _water_color(water_scale_max * t))
	var font := get_theme_default_font()
	draw_string(font, bar.position + Vector2(0, -5), tr("region_map.draw_water_legend.legend"), HORIZONTAL_ALIGNMENT_LEFT, bar.size.x, 12, TEXT)
	for tick in [0.0, 0.5, 1.0]:
		var x: float = bar.position.x + bar.size.x * tick
		draw_line(Vector2(x, bar.end.y), Vector2(x, bar.end.y + 3), TEXT, 1.0)
		draw_string(font, Vector2(x - 20, bar.end.y + 15), _number(water_scale_max * tick), HORIZONTAL_ALIGNMENT_CENTER, 40, 11, TEXT)
