shader_type spatial;
render_mode unshaded, fog_disabled;
uniform sampler2D grain : filter_linear_mipmap, repeat_enable;
uniform float extent;
varying vec2 point;

void vertex() {
	point = (MODEL_MATRIX * vec4(VERTEX,1.0)).xz;
}

// Decorative isolines beyond the edge of the surveyed sheet. They do not
// extend the simulation grid, river network, or any geological layer.
void fragment() {
	vec2 p = point;
	float dist = length(p - clamp(p, vec2(0.0), vec2(extent)));
	float haze = smoothstep(0.0, extent * 0.85, dist);
	float relief = textureLod(grain, p / 138000.0, 1.35).r;
	float line = abs(fract(relief * 12.0 + 0.5) - 0.5);
	float stroke = max(0.022, fwidth(relief) * 22.0);
	float contour = (1.0 - smoothstep(0.0,stroke,line)) * (1.0 - smoothstep(0.12,0.36,stroke));
	vec3 ink = mix(vec3(0.067,0.119,0.139),vec3(0.15,0.235,0.245),relief);
	ink += vec3(0.034,0.05,0.051) * contour;
	ink *= 0.68 + 0.32 * smoothstep(0.0,1350.0,dist);
	ALBEDO = mix(ink,vec3(0.26,0.35,0.395),haze);
}
