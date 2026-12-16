extends SceneTree
const JA := "鹹水の煮詰めを実験台で試しましょう。製塩所を建てて食塩を納めると次へ進む"
const JB := "硫酸工場の原料と燃料を倉庫から受け取り、品質検査で純度を確かめて出荷する"
func _initialize() -> void: run.call_deferred()
func med(v: Array) -> float:
	v.sort()
	return v[v.size() / 2]
func us(t: int) -> int: return Time.get_ticks_usec() - t
func run() -> void:
	for i in 10: await process_frame
	var th: Theme = load("res://themes/instrument.tres")
	var host := Control.new()
	host.theme = th
	root.add_child(host)
	print("PROBE oversampling ", root.get_oversampling(), " size ", root.size)
	var R := {}
	var note := func(k: String, x: int):
		if not R.has(k): R[k] = []
		R[k].append(x)
	for i in 15:
		# text before add
		var l := Label.new()
		l.text = JA
		var t := Time.get_ticks_usec()
		host.add_child(l)
		note.call("A text, then add", us(t)); t = Time.get_ticks_usec()
		l.get_minimum_size()
		note.call("A   minsize after", us(t))
		l.free()
		# add, then text
		l = Label.new()
		host.add_child(l)
		t = Time.get_ticks_usec()
		l.text = JA
		note.call("B add, then text", us(t)); t = Time.get_ticks_usec()
		l.get_minimum_size()
		note.call("B   minsize after", us(t)); t = Time.get_ticks_usec()
		l.text = JB
		l.get_minimum_size()
		note.call("B   change to other text", us(t))
		l.free()
		# hidden parent, then show
		var box := VBoxContainer.new()
		box.visible = false
		host.add_child(box)
		l = Label.new()
		l.text = JA
		t = Time.get_ticks_usec()
		box.add_child(l)
		note.call("C add under hidden", us(t)); t = Time.get_ticks_usec()
		l.get_minimum_size()
		note.call("C   minsize after", us(t)); t = Time.get_ticks_usec()
		box.visible = true
		note.call("C   show", us(t))
		box.free()
		# whole tree built outside, then added once
		box = VBoxContainer.new()
		for k in 10:
			l = Label.new()
			l.text = JA
			box.add_child(l)
		t = Time.get_ticks_usec()
		host.add_child(box)
		note.call("D 10 labels in one add", us(t))
		box.free()
	for k in R: print("PROBE %-28s %.0f us" % [k, med(R[k])])
	# frames after adding 100 labels each way
	for mode in ["before", "after"]:
		var box := VBoxContainer.new()
		host.add_child(box)
		await process_frame
		await process_frame
		var t := Time.get_ticks_usec()
		for k in 100:
			var l := Label.new()
			if mode == "before": l.text = JA if k % 2 else JB
			box.add_child(l)
			if mode == "after": l.text = JA if k % 2 else JB
		var a := us(t)
		await process_frame
		await process_frame
		print("PROBE 100 labels, text %s add: make=%.1f ms, with 2 frames=%.1f ms" % [mode, a / 1000.0, us(t) / 1000.0])
		box.free()
	if OS.get_environment("SPIN") != "":
		var until := Time.get_ticks_msec() + 25000
		while Time.get_ticks_msec() < until:
			var x := Label.new()
			x.text = JA
			host.add_child(x)
			x.free()
	quit()
