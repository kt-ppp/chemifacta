shader_type spatial;
uniform float lake_level = 320.0;
varying vec3 world;
void vertex() { world=(MODEL_MATRIX*vec4(VERTEX,1.0)).xyz; }
void fragment() {
	float footprint=max(length(dFdx(world.xz)),length(dFdy(world.xz)));
	float fade=1.0-smoothstep(3.0,40.0,footprint);
	float wave=sin(world.x*0.04+TIME*0.5)*cos(world.z*0.06+TIME*0.35)*fade;
	ALBEDO=mix(vec3(0.055,0.18,0.22),vec3(0.12,0.32,0.34),wave*0.05+0.5);
	METALLIC=0.22; ROUGHNESS=0.32;
	NORMAL_MAP=normalize(vec3(sin(world.x*0.11+TIME)*0.012*fade,cos(world.z*0.13+TIME)*0.012*fade,1.0))*0.5+0.5;
}
