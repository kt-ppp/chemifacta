extends SceneTree
## PET1b.1 screenshots (1280x720) of the petroleum section and the map's oil
## marks, played with the real native session on the sandbox planet: a party
## to the plateau (region 6), a factory site there, observations, two
## geological maps, a short dry borehole, a borehole into the oil, a well and a
## pit. Every step is a player operation; the points come from the ground
## truth of this planet (test only, as in the W3 test).
## Run with tools/capture-pet1b.sh (an output folder as the argument).

const W2 = preload("res://tests/w2_fixture.gd")
const W3 = preload("res://tests/w3_fixture.gd")
## Test only: region 6 of the sandbox planet (seed 8141).
const SEEP := Vector2(30030, 9530)
const SHALE := Vector2(35500, 10250)
const OIL_RING := Vector2(31728, 10750)
## A barren anticline near the city (it looks like any other on a map).
const SOUTH_FOLD := Vector2(19750, 36000)
## Away from every anticline.
const NOWHERE := Vector2(26000, 14000)

var checks := 0
var failures := 0
var output := ""
var shots: Array[String] = []
var sandbox: Node
var regions: Node


func _initialize() -> void:
	call_deferred("run")


func check(value: bool, message: String) -> bool:
	checks += 1
	if not value:
		failures += 1
		printerr("FAIL: PET1B " + message)
	return value


func settle(frames: int = 6) -> void:
	for index in range(frames): await process_frame


func panel() -> VBoxContainer:
	return current_scene.petroleum_panel


func button(node_name: String) -> Button:
	return panel().find_child(node_name, true, false) as Button


func press(node_name: String) -> void:
	var target := button(node_name)
	if check(target != null and target.is_visible_in_tree() and not target.disabled, "button " + node_name):
		target.pressed.emit()
	await settle()


func visible_text(node: Node) -> String:
	var text := ""
	if node is CanvasItem and not (node as CanvasItem).visible: return ""
	if node is Label: text += (node as Label).text + "\n"
	elif node is Button: text += (node as Button).text + "\n"
	for child in node.get_children(): text += visible_text(child)
	return text


func scroller(control: Control) -> ScrollContainer:
	var node: Node = control.get_parent()
	while node != null and not node is ScrollContainer: node = node.get_parent()
	return node as ScrollContainer


## Scroll the right column so that `control` is at its top.
func to_top(control: Control) -> void:
	await settle()
	var scroll := scroller(control)
	scroll.scroll_vertical += int(control.global_position.y - scroll.global_position.y) - 6
	await settle()


## The first visible label of the section with text beginning `prefix`.
func line(prefix: String) -> Label:
	for node: Node in panel().find_children("*", "Label", true, false):
		var label := node as Label
		if label.is_visible_in_tree() and label.text.begins_with(prefix):
			return label
	return null


func shot(name: String) -> void:
	await settle()
	var text := visible_text(current_scene)
	for token in ["TODO", "pet.", "RUST_"]:
		check(not text.contains(token), "%s shows no internal text %s" % [name, token])
	await RenderingServer.frame_post_draw
	var file := "pet1b-%s.png" % name
	check(root.get_texture().get_image().save_png(output.path_join(file)) == OK, "save " + file)
	shots.append(file)
	print("PET1B capture: ", file)


func select(at: Vector2) -> void:
	current_scene.select_position(at)
	await settle()


func days(count: int) -> void:
	check(W2.advance_until(sandbox, int(sandbox.state().day) + count), "advance %d days" % count)
	await settle()


func hole(id: int) -> Dictionary:
	for item: Dictionary in panel().data.get("known", {}).get("holes", []):
		if int(item.id) == id:
			return item
	return {}


## Advance until borehole `id` reaches `state`.
func until_hole(id: int, state: String, limit: int) -> void:
	for index in range(limit):
		if str(hole(id).get("state", "")) == state: return
		await days(1)
	check(false, "borehole %d never became %s: %s" % [id, state, str(hole(id))])


