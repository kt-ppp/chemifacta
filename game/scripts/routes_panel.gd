extends PanelContainer
## PH3c/PH3h: the screen 「製法」 (docs/design/ph3-routes.md, ph3e-recipe-cards.md,
## ph3h-mass-flow.md): the goods on the left, the routes of the chosen one in
## the middle. Each route is a card: a mass-balance flow diagram for each stage
## (what a facility takes and makes in a day, the width of a stream being its
## weight), where it suits and does not, the player's own records and, folded
## away, its story and sources. It unlocks nothing.
## PH3i (docs/design/ph3i-materials-and-tut3.md): a screen of its own
## (`routes_screen.gd`); a row of a diagram opens the page of that good, and the
## pages of materials and of the fuel say where to get them.

const View = preload("res://scripts/research_notebook.gd")
const Words = preload("res://scripts/great_works_text.gd")
const Texts = preload("res://scripts/routes_text.gd")
const InstrumentTheme = preload("res://themes/instrument.tres")
const Flow = preload("res://scripts/mass_flow.gd")
const Progress = preload("res://scripts/route_progress.gd")
const Bar = preload("res://scripts/sandbox_bar.gd")
const WorksPanel = preload("res://scripts/works_panel.gd")
const LEFT := 240.0
const RECORD_KELVIN := 273.15
const INK := Color("E4EAF1")
const NOTE := Color("93A1B0")
const TEAL := Color("3BC4B0")
const RULE := Color("2E3A48")
## How far each state is: the number of circles filled.
const STATES := ["untried", "bench", "pilot", "factory"]

## An experiment screen to open once the lab bench is up.
static var pending_experiment: Dictionary = {}

var item := ""
## The good the screen was opened at (the tutorial's 「最初の品」).
var home_item := ""
## The goods seen before the page in view, the last the one to go back to.
var history: Array = []
var data: Dictionary = {}
var _search: LineEdit
## PH3i.1: the devices a way names.
const DEVICES := {"hcl_absorber": "routes.device.hcl_absorber"}

var _goods: VBoxContainer
var _goods_scroll: ScrollContainer
var _routes: VBoxContainer
var _scroll: ScrollContainer
var _error: Label
## The routes whose 「くわしく」 is open.
var _opened: Dictionary = {}


func _ready() -> void:
	# PERF4b: the parts are added while the screen is hidden (docs/perf/PERF4.md 6).
	View.build_hidden(self, _build_screen)


func _build_screen() -> void:
	var shell := View.column(self)
	shell.add_theme_constant_override("separation", 8)
	_error = _text(shell, "", "WarningLabel")
	_error.name = "RoutesError"
	_error.visible = false
	var body := View.row(shell)
	body.size_flags_vertical = Control.SIZE_EXPAND_FILL
	body.add_theme_constant_override("separation", 12)
	var left := PanelContainer.new()
	left.custom_minimum_size.x = LEFT
	body.add_child(left)
	var left_box := View.column(left)
	_search = LineEdit.new()
	_search.name = "RoutesSearch"
	_search.clear_button_enabled = true
	_search.text_changed.connect(func(_text: String): _render_goods())
	left_box.add_child(_search)
	_search.placeholder_text = tr("routes.search")
	_goods_scroll = View.scrollbox(left_box)
	_goods = View.column(_goods_scroll)
	_goods.name = "RoutesGoods"
	_scroll = View.scrollbox(body)
	_scroll.name = "RoutesScroll"
	_scroll.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_routes = View.column(_scroll)
	_routes.name = "RoutesCards"
	_routes.add_theme_constant_override("separation", 12)
	var source := get_node_or_null("/root/SandboxWorkspace")
	if source != null:
		source.changed.connect(refresh)
	refresh()


func _read() -> Dictionary:
	var source := get_node_or_null("/root/SandboxWorkspace")
	var regions := get_node_or_null("/root/RegionWorkspace")
	if source == null or regions == null or not bool(source.get("active")) or source.get("session") == null:
		return {}
	var research := get_node_or_null("/root/NotebookWorkspace")
	research.ensure_sessions()
	var response: Dictionary = source.session.call("great_work_routes", regions.session, research.notebook)
	return response if response.get("ok", false) else {}


