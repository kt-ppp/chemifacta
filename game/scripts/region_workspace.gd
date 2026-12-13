extends Node
## Region state survives navigation; DTO contains only map data and observations.
## `session` is region 1's WorldSession (the founding region, lent to the
## native planet). W3: `region` is the planet region the regional screens show
## (「表示中の地域」); for regions 2.. `view` is a display snapshot of that
## region loaded from the planet after every change. Display never affects
## the simulation: every region advances by the same rules in the planet.
const SAVE_PATH := "user://region-world.json"
const DEFAULT_SELECTED := Vector2(20000,20000)
var session: WorldSession
var dto: Dictionary = {}
var last_error := ""
var selected := DEFAULT_SELECTED
var region := 1
var view: WorldSession
var _selected_by_region: Dictionary = {}
## MET1d-3.1 (design 「MET1d-3 の文言とデザイン」2): 「この場所に高炉を建てる」
## of the location comparison: the map's 「施設を建てる」 opens on the point with
## 「高炉」 and the comparison's conditions. Taken once by the map; never saved.
var pending_works: Dictionary = {}
## MET3S-2: the player's assay of the raw lead's silver, g per tonne (negative: not assayed). The
## silver bullion comparison reads it; nothing fills it from the bench yet [TODO].
var silver_assay_g_per_t := -1.0

func ensure_data() -> Dictionary:
	if session == null:
		session = WorldSession.new()
		return accept(session.generate_region(8141))
	return dto

func accept(result: Dictionary) -> Dictionary:
	if not result.get("ok",false):
		last_error = str(result.get("error",{}).get("message",tr("region_workspace.accept.last_error")))
		return result
	last_error = ""
	# Explicit adapter; persistence JSON is never read to construct a map.
	var terrain: Dictionary = result.terrain
	# FIX13: the woodland of the shown region never changes; read it once.
	var forest: PackedByteArray = dto.get("forest", PackedByteArray())
	if forest.is_empty() or dto.get("seed") != result.seed:
		forest = (session if region == 1 or view == null else view).forest_shares()
	dto = {"ok":true,"region":region,"seed":result.seed,"day":result.day,"side":terrain.side,"spacing_m":float(terrain.spacing_m),"extent_m":float(terrain.extent_m),"elevations_m":PackedFloat32Array(terrain.elevations_m),"geology":terrain.geology,"lakes":result.lakes,"rivers":[],"cities":[],"sites":result.sites,"facilities":result.facilities,"knowledge":[],"pending_surveys":result.pending_surveys,"lake_level_m":0.0}
	if not dto.lakes.is_empty():
		dto.lake_level_m = float(dto.lakes[0].surface_elevation_m)
	for river in result.rivers:
		var item: Dictionary = river.duplicate(true)
		item.path = []
		for point in river.path:
			item.path.append(Vector2(point.x_m,point.z_m))
		dto.rivers.append(item)
	for city in result.cities:
		var item: Dictionary = city.duplicate(true)
		item.demand = city.demand_grams_per_day
		dto.cities.append(item)
	for report in result.knowledge.reports:
		var item: Dictionary = report.duplicate(true)
		for measurement in item.measurements:
			measurement.uncertainty = measurement.absolute_uncertainty
		dto.knowledge.append(item)
	dto.forest = forest
	dto.facility_marker = _facility_marker(dto)
	dto.water_body = _water_body(result)
	dto.intake = _town_intake()
	return result

## FIX14: {position, downstream} of the shown region's town intake, for the
## maps' mark (empty without a planet). Display only.
func _town_intake() -> Dictionary:
	if not SandboxWorkspace.active or SandboxWorkspace.session == null or not SandboxWorkspace.session.has_method("town_intake_in"):
		return {}
	var read: Dictionary = SandboxWorkspace.session.call("town_intake_in", region)
	if not read.get("ok", false) or not read.get("intake") is Dictionary:
		return {}
	var intake: Dictionary = read.intake
	return {"position": Vector2(float(intake.x_m), float(intake.z_m)),
		"downstream": Vector2(float(intake.downstream_x_m), float(intake.downstream_z_m))}

## W3.1: {sea, salt_lake} of the shown region's water body for the 3D shore
## band and legend. Once a base's environment owns the lake, its salinity is
## read from the planet; display only.
func _water_body(result: Dictionary) -> Dictionary:
	var body: Dictionary = result.get("water_body", {})
	var salt_lake: Variant = body.get("salt_lake")
	if salt_lake == null and SandboxWorkspace.active and SandboxWorkspace.session != null and SandboxWorkspace.session.has_method("water_body_in"):
		var read: Dictionary = SandboxWorkspace.session.call("water_body_in", region)
		if read.get("ok", false):
			salt_lake = read.get("salt_lake")
	return {"sea": bool(body.get("sea", false)), "salt_lake": salt_lake == true}

func _facility_marker(view: Dictionary) -> Vector2:
	# WorldSession's scenario binds regional facility #1/site #2 to M8/M9.
	for facility in view.facilities:
		if int(facility.id)==1 and int(facility.site_id)==2:
			return Vector2(facility.x_m,facility.z_m)
	return Vector2.INF

func survey(position_m: Vector2) -> Dictionary:
	ensure_data()
	return accept(SandboxWorkspace.survey(position_m))

