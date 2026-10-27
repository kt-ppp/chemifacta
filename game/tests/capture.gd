extends SceneTree
## Capture actual Godot rendering, including alternate UI states.


func _initialize() -> void:
	call_deferred("_capture")


func _capture() -> void:
	var arguments := OS.get_cmdline_user_args()
	if arguments.is_empty() or DisplayServer.get_name() == "headless":
		printerr("Capture needs an output directory and a graphical display.")
		quit(1)
		return
	root.size = Vector2i(1280, 720)
	var packed: PackedScene = load("res://scenes/formula_lab.tscn")
	var view = packed.instantiate()
	root.add_child(view)
	for state: Array in [["H2O", "formula-lab-1280x720.png"], ["SO4^2-", "sulfate-1280x720.png"], ["Ca(OH", "error-1280x720.png"], ["Tc", "undefined-1280x720.png"]]:
		view.formula_input.text = state[0]
		view.submit_formula()
		# Let layout and font shaping settle, then capture after rendering.
		for frame in range(4):
			await process_frame
		await RenderingServer.frame_post_draw
		var path: String = arguments[0].path_join(state[1])
		var result := root.get_texture().get_image().save_png(path)
		if result != OK:
			printerr("PNG save failed: " + path)
			quit(1)
			return
		print("Screenshot: " + path)
	quit(0)
