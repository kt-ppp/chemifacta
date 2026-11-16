extends SceneTree
## Smoke and capture test for GUIDE1 (onboarding handbook panel).

const EXPECTED_KEYS := [
	"sandbox_bar.navigation.guide",
	"guide_panel.title",
	"guide_panel.close",
	"guide_panel.section_1.heading",
	"guide_panel.section_1.body",
	"guide_panel.section_2.heading",
	"guide_panel.section_2.body",
	"guide_panel.section_3.heading",
	"guide_panel.section_3.body",
	"guide_panel.section_4.heading",
	"guide_panel.section_4.body",
	"guide_panel.section_5.heading",
	"guide_panel.section_5.body",
	"guide_panel.section_6.heading",
	"guide_panel.section_6.body",
]

var checks := 0
var failed := false
var screenshot_dir := ""


func _initialize() -> void:
	var timeout := float(OS.get_environment("GODOT_TEST_TIMEOUT_SECONDS"))
	if timeout <= 0.0:
		timeout = 240.0
	create_timer(timeout).timeout.connect(func():
		printerr("FAIL: GUIDE1 test timed out")
		quit(1)
	)
	call_deferred("_run")


func check(cond: bool, message: String) -> bool:
	checks += 1
	if not cond:
		failed = true
		printerr("FAIL: GUIDE1 " + message)
	return cond


func _frames(count: int = 4) -> void:
	for _i in range(count):
		await process_frame


func _load_csv_catalog() -> Dictionary:
	var catalog := {}
	var file := FileAccess.open("res://text/ja.csv", FileAccess.READ)
	if file == null:
		check(false, "open res://text/ja.csv")
		return catalog
	var is_header := true
	while not file.eof_reached():
		var row := file.get_csv_line()
		if is_header:
			is_header = false
			continue
		if row.size() >= 2 and not row[0].is_empty():
			catalog[row[0]] = row[1]
	return catalog


func _find_button(root_node: Node, label_text: String) -> Button:
	if root_node is Button and (root_node as Button).is_visible_in_tree():
		if (root_node as Button).text == label_text:
			return root_node as Button
	for child in root_node.get_children():
		var hit := _find_button(child, label_text)
		if hit != null:
			return hit
	return null


func _find_line_edit(root_node: Node) -> LineEdit:
	if root_node is LineEdit and (root_node as LineEdit).is_visible_in_tree():
		return root_node as LineEdit
	for child in root_node.get_children():
		var hit := _find_line_edit(child)
		if hit != null:
			return hit
	return null


func _scan_visible_text(node: Node, out_texts: Array[String]) -> void:
	if node is Control and not (node as Control).is_visible_in_tree():
		return
	var text_val := ""
	if node is Label:
		text_val = (node as Label).text
	elif node is Button:
		text_val = (node as Button).text
	elif node is RichTextLabel:
		text_val = (node as RichTextLabel).text
	if not text_val.is_empty():
		out_texts.append(text_val)
		var lower := text_val.to_lower()
		check(not lower.contains("todo"), "no TODO in visible text: " + text_val)
		check(not text_val.contains("{") and not text_val.contains("}"), "no braces placeholder in visible text: " + text_val)
		check(not text_val.contains("%s") and not text_val.contains("%d") and not text_val.contains("%f"), "no printf placeholder in visible text: " + text_val)
		check(not text_val.contains("guide_panel.") and not text_val.contains("sandbox_bar.") and not text_val.contains("RUST_"), "no internal key in visible text: " + text_val)
		check(not text_val.contains("???"), "no placeholder question marks in visible text: " + text_val)
	for child in node.get_children():
		_scan_visible_text(child, out_texts)


func _check_bounds(node: Node, max_w: float = 1281.0, max_h: float = 721.0) -> void:
	if node is Control and (node as Control).is_visible_in_tree():
		var in_scroll := false
		var ancestor := node.get_parent()
		while ancestor != null:
			if ancestor is ScrollContainer:
				in_scroll = true
				break
			ancestor = ancestor.get_parent()
		if not in_scroll:
			var rect: Rect2 = (node as Control).get_global_rect()
			check(rect.position.x >= -1.0 and rect.position.y >= -1.0 and rect.end.x <= max_w and rect.end.y <= max_h,
				"bounds %s %s" % [str(node.get_path()), str(rect)])
	for child in node.get_children():
		_check_bounds(child, max_w, max_h)


func _capture_png(filename: String) -> void:
	if screenshot_dir.is_empty() or DisplayServer.get_name() == "headless":
		return
	await _frames(4)
	await RenderingServer.frame_post_draw
	var path := screenshot_dir.path_join(filename)
	var err := root.get_texture().get_image().save_png(path)
	check(err == OK, "save screenshot " + path)
	print("Screenshot: " + path)


