extends SceneTree
## TUT1 (docs/design/tut1-tutorial.md, docs/design/tut1-texts.md): the eleven
## first steps played to the end in the real screens, then every screen
## tutorial: the green frame sits on its target, the action the step asks for
## advances it, a screen left in the middle gets the frame back on its opener,
## progress is kept apart from saves, and with the switch off everything waits
## unread in the advisor. With a directory argument (and a window) it also
## writes the screenshots of docs/process/TUT1.md.

var tutorial: Node
var sandbox: Node
var checks := 0
var failed := false
var screenshot_dir := ""
## A point of the start region with forest (the logging camp of step 7).
const FOREST_POINT := Vector2(20000, 29000)
## A forest whose freight to the city is over the price of its wood.
const FAR_FOREST_POINT := Vector2(33500, 19500)
const FIRST_IDS := ["first_camera", "first_lab", "first_experiment", "first_records", "first_split",
	"first_survey", "first_build", "first_warehouse", "first_ledger", "first_orders", "first_planet"]
const SCREEN_IDS := ["region", "region_map", "lab_bench", "notebook", "research_jobs", "location",
	"factories", "transport", "facility", "great_works", "orders", "ledger", "planet"]
## TUT1c: the experiment screens and the item of 「実験の画面 ▾」 that opens each.
const EXPERIMENTS := {"exp_ammonia": "OpenAmmoniaRecovery", "exp_sulfuric": "OpenSulfuricAcid",
	"exp_metallurgy": "OpenMetallurgy", "exp_ceramics": "OpenCeramics", "exp_soap": "OpenSoap",
	"exp_fertilizer": "OpenFertilizer", "exp_water": "OpenWater", "exp_electro": "OpenElectro",
	"exp_organic": "OpenOrganic", "exp_high_pressure": "OpenHighPressure", "exp_polymer": "OpenPolymer",
	"exp_petroleum": "OpenPetroleum", "exp_fermentation": "OpenFermentation", "exp_pharma": "OpenPharma",
	"exp_food": "OpenFood", "exp_advanced": "OpenChemistry"}
## The pictures of docs/process/TUT1.md: tutorial id to step.
const EXPERIMENT_CAPTURES := {"exp_soap": 0, "exp_water": 1, "exp_advanced": 2}
const BenchMenu := preload("res://tests/bench_menu.gd")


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
	# FIX16: a target taller than its scroll area shows from its top, and the
	# frame goes around the part in view.
	var around := rect
	var parent := target.get_parent()
	while parent != null:
		if parent is ScrollContainer and rect.size.y > (parent as Control).size.y:
			var view := (parent as Control).get_global_rect()
			check(absf(rect.position.y - view.position.y) < 1.5, "%s top of the target %s in view %s" % [label, rect, view])
			around = rect.intersection(view)
		parent = parent.get_parent()
	check(frame.get_global_rect().grow(0.5).encloses(around) and frame.get_global_rect().size.x <= around.size.x + 7.0
		and frame.get_global_rect().size.y <= around.size.y + 7.0, "%s frame %s around %s" % [label, frame.get_global_rect(), around])
	var bubble: Control = _overlay().bubble
	check(bubble.visible == with_bubble, label + " balloon " + ("shown" if with_bubble else "not shown"))
	if with_bubble and bubble.visible:
		var box := bubble.get_global_rect()
		check(absf(box.size.x - 300.0) < 1.5, label + " balloon 300 px wide: " + str(box.size))
		if rect.get_area() < 250000.0:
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


## UI4: a new game through the loading screen: the tutorial waits until the game's own screen is there.
func _new_game_with_loading() -> void:
	var loading: Script = load("res://scripts/loading_screen.gd")
	loading.show_in_scripts = true
	change_scene_to_file("res://scenes/title.tscn")
	await _frames()
	current_scene.show_name()
	await _frames()
	current_scene.start_new()
	var hidden_while_loading := true
	for _i in 3000:
		await process_frame
		if not loading.busy:
			break
		if current_scene != null and current_scene.scene_file_path.ends_with("title.tscn") and _overlay().first_list.visible:
			hidden_while_loading = false
	check(not loading.busy and hidden_while_loading, "the tutorial does not show before the loading is done")
	loading.show_in_scripts = false
	await _frames(30)