func refresh() -> void:
	if not is_inside_tree() or is_queued_for_deletion():
		return
	data = _read()
	if _entry(item).is_empty() and not data.get("goods", []).is_empty():
		item = str(data.goods[0].item)
	if home_item.is_empty():
		home_item = item
	_render_goods()
	_render_routes()


## TUT3: what the tutorial asks of this screen.
func tutorial_check(check_name: String) -> bool:
	match check_name:
		"routes_material_page":
			# A page opened from a row of a diagram (a way back is kept).
			return not history.is_empty()
		"routes_route_chosen":
			var routes: Array = _entry(home_item).get("routes", [])
			return routes.any(func(route: Dictionary) -> bool: return bool(route.chosen))
	return false


func _entry(code: String) -> Dictionary:
	for entry: Dictionary in data.get("goods", []):
		if str(entry.item) == code:
			return entry
	return {}


static func good_name(code: String) -> String:
	if code == FUEL_PAGE:
		return TranslationServer.translate("routes.recipe.fuel")
	return Words.item_name(code) if Words.ITEMS.has(code) else Texts.material(code)


## The left list: a fresh start at `code`, no way back.
func show_good(code: String) -> void:
	history.clear()
	_show(code)


## A row of a diagram (or 「製法を見る」): the page of `code`, the one in view
## kept to go back to.
func open_page(code: String) -> void:
	if code == item or _entry(code).is_empty():
		return
	history.append(item)
	if history.size() > 40:
		history.remove_at(0)
	_show(code)


## 「← 石灰石」: the page seen before.
func go_back() -> void:
	if history.is_empty():
		return
	_show(str(history.pop_back()))


func _show(code: String) -> void:
	item = code
	_scroll.scroll_vertical = 0
	_render_goods()
	_render_routes()


## The group a good is listed under: its great work's good, another, or a
## raw material or the fuel.
static func group_of(entry: Dictionary) -> String:
	return str(entry.get("group", "great" if bool(entry.get("great_work", false)) else "other"))


func _render_goods() -> void:
	# PH3h: rebuilt while the box is hidden (docs/perf/PERF4.md 6).
	View.build_hidden([_goods], _render_goods_rows)


func _render_goods_rows() -> void:
	View.clear(_goods)
	var wanted := _search.text.strip_edges()
	var titles := {"great": tr("routes.screen.group_great"), "other": tr("routes.screen.group_other"),
		"material": tr("routes.screen.group_materials")}
	for group: String in ["great", "other", "material"]:
		var rows: Array = data.get("goods", []).filter(func(entry):
			return group_of(entry) == group and (wanted.is_empty() or good_name(str(entry.item)).contains(wanted)))
		if rows.is_empty():
			continue
		_plain(_goods, titles[group], "MutedLabel")
		for entry: Dictionary in rows:
			var code := str(entry.item)
			var button := View.button(_goods, good_name(code), show_good.bind(code))
			button.name = "RoutesGood_" + code
			button.alignment = HORIZONTAL_ALIGNMENT_LEFT
			button.toggle_mode = true
			button.set_pressed_no_signal(code == item)
			if code == item:
				# The good in view stays in view of the list.
				_reveal.call_deferred(button)


## The list starts at its top and scrolls only when the good's button is out of its view.
func _reveal(button: Control) -> void:
	if not is_instance_valid(button) or not button.is_inside_tree():
		return
	_goods_scroll.scroll_vertical = 0
	var view := _goods_scroll.get_global_rect()
	if button.get_global_rect().end.y > view.end.y:
		_goods_scroll.ensure_control_visible(button)


func _render_routes() -> void:
	# PH3h: rebuilt while the box is hidden (docs/perf/PERF4.md 6).
	View.build_hidden([_routes], _render_routes_rows)


func _render_routes_rows() -> void:
	View.clear(_routes)
	var entry := _entry(item)
	var routes: Array = entry.get("routes", [])
	if not history.is_empty():
		# 「← 石灰石」: the good seen before.
		var back := View.button(_routes, tr("routes.history") % good_name(str(history[-1])), go_back)
		back.name = "RoutesBack"
		back.flat = true
		back.alignment = HORIZONTAL_ALIGNMENT_LEFT
		back.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
	if routes.is_empty():
		var title := _label(_routes, good_name(item), 18, INK)
		title.name = "RoutesPageTitle"
	else:
		var note := _label(_routes, tr("routes.recipe.note"), 12, NOTE, true)
		note.name = "RoutesRecipeNote"
	for route: Dictionary in routes:
		_render_route(route, entry)
	_render_sources(entry, not routes.is_empty())


