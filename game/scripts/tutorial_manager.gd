extends Node
## TUT1 (docs/design/tut1-tutorial.md): the Cities: Skylines II kind of
## tutorial. Holds the definitions (data/tutorial/*.toml through TutorialData),
## which tutorial and step are up, and the progress, which is the user's own
## (user://tutorial.cfg), not part of a save. It only watches the game: it
## changes nothing in it. The drawing is `tutorial_overlay.gd`.

## The top bar shows or hides 「？」 again.
signal state_changed

const Overlay = preload("res://scripts/tutorial_overlay.gd")
const SETTINGS_PATH := "user://tutorial.cfg"
const GROUPS := ["lab", "notebook", "works", "map", "market", "screen"]
## Layers that cover the whole screen; the tutorial waits until they close.
const MODAL_LAYERS := ["GuidePanelLayer", "ResearchJobsLayer"]
## Frames between looks at the screen and the buttons.
const LOOK_EVERY := 6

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
var _dismissed: Dictionary = {}
var _baseline: Dictionary = {}
## Replayed steps only advance on a change (the player is often already there).
var _edge: Dictionary = {}
var _target: Control
var _target_path := ""
var _pressed_source: Object
var _pressed_signal := ""
var _records := 0
var _frame := 0
var _seen_scene: Node
var _session: Object
var _scrolled := false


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
	_records = record_count()
	overlay.step_changed()


func _leave_step() -> void:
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
	for layer in MODAL_LAYERS:
		if scene.get_node_or_null(layer) != null:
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
	_choose()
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
		var here := _screen_tutorial(found)
		if not here.is_empty() and here != active_id:
			start(here, false)


func _screen_tutorial(screen: String) -> String:
	for tutorial: Dictionary in tutorials:
		if tutorial.list == "screen" and str(tutorial.screen) == screen and not done.has(tutorial.id) \
				and not _dismissed.has(tutorial.id) and is_available(tutorial):
			return tutorial.id
	return ""


func _choose() -> void:
	if not active_id.is_empty() and replay:
		return
	if not enabled:
		return
	var first := next_first()
	if not first.is_empty():
		if active_id != first:
			start(first, false)
		return
	if active_id.is_empty():
		var here := _screen_tutorial(screen_id)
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
			if not task_done.has(index) and _holds(str(tasks[index].done), "task%d" % index, scene, look):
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
	if not here:
		_follow(scene, _opener(scene, wanted), "", look)
	else:
		_follow(scene, target, str(step.advance), look)
	var advance_on := str(step.advance)
	if advance_on != "next" and advance_on != "press" and _holds(advance_on, "step", scene, look):
		advance()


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


func _holds(condition: String, slot: String, scene: Node, look: bool) -> bool:
	if condition.begins_with("camera_"):
		return screen_id == "region" and _camera_moved(condition, slot, scene)
	var value := false
	if condition.begins_with("screen:"):
		value = screen_id == condition.trim_prefix("screen:")
	elif condition.begins_with("check:"):
		if not look:
			return false
		value = _check(condition.trim_prefix("check:"))
	else:
		return false
	if not replay:
		return value
	if not value:
		_edge[slot] = true
	return value and _edge.has(slot)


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
			return _jobs() > 0
		"research_finished":
			return _jobs() == 0
		"notebook_record":
			return record_count() > _records
		"has_record":
			return record_count() > 0
	return false


func _jobs() -> int:
	var sandbox := _sandbox()
	if sandbox == null or sandbox.get("session") == null:
		return 0
	var research: Dictionary = sandbox.call("research_state")
	return int(research.get("running_count", 0)) + int(research.get("waiting_count", 0))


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
## for one inside another; `*` matches any text (the first shown one).
func resolve(scene: Node, path: String) -> Control:
	if path.is_empty():
		return null
	return _find(scene, path.split("/"), 0) as Control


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
		if found != _target or lost:
			_disconnect_press()
			_target = found
		if found != null and not _scrolled:
			_scrolled = true
			_reveal.call_deferred(found)
	if is_instance_valid(_target) and advance_on == "press" and _pressed_source != _target:
		_connect_press(_target)


func _reveal(control: Control) -> void:
	if not is_instance_valid(control) or not control.is_inside_tree():
		return
	var parent := control.get_parent()
	while parent != null:
		if parent is ScrollContainer:
			(parent as ScrollContainer).ensure_control_visible(control)
		parent = parent.get_parent()


func _connect_press(control: Control) -> void:
	_disconnect_press()
	_pressed_source = control
	if control is OptionButton:
		_pressed_signal = "item_selected"
	elif control is MenuButton:
		_pressed_signal = "about_to_popup"
	elif control is BaseButton:
		_pressed_signal = "pressed"
	else:
		_pressed_signal = "gui_input"
	control.connect(_pressed_signal, _on_target_input if _pressed_signal == "gui_input" else (
		_on_target_choice if _pressed_signal == "item_selected" else _on_target_pressed))


func _disconnect_press() -> void:
	if is_instance_valid(_pressed_source) and not _pressed_signal.is_empty():
		for connection in _pressed_source.get_signal_connection_list(_pressed_signal):
			var callable: Callable = connection.callable
			if callable.get_object() == self:
				_pressed_source.disconnect(_pressed_signal, callable)
	_pressed_source = null
	_pressed_signal = ""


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
	advance.call_deferred()
	_disconnect_press()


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
