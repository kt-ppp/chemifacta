extends PanelContainer
## Shared economic status and navigation. All simulation changes stay in the workspace.
static var NAVIGATION: Array:
	get:
		return [
			[str(TranslationServer.translate("sandbox_bar.navigation.planet")), "planet"],
			[str(TranslationServer.translate("sandbox_bar.navigation.text")), "region"], [str(TranslationServer.translate("sandbox_bar.navigation.text_2")), "region_map"], [str(TranslationServer.translate("sandbox_bar.navigation.text_3")), "location_study"],
			[str(TranslationServer.translate("sandbox_bar.navigation.text_4")), "facility"], [str(TranslationServer.translate("sandbox_bar.navigation.text_5")), "lab_bench"], [str(TranslationServer.translate("sandbox_bar.navigation.text_6")), "research_notebook"],
			[str(TranslationServer.translate("sandbox_bar.navigation.routes")), "routes"],
			[str(TranslationServer.translate("great_work.nav")), "great_works"],
			[str(TranslationServer.translate("sandbox_bar.navigation.text_7")), "orders"], [str(TranslationServer.translate("sandbox_bar.navigation.text_8")), "ledger"], [str(TranslationServer.translate("sandbox_bar.navigation.text_9")), "title"],
		]
const SPEEDS := [0, 1, 2, 4]
## Screens that show the region chosen in 「表示中の地域」 (W3).
const REGION_SCREENS := ["region", "region_map", "location_study"]
const SPEED_LABELS := ["‖", "▶", "▶▶", "▶▶▶"]
var current_screen := ""
var navigation_buttons: Dictionary = {}
## TUT1: 「？」, the advisor, at the right end.
var advisor_button: Button
var _day: Label
var _funds: Label
var _arrears: Label
var _balance: Label
var _speeds: Dictionary = {}
var _previous_funds: Variant = null
var _flash: Tween
var _speed := 0
var region_choice: OptionButton
var _region_numbers: Array = []
## RT1b-2: 「研究 %d 件作業中 ／ %d 件待ち」, opening 「研究所の作業」.
var research_button: Button
var _region_label: Label
## PH1d: 「フェーズ %d」 with the chosen great work's progress under it.
var phase_button: Button
var _phase_bar: ProgressBar
var _phase_box: VBoxContainer
var _phase_wanted := false
var _notices: PanelContainer
## UI3: 「日を進めています…」 beside the date while a long day is calculated.
var _advancing: Label
## UI4: how far the day has gone (`elapsed_hours` / 24) under 「第 n 日」.
var _day_box: VBoxContainer
var _day_bar: ProgressBar
var _day_fill: StyleBoxFlat
var _day_hour := -1
const DAY_FILL := Color("E4EAF1")
const DAY_FILL_STOPPED := Color("6B7785")


static func workspace(context: Node) -> Node:
	return context.get_node_or_null("/root/SandboxWorkspace")


static func read_state(context: Node) -> Dictionary:
	var source := workspace(context)
	if source == null or not source.has_method("state"):
		return {}
	var response: Variant = source.call("state")
	if not response is Dictionary or not response.get("ok", true):
		return {}
	return response.get("state", response)


## PERF4: the numbers the bar shows (`day`, `funds`, `today_balance`, `arrears_total`,
## `speed`), from the workspace's light query when it has one.
static func read_bar_state(context: Node) -> Dictionary:
	var source := workspace(context)
	if source == null or not source.has_method("bar_state"):
		return read_state(context)
	var response: Variant = source.call("bar_state")
	if not response is Dictionary or not response.get("ok", true):
		return {}
	return response


static func invoke(context: Node, method: StringName, arguments: Array = []) -> Dictionary:
	var source := workspace(context)
	if source == null or not source.has_method(method):
		push_warning("Sandbox data diagnostic: サンドボックスに接続できません。")
		return {"ok": false, "error": {"message": str(TranslationServer.translate("sandbox_bar.invoke.message"))}}
	var response: Variant = source.callv(method, arguments)
	return response if response is Dictionary else {"ok": true}


static func money(amount: int, signed: bool = false) -> String:
	return grouped(str(amount), signed) + str(TranslationServer.translate("sandbox_bar.money.text"))


