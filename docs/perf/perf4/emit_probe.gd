extends SceneTree
var SCENES: Array = (OS.get_environment("SCENES").split(",") if OS.get_environment("SCENES") != "" else ["region", "region_map", "facility", "lab_bench", "research_notebook", "ledger", "great_works", "location_study", "orders", "planet"])
func _initialize() -> void: run.call_deferred()
func med(v: Array) -> float:
	v.sort()
	return v[v.size() / 2]
func run() -> void:
	var sw := root.get_node("SandboxWorkspace")
	sw.background_compute = true
	sw.research_time = true
	for i in 5: await process_frame
	sw.start_new(123, "測定", 8141, true)
	var out := {}
	for pass_no in 4:
		for s in SCENES:
			var n: Node = (load("res://scenes/%s.tscn" % s) as PackedScene).instantiate()
			root.add_child(n)
			current_scene = n
			for i in 25: await process_frame
			sw.advance_days(1)
			for i in 10: await process_frame
			var t := Time.get_ticks_usec()
			sw.changed.emit()
			var a := (Time.get_ticks_usec() - t) / 1000.0
			await process_frame
			await process_frame
			var b := (Time.get_ticks_usec() - t) / 1000.0
			if pass_no > 0:
				if not out.has(s): out[s] = [[], []]
				out[s][0].append(a); out[s][1].append(b)
			n.free()
			current_scene = null
			await process_frame
	for s in SCENES:
		print("EMIT %-18s handlers=%4.0f  +2 frames=%4.0f ms" % [s, med(out[s][0]), med(out[s][1])])
	quit()
