extends SceneTree
## ECON2b-2 (docs/design/econ2-merchant-prices.md): the merchant sulfuric acid
## and ammonia on the city market (incumbents, outside supply and the note),
## the market's item names, and each works' average price paid with the
## outside supply's share. With a directory argument it saves
## econ2b2-market.png and econ2b2-factory.png (1280x720); the location
## comparisons are captured from the ACID2D2 test (tools/capture-econ2b2.sh).
const Fixture = preload("res://tests/m14_fixture.gd")
# Loaded after the autoloads exist (their scripts name them).
var Inventory: GDScript
var Bar: GDScript
var WorksPanel: GDScript
var checks := 0
var failures := 0
var output := ""
var shots: Array[String] = []
var sandbox: Node
var region: Node
var notes: Node


func _initialize() -> void:
	call_deferred("run")


func check(value: bool, message: String) -> bool:
	checks += 1
	if not value:
		failures += 1
		printerr("FAIL: ECON2B2 " + message)
	return value


func settle(frames: int = 6) -> void:
	for _i in range(frames): await process_frame


func screen(scene: String) -> void:
	check(change_scene_to_file("res://scenes/" + scene + ".tscn") == OK, "open " + scene)
	await settle()


func visible_text(node: Node) -> String:
	var text := ""
	if node is CanvasItem and not (node as CanvasItem).visible: return ""
	if node is Label: text += (node as Label).text + "\n"
	elif node is Button: text += (node as Button).text + "\n"
	for child in node.get_children(): text += visible_text(child)
	return text


func clean(node: Node, where: String) -> void:
	var text := visible_text(node)
	for token in ["TODO", "RUST_", "regional_inventory.", "factory_operation.", "H2SO4", "sulfuric_acid", "{", "%s", "%d", "%%"]:
		check(not text.contains(token), where + " shows no internal text " + token)


func shot(file_name: String) -> void:
	if output.is_empty() or DisplayServer.get_name() == "headless": return
	await settle(8)
	await RenderingServer.frame_post_draw
	check(root.get_texture().get_image().save_png(output.path_join(file_name)) == OK, "save " + file_name)
	shots.append(file_name)
	print("ECON2B2 capture: ", file_name)


func scroll_to(control: Control) -> void:
	var scroll: Node = control.get_parent()
	while scroll != null and not scroll is ScrollContainer:
		scroll = scroll.get_parent()
	await settle()
	if scroll != null:
		(scroll as ScrollContainer).ensure_control_visible(control)
	await settle()


func text_of(view: Node, node_name: String) -> String:
	var node := view.find_child(node_name, true, false)
	return str((node as Label).text) if node is Label else ""


func chemical(view: Variant, code: String) -> Dictionary:
	if view is Dictionary:
		for item: Dictionary in view.get("chemicals", []):
			if str(item.get("chemical", "")) == code: return item
	return {}


func factory_row(id: int) -> Dictionary:
	for f: Dictionary in sandbox.regional_state().get("factories", []):
		if int(f.get("id", -1)) == id: return f
	return {}


func finish() -> void:
	if not output.is_empty() and DisplayServer.get_name() != "headless":
		check(shots.size() == 2, "two ECON2b-2 screenshots (%d)" % shots.size())
	print("ECON2B2 PASS %d checks" % checks if failures == 0 else "FAIL: ECON2B2 %d/%d" % [failures, checks])
	quit(0 if failures == 0 else 1)


func run() -> void:
	var args := OS.get_cmdline_user_args()
	output = args[0] if not args.is_empty() else ""
	TranslationServer.set_locale("ja")
	root.size = Vector2i(1280, 720)
	sandbox = root.get_node("SandboxWorkspace")
	region = root.get_node("RegionWorkspace")
	notes = root.get_node("NotebookWorkspace")
	Inventory = load("res://scripts/regional_inventory.gd")
	Bar = load("res://scripts/sandbox_bar.gd")
	WorksPanel = load("res://scripts/works_panel.gd")
	if not check(sandbox.start_new().get("ok", false), "new sandbox"): finish(); return
	sandbox.background_compute = false
	sandbox.research_time = false
	check(sandbox.borrow_loan("long").get("ok", false), "construction finance")
	var study := Fixture.comparison(region)
	check(Fixture.survey_sources(sandbox, region, study).get("ok", false), "regional surveys")

	check(Inventory.component_name("H2SO4") == tr("regional_inventory.market_item.sulfuric_acid"), "market item of sulfuric acid")
	check(Inventory.component_name("NH3") == tr("regional_inventory.market_item.ammonia"), "market item of ammonia")
	await market_rows()
	await econ4e_rows()
	await factory_averages()
	finish()


