shader_type spatial;
render_mode cull_back, diffuse_lambert;

// 2.5D 竞技场地板材质：支持未来直接挂载 Materialize/DeepBump 生成的 Albedo + Normal 贴图，
// 在尚未导入外部贴图时自动生成压暗青石/宣纸网格肌理，确保高密度战斗与技能高可读性。
uniform vec4 base_color : source_color = vec4(0.24, 0.25, 0.28, 1.0);
uniform vec4 grout_color : source_color = vec4(0.14, 0.15, 0.18, 1.0);
uniform vec4 accent_color : source_color = vec4(0.72, 0.22, 0.16, 1.0);
uniform float tile_scale = 8.0;
uniform float grain_strength : hint_range(0.0, 0.3) = 0.06;
uniform sampler2D floor_albedo : source_color, hint_default_white;
uniform sampler2D floor_normal : hint_normal;
uniform float use_external_tex : hint_range(0.0, 1.0) = 0.0;

float hash21(vec2 p) {
	p = fract(p * vec2(123.34, 456.21));
	p += dot(p, p + 45.32);
	return fract(p.x * p.y);
}

void fragment() {
	vec2 tiled_uv = UV * tile_scale;
	vec2 cell = floor(tiled_uv);
	vec2 local = fract(tiled_uv);

	// 交错青石砖缝 + 宣纸细颗粒
	float edge = min(min(local.x, 1.0 - local.x), min(local.y, 1.0 - local.y));
	float grout = 1.0 - smoothstep(0.02, 0.055, edge);
	float cell_var = (hash21(cell) - 0.5) * 0.07;
	float grain = (hash21(floor(UV * 190.0)) - 0.5) * grain_strength;

	// 边缘暗角（让战场中心略清亮、外围沉入墨影）
	vec2 centered = (UV - vec2(0.5)) * 2.0;
	float border_dist = max(abs(centered.x), abs(centered.y));
	float rim_line = smoothstep(0.92, 0.945, border_dist) - smoothstep(0.955, 0.975, border_dist);
	float vignette = smoothstep(0.65, 1.15, length(centered)) * 0.28;

	vec3 proc_col = mix(base_color.rgb + cell_var + grain, grout_color.rgb, grout * 0.72);
	proc_col = mix(proc_col, accent_color.rgb, clamp(rim_line, 0.0, 1.0) * 0.55);
	proc_col *= (1.0 - vignette);

	vec3 ext_col = texture(floor_albedo, tiled_uv * 0.5).rgb * base_color.rgb * 1.4;
	ALBEDO = mix(proc_col, ext_col, use_external_tex);
	if (use_external_tex > 0.5) {
		NORMAL_MAP = texture(floor_normal, tiled_uv * 0.5).rgb;
	}
	ROUGHNESS = 0.92;
	METALLIC = 0.0;
}
