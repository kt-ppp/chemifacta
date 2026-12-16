extends SceneTree
## UI4 (docs/design/ui4-progress-bars.md): the bar of the day in the top strip, the
## stages of a new game (the same world and save as `start_new`), and the loading
## screen of a new and of a continued game: a sentence and a value before each stage,
## the value never going back, one start only, a failure back on the title, and the
## 3D worlds built once behind the screen (their materials held).
## With a directory argument (and a window) it also writes the pictures of the design's 2.4.
const SAVE := "user://ui4-test.json"
const SENTENCES := ["loading.institution", "loading.region", "loading.transport", "loading.screen", "loading.world"]

var checks := 0
var failed := false
var sandbox: Node
var notebook: Node
var capture_dir := ""
var size_tag := "-1280x720"
var Bar: Script
var Loading: Script
var Keeper: Script


func _initialize() -> void:
	var timeout := float(OS.get_environment("GODOT_TEST_TIMEOUT_SECONDS"))
	create_timer(timeout if timeout > 0.0 else 600.0).timeout.connect(func():
		printerr("FAIL: UI4 test timed out")
		quit(1))
	run.call_deferred()


func check(value: bool, message: String) -> bool:
	checks += 1
	if not value:
		failed = true
		printerr("FAIL: UI4 " + message)
	return value


func frames(count: int = 4) -> void:
	for _i in count:
		await process_frame


func open_scene(path: String) -> Node:
	if current_scene != null:
		current_scene.free()
		current_scene = null
	var scene: Node = (load(path) as PackedScene).instantiate()
	root.add_child(scene)
	current_scene = scene
	await frames()
	return scene


func run() -> void:
	root.size = Vector2i(1280, 720)
	var arguments := OS.get_cmdline_user_args()
	if not arguments.is_empty():
		capture_dir = arguments[0]
	Bar = load("res://scripts/sandbox_bar.gd")
	Loading = load("res://scripts/loading_screen.gd")
	Keeper = load("res://scripts/material_keeper.gd")
	sandbox = root.get_node("SandboxWorkspace")
	notebook = root.get_node("NotebookWorkspace")
	sandbox.background_compute = false
	await day_bar()
	await staged_new_game_is_start_new()
	await name_is_refused_before_anything()
	await scripted_start_has_no_screen()
	await new_game_screen()
	await second_press_and_failure()
	await continued_game_screen()
	await notices_survive()
	if not capture_dir.is_empty():
		# The same pictures at 1920x1080 (the screen scales; the layout is the same).
		root.size = Vector2i(1920, 1080)
		size_tag = "-1920x1080"
		await frames(4)
		await day_bar()
		await new_game_screen()
	if failed:
		print("UI4 FAIL after %d checks" % checks)
		quit(1)
		return
	print("UI4 PASS %d checks" % checks)
	quit(0)


func shot(file_name: String) -> void:
	if capture_dir.is_empty():
		return
	await RenderingServer.frame_post_draw
	check(root.get_texture().get_image().save_png(capture_dir.path_join(file_name + size_tag + ".png")) == OK, "picture " + file_name)


