extends SceneTree
const T = preload("res://tests/text_check.gd")
const Bar = preload("res://scripts/sandbox_bar.gd")
const Archive = preload("res://scripts/workspace_archive.gd")
const Fixture = preload("res://tests/m14_fixture.gd")
const SAVE := "user://m14-test.json"
var failures := 0
var checks := 0
var sandbox: Node
var region: Node

func _initialize() -> void:
	call_deferred("run")

func check(value: bool, message: String) -> bool:
	checks += 1
	if not value:
		failures += 1
		printerr("FAIL: M14 " + message)
	return value

func screen(scene: String) -> void:
	check(change_scene_to_file("res://scenes/" + scene + ".tscn") == OK, "navigate " + scene)
	for index in range(6): await process_frame

func run() -> void:
	root.size = Vector2i(1280, 720)
	compatibility()
	sandbox = root.get_node("SandboxWorkspace")
	region = root.get_node("RegionWorkspace")
	check(sandbox.start_new().ok, "new sandbox")
	print("M14: free start initialized")
	var salt_reward := int(Fixture.order(sandbox.state(), "salt").reward)
	var salt := Fixture.finish_salt_order(sandbox)
	if not check(salt.get("ok", false) and salt.get("report", {}).get("passed", false) and int(salt.get("credited_funds", 0)) == salt_reward, "order1 real salt preparation and configured reward"): quit(1); return
	await screen("ledger")
	var initial_funds := int(sandbox.state().funds)
	var small_principal := int(Fixture.loan_quote(sandbox.state(), "small").principal)
	var medium_principal := int(Fixture.loan_quote(sandbox.state(), "medium").principal)
	check(current_scene.request_loan("small").get("ok", false), "small loan confirmation for early repayment")
	current_scene.find_child("LoanBorrowConfirmation", true, false).confirmed.emit()
	for index in range(3): await process_frame
	check(int(sandbox.state().funds) == initial_funds + small_principal, "small loan credits configured real cash")
	check(current_scene.request_loan("small", true).get("ok", false), "early repayment confirmation")
	current_scene.find_child("LoanRepaymentConfirmation", true, false).confirmed.emit()
	for index in range(3): await process_frame
	check(int(sandbox.state().funds) == initial_funds and sandbox.state().loans.is_empty(), "same-day early repayment consumes principal without future interest")
	var long_quote := Fixture.loan_quote(sandbox.state(), "long")
	check(not long_quote.is_empty() and int(long_quote.repayment_years) == 10, "configured long factory loan is offered")
	check(current_scene.request_loan("long").get("ok", false), "long loan confirmation")
	current_scene.find_child("LoanBorrowConfirmation", true, false).confirmed.emit()
	for index in range(3): await process_frame
	check(int(sandbox.state().funds) == initial_funds + int(long_quote.principal), "long loan credits configured principal")
	check(current_scene.request_loan("long", true).get("ok", false), "long loan early repayment confirmation")
	current_scene.find_child("LoanRepaymentConfirmation", true, false).confirmed.emit()
	for index in range(3): await process_frame
	check(int(sandbox.state().funds) == initial_funds and sandbox.state().loans.is_empty(), "long loan same-day repayment preserves initial funds")
	if not check(current_scene.request_loan("medium").get("ok", false), "medium loan confirmation"): quit(1); return
	check(int(sandbox.state().funds) == initial_funds, "loan quote does not credit funds")
	current_scene.find_child("LoanBorrowConfirmation", true, false).confirmed.emit()
	for index in range(3): await process_frame
	check(int(sandbox.state().funds) == initial_funds + medium_principal and sandbox.state().loans.size() == 1, "medium loan credits configured principal and records debt")
	check(not sandbox.borrow_loan("medium").get("ok", true), "same loan cannot be borrowed twice")
	var study := Fixture.comparison(region)
	if not check(study.get("ok", false), "comparison on actual region"): quit(1); return
	var id := Fixture.shore_candidate(study)
	check(id >= 0, "shore ammonia candidate")
	var funds := int(sandbox.state().funds)
	check(not sandbox.quote_factory(id, "solvay", 0.995).get("ok", true), "unobserved resource cannot build")
	check(int(sandbox.state().funds) == funds and sandbox.regional_state().get("factories", []).is_empty(), "rejected quote leaves money and world intact")
	if not check(Fixture.survey_sources(sandbox, region, study).ok, "paid delayed surveys through common daily update"): quit(1); return
	check(region.dto.knowledge.size() >= 3, "actual survey reports published")
	# A control with no factory separates industrial chloride from natural
	# evaporation/weathering. It advances under identical daily forcing.
	var control_world := WorldSession.new()
	check(control_world.load_json(region.session.save_json()).ok, "control world snapshot")
	var control: RefCounted = ClassDB.instantiate("EconomySession")
	check(control.restore_json(sandbox.session.export_json().json).ok and control.call("bind_regional_world", control_world).get("ok", false), "control environment snapshot")
	await screen("location_study")
	current_scene.route.select(2)
	current_scene.refresh()
	current_scene.select_candidate(id)
	check(current_scene.selected().route == "solvay", "selected ammonia route")
	funds = int(sandbox.state().funds)
	var quote: Dictionary = current_scene.request_construction()
	if not check(quote.get("ok", false), "build confirmation quote"): quit(1); return
	var native_quote: Dictionary = sandbox.quote_factory_conditions(id, "solvay", current_scene.selected_conditions())
	check(quote.get("size") == "Pilot" and int(quote.get("equipment_count", 0)) > 1 and int(quote.construction_cost) > 0 and int(quote.construction_cost) == int(native_quote.construction_cost), "PILOT graph uses actual calibrated construction quote")
	var confirmation := current_scene.find_child("FactoryConstructionConfirmation", true, false) as ConfirmationDialog
	# The first line of the catalog template, filled with the quoted site,
	# route and cost (the source list follows on later lines).
	var site: Dictionary = current_scene.selected()
	var heading := str(TranslationServer.translate("location_study.construction_text.text")).get_slice("\n", 0) % [str(TranslationServer.translate("location_study.build_controls.text_3")), float(quote.get("x_m", site.x_m)) / 1000.0, float(quote.get("z_m", site.z_m)) / 1000.0, Bar.money(int(quote.construction_cost))]
	check(confirmation != null and confirmation.dialog_text.begins_with(heading + "\n") and heading.count(str(TranslationServer.translate("sandbox_bar.money.text")).strip_edges()) == 1 and confirmation.dialog_text.contains(str(TranslationServer.translate("location_study.construction_text.source_lines"))), "approved construction confirmation")
	check(int(sandbox.state().funds) == funds and sandbox.regional_state().factories.is_empty(), "confirmation is read-only until accepted")
	var picker := confirmation.find_child("FactoryCapacity", true, false) as OptionButton
	check(picker != null and picker.item_count == 4 and is_equal_approx(float(picker.get_item_metadata(picker.selected)), 1.0), "capacity picker defaults to the full reference design")
	var previous_cost := 0
	for index in range(picker.item_count):
		picker.select(index)
		picker.item_selected.emit(index)
		var factor := float(picker.get_item_metadata(index))
		var selected_quote: Dictionary = current_scene.construction_quote
		check(selected_quote.ok and is_equal_approx(float(selected_quote.capacity_factor), factor) and is_equal_approx(float(selected_quote.product_kg_per_day), float(quote.product_kg_per_day) * factor), "capacity choice uses the actual scaled design quote")
		check(int(selected_quote.construction_cost) > previous_cost and confirmation.dialog_text.contains(Bar.money(int(selected_quote.construction_cost))), "capacity change updates the grouped construction charge")
		previous_cost = int(selected_quote.construction_cost)
	check(int(sandbox.state().funds) == funds and sandbox.regional_state().factories.is_empty(), "all capacity quotes remain read-only")
	check(not sandbox.quote_factory(id, "solvay", 0.995, 0.2).get("ok", true), "unsupported capacity factor is rejected")
	picker.select(1)
	picker.item_selected.emit(1)
	quote = current_scene.construction_quote
	confirmation.confirmed.emit()
	for index in range(3): await process_frame
	check(sandbox.regional_state().factories.size() == 1, "confirmed factory registered")
	check(is_equal_approx(float(sandbox.regional_state().factories[0].capacity_factor), 0.25), "confirmed factory retains the selected quarter-size design")
	check(int(sandbox.state().funds) == funds - int(quote.construction_cost), "one construction charge")
	check(region.dto.facilities.size() >= 2, "world building marker")
	check(sandbox.accept_order("soda_ash").ok, "optional order2 accepted")
	print("M14: shore factory built; advancing production")
	var before := Fixture.chlorides(sandbox)
	await screen("ledger")
	var soda_order := Fixture.order(sandbox.state(), "soda_ash")
	var required_mass := float(soda_order.minimum_mass_kg) * 1.01 # Leave room for real client measurement error.
	var days := 0
	while Fixture.warehouse_mass(sandbox) < required_mass and days < int(soda_order.deadline_days):
		if not check(sandbox.advance_days(1).ok, "offscreen integrated day"): break
		if not check(control.call("advance_regional_day", control_world, null, 0).get("ok", false), "control integrated day"): break
		days += 1
		if days % 10 == 0: print("M14: day ", sandbox.state().day, " warehouse ", Fixture.warehouse_mass(sandbox), " kg")
	check(Fixture.warehouse_mass(sandbox) >= required_mass, "warehouse holds the actual required soda lot with measurement margin")
	check(int(sandbox.state().loans[0].remaining_principal) < medium_principal, "loan principal repaid during common daily update")
	check(Fixture.chloride_rose(before, Fixture.chlorides(sandbox)), "factory raises chloride in common environment")
	check(Fixture.chloride_rose(Fixture.chlorides_in_view(control.call("environment_view", "water")), Fixture.chlorides(sandbox)), "chloride exceeds no-factory control under identical weather")
	check(int(sandbox.state().day) == int(region.dto.day) + 1 and int(sandbox.state().logistics_day) == int(region.dto.day), "no duplicate world tick")
	await screen("region_map")
	check(current_scene.inventory.factory_rows.get_child_count() == 1, "regional factory list")
	check(current_scene.inventory.warehouse_rows.get_child_count() >= 2, "warehouse table and market action")
	for key in ["water", "air", "land"]:
		current_scene.set_mode("environment")
		current_scene.set_environment_mode(key)
		check(current_scene.environment_buttons[key].button_pressed, "environment toggle " + key)
		check(current_scene.legend.text.contains("250 mg/L") and current_scene.legend.text.contains("20 µg/m³"), "approved reference and approximation " + key)
	current_scene.set_environment_mode("water")
	for point: Dictionary in current_scene.map.environment_data.get("points", []):
		if point.get("is_lake", false):
			var text: String = current_scene.map.environment_text(point)
			check(text.contains(str(TranslationServer.translate("region_map.environment_text.text"))) and T.has_all(text, "region_map.environment_text.text_3") and not text.contains(str(TranslationServer.translate("region_map.environment_text.text_6"))), "natural lake excluded from drinking-water exceedance warning")
	check(current_scene.map.water_scale_max >= 250 and current_scene.map._water_color(0) != current_scene.map._water_color(current_scene.map.water_scale_max), "continuous river color scale covers reference")
	var notebook: Node = root.get_node("NotebookWorkspace")
	check(notebook.save_workspace(SAVE).ok, "integrated save")
	var archive := FileAccess.open(SAVE, FileAccess.READ)
	if archive != null:
		print("M14 SAVE BYTES workspace=", archive.get_length(), " economy_runtime=", str(sandbox.session.export_json().json).to_utf8_buffer().size(), " world=", region.session.save_json().to_utf8_buffer().size())
		check(archive.get_length() <= 5_000_000, "early factory workspace stays within 5 MB disk budget")
		archive.close()
	var saved_archive := Archive.decode(FileAccess.get_file_as_string(SAVE))
	check(saved_archive.get("ok", false), "compressed factory workspace decodes")
	var saved_world: String = region.session.save_json()
	var saved_economy: String = sandbox.session.export_json().json
	check(saved_archive.payload.world_json == saved_world and saved_archive.payload.economy_json == saved_economy, "compressed factory workspace keeps original Rust JSON bytes")
	var saved_funds := int(sandbox.state().funds)
	var saved_mass := Fixture.warehouse_mass(sandbox)
	check(sandbox.advance_days(1).ok, "advance factory before restore")
	var next_world: String = region.session.save_json()
	var next_economy: String = sandbox.session.export_json().json
	check(notebook.load_workspace(SAVE).ok, "integrated restore")
	check(region.session.save_json() == saved_world and sandbox.session.export_json().json == saved_economy, "factory restore preserves world/environment/chemical/financial state byte for byte")
	check(sandbox.advance_days(1).ok, "replay factory day after compressed restore")
	check(region.session.save_json() == next_world and sandbox.session.export_json().json == next_economy, "factory day replay is byte identical after compressed restore")
	check(notebook.load_workspace(SAVE).ok, "restore factory inventory before delivery")
	check(int(sandbox.state().funds) == saved_funds and is_equal_approx(Fixture.warehouse_mass(sandbox), saved_mass), "restore factory inventory and ledger")
	await screen("orders")
	current_scene.select_order("soda_ash")
	check(sandbox.delivery_sources("soda_ash").any(func(item): return item.id == "warehouse"), "warehouse offered for delivery")
	funds = int(sandbox.state().funds)
	var delivery: Dictionary = current_scene.submit_vessel("warehouse")
	check(delivery.get("ok", false) and delivery.get("report", {}).get("passed", false), "order2 dry solid inspection passes")
	check(int(sandbox.state().funds) == funds + int(soda_order.reward), "exact configured order2 reward")
	check(Fixture.warehouse_mass(sandbox) == 0.0, "delivered physical lot consumed")
	check(not sandbox.submit_order("soda_ash", "warehouse").get("ok", true), "no duplicate order reward")
	check(sandbox.advance_days(3).ok, "production continues after delivery")
	var market: Dictionary = sandbox.session.call("market_quote_component", "Na2CO3")
	check(market.get("ok", false) and market.get("component") == "Na2CO3", "soda warehouse market quote")
	if market.get("ok", false):
		funds = int(sandbox.state().funds)
		var sales_before := sale_income(sandbox.state())
		check(sandbox.session.call("sell_market_component", "Na2CO3").get("ok", false), "dispatch warehouse soda to market")
		check(int(sandbox.state().funds) == funds - int(market.get("transport_cost", 0)) and Fixture.warehouse_mass(sandbox) == 0, "market dispatch consumes goods and pays actual freight")
		check(sale_income(sandbox.state()) == sales_before, "sale revenue deferred until arrival")
		check(notebook.save_workspace(SAVE).ok and notebook.load_workspace(SAVE).ok, "market material and freight survive in-transit restore")
		check(sandbox.advance_days(int(market.transport_days)).ok, "market shipment advances to arrival")
		check(sale_income(sandbox.state()) == sales_before + int(market.amount), "exact quoted revenue credited at arrival")
	await arrears_ui()
	DirAccess.remove_absolute(ProjectSettings.globalize_path(SAVE))
	print("M14 PASS / %d checks" % checks if failures == 0 else "FAIL: M14 %d / %d" % [failures, checks])
	quit(0 if failures == 0 else 1)

