extends SceneTree
## TUT1 (docs/design/tut1-tutorial.md): the tutorial's mechanism, played
## through the first steps in the real screens: the green frame sits on its
## target, pressing the target advances, a screen left in the middle gets the
## frame back on its opener, progress is kept apart from saves, and with the
## switch off everything waits unread in the advisor. With a directory argument
## (and a window) it also writes the screenshots of docs/process/TUT1.md.

var tutorial: Node
var sandbox: Node
var checks := 0
var failed := false
var screenshot_dir := ""


func _initialize() -> void:
	var args := OS.get_cmdline_user_args()
	screenshot_dir = args[0] if not args.is_empty() else ""
	var timeout := float(OS.get_environment("GODOT_TEST_TIMEOUT_SECONDS"))
	create_timer(timeout if timeout > 0.0 else 600.0).timeout.connect(func():
		printerr("FAIL: TUT1S test timed out")
		quit(1))
	call_deferred("_run")


func check(cond: bool, message: String) -> bool:
	checks += 1
	if not cond:
		failed = true
		printerr("FAIL: TUT1S " + message)
	return cond


## Enough frames for a screen change and two looks of the tutorial.
func _frames(count: int = 16) -> void:
	for _i in range(count):
		await process_frame


func _overlay() -> CanvasLayer:
	return tutorial.overlay


func _find(node_name: String, from: Node = null) -> Node:
	return (from if from != null else current_scene).find_child(node_name, true, false)


func _press(node_name: String, from: Node = null) -> bool:
	var button := _find(node_name, from) as BaseButton
	if not check(button != null and button.is_visible_in_tree() and not button.disabled, "button " + node_name):
		return false
	button.pressed.emit()
	await _frames()
	return true


func _at(id: String, step: int, label: String) -> bool:
	return check(tutorial.active_id == id and tutorial.view == step,
		"%s: expected %s %d, at %s %d (screen %s)" % [label, id, step, tutorial.active_id, tutorial.view, tutorial.screen_id])


## The frame lies around `node_name`, and nothing of the balloon covers it.
func _framed(node_name: String, with_bubble: bool, label: String) -> void:
	var target: Control = tutorial.resolve(current_scene, node_name)
	var frame: Control = _overlay().frame
	if not check(target != null and frame.visible, label + " frame shown on " + node_name):
		return
	var rect := target.get_global_rect()
	check(frame.get_global_rect().grow(0.5).encloses(rect) and frame.get_global_rect().size.x <= rect.size.x + 7.0
		and frame.get_global_rect().size.y <= rect.size.y + 7.0, "%s frame %s around %s" % [label, frame.get_global_rect(), rect])
	var bubble: Control = _overlay().bubble
	check(bubble.visible == with_bubble, label + " balloon " + ("shown" if with_bubble else "not shown"))
	if with_bubble and bubble.visible:
		var box := bubble.get_global_rect()
		check(absf(box.size.x - 300.0) < 1.5, label + " balloon 300 px wide: " + str(box.size))
		check(not box.intersects(rect), "%s balloon %s clear of the target %s" % [label, box, rect])
		check(Rect2(Vector2.ZERO, Vector2(1281, 721)).encloses(box), label + " balloon on screen " + str(box))


func _texts(node: Node, out: Array[String]) -> void:
	if node is CanvasItem and not (node as CanvasItem).visible:
		return
	if node is Label or node is Button or node is RichTextLabel:
		out.append(str(node.get("text")))
	for child in node.get_children():
		_texts(child, out)


func _clean_texts(label: String) -> void:
	var shown: Array[String] = []
	_texts(_overlay(), shown)
	for text in shown:
		check(not text.contains("tutorial.") and not text.contains("%") and not text.contains("{")
			and not text.to_lower().contains("todo"), "%s text: %s" % [label, text])


func _capture(filename: String) -> void:
	if screenshot_dir.is_empty() or DisplayServer.get_name() == "headless":
		return
	await _frames(8)
	await RenderingServer.frame_post_draw
	var path := screenshot_dir.path_join(filename)
	check(root.get_texture().get_image().save_png(path) == OK, "save screenshot " + path)
	print("Screenshot: " + path)


