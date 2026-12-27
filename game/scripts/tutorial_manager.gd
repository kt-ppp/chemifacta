extends Node
## TUT1 (docs/design/tut1-tutorial.md): the Cities: Skylines II kind of
## tutorial. Holds the definitions (data/tutorial/*.toml through TutorialData),
## which tutorial and step are up, and the progress, which is the user's own
## (user://tutorial.cfg), not part of a save. It only watches the game: it
## changes nothing in it. The drawing is `tutorial_overlay.gd`.

## The top bar shows or hides 「？」 again.
signal state_changed

const Overlay = preload("res://scripts/tutorial_overlay.gd")
const Card = preload("res://scripts/great_work_card.gd")
const SETTINGS_PATH := "user://tutorial.cfg"
const GROUPS := ["lab", "notebook", "works", "map", "market", "screen"]
## 「研究所の作業」 covers the whole screen: only its own tutorial shows over it.
const JOBS_LAYER := "ResearchJobsLayer"
const JOBS_SCREEN := "research_jobs"
## Frames between looks at the screen and the buttons.
const LOOK_EVERY := 6
## A "seen" task is done once its target has been in view this long.
const SEEN_MSEC := 1500

## 「チュートリアルを表示する」.
var enabled := true
## Off in scripted test runs, so that the other checks see the game as before
## (the TUT1 checks turn it on). Not saved.
var running := true
var screens: Array = []
var tutorials: Array = []
var _by_id: Dictionary = {}
var _screen_by_id: Dictionary = {}
# Progress (saved).
var done: Dictionary = {}
var seen: Dictionary = {}
var unlocked: Dictionary = {}
var reached: Dictionary = {}
# What is up now (not saved).
var active_id := ""
## The step shown.
var view := 0
## Opened by hand (the advisor or a finished step of the list): ◀ ▶ are free,
## × closes it.
var replay := false
var advisor_open := false
var screen_id := ""
var overlay: CanvasLayer
var task_done: Dictionary = {}
## The frame is on a step's `via`, on the way to its target: no balloon there.
var on_the_way := false
var _dismissed: Dictionary = {}
var _baseline: Dictionary = {}
## A step shown again only advances on a change (the player is often already there).
var _edge: Dictionary = {}
var _target: Control
var _target_path := ""
## The controls listened to in this step, by instance id: [source, signal, callable].
var _listened: Dictionary = {}
## The listeners were dropped: connect the step's named buttons again.
var _relisten := true
## Counts entered and left steps: a queued advance only takes its own step.
var _serial := 0
## The step is shown again (◀) or replayed: only a change moves it on.
var _revisit := false
var _picked_before := Vector2.ZERO
## The game as it was when the step was entered, for the checks that wait for
## something new.
var _records := 0
var _jobs_before := 0
var _surveys_before := 0
var _reports_before := 0
var _works_before := 0
var _day_before := 0
var _wood_sold_before := 0.0
## What the merchant pays for wood from the points asked about today.
var _wood_sales: Dictionary = {}
var _wood_day := -1
var _wood_session: Object
var _frame := 0
var _seen_scene: Node
var _session: Object
var _scrolled := false
## The target's size when it was last brought into view.
var _scrolled_size := Vector2.ZERO


func _ready() -> void:
	name = "Tutorial"
	process_mode = Node.PROCESS_MODE_ALWAYS
	running = get_tree().get_script() == null
	_load_bundled()
	load_progress()
	overlay = Overlay.new()
	overlay.manager = self
	add_child(overlay)


func _load_bundled() -> void:
	if not ClassDB.class_exists("TutorialData"):
		return
	var parsed: Variant = JSON.parse_string(str(ClassDB.instantiate("TutorialData").call("json")))
	if not parsed is Dictionary or parsed.has("error"):
		push_error("Tutorial data: " + str(parsed.get("error", "?") if parsed is Dictionary else parsed))
		return
	load_definitions(parsed)


