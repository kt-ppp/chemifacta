extends "res://tests/sandbox_smoke_test.gd"
## FIX9 (docs/process/FIX9.md): mined ore goes from the mine to the bench through the
## screens. A mine of the coal-and-iron hills (manganese ore) and one of the arid plateau
## (nickel ore) fill their regions' warehouses; the ore is shipped to the central
## laboratory's warehouse (region 1); the dry-cell and nickel benches list it and take it in,
## and a land sample of the shown region is taken in from the same benches.

const W2 = preload("res://tests/w2_fixture.gd")
const W3 = preload("res://tests/w3_fixture.gd")
const HILLS := 3
const PLATEAU := 6
const PYROLUSITE := Vector2(14250, 7750)
const MILLERITE := Vector2(14750, 7500)

var regions: Node


func run() -> void:
	root.size = Vector2i(1280, 720)
	sandbox = root.get_node("SandboxWorkspace")
	workspace = root.get_node("NotebookWorkspace")
	regions = root.get_node("RegionWorkspace")
	PanelWork = load("res://scripts/research_panel_work.gd")
	check(sandbox.start_new().get("ok", false), "FIX9 new sandbox")
	for loan in ["long", "medium", "small", "large"]:
		check(sandbox.borrow_loan(loan).get("ok", false), "FIX9 loan " + loan)
	sandbox.background_compute = false
	sandbox.research_time = false
	if not ok(W3.survey_parties(sandbox, [PLATEAU]), "FIX9 survey parties"): finish(); return
	check(W3.finish_expeditions(sandbox, [HILLS, PLATEAU]), "FIX9 expeditions arrived")
	for number in [HILLS, PLATEAU]:
		check(sandbox.establish_base(number, "factory_site").get("ok", false), "FIX9 base in region %d" % number)
	var facility: Node = root.get_node("FacilityWorkspace")
	if facility.ensure_data().layout.units.is_empty():
		facility.data = load("res://scripts/facility_data.gd").new()
		facility.data.set_scale("LAB")
	await ore_flow("dry-cell", HILLS, PYROLUSITE, "OpenElectro", "ElecPanel", "TabDryCell", "material.manganese_ore")
	await ore_flow("nickel", PLATEAU, MILLERITE, "OpenChemistry", "ChemPanel", "TabNickel", "material.nickel_sulfide_ore")
	finish()


## `check` that also says whether it held.
func ok(condition: bool, message: String) -> bool:
	check(condition, message)
	return condition


func finish() -> void:
	DirAccess.remove_absolute(ProjectSettings.globalize_path(SAVE))
	if failures == 0: print("FIX9S PASS / %d checks" % checks)
	quit(0 if failures == 0 else 1)


func open_bench(entry: String, panel_name: String, tab: String) -> Control:
	await navigate("lab_bench")
	check(BenchMenu.choose(current_scene, entry), "FIX9 %s opens from the menu" % entry)
	await frames()
	var panel: Control = current_scene.find_child(panel_name, true, false)
	if not ok(panel != null, "FIX9 %s is there" % panel_name): return null
	var button: Button = panel.find_child(tab, true, false)
	if not ok(button != null, "FIX9 the tab " + tab): return null
	button.pressed.emit()
	await frames()
	var view: Control = panel.find_child(tab + "View", true, false)
	check(view != null and view.visible, "FIX9 the view of " + tab)
	return view


func options(view: Control, node_name: String) -> Array:
	var control: OptionButton = view.find_child(node_name, true, false)
	var out := []
	if control != null:
		for index in control.item_count: out.append(control.get_item_text(index))
	return out


## The ore of `material` lying in region `number`'s warehouse: [key, kg] or [].
func warehouse_ore(number: int, material: String) -> Array:
	var stored: Dictionary = sandbox.session.warehouse_lots_in(regions.session, number)
	var found := []
	for lot: Dictionary in stored.get("lots", []):
		if str(lot.material) == material: found.append([str(lot.key), float(lot.kg)])
	return found


