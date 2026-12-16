extends SceneTree
## UI4 (docs/design/ui4-progress-bars.md 2.3, 4): the time of each stage of a new game and of
## a continued game (ms). Run with a window (tools/play-gpu.sh's environment) and a temporary
## XDG_DATA_HOME: `godot --path game --rendering-driver opengl3 --audio-driver Dummy -s <this>`.
func _initialize() -> void: run.call_deferred()
func ms(t: int) -> float: return (Time.get_ticks_usec() - t) / 1000.0
func run() -> void:
	var sw := root.get_node("SandboxWorkspace")
	sw.background_compute = false
	for i in 5: await process_frame
	var nb := root.get_node("NotebookWorkspace")
	for round in 3:
		print("== round %d: new game" % round)
		# The same calls, in the same order, as SandboxWorkspace.start_new.
		var t := Time.get_ticks_usec()
		var candidate: RefCounted = ClassDB.instantiate("EconomySession")
		candidate.start(123)
		candidate.set_institution_name("測定")
		var a := ms(t)
		t = Time.get_ticks_usec()
		nb.start_challenge(123)
		var b := ms(t)
		t = Time.get_ticks_usec()
		nb.lab.load_scenario("sandbox-lab-v1", 123)
		var c := ms(t)
		t = Time.get_ticks_usec()
		var world := WorldSession.new()
		var result: Dictionary = world.generate_region(8141)
		var d := ms(t)
		t = Time.get_ticks_usec()
		candidate.configure_transport(world)
		var e := ms(t)
		t = Time.get_ticks_usec()
		candidate.start_society_limits(world)
		var f := ms(t)
		t = Time.get_ticks_usec()
		var all: Dictionary = sw.start_new(123, "測定", 8141, true)
		var whole := ms(t)
		print("PROBE new  session=%.0f challenge=%.0f lab_scenario=%.0f region=%.0f transport=%.0f limits=%.0f | start_new whole=%.0f" % [a, b, c, d, e, f, whole])
		sw.save_workspace()
		# Continue.
		t = Time.get_ticks_usec()
		var loaded: Dictionary = sw.load_workspace()
		print("PROBE continue load_workspace=%.0f ok=%s" % [ms(t), loaded.get("ok", false)])
		# Scene and 3D.
		for s in ["region", "facility"]:
			t = Time.get_ticks_usec()
			var packed: PackedScene = load("res://scenes/%s.tscn" % s)
			var tl := ms(t)
			t = Time.get_ticks_usec()
			var n: Node = packed.instantiate()
			root.add_child(n)
			current_scene = n
			var ti := ms(t)
			t = Time.get_ticks_usec()
			var f3 := []
			for i in 4:
				var tf := Time.get_ticks_usec()
				await process_frame
				f3.append("%.0f" % ms(tf))
			print("PROBE scene %-8s load=%.0f instantiate+ready=%.0f frames=%s" % [s, tl, ti, f3])
			for i in 10: await process_frame
			n.free()
			current_scene = null
			await process_frame
	quit()
