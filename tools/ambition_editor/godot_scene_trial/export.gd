extends SceneTree

func _initialize() -> void:
	var packed := load("res://study.tscn") as PackedScene
	if packed == null:
		quit(1)
		return
	var study := packed.instantiate()
	var operations := []
	for node: Node3D in study.get_node("Cards").get_children():
		if not node.basis.is_equal_approx(Basis.IDENTITY):
			push_error("%s: this trial exports card positions only" % node.get_meta("card_id"))
			study.free()
			quit(1)
			return
		var original: Vector3 = node.get_meta("original_position")
		if not node.position.is_equal_approx(original):
			operations.append({"op": "set", "id": node.get_meta("card_id"),
				"changes": {"pos": [node.position.x, node.position.y, node.position.z]}})
	var output := FileAccess.open("res://placement-ops.json", FileAccess.WRITE)
	if output == null:
		study.free()
		quit(1)
		return
	output.store_line(JSON.stringify({"operations": operations}, "\t"))
	output.close()
	study.free()
	print("Exported %d card moves to placement-ops.json" % operations.size())
	quit()
