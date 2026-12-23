extends Control
## PH1d 「大事業」 (docs/design/ph1d-screens.md 2): the phases on the left, the
## works of the chosen one in the middle, what the next phase opens (and the
## guidance card of the chosen work) on the right.

const View = preload("res://scripts/research_notebook.gd")
const Bar = preload("res://scripts/sandbox_bar.gd")
const Words = preload("res://scripts/great_works_text.gd")
const Card = preload("res://scripts/great_work_card.gd")
const Routes = preload("res://scripts/routes_screen.gd")
const InstrumentTheme = preload("res://themes/instrument.tres")
const TEAL := Color("3BC4B0")
const GREEN := Color("7CDB5A")
const MUTED := Color("93A1B0")
## TUT2: the work recommended to a player who has never chosen one (PH1f: the
## only phase 1 work delivered without a loan).
const RECOMMENDED := "p1_salt_store"

var data: Dictionary = {}
## The phase whose works are shown (0: the current one).
var shown_phase := 0
var _phase_title: Label
var _phases: VBoxContainer
var _cards: VBoxContainer
var _scroll: ScrollContainer
var _next: VBoxContainer
var _card: PanelContainer
var _error: Label
var _refresh_pending := false


func _ready() -> void:
	# PERF4b: the parts are added while the screen is hidden (docs/perf/PERF4.md 6).
	View.build_hidden(self, _build_screen)


func _build_screen() -> void:
	NotebookWorkspace.ensure_sessions()
	var margin := MarginContainer.new()
	margin.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	for edge in ["left", "top", "right", "bottom"]:
		margin.add_theme_constant_override("margin_" + edge, 12)
	add_child(margin)
	View.add_sandbox_bar(self, "great_works", margin)
	var shell := View.column(margin)
	var header := View.row(shell)
	header.add_theme_constant_override("separation", 24)
	View.screen_title(header, tr("great_work.screen.title"))
	_phase_title = View.label("", "MutedLabel")
	_phase_title.name = "GreatWorkCurrentPhase"
	header.add_child(_phase_title)
	_error = View.label("", "WarningLabel", true)
	_error.name = "GreatWorkScreenError"
	_error.visible = false
	shell.add_child(_error)
	var body := View.row(shell)
	body.size_flags_vertical = Control.SIZE_EXPAND_FILL
	body.add_theme_constant_override("separation", 12)
	var left := PanelContainer.new()
	left.custom_minimum_size.x = 220
	body.add_child(left)
	_phases = View.column(left)
	_phases.name = "GreatWorkPhases"
	_scroll = View.scrollbox(body)
	_scroll.name = "GreatWorkScroll"
	_scroll.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_cards = View.column(_scroll)
	_cards.name = "GreatWorkCards"
	_cards.add_theme_constant_override("separation", 12)
	var right_scroll := View.scrollbox(body)
	right_scroll.name = "GreatWorkRightScroll"
	var right := View.column(right_scroll)
	right.add_theme_constant_override("separation", 12)
	_card = Card.new()
	_card.only_chosen = true
	right.add_child(_card)
	var next_panel := PanelContainer.new()
	next_panel.name = "GreatWorkNextPhase"
	next_panel.custom_minimum_size.x = 280
	right.add_child(next_panel)
	_next = View.column(next_panel)
	var source := Bar.workspace(self)
	if source != null and source.has_signal("changed"):
		source.connect("changed", _queue_refresh)
	refresh()


func _queue_refresh() -> void:
	if not _refresh_pending:
		_refresh_pending = true
		refresh.call_deferred()


func refresh() -> void:
	# PERF4b: rebuilt while these boxes are hidden (docs/perf/PERF4.md 6).
	View.build_hidden([_phases, _cards, _next], _refresh_rows)


