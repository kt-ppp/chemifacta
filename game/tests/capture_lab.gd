extends SceneTree
## Captures actual M5.1 rendering at the minimum supported resolution.

var view: Control
var output: String
var failed := false


func _initialize() -> void:
	call_deferred("_capture")


func action(operation: Dictionary) -> void:
	var response: Dictionary = view.session.execute_json(JSON.stringify(operation))
	if not response.ok:
		printerr("FAIL: capture setup: " + str(response))
		failed = true
	view.refresh_state()


func reset() -> void:
	view.session.load_scenario("free-bench-v1", 12345)
	view._expanded_log.clear()
	view._history_scroll.visible = false
	view._show_operation_tab(0)
	view.select_vessel("beaker-1")
	view.refresh_state()


func transfer(from: String, to: String, fraction: float) -> void:
	action({"Transfer": {"from": from, "to": to, "fraction": fraction, "selection": "Liquid"}})


func capture(name: String) -> void:
	for frame in range(5):
		await process_frame
	await RenderingServer.frame_post_draw
	var path := output.path_join("m51-" + name + ".png")
	if root.get_texture().get_image().save_png(path) != OK:
		printerr("FAIL: PNG save: " + path)
		failed = true
	else:
		print("Screenshot: " + path)


func _capture() -> void:
	var arguments := OS.get_cmdline_user_args()
	if arguments.is_empty() or DisplayServer.get_name() == "headless":
		printerr("FAIL: capture requires output path and a graphical display")
		quit(1)
		return
	output = arguments[0]
	root.size = Vector2i(1280, 720)
	var packed: PackedScene = load("res://scenes/lab_bench.tscn")
	view = packed.instantiate()
	root.add_child(view)
	await capture("initial")
	view._select_option(view._dispensing_tool, "mass")
	view._sync_dispensing_tool()
	await capture("tab-transfer")
	view._select_option(view._dispensing_tool, "cylinder")
	view._sync_dispensing_tool()
	action({"SetBath": {"vessel": "beaker-1", "temperature_k": 298.15}})
	transfer("silver", "beaker-1", 0.04)
	transfer("salt", "beaker-1", 0.04)
	view.perform({"Observe": {"vessel": "beaker-1"}})
	await capture("agcl")
	action({"Mix": {"vessel": "beaker-1"}})
	view.perform({"Observe": {"vessel": "beaker-1"}})
	await capture("turbid")
	reset()
	action({"SetBath": {"vessel": "beaker-1", "temperature_k": 298.15}})
	transfer("acid", "beaker-1", 0.02)
	transfer("water", "beaker-1", 0.06)
	transfer("base", "beaker-1", 0.01999)
	action({"Mix": {"vessel": "beaker-1"}})
	view.perform({"Indicate": {"vessel": "beaker-1", "indicator": "BromothymolBlue"}})
	view.perform({"Measure": {"vessel": "beaker-1", "instrument": "ph-meter", "tare_kg": 0.0}})
	view._show_operation_tab(2)
	view._select_option(view._instrument, "ph-meter")
	view._sync_tare()
	view._select_option(view._indicator, "BromothymolBlue")
	view._history_scroll.visible = true
	view._update_history_heading()
	await capture("titration")
	view._history_scroll.visible = false
	view._update_history_heading()
	await capture("tab-measurement")
	view._toggle_log_entry(0)
	view._log_scroll.set_deferred("scroll_vertical", 0)
	await capture("log-detail")
	view._toggle_log_entry(0)
	var shelf: ScrollContainer = view.find_child("ReagentShelfScroll", true, false)
	shelf.scroll_vertical = 210
	await capture("shelf-scroll")
	reset()
	transfer("water", "beaker-1", 0.1)
	action({"SetHeater": {"heater": "heater-1", "vessel": "beaker-1", "power_w": 10.0, "evaporation_fraction": 0.0}})
	view.perform({"Advance": {"seconds": 10.0}})
	view.perform({"Measure": {"vessel": "beaker-1", "instrument": "thermometer", "tare_kg": 0.0}})
	view._show_operation_tab(1)
	await capture("heating")
	view._history_scroll.visible = true
	view._update_history_heading()
	await capture("tab-heating")
	view.perform({"Transfer": {"from": "water", "to": "beaker-1", "fraction": 1.0, "selection": "Liquid"}})
	await capture("error")
	quit(1 if failed else 0)
