extends SceneTree
## TUT2 (docs/design/tut2-steps.md, docs/process/TUT2.md): a step goes on when
## its button is pressed or its state changes (one step per action, also after
## ◀), 「OK」 on a balloon's last step, and 「おすすめ」 on the salt store until
## a great work has been chosen once. With a directory argument (and a window)
## it also writes the screenshots of docs/process/TUT2.md.

const SALT := "p1_salt_store"
const WATER := "p1_waterworks"
const FIRST_IDS := ["first_camera", "first_lab", "first_experiment", "first_records", "first_split",
	"first_survey", "first_build", "first_warehouse", "first_ledger", "first_orders", "first_planet"]
## Two points of the start region with forest.
const FOREST_POINT := Vector2(20000, 29000)
const OTHER_FOREST_POINT := Vector2(20100, 29000)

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
		printerr("FAIL: TUT2 test timed out")
		quit(1))
	call_deferred("_run")


func check(cond: bool, message: String) -> bool:
	checks += 1
	if not cond:
		failed = true
		printerr("FAIL: TUT2 " + message)
	return cond


func _frames(count: int = 16) -> void:
	for _i in range(count):
		await process_frame


func _find(node_name: String, from: Node = null) -> Node:
	return (from if from != null else current_scene).find_child(node_name, true, false)


func _press(node_name: String, from: Node = null) -> bool:
	var button := _find(node_name, from) as BaseButton
	if not check(button != null and button.is_visible_in_tree() and not button.disabled, "button " + node_name):
		return false
	button.pressed.emit()
	await _frames()
	return true


func _bubble() -> Control:
	return tutorial.overlay.bubble


func _at(id: String, step: int, label: String) -> bool:
	return check(tutorial.active_id == id and tutorial.view == step,
		"%s: expected %s %d, at %s %d (screen %s)" % [label, id, step, tutorial.active_id, tutorial.view, tutorial.screen_id])


func _scene(name: String, count: int = 30) -> void:
	change_scene_to_file("res://scenes/%s.tscn" % name)
	await _frames(count)


func _capture(filename: String) -> void:
	if screenshot_dir.is_empty() or DisplayServer.get_name() == "headless":
		return
	await _frames(8)
	await RenderingServer.frame_post_draw
	var path := screenshot_dir.path_join(filename)
	check(root.get_texture().get_image().save_png(path) == OK, "save screenshot " + path)
	print("Screenshot: " + path)


func _badge() -> Node:
	return _find("GreatWorkRecommend")


func _run() -> void:
	await _frames()
	tutorial = root.get_node_or_null("Tutorial")
	sandbox = root.get_node_or_null("SandboxWorkspace")
	if not check(tutorial != null and sandbox != null, "autoloads"):
		quit(1)
		return
	tutorial.running = true
	for id: String in FIRST_IDS:
		tutorial.done[id] = true
	sandbox.background_compute = false
	check(sandbox.start_new(123).get("ok", false), "a new sandbox")

	await _great_works()
	await _buttons()
	await _state_changes()
	await _last_step_of_the_first()

	if failed:
		printerr("FAIL: TUT2 %d checks" % checks)
		quit(1)
		return
	print("TUT2 PASS: %d checks" % checks)
	quit(0)