## Mass in kg as a number (docs/godot/MINE1b.md): 10 or more is a whole number
## with thousands separators ("1,234"), under 10 has two decimals ("3.25").
## Not for the laboratory's weighings, which follow their instrument's resolution.
static func mass_number(kg: float) -> String:
	return grouped(str(roundi(kg))) if absf(kg) >= 10.0 else "%.2f" % kg


## `mass_number` with its unit ("1,234 kg").
static func mass_text(kg: float) -> String:
	return mass_number(kg) + " kg"


static func area_text(m2: float) -> String:
	return grouped(str(roundi(m2))) if is_zero_approx(m2) or absf(m2) >= 10.0 else "%.2f" % m2


## Group an already formatted number, retaining signs and fractional precision.
static func grouped(value: String, signed: bool = false) -> String:
	var sign := ""
	if value.begins_with("-") or value.begins_with("+"):
		sign = value.left(1)
		value = value.substr(1)
	elif signed:
		sign = "+"
	var parts := value.split(".", true, 1)
	var digits := parts[0]
	var grouped := ""
	for index in range(digits.length()):
		if index > 0 and (digits.length() - index) % 3 == 0:
			grouped += ","
		grouped += digits[index]
	return sign + grouped + ("." + parts[1] if parts.size() > 1 else "")


static func install(screen: Control, active: String, margin: MarginContainer = null) -> Control:
	var existing := screen.get_node_or_null("SandboxBar")
	if existing != null:
		return existing
	var bar: Control = load("res://scripts/sandbox_bar.gd").new()
	bar.name = "SandboxBar"
	bar.current_screen = active
	screen.add_child(bar)
	bar.set_anchors_and_offsets_preset(Control.PRESET_TOP_WIDE)
	bar.offset_bottom = 36
	if margin != null:
		margin.add_theme_constant_override("margin_top", 48)
	return bar


