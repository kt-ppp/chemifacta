extends SceneTree
var view: Control
var output := ""
var failed := false

func _initialize() -> void:
	call_deferred("run")

func capture(name: String) -> void:
	for index in range(8): await process_frame
	await RenderingServer.frame_post_draw
	var path := output.path_join("m12ui-" + name + ".png")
	if root.get_texture().get_image().save_png(path) != OK:
		failed = true
		printerr("FAIL: screenshot " + path)

func run() -> void:
	var args := OS.get_cmdline_user_args()
	if args.is_empty() or DisplayServer.get_name()=="headless":
		printerr("FAIL: graphical display and output path required")
		quit(1)
		return
	output = args[0]
	root.size = Vector2i(1280,720)
	Input.warp_mouse(Vector2(1270,710))
	view = load("res://scenes/location_study.tscn").instantiate()
	root.add_child(view)
	await process_frame
	view.set_stage("before")
	await capture("before")
	view.set_stage("after")
	await capture("after")
	var summary := {"options":view.result.options,"candidate_count":view.result.map.candidates.size(),"feasible_count":view.result.after.candidates.size(),"before":view.result.before.best.duplicate(true),"after":view.result.after.best.duplicate(true),"break_even":view.result.break_even,"explanation":view.result.explanation,"renderer":RenderingServer.get_current_rendering_method(),"adapter":RenderingServer.get_video_adapter_name(),"note":"暫定・ゲーム上の簡略化。明示的な調査済み比較シナリオ。"}
	# Keep the inspectable public accounting compact; path polylines are in the API.
	summary.before.erase("flows")
	summary.after.erase("flows")
	var report := FileAccess.open(output.path_join("m12ui-evaluation.json"),FileAccess.WRITE)
	if report == null:
		failed = true
	else:
		report.store_string(JSON.stringify(summary,"\t"))
	# Wider view exposes detailed API explanation and more flow rows.
	root.content_scale_size = Vector2i(1600,1000)
	root.size = Vector2i(1600,1000)
	await capture("breakdown")
	root.content_scale_size = Vector2i(1280,720)
	root.size = Vector2i(1280,720)
	view.price.value = 100.0
	view.refresh()
	view.set_stage("after")
	await capture("break-even")
	print("M12UI CAPTURE PASS" if not failed else "FAIL: M12UI capture")
	quit(1 if failed else 0)
