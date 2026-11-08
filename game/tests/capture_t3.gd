extends SceneTree
## T3 review: the screens that show upstream-crate wording (challenge
## inspection, notebook record of it, ledger, orders, location comparison
## summary, facility balances) at 1280x720. Every visible text is collected
## into t3-text.json and scanned for internal names: unit IDs (u1…), "OK",
## snake_case identifiers, unfilled {placeholders} and Latin words.
const NotebookFixture = preload("res://tests/notebook_fixture.gd")
const ChallengeFixture = preload("res://tests/challenge_fixture.gd")
const Fixture = preload("res://tests/m14_fixture.gd")
const SIZE := Vector2i(1280, 720)
## Latin words that are legitimate on screen (units, formulas, product name).
const ALLOWED_WORDS := ["CHEMIFACTA", "kg", "mg", "mol", "kW", "kPa", "GJ", "MJ", "km", "mL", "pH", "NaCl", "Na", "Cl", "CO", "Ca", "Mg", "SO", "KCl", "HCl", "NH", "Na2CO3", "CaCO3", "CaCl2", "MgCl2", "MgSO4", "CaSO4", "Na2SO4", "H2O", "H2SO4", "NH3", "NH4Cl", "NaHCO3", "CO2", "Ca", "W", "s", "h", "t", "K", "C", "L", "m", "g", "u", "J", "Pa", "mm", "ppm"]
var output := ""
var failed := false
var shots: Array = []
var texts := {}
var findings: Array = []
var sandbox: Node
var region: Node
var _id := RegEx.create_from_string("\\bu[0-9]+\\b|\\bOK\\b|\\b[a-z]+_[a-z_]+\\b|\\{[^{}]*\\}|TODO")
var _word := RegEx.create_from_string("[A-Za-z][A-Za-z0-9]*")


func _initialize() -> void:
	call_deferred("run")


func fail(message: String) -> void:
	failed = true
	printerr("FAIL: T3 capture " + message)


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
	var file := "t3-%s-%dx%d.png" % [name, SIZE.x, SIZE.y]
	if root.get_texture().get_image().save_png(output.path_join(file)) != OK:
		fail("save " + file)
	shots.append(file)
	var lines: Array[String] = []
	_collect(root, lines)
	texts[name] = lines
	for text in lines:
		for found in _id.search_all(text):
			_finding(name, "internal_name", found.get_string(), text)
		for found in _word.search_all(text):
			if found.get_string() not in ALLOWED_WORDS and not _formula(found.get_string()):
				_finding(name, "latin_word", found.get_string(), text)


func _formula(word: String) -> bool:
	# Element symbols with counts (Na2CO3, MgCl2…): capital, then lower/digits.
	return RegEx.create_from_string("^(?:[A-Z][a-z]?[0-9]*)+$").search(word) != null


func _finding(screen_name: String, kind: String, token: String, text: String) -> void:
	for entry: Dictionary in findings:
		if entry.screen == screen_name and entry.token == token: return
	findings.append({"screen": screen_name, "kind": kind, "token": token, "text": text.replace("\n", " ⏎ ").left(160)})


func _collect(node: Node, lines: Array[String]) -> void:
	if node is CanvasItem and not (node as CanvasItem).is_visible_in_tree(): return
	var text := ""
	if node is Label: text = (node as Label).text
	elif node is Button: text = (node as Button).text
	elif node is RichTextLabel: text = (node as RichTextLabel).get_parsed_text()
	elif node is LineEdit: text = (node as LineEdit).text
	elif node is Window and node != root: text = (node as Window).title
	if node is AcceptDialog: text += "\n" + (node as AcceptDialog).dialog_text
	if not text.strip_edges().is_empty(): lines.append(text)
	for child in node.get_children():
		_collect(child, lines)


func run() -> void:
	var arguments := OS.get_cmdline_user_args()
	if arguments.is_empty() or DisplayServer.get_name() == "headless":
		fail("requires a graphical display and an output path")
		quit(1)
		return
	output = arguments[0]
	DirAccess.make_dir_recursive_absolute(output)
	root.size = SIZE
	root.content_scale_size = SIZE
	root.gui_embed_subwindows = true
	Input.warp_mouse(Vector2(1270, 710))
	await challenge_screens()
	await facility_screens()
	await sandbox_screens()
	var report := FileAccess.open(output.path_join("t3-text.json"), FileAccess.WRITE)
	report.store_string(JSON.stringify({"note": "Visible texts of each T3 screen at 1280x720 and the tokens that look like internal names or Latin words.", "screenshots": shots, "findings": findings, "texts": texts}, "  "))
	report.close()
	print("T3 findings: %d" % findings.size())
	for entry: Dictionary in findings:
		print("  %s %s %s: %s" % [entry.screen, entry.kind, entry.token, entry.text])
	print("T3 CAPTURE PASS" if not failed else "FAIL: T3 capture")
	quit(1 if failed else 0)


