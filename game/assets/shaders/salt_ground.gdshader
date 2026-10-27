shader_type spatial;
render_mode diffuse_burley;

// Deterministic, metre-scaled presentation; these bands are not a geology model.
uniform sampler2D grain : repeat_enable, filter_linear_mipmap;
uniform float overlay_amount = 0.0;
varying vec3 world;

void vertex() {
	world = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
}

void fragment() {
	vec2 p = world.xz;
	float shore = -91.0 + sin(p.y * 0.016) * 9.0 + sin(p.y * 0.039) * 4.0;
	float broad = texture(grain, p * 0.0015).r;
	float fine = texture(grain, p * 0.035).r;
	float bank = p.x - shore + (broad - 0.5) * 6.0;
	vec3 salt = mix(vec3(0.64, 0.63, 0.53), vec3(0.91, 0.90, 0.78), fine);
	// Warped polygon boundaries suggest cracked evaporite without image assets.
	vec2 cells = p * 0.7 + vec2(broad, texture(grain, p * 0.027).r) * 1.5;
	vec2 edge = abs(fract(cells) - 0.5);
	float cracks = smoothstep(0.455, 0.492, max(edge.x, edge.y));
	salt *= 1.0 - cracks * 0.23;
	vec3 mud = mix(vec3(0.23, 0.25, 0.23), vec3(0.40, 0.39, 0.30), broad);
	vec3 earth = mix(vec3(0.42, 0.34, 0.23), vec3(0.60, 0.49, 0.33), broad);
	earth *= mix(0.84, 1.12, fine);
	vec3 color = mix(salt, mud, smoothstep(12.0, 23.0, bank));
	color = mix(color, earth, smoothstep(25.0, 42.0, bank));
	color = mix(mud, color, smoothstep(-2.0, 2.0, bank));
	// A darker compacted service yard, softened by worn edges.
	float yard = (1.0 - smoothstep(94.0, 97.0, abs(p.x - 43.0))) * (1.0 - smoothstep(51.0, 53.0, abs(p.y)));
	color = mix(color, mix(vec3(0.30, 0.29, 0.23), vec3(0.44, 0.40, 0.30), broad) * mix(0.9, 1.08, fine), yard);
	float gray = dot(color, vec3(0.2126, 0.7152, 0.0722));
	ALBEDO = mix(color, vec3(gray) * 0.16, overlay_amount);
	ROUGHNESS = mix(0.91, 0.7, 1.0 - smoothstep(22.0, 32.0, bank));
	vec2 slope = vec2(texture(grain, p * 0.035 + vec2(0.008, 0.0)).r - fine, texture(grain, p * 0.035 + vec2(0.0, 0.008)).r - fine);
	NORMAL_MAP = normalize(vec3(-slope.x * 0.65, -slope.y * 0.65, 1.0)) * 0.5 + 0.5;
}