func _camera_drag(button: int, motion: Vector2) -> void:
	var camera: Object = current_scene.world.camera
	var press := InputEventMouseButton.new()
	press.button_index = button
	press.pressed = true
	camera.handle_event(press)
	var move := InputEventMouseMotion.new()
	move.relative = motion
	camera.handle_event(move)
	press = InputEventMouseButton.new()
	press.button_index = button
	camera.handle_event(press)


func _new_game() -> void:
	change_scene_to_file("res://scenes/title.tscn")
	await _frames()
	current_scene.show_name()
	await _frames()
	current_scene.start_new()
	await _frames(30)


func _run() -> void:
	tutorial = root.get_node_or_null("Tutorial")
	sandbox = root.get_node_or_null("SandboxWorkspace")
	if not check(tutorial != null and sandbox != null, "autoloads"):
		quit(1)
		return
	check(not tutorial.running, "off in scripted runs")
	check(tutorial.tutorials.size() >= 5 and tutorial.first_list().size() == 3, "definitions loaded")
	tutorial.running = true

	await _title_screen()
	await _camera_step()
	await _lab_steps()
	await _screen_tutorials()
	await _progress_and_advisor()
	await _switched_off()

	if failed:
		printerr("FAIL: TUT1S %d checks" % checks)
		quit(1)
		return
	print("TUT1S PASS: %d checks" % checks)
	quit(0)


func _title_screen() -> void:
	change_scene_to_file("res://scenes/title.tscn")
	await _frames()
	check(not _overlay().first_list.visible, "nothing on the title screen")
	await _press("OpenSettings")
	var setting := _find("TutorialSetting") as CheckButton
	check(setting != null and setting.button_pressed, "the settings' switch is on")
	_find("SettingsDialog").queue_free()
	current_scene.show_name()
	await _frames()
	var toggle := _find("TutorialToggle") as CheckButton
	check(toggle != null and toggle.button_pressed, "the new-game switch is on")
	check(toggle != null and toggle.get_global_rect().end.y <= 721.0, "the new-game screen keeps 720 px")
	current_scene.start_new()
	await _frames(30)


func _camera_step() -> void:
	check(_find("GuidePanelLayer") != null, "the guide still opens on a new game")
	check(not _overlay().first_list.visible and not _overlay().center_card.visible, "the tutorial waits under the guide")
	_find("GuidePanelLayer").close()
	await _frames()
	_at("first_camera", 0, "new game")
	var card: Control = _overlay().center_card
	check(card.visible and absf(card.size.x - 420.0) < 1.5, "middle card, 420 px: " + str(card.size))
	check(card.get_global_rect().get_center().distance_to(Vector2(640, 360)) < 2.0, "middle card centred")
	var list: Control = _overlay().first_list
	check(list.visible and absf(list.position.x - 12.0) < 0.5, "list at the left")
	check(_find("TutorialItem_first_camera", list) != null, "the first step offers its start button")
	check(_find("TutorialRow_first_lab", list).find_child("TutorialLock", true, false) != null, "the second is locked")
	check(not (_find("SandboxAdvisor") as Control).visible, "no advisor during the first steps")
	check(not tutorial.closable(), "a first run cannot be closed")
	check(_find("TutorialClose", card) == null, "no × on a first run")
	tutorial.close()
	_at("first_camera", 0, "close refused")
	_clean_texts("middle card")
	await _press("TutorialConfirm", card)

	_at("first_camera", 1, "after the middle card's button")
	var task: Control = _overlay().task_card
	check(task.visible and absf(task.size.x - 340.0) < 1.5 and absf(task.get_global_rect().end.x - 1268.0) < 1.5,
		"task card 340 px at the right: " + str(task.get_global_rect()))
	check((_find("TutorialTaskMark0", task) as Label).text == "□", "open task")
	await _capture("tut1a-task.png")
	_camera_drag(MOUSE_BUTTON_LEFT, Vector2(80, 40))
	await _frames()
	check((_find("TutorialTaskMark0", task) as Label).text == "✓", "moving ticks the first task")
	check((_find("TutorialTaskMark1", task) as Label).text == "□", "turning still open")
	_at("first_camera", 1, "one task done")
	_camera_drag(MOUSE_BUTTON_RIGHT, Vector2(80, 0))
	var wheel := InputEventMouseButton.new()
	wheel.button_index = MOUSE_BUTTON_WHEEL_UP
	wheel.pressed = true
	current_scene.world.camera.handle_event(wheel)
	await _frames()
	check(tutorial.done.has("first_camera"), "all tasks done finish the tutorial")


