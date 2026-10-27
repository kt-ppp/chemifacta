extends SceneTree
## Real Godot rendering using the same LAB fixture as the headless integration.
const Fixture = preload("res://tests/notebook_fixture.gd")
var output := ""
var view: Control
var failed := false


func _initialize() -> void:
	call_deferred("_capture")


func capture(name: String) -> void:
	for frame in range(6):
		await process_frame
	await RenderingServer.frame_post_draw
	var path := output.path_join("m52-" + name + ".png")
	if root.get_texture().get_image().save_png(path) != OK:
		printerr("FAIL: PNG save " + path)
		failed = true
	else:
		print("Screenshot: " + path)


func _capture() -> void:
	var arguments := OS.get_cmdline_user_args()
	if arguments.is_empty() or DisplayServer.get_name() == "headless":
		printerr("FAIL: capture requires a graphical display and output path")
		quit(1)
		return
	output = arguments[0]
	root.size = Vector2i(1280, 720)
	Input.warp_mouse(Vector2(1270, 710))
	var workspace: Node = root.get_node("NotebookWorkspace")
	workspace.ensure_sessions()
	workspace.notebook = ClassDB.instantiate("NotebookSession")
	var fixture := Fixture.populate(workspace.notebook)
	if not fixture.get("ok", false):
		printerr("FAIL: fixture " + str(fixture))
		quit(1)
		return
	workspace.lab = fixture.labs[2]
	var packed: PackedScene = load("res://scenes/research_notebook.tscn")
	view = packed.instantiate()
	root.add_child(view)
	view.selected_records = fixture.graph_record_ids.duplicate()
	view.choose(view._x_axis, "base_volume")
	view.update_graph()
	view.select_record(2)
	view.select_claim(1)
	await capture("overview")
	var claim_scroll: ScrollContainer = view.find_child("ClaimControlsScroll", true, false)
	claim_scroll.scroll_vertical = 100000
	await capture("claim-reproducible")
	view.select_record(2)
	view.toggle_step(5)
	for frame in range(4):
		await process_frame
	var detail_scroll: ScrollContainer = view.find_child("RecordDetailScroll", true, false)
	detail_scroll.scroll_vertical = 100000
	await capture("record-detail")
	# Show the existing bench with the new recording and template actions.
	root.remove_child(view)
	view.queue_free()
	packed = load("res://scenes/lab_bench.tscn")
	view = packed.instantiate()
	root.add_child(view)
	await capture("bench")
	view._notebook_forms.record_dialog()
	await capture("record-form")
	quit(1 if failed else 0)