func _verify_panel_contents_and_layout(catalog: Dictionary, layer: CanvasLayer) -> void:
	check(layer != null, "guide panel layer exists")
	if layer == null:
		return
	var panel: PanelContainer = layer.get_node_or_null("GuidePanel") as PanelContainer
	check(panel != null and panel.visible, "GuidePanel is a visible PanelContainer")
	if panel == null:
		return
	check(panel.theme != null and panel.theme.resource_path == "res://themes/instrument.tres", "uses instrument.tres theme")
	check(absf(panel.size.x - 640.0) <= 2.0, "panel width ~640 px, got " + str(panel.size.x))

	var rect := panel.get_global_rect()
	var center_x := rect.position.x + rect.size.x * 0.5
	check(absf(center_x - 640.0) <= 2.0, "horizontally centered at 640, got " + str(center_x))
	var bar := current_scene.get_node_or_null("SandboxBar") as Control
	if bar != null:
		check(rect.position.y >= bar.get_rect().end.y, "panel positioned below SandboxBar")
	check(rect.end.y <= 721.0, "panel fits within 720px height")

	var title_lbl := panel.find_child("GuideTitle", true, false) as Label
	var close_btn := panel.find_child("CloseGuidePanel", true, false) as Button
	check(title_lbl != null and title_lbl.theme_type_variation == "PanelTitle", "title uses PanelTitle variation")
	check(title_lbl != null and title_lbl.text == catalog["guide_panel.title"], "title matches catalog")
	check(close_btn != null and close_btn.text == catalog["guide_panel.close"], "close button matches catalog")
	if title_lbl != null and close_btn != null:
		check(close_btn.get_global_rect().position.x > title_lbl.get_global_rect().position.x, "close button on right")

	for i in range(1, 7):
		var heading := panel.find_child("GuideHeading_%d" % i, true, false) as Label
		var body := panel.find_child("GuideBody_%d" % i, true, false) as Label
		check(heading != null and heading.theme_type_variation == "SectionTitle", "section %d uses SectionTitle" % i)
		check(heading != null and heading.text == catalog["guide_panel.section_%d.heading" % i], "section %d heading matches catalog" % i)
		check(body != null and body.autowrap_mode != TextServer.AUTOWRAP_OFF, "section %d body wraps" % i)
		check(body != null and body.text == catalog["guide_panel.section_%d.body" % i], "section %d body matches catalog" % i)

	var texts: Array[String] = []
	_scan_visible_text(current_scene, texts)
	check(texts.has(catalog["guide_panel.title"]), "title scanned in visible tree")
	_check_bounds(current_scene)