## 「ほかの手に入れ方」: a row for each way to get the good in view (docs/design/
## ph3i-materials-and-tut3.md 2.3). A good with routes shows them under its
## routes with a heading; a good without shows only its name and the rows.
func _render_sources(entry: Dictionary, has_routes: bool) -> void:
	if str(entry.get("item", "")) == FUEL_PAGE:
		_render_fuels(entry)
		return
	var sources: Array = entry.get("sources", [])
	if sources.is_empty():
		return
	if has_routes:
		var heading := _label(_routes, tr("routes.source.other"), 14, INK)
		heading.name = "RoutesSourceHeading"
	var box := View.column(_routes)
	box.name = "RoutesSources"
	box.add_theme_constant_override("separation", 6)
	for index in sources.size():
		_render_source(box, sources[index], index, str(entry.item))


## The fuel page: the fuels the build forms offer, each opening its page.
func _render_fuels(entry: Dictionary) -> void:
	var box := View.column(_routes)
	box.name = "RoutesFuels"
	box.add_theme_constant_override("separation", 4)
	for code: Variant in entry.get("fuels", []):
		var button := View.button(box, WorksPanel.kiln_fuel_name(str(code)), open_page.bind(str(code)))
		button.name = "RoutesFuel_" + str(code)
		button.flat = true
		button.alignment = HORIZONTAL_ALIGNMENT_LEFT
		button.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN


## One row: the kind (84 px), the sentence, the button.
func _render_source(parent: Control, source: Dictionary, index: int, good: String) -> void:
	var kind := str(source.kind)
	var row := View.row(parent)
	row.name = "RoutesSource_%s_%d" % [kind, index]
	row.add_theme_constant_override("separation", 8)
	var kinds := {"mine": tr("routes.source.kind.mine"), "gather": tr("routes.source.kind.gather"),
		"make": tr("routes.source.kind.make"), "byproduct": tr("routes.source.kind.byproduct"),
		"buy": tr("routes.source.kind.buy"), "water": tr("routes.source.kind.water"),
		"order": tr("routes.source.kind.order"), "feed": tr("routes.source.kind.feed"),
		"auto": tr("routes.source.kind.auto"), "inside": tr("routes.source.kind.inside"),
		"pump": tr("routes.source.kind.pump"), "well": tr("routes.source.kind.well"),
		"rock": tr("routes.source.kind.rock"), "recover": tr("routes.source.kind.recover")}
	var head := _label(row, kinds.get(kind, kind), 12, NOTE)
	head.custom_minimum_size.x = 84
	head.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	var sentence := _text(row, _source_sentence(source, good), "", 13)
	sentence.add_theme_color_override("font_color", INK)
	sentence.name = "RoutesSourceText"
	sentence.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	match kind:
		"mine", "gather", "pump", "well", "rock", "recover":
			_source_button(row, tr("routes.source.find"), find_on_map.bind(""))
		"order":
			_source_button(row, tr("routes.source.order_button"), find_on_map.bind(""))
		"feed":
			_source_button(row, tr("routes.source.feed_button"), find_on_map.bind(""))
		"make":
			_source_button(row, tr("routes.source.build"), find_on_map.bind(str(source.works)))
		"byproduct":
			_source_button(row, tr("routes.screen.open"), open_page.bind(str(source.of)))


func _source_button(row: Control, text: String, action: Callable) -> void:
	var button := View.button(row, text, action)
	button.name = "RoutesSourceButton"
	button.size_flags_vertical = Control.SIZE_SHRINK_CENTER


