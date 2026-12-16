extends SceneTree
func _initialize() -> void: run.call_deferred()
func ms(t: int) -> float: return (Time.get_ticks_usec() - t) / 1000.0
func run() -> void:
	var sw := root.get_node("SandboxWorkspace")
	sw.background_compute = true
	sw.research_time = true
	for i in 5: await process_frame
	sw.start_new(123, "測定", 8141, true)
	var first := true
	for s in ["region", "facility"]:
		for v in ["as is", "as is", "no 3d viewport", "msaa off", "no shadow", "no env", "geometry hidden", "as is"]:
			var n: Node = (load("res://scenes/%s.tscn" % s) as PackedScene).instantiate()
			root.add_child(n)
			current_scene = n
			var t0 := Time.get_ticks_usec()
			var vps := n.find_children("*", "SubViewport", true, false)
			for vp: SubViewport in vps:
				match v:
					"no 3d viewport": vp.render_target_update_mode = SubViewport.UPDATE_DISABLED
					"msaa off": vp.msaa_3d = Viewport.MSAA_DISABLED
			if v == "no shadow":
				for l: Light3D in n.find_children("*", "Light3D", true, false): l.shadow_enabled = false
			if v == "no env":
				for w: WorldEnvironment in n.find_children("*", "WorldEnvironment", true, false): w.environment = null
			if v == "geometry hidden":
				for g: GeometryInstance3D in n.find_children("*", "GeometryInstance3D", true, false): g.visible = false
			var f := []
			for i in 6:
				var t := Time.get_ticks_usec()
				await process_frame
				f.append("%.0f" % ms(t))
			print("PROBE %-9s %-16s sum=%.0f frames=%s vps=%s" % [s, v, ms(t0), f, vps.map(func(x): return [x.size, x.msaa_3d])])
			for i in 25: await process_frame
			n.free()
			current_scene = null
			await process_frame
	quit()