func advance(days: int) -> Dictionary:
	ensure_data()
	if SandboxWorkspace.active:
		var result: Dictionary = SandboxWorkspace.advance_days(days)
		return result if not result.get("ok", false) else refresh_view()
	return accept(session.advance_days(days))

## Show another region with a base. Only the screens change.
func set_region(number: int) -> Dictionary:
	ensure_data()
	if number == region:
		return refresh_view()
	if number != 1 and not SandboxWorkspace.active:
		return {"ok": false}
	if SandboxWorkspace.active:
		var shown: Dictionary = SandboxWorkspace.set_displayed_region(number)
		if not shown.get("ok", false): return shown
	_selected_by_region[region] = selected
	region = number
	selected = _selected_by_region.get(number, DEFAULT_SELECTED)
	return refresh_view()

## Reload the shown region's map and observations (after a day, a survey, a
## factory or a load). A region that is no longer available falls back to 1.
func refresh_view() -> Dictionary:
	ensure_data()
	if region != 1:
		if view == null: view = WorldSession.new()
		var loaded: Dictionary = SandboxWorkspace.session.call("load_region_view", view, region) if SandboxWorkspace.active else {"ok": false}
		if loaded.get("ok", false):
			return accept(loaded)
		region = 1
		selected = _selected_by_region.get(1, DEFAULT_SELECTED)
	return accept(session.get_view())

## The WorldSession of the shown region (snapshots for regions 2..).
func view_session() -> WorldSession:
	ensure_data()
	return session if region == 1 or view == null else view

## Back to the founding region after a new game or a load (the screens'
## choice is not part of the simulation).
func reset_region() -> void:
	region = 1
	_selected_by_region.clear()
	selected = DEFAULT_SELECTED

## Name keys of the regions with a base: [{region, name_key, city_name_key, …}].
func regions() -> Array:
	if not SandboxWorkspace.active or SandboxWorkspace.session == null:
		return [{"region": 1, "name_key": "planet.region.salt_basin", "city_name_key": "planet.city.salt_basin"}]
	var listed: Dictionary = SandboxWorkspace.session.call("region_list")
	return listed.get("regions", []) if listed.get("ok", false) else []

func region_info(number: int = -1) -> Dictionary:
	var wanted := region if number < 0 else number
	for item: Dictionary in regions():
		if int(item.region) == wanted:
			return item
	return {"region": wanted, "name_key": "", "city_name_key": "", "analysis_days": 2}

func region_name(number: int = -1) -> String:
	var key := str(region_info(number).get("name_key", ""))
	return tr(key) if not key.is_empty() else ""

func city_name(number: int = -1) -> String:
	var key := str(region_info(number).get("city_name_key", ""))
	return tr(key) if not key.is_empty() else ""

## W3.1 subtitle of the region screen: 「{km} × {km} km ／ {地形}」.
func subtitle() -> String:
	var terrain: String = {1: tr("region.subtitle.salt_basin"), 2: tr("region.subtitle.coastal_port"), 3: tr("region.subtitle.coal_iron_hills"),
		4: tr("region.subtitle.volcanic_field"), 5: tr("region.subtitle.alluvial_plain"), 6: tr("region.subtitle.arid_plateau")}.get(region, "")
	var km := extent_km()
	return tr("region.build_ui.subtitle") % [km, km, terrain] if not terrain.is_empty() else ""

## The shown region's side in km (「40」, or 「12.5」 if not whole).
func extent_km() -> String:
	var km := float(dto.get("extent_m", 40000.0)) / 1000.0
	return str(int(km)) if is_equal_approx(km, roundf(km)) else ("%.1f" % km)

## 「{画面名}（{地域名}）」 for the region-bound screens (地域・地図・立地).
func screen_title(name: String) -> String:
	return tr("region_workspace.screen_title") % [name, region_name()]

func save_world() -> Dictionary:
	if SandboxWorkspace.active: return NotebookWorkspace.save_workspace()
	ensure_data()
	var serialized := session.save_json()
	if serialized.is_empty(): return {"ok":false,"error":{"message":tr("region_workspace.save_world.message")}}
	var file := FileAccess.open(SAVE_PATH+".tmp",FileAccess.WRITE)
	if file == null: return {"ok":false,"error":{"message":tr("region_workspace.save_world.message_2")}}
	file.store_string(serialized)
	file.flush()
	var write_error := file.get_error()
	file.close()
	if write_error != OK: return {"ok":false,"error":{"message":tr("region_workspace.save_world.message_3")}}
	var renamed := DirAccess.rename_absolute(ProjectSettings.globalize_path(SAVE_PATH+".tmp"),ProjectSettings.globalize_path(SAVE_PATH))
	return {"ok":renamed==OK,"error":{"message":tr("region_workspace.save_world.message_4")}}

func load_world() -> Dictionary:
	if SandboxWorkspace.active:
		var restored: Dictionary = NotebookWorkspace.load_workspace()
		return refresh_view() if restored.get("ok", false) else restored
	ensure_data()
	var file := FileAccess.open(SAVE_PATH,FileAccess.READ)
	if file == null: return {"ok":false,"error":{"message":tr("region_workspace.load_world.message")}}
	if file.get_length()>32*1024*1024: return {"ok":false,"error":{"message":tr("region_workspace.load_world.message_2")}}
	return accept(session.load_json(file.get_as_text()))