# 1. The bar of the day.
func day_bar() -> void:
	check(sandbox.start_new(123, null, 8141, true).get("ok", false), "a new game")
	var scene := await open_scene("res://scenes/planet.tscn")
	var bar: Control = scene.get_node("SandboxBar")
	var progress: ProgressBar = bar.find_child("SandboxDayProgress", true, false)
	var label: Label = bar.find_child("SandboxDay", true, false)
	check(progress != null and label != null and progress.get_parent() == label.get_parent(), "the bar is under the day's number, in one box")
	check(progress.visible and progress.value == 0.0, "a new day starts empty")
	check(progress.size.y == 4.0 and progress.size.x >= maxf(84.0, label.size.x), "4 px high, 84 px or the number's width: " + str(progress.size))
	check(absf(progress.get_global_rect().position.y - label.get_global_rect().end.y - 1.0) < 1.0, "1 px below the number")
	check(bar.size.y <= 36.0 and bar.size.x == 1280.0, "the strip keeps 36 px and 1280 px: " + str(bar.size))
	var fill := progress.get_theme_stylebox("fill") as StyleBoxFlat
	var track := progress.get_theme_stylebox("background") as StyleBoxFlat
	check(track.bg_color == Color("2E3A48") and fill.bg_color == Color("6B7785"), "stopped: the fill is the grey one")
	check(fill.corner_radius_top_left == 2, "2 px corners")
	sandbox.set_speed(1)
	sandbox.elapsed_hours = 12.0
	await frames(2)
	check(absf(progress.value - 0.5) < 0.02 and fill.bg_color == Color("E4EAF1"), "half a day running: half, the light fill")
	var box: Control = progress.get_parent()
	check(box.tooltip_text == tr("sandbox_bar.day.tooltip") % 12, "the hour in the tooltip: " + box.tooltip_text)
	sandbox.set_speed(0)
	await frames(2)
	check(absf(progress.value - 0.5) < 0.02 and fill.bg_color == Color("6B7785"), "stopped at half: the grey fill, the same place")
	await shot("ui4-day-half-stopped")
	sandbox.elapsed_hours = 30.0
	await frames(2)
	check(progress.value == 1.0, "a day waiting to be calculated stays full")
	# The button 「1 日進める」 moves the day, not the hours.
	sandbox.elapsed_hours = 5.0
	var day_before := int(sandbox.state().day)
	sandbox.advance_days(1)
	await frames(2)
	check(int(sandbox.state().day) == day_before + 1 and is_equal_approx(progress.value, 5.0 / 24.0), "one day forward leaves the hours")
	# A running clock fills it and a new day empties it.
	sandbox.set_speed(4)
	sandbox.elapsed_hours = 23.9
	var before_day := int(sandbox.state().day)
	for _i in 40:
		await process_frame
		if int(sandbox.state().day) > before_day:
			break
	check(int(sandbox.state().day) == before_day + 1 and progress.value < 0.5, "a new day: back to empty")
	sandbox.set_speed(0)
	sandbox.elapsed_hours = 0.0
	await frames(2)
	await shot("ui4-day-empty")
	sandbox.elapsed_hours = 18.0
	sandbox.set_speed(1)
	await frames(2)
	await shot("ui4-day-running")
	sandbox.set_speed(0)
	# Not on the title, and not without a game.
	var title := await open_scene("res://scenes/title.tscn")
	var title_bar: ProgressBar = title.get_node("SandboxBar").find_child("SandboxDayProgress", true, false)
	check(title_bar != null and not title_bar.visible, "none on the title")
	sandbox.active = false
	var ledger := await open_scene("res://scenes/ledger.tscn")
	var idle_bar: ProgressBar = ledger.get_node("SandboxBar").find_child("SandboxDayProgress", true, false)
	check(idle_bar != null and not idle_bar.visible, "none without a game")
	sandbox.active = true


# 2. `start_new` in stages.
func staged_new_game_is_start_new() -> void:
	var whole: Dictionary = sandbox.start_new(123, "Measure", 8141, true)
	check(whole.get("ok", false), "start_new")
	check(notebook.save_workspace(SAVE).get("ok", false), "save after start_new")
	var expected := FileAccess.get_file_as_string(SAVE)
	sandbox.start_new(77, "Other", 5, false)
	var begun: Dictionary = sandbox.begin_new(123, "Measure", 8141, true)
	check(begun.get("ok", false) and (begun.stages as Array).map(func(stage: Dictionary): return stage.key) == ["institution", "region", "transport"], "three stages: " + str(begun))
	var lived_before: String = sandbox.session.export_json().json
	var seen := 0
	for stage: Dictionary in begun.stages:
		# Nothing of the game is replaced before the last stage.
		if stage.key == "transport":
			check(sandbox.session.export_json().json == lived_before, "the game stands until the last stage")
		check((stage.run as Callable).call().get("ok", false), "stage " + str(stage.key))
		seen += 1
	check(seen == 3 and sandbox.active, "all stages ran")
	check(notebook.save_workspace(SAVE).get("ok", false), "save after the stages")
	check(FileAccess.get_file_as_string(SAVE) == expected, "the staged game saves byte for byte as start_new's")
	DirAccess.remove_absolute(ProjectSettings.globalize_path(SAVE))


