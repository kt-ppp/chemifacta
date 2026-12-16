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
var View: Script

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
	View = load("res://scripts/research_notebook.gd")
	sandbox = root.get_node("SandboxWorkspace")
	sandbox.background_compute = false
	check(sandbox.start_new(123, null, 8141, true).get("ok", false), "a new game")
	await bar_state()
	await rows_built_once()
	await sections_built_when_shown()
	await terrain_meshes()
	await relief()
	await facility_ground()
	await world_materials_held()
	await new_game_shows_new_region()
	await hidden_build_helper()
	await screens_built_hidden_are_shown()
	await rebuilds_keep_focus_and_scroll()
	await tool_panels_shown()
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
## PERF4c: the materials of a 3D world's last visit are held (their shaders stay
## compiled), one visit at a time, and a new visit makes its own.
func world_materials_held() -> void:
	var keeper := preload("res://scripts/material_keeper.gd")
	for entry: Array in [["region", "res://scenes/region.tscn"], ["facility", "res://scenes/facility.tscn"]]:
		await open(entry[1])
		await open("res://scenes/ledger.tscn")
		var held := keeper.count(entry[0])
		check(held > 0, "%s: materials held after the screen is closed (%d)" % [entry[0], held])
		var before: Array = keeper._kept[entry[0]]
		await open(entry[1])
		await open("res://scenes/ledger.tscn")
		check(keeper.count(entry[0]) <= held * 2, "%s: the held materials do not pile up (%d)" % [entry[0], keeper.count(entry[0])])
		check(not before.any(func(item: Material) -> bool: return item in keeper._kept[entry[0]]), "%s: a new visit uses its own materials" % entry[0])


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


## PERF4b: `View.build_hidden` hides, builds, shows in the same call.
func hidden_build_helper() -> void:
	var host := VBoxContainer.new()
	root.add_child(host)
	var seen := []
	View.build_hidden(host, func() -> void: seen.append(host.visible))
	check(seen == [false] and host.visible, "a node is hidden while built and shown after")
	var early := func() -> void:
		seen.append("early")
		return
	View.build_hidden(host, early)
	check(host.visible, "shown after a build that returns early")
	host.visible = false
	var inside_seen := []
	View.build_hidden(host, func() -> void: inside_seen.append(host.visible))
	check(not host.visible and inside_seen == [false], "a node that was hidden stays hidden")
	host.visible = true
	var a := VBoxContainer.new()
	var b := VBoxContainer.new()
	b.visible = false
	host.add_child(a)
	host.add_child(b)
	View.build_hidden([a, b, null], func() -> void: seen.append([a.visible, b.visible]))
	check(seen[-1] == [false, false] and a.visible and not b.visible, "a list: shown ones come back, the hidden one stays hidden")
	var freed := VBoxContainer.new()
	host.add_child(freed)
	View.build_hidden(freed, func() -> void: freed.free())
	check(not is_instance_valid(freed), "a node freed during the build is no problem")
	# The scroll position of rows rebuilt in a hidden box stays.
	var scroll := ScrollContainer.new()
	scroll.custom_minimum_size = Vector2(200, 100)
	var rows := VBoxContainer.new()
	scroll.add_child(rows)
	host.add_child(scroll)
	var fill := func() -> void:
		for child in rows.get_children():
			rows.remove_child(child)
			child.queue_free()
		for index in 60:
			var label := Label.new()
			label.text = "row %d" % index
			rows.add_child(label)
	View.build_hidden(rows, fill)
	await frames()
	scroll.scroll_vertical = 400
	await frames()
	check(scroll.scroll_vertical == 400, "the box scrolls (%d)" % scroll.scroll_vertical)
	View.build_hidden(rows, fill)
	check(scroll.scroll_vertical == 400, "the scroll position stays at once")
	await frames()
	check(scroll.scroll_vertical == 400, "and after the frame (%d)" % scroll.scroll_vertical)
	host.free()


## Every screen is shown and its parts that were meant to be hidden are hidden.
func screens_built_hidden_are_shown() -> void:
	check(sandbox.start_new(123, null, 8141, true).get("ok", false), "the first game again")
	for name in ["region", "region_map", "facility", "lab_bench", "research_notebook", "great_works", "location_study", "orders", "ledger", "planet", "title", "formula_lab", "legacy_challenge"]:
		var screen := await open("res://scenes/%s.tscn" % name)
		check(screen.visible and screen.is_visible_in_tree(), name + ": shown after it is built")
		var margin: Node = null
		for child in screen.get_children():
			if child is MarginContainer: margin = child
		check(margin != null and (margin as Control).visible, name + ": its body is shown")
		var bar := screen.get_node_or_null("SandboxBar")
		if bar != null:
			check(bar.visible and bar.is_visible_in_tree(), name + ": the top bar is shown")
			check(not bar._advancing.visible and not bar._arrears.visible, name + ": the bar's hidden labels stay hidden")
		check(screen.size.x > 100.0 and screen.size.y > 100.0, name + ": it has a size")
	var ledger := await open("res://scenes/ledger.tscn")
	for hidden_name in ["InstitutionNameInput", "ConfirmInstitutionName", "CancelInstitutionName", "InstitutionNameError", "InstitutionNameNotice", "LedgerSummaryNote"]:
		var node: Control = ledger.find_child(hidden_name, true, false)
		check(node != null and not node.visible, "ledger: %s stays hidden" % hidden_name)
	var edit: Control = ledger.find_child("EditInstitutionName", true, false)
	check(edit != null and edit.is_visible_in_tree(), "ledger: the edit button is shown")
	check(ledger._rows.get_child_count() > 0 or ledger._loan_rows.get_child_count() > 0, "ledger: its rows are built")
	var works := await open("res://scenes/great_works.tscn")
	check(not works.find_child("GreatWorkScreenError", true, false).visible, "great works: the error line stays hidden")
	check(works._phases.visible and works._cards.visible and works._next.visible and works._cards.get_child_count() > 0, "great works: the rebuilt boxes are shown with their parts")
	var map := await open("res://scenes/region_map.tscn")
	map.set_mode("terrain")
	await frames()
	map.inventory.warehouse_rows.visible = false
	map.inventory.refresh()
	check(not map.inventory.warehouse_rows.visible, "a box hidden on purpose stays hidden through a rebuild")
	map.inventory.warehouse_rows.visible = true
	map.inventory.refresh()
	check(map.inventory.warehouse_rows.visible and map.inventory.factory_rows.visible and map.inventory.factory_details.visible, "the rebuilt boxes are shown")