## The definitions as TutorialData returns them.
func load_definitions(data: Dictionary) -> void:
	stop()
	screens = data.get("screens", [])
	tutorials = data.get("tutorials", [])
	_by_id.clear()
	_screen_by_id.clear()
	for screen: Dictionary in screens:
		_screen_by_id[screen.id] = screen
	for tutorial: Dictionary in tutorials:
		_by_id[tutorial.id] = tutorial


func definition(id: String) -> Dictionary:
	return _by_id.get(id, {})


# ---- Progress -------------------------------------------------------------

func load_progress() -> void:
	var file := ConfigFile.new()
	var found := file.load(SETTINGS_PATH) == OK
	enabled = bool(file.get_value("settings", "enabled", true)) if found else true
	done = _set_of(file.get_value("progress", "done", []) if found else [])
	seen = _set_of(file.get_value("progress", "seen", []) if found else [])
	unlocked = _set_of(file.get_value("progress", "unlocked", []) if found else [])
	reached = (file.get_value("progress", "reached", {}) as Dictionary).duplicate() if found else {}


func save_progress() -> void:
	# Scripted runs keep their progress to themselves unless they turn it on.
	if not running:
		return
	var file := ConfigFile.new()
	file.set_value("settings", "enabled", enabled)
	file.set_value("progress", "done", done.keys())
	file.set_value("progress", "seen", seen.keys())
	file.set_value("progress", "unlocked", unlocked.keys())
	file.set_value("progress", "reached", reached)
	var error := file.save(SETTINGS_PATH)
	if error != OK:
		push_warning("Tutorial progress not saved: %d" % error)


static func _set_of(values: Array) -> Dictionary:
	var result := {}
	for value in values:
		result[str(value)] = true
	return result


func set_enabled(value: bool) -> void:
	if enabled == value:
		return
	enabled = value
	stop()
	_dismissed.clear()
	save_progress()
	state_changed.emit()


## The progress is the user's own, not a save's: after the first game every
## tutorial was done and a new game showed none. A new game with the tutorial on
## (and the button in the settings) starts it over.
func restart() -> void:
	stop()
	advisor_open = false
	done.clear()
	seen.clear()
	unlocked.clear()
	reached.clear()
	_dismissed.clear()
	save_progress()
	state_changed.emit()


# ---- Which tutorial is up -------------------------------------------------

func first_list() -> Array:
	return tutorials.filter(func(t: Dictionary): return t.list == "first")


func next_first() -> String:
	for tutorial: Dictionary in first_list():
		if not done.has(tutorial.id):
			return tutorial.id
	return ""


## 「？」: once the first steps are done, or from the start with the tutorial off.
func advisor_available() -> bool:
	return running and (not enabled or next_first() == "")


func is_available(tutorial: Dictionary) -> bool:
	return str(tutorial.get("available", "")).is_empty() or unlocked.has(tutorial.id)


func start(id: String, as_replay: bool, step: int = -1) -> void:
	if not _by_id.has(id):
		return
	_leave_step()
	active_id = id
	replay = as_replay
	var steps: Array = _by_id[id].steps
	view = clampi(step if step >= 0 else (0 if as_replay else int(reached.get(id, 0))), 0, steps.size() - 1)
	_dismissed.erase(id)
	_enter_step()


## The advisor and the list: show `id` from `step` now.
func replay_tutorial(id: String, step: int = 0) -> void:
	advisor_open = false
	# The first step still open is run, not replayed, so it cannot be skipped.
	var current := enabled and id == next_first()
	start(id, not current, step if not current else -1)


func stop() -> void:
	_leave_step()
	active_id = ""
	replay = false
	view = 0


func current_step() -> Dictionary:
	if active_id.is_empty():
		return {}
	return _by_id[active_id].steps[view]


func step_screen(step: Dictionary) -> String:
	var own: Variant = step.get("screen")
	return str(_by_id[active_id].get("screen", "")) if own == null else str(own)


## × and Esc: only for a finished tutorial or one opened by hand.
func closable() -> bool:
	return not active_id.is_empty() and (replay or done.has(active_id))


