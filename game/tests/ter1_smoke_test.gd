extends SceneTree
## Public grid, display-only bends, shared downstream paths and a moving shore.
var failed := false

func _initialize() -> void:
	call_deferred("run")


func check(ok: bool, message: String) -> void:
	if not ok:
		failed = true
		printerr("FAIL: TER1 " + message)


func run() -> void:
	var workspace := root.get_node("RegionWorkspace")
	workspace.ensure_data()
	var dto: Dictionary = workspace.dto.duplicate(true)
	var center := Vector2(10000, 10000)
	var east := center + Vector2.RIGHT * float(dto.spacing_m)
	var north := center + Vector2.UP * float(dto.spacing_m)
	var west := center + Vector2.LEFT * float(dto.spacing_m)
	dto.rivers = [{"path": [north, center, east]}, {"path": [north, center, east]}]
	var world = load("res://scripts/region_world.gd").new()
	root.add_child(world)
	var saved: String = workspace.session.save_json()
	for light in [false, true]:
		world.build(dto, light)
		var pick: Vector2 = world.pick(world.camera.unproject_position(world.camera.focus))
		var bend := center + Vector2(1, -1) * float(dto.spacing_m) * 0.39 * (1.0 - sqrt(0.5))
		check(world._channel_distance(bend) < 0.01 and not world._clear(bend, 10), "covered bend")
		check(world._channel_distance(center.lerp(east, 0.5)) < 0.01, "continuous across grid")
		check(world._channel_distance(west) > 30.0, "no extra branch")
		var junction := dto.duplicate(true)
		junction.rivers.append({"path": [west, center, east]})
		world.build(junction, light)
		for point in [north, center, east, west]:
			check(world._channel_distance(point) < 0.01, "tributary or shared reach")
		check(world.pick(world.camera.unproject_position(world.camera.focus)) == pick, "same picking")
		junction.lake_level_m += 0.25
		world.update_public_state(junction)
		check(is_equal_approx(world.water.position.y, junction.lake_level_m), "water follows level")
		check(world.water.material_override.get_shader_parameter("elevations") == world.material.get_shader_parameter("elevations"), "same public heights")
	check(saved == workspace.session.save_json(), "display leaves the save unchanged")
	world.free()
	if not failed:
		print("TER1 PASS")
	quit(int(failed))
