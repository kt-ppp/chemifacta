extends RefCounted
## UI4: tests open the bench's experiment screens the way a player does, from
## the header's 「実験の画面 ▾」 menu (lab_bench.gd EXPERIMENT_SCREENS).


## The bench header's 「実験の画面 ▾」 menu, or null.
static func menu(bench: Node) -> MenuButton:
	return bench.find_child("ExperimentScreens", true, false) as MenuButton if bench != null else null


## The menu index of the item named `item` (the former button's node name,
## e.g. "OpenSoap"), or -1.
static func index(bench: Node, item: String) -> int:
	var button := menu(bench)
	if button == null:
		return -1
	var popup := button.get_popup()
	for at in range(popup.item_count):
		if str(popup.get_item_metadata(at)) == item:
			return at
	return -1


## The text the menu shows for `item`, or "".
static func text(bench: Node, item: String) -> String:
	var at := index(bench, item)
	return menu(bench).get_popup().get_item_text(at) if at >= 0 else ""


## Opens the menu and chooses `item`, as a click on the item does; false when
## the menu, or the item, is missing or cannot be chosen.
static func choose(bench: Node, item: String) -> bool:
	var button := menu(bench)
	var at := index(bench, item)
	if button == null or button.disabled or at < 0:
		return false
	var popup := button.get_popup()
	if popup.is_item_disabled(at):
		return false
	button.show_popup()
	popup.id_pressed.emit(popup.get_item_id(at))
	popup.hide()
	return true
