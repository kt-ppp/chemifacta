extends SceneTree
## PH1d (docs/design/ph1d-screens.md): choose a great work, deliver to it, the
## building's stages, the card of the next phase, and the screens around them.
## With an output directory argument, saves the `ph1d-*.png` screenshots.
const Fixture = preload("res://tests/m14_fixture.gd")
const SALT := "p1_salt_store"
const WATER := "p1_waterworks"

var checks := 0
var failed := false
var output := ""
var sandbox: Node
var region: Node


func _initialize() -> void:
	var args := OS.get_cmdline_user_args()
	if not args.is_empty():
		output = args[0]
	run.call_deferred()


func check(value: bool, message: String) -> bool:
	checks += 1
	if not value:
		failed = true
		printerr("FAIL: PH1D " + message)
	return value


func frames(count: int = 16) -> void:
	for _i in count:
		await process_frame


func find(node_name: String, from: Node = null) -> Node:
	return (from if from != null else current_scene).find_child(node_name, true, false)


func press(node_name: String, from: Node = null) -> bool:
	var button := find(node_name, from) as BaseButton
	if not check(button != null and button.is_visible_in_tree() and not button.disabled, "button " + node_name):
		return false
	button.pressed.emit()
	await frames()
	return true


## A check box answers its `toggled`, not an emitted `pressed`.
func toggle_daily() -> void:
	var box := find("GreatWorkDaily") as CheckBox
	if not check(box != null and box.is_visible_in_tree(), "the daily check box"):
		return
	box.button_pressed = not box.button_pressed
	await frames()


func text(node_name: String, from: Node = null) -> String:
	var node := find(node_name, from)
	if node is RichTextLabel:
		return (node as RichTextLabel).get_parsed_text()
	return str(node.get("text")) if node != null else ""


func shot(file_name: String) -> void:
	if output.is_empty() or DisplayServer.get_name() == "headless":
		return
	await frames(8)
	await RenderingServer.frame_post_draw
	check(root.get_texture().get_image().save_png(output.path_join(file_name)) == OK, "save " + file_name)
	print("PH1D capture: ", file_name)


func works() -> Dictionary:
	return sandbox.session.call("great_works", region.session, root.get_node("NotebookWorkspace").notebook)


func work(key: String) -> Dictionary:
	for row: Dictionary in works().works:
		if str(row.key) == key:
			return row
	return {}


func set_goods(key: String, goods: Array) -> void:
	var set: Dictionary = sandbox.session.call("fixture_great_work_goods", region.session, key, JSON.stringify(goods))
	check(set.get("ok", false), "amounts of " + key + " " + JSON.stringify(set.get("error", {})))
	sandbox.changed.emit()
	await frames()


## Advance one day; the notices it brought.
func day() -> String:
	sandbox.research_notices.clear()
	# The last day's notice stays up for 8 s: take it down first.
	var old := find("ResearchNotices")
	if old != null:
		old.get_parent().remove_child(old)
		old.queue_free()
	var done: Dictionary = sandbox.advance_days(1)
	check(done.get("ok", false), "a day passes " + JSON.stringify(done.get("error", {})))
	await frames(6)
	var label := find("ResearchNoticesText")
	return "\n".join(sandbox.research_notices) + ("\n" + str(label.get("text")) if label != null else "")


func days_until(condition: Callable, limit: int) -> bool:
	for _i in limit:
		if condition.call():
			return true
		await day()
	return condition.call()


func run() -> void:
	await frames()
	sandbox = root.get_node("SandboxWorkspace")
	region = root.get_node("RegionWorkspace")
	sandbox.background_compute = false
	check(sandbox.start_new(123).get("ok", false), "a new sandbox")

	await the_screen()
	await the_card()
	await deliveries()
	await society()

	if failed:
		printerr("PH1D FAIL: %d checks" % checks)
		quit(1)
		return
	print("PH1D PASS %d checks" % checks)
	quit()