## 1. The city market of a new game: both chemicals' incumbents and outside
## supply; the sale and outside notes under the acid only, and HP1d.1's note
## on the ammonia's few buyers.
func market_rows() -> void:
	await screen("region_map")
	var inventory: VBoxContainer = current_scene.inventory
	var view: Variant = sandbox.regional_state().get("chemical_market")
	if not check(view is Dictionary, "the region state carries the merchant markets"): return
	for entry: Array in [["sulfuric_acid", "Acid", "84.56"], ["ammonia", "Ammonia", "692.4"]]:
		var code := str(entry[0])
		var prefix := str(entry[1])
		var item := chemical(view, code)
		if not check(not item.is_empty(), "the view has " + code): continue
		check(text_of(inventory, prefix + "IncumbentsTitle") == tr("regional_inventory.%s_market.incumbents_title" % code), code + " subheading")
		var incumbents := tr("regional_inventory.soda_market.incumbents") % [Bar.mass_number(float(item.incumbent_supply_previous_day_kg)), roundi(float(item.incumbent_utilization_previous_day) * 100.0)]
		check(text_of(inventory, prefix + "Incumbents") == incumbents, code + " incumbents: " + text_of(inventory, prefix + "Incumbents"))
		# Region 1 has sulfur, so no acid freight: 84.56; sal ammoniac 692.4.
		var expected_outside := tr("regional_inventory.%s_market.outside" % code) % str(entry[2])
		if item.get("outside_annual_cap_kg") != null:
			var rem_t := float(item.get("outside_remaining_kg", 0.0)) / 1000.0
			var cap_t := float(item.get("outside_annual_cap_kg", 0.0)) / 1000.0
			expected_outside += " " + tr("regional_inventory.chemical_market.outside_cap") % [WorksPanel.tonnes(rem_t), WorksPanel.tonnes(cap_t)]
		check(text_of(inventory, prefix + "OutsideSupply") == expected_outside, code + " outside supply: " + text_of(inventory, prefix + "OutsideSupply"))
	check(text_of(inventory, "AcidMarketNote_note_outside") == tr("regional_inventory.sulfuric_acid_market.note_outside"), "outside note under the acid")
	for key: String in ["note_day", "note_incumbents"]:
		check(text_of(inventory, "AcidMarketNote_" + key) == tr("regional_inventory.soda_market." + key), "acid " + key)
	for name: String in ["AmmoniaMarketNote_note_day", "AmmoniaMarketNote_note_incumbents", "AmmoniaMarketNote_note_outside"]:
		check(inventory.find_child(name, true, false) == null, "no sale note under ammonia: " + name)
	check(text_of(inventory, "AmmoniaMarketNote_note_buyers") == tr("regional_inventory.ammonia_market.note_buyers"), "the ammonia's few buyers note")
	var count := 0
	for child in inventory.warehouse_rows.get_children():
		if str(child.name) == "AcidIncumbentsTitle" or str(child.name) == "AmmoniaIncumbentsTitle": count += 1
	check(count == 2, "each merchant block once")
	clean(inventory, "market")
	var last := inventory.find_child("AmmoniaOutsideSupply", true, false) as Control
	if last != null: await scroll_to(last)
	await shot("econ2b2-market.png")


## ECON4e: a new game's market screen: the origin line under the acid and the
## note under the era note; nothing about a capacity before anyone sells; the
## rows an older save would lack (no `new_methods`) are not built.
func econ4e_rows() -> void:
	await screen("region_map")
	var inventory: VBoxContainer = current_scene.inventory
	var state: Dictionary = sandbox.regional_state()
	var methods: Variant = state.get("new_methods")
	if not check(methods is Dictionary, "a new game's region state carries new_methods"): return
	check(text_of(inventory, "AcidPriceOrigin") == tr("regional_inventory.market.origin_source"), "the acid's origin line: " + text_of(inventory, "AcidPriceOrigin"))
	check(inventory.find_child("AcidPriceDrop", true, false) == null, "no 'fallen' line before anyone sells")
	check(text_of(inventory, "MarketNewMethodNote") == tr("regional_inventory.market.new_method_note"), "the new-method note")
	check(inventory.find_child("MarketPriceEraNote", true, false).get_index() < inventory.find_child("MarketNewMethodNote", true, false).get_index(), "the note follows the era note")
	clean(inventory, "ECON4e market")
	# The new game's own table has yearly limits: the alumina row is the whole year's.
	var limit: Dictionary = {}
	for entry: Dictionary in state.get("merchant_limits", []):
		if str(entry.code) == "alumina": limit = entry
	if check(not limit.is_empty(), "the new game has the alumina limit"):
		check(text_of(inventory, "MerchantLimit_alumina") == tr("regional_inventory.market.merchant_left") % [Bar.mass_number(float(limit.left_kg)), Bar.mass_number(float(limit.cap_kg))], "alumina left: " + text_of(inventory, "MerchantLimit_alumina"))
	# A city whose new method has capacity: the line says how much comes to market a day.
	_drop_rows(inventory, "AcidPrice")
	inventory.econ4e_origin_rows({"origin": {"sulfuric_acid": "estimate"}, "daily": [], "capacity_kg": {"H2SO4": 1234.0}})
	check(text_of(inventory, "AcidPriceOrigin") == tr("regional_inventory.market.origin_estimate"), "origin line: " + text_of(inventory, "AcidPriceOrigin"))
	check(text_of(inventory, "AcidPriceDrop") == tr("regional_inventory.market.new_method_drop") % "1,234", "the acid's fallen line: " + text_of(inventory, "AcidPriceDrop"))
	var rows: Array = inventory.warehouse_rows.get_children()
	var acid_at := -1
	for index in rows.size():
		if str(rows[index].name) == "AcidIncumbents": acid_at = index
	check(acid_at >= 0 and acid_at + 2 < rows.size() and str(rows[acid_at + 1].name) == "AcidPriceOrigin" and str(rows[acid_at + 2].name) == "AcidPriceDrop", "the lines sit under the producers row")
	# Sold out.
	_drop_rows(inventory, "MerchantLimit")
	inventory.econ4e_merchant_rows([{"code": "cryolite", "cap_kg": 82.0, "left_kg": 0.0}])
	check(text_of(inventory, "MerchantLimit_cryolite") == tr("regional_inventory.market.merchant_sold_out"), "cryolite sold out")
	# An older save has no `new_methods` (and no limits): the screen builds none of these rows.
	_drop_rows(inventory, "AcidPrice")
	inventory.econ4e_origin_rows({})
	check(inventory.find_child("AcidPriceOrigin", true, false) == null and inventory.find_child("AcidPriceDrop", true, false) == null, "no rows from an empty readout")
	inventory.econ4e_merchant_rows(null)