func _run() -> void:
	tutorial = root.get_node_or_null("Tutorial")
	sandbox = root.get_node_or_null("SandboxWorkspace")
	if not check(tutorial != null and sandbox != null, "autoloads"):
		quit(1)
		return
	check(not tutorial.running, "off in scripted runs")
	check(tutorial.first_list().map(func(t: Dictionary): return t.id) == FIRST_IDS, "eleven first steps")
	# PH1d: and the advisor's card on the great works, which never starts by itself.
	check(tutorial.tutorials.size() == FIRST_IDS.size() + SCREEN_IDS.size() + EXPERIMENTS.size() + 1, "definitions loaded")
	tutorial.running = true

	await _title_screen()
	await _camera_step()
	await _lab_steps()
	await _records_and_split()
	await _survey_step()
	await _build_step()
	await _last_steps()
	await _screen_tutorials()
	await _progress_and_advisor()
	await _switched_off()
	await _new_game_starts_over()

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
	check(current_scene.get_node_or_null("GuidePanelLayer") == null and _find("SandboxNav_guide") == null,
		"the old guide is gone")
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


## What the step asks for, done on the framed control.
func _act(node_name: String) -> bool:
	var target: Control = tutorial.resolve(current_scene, node_name)
	if not check(target != null, "target " + node_name):
		return false
	if target is OptionButton:
		var option := target as OptionButton
		option.get_popup().index_pressed.emit(option.selected)
	elif target is BaseButton:
		(target as BaseButton).pressed.emit()
	else:
		var click := InputEventMouseButton.new()
		click.button_index = MOUSE_BUTTON_LEFT
		click.pressed = true
		target.gui_input.emit(click)
	await _frames()
	return true


## The item whose value is `value`, chosen as the player would.
func _pick(node_name: String, value: String) -> void:
	var option := tutorial.resolve(current_scene, node_name) as OptionButton
	if not check(option != null, "option " + node_name):
		return
	for index in range(option.item_count):
		if str(option.get_item_metadata(index)) == value:
			option.get_popup().index_pressed.emit(index)
			await _frames()
			return
	check(false, "%s has %s" % [node_name, value])


## A balloon step up on its own screen: frame, balloon and clean text.
func _bubble_step(id: String, step: int, target: String, label: String) -> void:
	if not _at(id, step, label):
		return
	_framed(target, true, label)
	_clean_texts(label)


## Days until the task `index` of the step in hand is done.
func _wait_task(index: int, label: String, days: int = 20) -> void:
	var id: String = tutorial.active_id
	var step: int = tutorial.view
	var waiting := func() -> bool:
		return tutorial.active_id == id and tutorial.view == step and not tutorial.task_done.has(index)
	for _day in range(days):
		await _frames()
		if not waiting.call():
			break
		sandbox.advance_days(1)
	await _frames()
	check(not waiting.call(), "%s (day %d)" % [label, sandbox.state().day])


