shader_type spatial;
render_mode unshaded;
#include "region_water.gdshaderinc"

varying vec2 point;
void vertex() {
	point = (MODEL_MATRIX * vec4(VERTEX,1.0)).xz;
}

void fragment() {
	float bank = bank_height(point);
	float pixel = max(length(dFdx(point)), length(dFdy(point)));
	if (bank > 0.0) {
		discard;
	}
	ALBEDO = water_color(point, bank, shore == 2, pixel);
}
