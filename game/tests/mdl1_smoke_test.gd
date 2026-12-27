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
	great_works()
	facility_models()
	var workspace := root.get_node("RegionWorkspace")
	workspace.ensure_data()
	var dto: Dictionary = workspace.dto.duplicate(true)
	dto.intake = {"position": Vector2(5000, 5000), "downstream": Vector2(5000, 5250)}
	dto.regional_factories = [{"method_code": "saltworks", "x_m": 8000, "z_m": 5000}]
	dto.standing = [{"kind": "mine", "x_m": 11000.0, "z_m": 5000.0}, {"kind": "logging_camp", "x_m": 12000.0, "z_m": 5000.0}, {"kind": "glassworks", "x_m": 13000.0, "z_m": 5000.0}]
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
		for id in ["field_station", "academy", "intake", "pilot", "saltworks", "mine", "logging_camp"]:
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
	await screen()
	if not failed:
		print("MDL1 PASS")
	quit(int(failed))


## A camp built in the sandbox stands in the 3D view of the region screen.
func screen() -> void:
	var sandbox := root.get_node("SandboxWorkspace")
	change_scene_to_file("res://scenes/title.tscn")
	for _i in 20: await process_frame
	current_scene.show_name()
	current_scene.start_new()
	for _i in 30: await process_frame
	sandbox.session.call("build_works_in", root.get_node("RegionWorkspace").session, 1, "logging_camp", 20000, 29000, 0.5, -1)
	change_scene_to_file("res://scenes/region.tscn")
	for _i in 40: await process_frame
	var camps := 0
	for node: MeshInstance3D in current_scene.world.markers.find_children("*", "MeshInstance3D", true, false):
		if node.mesh.resource_name == "logging_camp":
			camps += 1
			check(Vector2(node.position.x, node.position.z).distance_to(Vector2(20000, 29000)) < 1.0, "camp position")
	check(camps == 1, "the camp stands in the 3D view")
	check((current_scene.world.data.get("works", []) as Array).is_empty(), "the 2D list stays empty")


func great_works() -> void:
	var scaffold := Models.mesh("work_scaffold")
	check(scaffold.get_aabb().end.y > 10 and outward(scaffold.surface_get_arrays(0)), "scaffold")
	for id: String in load("res://scripts/great_works_text.gd").WORKS:
		var count := 0
		var footprint := Vector2.ZERO
		for stage in 3:
			var mesh := Models.mesh(id, stage)
			var label := "%s stage %d" % [id, stage]
			check(mesh != null and mesh == Models.mesh(id, stage), label)
			if mesh == null:
				continue
			var bounds := mesh.get_aabb()
			var size := Vector2(bounds.size.x, bounds.size.z)
			if stage == 0:
				footprint = size
			check(bounds.position.y < 0 and size == footprint, label + " foundation")
			var arrays := mesh.surface_get_arrays(0)
			check(arrays[Mesh.ARRAY_INDEX].size() > count and outward(arrays), label + " construction")
			count = arrays[Mesh.ARRAY_INDEX].size()


func facility_models() -> void:
	var ids := ["foundation", "saddle"]
	ids.append_array(load("res://scripts/facility_data.gd").TYPES.keys())
	for id in ids:
		var mesh := Models.mesh("unit_" + id)
		check(mesh != null and mesh.get_surface_count() == 1, id)
		if mesh == null:
			continue
		var bounds := mesh.get_aabb()
		check(bounds.position.x >= -9.25 and bounds.end.x <= 9.25, id + " width")
		check(bounds.position.z >= -8.75 and bounds.end.z <= 8.75, id + " depth")
		if id not in ["foundation", "saddle"]:
			check(is_equal_approx(bounds.position.y, 0.83) and bounds.end.y < 17, id + " ground and label")
		check(outward(mesh.surface_get_arrays(0)), id + " winding")