func _source_sentence(source: Dictionary, good: String) -> String:
	match str(source.kind):
		"mine":
			return tr("routes.source.mine") % [tr("mine.panel.heading"), good_name(good)]
		"gather":
			var camp := tr("routes.source.gather") % Words.facility_name(str(source.works))
			return tr("routes.source.gather_forest") % camp if str(source.get("place", "")) == "forest" else camp
		"make":
			return tr("routes.source.make") % [Words.facility_name(str(source.works)), good_name(str(source.from))]
		"byproduct":
			if str(source.get("works", "")).is_empty():
				return tr("routes.source.byproduct_no_works") % good_name(str(source.of))
			return tr("routes.source.byproduct") % [Words.facility_name(str(source.works)), good_name(str(source.of))]
		"order":
			return tr("routes.source.order")
		"feed":
			return tr("routes.source.feed")
		"auto":
			if source.get("price_per_t") == null:
				return tr("routes.source.auto") % Words.facility_name(str(source.works))
			return tr("routes.source.auto_priced") % [Words.facility_name(str(source.works)), Bar.grouped(str(roundi(float(source.price_per_t))))]
		"inside":
			return tr("routes.source.inside") % [Words.facility_name(str(source.works)), good_name(str(source.from))]
		"pump":
			return tr("routes.source.pump") % Words.facility_name(str(source.works))
		"well":
			return tr("routes.source.well")
		"rock":
			return tr("routes.source.rock") % good_name(good)
		"recover":
			return tr("routes.source.recover") % [Words.facility_name(str(source.works)), tr(DEVICES.get(str(source.device), "routes.device.hcl_absorber"))]
		"buy":
			if source.get("price_per_t") == null:
				return tr("routes.source.buy_works_unpriced")
			return tr("routes.source.buy_works") % Bar.grouped(str(roundi(float(source.price_per_t))))
		"water":
			return tr("routes.source.water")
	return ""


## 「地図で探す」「地図で建てる」: the map in 「資源の調査」, at the works' form when
## one is named.
func find_on_map(works: String) -> void:
	RegionWorkspace.pending_works = {"kind": works}
	get_tree().change_scene_to_file("res://scenes/region_map.tscn")


## A label with the text put in after it is added (PERF4 6).
func _text(parent: Control, text: String, variation: String = "", size: int = 0) -> Label:
	var label := Label.new()
	label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	label.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	parent.add_child(label)
	label.theme_type_variation = variation
	if size > 0:
		label.add_theme_font_size_override("font_size", size)
	label.text = text
	return label


## A label that does not wrap, with the text put in after it is added.
func _plain(parent: Control, text: String, variation: String = "") -> Label:
	var label := Label.new()
	parent.add_child(label)
	label.theme_type_variation = variation
	label.text = text
	return label


func _label(parent: Control, text: String, size: int, colour: Color, wrap: bool = false, variation: String = "") -> Label:
	var label := Label.new()
	if wrap:
		label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		label.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	parent.add_child(label)
	if not variation.is_empty():
		label.theme_type_variation = variation
	label.add_theme_font_size_override("font_size", size)
	label.add_theme_color_override("font_color", colour)
	label.text = text
	return label


## One route: its heading, a flow diagram for each stage, where it suits and
## does not, the player's records and, folded away, its story.
func _render_route(route: Dictionary, entry: Dictionary) -> void:
	var key := str(route.key)
	var chosen := bool(route.chosen)
	var line := HBoxContainer.new()
	line.name = "RouteRow_" + key
	line.add_theme_constant_override("separation", 0)
	_routes.add_child(line)
	# The chosen route has a 3 px line down its left edge.
	var accent := ColorRect.new()
	accent.custom_minimum_size.x = 3
	accent.color = TEAL if chosen else Color.TRANSPARENT
	line.add_child(accent)
	var panel := PanelContainer.new()
	panel.name = "Route_" + key
	panel.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	line.add_child(panel)
	var box := View.column(panel)
	box.add_theme_constant_override("separation", 10)
	var head := View.row(box)
	head.add_theme_constant_override("separation", 12)
	_label(head, Texts.route(key, "name"), 18, INK)
	var era := Texts.route(key, "era")
	if not era.is_empty():
		_label(head, era, 13, NOTE)
	var spacer := Control.new()
	spacer.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	head.add_child(spacer)
	_render_choice(head, route, entry)
	var bands := View.column(box)
	bands.name = "RouteBands_" + key
	bands.add_theme_constant_override("separation", 16)
	for index in (route.bands as Array).size():
		_render_band(bands, route, entry, index)
	_render_site(box, key, "good", "routes.site.good")
	_render_site(box, key, "bad", "routes.site.bad")
	if bool(route.available):
		_render_records(box, route)
	_render_details(box, route)


