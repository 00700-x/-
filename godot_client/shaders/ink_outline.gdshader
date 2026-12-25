shader_type spatial;
render_mode cull_front, unshaded;

// 反面法线膨胀黑墨粗轮廓线（next_pass 叠加在 ink_toon.gdshader 上，无需在 3D 贴图里画死黑线）
uniform vec4 outline_color : source_color = vec4(0.09, 0.08, 0.07, 1.0);
uniform float outline_width : hint_range(0.0, 0.15) = 0.032;

void vertex() {
	VERTEX += NORMAL * outline_width;
}

void fragment() {
	ALBEDO = outline_color.rgb;
}