func _lab_steps() -> void:
	_at("first_lab", 0, "next first step")
	_framed("SandboxNav_lab_bench", true, "open the bench")
	await _capture("tut1a-bubble.png")
	await _press("SandboxNav_lab_bench")
	await _frames(20)
	check(tutorial.done.has("first_lab"), "pressing the target advances")
	_at("first_experiment", 0, "bench")
	_framed("Reagent_unknown-a", true, "sample")
	check(_overlay().first_list.visible, "list still up")
	await _capture("tut1a-bench.png")

	# Leaving the screen: the frame goes back to what opens it.
	await _press("SandboxNav_orders")
	_at("first_experiment", 0, "left the bench")
	_framed("SandboxNav_lab_bench", false, "back to the bench")
	await _capture("tut1a-return.png")
	await _press("SandboxNav_lab_bench")
	await _frames(20)
	_framed("Reagent_unknown-a", true, "back on the bench")

	await _press("Reagent_unknown-a")
	_at("first_experiment", 1, "sample picked")
	_framed("ObserveButton", true, "observe")
	await _press("ObserveButton")
	_at("first_experiment", 2, "observed")
	_framed("ResearchRequest", true, "request")
	await _press("ResearchRequest")
	await _frames(20)
	_at("first_experiment", 3, "requested")
	var task: Control = _overlay().task_card
	check(task.visible, "waiting is a task card")
	for _day in range(10):
		if (_find("TutorialTaskMark0", task) as Label).text == "✓":
			break
		sandbox.advance_days(1)
		await _frames()
	check((_find("TutorialTaskMark0", task) as Label).text == "✓", "the research finishing ticks the wait")
	_framed("SandboxNav_research_notebook", false, "notebook")
	await _press("SandboxNav_research_notebook")
	await _frames(20)
	check(tutorial.done.has("first_experiment") and tutorial.next_first().is_empty(), "first steps done")
	check(not _overlay().first_list.visible, "the list closes")
	check((_find("SandboxAdvisor") as Control).visible, "the advisor appears")


func _screen_tutorials() -> void:
	# The notebook is open and new, so its tutorial starts.
	_at("notebook", 0, "notebook screen")
	_framed("RecordDetailScroll", true, "record detail")
	check(_find("TutorialClose", _overlay().bubble) == null, "no × the first time")
	check(_overlay().dots.places.size() == 1, "one green dot, on orders: " + str(_overlay().dots.places))
	var orders: Control = _find("SandboxNav_orders")
	check(_overlay().dots.places.size() == 1 and (_overlay().dots.places[0] as Vector2).distance_to(
		Vector2(orders.get_global_rect().end.x, orders.get_global_rect().position.y)) < 6.0, "dot at the upper right")
	await _press("TutorialNext", _overlay().bubble)
	_at("notebook", 1, "next step")
	await _press("TutorialPrev", _overlay().bubble)
	_at("notebook", 0, "back")
	await _press("TutorialNext", _overlay().bubble)
	await _press("TutorialNext", _overlay().bubble)
	check(tutorial.done.has("notebook") and tutorial.active_id.is_empty(), "▶ on the last step finishes it")

	await _press("SandboxNav_orders")
	await _frames(20)
	_at("orders", 0, "orders screen")
	check(_overlay().dots.places.is_empty(), "the dot goes once opened")
	await _press("TutorialNext", _overlay().bubble)
	check(_overlay().center_card.visible and not _overlay().bubble.visible, "a middle card follows")
	await _press("TutorialConfirm", _overlay().center_card)
	check(tutorial.done.has("orders"), "orders done")
	await _press("SandboxNav_ledger")
	await _press("SandboxNav_orders")
	await _frames(20)
	check(tutorial.active_id.is_empty() and not _overlay().bubble.visible, "a finished tutorial does not start again")