## 「大事業」: the badge, the phases, the cards and the choice.
func the_screen() -> void:
	change_scene_to_file("res://scenes/great_works.tscn")
	await frames(30)
	check(text("SandboxPhase") == tr("great_work.phase.badge") % 1, "the badge of phase 1")
	check(not (find("SandboxPhaseProgress") as Control).visible, "no bar while nothing is chosen")
	check(find("SandboxNav_great_works") != null, "the navigation has the great works")
	check(text("GreatWorkCurrentPhase").begins_with(tr("great_work.phase.badge") % 1), "the current phase beside the heading")
	for key in [SALT, WATER, "p1_infirmary"]:
		check(find("GreatWork_" + key) != null, "a card of " + key)
	check(not (find("GreatWorkCard") as Control).visible, "no guidance card yet")
	await press("GreatWorkPhase_2")
	check(find("GreatWorkFuture") != null and find("GreatWork_p2_iron_bridge") != null, "a later phase shows its works")
	check(find("GreatWorkPick") == null, "a later phase has no choice")
	await press("GreatWorkPhase_3")
	check(find("GreatWorkFuture") != null and find("GreatWork_p3_farmland") != null and find("GreatWorkPreparing") == null, "the third phase shows its works")
	await press("GreatWorkPhase_1")
	await press("GreatWorkPick", find("GreatWork_" + SALT))
	check(str(works().selected) == SALT, "the salt store is chosen")
	var pick := find("GreatWorkPick", find("GreatWork_" + SALT)) as Button
	check(pick.disabled and pick.text == tr("great_work.card.choosing"), "the choosing button")
	var card := find("GreatWorkCard") as Control
	check(card.visible, "the guidance card appears")
	check(text("GreatWorkCardTitle") == tr("great_work.guide.heading") % tr("great_work.work.salt_store.name"), "its heading")
	# PH3d: salt has several routes: the first is followed until one is chosen.
	check(str(works().guidance.step.code) == "experiment" and str(works().guidance.step.default_route) == "salt_open_pan", "the default route: " + str(works().guidance.step))
	check((find("GreatWorkRouteNote") as RichTextLabel).get_parsed_text() == (tr("great_work.guide.default_route") % tr("routes.route.salt_open_pan.name")).replace("[b]", "").replace("[/b]", ""), "the card says so")
	check((find("SandboxPhaseProgress") as Control).visible, "the bar of the chosen work")
	await shot("ph1d-screen.png")
	# A working saltworks ends the route's steps; [地図で示す] then frames the
	# place of the next thing to do: here the lake is not yet built on.
	for item in ["salt", "preserved_food"]:
		var route: String = {"salt": "salt_open_pan", "preserved_food": "preserve_salted"}[item]
		check(sandbox.session.call("select_great_work_route", region.session, SALT, item, route).get("ok", false), "a route of " + item)
	sandbox.changed.emit()
	await frames()
	check(str(works().guidance.step.code) == "experiment", "then the bench " + str(works().guidance.step))
	check(find("GreatWorkShow") == null, "no place to show for a bench step")
	# The site of a saltworks is chosen in the location comparison: the card's
	# map button frames it.
	card.data.guidance.step = {"code": "build", "facility": "saltworks", "region": 1}
	card.show_on_map()
	await frames(10)
	var frame: Control = card.get("_frame")
	check(frame.visible and frame.get_global_rect().intersects((find("SandboxNav_location_study") as Control).get_global_rect()), "the map button frames the location study")
	# Another one is confirmed before it replaces the choice.
	await press("GreatWorkPick", find("GreatWork_" + WATER))
	var dialog := find("GreatWorkSwitchConfirmation") as ConfirmationDialog
	if check(dialog != null, "a confirmation before switching"):
		check(dialog.dialog_text == tr("great_work.card.switch_confirm") % tr("great_work.work.waterworks.name"), "its words")
		dialog.canceled.emit()
		await frames()
	check(str(works().selected) == SALT, "cancelled: the choice stays")