func can_back() -> bool:
	return not active_id.is_empty() and view > 0


## ▶: free over what was passed; a step that asks for an action is not skipped.
func can_forward() -> bool:
	if active_id.is_empty():
		return false
	var step := current_step()
	var last: int = _by_id[active_id].steps.size() - 1
	if str(step.get("advance", "")) == "next":
		return true
	return view < last and (replay or done.has(active_id) or view < int(reached.get(active_id, 0)))


func back() -> void:
	if can_back():
		_leave_step()
		view -= 1
		_enter_step()


func forward() -> void:
	if can_forward():
		advance()


## TUT2: 「OK」 ends the tutorial from its last step, where × could.
func finish() -> void:
	if can_finish():
		advance()


func can_finish() -> bool:
	return can_forward() or closable()


## PH1d: the card's first answer: go on, and open the screen it offers.
func accept() -> void:
	var screen := str(current_step().get("accept_screen", ""))
	advance()
	if not screen.is_empty():
		get_tree().change_scene_to_file("res://scenes/" + screen + ".tscn")


func advance() -> void:
	if active_id.is_empty():
		return
	_leave_step()
	if view >= _by_id[active_id].steps.size() - 1:
		_complete()
		return
	view += 1
	if not replay and not done.has(active_id):
		reached[active_id] = maxi(view, int(reached.get(active_id, 0)))
		save_progress()
	_enter_step()


func _complete() -> void:
	var id := active_id
	var first_time := not done.has(id)
	done[id] = true
	seen[id] = true
	reached.erase(id)
	active_id = ""
	replay = false
	view = 0
	save_progress()
	if first_time:
		state_changed.emit()


func close() -> void:
	if not closable():
		return
	_dismissed[active_id] = true
	stop()


func toggle_advisor() -> void:
	advisor_open = not advisor_open


func _enter_step() -> void:
	task_done.clear()
	_baseline.clear()
	_edge.clear()
	_target = null
	_target_path = ""
	_scrolled = false
	_serial += 1
	_relisten = true
	_revisit = replay or view < int(reached.get(active_id, 0))
	_picked_before = _picked_point()
	_records = record_count()
	_jobs_before = _jobs()
	_surveys_before = _surveys()
	_reports_before = _reports()
	_works_before = _logging_camps()
	_day_before = _day()
	_wood_sold_before = _wood_sold_kg()
	overlay.step_changed()
	# TUT3: a step may take the player to a screen.
	if not str(current_step().get("open_screen", "")).is_empty():
		_open_screen.call_deferred(str(current_step().open_screen), _serial)


## 「製法」 at the first good of the great work just chosen (PH3i 3.3).
func _open_screen(screen_name: String, serial: int) -> void:
	if serial != _serial or active_id.is_empty() or screen_name != "routes":
		return
	var work := Card.chosen(Card.read(self))
	var goods: Array = work.get("goods", [])
	if goods.is_empty() or screen_id == "routes":
		return
	var routes: Script = load("res://scripts/routes_screen.gd")
	routes.pending_item = str(goods[0].item)
	routes.pending_back = ""
	get_tree().change_scene_to_file("res://scenes/routes.tscn")


func _leave_step() -> void:
	_serial += 1
	_disconnect_press()
	_target = null


# ---- Watching the game ----------------------------------------------------

func _sandbox() -> Node:
	return get_node_or_null("/root/SandboxWorkspace")


## The scene of a running sandbox, with nothing modal over it.
func game_scene() -> Node:
	var sandbox := _sandbox()
	if sandbox == null or not bool(sandbox.get("active")):
		return null
	var scene := get_tree().current_scene
	if scene == null or not scene.is_inside_tree() or scene.scene_file_path.ends_with("title.tscn"):
		return null
	return scene