## Research challenge: a failed inspection with merchant findings, then the
## notebook record that stores it (stored originals shown in catalog wording).
func challenge_screens() -> void:
	var workspace: Node = root.get_node("NotebookWorkspace")
	if not workspace.start_challenge(12345).ok:
		fail("challenge start")
		return
	for operation: Dictionary in [{"Mix": {"vessel": "unknown-a"}}, {"Dry": {"vessel": "unknown-a"}}]:
		if not ChallengeFixture.execute(workspace.lab, operation).get("ok", false): fail("challenge operation")
	await screen("legacy_challenge")
	var challenge: Control = current_scene
	if not challenge.submit_vessel("unknown-a").get("ok", false): fail("challenge submit")
	await frames()
	await capture("challenge-inspection")
	for node in challenge.find_children("*", "ScrollContainer", true, false):
		(node as ScrollContainer).scroll_vertical = 100000
	await capture("challenge-inspection-end")
	await screen("research_notebook")
	var notebook: Control = current_scene
	var records: Array = workspace.notebook.get_state().records
	if records.is_empty():
		fail("inspection record")
		return
	notebook.select_record(int(records[-1].metadata.id))
	await capture("notebook-inspection")


func facility_screens() -> void:
	await screen("facility")
	var facility: Control = current_scene
	var deadline := Time.get_ticks_msec() + 60000
	while facility.runner != null and Time.get_ticks_msec() < deadline:
		await create_timer(0.05).timeout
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
	# Outside the sandbox the comparison uses demo knowledge: the before/after
	# summary of the recovery research is filled.
	await screen("location_study")
	await frames(12)
	var location: Control = current_scene
	# The before/after summary (RUST_INDUSTRY_COMPARISON_SUMMARY) comes from the
	# recovery-rate comparison that location_test.gd also drives.
	var compared: Dictionary = location.session.evaluate({"recovery_before": 0.8, "recovery_after": 0.995})
	if not compared.get("ok", false):
		fail("recovery comparison " + str(compared))
	else:
		location.result = compared
		location._render_stage()
		location._render_comparison()
	var scroll: Node = location.explanation.get_parent()
	while scroll != null and not scroll is ScrollContainer: scroll = scroll.get_parent()
	if scroll != null: (scroll as ScrollContainer).ensure_control_visible(location.explanation)
	await capture("location-summary")


func sandbox_screens() -> void:
	sandbox = root.get_node("SandboxWorkspace")
	region = root.get_node("RegionWorkspace")
	if not sandbox.start_new().ok:
		fail("sandbox start")
		return
	var salt := Fixture.finish_salt_order(sandbox)
	if not salt.get("ok", false): fail("salt order")
	await screen("ledger")
	if current_scene.request_loan("large").get("ok", false):
		current_scene.find_child("LoanBorrowConfirmation", true, false).confirmed.emit()
		await frames()
	var study := Fixture.comparison(region)
	if study.get("ok", false):
		var id := Fixture.shore_candidate(study)
		if not Fixture.survey_sources(sandbox, region, study).ok: fail("survey sources")
		await screen("location_study")
		var location: Control = current_scene
		location.route.select(2)
		location.refresh()
		location.select_candidate(id)
		var construction: Dictionary = location.request_construction()
		print("T3 construction request: ", construction.get("ok", false), " ", str(construction.get("error", "")))
		if construction.get("ok", false):
			var dialog := location.find_child("FactoryConstructionConfirmation", true, false) as ConfirmationDialog
			var picker := dialog.find_child("FactoryCapacity", true, false) as OptionButton if dialog != null else null
			if picker != null:
				picker.select(0)
				picker.item_selected.emit(0)
			if dialog != null: dialog.confirmed.emit()
			await frames()
			print("T3 factories: ", sandbox.regional_state().get("factories", []).size(), " funds ", sandbox.state().funds)
	else:
		fail("comparison")
	# Days pass: the factory buys feeds and pays transport and disposal, and a
	# generated special order arrives.
	if not sandbox.advance_days(16).ok: fail("advance days")
	await screen("ledger")
	await capture("ledger")
	var rows: ScrollContainer = current_scene.find_child("LedgerScroll", true, false)
	if rows != null: rows.scroll_vertical = 100000
	await capture("ledger-end")
	await screen("orders")
	var orders: Control = current_scene
	await capture("orders")
	var state: Dictionary = sandbox.state()
	for order: Dictionary in state.get("orders", []):
		if str(order.get("id", "")).begins_with("demand-"):
			orders.select_order(str(order.id))
			await capture("orders-generated")
			break
