shader_type spatial;
render_mode diffuse_lambert, specular_disabled;
#include "region_water.gdshaderinc"

uniform sampler2D forest_mask : filter_linear_mipmap, repeat_disable, hint_default_black;
uniform float forest_extent = 40000.0;
uniform sampler2D channels : filter_nearest, repeat_disable;
uniform bool lightweight;
uniform vec2 town = vec2(-1000.0);
varying vec3 world;

// The two half-segments meet in a quarter circle only at an elbow.
// Straight runs, sources and tributaries keep their common grid junction.
float channel_distance(vec2 p) {
	vec2 cell = round(p / spacing);
	vec4 arms = texelFetch(channels, ivec2(clamp(cell, vec2(0.0), vec2(textureSize(channels, 0) - 1))), 0);
	if (dot(arms, vec4(1.0)) == 0.0) {
		return spacing;
	}
	vec2 q = p - cell * spacing;
	if (arms.xy + arms.zw == vec2(1.0)) {
		float r = spacing * 0.39;
		vec2 delta = vec2(r) - q * (arms.zw - arms.xy);
		return abs(length(max(delta, vec2(0.0))) - r);
	}
	vec2 nearest = clamp(q, -arms.xy * spacing, arms.zw * spacing);
	return min(length(q - vec2(nearest.x,0.0)), length(q - vec2(0.0,nearest.y)));
}

void vertex() {
	world = (MODEL_MATRIX * vec4(VERTEX,1.0)).xyz;
}

void fragment() {
	vec2 p = world.xz;
	float pixel = max(length(dFdx(p)), length(dFdy(p)));
	vec2 rotated = mat2(vec2(0.8,0.6),vec2(-0.6,0.8)) * p;
	float field = texture(grain, p / 18700.0).r - 0.5;
	float patch = texture(grain, rotated / 2680.0).r - 0.5;
	float clump = texture(grain, p / 342.0).r - 0.5;
	float grit = 0.0;
	if (!lightweight) {
		grit = texture(grain, rotated / 37.0).r - 0.5;
	}
	float fleck = patch * 0.55 + clump * 0.59 + grit * 0.52;
	float bank = bank_height(p);
	float mountain = smoothstep(680.0, 1430.0, world.y + field * 520.0 + fleck * 270.0);
	vec3 loam = mix(vec3(0.43,0.34,0.235), vec3(0.61,0.53,0.34), 0.5 + field * 1.7 + patch);
	vec3 upland = mix(vec3(0.34,0.32,0.30), vec3(0.66,0.63,0.55), 0.5 + field + fleck);
	vec3 ground = mix(loam, upland, mountain);
	// Forest shares are percentages at cell centres. Break up the edges
	// across several canopy sizes while leaving the public mask untouched.
	vec2 drift = vec2(patch, field) * 325.0 + vec2(clump, patch) * 90.0;
	float share = texture(forest_mask, (p + drift) / forest_extent).r * 2.55;
	float woods = smoothstep(0.01, 0.48, share * (1.0 + fleck * 1.5));
	vec3 moss = mix(vec3(0.12,0.245,0.16), vec3(0.39,0.46,0.22), 0.52 + field + fleck * 1.8);
	ground = mix(ground, moss, woods * smoothstep(0.0, 3.0, bank));
	// Worn soil between the concentric blocks and on the central square.
	vec2 block = abs(p - town);
	float radius = length(block);
	float lane = abs(mod(radius - 82.0,25.0) - 12.5);
	float path = 1.0 - smoothstep(2.8,5.5,min(lane,min(block.x,block.y)*0.45) + grit * 3.0);
	float wear = max(path, 1.0 - smoothstep(52.0,70.0,radius)) * (1.0-smoothstep(2.0,8.0,pixel));
	float town_edge = lightweight ? 196.0 : 271.0;
	ground = mix(ground, mix(vec3(0.46,0.39,0.27),vec3(0.67,0.56,0.40),wear),
			1.0 - smoothstep(town_edge-15.0,town_edge+24.0,radius + fleck * 18.0));

	// A damp margin, pale crust on the salt flat, and a sandy sea shore.
	float edge = bank * (1.0 + field * 0.38 + fleck * 0.48);
	vec3 wet = vec3(0.29,0.34,0.27);
	if (shore == 1) {
		vec3 crust = mix(vec3(0.63,0.59,0.47),vec3(0.83,0.84,0.78),smoothstep(-0.19,0.16,fleck + field));
		wet = mix(vec3(0.36,0.47,0.43),crust,smoothstep(0.02,1.55,edge + fleck * 0.45));
		ground = mix(wet,ground,smoothstep(6.0,21.0,edge));
	} else if (shore == 2) {
		ground = mix(vec3(0.74,0.64,0.42),ground,smoothstep(3.0,12.0,edge));
	} else {
		ground = mix(wet,ground,smoothstep(0.0,4.0,edge));
	}

	float dist = channel_distance(p);
	float width = 17.0 + clamp(clump * 8.0 + patch * 6.0 + grit * 2.0,-4.5,4.5);
	float aa = clamp(pixel * 0.7, 0.22, spacing * 0.32);
	float river = 1.0 - smoothstep(max(width,aa) - aa, max(width,aa) + aa, dist);
	float margin = dist - width + fleck * 3.5;
	vec3 silt = mix(vec3(0.30,0.30,0.21),vec3(0.64,0.54,0.35),smoothstep(0.0,4.0,margin));
	ground = mix(ground,silt,1.0 - smoothstep(4.0,12.0,margin));
	ground *= 1.0 + fleck * 0.46;
	float shore_width = shore == 1 ? 0.065 : 1.05;
	float lake = 1.0 - smoothstep(0.0,shore_width,bank);
	float water = max(lake, river);
	float channel = smoothstep(0.0,0.85,1.0 - dist / max(width,aa));
	vec3 flow = mix(vec3(0.19,0.49,0.47),vec3(0.065,0.33,0.36),channel) + fleck * 0.15;
	vec3 color = mix(flow, water_color(p,bank,shore == 2), lake);
	ALBEDO = ground * (1.0 - water);
	EMISSION = color * water;
	ROUGHNESS = 0.96;
}
