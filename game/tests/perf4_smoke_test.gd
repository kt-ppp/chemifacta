extends SceneTree
## PERF4 (docs/perf/PERF4.md): what screens keep between openings is never stale.
## The region screen builds its warehouse rows once per change, the sections of
## the resource mode are built when first shown, the terrain meshes and the map's
## relief are reused only for the same grid, the top bar reads the light state,
## and a changed world (a day, a loan, a new game) shows its new values.
# Loaded when the run starts: these scripts name the autoloads, which a test script cannot at compile time.
var Bar: Script
var RegionWorld: Script
var RegionMap: Script

var checks := 0
var failed := false
var sandbox: Node


func _initialize() -> void:
	run.call_deferred()


func check(value: bool, message: String) -> bool:
	checks += 1
	if not value:
		failed = true
		printerr("FAIL: PERF4 " + message)
	return value


func frames(count: int = 4) -> void:
	for _i in count:
		await process_frame


func open(path: String) -> Node:
	if current_scene != null:
		current_scene.free()
		current_scene = null
	var scene: Node = (load(path) as PackedScene).instantiate()
	root.add_child(scene)
	current_scene = scene
	await frames()
	return scene


func run() -> void:
	Bar = load("res://scripts/sandbox_bar.gd")
	RegionWorld = load("res://scripts/region_world.gd")
	RegionMap = load("res://scripts/region_map.gd")
	sandbox = root.get_node("SandboxWorkspace")
	sandbox.background_compute = false
	check(sandbox.start_new(123, null, 8141, true).get("ok", false), "a new game")
	await bar_state()
	await rows_built_once()
	await sections_built_when_shown()
	await terrain_meshes()
	await relief()
	await facility_ground()
	await new_game_shows_new_region()
	if failed:
		print("PERF4 FAIL after %d checks" % checks)
		quit(1)
		return
	print("PERF4 PASS %d checks" % checks)
	quit(0)


## The bar's light query gives the numbers the full state does, before and after changes.
func bar_state() -> void:
	var same := func() -> bool:
		var full: Dictionary = sandbox.state()
		var bar: Dictionary = sandbox.bar_state()
		return bar.get("ok", false) and int(bar.day) == int(full.day) and int(bar.funds) == int(full.funds) \
			and int(bar.today_balance) == int(full.today_balance) and int(bar.arrears_total) == int(full.arrears_total) \
			and int(bar.speed) == int(full.speed)
	check(same.call(), "the bar's numbers are the state's at the start")
	check(sandbox.borrow_loan("small").get("ok", false), "a loan")
	check(same.call(), "and after a loan")
	var before := int(sandbox.state().day)
	check(sandbox.advance_days(1).get("ok", false), "a day")
	check(int(sandbox.bar_state().day) == before + 1 and same.call(), "and after a day")
	var screen := await open("res://scenes/ledger.tscn")
	var bar := screen.get_node("SandboxBar")
	var funds := int(sandbox.state().funds)
	check(bar._funds.text.contains(Bar.grouped(str(funds))), "the bar shows the funds: " + bar._funds.text)
	check(sandbox.borrow_loan("medium").get("ok", false) or true, "another loan if offered")
	bar.refresh()
	check(bar._funds.text.contains(Bar.grouped(str(int(sandbox.state().funds)))), "and after the next change: " + bar._funds.text)


## One change builds the warehouse rows of a region screen once, not twice.
func rows_built_once() -> void:
	for path in ["res://scenes/region.tscn", "res://scenes/region_map.tscn"]:
		var screen := await open(path)
		var inventory = screen.inventory
		check(inventory.refreshes == 1, "%s: the rows are built once when it opens (%d)" % [path, inventory.refreshes])
		check(inventory.warehouse_rows.get_child_count() > 0, path + ": the warehouse has its rows")
		var before: int = inventory.refreshes
		sandbox.changed.emit()
		await frames()
		check(inventory.refreshes == before + 1, "%s: a change builds them once (%d)" % [path, inventory.refreshes - before])
		var day_text: String = screen.day_label.text
		check(sandbox.advance_days(1).get("ok", false), "a day")
		await frames()
		check(inventory.refreshes == before + 2, "%s: and a day builds them once (%d)" % [path, inventory.refreshes - before - 1])
		check(screen.title_label.text.length() > 0, path + ": the screen is alive")