func focus_owner() -> Control:
	return root.gui_get_focus_owner()


func buttons_outside(screen: Node, boxes: Array) -> Array:
	var found := []
	for button: Button in screen.find_children("*", "Button", true, false):
		var inside := false
		for box: Node in boxes:
			if box.is_ancestor_of(button):
				inside = true
		if not inside and button.is_visible_in_tree() and button.focus_mode == Control.FOCUS_ALL and not button.disabled:
			found.append(button)
	return found


## A rebuild leaves the keyboard focus and the scroll position of the screen as they were.
func rebuilds_keep_focus_and_scroll() -> void:
	var formula := await open("res://scenes/formula_lab.tscn")
	check(focus_owner() == formula.formula_input, "formula lab: the input has the focus when it opens")
	check(formula.formula_input.caret_column == formula.formula_input.text.length(), "and its caret is at the end")
	# The region screen: a button outside the rebuilt boxes keeps the focus.
	for path in ["res://scenes/region.tscn", "res://scenes/region_map.tscn"]:
		var region := await open(path)
		var day: Button = region.find_child("AdvanceRegionDay", true, false)
		day.grab_focus()
		check(focus_owner() == day, path + ": the day button has the focus")
		sandbox.changed.emit()
		await frames()
		check(focus_owner() == day, path + ": and keeps it through a rebuild")
	var lab := await open("res://scenes/lab_bench.tscn")
	var boxes := [lab._reagent_rows, lab._apparatus_rows, lab._indicator_rows, lab._cards, lab._measurements, lab._log_rows]
	var outside := buttons_outside(lab, boxes)
	check(not outside.is_empty(), "lab bench: a button outside the rebuilt boxes")
	if not outside.is_empty():
		var button: Button = outside[0]
		button.grab_focus()
		check(focus_owner() == button, "lab bench: it takes the focus")
		lab.refresh_state()
		await frames()
		check(focus_owner() == button, "and keeps it through a rebuild")
	check(lab._reagent_rows.get_child_count() > 0 and lab._reagent_rows.visible and lab._cards.visible and lab._log_rows.visible, "lab bench: the rebuilt boxes are shown with their parts")
	# The ledger: the name field being edited keeps the focus.
	var ledger := await open("res://scenes/ledger.tscn")
	ledger.edit_institution_name()
	check(focus_owner() == ledger._institution_input, "ledger: the name field has the focus")
	sandbox.changed.emit()
	await frames()
	check(focus_owner() == ledger._institution_input and ledger._institution_input.visible, "ledger: and keeps it through a change")
	# Scroll positions of the rebuilt screens.
	var works := await open("res://scenes/great_works.tscn")
	var scroll: ScrollContainer = works._scroll
	var maximum := int(scroll.get_v_scroll_bar().max_value)
	if maximum > 40:
		scroll.scroll_vertical = maximum / 2
		await frames()
		var at := scroll.scroll_vertical
		sandbox.changed.emit()
		await frames()
		check(scroll.scroll_vertical == at, "great works: the scroll position stays (%d)" % at)
	else:
		check(false, "great works: should be long enough to scroll (%d)" % maximum)


## The tool panels over a screen are built hidden and then shown, with their hidden parts hidden.
func tool_panels_shown() -> void:
	var screen := await open("res://scenes/facility.tscn")
	for panel_script in ["recovery_panel", "sulfuric_panel"]:
		var panel: Control = load("res://scripts/%s.gd" % panel_script).open(screen, "pilot")
		await frames()
		check(panel.visible and panel.is_visible_in_tree(), panel_script + ": shown after it is built")
		check(panel.get_parent().name == "ToolPanelLayer" and panel.size.x > 100.0 and panel.size.y > 100.0, panel_script + ": placed in its layer")
		var close: Button = panel.find_child("Close*", true, false)
		check(close != null and close.is_visible_in_tree() and close.text.length() > 0, panel_script + ": its close button is shown")
		if panel_script == "recovery_panel":
			check(not panel.preheater_box.visible and not panel.liquor_reagents.visible and not panel.recovery_prediction_text.visible, "recovery panel: its hidden parts stay hidden")
			check(panel.stripper_design.visible and panel.lime.is_visible_in_tree(), "recovery panel: and the pilot's parts are shown")
		screen.get_node("ToolPanelLayer").free()
		await frames()