func run() -> void:
	var arguments := OS.get_cmdline_user_args()
	if arguments.is_empty():
		printerr("FAIL: PET1B an output folder is required")
		quit(1)
		return
	output = arguments[0]
	root.size = Vector2i(1280, 720)
	sandbox = root.get_node("SandboxWorkspace")
	regions = root.get_node("RegionWorkspace")
	check(sandbox.start_new().get("ok", false), "new sandbox")
	check(sandbox.borrow_loan("long").get("ok", false), "a long loan")
	check(sandbox.send_expedition(6).get("ok", false), "a party to the plateau")
	check(W3.finish_expeditions(sandbox, [6]), "its report")
	check(sandbox.establish_base(6, "factory_site").get("ok", false), "a factory site on the plateau")
	check(regions.set_region(6).get("ok", false), "show the plateau")
	check(change_scene_to_file("res://scenes/region_map.tscn") == OK, "open the map")
	await settle()
	current_scene.set_mode("resources")
	await select(SEEP)
	check(panel().visible, "the oil section in the resource survey mode")
	await to_top(panel())
	await shot("panel")

	# Observations at the seep and the shale outcrop; maps over the seep and
	# the southern anticline.
	await press("PetroleumObserve")
	await press("PetroleumMapButton")
	await select(SHALE)
	await press("PetroleumObserve")
	await select(SOUTH_FOLD)
	await press("PetroleumMapButton")
	var waiting: int = int(panel().data.get("analysis_days", 2))
	await days(waiting)
	await select(SHALE)
	await to_top(panel())
	await shot("observation-outcrop")
	await select(SEEP)
	await to_top(line(tr("pet.note.header").split("%s")[0]))
	await shot("observation-seep")
	await days(int(panel().data.mapping.days))
	await select(SEEP)
	await to_top(line(tr("pet.map.header").split("%s")[0]))
	await shot("geological-map")

	# A short borehole away from every anticline, then one into the oil.
	await select(NOWHERE)
	panel().depth_spin.value = 60
	await settle()
	await press("PetroleumDrillStart")
	await select(OIL_RING)
	panel().depth_spin.value = 600
	await settle()
	await to_top(panel().find_child("PetroleumDrillDepth", true, false).get_parent())
	await shot("drill-quote")
	await press("PetroleumDrillStart")
	await days(40)
	await to_top(line(tr("pet.hole.line").split("%d")[0]))
	await shot("drilling")
	await until_hole(2, "reported", 400)
	await until_hole(1, "reported", 400)
	check(str(hole(1).get("result", "")) == "dry", "the short hole is dry: " + str(hole(1)))
	check(str(hole(2).get("result", "")) == "oil", "the ring hole strikes oil: " + str(hole(2)))
	await to_top(line(tr("pet.hole.line").split("%d")[0]))
	await shot("drill-result")
	await press("PetroleumWellBuild2")
	await days(10)
	await to_top(line(tr("pet.hole.line").split("%d")[0]))
	await shot("well")
	check(panel().data.get("wells", []).size() == 1, "one well")

	# The map's marks while the outcrop is still shown, then with a pit.
	await select(Vector2(8000, 8000))
	await to_top(current_scene.legend.get_parent().get_child(current_scene.legend.get_index() - 1))
	await shot("map-marks-outcrop")
	await select(SHALE)
	await to_top(line(tr("pet.pit.heading")))
	await press("PetroleumPitBuild1")
	await days(10)
	await to_top(line(tr("pet.pit.heading")))
	await shot("pit")
	await select(Vector2(8000, 8000))
	await to_top(current_scene.legend.get_parent().get_child(current_scene.legend.get_index() - 1))
	await shot("map-marks")
	check(current_scene.legend.text.contains(tr("pet.map.legend")), "the legend names the oil marks")
	await _zoom("map-marks-zoom", Vector2(32800, 10800), 4300.0)
	check(sandbox.planet_audit().get("balanced", false), "planet balance")
	print("PET1B CAPTURE PASS %d checks, %d shots" % [checks, shots.size()] if failures == 0 else "FAIL: PET1B %d/%d" % [failures, checks])
	quit(0 if failures == 0 else 1)


## The part of the map around `center` (`half` metres to each side, half that
## up and down), enlarged six times (pixels as drawn), to judge the marks.
func _zoom(name: String, center: Vector2, half: float) -> void:
	await settle()
	await RenderingServer.frame_post_draw
	var map: Control = current_scene.map
	var low: Vector2 = map.get_global_transform() * map._screen(center - Vector2(half, half * 0.5))
	var high: Vector2 = map.get_global_transform() * map._screen(center + Vector2(half, half * 0.5))
	var image := root.get_texture().get_image().get_region(Rect2i(Vector2i(low), Vector2i(high - low)))
	image.resize(image.get_width() * 6, image.get_height() * 6, Image.INTERPOLATE_NEAREST)
	var file := "pet1b-%s.png" % name
	check(image.save_png(output.path_join(file)) == OK, "save " + file)
	shots.append(file)
	print("PET1B capture: ", file, " ", image.get_size())
