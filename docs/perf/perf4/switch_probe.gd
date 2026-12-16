extends SceneTree
func _initialize() -> void:
	run.call_deferred()
func ms(t: int) -> float: return (Time.get_ticks_usec() - t) / 1000.0
func run() -> void:
	var sw := root.get_node("SandboxWorkspace")
	sw.background_compute = true
	sw.research_time = true
	for i in 5: await process_frame
	sw.start_new(123, "測定", 8141, true)
	for pass_n in 2:
		for s in ["region", "region_map", "lab_bench", "research_notebook", "great_works", "planet", "location_study", "facility", "orders", "ledger"]:
			var path := "res://scenes/%s.tscn" % s
			var t := Time.get_ticks_usec()
			if current_scene: 
				current_scene.free()
			var a := ms(t); t = Time.get_ticks_usec()
			var p: PackedScene = load(path)
			var b := ms(t); t = Time.get_ticks_usec()
			var n := p.instantiate()
			var c := ms(t); t = Time.get_ticks_usec()
			root.add_child(n)
			current_scene = n
			var d := ms(t); t = Time.get_ticks_usec()
			var nodes := n.find_children("*", "", true, false).size()
			await process_frame
			await process_frame
			print("PROBE %d %-18s free=%5.0f load=%5.0f inst=%5.0f ready=%6.0f frames2=%6.0f nodes=%d" % [pass_n, s, a, b, c, d, ms(t), nodes])
			for i in 40: await process_frame
	quit()
