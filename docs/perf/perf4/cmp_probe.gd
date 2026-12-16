extends SceneTree
func _initialize() -> void:
	var a_dir := OS.get_environment("A")
	var b_dir := OS.get_environment("B")
	for f in DirAccess.get_files_at(a_dir):
		if not f.ends_with(".png"): continue
		var a := Image.load_from_file(a_dir + "/" + f)
		var b := Image.load_from_file(b_dir + "/" + f)
		if b == null or a.get_size() != b.get_size():
			print("CMP %-28s missing or size differs" % f); continue
		var d8 := 0
		var d0 := 0
		var w := a.get_width()
		var h := a.get_height()
		for y in h:
			for x in w:
				var ca := a.get_pixel(x, y)
				var cb := b.get_pixel(x, y)
				var m := maxf(maxf(absf(ca.r - cb.r), absf(ca.g - cb.g)), absf(ca.b - cb.b)) * 255.0
				if m > 0.5: d0 += 1
				if m > 8.0: d8 += 1
		print("CMP %-28s differing pixels: any=%d  >8=%d  of %d" % [f, d0, d8, w * h])
	quit()