func _lab_steps() -> void:
	_bubble_step("first_lab", 0, "SandboxNav_lab_bench", "open the bench")
	await _capture("tut1a-bubble.png")
	await _press("SandboxNav_lab_bench")
	await _frames(20)
	check(tutorial.done.has("first_lab"), "pressing the target advances")
	_bubble_step("first_experiment", 0, "Reagent_unknown-a", "sample")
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
	_bubble_step("first_experiment", 1, "ObserveButton", "observe")
	# TUT3: observing the empty beaker is not what the text asks for.
	current_scene.select_vessel("beaker")
	await _frames()
	await _press("ObserveButton")
	await _frames(8)
	_at("first_experiment", 1, "observing a beaker does not go on")
	current_scene.clear_draft()
	current_scene.select_vessel("unknown-a")
	await _frames()
	await _press("ObserveButton")
	_bubble_step("first_experiment", 2, "ResearchRequest", "request")
	await _press("ResearchRequest")
	await _frames(20)
	_at("first_experiment", 3, "requested")
	# RT2: looking at a sample is done on the spot.
	check(_overlay().task_card.visible, "the result card")
	check((_find("TutorialTaskMark0", _overlay().task_card) as Label).text == "✓", "run already")
	await _capture("tut1a-task.png")
	_framed("SandboxNav_research_notebook", false, "notebook")
	await _press("SandboxNav_research_notebook")
	await _frames(20)
	check(tutorial.done.has("first_experiment"), "first experiment done")


func _records_and_split() -> void:
	_bubble_step("first_records", 0, "Record_*", "pick a record")
	await _capture("tut1b-records.png")
	await _act("Record_*")
	_bubble_step("first_records", 1, "RecordDetailScroll", "record detail")
	await _press("TutorialOk", _overlay().bubble)
	await _frames()

	_at("first_split", 0, "split")
	_framed("SandboxNav_lab_bench", false, "to the bench")
	await _press("SandboxNav_lab_bench")
	await _frames(20)
	_bubble_step("first_split", 0, "SourceVessel", "source")
	# TUT3: another vessel as the source leaves the step; a sample's moves it on.
	await _pick("SourceVessel", "water")
	_at("first_split", 0, "a reagent is not a sample")
	await _pick("SourceVessel", "beaker")
	_at("first_split", 0, "a beaker is not a sample")
	await _pick("SourceVessel", "unknown-a")
	_bubble_step("first_split", 1, "DestinationVessel", "destination")
	await _capture("tut1b-split.png")
	await _pick("DestinationVessel", "unknown-a")
	_at("first_split", 1, "the sample is not an empty beaker")
	await _pick("DestinationVessel", "waste")
	_at("first_split", 1, "the waste is not an empty beaker")
	# A source changed in the next steps sends it back.
	await _pick("DestinationVessel", "beaker")
	_bubble_step("first_split", 2, "TransferButton", "transfer")
	await _pick("SourceVessel", "water")
	await _frames(20)
	_at("first_split", 0, "a changed source goes back to choosing it")
	await _pick("SourceVessel", "unknown-a")
	_at("first_split", 1, "the sample again")
	await _pick("DestinationVessel", "beaker")
	_bubble_step("first_split", 2, "TransferButton", "transfer")
	await _pick("DestinationVessel", "test-a")
	await _frames(20)
	_at("first_split", 1, "a changed destination goes back to choosing it")
	await _pick("DestinationVessel", "beaker")
	_bubble_step("first_split", 2, "TransferButton", "transfer")
	# A transfer that is not in the draft (nothing to move) does not go on.
	await _press("TransferButton")
	check(current_scene.draft.size() > 0, "the transfer is in the draft")
	_bubble_step("first_split", 3, "ResearchRequest", "split request")
	await _press("ResearchRequest")
	await _frames(20)
	_at("first_split", 4, "split requested")
	# RT2: split on the spot; the card stays until the vessels are looked at.
	check(_overlay().task_card.visible and not tutorial.done.has("first_split"), "the split card stays up")
	_framed("VesselScroll", false, "the split vessels")
	await create_timer(2.0).timeout
	await _frames()
	check(tutorial.done.has("first_split"), "split done")


func _survey_step() -> void:
	_bubble_step("first_survey", 0, "SandboxNav_region_map", "open the map")
	await _press("SandboxNav_region_map")
	await _frames(20)
	_bubble_step("first_survey", 1, "RegionMap", "pick a point")
	current_scene.select_position(Vector2(16000, 22000))
	await _act("RegionMap")
	_at("first_survey", 2, "sample card")
	check(_overlay().task_card.visible, "the sample card")
	_framed("RequestRegionSurvey", false, "ask for a sample")
	await _press("RequestRegionSurvey")
	await _frames()
	check((_find("TutorialTaskMark0", _overlay().task_card) as Label).text == "✓", "asking ticks")
	await _capture("tut1b-survey.png")
	await _wait_task(1, "the report arrives")
	await _frames()
	check(tutorial.done.has("first_survey"), "survey done")


