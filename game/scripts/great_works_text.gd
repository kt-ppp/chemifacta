extends RefCounted
## PH1d: the words of the great works (docs/design/ph1d-screens.md). The
## session answers with codes; every catalog key is written out here.

const Bar = preload("res://scripts/sandbox_bar.gd")
const RoutesText = preload("res://scripts/routes_text.gd")

const PHASE_NAMES := ["great_work.phase.name_1", "great_work.phase.name_2", "great_work.phase.name_3", "great_work.phase.name_4"]
## key: [name, client, description].
const WORKS := {
	"p1_salt_store": ["great_work.work.salt_store.name", "great_work.work.salt_store.client", "great_work.work.salt_store.body"],
	"p1_waterworks": ["great_work.work.waterworks.name", "great_work.work.waterworks.client", "great_work.work.waterworks.body"],
	"p1_infirmary": ["great_work.work.infirmary.name", "great_work.work.infirmary.client", "great_work.work.infirmary.body"],
	"p2_capital_windows": ["great_work.work.capital_windows.name", "great_work.work.capital_windows.client", "great_work.work.capital_windows.body"],
	"p2_iron_bridge": ["great_work.work.iron_bridge.name", "great_work.work.iron_bridge.client", "great_work.work.iron_bridge.body"],
	"p2_town_sanitation": ["great_work.work.town_sanitation.name", "great_work.work.town_sanitation.client", "great_work.work.town_sanitation.body"],
	"p3_farmland": ["great_work.work.farmland.name", "great_work.work.farmland.client", "great_work.work.farmland.body"],
	"p3_dyeworks": ["great_work.work.dyeworks.name", "great_work.work.dyeworks.client", "great_work.work.dyeworks.body"],
	"p3_telegraph": ["great_work.work.telegraph.name", "great_work.work.telegraph.client", "great_work.work.telegraph.body"],
	"p4_air_nitrogen": ["great_work.work.air_nitrogen.name", "great_work.work.air_nitrogen.client", "great_work.work.air_nitrogen.body"],
	"p4_electric_age": ["great_work.work.electric_age.name", "great_work.work.electric_age.client", "great_work.work.electric_age.body"],
	"p4_petroleum_polymers": ["great_work.work.petroleum_polymers.name", "great_work.work.petroleum_polymers.client", "great_work.work.petroleum_polymers.body"],
}
const ITEMS := {
	"salt": "great_work.item.salt", "preserved_food": "great_work.item.preserved_food",
	"quicklime": "great_work.item.quicklime", "charcoal": "great_work.item.charcoal",
	"dried_starch": "great_work.item.dried_starch", "animal_glue": "great_work.item.animal_glue",
	"glass": "great_work.item.glass", "soda_ash": "great_work.item.soda_ash",
	"pig_iron": "great_work.item.pig_iron", "coke": "great_work.item.coke",
	"soap": "great_work.item.soap",
	# The works catalog already names these goods.
	"superphosphate": "works.item.superphosphate", "ammonium_sulfate": "works.item.ammonium_sulfate",
	"bleaching_powder": "works.item.bleaching_powder", "alizarin_paste": "works.item.alizarin_paste",
	"refined_copper": "works.item.refined_copper", "lead_bullion": "works.item.lead_bullion",
	"liquid_ammonia": "works.item.liquid_ammonia", "nitric_acid": "works.item.nitric_acid",
	"aluminium": "works.item.aluminium", "lamp_oil": "works.market_item.lamp_oil",
	"rubber_goods": "works.item.rubber_goods", "phenolic_resin": "works.item.phenolic_resin",
}
## The formula a quality condition is stated on.
const QUALITY_FORMULAS := {"salt": "NaCl", "soda_ash": "Na2CO3"}
## The clients that come with a phase.
const NEW_CLIENTS := {2: "great_work.client.phase_2", 3: "great_work.client.phase_3", 4: "great_work.client.phase_4"}
const RESOURCES := {"limestone": "great_work.resource.limestone", "coal": "works.kiln_fuel.coal"}
## PH1g: what a stopped works lacks or is ordered, and what an order buys.
const NEEDS := {
	"wood": "works.item.wood", "charcoal": "works.item.charcoal", "coal": "works.kiln_fuel.coal",
	"limestone": "great_work.resource.limestone", "grain": "works.item.ferm_grain",
	"root": "works.item.ferm_sugar_root", "tuber": "works.item.ferm_tuber",
	"meat": "works.item.animal_meat", "hide": "works.item.hide_pieces",
	"bone": "works.item.animal_bone", "milk": "works.item.skim_milk",
	"rubber": "works.item.crude_rubber", "tallow": "works.item.tallow",
	"coconut_oil": "works.item.coconut_oil", "phosphate_rock": "works.item.phosphate_rock",
	"bone_ash": "works.item.bone_ash",
	# LOG1: materials another region could send.
	"soda_ash": "great_work.item.soda_ash", "river_sand": "planet.resource.river_sand",
	"salt": "great_work.item.salt", "quicklime": "great_work.item.quicklime",
	"coke": "great_work.item.coke", "pig_iron": "great_work.item.pig_iron",
	"hematite_ore": "planet.resource.hematite",
}
const REFUSALS := [
	"great_work.refusal.amount", "great_work.refusal.city_not_open", "great_work.refusal.completed",
	"great_work.refusal.locked", "great_work.refusal.low_quality", "great_work.refusal.no_road",
	"great_work.refusal.not_selected", "great_work.refusal.nothing_held",
	"great_work.refusal.nothing_remaining", "great_work.refusal.unknown_good",
	"great_work.refusal.unknown_work",
]


