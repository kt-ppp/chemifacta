extends SceneTree
# MODE=base: new game, 2 days with screens open, save S1, 5 more days, save SB.
# MODE=now : load S1 (written by the base tree), 5 days with screens open, save SC.
var OUT := OS.get_environment("OUT")
func _initialize() -> void: run.call_deferred()
func open_screens(names: Array) -> Node:
	var last: Node = null
	for s in names:
		if current_scene: current_scene.free()
		var n: Node = (load("res://scenes/%s.tscn" % s) as PackedScene).instantiate()
		root.add_child(n)
		current_scene = n
		for i in 10: await process_frame
		last = n
	return last
func days(sw: Node, count: int) -> void:
	for d in count:
		await open_screens(["region", "lab_bench", "ledger", "facility", "region_map", "orders"].slice(d % 3, d % 3 + 3))
		var r: Dictionary = sw.advance_days(1)
		if not r.get("ok", false): print("SAVE advance failed ", r)
		for i in 5: await process_frame
func run() -> void:
	var sw := root.get_node("SandboxWorkspace")
	var nb := root.get_node("NotebookWorkspace")
	sw.background_compute = false
	sw.research_time = true
	for i in 5: await process_frame
	if OS.get_environment("MODE") == "base":
		sw.start_new(123, "測定", 8141, true)
		await days(sw, 2)
		print("SAVE s1 ", nb.save_workspace(OUT + "/s1.json").get("ok"))
		await days(sw, 5)
		print("SAVE sb ", nb.save_workspace(OUT + "/sb.json").get("ok"))
	else:
		sw.start_new(999, "x", 1, true)
		var r: Dictionary = nb.load_workspace(OUT + "/s1.json")
		print("SAVE load ", r.get("ok"), " ", str(r.get("error", ""))) 
		await days(sw, 5)
		print("SAVE sc ", nb.save_workspace(OUT + "/sc.json").get("ok"))
	quit()