func name_is_refused_before_anything() -> void:
	sandbox.start_new(123, "First", 8141, true)
	var lived: String = sandbox.session.export_json().json
	var begun: Dictionary = sandbox.begin_new(123, "", 8141, true)
	check(not begun.get("ok", false) and begun.get("error", {}).get("kind", "") == "institution_name", "an empty name is refused by begin_new")
	check(sandbox.session.export_json().json == lived, "and changes nothing")


func scripted_start_has_no_screen() -> void:
	var title := await open_scene("res://scenes/title.tscn")
	title.show_name()
	await frames()
	title.start_new()
	var screen := root.get_node_or_null("LoadingScreen")
	check(not Loading.busy and (screen == null or screen.shade == null), "a scripted start shows no screen")
	await frames()
	check(root.get_node_or_null("LoadingScreen") == null, "and leaves none")
	check(current_scene.scene_file_path.ends_with("region.tscn"), "and is in the region at once")


# 3. The loading screen of a new game.
func new_game_screen() -> void:
	Loading.show_in_scripts = true
	var title := await open_scene("res://scenes/title.tscn")
	title.show_name()
	await frames()
	var kept_before: Dictionary = {"region": Keeper.get("_kept").get("region", []), "facility": Keeper.get("_kept").get("facility", [])}
	title.find_child("ConfirmInstitutionName", true, false).pressed.emit()
	var seen: Array = []
	var values: Array = []
	var percents: Array = []
	var shot_taken := {}
	var never_back := true
	var last := -1.0
	var screen: Node = null
	for _i in 2000:
		screen = root.get_node_or_null("LoadingScreen")
		if screen == null:
			break
		var sentence: String = screen.sentence.text
		if seen.is_empty() or seen[-1] != sentence:
			seen.append(sentence)
		values.append(screen.value)
		percents.append(screen.percent.text)
		if screen.bar.value < last - 1e-9:
			never_back = false
		last = screen.bar.value
		if not shot_taken.has(sentence) and sentence in [tr("loading.region"), tr("loading.screen"), tr("loading.world")]:
			shot_taken[sentence] = true
			await shot("ui4-loading-" + ("region" if sentence == tr("loading.region") else ("screen" if sentence == tr("loading.screen") else "world")))
		await process_frame
	check(screen == null, "the screen goes")
	check(seen == SENTENCES.map(func(key: String) -> String: return tr(key)), "the sentences, in order: " + str(seen))
	check(never_back and values[-1] > 0.9, "the value never goes back and ends near full: " + str(values.slice(-3)))
	check(percents[0].ends_with(" %") and percents[-1] == "100 %" or percents[-1].ends_with(" %"), "the percentage reads like '45 %': " + percents[0])
	check(current_scene.scene_file_path.ends_with("region.tscn") and sandbox.active and int(sandbox.state().day) == 1, "the region of a new game")
	var kept: Dictionary = Keeper.get("_kept")
	check(current_scene.scene_file_path.ends_with("region.tscn") and root.get_children().filter(func(child: Node) -> bool: return child.scene_file_path.ends_with("region.tscn")).size() == 1, "the region built behind the screen is the game's own, once")
	check(root.get_children().filter(func(child: Node) -> bool: return child.scene_file_path.ends_with("title.tscn")).is_empty(), "the title is gone")
	check(not kept.get("facility", []).is_empty() and kept.facility != kept_before.facility, "the facility's materials are held, made behind the screen")
	var timings: Array = Loading.last_timings
	check(timings.map(func(row: Array) -> String: return row[0]) == ["institution", "region", "transport", "screen", "world"], "the times of the stages are kept: " + str(timings))
	print("UI4 TIMINGS new game: ", timings)
	await frames(10)
	await shot("ui4-after-new-game")
	# Leaving it holds its materials for the next visit, as every visit does.
	await open_scene("res://scenes/planet.tscn")
	var held: Dictionary = Keeper.get("_kept")
	check(not held.get("region", []).is_empty() and held.region != kept_before.region, "the region leaves its materials held")
	Loading.show_in_scripts = false