func _ready() -> void:
	custom_minimum_size.y = 36
	var panel := StyleBoxFlat.new()
	panel.bg_color = Color("1A2029")
	panel.border_color = Color("2E3A48")
	panel.border_width_bottom = 1
	panel.content_margin_left = 12
	panel.content_margin_right = 12
	panel.content_margin_top = 4
	panel.content_margin_bottom = 4
	add_theme_stylebox_override("panel", panel)
	var line := HBoxContainer.new()
	# RT1b-2: 6 px (was 8) leaves room for the research status at 1280 px.
	line.add_theme_constant_override("separation", 6)
	add_child(line)
	_add_day(line)
	_advancing = _label(line, "SandboxAdvancing")
	_advancing.text = tr("sandbox_bar.refresh.advancing")
	_advancing.add_theme_font_size_override("font_size", 11)
	_advancing.add_theme_color_override("font_color", Color("93A1B0"))
	_advancing.visible = false
	research_button = _button(line, "", open_research)
	research_button.name = "SandboxResearch"
	research_button.add_theme_font_size_override("font_size", 11)
	line.add_child(VSeparator.new())
	_funds = _label(line, "SandboxFunds")
	_arrears = _label(line, "SandboxArrears")
	_arrears.text = tr("sandbox_bar.ready.arrears_text")
	_arrears.add_theme_color_override("font_color", Color("E3564C"))
	_arrears.visible = false
	line.add_child(VSeparator.new())
	_balance = _label(line, "SandboxTodayBalance")
	var speeds := HBoxContainer.new()
	speeds.add_theme_constant_override("separation", 4)
	line.add_child(speeds)
	for index in range(SPEEDS.size()):
		var speed: int = SPEEDS[index]
		var button := _button(speeds, SPEED_LABELS[index], _set_speed.bind(speed))
		if speed == 0:
			# The bundled Japanese font lacks U+23F8. Draw the same pause mark
			# as a code-native icon, keeping its accessible tooltip.
			var pause := Image.new()
			pause.load_svg_from_string('<svg xmlns="http://www.w3.org/2000/svg" width="12" height="12"><path fill="#E4EAF1" d="M2 1h3v10H2zM7 1h3v10H7z"/></svg>')
			button.icon = ImageTexture.create_from_image(pause)
			button.text = ""
			button.tooltip_text = SPEED_LABELS[index]
		button.name = "SandboxSpeed%d" % speed
		button.toggle_mode = true
		_speeds[speed] = button
	var spacer := Control.new()
	spacer.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	line.add_child(spacer)
	var navigation := HBoxContainer.new()
	# PH3i: 2 px (was 4) keeps the bar within 1280 px with 「製法」 added.
	navigation.add_theme_constant_override("separation", 2)
	line.add_child(navigation)
	# W3: the region the regional screens show, left of 「惑星」.
	var shown := Label.new()
	shown.name = "SandboxRegionLabel"
	shown.text = tr("sandbox_bar.region.label")
	shown.tooltip_text = tr("sandbox_bar.region.tooltip")
	shown.mouse_filter = Control.MOUSE_FILTER_PASS
	shown.add_theme_font_size_override("font_size", 12)
	shown.add_theme_color_override("font_color", Color("93A1B0"))
	shown.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	navigation.add_child(shown)
	_region_label = shown
	region_choice = OptionButton.new()
	region_choice.name = "SandboxRegion"
	region_choice.tooltip_text = tr("sandbox_bar.region.tooltip")
	region_choice.add_theme_font_size_override("font_size", 12)
	region_choice.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	region_choice.custom_minimum_size.y = 28
	region_choice.fit_to_longest_item = false
	# The same compact boxes as the bar's buttons keep the bar 36 px tall.
	for state in ["normal", "hover", "pressed", "focus", "disabled"]:
		var style: StyleBox = get_theme_stylebox(state, "OptionButton").duplicate()
		style.content_margin_left = 6
		style.content_margin_top = 2
		style.content_margin_bottom = 2
		region_choice.add_theme_stylebox_override(state, style)
	region_choice.item_selected.connect(_choose_region)
	navigation.add_child(region_choice)
	for entry: Array in NAVIGATION:
		var destination: String = entry[1]
		var button := _button(navigation, entry[0], func(): get_tree().change_scene_to_file("res://scenes/" + destination + ".tscn"))
		button.name = "SandboxNav_" + destination
		button.toggle_mode = true
		button.set_pressed_no_signal(destination == current_screen)
		navigation_buttons[destination] = button
	_add_phase_badge(navigation)
	advisor_button = _button(navigation, tr("tutorial.ui.advisor_button"), open_advisor)
	advisor_button.name = "SandboxAdvisor"
	advisor_button.tooltip_text = tr("tutorial.ui.advisor")
	advisor_button.custom_minimum_size.x = 28
	var tutorial := get_node_or_null("/root/Tutorial")
	if tutorial != null:
		tutorial.state_changed.connect(_refresh_advisor)
	var source := workspace(self)
	if source != null and source.has_signal("changed"):
		source.connect("changed", refresh)
	# UI3: 「日を進めています…」 and the notices of refused commands.
	if source != null and source.has_signal("advancing_changed"):
		source.connect("advancing_changed", _refresh_advancing)
		source.connect("notices_changed", _refresh_research)
	refresh()


func _process(_delta: float) -> void:
	_fit_width()
	_refresh_day_bar()


## UI4: 「第 n 日」 with the bar of the day under it, the same build as the badge's
## (two rows, 1 px apart; 4 px high, 84 px or the text's width). Only the value
## changes each frame.
func _add_day(parent: Node) -> void:
	_day_box = VBoxContainer.new()
	_day_box.name = "SandboxDayBox"
	_day_box.add_theme_constant_override("separation", 1)
	_day_box.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	_day_box.mouse_filter = Control.MOUSE_FILTER_STOP
	parent.add_child(_day_box)
	_day = _label(_day_box, "SandboxDay")
	_day_bar = ProgressBar.new()
	_day_bar.name = "SandboxDayProgress"
	_day_bar.show_percentage = false
	_day_bar.max_value = 1.0
	_day_bar.step = 0.0
	_day_bar.custom_minimum_size = Vector2(84, 4)
	_day_bar.mouse_filter = Control.MOUSE_FILTER_IGNORE
	var track := StyleBoxFlat.new()
	track.bg_color = Color("2E3A48")
	track.set_corner_radius_all(2)
	_day_fill = StyleBoxFlat.new()
	_day_fill.bg_color = DAY_FILL
	_day_fill.set_corner_radius_all(2)
	_day_bar.add_theme_stylebox_override("background", track)
	_day_bar.add_theme_stylebox_override("fill", _day_fill)
	_day_box.add_child(_day_bar)
	_day_bar.visible = false


