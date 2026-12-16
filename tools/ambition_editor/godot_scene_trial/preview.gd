extends SceneTree

func _initialize() -> void:
	var args := OS.get_cmdline_user_args()
	var scene := args[0] if args.size() == 2 else "res://study.tscn"
	var output := args[1] if args.size() == 2 else "res://preview.png"
	if change_scene_to_file(scene) != OK:
		quit(1)
		return
	await process_frame
	await RenderingServer.frame_post_draw
	var image := root.get_texture().get_image()
	quit(image.save_png(output))