## The sections of the 資源の調査 mode are made when first shown, in place, and hidden again.
func sections_built_when_shown() -> void:
	var screen := await open("res://scenes/region_map.tscn")
	check(screen._works_panel == null and screen._mine_panel == null and screen._petroleum_panel == null, "no resource sections yet")
	screen.set_mode("resources")
	await frames()
	check(screen._works_panel != null and screen.works_panel.visible, "the works section is made and shown")
	check(screen.mine_panel.visible and screen.petroleum_panel.visible, "and the other two")
	var rows: Node = screen.works_panel.get_parent()
	check(rows.get_child(screen.works_rule.get_index() + 1) == screen.works_panel, "in its place under its rule")
	check(rows.get_child(screen.mine_rule.get_index() + 1) == screen.mine_panel, "mine section in place")
	check(rows.get_child(screen.petroleum_rule.get_index() + 1) == screen.petroleum_panel, "petroleum section in place")
	screen.set_mode("terrain")
	await frames()
	check(not screen.works_panel.visible and not screen.works_rule.visible, "hidden in the other modes")
	var three_d := await open("res://scenes/region.tscn")
	check(three_d._works_panel == null, "the 3D screen never makes them")
	check(three_d.works_panel != null and not three_d.works_panel.visible, "unless asked for, then hidden")



func terrain_meshes() -> void:
	var screen := await open("res://scenes/region.tscn")
	var dto: Dictionary = root.get_node("RegionWorkspace").dto
	var world: Node3D = screen.world
	var quality: bool = screen.lightweight
	var first: Array = world.chunks[0].meshes.duplicate()
	var vertices: int = world.metrics.mesh_vertices
	var first_vertices := PackedVector3Array(world.chunks[36].meshes[0].surface_get_arrays(0)[Mesh.ARRAY_VERTEX])
	world.build(dto, quality)
	check(world.chunks[0].meshes[0] == first[0] and world.chunks[0].meshes[2] == first[2], "the same grid reuses its meshes")
	check(int(world.metrics.mesh_vertices) == vertices and int(world.metrics.mesh_cpu_bytes) > 0, "with the same metrics")
	world.build(dto, not quality)
	check(world.chunks[0].meshes[0] != first[0], "the other quality makes its own")
	check(world.chunks[0].meshes[0].get_surface_count() == 1, "a real mesh")
	var other := dto.duplicate()
	var heights := PackedFloat32Array(dto.elevations_m)
	heights[heights.size() / 2] += 37.0
	other["elevations_m"] = heights
	world.build(other, quality)
	check(world.chunks[0].meshes[0] != first[0] and world.chunks[27].meshes[0] != null, "another grid makes new meshes")
	var changed_vertices := PackedVector3Array(world.chunks[36].meshes[0].surface_get_arrays(0)[Mesh.ARRAY_VERTEX])
	world.build(dto, quality)
	var original_vertices := PackedVector3Array(world.chunks[36].meshes[0].surface_get_arrays(0)[Mesh.ARRAY_VERTEX])
	check(changed_vertices != original_vertices and original_vertices == first_vertices, "the changed grid's mesh differs from the first, and the first is the first again")
	var level := dto.duplicate()
	level["lake_level_m"] = float(dto.lake_level_m) + 25.0
	world.build(level, quality)
	check(world.chunks[0].meshes[0] != first[0], "another lake level makes new meshes")
	world.build(dto, quality)
	var final_vertices := PackedVector3Array(world.chunks[36].meshes[0].surface_get_arrays(0)[Mesh.ARRAY_VERTEX])
	check(final_vertices == first_vertices, "the lake level's meshes do not leak into the first grid")
	# The kept meshes are bounded.
	for index in 6:
		var grid := dto.duplicate()
		var bumped := PackedFloat32Array(dto.elevations_m)
		bumped[index] += 3.0 + index
		grid["elevations_m"] = bumped
		world.build(grid, quality)
	check(RegionWorld._mesh_cache.size() <= RegionWorld.MESH_CACHE_LIMIT, "at most %d kept (%d)" % [RegionWorld.MESH_CACHE_LIMIT, RegionWorld._mesh_cache.size()])
	world.build(dto, quality)