## A stage: 「1　黒灰の焼成」 and how far it has been checked, then a flow
## diagram for each raw material the facility takes (the default first).
func _render_band(parent: Control, route: Dictionary, entry: Dictionary, index: int) -> void:
	var key := str(route.key)
	var band: Dictionary = route.bands[index]
	var outer := View.column(parent)
	outer.add_theme_constant_override("separation", 6)
	var heading := View.row(outer)
	heading.add_theme_constant_override("separation", 12)
	var names := PackedStringArray()
	for step: Variant in band.steps:
		names.append(Texts.step(str(step), "name"))
	if names.is_empty():
		names.append(good_name(str(entry.item)))
	var stage: String = tr("routes.recipe.join").join(names)
	if (route.bands as Array).size() > 1:
		var number := _label(heading, str(index + 1), 13, TEAL, false, "MonoLabel")
		number.name = "RouteBandNumber_%s_%d" % [key, index]
	var title := _label(heading, stage, 14, INK)
	title.name = "RouteBandName_%s_%d" % [key, index]
	var spacer := Control.new()
	spacer.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	heading.add_child(spacer)
	if bool(route.available):
		_render_progress(heading, route, band)
	else:
		var none := _label(heading, tr("routes.screen.no_facility"), 12, NOTE)
		none.name = "RouteNoFacility_" + key
	var cards: Array = band.get("cards", [band.card])
	var scale := _scale(cards)
	var stack := View.column(outer)
	stack.add_theme_constant_override("separation", 6)
	for alt in cards.size():
		if alt > 0:
			var rule := ColorRect.new()
			rule.custom_minimum_size.y = 1
			rule.color = RULE
			stack.add_child(rule)
		var flow := Flow.new()
		flow.name = "RouteBand_%s_%d%s" % [key, index, "" if alt == 0 else "_alt%d" % alt]
		flow.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		stack.add_child(flow)
		flow.setup(_flow_model(band, cards[alt], scale, stage))
		flow.row_pressed.connect(open_page)


## The weight (t) whose stream is the widest in the diagrams of one stage: the
## larger of the two sides of any of them.
func _scale(cards: Array) -> float:
	var widest := 0.0
	for card: Dictionary in cards:
		for parts: Array in [["inputs", "fuel"], ["targets", "byproducts"]]:
			var sum := 0.0
			for part: String in parts:
				for entry_item: Dictionary in card[part]:
					if entry_item.amount != null:
						sum += float(entry_item.amount)
			widest = maxf(widest, sum)
	return widest


func _flow_model(band: Dictionary, card: Dictionary, scale: float, stage: String) -> Dictionary:
	var rows: Array = []
	var numbered := false
	for part: String in ["inputs", "fuel", "targets", "byproducts"]:
		for entry_item: Dictionary in card[part]:
			numbered = numbered or entry_item.amount != null
			rows.append(_flow_row(entry_item, part))
	return {"rows": rows, "scale": scale if numbered else 0.0,
		"box_name": Words.facility_name(str(band.kind)) if numbered else stage,
		"day": tr("routes.recipe.day") if numbered else ""}


const REDUCTANTS := ["coke", "charcoal"]
## The page of the fuel (the item code the data gives it).
const FUEL_PAGE := "fuel"
const KINDS := {"inputs": "raw", "fuel": "fuel", "targets": "target", "byproducts": "byproduct"}


## One stream. A fuel reads 燃料, not a name (user, 2026-12-16); coke and
## charcoal stay named: in a furnace they are also the reducing agent.
func _flow_row(entry_item: Dictionary, part: String) -> Dictionary:
	var code := str(entry_item.key)
	var called := ""
	if part == "fuel" and not code in REDUCTANTS:
		called = tr("routes.recipe.fuel")
	var full := called if not called.is_empty() else good_name(code)
	var role := ""
	if part == "fuel":
		role = tr("routes.recipe.fuel")
	elif part == "byproducts":
		role = tr("routes.recipe.byproduct")
	var tip := full if role.is_empty() else "%s（%s）" % [full, role]
	if not called.is_empty():
		tip = tr("routes.recipe.fuel_default") % good_name(code)
	var amount: Variant = entry_item.amount
	# PH3i: a press opens the page of the good (a generic 燃料 the page of the
	# fuel), where the game has one.
	var go := FUEL_PAGE if not called.is_empty() else code
	return {"key": code, "side": "in" if part in ["inputs", "fuel"] else "out", "kind": KINDS[part],
		"name": full.get_slice("（", 0) if full.length() > 8 else full, "tip": tip,
		"amount": amount, "weight": "" if amount == null else _weight(float(amount)),
		"link": go != item and not _entry(go).is_empty(), "go": go}


