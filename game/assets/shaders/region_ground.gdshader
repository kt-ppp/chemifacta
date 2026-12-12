shader_type spatial;
render_mode diffuse_burley;
uniform float lake_level = 320.0;
// W3.1 shore of the region's water body (display only): 0 = none (fresh or
// brackish lake, river), 1 = salt lake (white evaporite band), 2 = sea (sand).
uniform int shore = 1;
// FIX13 woodland share of each terrain cell (display only; black without it).
uniform sampler2D forest_mask : filter_linear, repeat_disable, hint_default_black;
uniform float forest_extent = 40000.0;
varying vec3 world;
float hash(vec2 p) { return fract(sin(dot(p,vec2(127.1,311.7)))*43758.5453); }
float grain(vec2 p) {
	vec2 i=floor(p), f=fract(p); f=f*f*(3.0-2.0*f);
	return mix(mix(hash(i),hash(i+vec2(1,0)),f.x),mix(hash(i+vec2(0,1)),hash(i+vec2(1,1)),f.x),f.y);
}
void vertex() { world=(MODEL_MATRIX*vec4(VERTEX,1.0)).xyz; }
void fragment() {
	float footprint=max(length(dFdx(world.xz)),length(dFdy(world.xz)));
	float fine_weight=1.0-smoothstep(2.0,20.0,footprint);
	float broad=grain(world.xz*0.0005);
	float fine=mix(0.5,grain(world.xz*0.16),fine_weight);
	float bank=world.y-lake_level;
	vec3 dry=mix(vec3(0.30,0.255,0.195),vec3(0.43,0.355,0.265),broad);
	vec3 salt=mix(vec3(0.58,0.60,0.55),vec3(0.74,0.75,0.68),fine);
	vec3 mud=mix(vec3(0.20,0.25,0.23),vec3(0.38,0.38,0.29),broad);
	// Sand #C9B98A (sRGB) as linear albedo, with the same fine grain as the salt.
	vec3 sand=mix(vec3(0.54,0.45,0.24),vec3(0.62,0.52,0.28),fine);
	vec3 color;
	if (shore==1) {
		color=mix(mud,salt,smoothstep(-0.5,2.0,bank));
		color=mix(color,dry,smoothstep(8.0,22.0,bank+(broad-0.5)*5.0));
	} else if (shore==2) {
		color=mix(mud,sand,smoothstep(-0.5,1.0,bank));
		color=mix(color,dry,smoothstep(4.0,12.0,bank+(broad-0.5)*4.0));
	} else {
		color=mix(mud,dry,smoothstep(-0.5,3.0,bank+(broad-0.5)*2.0));
	}
	float strata=sin(world.y*0.045+broad*2.0)*0.012;
	color=mix(color,vec3(0.39,0.36,0.30)+strata,smoothstep(650.0,1350.0,world.y));
	float woodland=texture(forest_mask,world.xz/forest_extent).r*smoothstep(0.0,3.0,bank);
	float canopy=mix(0.75,1.25,grain(world.xz*0.004));
	color=mix(color,vec3(0.055,0.12,0.050),clamp(woodland*1.3*canopy,0.0,0.7));
	color*=mix(0.96,1.04,fine);
	ALBEDO=color;
	ROUGHNESS=0.94;
	NORMAL_MAP=normalize(vec3((grain(world.xz*0.16+vec2(0.04,0))-fine)*0.2*fine_weight,(grain(world.xz*0.16+vec2(0,0.04))-fine)*0.2*fine_weight,1.0))*0.5+0.5;
}