func _process(_delta: float) -> void:
	if overlay == null:
		return
	var scene := game_scene() if running else null
	if scene == null:
		overlay.hide_all()
		return
	var session: Object = _sandbox().get("session")
	if session != _session:
		# A new or loaded game starts over with what is shown, not with progress.
		_session = session
		stop()
		advisor_open = false
		_dismissed.clear()
	_frame += 1
	var look := scene != _seen_scene or _frame % LOOK_EVERY == 0 or screen_id.is_empty()
	if look:
		_seen_scene = scene
		_look(scene)
	_choose(scene, look)
	if scene.get_node_or_null(JOBS_LAYER) != null and (active_id.is_empty()
			or step_screen(current_step()) != JOBS_SCREEN):
		_disconnect_press()
		overlay.hide_all()
		return
	if not active_id.is_empty():
		_watch(scene, look)
	overlay.present(scene)


func _look(scene: Node) -> void:
	var found := detect_screen(scene)
	var changed := found != screen_id
	screen_id = found
	for tutorial: Dictionary in tutorials:
		var condition := str(tutorial.get("available", ""))
		if not condition.is_empty() and not unlocked.has(tutorial.id) and _check(condition.trim_prefix("check:")):
			unlocked[tutorial.id] = true
			save_progress()
	if changed and not replay and enabled and next_first().is_empty():
		# The tutorial of the screen just opened comes first.
		var here := _screen_tutorial(scene, found)
		if not here.is_empty() and here != active_id:
			start(here, false)


func _screen_tutorial(scene: Node, screen: String) -> String:
	for tutorial: Dictionary in tutorials:
		if tutorial.list == "screen" and str(tutorial.screen) == screen and not done.has(tutorial.id) \
				and not _dismissed.has(tutorial.id) and is_available(tutorial):
			var shows := str(tutorial.get("shows", ""))
			if shows.is_empty() or resolve(scene, shows) != null:
				return tutorial.id
	return ""


func _choose(scene: Node, look: bool) -> void:
	if not active_id.is_empty() and replay:
		return
	if not enabled:
		return
	var first := next_first()
	# Nothing to sell the merchant would buy: back to building the camp.
	if first == "first_warehouse" and look and done.has("first_build") and not _camp_that_sells():
		done.erase("first_build")
		first = "first_build"
	if not first.is_empty():
		if active_id != first:
			start(first, false)
		return
	if active_id.is_empty() and look:
		var here := _screen_tutorial(scene, screen_id)
		if not here.is_empty():
			start(here, false)
	if not active_id.is_empty() and str(_by_id[active_id].get("screen", "")) == screen_id:
		if not seen.has(active_id):
			seen[active_id] = true
			save_progress()


func _watch(scene: Node, look: bool) -> void:
	var step := current_step()
	var wanted := step_screen(step)
	var here := wanted.is_empty() or wanted == screen_id
	var kind := str(step.kind)
	if kind == "task":
		var tasks: Array = step.tasks
		var all := true
		for index in range(tasks.size()):
			if not task_done.has(index) and _holds(str(tasks[index].done), "task%d" % index, scene, look,
					str(tasks[index].get("target", ""))):
				task_done[index] = true
			all = all and task_done.has(index)
		# The frame follows the first thing still to do.
		var wanted_target := ""
		for index in range(tasks.size()):
			if not task_done.has(index):
				wanted_target = str(tasks[index].get("target", ""))
				break
		_follow(scene, wanted_target, "press" if _press_task(tasks) >= 0 else "", look)
		if all:
			advance()
		return
	var target := str(step.get("target", ""))
	on_the_way = false
	var needs := str(step.get("needs", ""))
	if not here:
		_follow(scene, _opener(scene, wanted), "", look)
	elif not needs.is_empty() and resolve(scene, needs) == null:
		on_the_way = true
		_follow(scene, str(step.via), "", look)
	elif look and _kept_back(step):
		return
	else:
		# A screen already open again: its opener pressed counts.
		var pressed: bool = str(step.advance) == "press" or (_revisit and str(step.advance).begins_with("screen:"))
		_follow(scene, target, "press" if pressed else "", look)
		# TUT2: the buttons the step's text asks for.
		var named := str(step.get("press", ""))
		if not named.is_empty() and (look or _relisten):
			_relisten = false
			for button: Control in resolve_all(scene, named):
				if button is BaseButton:
					_listen(button)
	var advance_on := str(step.advance)
	if advance_on != "next" and advance_on != "press" and _holds(advance_on, "step", scene, look):
		advance()