func _progress_and_advisor() -> void:
	var done: Array = tutorial.done.keys()
	check(FileAccess.file_exists(tutorial.SETTINGS_PATH), "progress file")
	tutorial.done.clear()
	tutorial.seen.clear()
	tutorial.enabled = false
	tutorial.load_progress()
	check(tutorial.enabled and tutorial.done.keys() == done and done.size() == 5,
		"progress restored: " + str(tutorial.done.keys()))

	await _press("SandboxAdvisor")
	var advisor: Control = _overlay().advisor
	check(advisor.visible and absf(advisor.size.x - 360.0) < 1.5 and advisor.get_global_rect().end.x <= 1280.0,
		"advisor 360 px at the right: " + str(advisor.get_global_rect()))
	for id in ["first_camera", "first_lab", "first_experiment", "notebook", "orders"]:
		check(_find("AdvisorItem_" + id, advisor) != null and _find("AdvisorDone_" + id, advisor) != null,
			"advisor item with ✓: " + id)
	_clean_texts("advisor")
	await _capture("tut1a-advisor.png")
	await _press("AdvisorGroup_lab", advisor)
	check(_find("AdvisorItem_first_lab", advisor) == null, "a group folds")
	await _press("AdvisorGroup_lab", advisor)

	await _press("AdvisorDot_orders_1", advisor)
	check(not advisor.visible, "the advisor closes when one starts")
	_at("orders", 1, "from the chosen dot")
	check(tutorial.closable() and _overlay().center_card.visible, "a finished one can be closed")
	await _press("TutorialPrev", _overlay().center_card)
	_at("orders", 0, "free ◀")
	await _press("TutorialNext", _overlay().bubble)
	var escape := InputEventKey.new()
	escape.keycode = KEY_ESCAPE
	escape.pressed = true
	Input.parse_input_event(escape)
	await _frames()
	check(tutorial.active_id.is_empty() and not _overlay().center_card.visible, "Esc closes it")

	# Replaying 「実験台を開く」 elsewhere: it waits for the bench to be opened.
	await _press("SandboxAdvisor")
	await _press("AdvisorItem_first_lab", _overlay().advisor)
	_at("first_lab", 0, "replay")
	check(_find("TutorialClose", _overlay().bubble) != null, "× on a replay")
	await _press("TutorialClose", _overlay().bubble)
	check(tutorial.active_id.is_empty(), "× closes it")

	# The bar with 「？」 still fits 1280 px in its usual state (with arrears or
	# during a long day it does not yet: docs/process/TUT1.md).
	var bar: Control = _find("SandboxBar")
	check(bar.get_combined_minimum_size().x <= 1280.0, "top bar width " + str(bar.get_combined_minimum_size().x))


func _switched_off() -> void:
	tutorial.done.clear()
	tutorial.seen.clear()
	tutorial.reached.clear()
	tutorial.set_enabled(false)
	await _new_game()
	_find("GuidePanelLayer").close()
	await _frames()
	check(not _overlay().first_list.visible and not _overlay().center_card.visible
		and tutorial.active_id.is_empty(), "nothing starts with the switch off")
	check((_find("SandboxAdvisor") as Control).visible, "the advisor is there from the start")
	await _press("SandboxAdvisor")
	var advisor: Control = _overlay().advisor
	for id in ["first_camera", "first_lab", "first_experiment", "notebook", "orders"]:
		check(_find("AdvisorUnread_" + id, advisor) != null, "unread in the advisor: " + id)
	check(_overlay().dots.places.is_empty(), "no dots with the switch off")
	await _press("AdvisorItem_first_camera", advisor)
	check(_overlay().center_card.visible and tutorial.closable(), "opened by hand, it can be closed")
	tutorial.close()
	tutorial.set_enabled(true)
	await _frames()
	_at("first_camera", 0, "switched on again")