## The map's shaded relief is reused only for the same grid.
func relief() -> void:
	var dto: Dictionary = root.get_node("RegionWorkspace").dto
	var a = RegionMap.new()
	a.set_data(dto)
	var b = RegionMap.new()
	b.set_data(dto)
	check(a._terrain_texture == b._terrain_texture and a._terrain_texture != null, "the same grid reuses its relief")
	check(a._raster_heights == b._raster_heights and a._minimum == b._minimum and a._maximum == b._maximum, "with the same heights")
	var other := dto.duplicate()
	var heights := PackedFloat32Array(dto.elevations_m)
	for index in heights.size():
		heights[index] = heights[index] * 1.5 + 11.0
	other["elevations_m"] = heights
	var c = RegionMap.new()
	c.set_data(other)
	check(c._terrain_texture != a._terrain_texture and c._maximum != a._maximum, "another grid makes its own")
	var again = RegionMap.new()
	again.set_data(dto)
	check(again._maximum == a._maximum and again._raster_heights == a._raster_heights, "the first grid again gives its own heights")
	check(RegionMap._relief_cache.size() <= RegionMap.RELIEF_CACHE_LIMIT, "at most %d kept" % RegionMap.RELIEF_CACHE_LIMIT)
	for map in [a, b, c, again]:
		map.free()


func facility_ground() -> void:
	var screen := await open("res://scenes/facility.tscn")
	var world: Node3D = screen.world
	var ground: MeshInstance3D = null
	for child in world.get_children():
		if child is MeshInstance3D and child.mesh is ArrayMesh and child.material_override is ShaderMaterial and child.mesh.get_surface_count() == 1 and child.mesh.surface_get_array_len(0) > 100000:
			ground = child
	check(ground != null, "the facility ground")
	if ground == null:
		return
	var vertices := PackedVector3Array(ground.mesh.surface_get_arrays(0)[Mesh.ARRAY_VERTEX])
	check(vertices.size() == 225 * 225 * 6, "its vertices (%d)" % vertices.size())
	var matches := true
	for index in range(0, vertices.size(), 9973):
		var v := vertices[index]
		matches = matches and absf(v.y - world.height_at(v.x, v.z)) < 0.001
	check(matches, "the ground follows the height formula")
	var ground_mesh: Mesh = ground.mesh
	var again := await open("res://scenes/facility.tscn")
	var mesh_again: Mesh = null
	for child in again.world.get_children():
		if child is MeshInstance3D and child.mesh is ArrayMesh and child.mesh.get_surface_count() == 1 and child.mesh.surface_get_array_len(0) > 100000:
			mesh_again = child.mesh
	check(mesh_again == ground_mesh, "and it is the same mesh when opened again")


## A new game with another region shows the other region, not the kept one.
func new_game_shows_new_region() -> void:
	var first := await open("res://scenes/region.tscn")
	var first_heights := PackedFloat32Array(first.world.heights)
	var first_mesh: Mesh = first.world.chunks[0].meshes[0]
	check(sandbox.start_new(321, null, 9157, true).get("ok", false), "a new game with another region")
	var second := await open("res://scenes/region.tscn")
	var second_heights := PackedFloat32Array(second.world.heights)
	check(second_heights != first_heights, "another region has another grid")
	check(second.world.chunks[0].meshes[0] != first_mesh, "and its own meshes")
	var verts := PackedVector3Array(second.world.chunks[0].meshes[0].surface_get_arrays(0)[Mesh.ARRAY_VERTEX])
	var expected: float = second.world.height_at(verts[0].x, verts[0].z)
	check(absf(verts[0].y - expected) < 0.001, "the meshes are the new grid's")
	check(second.inventory.refreshes == 1, "the new screen's rows are its own")
