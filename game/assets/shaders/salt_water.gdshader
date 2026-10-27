shader_type spatial;
render_mode diffuse_burley;
uniform sampler2D grain : repeat_enable, filter_linear_mipmap;
uniform float overlay_amount = 0.0;
varying vec3 world;

void vertex() {
	world = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
}

void fragment() {
	vec2 p = world.xz;
	float shore = -91.0 + sin(p.y * 0.016) * 9.0 + sin(p.y * 0.039) * 4.0;
	float depth = clamp((shore - p.x) / 115.0, 0.0, 1.0);
	vec3 color = mix(vec3(0.18, 0.54, 0.55), vec3(0.025, 0.16, 0.26), smoothstep(0.0, 1.0, depth));
	float ripple = texture(grain, p * vec2(0.04, 0.16) + TIME * vec2(0.003, 0.006)).r;
	color *= mix(0.93, 1.07, ripple);
	ALBEDO = mix(color, vec3(dot(color, vec3(0.2126, 0.7152, 0.0722))) * 0.45, overlay_amount);
	ROUGHNESS = mix(0.26, 0.85, overlay_amount);
	SPECULAR = mix(0.6, 0.1, overlay_amount);
	float a = sin(p.x * 2.0 + p.y * 1.1 + TIME * 0.7) * 0.012;
	float b = cos(p.y * 2.6 - TIME * 0.5) * 0.008;
	NORMAL_MAP = normalize(vec3(a, b, 1.0)) * 0.5 + 0.5;
}