## TUT3: what an earlier step had the player choose is still chosen. If not, the
## tutorial goes back to the step that chooses it. Not while the step is shown
## again or replayed (the player is free there), and only on a look.
func _kept_back(step: Dictionary) -> bool:
	if replay or _revisit:
		return false
	for entry: Dictionary in step.get("keep", []):
		if not _check(str(entry.check).trim_prefix("check:")):
			_go_to(int(entry.back))
			return true
	return false


func _go_to(index: int) -> void:
	_leave_step()
	view = clampi(index, 0, _by_id[active_id].steps.size() - 1)
	_enter_step()


func _press_task(tasks: Array) -> int:
	for index in range(tasks.size()):
		if not task_done.has(index):
			return index if str(tasks[index].done) == "press" else -1
	return -1


## The deepest of the screen's openers that is on screen.
func _opener(scene: Node, screen: String) -> String:
	var openers: Array = _screen_by_id.get(screen, {}).get("openers", [])
	for index in range(openers.size() - 1, -1, -1):
		if resolve(scene, str(openers[index])) != null:
			return str(openers[index])
	return ""


func _holds(condition: String, slot: String, scene: Node, look: bool, target: String = "") -> bool:
	if condition == "seen":
		return _seen_long_enough(slot, scene, target)
	if condition.begins_with("camera_"):
		return screen_id == "region" and _camera_moved(condition, slot, scene)
	var value := false
	if condition == "check:forest_site" and _revisit:
		# The point picked before still stands: another pick is the action.
		return look and _picked_point() != _picked_before and _check("forest_site")
	if condition.begins_with("screen:"):
		value = screen_id == condition.trim_prefix("screen:")
	elif condition.begins_with("check:"):
		if not look:
			return false
		value = _check(condition.trim_prefix("check:"))
	else:
		return false
	if not _revisit:
		return value
	if not value:
		_edge[slot] = true
	return value and _edge.has(slot)


## The first of the alternatives has been in view for SEEN_MSEC.
func _seen_long_enough(slot: String, scene: Node, target: String) -> bool:
	var control := resolve(scene, target.get_slice("|", 0))
	if control == null or not overlay.in_view(control):
		_baseline.erase(slot)
		return false
	if not _baseline.has(slot):
		_baseline[slot] = Time.get_ticks_msec()
	return Time.get_ticks_msec() - int(_baseline[slot]) >= SEEN_MSEC


func _picked_point() -> Vector2:
	var region := _region()
	return region.selected if region != null else Vector2.ZERO


func _camera_moved(condition: String, slot: String, scene: Node) -> bool:
	var world: Variant = scene.get("world")
	if not world is Node or not is_instance_valid(world) or world.get("camera") == null:
		return false
	var camera: Object = world.camera
	var now := {"yaw": float(camera.yaw), "pitch": float(camera.pitch),
		"distance": float(camera.distance), "focus": Vector2(camera.focus.x, camera.focus.z)}
	if not _baseline.has(slot):
		_baseline[slot] = now
		return false
	var start: Dictionary = _baseline[slot]
	match condition:
		"camera_rotate":
			return absf(now.yaw - start.yaw) > 0.08 or absf(now.pitch - start.pitch) > 0.08
		"camera_zoom":
			return absf(log(now.distance / start.distance)) > 0.1
		_:
			return (now.focus as Vector2).distance_to(start.focus) > start.distance * 0.03