func _build_step() -> void:
	# The works' column shows only in 「資源の調査」: the frame goes there first.
	_at("first_build", 0, "build")
	_framed("MapMode_resources", false, "to the resources mode")
	await _press("MapMode_resources")
	_bubble_step("first_build", 0, "RegionMap", "pick a forest point")
	# A forest so far that the merchant would not buy its wood does not go on.
	current_scene.select_position(FAR_FOREST_POINT)
	await _frames(20)
	_at("first_build", 0, "a far forest is not the point")
	current_scene.select_position(FOREST_POINT)
	await _frames(20)
	_bubble_step("first_build", 1, "WorksKind", "choose the logging camp")
	await _capture("tut1b-build.png")
	# TUT3: another works does not move it on; the logging camp does.
	await _pick("WorksKind", "charcoal_kiln")
	_at("first_build", 1, "a charcoal kiln is not the logging camp")
	await _pick("WorksKind", "logging_camp")
	_bubble_step("first_build", 2, "WorksBuild", "build")
	# A kind changed while building goes back to choosing it.
	await _pick("WorksKind", "charcoal_kiln")
	await _frames(20)
	_at("first_build", 1, "a changed kind goes back")
	await _act("WorksKind")
	await _pick("WorksKind", "logging_camp")
	_bubble_step("first_build", 2, "WorksBuild", "build")
	var funds: int = sandbox.state().funds
	await _press("WorksBuild")
	await _frames()
	check(tutorial.done.has("first_build"), "the built camp finishes the step")
	check(sandbox.state().funds == funds - 5000, "a logging camp of 5,000 from the starting funds")

	_at("first_warehouse", 0, "warehouse")
	await _far_camp()
	check(_overlay().task_card.visible, "the warehouse card")
	await _wait_task(0, "a day passes")
	for _day in range(5):
		if tutorial.resolve(current_scene, "WarehouseWorks_wood_*") != null:
			break
		sandbox.advance_days(1)
		await _frames()
	check(tutorial.resolve(current_scene, "WarehouseWorks_wood_*") != null, "wood in the warehouse")
	await _frames()
	# ECON5: only selling the wood finishes the step.
	await create_timer(2.0).timeout
	await _frames()
	check(not tutorial.done.has("first_warehouse"), "a glance is not enough")
	_framed("WarehouseSell_wood*", false, "the sell button")
	check(_find("TutorialTasks", _overlay().task_card) != null, "the card stays open beside the warehouse")
	await _capture("tut1b-warehouse.png")
	var before: int = sandbox.state().funds
	var sell: Control = tutorial.resolve(current_scene, "WarehouseSell_wood*")
	if check(sell != null, "the wood's sell button"):
		await _press(str(sell.name))
		var dialog := _find("RawSaleConfirmation", root) as ConfirmationDialog
		if check(dialog != null, "the sale confirmation"):
			check(_find("RawSaleText", dialog) != null and _find("RawSaleFreight", dialog) != null, "price and freight")
			await _capture("econ5-raw-sale.png")
			dialog.get_ok_button().pressed.emit()
			await _frames(10)
	check(sandbox.state().funds > before, "the wood is paid for")
	check(tutorial.done.has("first_warehouse"), "selling the wood finishes it")