## 「1.8 t」. A weight under 0.01 t keeps its own digits (「0.002 t」), not 「0 t」.
static func _weight(tonnes: float) -> String:
	return (Words.number(tonnes) if tonnes >= 0.01 else String.num(tonnes, 4)) + " t"


## How far the stage has been checked: the bench, the pilot, the factory.
func _render_progress(parent: Control, route: Dictionary, band: Dictionary) -> void:
	var state := str(band.state)
	var step: Dictionary = {}
	for candidate: Dictionary in route.steps:
		if str(candidate.key) == str(band.step):
			step = candidate
	var progress := Progress.new()
	progress.name = "RouteStep_%s_%s" % [route.key, band.step]
	parent.add_child(progress)
	progress.setup(STATES.find(state), tr(Texts.STATES[state]), state == "untried")
	progress.pressed.connect(open_step.bind(step))


## 「向く所」 and 「向かない所」: a heading and a line.
func _render_site(parent: Control, key: String, side: String, tag_key: String) -> void:
	var row := View.row(parent)
	row.add_theme_constant_override("separation", 8)
	var heading := _label(row, tr(tag_key), 12, NOTE)
	heading.custom_minimum_size.x = 84
	var text := _text(row, Texts.route(key, side + "_site"), "", 13)
	text.add_theme_color_override("font_color", INK)
	text.name = "RouteSite_%s_%s" % [key, side]


## The table once something is recorded or running, else one line.
func _render_records(parent: Control, route: Dictionary) -> void:
	var recorded: bool = (route.rows as Array).any(func(row):
		return row.get("record") != null or bool(row.get("factory", false)))
	# PH3i: nothing is said when there is no record.
	if recorded:
		_render_table(parent, route)


## 「くわしく」, closed until pressed: the story, the reactions and the source.
func _render_details(parent: Control, route: Dictionary) -> void:
	var key := str(route.key)
	var shown := bool(_opened.get(key, false))
	var more := View.button(parent, "", func(): pass)
	more.name = "RouteMore_" + key
	more.flat = true
	more.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
	var details := View.column(parent)
	details.name = "RouteDetails_" + key
	var show := func(open_now: bool):
		details.visible = open_now
		more.text = ("− " if open_now else "＋ ") + tr("routes.more")
	show.call(shown)
	more.pressed.connect(func():
		_opened[key] = not details.visible
		show.call(_opened[key]))
	_text(details, Texts.route(key, "summary"))
	if not (route.reactions as Array).is_empty():
		var heading := _text(details, tr("routes.screen.reactions"), "MutedLabel")
		heading.name = "RouteReactions_" + key
	for reaction: Variant in route.reactions:
		_text(details, str(reaction), "MonoLabel")
	var source := Texts.route(key, "source")
	if not source.is_empty():
		var sources := _text(details, tr("routes.screen.source") % source, "MutedLabel", 11)
		sources.name = "RouteSource_" + key
		sources.autowrap_mode = TextServer.AUTOWRAP_ARBITRARY


func _render_table(parent: Control, route: Dictionary) -> void:
	var title := _text(parent, tr("routes.records.title"), "MutedLabel")
	title.name = "RouteRecordsTitle_" + str(route.key)
	var grid := GridContainer.new()
	grid.name = "RouteTable_" + str(route.key)
	grid.columns = 6
	grid.add_theme_constant_override("h_separation", 18)
	parent.add_child(grid)
	for heading: String in ["", tr("routes.table.temperature"), tr("routes.table.ratio"),
			tr("routes.table.yield"), tr("routes.table.purity"), ""]:
		_plain(grid, heading, "MutedLabel")
	for row: Dictionary in route.rows:
		var factory := bool(row.get("factory", false))
		var step := str(row.step)
		_plain(grid, tr("routes.table.factory") if factory else Texts.step(step, "name"),
			"MutedLabel" if factory else "")
		var cells := [_temperature(row), _ratio(step, row), _yield(row), _percent(row.get("purity"))]
		for index in cells.size():
			var cell := _plain(grid, cells[index], "MonoLabel")
			cell.name = "RouteCell_%s_%s_%d%s" % [route.key, step, index, "_factory" if factory else ""]
		if row.get("record") == null:
			grid.add_child(Control.new())
			continue
		var id := int(row.record)
		var link := View.button(grid, tr("routes.table.record") % id, open_record.bind(id))
		link.name = "RouteRecord_%s_%s" % [route.key, step]
		link.flat = true


