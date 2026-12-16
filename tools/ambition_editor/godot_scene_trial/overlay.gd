@tool
extends MeshInstance3D

const COLORS := {"room": Color.GOLD, "Solid": Color.SKY_BLUE,
	"OneWayPlatform": Color.LIGHT_GREEN, "LoadingZone": Color.HOT_PINK}

func _ready() -> void:
	var lines := ImmediateMesh.new()
	var ink := StandardMaterial3D.new()
	ink.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	ink.vertex_color_use_as_albedo = true
	ink.no_depth_test = true
	ink.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	ink.render_priority = 100
	lines.surface_begin(Mesh.PRIMITIVE_LINES, ink)
	var overlays = JSON.parse_string(FileAccess.get_file_as_string("res://overlay.json"))
	for shape: Dictionary in overlays:
		var rect: Array = shape.rect
		var z: float = shape.z
		var points := PackedVector3Array([
			Vector3(rect[0], rect[1], z), Vector3(rect[0] + rect[2], rect[1], z),
			Vector3(rect[0] + rect[2], rect[1] - rect[3], z), Vector3(rect[0], rect[1] - rect[3], z),
		])
		var edge_count := 1 if shape.kind == "OneWayPlatform" else 4
		for edge in edge_count:
			for index in [edge, (edge + 1) % 4]:
				lines.surface_set_color(COLORS[shape.kind])
				lines.surface_add_vertex(points[index])
	lines.surface_end()
	mesh = lines