## A player whose only camp is in a far forest: 「売る」 says why in a window,
## and the tutorial goes back to building a camp near the city.
func _far_camp() -> void:
	var world: Object = root.get_node("RegionWorkspace").session
	var answer: Dictionary = sandbox.session.call("wood_sale_from_in", world, 1, int(FAR_FOREST_POINT.x), int(FAR_FOREST_POINT.y))
	check(answer.get("ok", false) and float(answer.get("freight_per_kg", 0.0)) > float(answer.get("price_per_kg", 1.0)), "the far wood is not bought: " + str(answer))
	check(tutorial._camp_that_sells(), "the camp near the city sells")
	var inventory := _find("RegionalInventory")
	inventory.raw_sale_refused(tr("works.error.raw_freight"))
	await _frames()
	var refused := _find("RawSaleRefused", root) as AcceptDialog
	check(refused != null and refused.visible and (_find("RawSaleRefusedText", refused) as Label).text == tr("works.error.raw_freight"), "why the merchant refuses is in a window")
	await _capture("raw-sale-refused.png")
	refused.confirmed.emit()
	await _frames()
	# No camp that sells: the tutorial goes back to building one.
	var kept: Dictionary = tutorial._wood_sales.duplicate(true)
	for key: String in tutorial._wood_sales:
		tutorial._wood_sales[key] = {"ok": true, "price_per_kg": 0.1, "freight_per_kg": 0.2}
	await _frames(20)
	_at("first_build", 0, "back to building a camp whose wood sells")
	check(not tutorial.done.has("first_build"), "building is open again")
	tutorial._wood_sales = kept
	tutorial.done["first_build"] = true
	await _frames(20)
	_at("first_warehouse", 0, "a camp that sells: the warehouse again")


func _last_steps() -> void:
	_bubble_step("first_ledger", 0, "SandboxNav_ledger", "open the ledger")
	await _press("SandboxNav_ledger")
	await _frames(20)
	_bubble_step("first_ledger", 1, "LedgerScroll", "read the ledger")
	await _press("TutorialOk", _overlay().bubble)
	await _frames()

	_bubble_step("first_orders", 0, "SandboxNav_orders", "open the orders")
	await _press("SandboxNav_orders")
	await _frames(20)
	_at("first_orders", 1, "about orders")
	check(_overlay().center_card.visible, "a middle card about orders")
	_clean_texts("about orders")
	await _press("TutorialConfirm", _overlay().center_card)
	await _frames()

	_bubble_step("first_planet", 0, "SandboxNav_planet", "open the planet")
	await _press("SandboxNav_planet")
	await _frames(20)
	_bubble_step("first_planet", 1, "RegionPanel", "other regions")
	# PH1c: the title's new game has the phase limits; this step asks for no
	# expedition, so the other regions being closed stops nothing.
	var planet: Dictionary = sandbox.planet_state()
	check(planet.get("regions", []).size() == 6 and planet.regions.filter(func(r: Dictionary):
		return r.get("expedition_refusal", "") == "great_work.refusal.region_locked" and r.expedition_quote == null).size() == 5,
		"phase 1 keeps the parties at home")
	check(sandbox.send_expedition(2).get("error", {}).get("message", "") == "great_work.refusal.region_locked",
		"an expedition is refused by key")
	await _press("TutorialNext", _overlay().bubble)
	check(_overlay().center_card.visible, "the closing card")
	_clean_texts("closing card")
	await _capture("tut1b-end.png")
	await _press("TutorialConfirm", _overlay().center_card)
	await _frames()
	# PH1d: the great works are offered; this run chooses later.
	check(_overlay().center_card.visible, "the great works card")
	check(_overlay().center_card.find_child("TutorialAccept", true, false) != null, "it offers the great works")
	_clean_texts("great works card")
	await _capture("tut1b-great-work.png")
	await _press("TutorialDecline", _overlay().center_card)
	await _frames()
	for id in FIRST_IDS:
		check(tutorial.done.has(id), "done: " + id)
	check(tutorial.next_first().is_empty(), "first steps done")
	check(not _overlay().first_list.visible, "the list closes")
	check((_find("SandboxAdvisor") as Control).visible, "the advisor appears")


