extends CanvasLayer
## UI4 (docs/design/ui4-progress-bars.md 2): the loading screen of a new game and of
## a continued game. A stage is said (its sentence and the bar's value) and one
## frame is drawn before the stage is done; the value never goes back. The screens'
## scenes are read on other threads (the bar moves meanwhile); the main thread
## does what only it can (the world, the 3D preparation) and may stand still then:
## no progress is made up. The 3D worlds of the region and the facility are built
## once behind the screen, so the materials they hold (`material_keeper.gd`,
## docs/perf/PERF4.md 7) make the player's first visit as light as a second one.
## The world it makes and the save are the stages' own, byte for byte.
## Seconds the stages took in a fresh process (dev build; docs/design/ui4-progress-bars.md 4);
## only their shares count.
const WEIGHTS := {
	"institution": 0.22, "region": 0.09, "transport": 2.05,
	"save": 1.35, "screen": 0.73, "world": 3.8,
}
## The scenes read and built behind the screen; the one the game opens in is built last and kept.
const PREPARED_SCENES := ["res://scenes/facility.tscn", "res://scenes/region.tscn"]
const FADE_SECONDS := 0.15
const BACKGROUND := Color("12171E")
## A loading screen is on (a second start is refused).
static var busy := false
## The stages' times of the last run, [[key, ms]], for the measures.
static var last_timings: Array = []
## Checks only: run the whole screen in a scripted run too (which otherwise runs
## the stages in one go, with no screen, no frames and no 3D preparation, so that
## the scripts that start a game and wait a few frames find it started).
static var show_in_scripts := false
signal failed(response: Dictionary)
signal finished
var value := 0.0
var sentence: Label
var bar: ProgressBar
var percent: Label
var shade: ColorRect
var _base := 0.0
var _span := 0.0
var _packed: Dictionary = {}
var _target := ""
## The built scene of the game's own first screen, kept from the preparation.
var _built: Node


## Whether a start now would run without the screen (a scripted run).
static func scripted(tree: SceneTree) -> bool:
	return tree.get_script() != null and not show_in_scripts


## The share of `key` among the `keys`, 0 to 1.
static func share(keys: Array, key: String) -> float:
	var total := 0.0
	for each: String in keys:
		total += float(WEIGHTS[each])
	return float(WEIGHTS[key]) / total if total > 0.0 else 0.0


## Runs `stages` ([{key, run}]; `run` returns the stage's `{ok}` response), then the
## screens' reading and the 3D preparation, `before_change` (what must happen once
## the game is made), and the change to `scene_path`. A failed stage removes the
## screen and sends `failed` with its response. Not to be started while `busy`.
static func begin(host: Node, stages: Array, scene_path: String, before_change: Callable = Callable(), on_failed: Callable = Callable()) -> Node:
	var tree := host.get_tree()
	var screen: Node = (load("res://scripts/loading_screen.gd") as GDScript).new()
	screen.name = "LoadingScreen"
	busy = true
	if on_failed.is_valid():
		screen.failed.connect(on_failed)
	tree.root.add_child(screen)
	screen.play(stages, scene_path, before_change)
	return screen


func _exit_tree() -> void:
	busy = false


func play(stages: Array, scene_path: String, before_change: Callable) -> void:
	var tree := get_tree()
	last_timings = []
	_target = scene_path
	if scripted(tree):
		for stage: Dictionary in stages:
			var response: Dictionary = (stage.run as Callable).call()
			if not response.get("ok", false):
				_fail(response)
				return
		_leave(scene_path, before_change, null)
		return
	_build()
	var keys: Array = stages.map(func(stage: Dictionary) -> String: return str(stage.key))
	keys.append_array(["screen", "world"])
	var done := 0.0
	var all: Array = stages.duplicate()
	all.append({"key": "screen", "run": _read_screens})
	all.append({"key": "world", "run": _prepare_worlds})
	for stage: Dictionary in all:
		var key := str(stage.key)
		_base = done
		_span = share(keys, key)
		set_stage(_sentence(key), done)
		# One frame is drawn with the sentence before the stage is done.
		await tree.process_frame
		var started := Time.get_ticks_usec()
		var run: Callable = stage.run
		if not run.is_valid():
			_fail({"ok": false})
			return
		var response: Variant = await run.call()
		last_timings.append([key, (Time.get_ticks_usec() - started) / 1000.0])
		if response is Dictionary and not response.get("ok", true):
			_fail(response)
			return
		done += _span
		set_progress(done)
	_leave(scene_path, before_change, _packed.get(scene_path))


