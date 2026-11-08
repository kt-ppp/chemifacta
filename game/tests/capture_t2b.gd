extends SceneTree
## T2b layout review: real screens at 1280x720 and 1600x900, with a scan of
## every visible single-line text that is wider than its box (trimmed with
## "…" or clipped) and every control outside the window outside a scroll.
## Output: PNGs and t2b-layout.json in the given directory.
const NotebookFixture = preload("res://tests/notebook_fixture.gd")
const Fixture = preload("res://tests/m14_fixture.gd")
const SIZES := [Vector2i(1280, 720), Vector2i(1600, 900)]
var output := ""
var failed := false
var findings: Array = []
var shots: Array = []
var sandbox: Node
var region: Node


func _initialize() -> void:
	call_deferred("run")


func fail(message: String) -> void:
	failed = true
	printerr("FAIL: T2B capture " + message)


func frames(count: int = 8) -> void:
	for _frame in range(count):
		await process_frame


func screen(scene: String) -> void:
	if change_scene_to_file("res://scenes/" + scene + ".tscn") != OK:
		fail("open " + scene)
	await frames()


## Capture the current state at both sizes and scan it at each size.
func capture(name: String) -> void:
	for size: Vector2i in SIZES:
		root.size = size
		await frames(6)
		await RenderingServer.frame_post_draw
		var file := "t2b-%s-%dx%d.png" % [name, size.x, size.y]
		if root.get_texture().get_image().save_png(output.path_join(file)) != OK:
			fail("save " + file)
		shots.append(file)
		_scan(root, name, size, true)
	root.size = SIZES[0]
	await frames(2)


func _in_scroll(node: Node) -> bool:
	var ancestor := node.get_parent()
	while ancestor != null:
		if ancestor is ScrollContainer: return true
		ancestor = ancestor.get_parent()
	return false


func _add(name: String, size: Vector2i, node: Control, kind: String, text: String, needed: float, available: float) -> void:
	var entry := {"screen": name, "window": "%dx%d" % [size.x, size.y], "kind": kind, "path": str(node.get_path()), "text": text, "needed_px": snappedf(needed, 0.1), "available_px": snappedf(available, 0.1), "tooltip_has_text": node.tooltip_text.contains(text)}
	for existing: Dictionary in findings:
		if existing.screen == name and existing.window == entry.window and existing.path == entry.path and existing.kind == kind: return
	findings.append(entry)


func _text_width(node: Control, text: String, font_name: String = "font", size_name: String = "font_size") -> float:
	var font := node.get_theme_font(font_name)
	var font_size := node.get_theme_font_size(size_name)
	var widest := 0.0
	for line in text.split("\n"):
		widest = maxf(widest, font.get_string_size(line, HORIZONTAL_ALIGNMENT_LEFT, -1, font_size).x)
	return widest


func _scan(node: Node, name: String, size: Vector2i, in_root: bool) -> void:
	if node is CanvasItem and not (node as CanvasItem).is_visible_in_tree(): return
	if node is Window and node != root:
		in_root = false
	if node is Label:
		var label := node as Label
		if label.autowrap_mode == TextServer.AUTOWRAP_OFF and not label.text.is_empty() and (label.clip_text or label.text_overrun_behavior != TextServer.OVERRUN_NO_TRIMMING):
			var style := label.get_theme_stylebox("normal")
			var available := label.size.x - (style.get_minimum_size().x if style != null else 0.0)
			var needed := _text_width(label, label.text)
			if needed > available + 1.0: _add(name, size, label, "label_trimmed", label.text, needed, available)
	elif node is Button:
		var button := node as Button
		if not button.text.is_empty() and button.autowrap_mode == TextServer.AUTOWRAP_OFF and (button.clip_text or button.text_overrun_behavior != TextServer.OVERRUN_NO_TRIMMING):
			var style := button.get_theme_stylebox("normal")
			var available := button.size.x - (style.get_minimum_size().x if style != null else 0.0)
			if button.icon != null: available -= button.icon.get_width() + button.get_theme_constant("h_separation")
			if node is OptionButton: available -= button.get_theme_icon("arrow").get_width() + button.get_theme_constant("arrow_margin")
			var needed := _text_width(button, button.text)
			if needed > available + 1.0: _add(name, size, button, "button_trimmed", button.text, needed, available)
	elif node is LineEdit:
		var line := node as LineEdit
		if line.text.is_empty() and not line.placeholder_text.is_empty():
			var style := line.get_theme_stylebox("normal")
			var available := line.size.x - (style.get_minimum_size().x if style != null else 0.0)
			var needed := _text_width(line, line.placeholder_text)
			if needed > available + 1.0: _add(name, size, line, "placeholder_clipped", line.placeholder_text, needed, available)
	if in_root and node is Control and not _in_scroll(node):
		# Canvas units: the stretch mode keeps the 1280x720 layout at any size.
		var rect: Rect2 = (node as Control).get_global_rect()
		if rect.position.x < -1 or rect.position.y < -1 or rect.end.x > 1281 or rect.end.y > 721:
			_add(name, size, node, "outside_window", (node as Control).get_class(), rect.end.x, 1280)
	for child in node.get_children():
		_scan(child, name, size, in_root)