## Every step of the screen tutorial that is up: its target is framed with
## the balloon, and doing what it asks leads to the next one.
func _play(id: String) -> void:
	if not check(tutorial.active_id == id, "screen tutorial %s, at %s (screen %s)" % [id, tutorial.active_id, tutorial.screen_id]):
		return
	var steps: Array = tutorial.definition(id).steps
	for index in range(steps.size()):
		if tutorial.active_id != id:
			break
		await _frames()
		var step: Dictionary = steps[index]
		var label := "%s %d" % [id, index]
		_bubble_step(id, index, str(step.target), label)
		if id == "research_jobs" or id == "transport":
			await _capture("tut1b-%s-%d.png" % [id, index])
		if EXPERIMENT_CAPTURES.get(id, -1) == index:
			await _capture("tut1c-%s.png" % id.trim_prefix("exp_"))
		if EXPERIMENTS.has(id):
			# The last alternative is the whole panel, only a safety net.
			var control := str(step.target).substr(0, str(step.target).rfind("|"))
			check(tutorial.resolve(current_scene, control) != null, label + " its own control is shown: " + control)
		if str(step.advance) == "press":
			await _act(str(step.target))
		else:
			# TUT2: 「OK」 on the last step.
			await _press("TutorialOk" if index == steps.size() - 1 else "TutorialNext", _overlay().bubble)
	await _frames()
	check(tutorial.done.has(id), "finished " + id)


## PH3i 3.3: the phases, the next phase, choosing a great work, then the routes
## screen opens at its first good: the diagram, a material's page, the route.
func _great_works_tutorial() -> void:
	var id := "great_works"
	if not check(tutorial.active_id == id, "screen tutorial great_works, at " + tutorial.active_id):
		return
	var steps: Array = tutorial.definition(id).steps
	check(steps.size() == 6, "six steps")
	_bubble_step(id, 0, str(steps[0].target), "phases")
	await _press("TutorialNext", _overlay().bubble)
	_bubble_step(id, 1, str(steps[1].target), "next phase")
	await _press("TutorialNext", _overlay().bubble)
	_bubble_step(id, 2, str(steps[2].target), "choose")
	await _frames(20)
	_at(id, 2, "still choosing")
	await _press("GreatWorkPick", _find("GreatWork_p1_salt_store"))
	await _frames(40)
	check(current_scene.scene_file_path.ends_with("routes.tscn"), "the routes screen opens by itself")
	_bubble_step(id, 3, "RouteBand_*", "the diagram")
	check(_find("RoutesReturn") == null, "opened by the tutorial: no way back")
	await _press("TutorialNext", _overlay().bubble)
	_bubble_step(id, 4, "RouteInputs", "a material")
	# PH3i.1: one frame around all that goes in; the balloon stays clear of it.
	var inputs := tutorial.resolve(current_scene, "RouteInputs") as Control
	if check(inputs != null, "the frame of the materials"):
		var frame := inputs.get_global_rect()
		var all_in := true
		for holder: Node in inputs.get_parent().get_children():
			if String(holder.name).begins_with("RouteSlot_") and (holder as Control).position.x < 10.0:
				all_in = all_in and frame.encloses((holder as Control).get_global_rect())
		check(all_in, "every material row is inside the frame")
		check(not _overlay().bubble.get_global_rect().intersects(frame), "the balloon does not cover the materials")
	var row := tutorial.resolve(current_scene, "RouteSlot_*") as Control
	if check(row != null, "a row of the diagram"):
		var click := InputEventMouseButton.new()
		click.button_index = MOUSE_BUTTON_LEFT
		click.pressed = true
		row.gui_input.emit(click)
		await _frames(20)
	_bubble_step(id, 5, "RoutesBack|RouteSelect_*", "choose the route")
	_framed("RoutesBack", true, "the way back is framed on a material's page")
	await _press("RoutesBack")
	await _frames(20)
	_framed("RouteSelect_*", true, "the button of the route")
	var select := tutorial.resolve(current_scene, "RouteSelect_*") as BaseButton
	if check(select != null, "a route to choose"):
		await _press(str(select.name))
	await _frames(20)
	check(tutorial.done.has(id), "finished " + id)