func _fail(response: Dictionary) -> void:
	busy = false
	failed.emit(response)
	queue_free()


## The game is made: what must follow, the scene, and the screen's end.
func _leave(scene_path: String, before_change: Callable, packed: Variant) -> void:
	var tree := get_tree()
	if before_change.is_valid():
		before_change.call()
	if is_instance_valid(_built):
		# The screen built behind this one is the game's own: no second build.
		var old := tree.current_scene
		tree.current_scene = _built
		if old != null and old != _built:
			old.queue_free()
	elif packed is PackedScene:
		tree.change_scene_to_packed(packed)
	else:
		tree.change_scene_to_file(scene_path)
	if shade == null:
		busy = false
		finished.emit()
		queue_free()
		return
	set_progress(1.0)
	# The new scene is built and drawn behind the screen before it goes.
	for _frame in 3:
		await tree.process_frame
	shade.mouse_filter = Control.MOUSE_FILTER_IGNORE
	var fade := create_tween()
	fade.tween_property(shade, "modulate:a", 0.0, FADE_SECONDS)
	await fade.finished
	busy = false
	finished.emit()
	queue_free()


func _sentence(key: String) -> String:
	match key:
		"institution": return tr("loading.institution")
		"region": return tr("loading.region")
		"transport": return tr("loading.transport")
		"save": return tr("loading.save")
		"screen": return tr("loading.screen")
		"world": return tr("loading.world")
	return ""


func set_stage(text: String, at: float) -> void:
	if sentence != null:
		sentence.text = text
	set_progress(at)


## The bar's value (0 to 1); it never goes back.
func set_progress(at: float) -> void:
	value = maxf(value, clampf(at, 0.0, 1.0))
	if bar != null:
		bar.value = value
		percent.text = "%d %%" % roundi(value * 100.0)


## Inside the running stage: `inside` (0 to 1) of its share.
func set_inside(inside: float) -> void:
	set_progress(_base + _span * clampf(inside, 0.0, 1.0))


## The scenes' files are read on other threads; the bar follows them.
func _read_screens() -> Dictionary:
	var tree := get_tree()
	for path: String in PREPARED_SCENES:
		ResourceLoader.load_threaded_request(path, "PackedScene", true)
	var pending := PREPARED_SCENES.duplicate()
	while not pending.is_empty():
		var sum := 0.0
		for path: String in PREPARED_SCENES:
			var progress: Array = []
			var status := ResourceLoader.load_threaded_get_status(path, progress)
			if status == ResourceLoader.THREAD_LOAD_LOADED or status == ResourceLoader.THREAD_LOAD_FAILED \
					or status == ResourceLoader.THREAD_LOAD_INVALID_RESOURCE:
				pending.erase(path)
				sum += 1.0
			elif not progress.is_empty():
				sum += float(progress[0])
		set_inside(sum / PREPARED_SCENES.size())
		if not pending.is_empty():
			await tree.process_frame
	for path: String in PREPARED_SCENES:
		var packed: Variant = ResourceLoader.load_threaded_get(path)
		_packed[path] = packed if packed is PackedScene else load(path)
	return {"ok": true}


