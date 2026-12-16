extends SceneTree
var kept := {}
func _initialize() -> void: run.call_deferred()
func ms(t: int) -> float: return (Time.get_ticks_usec() - t) / 1000.0
func collect(n: Node, meshes: bool) -> void:
	for g: GeometryInstance3D in n.find_children("*", "GeometryInstance3D", true, false):
		var mats := [g.material_override, g.material_overlay]
		var mesh: Mesh = null
		if g is MeshInstance3D:
			mesh = g.mesh
			for i in g.get_surface_override_material_count(): mats.append(g.get_surface_override_material(i))
		elif g is MultiMeshInstance3D and g.multimesh: mesh = g.multimesh.mesh
		if mesh:
			for i in mesh.get_surface_count(): mats.append(mesh.surface_get_material(i))
			if meshes: kept[mesh] = true
		for m in mats:
			if m: kept[m] = true
func visit(s: String, tag: String, keep := "") -> void:
	var t0 := Time.get_ticks_usec()
	var n: Node = (load("res://scenes/%s.tscn" % s) as PackedScene).instantiate()
	root.add_child(n)
	current_scene = n
	var a := ms(t0)
	t0 = Time.get_ticks_usec()
	for i in 3: await process_frame
	var b := ms(t0)
	for i in 20: await process_frame
	if keep != "": collect(n, keep == "mesh")
	n.free()
	current_scene = null
	await process_frame
	print("PROBE %-9s %-22s build=%.0f first frames=%.0f kept=%d" % [s, tag, a, b, kept.size()])
func run() -> void:
	var sw := root.get_node("SandboxWorkspace")
	sw.background_compute = true
	sw.research_time = true
	for i in 5: await process_frame
	sw.start_new(123, "測定", 8141, true)
	for s in ["region", "facility"]:
		kept.clear()
		await visit(s, "first")
		for i in 3: await visit(s, "nothing kept")
		await visit(s, "(collect materials)", "mat")
		for i in 3: await visit(s, "materials kept")
		await visit(s, "(collect meshes)", "mesh")
		for i in 3: await visit(s, "materials+meshes kept")
	kept.clear()
	quit()
