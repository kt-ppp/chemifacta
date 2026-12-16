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
			var done := [false]
			sw.request_days(1, func(_r): done[0] = true)
			var worst := 0.0
			var series := []
			var t0 := Time.get_ticks_usec()
			series.append("req")
			var last := Time.get_ticks_usec()
			var guard := 0
			while guard < 3000:
				await process_frame
				var now := Time.get_ticks_usec()
				worst = maxf(worst, (now - last) / 1000.0)
				if (now - last) / 1000.0 > 40: series.append("f%d:%d" % [guard, int((now - last) / 1000.0)])
				last = now
				guard += 1
				if done[0]: break
			# frames after the day (the screen's reaction)
			for i in 6:
				await process_frame
				var now := Time.get_ticks_usec()
				worst = maxf(worst, (now - last) / 1000.0)
				series.append("after:%d" % int((now - last) / 1000.0))
				last = now
			if pass_no == 1: print("SERIES ", s, series)
			if pass_no > 0:
				if not out.has(s): out[s] = []
				out[s].append(worst)
			n.free()
			current_scene = null
			await process_frame
	for s in SCENES:
		print("DAY %-18s worst frame around the day = %4.0f ms (runs %s)" % [s, med(out[s]), str(out[s].map(func(x): return int(x)))])
	quit()