## The recommendation, the choice as a tutorial step, ◀ and 「OK」.
func _great_works() -> void:
	await _scene("great_works")
	var salt := _find("GreatWork_" + SALT)
	var badge := _badge() as Label
	if not check(badge != null and salt.is_ancestor_of(badge), "the badge on the salt store"):
		return
	check(badge.text == tr("great_work.recommend.badge") and badge.get_theme_color("font_color") == Color("7CDB5A")
		and badge.get_theme_font_size("font_size") == 12, "green, 12 px: " + badge.text)
	var note := _find("GreatWorkRecommendNote", salt) as Label
	check(note != null and note.text == tr("great_work.recommend.note") and note.get_theme_color("font_color") == Color("93A1B0"),
		"the line under it")
	check(note != null and note.global_position.y > badge.global_position.y, "below the badge")
	check(current_scene.find_children("GreatWorkRecommend", "Label", true, false).size() == 1, "on one card only")

	_at("great_works", 0, "opened")
	check(_find("TutorialOk", _bubble()) == null, "▶ before the last step")
	await _press("TutorialNext", _bubble())
	_at("great_works", 1, "choose")
	var pick := _find("GreatWorkPick", salt) as Button
	var frame: Control = tutorial.overlay.frame
	check(frame.visible and frame.get_global_rect().grow(0.5).encloses(pick.get_global_rect())
		and frame.get_global_rect().size.y < pick.size.y + 8.0, "the frame on the salt store's button")
	await _capture("tut2-recommend.png")
	await _press("GreatWorkPick", salt)
	_at("great_works", 2, "choosing goes on by one step")
	check(_badge() == null and _find("GreatWorkRecommendNote") == null, "no recommendation once chosen")

	check(_find("TutorialNext", _bubble()) == null, "no ▶ on the last step")
	var ok := _find("TutorialOk", _bubble()) as Button
	check(ok != null and not ok.disabled and ok.text == tr("tutorial.ui.ok") and ok.theme_type_variation == &"AccentButton", "OK")
	check((_find("TutorialPage", _bubble()) as Label).text == "3 / 3", "3 / 3")
	await _capture("tut2-ok.png")

	# Back to the choice: doing it again goes on again, by one step.
	await _press("TutorialPrev", _bubble())
	_at("great_works", 1, "back")
	await _press("GreatWorkPick", _find("GreatWork_" + WATER))
	_at("great_works", 2, "pressed again after ◀")
	var dialog := _find("GreatWorkSwitchConfirmation") as ConfirmationDialog
	if check(dialog != null, "the switch is still confirmed"):
		dialog.confirmed.emit()
		await _frames()
	check(_badge() == null, "another choice does not bring it back")
	await _press("TutorialOk", _bubble())
	check(tutorial.active_id.is_empty() and tutorial.done.has("great_works") and not _bubble().visible, "OK ends and records it")


## Buttons a step's text asks for.
func _buttons() -> void:
	await _scene("region_map")
	current_scene.set_mode("terrain")
	await _frames()
	_at("region_map", 0, "the map")
	await _press("MapMode_resources")
	_at("region_map", 1, "a mode chosen")

	await _scene("lab_bench")
	_at("lab_bench", 0, "the bench")
	await _press("Reagent_water")
	_at("lab_bench", 1, "a reagent pressed")
	# Only looking: the same button does nothing here.
	await _press("Reagent_water")
	_at("lab_bench", 1, "a view-only step stays")
	await _press("TutorialNext", _bubble())
	_at("lab_bench", 2, "operations")
	var tabs := _find("OperationTabs")
	(tabs.get_child(1) as BaseButton).pressed.emit()
	await _frames()
	_at("lab_bench", 3, "a tab chosen")


## Steps that wait for the game to change, and the same after ◀ or on a replay.
func _state_changes() -> void:
	# 「地図を押してください」 with the map already open: pressing it again counts.
	await _scene("region_map")
	tutorial.start("first_survey", true)
	await _frames()
	_at("first_survey", 0, "replay on the map stays")
	await _press("SandboxNav_region_map")
	await _frames(20)
	_at("first_survey", 1, "the opener pressed")

	# The forest point picked before does not count; another pick does.
	current_scene.set_mode("resources")
	current_scene.select_position(FOREST_POINT)
	await _frames()
	tutorial.start("first_build", true)
	await _frames(20)
	_at("first_build", 0, "a forest point already picked")
	current_scene.select_position(OTHER_FOREST_POINT)
	await _frames(20)
	_at("first_build", 1, "another forest point")


## A first run does not offer a way past a step that asks for an action.
func _last_step_of_the_first() -> void:
	tutorial.stop()
	await _scene("region")
	tutorial.done.erase("first_lab")
	await _frames()
	_at("first_lab", 0, "first run")
	var ok := _find("TutorialOk", _bubble()) as Button
	check(ok != null and ok.disabled and (_find("TutorialPage", _bubble()) as Label).text == "1 / 1", "1 / 1, OK waits")
	tutorial.finish()
	_at("first_lab", 0, "not skipped")

	tutorial.done["first_lab"] = true
	tutorial.start("first_lab", true)
	await _frames()
	await _press("TutorialOk", _bubble())
	# The screen's own tutorial may follow at once.
	check(tutorial.active_id != "first_lab" and tutorial.done.has("first_lab"), "OK ends a replay")