## UI4: the hours of the day gone, 0 to 1; filled while the day is calculated.
## The bar (not the day's number) is shown only in a running game, and not on the title.
func _refresh_day_bar() -> void:
	if _day_box == null:
		return
	var source := workspace(self)
	var shown := source != null and bool(source.get("active")) and current_screen != "title"
	if shown != _day_bar.visible:
		_day_bar.visible = shown
	if not shown:
		return
	var hours := clampf(float(source.get("elapsed_hours")), 0.0, 24.0)
	_day_bar.value = hours / 24.0
	var stopped := int(source.get("speed")) == 0
	var color := DAY_FILL_STOPPED if stopped else DAY_FILL
	if _day_fill.bg_color != color:
		_day_fill.bg_color = color
	var hour := mini(int(hours), 24)
	if hour != _day_hour:
		_day_hour = hour
		_day_box.tooltip_text = tr("sandbox_bar.day.tooltip") % hour


## PH1d: with 「大事業」 and the phase's badge the bar keeps 1280 px by leaving
## out, only when they do not fit and in this order: the label of the region
## choice (its tooltip stays), the balance of the day (帳簿 has it), the badge
## (「大事業」 opens the same screen).
func _fit_width() -> void:
	if _region_label == null or _balance == null or _phase_box == null or not is_inside_tree():
		return
	# Not `size.x`: the bar grows with what it holds.
	var room := get_viewport_rect().size.x
	var parts: Array = [[_region_label, 4.0], [_balance, 6.0]]
	if _phase_wanted:
		parts.append([_phase_box, 4.0])
	var need := get_combined_minimum_size().x
	for part: Array in parts:
		if not (part[0] as Control).visible:
			need += (part[0] as Control).get_combined_minimum_size().x + float(part[1])
	for part: Array in parts:
		var control: Control = part[0]
		var fits := need <= room
		if control.visible != fits:
			control.visible = fits
		if not fits:
			need -= control.get_combined_minimum_size().x + float(part[1])


func refresh() -> void:
	var data := read_bar_state(self)
	var funds := int(data.get("funds", 0))
	var balance := int(data.get("today_balance", 0))
	_day.text = tr("sandbox_bar.refresh.day_text") % int(data.get("day", 1))
	_funds.text = tr("sandbox_bar.refresh.funds_text") + money(funds)
	_arrears.visible = int(data.get("arrears_total", 0)) > 0
	_balance.text = tr("sandbox_bar.refresh.balance_text") + money(balance, true)
	_balance.add_theme_color_override("font_color", Color("E3564C") if balance < 0 else (Color("6CC96B") if balance > 0 else Color("93A1B0")))
	if _previous_funds != null and funds != int(_previous_funds):
		if _flash != null:
			_flash.kill()
		_funds.modulate = Color("6CC96B") if funds > int(_previous_funds) else Color("E3564C")
		_flash = create_tween()
		_flash.tween_property(_funds, "modulate", Color.WHITE, 0.15)
	_previous_funds = funds
	_speed = int(data.get("speed", _speed))
	for speed: int in _speeds:
		_speeds[speed].set_pressed_no_signal(speed == _speed)
	_refresh_regions()
	_refresh_research()
	_refresh_advancing()
	_refresh_advisor()
	_refresh_phase()