## The card on the region screens and the facility it asks for.
func the_card() -> void:
	change_scene_to_file("res://scenes/region_map.tscn")
	await frames(30)
	var card := find("GreatWorkCard") as Control
	check(card != null and card.visible, "the card on the map")
	check(Rect2(Vector2.ZERO, Vector2(1281, 721)).encloses(card.get_global_rect()), "the card is on screen " + str(card.get_global_rect()))
	await press("GreatWorkCardFold")
	check(not (find("GreatWorkCardBody") as Control).visible, "folded")
	await press("GreatWorkCardFold")
	check((find("GreatWorkCardBody") as Control).visible, "open again")
	# The lake's brine must be surveyed before a saltworks is sited.
	for loan in ["long", "medium", "small", "large"]:
		sandbox.borrow_loan(loan)
	var sources := Fixture.comparison(region)
	check(Fixture.survey_sources(sandbox, region, sources).get("ok", false), "the lake surveyed")
	region.refresh_view()
	await frames()
	# Loaded here: it names autoloads, which are not there when this script loads.
	var study: Script = load("res://scripts/location_study.gd")
	var conditions: Dictionary = study.SALTWORKS_TRADITIONAL.duplicate(true)
	conditions.solar_fraction = 1.0
	conditions.drying_fraction = 0.0
	var sites: Dictionary = sandbox.compare_saltworks_sites(conditions)
	var candidates: Array = sites.get("sites", [])
	if not check(not candidates.is_empty(), "saltworks sites " + JSON.stringify(sites).left(300)):
		return
	var built: Dictionary = sandbox.build_saltworks(int(candidates[0].candidate_id), conditions, 1.0)
	check(built.get("ok", false), "a saltworks " + JSON.stringify(built.get("error", {})))
	await frames()


## Deliveries, the stages of the building, the notices and the next phase.
func deliveries() -> void:
	# A grade no lot reaches: the daily sending tells it once and leaves it.
	await set_goods(SALT, [{"item": "salt", "kg": 100000, "min_fraction": 0.999}])
	check(await days_until(func(): return float(work(SALT).goods[0].held_kg) > 150.0, 40), "salt in the warehouse")
	await toggle_daily()
	check(bool(works().daily), "daily sending on")
	var told := await day()
	check(told.contains(tr("great_work.notice.rejected") % [tr("great_work.item.salt"), "NaCl 99.9 %"]), "below the grade: " + told)
	check(not (await day()).contains("99.9"), "told once")
	await toggle_daily()
	check(not bool(works().daily), "daily sending off again")

	# Half of what is asked: the building goes to its second stage.
	var held := float(work(SALT).goods[0].held_kg)
	await set_goods(SALT, [{"item": "salt", "kg": int(held * 2.0), "min_fraction": 0.9}])
	check(text("GreatWorkNext") == tr("great_work.step.deliver") % tr("great_work.item.salt"), "next: deliver " + text("GreatWorkNext"))
	var world: Node = current_scene.world
	change_scene_to_file("res://scenes/region.tscn")
	await frames(30)
	world = current_scene.world
	check(int(world._great_work().get("stage", -1)) == 0, "scaffold before any delivery")
	await press("GreatWorkDeliver")
	var dialog := find("GreatWorkDeliverConfirmation") as ConfirmationDialog
	if not check(dialog != null, "the delivery is confirmed first"):
		return
	check(dialog.dialog_text.contains(tr("great_work.item.salt")) and dialog.dialog_text.contains(tr("great_work.guide.deliver_confirm").get_slice("%s", 3).strip_edges().left(1)), "amount, freight and days: " + dialog.dialog_text)
	dialog.confirmed.emit()
	await frames()
	check(float(work(SALT).goods[0].in_transit_kg) > 150.0, "salt is on the way")
	told = await day()
	check(told.contains(tr("great_work.work.salt_store.name")) and float(work(SALT).goods[0].delivered_kg) > 150.0, "it arrived: " + told)
	check(int(world._great_work().get("stage", -1)) == 1, "half built " + str(world._great_work()))
	# PH2b: what arrived is paid for, and the notice names that payment.
	var bar: Script = load("res://scripts/sandbox_bar.gd")
	var paid := int(work(SALT).paid)
	check(paid > 0 and paid < 600000, "a first installment %d" % paid)
	check(told.contains(tr("great_work.notice.installment") % [tr("great_work.work.salt_store.name"), bar.grouped(str(paid))]), "the installment is told: " + told)
	check((find("SandboxPhaseProgress") as ProgressBar).value > 0.33, "the bar under the badge")
	current_scene.focus_facility()
	var city: Dictionary = region.dto.cities[0]
	world.camera.focus = Vector3(float(city.x_m) + 720.0, world.height_at(float(city.x_m) + 720.0, float(city.z_m)), float(city.z_m))
	world.camera.distance = 850.0
	world.camera.pitch = deg_to_rad(34)
	world.camera.update_pose()
	world.update_lod()
	await shot("ph1d-building.png")

	# The rest: a little more completes it and opens phase 2.
	var delivered := float(work(SALT).goods[0].delivered_kg)
	await set_goods(SALT, [{"item": "salt", "kg": int(delivered) + 50, "min_fraction": 0.9}])
	await toggle_daily()
	told = ""
	for _i in 40:
		told = await day()
		if find("GreatWorkPhaseCard", sandbox) != null:
			break
	var card := find("GreatWorkPhaseCard", sandbox)
	if not check(card != null, "the card of the next phase"):
		return
	check(text("GreatWorkPhaseCardTitle", card) == tr("great_work.phase.title") % [2, tr("great_work.phase.name_2")], "the title of phase 2")
	check(told.contains(tr("great_work.notice.completed") % [tr("great_work.work.salt_store.name"), bar.grouped(str(600000 - paid))]), "the rest of the reward is told: " + told)
	check(int(work(SALT).paid) == 600000, "all of the reward received")
	await shot("ph1d-phase.png")
	check(int(world._great_work().get("stage", -1)) == 2 and bool(world._great_work().get("sign", false)), "complete, with its sign")
	await press("GreatWorkPhaseSee", card)
	await frames(20)
	check(current_scene.scene_file_path.ends_with("great_works.tscn"), "see the great works")
	await press("GreatWorkPhase_1")
	var reward_line := tr("great_work.next.reward") % ["600,000", "600,000"]
	check(find("GreatWork_" + SALT).find_children("*", "Label", true, false).any(func(node): return str(node.get("text")) == reward_line), "the reward line: " + reward_line)
	await press("GreatWorkPhase_2")
	check(find("GreatWorkPhaseCard", sandbox) == null, "the card closed")
	check(text("SandboxPhase") == tr("great_work.phase.badge") % 2, "the badge of phase 2")
	check(find("GreatWork_p2_iron_bridge") != null and find("GreatWorkPick", find("GreatWork_p2_iron_bridge")) != null, "phase 2 can be chosen")
	# The reward in the ledger, in catalog words.
	change_scene_to_file("res://scenes/ledger.tscn")
	await frames(30)
	var shown := false
	for node: Node in current_scene.find_children("*", "Label", true, false):
		shown = shown or str(node.get("text")).contains(tr("great_work.ledger.reward"))
	check(shown, "the ledger names the reward")


