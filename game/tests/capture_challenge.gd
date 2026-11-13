extends SceneTree
const Fixture = preload("res://tests/challenge_fixture.gd")
var output := ""
var prefix := "m6"
var view: Control
var workspace: Node
var failed := false


func _initialize() -> void:
	call_deferred("_capture")


func show(scene: String) -> void:
	if is_instance_valid(view):
		root.remove_child(view)
		view.queue_free()
	var packed: PackedScene = load("res://scenes/" + scene + ".tscn")
	view = packed.instantiate()
	root.add_child(view)


func check(response: Dictionary) -> void:
	if not response.get("ok", false):
		printerr("FAIL: capture setup " + str(response))
		failed = true


func capture(name: String) -> void:
	for frame in range(6):
		await process_frame
	await RenderingServer.frame_post_draw
	var path := output.path_join(prefix + "-" + name + ".png")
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
	if arguments.size() > 1:
		prefix = arguments[1]
	root.size = Vector2i(1280, 720)
	Input.warp_mouse(Vector2(1270, 710))
	workspace = root.get_node("NotebookWorkspace")
	show("title")
	await capture("title-no-save" if prefix == "m61" else "title")
	view.show_name()
	view.start_new()
	await capture("request")
	view.advance_intro()
	view.advance_intro()
	await capture("request-hint")
	workspace.intro_page = 3
	show("challenge")
	await capture("challenge-unsubmitted")
	show("lab_bench")
	view.select_vessel("unknown-a")
	view._show_operation_tab(2)
	check(view.perform({"FlameTest": {"vessel": "unknown-a"}}))
	view._toggle_log_entry(0)
	await capture("flame-test")
	if prefix == "m61":
		view._toggle_log_entry(0)
		view._toggle_history()
		await capture("measurement-tab")
		view._toggle_history()
		view._toggle_log_entry(0)
		await capture("bench-notebook-expanded")
	check(Fixture.execute(workspace.lab, {"Mix": {"vessel": "unknown-a"}}))
	check(Fixture.execute(workspace.lab, {"Dry": {"vessel": "unknown-a"}}))
	show("challenge")
	check(view.submit_vessel("unknown-a"))
	await capture("challenge-failed")
	check(workspace.start_challenge(12345))
	workspace.intro_page = 3
	workspace.hints_closed = true
	check(Fixture.fractionate(workspace.lab, false))
	show("lab_bench")
	view.select_vessel("filtrate")
	view._select_option(view._filtrate, "beaker")
	view._select_option(view._paper, "paper")
	view._toggle_filter()
	await capture("wet-filter")
	view.select_vessel("paper")
	view._select_option(view._wash_source, "saturated-brine")
	view._select_option(view._wash_waste, "waste")
	view._wash_amount.value = 4
	view._wash()
	await process_frame
	var wash: Control = view.find_child("WashCrystalsButton", true, false)
	var scroll: ScrollContainer = wash.get_parent().get_parent().get_parent()
	scroll.ensure_control_visible(wash)
	await capture("wash-crystals")
	view._show_operation_tab(1)
	view._select_option(view._heat_mode, "evaporate")
	view._sync_heat_mode()
	await capture("timed-evaporation")
	check(view.perform({"Dry": {"vessel": "paper"}}))
	show("challenge")
	check(view.submit_vessel("paper"))
	await capture("challenge-passed")
	show("research_notebook")
	await capture("notebook")
	quit(1 if failed else 0)
