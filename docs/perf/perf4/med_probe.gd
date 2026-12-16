extends SceneTree
const SCENES := ["region", "region_map", "facility", "lab_bench", "research_notebook", "great_works", "location_study", "orders", "ledger", "planet", "title"]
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
	for pass_no in 6:
		for s in SCENES:
			var packed: PackedScene = load("res://scenes/%s.tscn" % s)
			var n: Node = packed.instantiate()
			var t := Time.get_ticks_usec()
			root.add_child(n)
			current_scene = n
			var a := (Time.get_ticks_usec() - t) / 1000.0
			await process_frame
			await process_frame
			await process_frame
			var c := (Time.get_ticks_usec() - t) / 1000.0
			for i in 20: await process_frame
			if pass_no > 0:
				if not out.has(s): out[s] = [[], []]
				out[s][0].append(a); out[s][1].append(c)
			n.free()
			current_scene = null
			await process_frame
	for s in SCENES:
		print("MED %-18s add=%4.0f total=%4.0f" % [s, med(out[s][0]), med(out[s][1])])
	quit()