func sale_income(state: Dictionary) -> int:
	var sum := 0
	for entry: Dictionary in state.get("ledger", []):
		if entry.get("category") in ["sale", "Sale", str(TranslationServer.translate("ledger.categories.sale"))]: sum += int(entry.amount)
	return sum

func arrears_ui() -> void:
	var independent := Fixture.arrears_session()
	if not check(independent != null, "independent funded economy reaches real arrears"): return
	await screen("ledger")
	var original: RefCounted = sandbox.session
	var original_day := int(region.dto.day)
	sandbox.session = independent
	sandbox.changed.emit()
	for index in range(4): await process_frame
	var warning := current_scene.get_node("SandboxBar").find_child("SandboxArrears", true, false) as Label
	check(warning.is_visible_in_tree() and warning.text == str(TranslationServer.translate("sandbox_bar.ready.arrears_text")) and warning.get_theme_color("font_color") == Color("E3564C"), "arrears header uses approved danger text")
	var loan_rect: Rect2 = current_scene.find_child("LoanScroll", true, false).get_global_rect()
	check(current_scene.find_children("*", "Label", true, false).any(func(node): return node.text.begins_with(str(TranslationServer.translate("ledger.render_loans.label"))) and node.is_visible_in_tree() and node.get_theme_color("font_color").is_equal_approx(Color("E3564C")) and loan_rect.encloses(node.get_global_rect())), "ledger unpaid amount is visible in danger without scrolling")
	for button: Button in current_scene.get_node("SandboxBar").navigation_buttons.values():
		check(button.get_global_rect().end.x <= 1281, "arrears navigation within1280")
	for button: Node in current_scene.find_children("BorrowLoan_*", "Button", true, false):
		check(button.disabled, "arrears blocks every new loan")
	sandbox.session = original
	sandbox.changed.emit()
	check(int(region.dto.day) == original_day, "arrears rendering never advances player world")