func _temperature(row: Dictionary) -> String:
	if row.get("temperature_k") == null:
		return tr("routes.table.unknown")
	return "%d ℃" % roundi(float(row.temperature_k) - RECORD_KELVIN)


## 「0.9 : 1」, with what the two amounts are under it.
func _ratio(step: String, row: Dictionary) -> String:
	if row.get("ratio") == null:
		return tr("routes.table.unknown")
	return "%s : 1\n%s" % [Words.number(float(row.ratio)), Texts.step(step, "ratio")]


func _yield(row: Dictionary) -> String:
	if row.get("yield_fraction") != null:
		return _percent(row.yield_fraction)
	if row.get("yield_per_kg") != null:
		return tr("routes.table.per_kg") % Words.number(float(row.yield_per_kg))
	return tr("routes.table.unknown")


func _percent(value: Variant) -> String:
	if value == null:
		return tr("routes.table.unknown")
	return "%.1f %%" % (float(value) * 100.0)


## At the heading's right end: 「この製法で進める」, or for the chosen route
## words in place of the button.
func _render_choice(parent: Control, route: Dictionary, entry: Dictionary) -> void:
	if bool(route.chosen):
		var chosen := _label(parent, tr("routes.flow.chosen"), 13, TEAL)
		chosen.name = "RouteActive_" + str(route.key)
		return
	if not bool(route.available) or entry.get("work") == null:
		return
	var button := View.button(parent, tr("routes.screen.select"),
		select.bind(str(entry.work), str(entry.item), str(route.key)))
	button.name = "RouteSelect_" + str(route.key)
	button.size_flags_horizontal = Control.SIZE_SHRINK_END
	button.theme_type_variation = "AccentButton"


## 「この製法で進める」.
func select(work: String, code: String, route: String) -> void:
	var source := get_node_or_null("/root/SandboxWorkspace")
	var response: Dictionary = source.session.call("select_great_work_route", RegionWorkspace.session, work, code, route)
	_error.visible = not response.get("ok", false)
	if _error.visible:
		_error.text = Words.error_text(response)
		return
	source.changed.emit()


func open_record(id: int) -> void:
	var research := get_node_or_null("/root/NotebookWorkspace")
	research.focus_record = id
	get_tree().change_scene_to_file("res://scenes/research_notebook.tscn")


## A band's state box: a working facility is shown on the map, else the step's
## experiment screen, else where its facility is or would be.
func open_step(step: Dictionary) -> void:
	if str(step.state) != "factory" and step.get("screen") != null:
		_open_experiment(str(step.screen), "" if step.get("tab") == null else str(step.tab))
		return
	var facility: Variant = step.get("facility")
	if facility is Dictionary:
		_show_on_map(facility)
		return
	get_tree().change_scene_to_file("res://scenes/location_study.tscn")


func _show_on_map(facility: Dictionary) -> void:
	var regions := get_node_or_null("/root/RegionWorkspace")
	if int(facility.region) != int(regions.region):
		var shown: Dictionary = regions.set_region(int(facility.region))
		if not shown.get("ok", false):
			return
	load("res://scripts/great_work_card.gd").point_later({"code": "producing", "region": facility.region,
		"facility": facility.code, "x_m": facility.x_m, "z_m": facility.z_m})
	get_tree().change_scene_to_file("res://scenes/region_map.tscn")


func _open_experiment(screen: String, tab: String) -> void:
	pending_experiment = {"screen": screen, "tab": tab}
	get_tree().change_scene_to_file("res://scenes/lab_bench.tscn")


## Open the experiment screen asked for, over the lab bench `bench`.
static func open_pending(bench: Node) -> void:
	var wanted := pending_experiment
	pending_experiment = {}
	if wanted.is_empty() or not is_instance_valid(bench):
		return
	var script := str(Texts.SCREENS.get(str(wanted.screen), ["", ""])[1])
	if script.is_empty():
		return
	var panel: Control = load(script).open(bench, "lab")
	var tab := str(wanted.tab)
	if tab.is_empty() or panel == null:
		return
	if panel.has_method("select_tab"):
		panel.call("select_tab", tab)
		return
	var button := panel.find_child("CeramicsTab" + tab.capitalize(), true, false) as BaseButton
	if button != null:
		button.pressed.emit()
