extends SceneTree
const SCENES := ["region", "region_map", "facility", "lab_bench", "research_notebook", "great_works", "location_study", "orders", "ledger", "planet"]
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
	for s in SCENES:
		var out := {}
		for pass_no in 5:
			for hide in [false, true]:
				var packed: PackedScene = load("res://scenes/%s.tscn" % s)
				var n: Node = packed.instantiate()
				var t := Time.get_ticks_usec()
				if hide and n is CanvasItem: n.visible = false
				root.add_child(n)
				current_scene = n
				var a := (Time.get_ticks_usec() - t) / 1000.0
				if hide and n is CanvasItem: n.visible = true
				var b := (Time.get_ticks_usec() - t) / 1000.0
				await process_frame
				await process_frame
				await process_frame
				var c := (Time.get_ticks_usec() - t) / 1000.0
				for i in 25: await process_frame
				if pass_no > 0:
					var k := "hidden" if hide else "normal"
					if not out.has(k): out[k] = [[], [], []]
					out[k][0].append(a); out[k][1].append(b); out[k][2].append(c)
				n.free()
				current_scene = null
				await process_frame
		print("PROBE %-18s normal: add=%.0f total=%.0f   hidden build: add=%.0f shown=%.0f total=%.0f ms" % [s, med(out.normal[0]), med(out.normal[2]), med(out.hidden[0]), med(out.hidden[1]), med(out.hidden[2])])
	quit()
