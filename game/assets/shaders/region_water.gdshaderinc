// Heights are the public grid in metres. Read four R32F texels explicitly
// so the WebGL path does not require linear filtering of float textures.
uniform sampler2D elevations : filter_nearest, repeat_disable;
uniform sampler2D grain : filter_linear_mipmap, repeat_enable;
uniform float spacing = 250.0;
uniform float lake_level = 320.0;
uniform int shore = 1; // 0 ordinary, 1 salt lake, 2 sea

float bank_height(vec2 p) {
	vec2 g = clamp(p / spacing, vec2(0.0), vec2(textureSize(elevations, 0) - 1));
	ivec2 i = min(ivec2(g), textureSize(elevations, 0) - 2);
	vec2 f = g - vec2(i);
	float a = texelFetch(elevations, i, 0).r;
	float b = texelFetch(elevations, i + ivec2(1,0), 0).r;
	float c = texelFetch(elevations, i + ivec2(0,1), 0).r;
	float d = texelFetch(elevations, i + ivec2(1,1), 0).r;
	return mix(mix(a,b,f.x), mix(c,d,f.x), f.y) - lake_level;
}

vec3 water_color(vec2 p, float bank, bool sea, float pixel) {
	// Explicit mip levels also work inside the shore branch on land.
	float lod = log2(max(pixel,0.01) * 256.0);
	float n = textureLod(grain, p / 1840.0, lod - 10.85).r - 0.5;
	vec2 ripples = vec2(dot(p, vec2(0.8,0.6)), dot(p, vec2(-0.6,0.8)));
	float wave = textureLod(grain, ripples / vec2(132.0,26.0), lod - 4.7).r - 0.5;
	float depth = smoothstep(0.0, sea ? 18.0 : 0.43, -bank * (1.0 + n));
	vec3 deep = sea ? vec3(0.055,0.20,0.34) : vec3(0.045,0.255,0.31);
	vec3 shallows = sea ? vec3(0.19,0.48,0.53) : vec3(0.18,0.50,0.48);
	return mix(shallows, deep, depth) + n * 0.086 + wave * 0.13;
}
