extends SceneTree
## TXT6 (docs/design/txt6-cleanup.md) smoke test and screenshot capture:
## - the texts the design deletes are gone from the catalog (nothing shows them);
## - 「計算の前提」: the title's button opens the page over the screen, its sections and
##   sentences are the catalog's `premises.*` in the order file's order, its page is
##   760 px wide at most, 「閉じる」 closes it; the 「？」 list's last button opens it too.
## With an output directory argument, saves the `txt6-*.png` screenshots.
var Premises: GDScript
var checks := 0
var failures := 0
var output := ""
var shots: Array[String] = []


func _initialize() -> void:
	run.call_deferred()


func check(value: bool, message: String) -> bool:
	checks += 1
	if not value:
		failures += 1
		push_error("FAIL: TXT6 " + message)
		print("FAIL: TXT6 " + message)
	return value


func settle(frames: int = 6) -> void:
	for _i in frames:
		await process_frame


func screen(scene: String) -> void:
	change_scene_to_file("res://scenes/%s.tscn" % scene)
	await settle(12)


func shot(file_name: String) -> void:
	if output.is_empty(): return
	if DisplayServer.get_name() == "headless": return
	await settle(8)
	await RenderingServer.frame_post_draw
	check(root.get_texture().get_image().save_png(output.path_join(file_name)) == OK, "save " + file_name)
	shots.append(file_name)
	print("TXT6 capture: ", file_name)


func run() -> void:
	Premises = load("res://scripts/premises_panel.gd")
	var args := OS.get_cmdline_user_args()
	if not args.is_empty(): output = args[0]
	if not output.is_empty(): DirAccess.make_dir_recursive_absolute(output)
	deleted_texts()
	await premises_from_title()
	await premises_from_advisor()
	if not output.is_empty() and DisplayServer.get_name() != "headless":
		check(shots.size() == 2, "2 TXT6 screenshots (%d)" % shots.size())
	print("CHECKER TXT6 checks=%d failures=%d" % [checks, failures])
	if failures == 0:
		print("TXT6 PASS / %d checks" % checks)
	quit(0 if failures == 0 else 1)


## Every key the edit list deletes has no text any more (the catalog answers with the key).
func deleted_texts() -> void:
	var path := ProjectSettings.globalize_path("res://").path_join("../docs/design/txt6-edits.tsv").simplify_path()
	var list := FileAccess.get_file_as_string(path)
	check(not list.is_empty(), "the edit list is read")
	var count := 0
	for line: String in list.split("\n"):
		var parts := line.split("\t")
		if parts.size() == 2 and parts[1] == "DELETE":
			count += 1
			if not check(str(tr(parts[0])) == parts[0], "no text for " + parts[0]): return
	check(count == 178, "178 deleted keys (%d)" % count)


func visible_text(node: Node) -> String:
	var text := ""
	if node is CanvasItem and not (node as CanvasItem).visible: return ""
	if node is Label: text += (node as Label).text + "\n"
	elif node is Button: text += (node as Button).text + "\n"
	for child: Node in node.get_children():
		text += visible_text(child)
	return text


func page_checks(page: Node, where: String) -> void:
	var sections: Array = Premises.sections()
	check(sections.size() == 10, where + " ten sections (%d)" % sections.size())
	var shown := visible_text(page)
	var sentences := 0
	for section: Dictionary in sections:
		check(shown.contains(tr(str(section.title))), where + " the heading " + str(section.id))
		for key: String in section.keys:
			sentences += 1
			check(str(tr(key)) != key and shown.contains(tr(key)), where + " the sentence " + key)
	check(sentences == 33, where + " 33 sentences (%d)" % sentences)
	check(shown.contains(tr("premises.title")) and shown.contains(tr("premises.close")), where + " the title and the close button")
	var block := page.find_child("PremisesPage", true, false) as Control
	check(block != null and block.size.x <= 760.5, where + " the page is 760 px wide at most")
	var close := page.find_child("PremisesClose", true, false) as Button
	check(close != null and close.get_global_rect().end.x > page.get_viewport().get_visible_rect().size.x - 80.0, where + " the close button is at the top right")


func premises_from_title() -> void:
	await screen("title")
	var title := current_scene
	var open := title.find_child("OpenPremises", true, false) as Button
	if not check(open != null and open.text == tr("premises.title"), "the title's button"): return
	open.pressed.emit()
	await settle(8)
	var page := title.get_node_or_null("PremisesPanel")
	if not check(page != null, "the page opens over the title"): return
	page_checks(page, "title:")
	await shot("txt6-premises.png")
	open.pressed.emit()
	await settle(2)
	check(title.get_children().filter(func(node: Node) -> bool: return node.name == "PremisesPanel").size() == 1, "a second press opens no second page")
	(page.find_child("PremisesClose", true, false) as Button).pressed.emit()
	await settle(4)
	check(title.get_node_or_null("PremisesPanel") == null, "the close button closes the page")


func premises_from_advisor() -> void:
	var sandbox := root.get_node("SandboxWorkspace")
	sandbox.background_compute = false
	check(sandbox.start_new().get("ok", false), "a new sandbox")
	await screen("region")
	var tutorial := root.get_node_or_null("Tutorial")
	if not check(tutorial != null, "the tutorial"): return
	tutorial.running = true # a scripted run keeps the tutorial off
	tutorial.set_enabled(false)
	await settle(8)
	var question := current_scene.find_child("SandboxAdvisor", true, false) as Button
	if not check(question != null and question.visible, "the 「？」 button"): return
	question.pressed.emit()
	await settle(12)
	var list := tutorial.overlay.find_child("AdvisorPremises", true, false) as Button
	if not check(list != null and list.text == tr("premises.title"), "the 「？」 list ends with the button"): return
	await shot("txt6-advisor.png")
	list.pressed.emit()
	await settle(8)
	var page := current_scene.get_node_or_null("PremisesPanel")
	if not check(page != null, "the page opens over the screen from the list"): return
	check(not tutorial.advisor_open, "the list closes when the page opens")
	page_checks(page, "list:")
	(page.find_child("PremisesClose", true, false) as Button).pressed.emit()
	await settle(4)
	check(current_scene.get_node_or_null("PremisesPanel") == null, "closed again")