## Each 3D world is built once and drawn behind the screen, then removed (it holds
## its materials as it leaves); the one the game opens in stays and becomes its screen. Its first frame compiles every material at once
## (a stand-still of up to 2 s), so its things are shown one material at a time,
## a frame each, and the bar moves between them. Its screens show the same things
## they would to the player, so what a removed one takes from the world (the
## notices of finished research) is put back.
func _prepare_worlds() -> Dictionary:
	var tree := get_tree()
	var workspace := tree.root.get_node_or_null("SandboxWorkspace")
	var notices: Array = []
	if workspace != null:
		notices = (workspace.get("research_notices") as Array).duplicate()
	var count := PREPARED_SCENES.size()
	for index in count:
		var from := float(index) / count
		var scene: Node = (_packed[PREPARED_SCENES[index]] as PackedScene).instantiate()
		set_inside(from)
		await tree.process_frame
		# Its parts are made as it enters the tree.
		tree.root.add_child(scene)
		var groups := _hide_by_material(scene)
		set_inside(from + 0.35 / count)
		await tree.process_frame
		for step in groups.size():
			for thing: GeometryInstance3D in groups[step]:
				if is_instance_valid(thing):
					thing.visible = true
			set_inside(from + (0.35 + 0.6 * float(step + 1) / (groups.size() + 1)) / count)
			await tree.process_frame
		for _frame in 2:
			await tree.process_frame
		if PREPARED_SCENES[index] == _target:
			_built = scene
		else:
			tree.root.remove_child(scene)
			scene.free()
			await tree.process_frame
			if workspace != null:
				var held: Array = workspace.get("research_notices")
				held.clear()
				held.append_array(notices)
		set_inside(float(index + 1) / count)
	return {"ok": true}


## The scene's shown 3D things, hidden, in groups of one material each.
func _hide_by_material(scene: Node) -> Array:
	var groups: Dictionary = {}
	for thing: GeometryInstance3D in scene.find_children("*", "GeometryInstance3D", true, false):
		if not thing.visible:
			continue
		var material: Material = thing.material_override
		var mesh: Mesh = null
		if thing is MeshInstance3D:
			mesh = (thing as MeshInstance3D).mesh
		elif thing is MultiMeshInstance3D and (thing as MultiMeshInstance3D).multimesh != null:
			mesh = (thing as MultiMeshInstance3D).multimesh.mesh
		if material == null and mesh != null and mesh.get_surface_count() > 0:
			material = mesh.surface_get_material(0)
		if not groups.has(material):
			groups[material] = []
		groups[material].append(thing)
		thing.visible = false
	return groups.values()


func _build() -> void:
	layer = 100
	shade = ColorRect.new()
	shade.name = "LoadingShade"
	shade.color = BACKGROUND
	shade.mouse_filter = Control.MOUSE_FILTER_STOP
	shade.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	shade.theme = preload("res://themes/instrument.tres")
	add_child(shade)
	var focus := shade.get_viewport().gui_get_focus_owner()
	if focus != null:
		focus.release_focus()
	var center := CenterContainer.new()
	center.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	shade.add_child(center)
	var column := VBoxContainer.new()
	column.name = "LoadingColumn"
	column.add_theme_constant_override("separation", 0)
	column.custom_minimum_size.x = 420
	center.add_child(column)
	var title := Label.new()
	title.text = "CHEMIFACTA"
	title.theme_type_variation = "ScreenTitle"
	title.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	column.add_child(title)
	column.add_child(_gap(24))
	sentence = Label.new()
	sentence.name = "LoadingSentence"
	sentence.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	sentence.add_theme_font_size_override("font_size", 14)
	sentence.add_theme_color_override("font_color", Color("E4EAF1"))
	column.add_child(sentence)
	column.add_child(_gap(8))
	bar = ProgressBar.new()
	bar.name = "LoadingBar"
	bar.show_percentage = false
	bar.max_value = 1.0
	bar.step = 0.0
	bar.custom_minimum_size = Vector2(420, 6)
	var track := StyleBoxFlat.new()
	track.bg_color = Color("2E3A48")
	track.set_corner_radius_all(3)
	var fill := StyleBoxFlat.new()
	fill.bg_color = Color("3BC4B0")
	fill.set_corner_radius_all(3)
	bar.add_theme_stylebox_override("background", track)
	bar.add_theme_stylebox_override("fill", fill)
	column.add_child(bar)
	percent = Label.new()
	percent.name = "LoadingPercent"
	percent.theme_type_variation = "MonoLabel"
	percent.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
	percent.add_theme_font_size_override("font_size", 12)
	percent.add_theme_color_override("font_color", Color("93A1B0"))
	percent.text = "0 %"
	column.add_child(percent)


func _gap(height: int) -> Control:
	var gap := Control.new()
	gap.custom_minimum_size.y = height
	return gap