func _add_phase_badge(parent: Node) -> void:
	_phase_box = VBoxContainer.new()
	_phase_box.add_theme_constant_override("separation", 1)
	_phase_box.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	_phase_box.visible = false
	parent.add_child(_phase_box)
	phase_button = _button(_phase_box, "", func(): get_tree().change_scene_to_file("res://scenes/great_works.tscn"))
	phase_button.name = "SandboxPhase"
	phase_button.custom_minimum_size.y = 24
	phase_button.add_theme_color_override("font_color", Color("E4EAF1"))
	for state in ["normal", "hover", "pressed", "focus"]:
		var style: StyleBoxFlat = phase_button.get_theme_stylebox(state).duplicate()
		style.border_color = Color("93A1B0")
		style.set_corner_radius_all(4)
		style.content_margin_left = 6
		style.content_margin_right = 6
		style.content_margin_top = 0
		style.content_margin_bottom = 0
		phase_button.add_theme_stylebox_override(state, style)
	_phase_bar = ProgressBar.new()
	_phase_bar.name = "SandboxPhaseProgress"
	_phase_bar.show_percentage = false
	_phase_bar.max_value = 1.0
	_phase_bar.step = 0.0
	_phase_bar.custom_minimum_size.y = 3
	var track := StyleBoxFlat.new()
	track.bg_color = Color("2E3A48")
	var fill := StyleBoxFlat.new()
	fill.bg_color = Color("3BC4B0")
	_phase_bar.add_theme_stylebox_override("background", track)
	_phase_bar.add_theme_stylebox_override("fill", fill)
	_phase_box.add_child(_phase_bar)


## PH1d: the badge of the phase (sandbox only); no bar while nothing is chosen.
func _refresh_phase() -> void:
	if _phase_box == null:
		return
	var source := workspace(self)
	var session: Variant = source.get("session") if source != null and bool(source.get("active")) else null
	var summary: Dictionary = session.call("great_work_summary") if session != null and session.has_method("great_work_summary") else {}
	_phase_wanted = current_screen != "title" and summary.get("ok", false)
	if not _phase_wanted:
		_phase_box.visible = false
		return
	var number := int(summary.phase)
	phase_button.text = tr("great_work.phase.badge") % number
	# Loaded here: the words preload this bar for its number formats.
	phase_button.tooltip_text = load("res://scripts/great_works_text.gd").phase_title(number)
	_phase_bar.visible = summary.get("selected") != null
	if _phase_bar.visible:
		_phase_bar.value = float(summary.progress)


## TUT1: shown once the first steps are done, or with the tutorial off.
func _refresh_advisor() -> void:
	if advisor_button == null:
		return
	var tutorial := get_node_or_null("/root/Tutorial")
	var source := workspace(self)
	advisor_button.visible = tutorial != null and source != null and bool(source.get("active")) \
		and current_screen != "title" and tutorial.advisor_available()


func open_advisor() -> void:
	var tutorial := get_node_or_null("/root/Tutorial")
	if tutorial != null:
		tutorial.toggle_advisor()


## UI3: shown only when a day takes longer than 0.3 s (the workspace's
## `advancing_shown`), so short days do not flicker.
func _refresh_advancing() -> void:
	if _advancing == null: return
	var source := workspace(self)
	var shown := source != null and bool(source.get("advancing_shown"))
	if shown == _advancing.visible: return
	_advancing.visible = shown
	_refresh_research()


## RT1b-2: the research status and the notices of finished or unpaid work.
func _refresh_research() -> void:
	var source := workspace(self)
	if research_button == null or source == null or not source.has_method("research_state"):
		return
	var research: Dictionary = source.call("research_state")
	research_button.visible = bool(source.get("active")) and research.get("ok", false)
	if not research_button.visible:
		return
	var running := int(research.get("running_count", 0))
	var waiting := int(research.get("waiting_count", 0))
	research_button.text = tr("research_work.bar.idle") if running + waiting == 0 else tr("research_work.bar.status") % [running, waiting]
	research_button.tooltip_text = ""
	# RT1b-3: with the arrears notice the bar keeps 1280 px with the short form;
	# UI3: so too with 「日を進めています…」.
	if _arrears.visible or (_advancing != null and _advancing.visible):
		research_button.text = tr("research_work.bar.short") % [running, waiting]
		research_button.tooltip_text = tr("research_work.bar.tooltip") % [running, waiting]
	var lines: Array = source.get("research_notices")
	if lines != null and not lines.is_empty():
		_show_notices(lines.duplicate())
		lines.clear()