func second_press_and_failure() -> void:
	Loading.show_in_scripts = true
	var title := await open_scene("res://scenes/title.tscn")
	title.show_name()
	await frames()
	var button: Button = title.find_child("ConfirmInstitutionName", true, false)
	button.pressed.emit()
	await frames(3)
	var screens := 0
	for child in root.get_children():
		if child.name.begins_with("LoadingScreen") or child.get_script() == Loading:
			screens += 1
	check(screens == 1 and Loading.busy, "a screen is on")
	button.pressed.emit()
	title.start_new()
	title.continue_game()
	await frames(2)
	screens = 0
	for child in root.get_children():
		if child.get_script() == Loading:
			screens += 1
	check(screens == 1, "pressing again starts nothing more")
	for _i in 2000:
		await process_frame
		if not Loading.busy:
			break
	check(not Loading.busy, "the first start ends")
	await frames(10)
	# A failure: no record to read; the screen goes, the title says why, the scene stays.
	DirAccess.remove_absolute(ProjectSettings.globalize_path(notebook.SAVE_PATH))
	title = await open_scene("res://scenes/title.tscn")
	title.continue_game()
	for _i in 2000:
		await process_frame
		if not Loading.busy:
			break
	await frames(2)
	check(root.get_node_or_null("LoadingScreen") == null and not Loading.busy, "a failed start removes the screen")
	check(current_scene.scene_file_path.ends_with("title.tscn"), "and stays on the title")
	check(title.status_label.text != "" and title.status_label.theme_type_variation == "DangerLabel", "with the error on the title: " + title.status_label.text)
	Loading.show_in_scripts = false


func continued_game_screen() -> void:
	check(sandbox.start_new(123, "Record", 8141, true).get("ok", false), "a game to save")
	sandbox.advance_days(3)
	# Saved with its clock running.
	sandbox.set_speed(1)
	var saved_hours: float = sandbox.elapsed_hours
	check(notebook.save_workspace().get("ok", false), "saved")
	var saved_day := int(sandbox.state().day)
	sandbox.start_new(9, "Else", 4, false)
	Loading.show_in_scripts = true
	var title := await open_scene("res://scenes/title.tscn")
	var seen: Array = []
	var last := -1.0
	var never_back := true
	title.continue_game()
	for _i in 2000:
		var screen := root.get_node_or_null("LoadingScreen")
		if screen == null:
			break
		var sentence: String = screen.sentence.text
		if seen.is_empty() or seen[-1] != sentence:
			seen.append(sentence)
		if screen.bar.value < last - 1e-9:
			never_back = false
		last = screen.bar.value
		await process_frame
	check(seen == ["loading.save", "loading.screen", "loading.world"].map(func(key: String) -> String: return tr(key)), "continue: the sentences: " + str(seen))
	check(never_back, "continue: the value never goes back")
	check(absf(float(sandbox.elapsed_hours) - saved_hours) < 1.0, "continue: the clock waits behind the screen (%.2f h)" % (float(sandbox.elapsed_hours) - saved_hours))
	check(current_scene.scene_file_path.ends_with("region.tscn") and int(sandbox.state().day) == saved_day, "continue: the saved day in the region")
	check(int(sandbox.speed) == 1, "continue: the clock runs again")
	sandbox.set_speed(0)
	print("UI4 TIMINGS continue: ", Loading.last_timings)
	Loading.show_in_scripts = false


# The notices of finished research are the player's: the screens built behind the loading screen do not take them.
func notices_survive() -> void:
	Loading.show_in_scripts = true
	sandbox.start_new(123, "Notice", 8141, true)
	var title := await open_scene("res://scenes/title.tscn")
	var stage := {"key": "institution", "run": func() -> Dictionary:
		sandbox.research_notices.append("Research is done")
		return {"ok": true}}
	Loading.begin(title, [stage], "res://scenes/region.tscn")
	for _i in 2000:
		await process_frame
		if not Loading.busy:
			break
	await frames(6)
	var shown := current_scene.get_node_or_null("ResearchNotices")
	check(shown != null and (shown.get_child(0) as Label).text.contains("Research is done"), "the notice is shown in the screen the player gets")
	Loading.show_in_scripts = false