func _refresh_rows() -> void:
	_refresh_pending = false
	if not is_inside_tree():
		return
	data = Card.read(self)
	View.clear(_phases)
	View.clear(_cards)
	View.clear(_next)
	if data.is_empty():
		return
	var current := int(data.phase)
	if shown_phase == 0:
		shown_phase = current
	_phase_title.text = Words.phase_title(current)
	for number in range(1, data.phases.size() + 1):
		_render_phase(number, current)
	var shown: Array = data.works.filter(func(work): return int(work.phase) == shown_phase)
	if shown.is_empty():
		var preparing := View.label(tr("great_work.screen.preparing"), "MutedLabel", true)
		preparing.name = "GreatWorkPreparing"
		_cards.add_child(preparing)
	elif shown_phase > current:
		var future := View.label(tr("great_work.screen.future"), "MutedLabel", true)
		future.name = "GreatWorkFuture"
		_cards.add_child(future)
	for work: Dictionary in shown:
		_render_work(work)
	_render_next(current)


func _render_phase(number: int, current: int) -> void:
	var title := Words.phase_title(number)
	if number < current:
		title = tr("great_work.card.done_mark") % title
	var button := View.button(_phases, title, show_phase.bind(number))
	button.name = "GreatWorkPhase_%d" % number
	button.alignment = HORIZONTAL_ALIGNMENT_LEFT
	button.toggle_mode = true
	button.set_pressed_no_signal(number == shown_phase)
	button.add_theme_font_size_override("font_size", 13)
	if number != current:
		var colour := GREEN if number < current else MUTED
		for state in ["font_color", "font_pressed_color", "font_hover_color", "font_focus_color"]:
			button.add_theme_color_override(state, colour)
		return
	for state in ["normal", "hover", "pressed"]:
		var style: StyleBoxFlat = button.get_theme_stylebox(state).duplicate()
		style.border_color = TEAL
		style.border_width_left = 3
		style.border_width_top = 0
		style.border_width_right = 0
		style.border_width_bottom = 0
		button.add_theme_stylebox_override(state, style)


func show_phase(number: int) -> void:
	shown_phase = number
	_scroll.scroll_vertical = 0
	refresh()


func _render_work(work: Dictionary) -> void:
	var key := str(work.key)
	var panel := PanelContainer.new()
	panel.name = "GreatWork_" + key
	_cards.add_child(panel)
	var box := View.column(panel)
	# Never chosen: the state has no `selected` until the first choice, and
	# none is ever taken back.
	var recommended: bool = key == RECOMMENDED and data.selected == null
	var title := View.label(Words.work_name(key), "", not recommended)
	title.add_theme_font_size_override("font_size", 18)
	if recommended:
		_render_recommendation(box, title)
	else:
		box.add_child(title)
	box.add_child(View.label(Words.client(key), "MutedLabel", true))
	box.add_child(View.label(Words.description(key), "", true))
	for good: Dictionary in work.goods:
		Card.goods_row(box, good)
		_link_routes(box.get_child(box.get_child_count() - 1), str(good.item))
	box.add_child(View.label(_reward_text(work), "MonoLabel"))
	var done: bool = work.completed_day != null
	if not done and not bool(work.unlocked):
		return
	var button: Button
	if done:
		button = View.button(box, tr("great_work.card.done_mark") % tr("great_work.card.done"), func(): pass)
		button.disabled = true
		button.add_theme_color_override("font_disabled_color", GREEN)
	elif bool(work.selected):
		button = View.button(box, tr("great_work.card.choosing"), func(): pass)
		button.disabled = true
		var style: StyleBoxFlat = button.get_theme_stylebox("disabled").duplicate()
		style.border_color = TEAL
		style.set_border_width_all(1)
		button.add_theme_stylebox_override("disabled", style)
	else:
		button = View.button(box, tr("great_work.card.choose"), choose.bind(key))
		button.theme_type_variation = "AccentButton"
	button.name = "GreatWorkPick"
	button.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN


## TUT2: 「おすすめ」 beside the name and a line under it.
func _render_recommendation(box: VBoxContainer, title: Label) -> void:
	var line := View.row(box)
	line.add_theme_constant_override("separation", 8)
	line.add_child(title)
	var badge := View.label(tr("great_work.recommend.badge"))
	badge.name = "GreatWorkRecommend"
	badge.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	badge.add_theme_font_size_override("font_size", 12)
	badge.add_theme_color_override("font_color", GREEN)
	var frame := StyleBoxFlat.new()
	frame.draw_center = false
	frame.border_color = GREEN
	frame.set_border_width_all(1)
	frame.set_corner_radius_all(4)
	frame.content_margin_left = 6
	frame.content_margin_right = 6
	badge.add_theme_stylebox_override("normal", frame)
	line.add_child(badge)
	var note := View.label(tr("great_work.recommend.note"), "", true)
	note.name = "GreatWorkRecommendNote"
	note.add_theme_font_size_override("font_size", 12)
	note.add_theme_color_override("font_color", MUTED)
	box.add_child(note)


## PH3c: pressing a good's row opens 「製法」 at that good.
func _link_routes(row: Control, item: String) -> void:
	row.name = "GreatWorkGood_" + item
	row.tooltip_text = tr("routes.screen.open")
	row.mouse_default_cursor_shape = Control.CURSOR_POINTING_HAND
	row.mouse_filter = Control.MOUSE_FILTER_STOP
	for child: Node in row.find_children("*", "Control", true, false):
		(child as Control).mouse_filter = Control.MOUSE_FILTER_IGNORE
	row.gui_input.connect(func(event: InputEvent):
		var press := event as InputEventMouseButton
		if press != null and press.pressed and press.button_index == MOUSE_BUTTON_LEFT:
			Routes.open_at(self, item))


func _render_next(current: int) -> void:
	_next.add_child(View.label(tr("great_work.next.heading"), "SectionTitle", true))
	if current >= data.phases.size():
		_next.add_child(View.label(tr("great_work.next.last"), "MutedLabel", true))
	else:
		for row: String in Words.opening_rows(data.phases, current, region_name):
			_next.add_child(View.label(row, "", true))
	var shown := {}
	for work: Dictionary in data.works:
		if int(work.phase) == current and (shown.is_empty() or bool(work.selected)):
			shown = work
	if not shown.is_empty() and int(shown.reward) > 0:
		_next.add_child(HSeparator.new())
		_next.add_child(View.label(_reward_text(shown), "MonoLabel", true))


## 「報酬：%s 銀（受け取り済み %s 銀）」 (PH2b: paid in installments).
func _reward_text(work: Dictionary) -> String:
	return tr("great_work.next.reward") % [Bar.grouped(str(int(work.reward))), Bar.grouped(str(int(work.paid)))]


func region_name(number: int) -> String:
	return tr(str(data.get("region_name_keys", {}).get(str(number), "")))


## 「この大事業を選ぶ」; leaving another unfinished one is confirmed.
func choose(key: String) -> ConfirmationDialog:
	var other := Card.chosen(data)
	if other.is_empty() or str(other.key) == key:
		select(key)
		return null
	var dialog := ConfirmationDialog.new()
	dialog.name = "GreatWorkSwitchConfirmation"
	dialog.title = tr("great_work.card.choose")
	dialog.dialog_autowrap = true
	dialog.max_size = Vector2i(760, 400)
	dialog.dialog_text = tr("great_work.card.switch_confirm") % Words.work_name(key)
	dialog.get_ok_button().text = tr("great_work.card.choose")
	dialog.get_cancel_button().text = tr("mine.panel.cancel")
	View.style_dialog(dialog, InstrumentTheme)
	dialog.confirmed.connect(func():
		select(key)
		dialog.queue_free())
	dialog.canceled.connect(dialog.queue_free)
	add_child(dialog)
	dialog.popup_centered(Vector2i(560, 160))
	return dialog


func select(key: String) -> void:
	var source := Bar.workspace(self)
	var response: Dictionary = source.session.call("select_great_work", RegionWorkspace.session, key)
	_error.visible = not response.get("ok", false)
	if _error.visible:
		_error.text = Words.error_text(response)
		return
	source.emit_signal("changed")