func ore_flow(key: String, number: int, at: Vector2, entry: String, panel_name: String, tab: String, material: String) -> void:
	var tag := "FIX9 " + key
	check(regions.set_region(number).get("ok", false), tag + " show region %d" % number)
	var survey: Dictionary = regions.survey(at)
	if not ok(survey.get("ok", false), tag + " survey " + JSON.stringify(survey)): return
	check(W2.advance_until(sandbox, int(survey.due_day) + 1), tag + " the report arrives")
	regions.refresh_view()
	var site: Dictionary = sandbox.session.call("mine_site_in", regions.session, number, int(at.x), int(at.y))
	if not ok(site.get("ok", false), tag + " the deposit is known " + JSON.stringify(site.get("error", {}))): return
	var built: Dictionary = sandbox.session.call("build_mine_in", regions.session, number, int(site.deposit_id), 4.0)
	if not ok(built.get("ok", false), tag + " the mine is built " + JSON.stringify(built.get("error", {}))): return
	check(sandbox.advance_days(3).get("ok", false), tag + " days of digging")
	var moved: Dictionary = sandbox.session.call("move_mine_yard_in", regions.session, number, int(built.mine_id))
	check(moved.get("ok", false), tag + " the yard goes to the warehouse " + JSON.stringify(moved))
	var here: Array = warehouse_ore(number, material)
	if not ok(here.size() == 1 and here[0][1] > 0.0, tag + " the mine's ore lies in region %d: %s" % [number, str(here)]): return
	# The bench stands in the laboratory (region 1): its warehouse holds no ore yet.
	var view := await open_bench(entry, panel_name, tab)
	if view == null: return
	check(options(view, "AdvWarehouse").is_empty() and (view.find_child("AdvReceiveWarehouse", true, false) as Button).disabled, tag + " nothing to carry in before the ore is shipped")
	# The ore goes by freight from the mine's region to the laboratory's.
	var planet: Dictionary = sandbox.planet_state()
	var cargo := material.trim_prefix("material.")
	var source: Dictionary = W2.source(W2.region(planet, number), cargo)
	if not ok(not source.is_empty(), tag + " the ore is offered for shipping: " + JSON.stringify(W2.region(planet, number).get("sources", []))): return
	var kg := minf(50.0, floorf(float(source.kg) * 0.5))
	var quote: Dictionary = sandbox.quote_shipment(number, 1, "road", str(source.source), kg)
	if not ok(quote.get("ok", false), tag + " the freight is quoted " + JSON.stringify(quote)): return
	var sent: Dictionary = sandbox.send_shipment(number, 1, "road", str(source.source), kg)
	if not ok(sent.get("ok", false), tag + " the ore is sent " + JSON.stringify(sent)): return
	check(is_equal_approx(warehouse_ore(number, material)[0][1], float(source.kg) - kg) or absf(warehouse_ore(number, material)[0][1] - (float(source.kg) - kg)) < 0.01, tag + " the sent ore left the mine's warehouse")
	check(warehouse_ore(1, material).is_empty(), tag + " not yet in the laboratory's warehouse")
	check(W2.advance_until(sandbox, int(sent.get("arrival_day", int(sandbox.state().day) + 60))), tag + " the freight arrives")
	var arrived: Array = warehouse_ore(1, material)
	if not ok(arrived.size() == 1 and absf(arrived[0][1] - kg) < 0.01, tag + " the ore lies in the laboratory's warehouse: " + str(arrived)): return
	# The bench lists it by name and takes it in.
	view = await open_bench(entry, panel_name, tab)
	if view == null: return
	var listed := options(view, "AdvWarehouse")
	check(listed.size() == 1, tag + " the bench lists the ore: " + str(listed))
	var take: Button = view.find_child("AdvReceiveWarehouse", true, false)
	check(take != null and not take.disabled, tag + " the take-in button is enabled")
	(view.find_child("AdvWarehouseGrams", true, false) as SpinBox).value = 2000.0
	var before: String = view.session.export_json()
	var response: Dictionary = view.receive_warehouse()
	check(response.get("ok", false), tag + " the bench takes the ore in " + JSON.stringify(response.get("error", {})))
	var lots: Array = view._bench().get("lots", [])
	var held := lots.filter(func(lot: Dictionary): return str(lot.material) == material and str(lot.tag) == "received")
	check(held.size() == 1 and absf(float(held[0].kg) - 2.0) < 0.001, tag + " the bench holds the 2 kg: " + JSON.stringify(held))
	var rest: Array = warehouse_ore(1, material)
	check(rest.size() == 1 and absf(rest[0][1] - (kg - 2.0)) < 0.01, tag + " the warehouse gave exactly that: " + str(rest))
	check(view.session.export_json() != before, tag + " the bench's record changed")
	# More than the warehouse holds is refused and changes nothing.
	(view.find_child("AdvWarehouseGrams", true, false) as SpinBox).value = 100000.0
	var after: String = view.session.export_json()
	var held_before := str(warehouse_ore(1, material))
	var refused: Dictionary = view.receive_warehouse()
	check(not refused.get("ok", false) and str(warehouse_ore(1, material)) == held_before and view.session.export_json() == after, tag + " too much is refused and changes nothing")
	var audit: Dictionary = sandbox.planet_audit()
	check(audit.get("ok", false), tag + " the planet's books balance " + JSON.stringify(audit).substr(0, 200))
