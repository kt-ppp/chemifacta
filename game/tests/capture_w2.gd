extends SceneTree
## W2 review captures at 1280x720: the planet map (rumours only; surveyed and
## established regions with freight and a survey party), the region panel in
## its three stages, the send dialog, the freight table and the ledger with
## region names. Visible texts are written to w2-text.json and scanned for
## internal names and unfilled placeholders.
const W2 = preload("res://tests/w2_fixture.gd")
const SIZE := Vector2i(1280, 720)
var output := ""
var failed := false
var shots: Array = []
var texts := {}
var findings: Array = []
var sandbox: Node
var region: Node
var _internal := RegEx.create_from_string("\\b[a-z]+_[a-z_]+\\b|\\{[^{}]*\\}|%[sd]|planet\\.|RUST_")


func _initialize() -> void:
	call_deferred("run")


func fail(message: String) -> void:
	failed = true
	printerr("FAIL: W2 capture " + message)


func frames(count: int = 8) -> void:
	for _frame in range(count):
		await process_frame


func screen(scene: String) -> void:
	if change_scene_to_file("res://scenes/" + scene + ".tscn") != OK:
		fail("open " + scene)
	await frames()


func capture(name: String) -> void:
	await frames(6)
	await RenderingServer.frame_post_draw
	var file := "w2-%s.png" % name
	if root.get_texture().get_image().save_png(output.path_join(file)) != OK:
		fail("save " + file)
	shots.append(file)
	var lines: Array[String] = []
	_collect(root, lines)
	texts[name] = lines
	for text in lines:
		for found in _internal.search_all(text):
			findings.append({"shot": name, "found": found.get_string(), "text": text})
	print("W2 capture: ", file)


func _collect(node: Node, lines: Array[String]) -> void:
	if node is CanvasItem and not node.is_visible_in_tree():
		return
	if node is Label or node is Button:
		if not node.text.is_empty():
			lines.append(node.text)
	elif node is OptionButton:
		lines.append(node.text)
	elif node is AcceptDialog and node.visible:
		lines.append(node.title)
	for child in node.get_children():
		_collect(child, lines)


func run() -> void:
	var arguments := OS.get_cmdline_user_args()
	output = arguments[0] if not arguments.is_empty() else ProjectSettings.globalize_path("user://")
	root.size = SIZE
	sandbox = root.get_node("SandboxWorkspace")
	region = root.get_node("RegionWorkspace")
	if not sandbox.start_new().get("ok", false): fail("start"); return finish()
	await screen("planet")
	await capture("map-rumor")
	current_scene.select_region(2)
	await capture("panel-rumor")
	if not sandbox.borrow_loan("medium").get("ok", false): fail("loan")
	for number in [2, 3, 4]:
		if not sandbox.send_expedition(number).get("ok", false): fail("expedition %d" % number)
	if not W2.factory(sandbox, region).get("ok", false): fail("factory"); return finish()
	var arrival := int(W2.region(sandbox.planet_state(), 2).expedition.arrival_day)
	if not W2.advance_until(sandbox, arrival): fail("advance to report"); return finish()
	await screen("planet")
	current_scene.select_region(3)
	await capture("panel-surveyed")
	current_scene.select_region(2)
	(current_scene.find_child("BaseCard_factory_site", true, false) as Button).pressed.emit()
	(current_scene.find_child("EstablishBase", true, false) as Button).pressed.emit()
	await frames()
	current_scene.select_region(1)
	var dialog: ConfirmationDialog = current_scene.open_send_dialog(1)
	await frames()
	var amount := dialog.find_child("ShipAmount", true, false) as SpinBox
	amount.value = 40.0
	await capture("send-dialog")
	dialog.confirmed.emit()
	dialog.hide()
	await frames()
	var soda := W2.source(W2.region(sandbox.planet_state(), 1), "soda_ash")
	if not sandbox.advance_days(4).get("ok", false): fail("advance freight")
	if not sandbox.send_shipment(1, 2, "road", str(soda.source), 15.0).get("ok", false): fail("second lot")
	await screen("planet")
	current_scene.select_region(2)
	await capture("map-progress")
	await capture("transit")
	current_scene.select_region(1)
	await capture("panel-established")
	await screen("ledger")
	await capture("ledger")
	finish()


func finish() -> void:
	var file := FileAccess.open(output.path_join("w2-text.json"), FileAccess.WRITE)
	if file != null:
		file.store_string(JSON.stringify({"shots": shots, "texts": texts, "findings": findings}, "  "))
		file.close()
	if not findings.is_empty():
		print("W2 capture findings: ", JSON.stringify(findings))
	print("W2 CAPTURE PASS" if not failed else "FAIL: W2 capture")
	quit(0 if not failed else 1)
