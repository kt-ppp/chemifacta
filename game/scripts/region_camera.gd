extends Camera3D
## Same controls as M8. World coordinates and distances are metres.
var focus := Vector3(20000, 350, 20000)
var distance := 38000.0
var yaw := 0.28
var pitch := deg_to_rad(48.0)
var input_enabled := false
var drag_button := 0
var drag_distance := 0.0
var extent_m := 40000.0
var ground_height: Callable

func _ready() -> void:
	fov = 44
	update_pose()

func update_pose() -> void:
	focus.x = clampf(focus.x, 0, extent_m)
	focus.z = clampf(focus.z, 0, extent_m)
	distance = clampf(distance, 180, extent_m * 1.6)
	pitch = clampf(pitch, deg_to_rad(25), deg_to_rad(88))
	if ground_height.is_valid():
		focus.y = ground_height.call(focus.x, focus.z) + 15.0
	near = clampf(distance / 6000.0, 0.5, 12.0)
	far = maxf(90000, distance * 2.0)
	position = focus + Vector3(sin(yaw)*cos(pitch), sin(pitch), cos(yaw)*cos(pitch)) * distance
	look_at(focus, Vector3.UP)

func _process(delta: float) -> void:
	if not input_enabled:
		return
	var movement := Vector2(float(Input.is_physical_key_pressed(KEY_D))-float(Input.is_physical_key_pressed(KEY_A)), float(Input.is_physical_key_pressed(KEY_S))-float(Input.is_physical_key_pressed(KEY_W)))
	if movement.length_squared() > 0:
		pan(movement.normalized() * delta * distance * 0.48)
	yaw += (float(Input.is_physical_key_pressed(KEY_E))-float(Input.is_physical_key_pressed(KEY_Q))) * delta
	pitch += (float(Input.is_physical_key_pressed(KEY_PAGEUP))-float(Input.is_physical_key_pressed(KEY_PAGEDOWN))) * delta * 0.65
	update_pose()

func pan(amount: Vector2) -> void:
	focus += Vector3(cos(yaw)*amount.x+sin(yaw)*amount.y, 0, -sin(yaw)*amount.x+cos(yaw)*amount.y)
	update_pose()

func handle_event(event: InputEvent) -> void:
	if event is InputEventMouseButton:
		if event.pressed and event.button_index == MOUSE_BUTTON_WHEEL_UP:
			distance *= 0.85
		elif event.pressed and event.button_index == MOUSE_BUTTON_WHEEL_DOWN:
			distance *= 1.15
		elif event.button_index in [MOUSE_BUTTON_LEFT,MOUSE_BUTTON_MIDDLE,MOUSE_BUTTON_RIGHT]:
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
