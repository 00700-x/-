shader_type spatial;
render_mode cull_back, diffuse_toon, specular_disabled;

// 《幽冥停摆》路线 1 核心三渲二水墨材质：
// 3 阶赛璐珞硬朗色块 + 冷青墨阴影偏色 + 朱砂/金雷轮廓逆光 + 2 帧受击闪白
uniform vec4 albedo_color : source_color = vec4(0.16, 0.15, 0.14, 1.0);
uniform sampler2D albedo_texture : source_color, hint_default_white;
uniform vec4 shadow_tint : source_color = vec4(0.24, 0.26, 0.34, 1.0);
uniform vec4 rim_color : source_color = vec4(0.84, 0.24, 0.17, 1.0);
uniform float rim_power : hint_range(1.0, 8.0) = 3.2;
uniform float rim_strength : hint_range(0.0, 2.0) = 0.55;
uniform float flash_amount : hint_range(0.0, 1.0) = 0.0;
uniform vec4 flash_color : source_color = vec4(1.0, 0.96, 0.90, 1.0);
uniform vec4 emissive_color : source_color = vec4(0.0, 0.0, 0.0, 1.0);
uniform float emissive_strength : hint_range(0.0, 4.0) = 0.0;

void fragment() {
	vec4 tex = texture(albedo_texture, UV);
	vec3 base = tex.rgb * albedo_color.rgb;
	ALBEDO = mix(base, flash_color.rgb, flash_amount);

	float fresnel = pow(1.0 - clamp(dot(NORMAL, VIEW), 0.0, 1.0), rim_power);
	vec3 rim = rim_color.rgb * smoothstep(0.32, 0.72, fresnel) * rim_strength;
	EMISSION = rim + emissive_color.rgb * emissive_strength + flash_color.rgb * flash_amount * 0.85;
	ROUGHNESS = 0.88;
	METALLIC = 0.0;
}

void light() {
	float ndl = dot(NORMAL, LIGHT);
	float atten = clamp(ATTENUATION, 0.0, 1.0);
	float lit = ndl * atten;
	// 哈迪斯式 3 阶硬切面阶梯明暗（暗部带青墨冷感，亮部干净通透）
	float band = smoothstep(-0.08, -0.02, lit) * 0.58 + smoothstep(0.32, 0.40, lit) * 0.42;
	vec3 shaded = mix(ALBEDO * shadow_tint.rgb, ALBEDO * 1.12, band);
	DIFFUSE_LIGHT += shaded * LIGHT_COLOR / PI;
}