## A stored order title of `client`, as the saved-text table writes it.
func stored(saved: Script, key: String, client: String) -> String:
	for entry: Array in saved.ORDER_TEMPLATES:
		if str(entry[1]) == key:
			return str(entry[0]).format({"client": client})
	return ""


## PH1c's limits in a new game, with PH1d's sentences: a closed region, the
## institute's researchers and the clients of later phases.
func society() -> void:
	check(sandbox.start_new(123, null, 8141, true).get("ok", false), "a new game with the phases' limits")
	change_scene_to_file("res://scenes/planet.tscn")
	await frames(30)
	current_scene.select_region(2)
	await frames()
	check(text("ExpeditionRefusal") == tr("great_work.refusal.region_locked") % 2, "region 2 opens in phase 2: " + text("ExpeditionRefusal"))
	check(find("SendExpedition") == null, "no survey party to a closed region")

	var jobs: Script = load("res://scripts/research_jobs.gd")
	var window: CanvasLayer = jobs.open(current_scene)
	await frames()
	var lab := int(sandbox.research_state().laboratories[0].id)
	for _i in 8:
		window._command("hire", lab, 0)
		if text("ResearchJobsStatus") != "":
			break
	await frames()
	check(text("ResearchJobsStatus") == tr("great_work.refusal.researcher_limit") % 4, "the institute's limit: " + text("ResearchJobsStatus"))
	check(text("ResearchInstitute") == tr("research_work.window.institute_limited") % [4, 4], "the institute's researchers: " + text("ResearchInstitute"))
	window.close()

	var saved: Script = load("res://scripts/saved_text.gd")
	check(saved.order(stored(saved, "saved_text.order.soda_title", "great_work.client.harbour_shipowners")) == tr("saved_text.order.soda_title").format({"client": tr("great_work.client.phase_2")}), "a later client by name")
	check(saved.order(stored(saved, "saved_text.order.salt_title", "great_work.client.state_granary@3")) == tr("saved_text.order.salt_title").format({"client": tr("saved_text.order.client_state_granary_city").format({"city": tr("planet.city.coal_iron_hills")})}), "and in another city")