func compatibility() -> void:
	# Exercise historical files independently of the scientific notebook.
	var old: RefCounted = ClassDB.instantiate("EconomySession")
	check(old.start(123).ok, "legacy adapter fixture with current economy rules")
	var initial_funds := int(old.get_state().funds)
	var archive := without_regional_json(str(old.export_json().json))
	# Preserve every u64 numeral; Godot's JSON parser uses doubles.
	archive = '{"version":1,' + archive.trim_prefix('{"version":2,')
	var restored: RefCounted = ClassDB.instantiate("EconomySession")
	check(restored.restore_json(archive).ok, "legacy version1 archive accepted")
	var old_world := WorldSession.new()
	check(old_world.generate_region(8141).ok, "legacy nondelegated region")
	check(restored.call("bind_regional_world", old_world).get("ok", false), "explicit migration binds legacy world")
	var migrated: Dictionary = restored.get_state()
	check(int(migrated.get("funds", -1)) == initial_funds and int(migrated.get("day", -1)) == 1 and migrated.get("regional_enabled", false), "migration preserves balance and day while enabling regional owner")
	check(restored.call("advance_regional_day", old_world, null, 0).get("ok", false), "migrated world advances through single owner")
	var modern: RefCounted = ClassDB.instantiate("EconomySession")
	modern.start(123)
	var delegated := WorldSession.new()
	delegated.generate_region(8141)
	check(modern.configure_transport(delegated).ok, "modern delegated archive fixture")
	archive = without_regional_json(str(modern.export_json().json))
	var missing: RefCounted = ClassDB.instantiate("EconomySession")
	check(missing.restore_json(archive).ok, "modern archive is staged before world binding")
	check(not missing.call("bind_regional_world", delegated).get("ok", true), "modern delegated world missing runtime is rejected without reinitialization")

func without_regional_json(archive: String) -> String:
	var key := ',"regional_json":'
	var start := archive.find(key)
	if start < 0: return archive
	var end := start + key.length()
	if archive.substr(end, 1) == '"':
		end += 1
		while end < archive.length():
			if archive.substr(end, 1) == "\\": end += 2
			elif archive.substr(end, 1) == '"':
				end += 1
				break
			else: end += 1
	else:
		end += 4 # null
	return archive.substr(0, start) + archive.substr(end)
