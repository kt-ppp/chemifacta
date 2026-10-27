extends Node
## Layout survives scene navigation and joins the shared research save bundle.
const Data = preload("res://scripts/facility_data.gd")
var data: RefCounted

func ensure_data() -> RefCounted:
	if data == null:
		data = Data.new()
		data.create_standard()
	return data
