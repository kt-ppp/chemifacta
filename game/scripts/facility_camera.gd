extends Camera3D
## Metres in world space; independent of facility data and renderer.
var focus := Vector3(38, 0, 0)
var distance := 175.0
var yaw := 0.24
var pitch := deg_to_rad(36.0)
var input_enabled := false
var drag_button := 0
var drag_distance := 0.0

func _ready() -> void:
	fov = 44
	near = 0.5
	far = 1800
	update_pose()

func update_pose() -> void:
	focus.x = clampf(focus.x, -85, 170)
	focus.z = clampf(focus.z, -150, 150)
	distance = clampf(distance, 70, 430)
	pitch = clampf(pitch, deg_to_rad(25), deg_to_rad(88))
	position = focus + Vector3(sin(yaw) * cos(pitch), sin(pitch), cos(yaw) * cos(pitch)) * distance
	look_at(focus, Vector3.UP)

func _process(delta: float) -> void:
	if not input_enabled:
		return
	var movement := Vector2(float(Input.is_physical_key_pressed(KEY_D)) - float(Input.is_physical_key_pressed(KEY_A)), float(Input.is_physical_key_pressed(KEY_S)) - float(Input.is_physical_key_pressed(KEY_W)))
	if movement.length_squared() > 0:
		pan(movement.normalized() * delta * distance * 0.48)
	var turn := float(Input.is_physical_key_pressed(KEY_E)) - float(Input.is_physical_key_pressed(KEY_Q))
	yaw += turn * delta
	if Input.is_physical_key_pressed(KEY_PAGEUP):
		pitch += delta * 0.65
	if Input.is_physical_key_pressed(KEY_PAGEDOWN):
		pitch -= delta * 0.65
	update_pose()

func pan(amount: Vector2) -> void:
	focus += Vector3(cos(yaw) * amount.x + sin(yaw) * amount.y, 0, -sin(yaw) * amount.x + cos(yaw) * amount.y)
	update_pose()

func handle_event(event: InputEvent) -> void:
	if event is InputEventMouseButton:
		if event.button_index == MOUSE_BUTTON_WHEEL_UP and event.pressed:
			distance *= 0.90
		elif event.button_index == MOUSE_BUTTON_WHEEL_DOWN and event.pressed:
			distance *= 1.10
		elif event.button_index in [MOUSE_BUTTON_LEFT, MOUSE_BUTTON_MIDDLE, MOUSE_BUTTON_RIGHT]:
			if event.pressed:
				drag_button = event.button_index
				drag_distance = 0
			else:
				drag_button = 0
	if event is InputEventMouseMotion and drag_button != 0:
		drag_distance += event.relative.length()
		if drag_button == MOUSE_BUTTON_RIGHT:
			yaw -= event.relative.x * 0.006
			pitch += event.relative.y * 0.004
		else:
			pan(-event.relative * distance * 0.0017)
	update_pose()