func _show_notices(lines: Array) -> void:
	if is_instance_valid(_notices):
		# Out of the tree at once, so the new notice keeps its name.
		if _notices.get_parent() != null: _notices.get_parent().remove_child(_notices)
		_notices.queue_free()
	var parent := get_parent()
	if parent == null:
		return
	_notices = PanelContainer.new()
	_notices.name = "ResearchNotices"
	_notices.theme = preload("res://themes/instrument.tres")
	var text := Label.new()
	text.name = "ResearchNoticesText"
	text.text = "\n".join(lines)
	text.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	text.custom_minimum_size.x = 360
	_notices.add_child(text)
	parent.add_child(_notices)
	# Anchored at the bottom right corner, growing up and left to its text.
	_notices.set_anchors_preset(Control.PRESET_BOTTOM_RIGHT)
	_notices.grow_horizontal = Control.GROW_DIRECTION_BEGIN
	_notices.grow_vertical = Control.GROW_DIRECTION_BEGIN
	_notices.offset_left = -12
	_notices.offset_top = -12
	_notices.offset_right = -12
	_notices.offset_bottom = -12
	var timer := Timer.new()
	timer.one_shot = true
	timer.wait_time = 8.0
	timer.autostart = true
	timer.timeout.connect(_notices.queue_free)
	_notices.add_child(timer)


func open_research() -> void:
	var parent := get_parent()
	if parent == null or not is_inside_tree():
		return
	load("res://scripts/research_jobs.gd").open(parent)


## Regions with a base, the shown one selected.
func _refresh_regions() -> void:
	if region_choice == null: return
	# Tests preload this script before the autoloads exist: look them up.
	var shown_regions := get_node_or_null("/root/RegionWorkspace")
	var regions: Variant = shown_regions.call("regions") if shown_regions != null else []
	var numbers: Array = []
	for item: Dictionary in regions:
		numbers.append(int(item.region))
	if numbers != _region_numbers:
		_region_numbers = numbers
		region_choice.clear()
		for item: Dictionary in regions:
			region_choice.add_item(tr(str(item.name_key)), int(item.region))
	var index := _region_numbers.find(int(shown_regions.get("region")) if shown_regions != null else 1)
	if index >= 0 and region_choice.selected != index:
		region_choice.select(index)
	region_choice.disabled = _region_numbers.size() < 2


func _choose_region(index: int) -> void:
	if index < 0 or index >= _region_numbers.size(): return
	var number: int = _region_numbers[index]
	var shown_regions := get_node_or_null("/root/RegionWorkspace")
	if shown_regions == null: return
	var shown: Dictionary = shown_regions.call("set_region", number)
	if not shown.get("ok", false):
		_refresh_regions()
		return
	# The region screens rebuild their map and 3D view for the new region.
	if current_screen in REGION_SCREENS:
		get_tree().change_scene_to_file("res://scenes/" + current_screen + ".tscn")
		return
	var source := workspace(self)
	if source != null and source.has_signal("changed"):
		source.emit_signal("changed")


func _set_speed(multiplier: int) -> void:
	var response := invoke(self, "set_speed", [multiplier])
	if response.get("ok", false):
		_speed = multiplier
	refresh()


func _label(parent: Node, node_name: String) -> Label:
	var control := Label.new()
	control.name = node_name
	control.theme_type_variation = "MonoLabel"
	control.add_theme_font_size_override("font_size", 12)
	parent.add_child(control)
	return control


func _button(parent: Node, text: String, action: Callable) -> Button:
	var control := Button.new()
	control.add_theme_font_size_override("font_size", 12)
	control.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	control.custom_minimum_size.y = 28
	for state in ["normal", "hover", "pressed", "focus", "disabled"]:
		var style: StyleBox = get_theme_stylebox(state, "Button").duplicate()
		# RT1b-2: 4 px sides keep the research status inside 1280 px.
		style.content_margin_left = 4
		style.content_margin_right = 4
		style.content_margin_top = 2
		style.content_margin_bottom = 2
		control.add_theme_stylebox_override(state, style)
	control.pressed.connect(action)
	parent.add_child(control)
	# PERF4b: the text after the button is in the tree (docs/perf/PERF4.md 6.1).
	control.text = text
	return control
