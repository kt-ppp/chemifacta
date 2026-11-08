extends Node
## Region state survives navigation; DTO contains only map data and observations.
const SAVE_PATH := "user://region-world.json"
var session: WorldSession
var dto: Dictionary = {}
var last_error := ""
var selected := Vector2(20000,20000)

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
	dto = {"ok":true,"seed":result.seed,"day":result.day,"side":terrain.side,"spacing_m":float(terrain.spacing_m),"extent_m":float(terrain.extent_m),"elevations_m":PackedFloat32Array(terrain.elevations_m),"geology":terrain.geology,"lakes":result.lakes,"rivers":[],"cities":[],"sites":result.sites,"facilities":result.facilities,"knowledge":[],"pending_surveys":result.pending_surveys,"lake_level_m":0.0}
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
	dto.facility_marker = _facility_marker(dto)
	return result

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
		return result if not result.get("ok", false) else session.get_view()
	return accept(session.advance_days(days))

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
		return session.get_view() if restored.get("ok", false) else restored
	ensure_data()
	var file := FileAccess.open(SAVE_PATH,FileAccess.READ)
	if file == null: return {"ok":false,"error":{"message":tr("region_workspace.load_world.message")}}
	if file.get_length()>32*1024*1024: return {"ok":false,"error":{"message":tr("region_workspace.load_world.message_2")}}
	return accept(session.load_json(file.get_as_text()))
