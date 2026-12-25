shader_type spatial;
render_mode unshaded, cull_disabled, blend_mix, depth_draw_never;

// 水墨飞白刀光弧面着色器：支持后续挂载 7.1 黑白飞白笔触贴图与 7.2 噪点贴图，
// 当前版本内建程序化毛笔飞白溶解边缘与朱砂尖端高光。
uniform vec4 core_color : source_color = vec4(0.10, 0.09, 0.08, 1.0);
uniform vec4 tip_color : source_color = vec4(0.84, 0.22, 0.15, 1.0);
uniform float progress : hint_range(0.0, 1.0) = 0.25;

float hash21(vec2 p) {
	p = fract(p * vec2(234.34, 435.345));
	p += dot(p, p + 34.23);
	return fract(p.x * p.y);
}

void fragment() {
	// UV.x 沿挥刀弧度 0..1，UV.y 沿宽度 0..1（1 为外刃尖）
	float arc_mask = smoothstep(0.0, 0.14, UV.x) * (1.0 - smoothstep(0.76, 1.0, UV.x));
	float brush_streaks = sin(UV.y * 28.0 + UV.x * 6.0) * 0.16 + hash21(floor(vec2(UV.x * 24.0, UV.y * 42.0))) * 0.18;
	float width_shape = smoothstep(0.08, 0.45, UV.y) * (1.0 - smoothstep(0.85, 1.0, UV.y));
	float fade = 1.0 - smoothstep(0.25, 1.0, progress);
	float alpha = clamp((arc_mask * width_shape - progress * 0.55 + brush_streaks * 0.45) * 2.2 * fade, 0.0, 1.0);
	if (alpha < 0.04) {
		discard;
	}
	vec3 col = mix(core_color.rgb, tip_color.rgb, smoothstep(0.52, 0.92, UV.y));
	ALBEDO = col * (1.0 + 0.65 * smoothstep(0.65, 1.0, UV.y));
	ALPHA = alpha * 0.92;
}
