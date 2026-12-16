extends SceneTree
# usage: OUT=/dir SHOTS=... godot ... -s shot_probe.gd
var SCENES: Array = ["title", "region", "region_map", "facility", "lab_bench", "research_notebook", "great_works", "location_study", "orders", "ledger", "planet", "formula_lab"]
func _initialize() -> void: run.call_deferred()
func shot(n: String) -> void:
	for i in 40: await process_frame
	var img := root.get_texture().get_image()
	img.save_png(OS.get_environment("OUT") + "/" + n + ".png")
func run() -> void:
	var sw := root.get_node("SandboxWorkspace")
	sw.background_compute = false
	sw.research_time = true
	root.size = Vector2i(1280, 720)
	for i in 5: await process_frame
	sw.start_new(123, "測定", 8141, true)
	for phase in ["day0", "day1"]:
		for s in SCENES:
			var n: Node = (load("res://scenes/%s.tscn" % s) as PackedScene).instantiate()
			root.add_child(n)
			current_scene = n
			await shot(phase + "_" + s)
			n.free()
			current_scene = null
			await process_frame
		if phase == "day0":
			sw.advance_days(1)
			# an open screen rebuilt by a day
	# rebuilt-in-place: open, then advance a day while open
	for s in ["ledger", "lab_bench", "region_map", "facility", "great_works", "orders"]:
		var n: Node = (load("res://scenes/%s.tscn" % s) as PackedScene).instantiate()
		root.add_child(n)
		current_scene = n
		for i in 20: await process_frame
		sw.advance_days(1)
		await shot("rebuilt_" + s)
		n.free()
		current_scene = null
		await process_frame
	quit()