func _check(check_name: String) -> bool:
	match check_name:
		"research_requested":
			# A job queued, or (RT2) done on the spot and recorded.
			return _jobs() > _jobs_before or record_count() > _records
		"research_finished":
			return _jobs() == 0
		"notebook_record":
			return record_count() > _records
		"has_record":
			return record_count() > 0
		"survey_requested":
			return _surveys() > _surveys_before or _reports() > _reports_before
		"survey_received":
			return _reports() > _reports_before
		"forest_site":
			return _forest_selected()
		"works_built":
			return _logging_camps() > _works_before
		"day_advanced":
			return _day() > _day_before
		"wood_sold":
			return _wood_sold_kg() > _wood_sold_before
		"bench_source_sample", "bench_destination_empty", "bench_observe_drafted", "bench_transfer_drafted":
			var bench := game_scene()
			return bench != null and bench.has_method("tutorial_check") and bool(bench.call("tutorial_check", check_name))
		"works_kind_logging_camp":
			var panel := _screen_node("WorksPanel")
			return panel != null and panel.has_method("current_kind") and str(panel.call("current_kind")) == "logging_camp"
		"great_work_chosen":
			return not Card.chosen(Card.read(self)).is_empty()
		"routes_material_page", "routes_route_chosen":
			var routes := _screen_node("RoutesPanel")
			return routes != null and routes.has_method("tutorial_check") and bool(routes.call("tutorial_check", check_name))
	return false


## A node of the scene in view by name (a panel that may be hidden or absent).
func _screen_node(node_name: String) -> Node:
	var scene := game_scene()
	return scene.find_child(node_name, true, false) if scene != null else null


func _jobs() -> int:
	var sandbox := _sandbox()
	if sandbox == null or sandbox.get("session") == null:
		return 0
	var research: Dictionary = sandbox.call("research_state")
	return int(research.get("running_count", 0)) + int(research.get("waiting_count", 0))


func _region() -> Node:
	var region := get_node_or_null("/root/RegionWorkspace")
	return region if region != null and region.get("session") != null and _sandbox() != null \
			and _sandbox().get("session") != null else null


func _surveys() -> int:
	var region := _region()
	return (region.dto.get("pending_surveys", []) as Array).size() if region != null else 0


func _reports() -> int:
	var region := _region()
	return (region.dto.get("knowledge", []) as Array).size() if region != null else 0


func _forest_selected() -> bool:
	var region := _region()
	if region == null:
		return false
	var at: Vector2 = region.selected
	var site: Dictionary = _sandbox().session.call("works_site_in", region.session, region.region,
		roundi(at.x), roundi(at.y))
	return bool(site.get("ok", false)) and bool(site.get("forest", false)) and _wood_sells_from(at, 0.9)


## The city's merchant buys wood cut at `at`: the freight is under `part` of
## the price. Asked once a day for each point (it finds the road).
func _wood_sells_from(at: Vector2, part: float) -> bool:
	var region := _region()
	if region == null:
		return false
	if _wood_day != _day() or _wood_session != region.session:
		_wood_day = _day()
		_wood_session = region.session
		_wood_sales.clear()
	var key := "%d/%d/%d" % [int(region.region), roundi(at.x), roundi(at.y)]
	if not _wood_sales.has(key):
		_wood_sales[key] = _sandbox().session.call("wood_sale_from_in", region.session, region.region, roundi(at.x), roundi(at.y))
	var sale: Dictionary = _wood_sales[key]
	var freight: Variant = sale.get("freight_per_kg")
	return bool(sale.get("ok", false)) and freight != null and float(freight) < float(sale.price_per_kg) * part


## A logging camp whose wood the merchant buys. Without one (a camp in a far
## forest, or a new game) 「木材を売る」 cannot be done.
func _camp_that_sells() -> bool:
	var region := _region()
	if region == null:
		return true
	var read: Dictionary = _sandbox().session.call("works_in", region.session, region.region)
	if not bool(read.get("ok", true)):
		return true
	return (read.get("works", []) as Array).any(func(works: Dictionary):
		return str(works.get("kind", "")) == "logging_camp" \
			and _wood_sells_from(Vector2(float(works.x_m), float(works.z_m)), 1.0))