## Show a candidate message in a status/error label and capture it.
func with_text(label: Label, text: String, name: String) -> void:
	var before := label.text
	label.text = text
	label.tooltip_text = text if label.text_overrun_behavior != TextServer.OVERRUN_NO_TRIMMING else label.tooltip_text
	await capture(name)
	label.text = before


func run() -> void:
	var arguments := OS.get_cmdline_user_args()
	if arguments.is_empty() or DisplayServer.get_name() == "headless":
		fail("requires a graphical display and an output path")
		quit(1)
		return
	output = arguments[0]
	DirAccess.make_dir_recursive_absolute(output)
	root.size = SIZES[0]
	root.content_scale_size = SIZES[0]
	root.gui_embed_subwindows = true
	Input.warp_mouse(Vector2(1270, 710))
	await notebook_screens()
	await sandbox_screens()
	var report := FileAccess.open(output.path_join("t2b-layout.json"), FileAccess.WRITE)
	report.store_string(JSON.stringify({"note": "Scan of single-line texts wider than their box and controls outside 1280x720 canvas units (not in a scroll). Both window sizes use the project stretch mode canvas_items (base 1280x720).", "screenshots": shots, "findings": findings}, "  "))
	report.close()
	print("T2B findings: %d" % findings.size())
	for entry: Dictionary in findings:
		print("  %s %s %s %s need %.0f / %.0f px: %s" % [entry.screen, entry.window, entry.kind, entry.path, entry.needed_px, entry.available_px, str(entry.text).replace("\n", " ⏎ ").left(90)])
	print("T2B CAPTURE PASS" if not failed else "FAIL: T2B capture")
	quit(1 if failed else 0)


func notebook_screens() -> void:
	var workspace: Node = root.get_node("NotebookWorkspace")
	workspace.ensure_sessions()
	workspace.notebook = ClassDB.instantiate("NotebookSession")
	var fixture := NotebookFixture.populate(workspace.notebook)
	if not fixture.get("ok", false):
		fail("notebook fixture " + str(fixture))
		return
	workspace.lab = fixture.labs[2]
	await screen("research_notebook")
	var view: Control = current_scene
	view.selected_records = fixture.graph_record_ids.duplicate()
	view.choose(view._x_axis, "base_volume")
	view.update_graph()
	view.select_record(2)
	view.select_claim(1)
	await capture("notebook")
	view.select_record(2)
	await frames()
	var detail_scroll: ScrollContainer = view.find_child("RecordDetailScroll", true, false)
	if detail_scroll != null: detail_scroll.scroll_vertical = 100000
	await capture("notebook-detail")
	await screen("lab_bench")
	var bench: Control = current_scene
	await capture("bench")
	for key in ["lab_bench.build_header.text", "lab_bench.save_experiment.text"]:
		await with_text(bench.status_label, tr(key), "bench-status-" + key.get_slice(".", 1))
	for key in ["lab_bench.save_experiment.error_3", "lab_bench.save_experiment.error_4", "lab_bench.transfer.error", "lab_bench.transfer.error_2"]:
		bench._show_error(tr(key))
		await capture("bench-error-" + key.get_slice(".", 1) + "-" + key.get_slice(".", 2))
	bench._notebook_forms.record_dialog()
	await capture("bench-record-form")
	await screen("facility")
	var facility: Control = current_scene
	var deadline := Time.get_ticks_msec() + 60000
	while facility.runner != null and Time.get_ticks_msec() < deadline:
		await create_timer(0.05).timeout
	var ids := {}
	for unit: Dictionary in facility.data.layout.units:
		if not ids.has(unit.type): ids[unit.type] = str(unit.id)
	for type in ["purge", "evaporator", "washer"]:
		if ids.has(type):
			facility.select_unit(ids[type])
			await capture("facility-" + type)
			await show_ports(facility)
			await capture("facility-" + type + "-ports")
	if ids.has("evaporator"):
		facility.start_connection()
		facility.select_unit(ids.evaporator)
		facility.port_clicked(ids.evaporator, "out")
		await show_ports(facility)
		await capture("facility-connecting")
	facility.cancel_tool()
	facility.show_balances()
	await capture("facility-balances")
	for child in facility.get_children():
		if child is AcceptDialog:
			for node in child.find_children("*", "ScrollContainer", true, false):
				(node as ScrollContainer).scroll_vertical = 100000
	await capture("facility-balances-end")
	for child in facility.get_children():
		if child is AcceptDialog: child.queue_free()
	await frames()
	# Outside the sandbox the comparison uses its own demo knowledge: the
	# cost chart, the sensitivity heading and the legends are all filled.
	await screen("location_study")
	await frames(12)
	await capture("location-demo")


