extends SceneTree
## UI4 (docs/design/ui4-progress-bars.md 2.3): where a cold 3D preparation spends its time (ms).
func _initialize() -> void: run.call_deferred()
func ms(t: int) -> float: return (Time.get_ticks_usec() - t) / 1000.0
func run() -> void:
	var sw := root.get_node("SandboxWorkspace")
	for i in 5: await process_frame
	sw.start_new(123, "Probe", 8141, true)
	for path in ["res://scenes/region.tscn", "res://scenes/facility.tscn"]:
		var t := Time.get_ticks_usec()
		ResourceLoader.load_threaded_request(path, "PackedScene", true)
		var wait := 0
		while ResourceLoader.load_threaded_get_status(path) == ResourceLoader.THREAD_LOAD_IN_PROGRESS:
			await process_frame
			wait += 1
		var packed: PackedScene = ResourceLoader.load_threaded_get(path)
		var t_load := ms(t)
		t = Time.get_ticks_usec()
		var n: Node = packed.instantiate()
		var t_inst := ms(t)
		t = Time.get_ticks_usec()
		root.add_child(n)
		var t_ready := ms(t)
		var fr := []
		if OS.get_cmdline_user_args().has("split"):
			var groups: Dictionary = {}
			for g: GeometryInstance3D in n.find_children("*", "GeometryInstance3D", true, false):
				var m: Material = g.material_override
				if m == null and g is MeshInstance3D and (g as MeshInstance3D).mesh != null and (g as MeshInstance3D).mesh.get_surface_count() > 0:
					m = (g as MeshInstance3D).mesh.surface_get_material(0)
				if m == null and g is MultiMeshInstance3D and g.multimesh != null and g.multimesh.mesh != null:
					m = g.multimesh.mesh.surface_get_material(0)
				if not groups.has(m): groups[m] = []
				groups[m].append(g)
				g.visible = false
			print("PROBE   groups=%d" % groups.size())
			for m in groups:
				for g: GeometryInstance3D in groups[m]: g.visible = true
				var tf := Time.get_ticks_usec()
				await process_frame
				fr.append("%.0f" % ms(tf))
		for i in 4:
			var tf := Time.get_ticks_usec()
			await process_frame
			fr.append("%.0f" % ms(tf))
		print("PROBE %s threaded_load=%.0f (frames waited %d) instantiate=%.0f add_child(ready)=%.0f frames=%s" % [path.get_file(), t_load, wait, t_inst, t_ready, fr])
		t = Time.get_ticks_usec()
		root.remove_child(n)
		n.free()
		await process_frame
		print("PROBE   remove+free=%.0f" % ms(t))
	quit()