func _logging_camps() -> int:
	var region := _region()
	if region == null:
		return 0
	var read: Dictionary = _sandbox().session.call("works_in", region.session, region.region)
	return (read.get("works", []) as Array).filter(
		func(works: Dictionary): return str(works.get("kind", "")) == "logging_camp").size()


## ECON5: the wood the merchant of this region has bought in all.
func _wood_sold_kg() -> float:
	var region := _region()
	if region == null:
		return 0.0
	var read: Dictionary = _sandbox().session.call("works_in", region.session, region.region)
	return float(read.get("wood_sold_kg", 0.0))


func _day() -> int:
	var sandbox := _sandbox()
	return int(sandbox.call("state").get("day", 0)) if sandbox != null and sandbox.get("session") != null else 0


func record_count() -> int:
	var notebooks := get_node_or_null("/root/NotebookWorkspace")
	if notebooks == null or notebooks.get("notebook") == null:
		return 0
	return (notebooks.notebook.get_state().get("records", []) as Array).size()


# ---- Finding screens and buttons ------------------------------------------

func detect_screen(scene: Node) -> String:
	var file := scene.scene_file_path.get_file().get_basename()
	for screen: Dictionary in screens:
		if not (screen.scene as Array).has(file):
			continue
		var visible_name := str(screen.get("visible", ""))
		if not visible_name.is_empty() and resolve(scene, visible_name) == null:
			continue
		var covered := false
		for hidden in screen.get("hidden", []):
			covered = covered or scene.find_child(str(hidden), true, false) != null
		if not covered:
			return screen.id
	return ""


## The shown control named `path` under `scene`: a node name, "Parent/Child"
## for one inside another; `*` matches any text (the first shown one); "A|B"
## takes the first of the alternatives that is shown. A control without any
## size (a result list still empty) does not count: there is nothing to frame.
func resolve(scene: Node, path: String) -> Control:
	for alternative in path.split("|", false):
		var found := _find(scene, alternative.split("/"), 0) as Control
		if found != null and found.size.x > 2.0 and found.size.y > 2.0:
			return found
	return null


func _find(node: Node, parts: PackedStringArray, index: int) -> Node:
	for child in node.get_children():
		if child == overlay or (child is CanvasItem and not (child as CanvasItem).visible):
			continue
		var found: Node = null
		if String(child.name).match(parts[index]):
			if index == parts.size() - 1:
				if child is Control and (child as Control).is_visible_in_tree():
					return child
			else:
				found = _find(child, parts, index + 1)
		if found == null:
			found = _find(child, parts, index)
		if found != null:
			return found
	return null


## Every shown control of every alternative of `path` (TUT2: all the buttons
## that move a step on).
func resolve_all(scene: Node, path: String) -> Array:
	var found: Array = []
	for alternative in path.split("|", false):
		_find_all(scene, alternative.split("/"), 0, found)
	return found


func _find_all(node: Node, parts: PackedStringArray, index: int, found: Array) -> void:
	for child in node.get_children():
		if child == overlay or (child is CanvasItem and not (child as CanvasItem).visible):
			continue
		var next := index
		if String(child.name).match(parts[index]):
			if index == parts.size() - 1:
				if child is Control and (child as Control).is_visible_in_tree():
					found.append(child)
			else:
				next = index + 1
		_find_all(child, parts, next, found)


func target_control() -> Control:
	if is_instance_valid(_target) and _target.is_visible_in_tree():
		return _target
	return null


## Keep `_target` on the control named `path`. A shown one is kept until the
## next look; a missing one is looked for again only then.
func _follow(scene: Node, path: String, advance_on: String, look: bool) -> void:
	var lost := _target != null and (not is_instance_valid(_target) or not _target.is_visible_in_tree())
	if path != _target_path or lost or look:
		if path != _target_path:
			_scrolled = false
		_target_path = path
		var found := resolve(scene, path)
		# Rows added to it (or laid out late) after it was scrolled to.
		if found != null and (found != _target or found.size != _scrolled_size):
			_scrolled = false
		if found != _target or lost:
			_disconnect_press()
			_target = found
		if found != null and not _scrolled:
			_scrolled = true
			_scrolled_size = found.size
			_reveal.call_deferred(found)
	if is_instance_valid(_target) and advance_on == "press":
		_listen(_target)