func _drop_rows(inventory: VBoxContainer, prefix: String) -> void:
	for child in inventory.warehouse_rows.get_children():
		if str(child.name).begins_with(prefix):
			inventory.warehouse_rows.remove_child(child)
			child.free()


## 2. A sulfate works buying merchant acid and an ammonia works buying its
## makeup: the average paid and the outside supply's share.
func factory_averages() -> void:
	var chamber: Dictionary = sandbox.compare_lead_chamber_sites(notes.ensure_sulfuric().get_state().pilot_conditions, 1.0)
	if not check(chamber.get("ok", false) and not chamber.get("sites", []).is_empty(), "sites in region 1"): return
	var site := int(chamber.sites[0].candidate_id)
	var leblanc: Dictionary = sandbox.build_factory(site, "leblanc", 0.995, 0.25)
	if not check(leblanc.get("ok", false), "build the sulfate works: " + JSON.stringify(leblanc.get("error", {}))): return
	var solvay: Dictionary = sandbox.build_factory(site, "solvay", 0.9, 0.1)
	if not check(solvay.get("ok", false), "build the ammonia works: " + JSON.stringify(solvay.get("error", {}))): return
	var leblanc_id := int(leblanc.factory_id)
	var solvay_id := int(solvay.factory_id)
	check(factory_row(leblanc_id).get("merchant_purchases", []).is_empty(), "nothing bought yet")
	for _day in range(20):
		if not factory_row(leblanc_id).get("merchant_purchases", []).is_empty() and not factory_row(solvay_id).get("merchant_purchases", []).is_empty(): break
		check(sandbox.advance_days(1).get("ok", false), "advance a day")
	for entry: Array in [[leblanc_id, "sulfuric_acid"], [solvay_id, "ammonia"]]:
		var id := int(entry[0])
		var code := str(entry[1])
		var purchases: Array = factory_row(id).get("merchant_purchases", [])
		if not check(purchases.size() == 1 and str(purchases[0].chemical) == code, "works %d bought %s: %s" % [id, code, JSON.stringify(purchases)]): continue
		var price := float(purchases[0].silver_per_kg)
		var outside := float(purchases[0].outside_share)
		if code == "ammonia":
			# N1: the imported sal ammoniac meets every purchase at 692.4, shown
			# before each lot's silver is rounded up (to the µsilver per lot).
			check(absf(price - 692.4) < 1e-3, "ammonia price %f" % price)
			check(is_equal_approx(outside, 1.0), "ammonia all from outside")
		else:
			check(price > 30.75 and price < 84.56, "acid price %f" % price)
			check(outside > 0.0 and outside < 1.0, "part of the acid from outside %f" % outside)
		await screen("region_map")
		var inventory: VBoxContainer = current_scene.inventory
		inventory.select_factory(id)
		await settle()
		var expected := tr("regional_inventory.merchant_average." + code) % [Inventory.export_price_text(price), str(roundi(outside * 100.0))]
		var label := inventory.find_child("FactoryMerchantAverage_%d_%s" % [id, code], true, false) as Label
		if not check(label != null and label.text == expected, "average line: " + (label.text if label != null else "missing")): continue
		clean(inventory.factory_details, "factory details")
		if code == "sulfuric_acid":
			# The source line shows the same price, rounded as every price.
			var source := tr("factory_operation.acid_supply.merchant") % [region.city_name(), Inventory.export_price_text(price)]
			check(text_of(inventory.factory_details, "FactoryAcidSupply_%d" % id) == source, "acid source line: " + text_of(inventory.factory_details, "FactoryAcidSupply_%d" % id))
			await scroll_to(label)
			await shot("econ2b2-factory.png")
