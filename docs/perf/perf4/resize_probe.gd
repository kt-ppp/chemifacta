extends SceneTree
var last := 0
func _initialize() -> void: run.call_deferred()
func one() -> float:
	await process_frame
	var now := Time.get_ticks_usec()
	var d := (now - last) / 1000.0
	last = now
	return d
func drag(tag: String) -> void:
	for i in 20: await one()
	var f := []
	for i in 60:
		DisplayServer.window_set_size(Vector2i(1280 + i * 9, 720 + i * 5))
		f.append(await one())
	f.sort()
	print("PROBE %-40s median=%.0f p90=%.0f max=%.0f ms" % [tag, f[30], f[54], f[-1]])
	DisplayServer.window_set_size(Vector2i(1280, 720))
	for i in 20: await one()
func run() -> void:
	await drag("empty, stretch on")
	var sw := root.get_node("SandboxWorkspace")
	sw.background_compute = true
	sw.research_time = true
	sw.start_new(123, "測定", 8141, true)
	for s in ["planet", "lab_bench", "region"]:
		change_scene_to_file("res://scenes/%s.tscn" % s)
		for i in 60: await one()
		await drag(s + " as is")
		root.oversampling_override = 1.0
		await drag(s + " oversampling fixed")
		root.oversampling_override = 0.0
		root.content_scale_mode = Window.CONTENT_SCALE_MODE_DISABLED
		await drag(s + " stretch off")
		root.content_scale_mode = Window.CONTENT_SCALE_MODE_CANVAS_ITEMS
		current_scene.visible = false
		await drag(s + " hidden")
		current_scene.visible = true
	quit()
