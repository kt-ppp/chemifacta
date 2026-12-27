extends SceneTree
const Models = preload("res://scripts/model_library.gd")
var failed := false


func _initialize() -> void:
	run.call_deferred()


func check(ok: bool, what: String) -> void:
	if not ok:
		failed = true
		printerr("FAIL: MDL1 ", what)


func placements(world: Node3D) -> Array:
	var result := []
	for node: MultiMeshInstance3D in world.markers.find_children("*", "MultiMeshInstance3D", true, false):
		var mm := node.multimesh
		result.append(mm.mesh.resource_name)
		for i in mm.instance_count:
			result.append(mm.get_instance_transform(i))
	return result


func outward(arrays: Array) -> bool:
	var points: PackedVector3Array = arrays[Mesh.ARRAY_VERTEX]
	var normals: PackedVector3Array = arrays[Mesh.ARRAY_NORMAL]
	var indices: PackedInt32Array = arrays[Mesh.ARRAY_INDEX]
	for i in range(0, indices.size(), 3):
		var a := indices[i]
		var b := indices[i + 1]
		var c := indices[i + 2]
		# Godot uses clockwise front faces.
		var face := (points[c] - points[a]).cross(points[b] - points[a])
		if face.dot(normals[a] + normals[b] + normals[c]) <= 0.0:
			return false
	return true


func run() -> void:
	var ids := ["academy", "field_station", "house", "townhouse", "kilnhouse", "fan_tree",
		"spire_tree", "mine", "logging_camp", "pilot", "intake", "lead_chamber",
		"saltworks", "soda_sulfate", "soda_ammonia"]
	for id in ids:
		var mesh := Models.mesh(id)
		check(mesh != null and mesh == Models.mesh(id) and mesh.get_surface_count() == 1, id)
		if mesh == null:
			continue
		var bounds := mesh.get_aabb()
		check(bounds.position.y < 0 and bounds.end.y > 5 and bounds.end.y < 60, id + " Y up")
		check(mesh.surface_get_arrays(0)[Mesh.ARRAY_COLOR].size() > 20, id + " colors")
		check(outward(mesh.surface_get_arrays(0)), id + " winding")
	var workspace := root.get_node("RegionWorkspace")
	workspace.ensure_data()
	var dto: Dictionary = workspace.dto.duplicate(true)
	dto.intake = {"position": Vector2(5000, 5000), "downstream": Vector2(5000, 5250)}
	dto.regional_factories = [{"method_code": "saltworks", "x_m": 8000, "z_m": 5000}]
	dto.sites.append({"id": 9, "kind": "FieldStation", "x_m": 9000, "z_m": 5000})
	var world = load("res://scripts/region_world.gd").new()
	root.add_child(world)
	var cell: int = dto.forest.find(Array(dto.forest).max())
	var point := Vector3(cell % dto.side + 0.5, 0, floori(float(cell) / dto.side) + 0.5) * float(dto.spacing_m)
	for light in [false, true]:
		world.build(dto, light)
		var unique := []
		for node: MeshInstance3D in world.markers.find_children("*", "MeshInstance3D", true, false):
			unique.append(node.mesh.resource_name)
		for id in ["field_station", "academy", "intake", "pilot", "saltworks"]:
			check(unique.count(id) == 1, id + " placement")
		var town := placements(world)
		check(town.has("house") and town.has("townhouse") and town.has("kilnhouse"), "town")
		check(world.intake_hit(world.camera.unproject_position(world.intake_site)), "intake click")
		world.camera.focus = point
		world.camera.distance = 300
		world.camera.update_pose()
		world.update_lod()
		var close := placements(world)
		check(close.has("fan_tree") and close.has("spire_tree"), "forest")
		world.focus_facility()
		world.build(dto, light)
		check(placements(world) == town, "town after rebuild")
		world.camera.focus = point
		world.camera.distance = 300
		world.camera.update_pose()
		world.update_lod()
		check(placements(world) == close, "trees after rebuild")
	world.free()
	if not failed:
		print("MDL1 PASS")
	quit(int(failed))