static func t(key: String) -> String:
	return str(TranslationServer.translate(key))


## A response's error message; a refusal's key is worded.
static func error_text(response: Dictionary) -> String:
	var message := str(response.get("error", {}).get("message", ""))
	return t(message) if message in REFUSALS else message


static func phase_name(number: int) -> String:
	return t(PHASE_NAMES[number - 1]) if number >= 1 and number <= PHASE_NAMES.size() else ""


static func badge(number: int) -> String:
	return t("great_work.phase.badge") % number


## 「フェーズ 1　実験科学の誕生」.
static func phase_title(number: int) -> String:
	return t("great_work.phase.title") % [number, phase_name(number)]


static func work_name(key: String) -> String:
	return t(WORKS[key][0]) if WORKS.has(key) else key


static func client(key: String) -> String:
	return t(WORKS[key][1]) if WORKS.has(key) else ""


static func description(key: String) -> String:
	return t(WORKS[key][2]) if WORKS.has(key) else ""


static func item_name(code: String) -> String:
	return t(ITEMS[code]) if ITEMS.has(code) else code


## A number without trailing zeros, two decimals at most.
static func number(value: float, down: bool = false) -> String:
	var rounded := floorf(value * 100.0 + 1e-6) / 100.0 if down else snappedf(value, 0.01)
	var text := "%.2f" % rounded
	text = text.rstrip("0").rstrip(".")
	return Bar.grouped(text)


## 「6.2 / 12 t」 (what has arrived is rounded down).
static func progress_text(delivered_kg: float, required_kg: float) -> String:
	return "%s / %s t" % [number(delivered_kg / 1000.0, true), number(required_kg / 1000.0)]


## An amount of a notice or a confirmation.
static func amount(kg: float) -> String:
	return number(kg / 1000.0) + " t" if kg >= 1000.0 else Bar.mass_text(kg)


## 「NaCl 90 %」 ("" without a condition).
static func quality(code: String, min_fraction: Variant) -> String:
	if min_fraction == null or not QUALITY_FORMULAS.has(code):
		return ""
	return "%s %s %%" % [QUALITY_FORMULAS[code], number(float(min_fraction) * 100.0)]


static func quality_condition(code: String, min_fraction: Variant) -> String:
	var stated := quality(code, min_fraction)
	return "" if stated.is_empty() else t("great_work.quality.at_least") % stated


static func need_name(code: String) -> String:
	return t(NEEDS[code]) if NEEDS.has(code) else code


## PH1g: 「%s を使う工場がすべて止まったので、…」 of a stopped order.
static func order_stopped_text(code: String) -> String:
	return t("great_work.notice.orders_stopped") % [need_name(code), need_name(code)]


static func facility_name(code: String) -> String:
	if code == "coal_mine":
		return t("great_work.facility.coal_mine")
	if code == "saltworks":
		return t("RUST_INDUSTRY_ROUTE_SALTWORKS")
	if code == "limestone_mine":
		return t("mine.panel.heading")
	if code == "soda_works":
		return t("great_work.facility.soda_works")
	if code == "sulfuric_works":
		return t("great_work.facility.sulfuric_works")
	return t("works.name." + code)


