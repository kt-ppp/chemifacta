extends Node
## Layout survives scene navigation; explicit save is separate from the research workspace.
const Data = preload("res://scripts/facility_data.gd")
var data: RefCounted

func ensure_data() -> RefCounted:
	if data == null:
		data = Data.new()
		data.create_demo()
		data.apply_results(data.mock_results())
	return data