func _reveal(control: Control) -> void:
	if not is_instance_valid(control) or not control.is_inside_tree():
		return
	var parent := control.get_parent()
	while parent != null:
		if parent is ScrollContainer:
			var scroll := parent as ScrollContainer
			if control.size.y > scroll.size.y:
				# Too tall to show whole: from its top, not its end.
				scroll.scroll_vertical += roundi(control.global_position.y - scroll.global_position.y)
			else:
				scroll.ensure_control_visible(control)
		parent = parent.get_parent()


func _listen(control: Control) -> void:
	var id := control.get_instance_id()
	if _listened.has(id):
		return
	var source: Object = control
	var signal_name := "gui_input"
	var callable: Callable = _on_target_input
	if control is OptionButton:
		# Choosing the item already chosen counts too: the popup tells.
		source = (control as OptionButton).get_popup()
		signal_name = "index_pressed"
		callable = _on_target_choice
	elif control is MenuButton:
		signal_name = "about_to_popup"
		callable = _on_target_pressed
	elif control is BaseButton:
		signal_name = "pressed"
		callable = _on_target_pressed
	source.connect(signal_name, callable)
	_listened[id] = [source, signal_name, callable]


func _disconnect_press() -> void:
	for entry: Array in _listened.values():
		if is_instance_valid(entry[0]) and (entry[0] as Object).is_connected(entry[1], entry[2]):
			(entry[0] as Object).disconnect(entry[1], entry[2])
	_listened.clear()
	_relisten = true


func _on_target_input(event: InputEvent) -> void:
	if event is InputEventMouseButton and event.pressed and event.button_index == MOUSE_BUTTON_LEFT:
		_on_target_pressed()


func _on_target_choice(_index: int) -> void:
	_on_target_pressed()


func _on_target_pressed() -> void:
	if active_id.is_empty():
		return
	var step := current_step()
	if str(step.kind) == "task":
		var index := _press_task(step.tasks)
		if index >= 0:
			task_done[index] = true
			_disconnect_press()
		return
	# The pressed button's own action runs first (it may change the screen).
	_advance_from.call_deferred(_serial)
	_disconnect_press()


## One action moves one step: nothing happens if the step has moved on since.
func _advance_from(serial: int) -> void:
	if serial != _serial:
		return
	# TUT3: a step that asks for one thing goes on only when that is what was
	# chosen; anything else leaves it as it is, listening again.
	var expect := str(current_step().get("expect", ""))
	if not expect.is_empty() and not _check(expect.trim_prefix("check:")):
		return
	advance()


# ---- What the advisor and the dots show -----------------------------------

func advisor_groups() -> Array:
	var groups: Array = []
	for group: String in GROUPS:
		var items: Array = []
		for tutorial: Dictionary in tutorials:
			if tutorial.group != group or not is_available(tutorial):
				continue
			items.append({"id": tutorial.id, "title": tutorial.title, "steps": (tutorial.steps as Array).size(),
				"done": done.has(tutorial.id), "unread": not done.has(tutorial.id) and not seen.has(tutorial.id)})
		if not items.is_empty():
			groups.append({"id": group, "items": items})
	return groups


## Buttons that lead to a tutorial not opened yet.
func dot_targets() -> Array:
	var names: Array = []
	if not enabled or not next_first().is_empty():
		return names
	for tutorial: Dictionary in tutorials:
		var target := str(tutorial.get("dot", ""))
		if not target.is_empty() and not seen.has(tutorial.id) and not done.has(tutorial.id) and is_available(tutorial):
			names.append(target)
	return names