## 「次にやること」 of a guidance step (bbcode).
static func step_text(step: Dictionary) -> String:
	var item := str(step.get("item", ""))
	match str(step.get("code", "")):
		"deliver":
			return t("great_work.step.deliver") % item_name(item)
		"build":
			return t("great_work.step.build_route") % [facility_name(str(step.get("facility", ""))),
				RoutesText.step(_route_step(step), "site")]
		"choose_route":
			return t("great_work.step.choose_route") % item_name(item)
		"experiment":
			var tried: Dictionary = step.route_step
			return t("great_work.step.experiment") % [RoutesText.step(str(tried.key), "name"),
				RoutesText.screen_name(str(tried.screen)), RoutesText.materials(tried.inputs),
				RoutesText.materials(tried.outputs)]
		"pilot":
			return t("great_work.step.pilot") % RoutesText.step(_route_step(step), "name")
		"funds":
			return t("great_work.step.funds")
		"find_resource":
			var resource := str(step.get("resource", ""))
			return t("great_work.step.find_resource") % (t(RESOURCES[resource]) if RESOURCES.has(resource) else resource)
		"stopped":
			return t("great_work.step.stopped") % facility_name(str(step.get("facility", "")))
		"producing":
			return t("great_work.step.producing") % item_name(item)
		"short":
			var said := t("great_work.step.short") % [facility_name(str(step.get("facility", ""))), need_name(str(step.get("need", "")))]
			if step.get("supplier") != null:
				var supplier := facility_name(str(step.supplier))
				said += t("great_work.step.add" if bool(step.get("supplier_build")) else "great_work.step.more") % supplier
			return said
		"add_facility":
			return t("great_work.step.add") % facility_name(str(step.get("facility", "")))
		"order":
			return t("great_work.step.order") % need_name(str(step.get("need", "")))
		"coal":
			return t("great_work.step.coal") % facility_name(str(step.get("facility", "")))
		"hard_water":
			return hard_water_text(float(step.get("hardness_mg_l", 0.0)))
		"ship_standing":
			var good := item_name(item) if step.get("need") == null else need_name(str(step.need))
			return t("great_work.step.ship_standing") % [t(str(step.get("from_key", ""))), good, t(str(step.get("to_key", "")))]
	return ""


## The key of the step of a route a guidance step is about.
static func _route_step(step: Dictionary) -> String:
	var about: Variant = step.get("route_step")
	return str(about.key) if about is Dictionary else ""


static func hard_water_text(hardness_mg_l: float) -> String:
	return t("great_work.step.hard_water") % Bar.grouped(str(roundi(hardness_mg_l)))


## 「1 日に約 %s 作っています。あと約 %d 日。」 or 「まだ作っていません。」.
static func rate_text(made: Dictionary) -> String:
	var rate := float(made.get("kg_per_day", 0.0))
	if rate <= 0.0 or made.get("days_left") == null:
		return t("great_work.guide.idle")
	return t("great_work.guide.rate") % [Bar.mass_text(rate), int(made.days_left)]


## The rows of what phase `number` + 1 opens, compared with phase `number`.
## `region_name` names a region by its number.
static func opening_rows(phases: Array, number: int, region_name: Callable) -> Array[String]:
	var rows: Array[String] = []
	if number < 1 or number >= phases.size():
		return rows
	var now: Dictionary = phases[number - 1]
	var next: Dictionary = phases[number]
	var known: Array = []
	for region: Variant in now.survey_regions:
		known.append(int(region))
	var names: PackedStringArray = []
	for region: Variant in next.survey_regions:
		if not int(region) in known:
			names.append(str(region_name.call(int(region))))
	if not names.is_empty():
		rows.append(t("great_work.next.regions") % t("great_work.next.separator").join(names))
	rows.append(t("great_work.next.researchers") % int(next.researcher_limit))
	var times := float(next.order_multiplier) / maxf(float(now.order_multiplier), 1.0)
	rows.append(t("great_work.next.orders") % roundi(times))
	if NEW_CLIENTS.has(int(next.number)):
		rows.append(t("great_work.next.client") % t(NEW_CLIENTS[int(next.number)]))
	return rows
