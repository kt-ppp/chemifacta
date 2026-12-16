extends SceneTree
## PH3h: lists the item keys of every recipe card by role, to check what the
## diagrams leave out (air, smoke, a little water).
func _initialize() -> void:
	run.call_deferred()


func run() -> void:
	for _i in 8:
		await process_frame
	var sandbox := root.get_node("SandboxWorkspace")
	var research := root.get_node("NotebookWorkspace")
	var region := root.get_node("RegionWorkspace")
	sandbox.background_compute = false
	sandbox.start_new(123)
	research.ensure_sessions()
	var response: Dictionary = sandbox.session.call("great_work_routes", region.session, research.notebook)
	var seen := {}
	for entry: Dictionary in response.goods:
		for route: Dictionary in entry.routes:
			for band: Dictionary in route.bands:
				for card: Dictionary in band.get("cards", [band.card]):
					var in_sum := 0.0
					var out_sum := 0.0
					for part: String in ["inputs", "fuel", "targets", "byproducts"]:
						for item: Dictionary in card[part]:
							var tag := "%s:%s" % [part, item.key]
							if item.amount != null and float(item.amount) < 0.05:
								print("SMALL %s/%s %s %s" % [route.key, band.step, tag, str(item.amount)])
							seen[tag] = int(seen.get(tag, 0)) + 1
							if item.amount != null:
								if part in ["inputs", "fuel"]:
									in_sum += float(item.amount)
								else:
									out_sum += float(item.amount)
					if in_sum > 0.0:
						print("BAL %s/%s %s in %.3f out %.3f ratio %.2f" % [route.key, band.step, band.kind, in_sum, out_sum, out_sum / in_sum])
	var keys := seen.keys()
	keys.sort()
	for k in keys:
		print("KEY ", k, " ", seen[k])
	quit()