func _run() -> void:
	var args := OS.get_cmdline_user_args()
	if not args.is_empty():
		screenshot_dir = args[0]
	if not screenshot_dir.is_empty() and DisplayServer.get_name() != "headless":
		Input.warp_mouse(Vector2(1270, 710))

	var bar_script: Script = load("res://scripts/sandbox_bar.gd")
	var guide_script: Script = load("res://scripts/guide_panel.gd")
	var m14_fixture: Script = load("res://tests/m14_fixture.gd")

	root.size = Vector2i(1280, 720)
	var catalog := _load_csv_catalog()
	for key in EXPECTED_KEYS:
		check(catalog.has(key) and not str(catalog[key]).is_empty(), "catalog has " + key)
		check(str(TranslationServer.translate(key)) == str(catalog[key]), "TranslationServer matches catalog for " + key)

	# 1. Start from title screen -> "はじめから" -> naming screen -> start
	if not check(change_scene_to_file("res://scenes/title.tscn") == OK, "open title"):
		quit(1)
		return
	await _frames(4)
	var new_game_btn := _find_button(current_scene, tr("title.show_title.button"))
	if not check(new_game_btn != null, "found start new game button on title"):
		quit(1)
		return
	new_game_btn.pressed.emit()
	await _frames(4)
	var name_input := _find_line_edit(current_scene)
	check(name_input != null, "naming LineEdit visible")
	var start_confirm_btn := _find_button(current_scene, tr("institution.name.start"))
	if not check(start_confirm_btn != null, "found start confirm button"):
		quit(1)
		return
	start_confirm_btn.pressed.emit()
	await _frames(6)

	# 2. Region loads and handbook opens automatically ONCE
	if not check(current_scene != null and current_scene.scene_file_path == "res://scenes/region.tscn", "landed on region scene"):
		quit(1)
		return
	var bar := current_scene.get_node_or_null("SandboxBar")
	if not check(bar != null, "SandboxBar exists on region"):
		quit(1)
		return
	var guide_btn := bar.get("guide_button") as Button
	check(guide_btn != null, "guide_button exists on SandboxBar")
	if guide_btn != null:
		check(guide_btn.text == catalog["sandbox_bar.navigation.guide"], "guide button text matches catalog")
		check(guide_btn.toggle_mode, "guide button uses toggle_mode like nav buttons")
		check(guide_btn.button_pressed, "guide button is pressed while auto-opened")
		var ledger_btn := bar.navigation_buttons.get("ledger") as Button
		var title_btn := bar.navigation_buttons.get("title") as Button
		check(ledger_btn != null and title_btn != null, "ledger and title nav buttons exist")
		if ledger_btn != null and title_btn != null:
			check(guide_btn.get_parent() == ledger_btn.get_parent() and guide_btn.get_parent() == title_btn.get_parent(), "same navigation container")
			check(ledger_btn.get_index() + 1 == guide_btn.get_index(), "guide sits right after ledger")
			check(guide_btn.get_index() + 1 == title_btn.get_index(), "guide sits right before title")

	var layer: CanvasLayer = guide_script.find_in(current_scene)
	_verify_panel_contents_and_layout(catalog, layer)
	await _capture_png("guide1-handbook.png")

	# Check resize re-centering when virtual viewport size changes (e.g. 1600x900)
	root.content_scale_size = Vector2i(1600, 900)
	await _frames(4)
	if layer != null and is_instance_valid(layer):
		var resized_panel := layer.get_node_or_null("GuidePanel") as PanelContainer
		if resized_panel != null:
			var resized_center := resized_panel.get_global_rect().position.x + resized_panel.size.x * 0.5
			check(absf(resized_center - 800.0) <= 2.0, "re-centers on resize to 1600x900, got " + str(resized_center))
			check(absf(resized_panel.size.x - 640.0) <= 2.0, "keeps ~640 px width on resize")
	root.content_scale_size = Vector2i(1280, 720)
	await _frames(4)

	# 3. Close via close button
	if layer != null and is_instance_valid(layer):
		var close_btn := layer.find_child("CloseGuidePanel", true, false) as Button
		check(close_btn != null, "close button found")
		if close_btn != null:
			close_btn.pressed.emit()
	await _frames(3)
	check(not guide_script.is_open(current_scene), "closed after pressing close button")
	check(guide_btn != null and not guide_btn.button_pressed, "guide button unpressed after closing")
	await _capture_png("guide1-region-closed.png")

	# 4. Returning to region does NOT re-open automatically
	if bar != null and bar.navigation_buttons.has("orders"):
		(bar.navigation_buttons["orders"] as Button).pressed.emit()
	await _frames(5)
	check(current_scene.scene_file_path == "res://scenes/orders.tscn", "navigated to orders")
	check(not guide_script.is_open(current_scene), "guide stays closed on orders")
	var orders_bar := current_scene.get_node_or_null("SandboxBar")
	if orders_bar != null and orders_bar.navigation_buttons.has("region"):
		(orders_bar.navigation_buttons["region"] as Button).pressed.emit()
	await _frames(5)
	check(current_scene.scene_file_path == "res://scenes/region.tscn", "navigated back to region")
	check(not guide_script.is_open(current_scene), "does not auto-open on returning to region")

	# 5. Save -> return to title -> Continue ("つづきから") -> must NOT auto-open
	check(bar_script.invoke(current_scene, "save_workspace").get("ok", false), "save workspace succeeds")
	var reg_bar := current_scene.get_node_or_null("SandboxBar")
	if reg_bar != null and reg_bar.navigation_buttons.has("title"):
		(reg_bar.navigation_buttons["title"] as Button).pressed.emit()
	await _frames(4)
	check(current_scene.scene_file_path == "res://scenes/title.tscn", "returned to title")
	var continue_btn := _find_button(current_scene, tr("title.show_title.button_2"))
	check(continue_btn != null and not continue_btn.disabled, "found enabled continue button")
	if continue_btn != null:
		continue_btn.pressed.emit()
	await _frames(6)
	check(current_scene.scene_file_path == "res://scenes/region.tscn", "continue opens region")
	check(not guide_script.is_open(current_scene), "continue does not auto-open guide")

	# 6. Open via button on bar, close via Esc (and also verify on facility screen so Esc doesn't conflict)
	var after_continue_bar := current_scene.get_node_or_null("SandboxBar")
	check(after_continue_bar != null, "SandboxBar present after continue")
	if after_continue_bar != null:
		var btn := after_continue_bar.get("guide_button") as Button
		check(btn != null and not btn.button_pressed, "guide button initially unpressed after continue")
		if btn != null:
			btn.pressed.emit()
	await _frames(4)
	check(guide_script.is_open(current_scene), "button opens guide panel")
	var esc_event := InputEventKey.new()
	esc_event.keycode = KEY_ESCAPE
	esc_event.physical_keycode = KEY_ESCAPE
	esc_event.pressed = true
	root.push_input(esc_event)
	await _frames(3)
	check(not guide_script.is_open(current_scene), "Esc closes guide panel")
	if after_continue_bar != null:
		var btn := after_continue_bar.get("guide_button") as Button
		check(btn != null and not btn.button_pressed, "guide button unpressed after Esc")

	# Also check Esc on facility screen
	if after_continue_bar != null and after_continue_bar.navigation_buttons.has("facility"):
		(after_continue_bar.navigation_buttons["facility"] as Button).pressed.emit()
	await _frames(5)
	check(current_scene.scene_file_path == "res://scenes/facility.tscn", "navigated to facility")
	var fac_bar := current_scene.get_node_or_null("SandboxBar")
	if fac_bar != null:
		(fac_bar.get("guide_button") as Button).pressed.emit()
	await _frames(4)
	check(guide_script.is_open(current_scene), "guide opens on facility")
	var fac_esc := InputEventKey.new()
	fac_esc.keycode = KEY_ESCAPE
	fac_esc.pressed = true
	root.push_input(fac_esc)
	await _frames(3)
	check(not guide_script.is_open(current_scene), "Esc closes guide on facility")

	# 7. Verify vertical scrolling when content is tall or viewport is short
	if fac_bar != null and fac_bar.navigation_buttons.has("region"):
		(fac_bar.navigation_buttons["region"] as Button).pressed.emit()
	await _frames(5)
	var scroll_bar_host := current_scene.get_node_or_null("SandboxBar")
	if scroll_bar_host != null:
		(scroll_bar_host.get("guide_button") as Button).pressed.emit()
	await _frames(4)
	var scroll_layer: CanvasLayer = guide_script.find_in(current_scene)
	check(scroll_layer != null, "re-opened guide for scroll test")
	if scroll_layer != null:
		for extra in range(1, 8):
			scroll_layer.call("add_extra_section_for_test", "Extra %d" % extra, "Long content repeated to exceed viewport height cleanly.")
		await _frames(3)
		var gpanel := scroll_layer.get_node_or_null("GuidePanel") as PanelContainer
		var gscroll := scroll_layer.find_child("GuideScroll", true, false) as ScrollContainer
		check(gpanel != null and gpanel.get_global_rect().end.y <= 721.0, "tall guide panel clamped within viewport height")
		if gscroll != null:
			var vbar := gscroll.get_v_scroll_bar()
			check(vbar != null and vbar.max_value > vbar.page, "vertical scrollbar active for tall content")
			gscroll.scroll_vertical = int(vbar.max_value)
			await _frames(2)
			check(gscroll.scroll_vertical > 0, "scroll_vertical advances when content overflows")
		var close_after_scroll := scroll_layer.find_child("CloseGuidePanel", true, false) as Button
		if close_after_scroll != null:
			close_after_scroll.pressed.emit()
		await _frames(2)

	# 8. Verify top bar still fits within 1280 px even when arrears indicator is active (on ledger like M14)
	var pre_arrears_bar := current_scene.get_node_or_null("SandboxBar")
	if pre_arrears_bar != null and pre_arrears_bar.navigation_buttons.has("ledger"):
		(pre_arrears_bar.navigation_buttons["ledger"] as Button).pressed.emit()
	await _frames(4)
	check(current_scene.scene_file_path == "res://scenes/ledger.tscn", "navigated to ledger for arrears check")
	var arrears: RefCounted = m14_fixture.arrears_session()
	check(arrears != null, "created arrears session")
	if arrears != null:
		var sandbox_ws := root.get_node_or_null("SandboxWorkspace")
		var original_session: Variant = sandbox_ws.session
		sandbox_ws.session = arrears
		sandbox_ws.changed.emit()
		await _frames(3)
		var check_bar := current_scene.get_node_or_null("SandboxBar")
		if check_bar != null:
			var arrears_label := check_bar.find_child("SandboxArrears", true, false) as Control
			check(arrears_label != null and arrears_label.visible, "arrears indicator visible on bar")
			_check_bounds(check_bar)
		sandbox_ws.session = original_session
		sandbox_ws.changed.emit()
		await _frames(2)

	if failed:
		quit(1)
		return
	print("GUIDE1 PASS (%d checks)" % checks)
	quit(0)