## Scroll the facility's right panel to the port buttons ("→ 出口" …).
func show_ports(facility: Control) -> void:
	await frames(2)
	var scroll: ScrollContainer = facility.right_rows.get_parent()
	for node in facility.right_rows.find_children("*", "Button", true, false):
		var text := (node as Button).text
		if text.begins_with("→ ") or text.begins_with("← "):
			scroll.scroll_vertical = int((node as Control).global_position.y - facility.right_rows.global_position.y) - 120
			break
	await frames(2)


func sandbox_screens() -> void:
	sandbox = root.get_node("SandboxWorkspace")
	region = root.get_node("RegionWorkspace")
	if not sandbox.start_new().ok:
		fail("sandbox start")
		return
	var salt := Fixture.finish_salt_order(sandbox)
	if not salt.get("ok", false): fail("salt order")
	await screen("research_notebook")
	await capture("sandbox-notebook")
	await screen("lab_bench")
	await capture("sandbox-bench")
	var recovery: GDScript = load("res://scripts/recovery_panel.gd")
	for mode in ["lab", "tower"]:
		var panel: Control = recovery.open(current_scene, mode)
		await capture("recovery-" + mode)
		panel.get_parent().queue_free()
		await frames()
	await screen("facility")
	var facility: Control = current_scene
	var deadline := Time.get_ticks_msec() + 60000
	while facility.runner != null and Time.get_ticks_msec() < deadline:
		await create_timer(0.05).timeout
	await capture("sandbox-facility")
	var panel: Control = recovery.open(facility, "pilot")
	await capture("recovery-pilot")
	panel.get_parent().queue_free()
	await frames()
	await screen("ledger")
	if current_scene.request_loan("long").get("ok", false):
		await capture("ledger-loan")
		current_scene.find_child("LoanBorrowConfirmation", true, false).confirmed.emit()
		await frames()
	var study := Fixture.comparison(region)
	if not study.get("ok", false):
		fail("comparison")
		return
	var id := Fixture.shore_candidate(study)
	if not Fixture.survey_sources(sandbox, region, study).ok: fail("survey sources")
	await screen("location_study")
	var location: Control = current_scene
	location.route.select(2)
	location.refresh()
	location.select_candidate(id)
	await capture("location")
	if location.request_construction().get("ok", false):
		await capture("location-construction")
		var dialog := location.find_child("FactoryConstructionConfirmation", true, false) as ConfirmationDialog
		if dialog != null: dialog.confirmed.emit()
		await frames()
	await screen("region")
	var map_view: Control = current_scene
	for mode in ["terrain", "geology", "water", "resources", "cities", "environment"]:
		map_view.set_display(true)
		map_view.set_mode(mode)
		await capture("region-" + mode)
	for key in ["region_workspace.save_world.message_2", "region_workspace.save_world.message_3", "region_workspace.save_world.message_4"]:
		await with_text(map_view.status, tr(key), "region-status-" + key.get_slice(".", 2))
	# Produce stock for the warehouse rows and the export dialog.
	for day in range(30):
		if Fixture.warehouse_mass(sandbox) > 0.5: break
		if not sandbox.advance_days(1).ok: break
	await frames()
	var inventory: Node = map_view.find_child("RegionalInventory", true, false)
	if inventory != null:
		var scroll := inventory.get_parent()
		while scroll != null and not scroll is ScrollContainer: scroll = scroll.get_parent()
		if scroll != null: scroll.ensure_control_visible(inventory.warehouse_rows)
		await capture("region-inventory")
		if Fixture.warehouse_mass(sandbox) > 0.0 and inventory.sell_export("Na2CO3").get("ok", false):
			await capture("region-export-dialog")
	await screen("orders")
	await capture("orders")
	await screen("ledger")
	await capture("ledger")