func _screen_tutorials() -> void:
	# The planet is on screen, its tutorial not seen yet.
	await _frames(20)
	await _play("planet")

	check(_overlay().dots.places.size() >= 6, "green dots on screens not opened: " + str(_overlay().dots.places.size()))
	var orders: Control = _find("SandboxNav_orders")
	check(_overlay().dots.places.any(func(p: Vector2): return p.distance_to(
		Vector2(orders.get_global_rect().end.x, orders.get_global_rect().position.y)) < 6.0), "dot at the upper right")

	await _press("SandboxNav_region")
	await _frames(20)
	await _play("region")

	await _press("SandboxNav_region_map")
	await _frames(20)
	current_scene.set_mode("terrain")
	await _frames(20)
	await _play("region_map")
	# The logging camp is in the works list: its column's tutorial follows.
	await _frames(20)
	await _play("factories")
	await _press("MapMode_transport")
	await _frames(20)
	await _play("transport")

	await _press("SandboxNav_lab_bench")
	await _frames(20)
	await _play("lab_bench")
	await _experiment_screens()

	await _press("SandboxNav_research_notebook")
	await _frames(20)
	_at("notebook", 0, "notebook")
	check(_find("TutorialClose", _overlay().bubble) == null, "no × the first time")
	await _press("TutorialNext", _overlay().bubble)
	await _press("TutorialPrev", _overlay().bubble)
	_at("notebook", 0, "back")
	await _play("notebook")

	await _press("SandboxResearch")
	await _frames(20)
	await _play("research_jobs")
	_find("CloseResearchJobs").pressed.emit()
	await _frames()

	await _press("SandboxNav_location_study")
	await _frames(60)
	await _play("location")

	await _press("SandboxNav_facility")
	await _frames(40)
	await _play("facility")

	await _press("SandboxNav_great_works")
	await _frames(20)
	await _great_works_tutorial()

	await _press("SandboxNav_orders")
	await _frames(20)
	await _play("orders")
	await _press("SandboxNav_ledger")
	await _frames(20)
	await _play("ledger")

	check(_overlay().dots.places.is_empty(), "the dots go once opened: " + str(_overlay().dots.places))
	await _press("SandboxNav_orders")
	await _frames(20)
	check(tutorial.active_id.is_empty() and not _overlay().bubble.visible, "a finished tutorial does not start again")


## TUT1c: each experiment screen starts its tutorial when first opened.
func _experiment_screens() -> void:
	for id: String in EXPERIMENTS:
		if not check(BenchMenu.choose(current_scene, EXPERIMENTS[id]), "open " + EXPERIMENTS[id]):
			continue
		await _frames(30)
		_at(id, 0, "opened")
		check((tutorial.definition(id).get("steps", []) as Array).size() == 3, id + " has three steps")
		await _play(id)
		var layer: Node = current_scene.get_node_or_null("ToolPanelLayer")
		if check(layer != null, "the panel of " + id):
			layer.queue_free()
		await _frames()


