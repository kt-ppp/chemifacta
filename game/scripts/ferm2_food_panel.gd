extends "res://scripts/ferm2_panel.gd"
## FERM2-4: the 「食品の実験」 screen (the same panel, the food bench).


static func open(parent: Node, _context: String = "lab") -> Control:
	return _mount(parent, new(), "food")