func _progress_and_advisor() -> void:
	var done: Array = tutorial.done.keys()
	check(FileAccess.file_exists(tutorial.SETTINGS_PATH), "progress file")
	tutorial.done.clear()
	tutorial.seen.clear()
	tutorial.enabled = false
	tutorial.load_progress()
	check(tutorial.enabled and tutorial.done.keys() == done and done.size() == FIRST_IDS.size() + SCREEN_IDS.size() + EXPERIMENTS.size(),
		"progress restored: " + str(tutorial.done.keys()))

	await _press("SandboxAdvisor")
	var advisor: Control = _overlay().advisor
	check(advisor.visible and absf(advisor.size.x - 360.0) < 1.5 and advisor.get_global_rect().end.x <= 1280.0,
		"advisor 360 px at the right: " + str(advisor.get_global_rect()))
	for id in FIRST_IDS + SCREEN_IDS + EXPERIMENTS.keys():
		check(_find("AdvisorItem_" + id, advisor) != null and _find("AdvisorDone_" + id, advisor) != null,
			"advisor item with ✓: " + id)
	check(_find("AdvisorItem_great_work_intro", advisor) != null, "the advisor's great works card")
	_clean_texts("advisor")
	await _capture("tut1a-advisor.png")
	await _press("AdvisorGroup_lab", advisor)
	check(_find("AdvisorItem_first_lab", advisor) == null, "a group folds")
	await _press("AdvisorGroup_lab", advisor)

	await _press("AdvisorDot_first_orders_1", advisor)
	check(not advisor.visible, "the advisor closes when one starts")
	_at("first_orders", 1, "from the chosen dot")
	check(tutorial.closable() and _overlay().center_card.visible, "a finished one can be closed")
	await _press("TutorialPrev", _overlay().center_card)
	_at("first_orders", 0, "free ◀")
	await _press("TutorialNext", _overlay().bubble)
	check(_overlay().center_card.visible, "the card follows")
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

	# The bar with 「？」 fits 1280 px, also with arrears and during a long day.
	var bar: Control = _find("SandboxBar")
	await _bar_width(bar, "usual", false, false)
	await _bar_width(bar, "arrears", true, false)
	await _bar_width(bar, "a long day", false, true)
	await _bar_width(bar, "arrears and a long day", true, true)
	bar.refresh()


func _bar_width(bar: Control, label: String, arrears: bool, advancing: bool) -> void:
	bar._arrears.visible = arrears
	bar._advancing.visible = advancing
	bar._refresh_research()
	await _frames(4)
	var width := bar.get_combined_minimum_size().x
	print("TUT1S top bar, %s: %d px" % [label, int(width)])
	check(width <= 1280.0, "top bar width, %s: %d" % [label, int(width)])


func _switched_off() -> void:
	tutorial.done.clear()
	tutorial.seen.clear()
	tutorial.reached.clear()
	tutorial.set_enabled(false)
	await _new_game()
	check(not _overlay().first_list.visible and not _overlay().center_card.visible
		and tutorial.active_id.is_empty(), "nothing starts with the switch off")
	check((_find("SandboxAdvisor") as Control).visible, "the advisor is there from the start")
	await _press("SandboxAdvisor")
	var advisor: Control = _overlay().advisor
	for id in FIRST_IDS + ["region", "region_map", "lab_bench", "notebook", "orders"] + EXPERIMENTS.keys():
		check(_find("AdvisorUnread_" + id, advisor) != null, "unread in the advisor: " + id)
	check(_overlay().dots.places.is_empty(), "no dots with the switch off")
	await _press("AdvisorItem_first_camera", advisor)
	check(_overlay().center_card.visible and tutorial.closable(), "opened by hand, it can be closed")
	tutorial.close()
	tutorial.set_enabled(true)
	await _frames()
	_at("first_camera", 0, "switched on again")


## The progress is the user's, not a save's: a second new game shows it again.
func _new_game_starts_over() -> void:
	var all := {}
	for tutorial_data: Dictionary in tutorial.tutorials:
		all[tutorial_data.id] = true
	tutorial.done = all.duplicate()
	tutorial.seen = all.duplicate()
	tutorial.stop()
	await _frames()
	check(tutorial.active_id.is_empty(), "nothing starts once everything is done")
	await _new_game_with_loading()
	check(tutorial.done.is_empty(), "a new game starts the tutorial over")
	_at("first_camera", 0, "on a second new game")

	tutorial.done = all.duplicate()
	tutorial.stop()
	change_scene_to_file("res://scenes/title.tscn")
	await _frames()
	await _press("OpenSettings")
	await _press("TutorialRestart")
	check(tutorial.done.is_empty() and tutorial.enabled, "the settings' button starts it over")
	check((_find("TutorialRestarted") as Control).visible, "and says so")
	_find("SettingsDialog").queue_free()
	await _frames()
