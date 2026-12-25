extends Node3D

# ============================================================================
# 《幽冥停摆》Godot 4 路线 1（2.5D 等轴测 + 实时 3D 水墨三渲二）PoC 主控脚本
#
# 架构红线：
# - `CoreBridge` (Rust `game_core::CombatSandbox`) 是 100% 唯一的逻辑权威源；
# - 本脚本只做 60Hz 输入转发、3D 水墨三渲二渲染同步、刀光/粒子反馈与 HUD/立绘 UI；
# - 未来只需把外部工具生成的 `.glb` 放入 `res://assets/models/...`，即自动热替换灰模！
# ============================================================================

const WORLD_SCALE := 0.025 # 40px -> 1.0m（竞技场 1040×570px => 26m × 14.25m）
const META_SAVE_PATH := "user://save_meta.ron"

const SHADER_TOON: Shader = preload("res://shaders/ink_toon.gdshader")
const SHADER_OUTLINE: Shader = preload("res://shaders/ink_outline.gdshader")
const SHADER_FLOOR: Shader = preload("res://shaders/ink_floor.gdshader")
const SHADER_SLASH: Shader = preload("res://shaders/ink_slash.gdshader")

@onready var core: YoumingCoreBridge = $CoreBridge

var camera_rig: Node3D
var camera: Camera3D
var sun_light: DirectionalLight3D
var world_env: WorldEnvironment
var floor_mesh: MeshInstance3D
var floor_mat: ShaderMaterial

var actors_root: Node3D
var env_root: Node3D
var fx_root: Node3D
var dynamic_fx_root: Node3D

var player_root: Node3D
var player_visual: Node3D
var player_weapon_pivot: Node3D
var player_toon_mats: Array[ShaderMaterial] = []

var enemy_nodes: Dictionary = {} # enemy_id (int) -> Dictionary{root, visual, mats, hp_bar, armor_bar, kind}
var last_room_sig: String = ""
var last_aim_dir := Vector2(0.0, 1.0)
var shake_strength: float = 0.0
var shake_dir := Vector3.ZERO
var slash_vfx_list: Array[Dictionary] = []
var callout_vfx_list: Array[Dictionary] = []

# 输入边沿锁存
var pending_attack := false
var pending_special := false
var pending_cast := false
var pending_dash := false
var pending_hex := false
var pending_interact := false

# 移动端触控状态（Android 默认开启，桌面按 F4 切换预览）
var touch_enabled := false
var touch_move := Vector2.ZERO
var touch_attack_held := false
var touch_special_held := false
var touch_cast_held := false
var touch_dash_held := false
var touch_layer: Control
var joy_touch_idx := -1
var joy_origin := Vector2.ZERO
var joy_knob: Panel

# UI 引用
var hud_title: Label
var hud_vitals: Label
var hud_hp_bar: ProgressBar
var hud_magick_bar: ProgressBar
var hud_hex_bar: ProgressBar
var hud_room_label: Label
var hud_boss_panel: PanelContainer
var hud_boss_title: Label
var hud_boss_hp: ProgressBar
var hud_boss_armor: ProgressBar
var interact_btn: Button
var modal_panel: PanelContainer
var modal_title: Label
var modal_box: VBoxContainer
var settlement_panel: PanelContainer
var settlement_label: Label
var last_overlay_sig := ""

func _ready() -> void:
	touch_enabled = OS.has_feature("android") or OS.has_feature("ios")
	_load_meta_save()
	_setup_3d_stage()
	_setup_player_actor()
	_setup_hud_ui()
	_setup_touch_ui()
	_sync_from_snapshot(core.get_world_snapshot(), 0.016)

func _load_meta_save() -> void:
	if FileAccess.file_exists(META_SAVE_PATH):
		var raw := FileAccess.get_file_as_string(META_SAVE_PATH)
		if not raw.is_empty():
			core.import_meta_ron(raw)

func _flush_meta_save() -> void:
	if core.is_meta_dirty():
		core.clear_meta_dirty()
		var f := FileAccess.open(META_SAVE_PATH, FileAccess.WRITE)
		if f != null:
			f.store_string(core.export_meta_ron())
			f.close()

func _setup_3d_stage() -> void:
	# 1. 世界环境（宣纸暖灰底色 + 轻量辉光 Glow + ACES 色调映射）
	world_env = WorldEnvironment.new()
	var env := Environment.new()
	env.background_mode = Environment.BG_COLOR
	env.background_color = Color(0.11, 0.12, 0.14)
	env.ambient_light_source = Environment.AMBIENT_SOURCE_COLOR
	env.ambient_light_color = Color(0.68, 0.67, 0.64)
	env.ambient_light_energy = 0.72
	env.tonemap_mode = Environment.TONE_MAPPER_ACES
	env.glow_enabled = true
	env.glow_intensity = 0.45
	env.glow_bloom = 0.18
	env.glow_hdr_threshold = 1.05
	world_env.environment = env
	add_child(world_env)

	# 2. 主方向光（带实时阴影贴图，营造 2.5D 立体体积）
	sun_light = DirectionalLight3D.new()
	sun_light.rotation_degrees = Vector3(-52.0, 28.0, 0.0)
	sun_light.light_energy = 1.35
	sun_light.light_color = Color(1.0, 0.95, 0.86)
	sun_light.shadow_enabled = true
	sun_light.shadow_blur = 1.4
	add_child(sun_light)

	# 3. 哈迪斯式斜 42° 正交等轴测相机（WASD 与屏幕上下左右严格对齐）
	camera_rig = Node3D.new()
	add_child(camera_rig)
	camera = Camera3D.new()
	camera.projection = Camera3D.PROJECTION_ORTHOGONAL
	camera.size = 15.2
	camera.near = 0.5
	camera.far = 120.0
	camera_rig.add_child(camera)
	camera.look_at_from_position(Vector3(0.0, 18.5, 19.5), Vector3.ZERO, Vector3.UP)

	# 4. 2.5D 竞技场地板与深渊边框台座
	floor_mesh = MeshInstance3D.new()
	var plane := BoxMesh.new()
	plane.size = Vector3(26.6, 0.4, 14.8)
	floor_mesh.mesh = plane
	floor_mesh.position = Vector3(0.0, -0.2, 0.0)
	floor_mat = ShaderMaterial.new()
	floor_mat.shader = SHADER_FLOOR
	floor_mesh.material_override = floor_mat
	add_child(floor_mesh)

	# 挂载外部地板贴图钩子（放入 res://assets/textures/floors/ghost_market_albedo.png 即自动生效）
	if ResourceLoader.exists("res://assets/textures/floors/ghost_market_albedo.png"):
		floor_mat.set_shader_parameter("floor_albedo", load("res://assets/textures/floors/ghost_market_albedo.png"))
		floor_mat.set_shader_parameter("use_external_tex", 1.0)
		if ResourceLoader.exists("res://assets/textures/floors/ghost_market_normal.png"):
			floor_mat.set_shader_parameter("floor_normal", load("res://assets/textures/floors/ghost_market_normal.png"))

	env_root = Node3D.new()
	actors_root = Node3D.new()
	fx_root = Node3D.new()
	dynamic_fx_root = Node3D.new()
	add_child(env_root)
	add_child(actors_root)
	add_child(fx_root)
	add_child(dynamic_fx_root)

func _make_ink_toon_material(albedo: Color, rim: Color = Color(0.84, 0.24, 0.17), outline_w: float = 0.032) -> ShaderMaterial:
	var outline := ShaderMaterial.new()
	outline.shader = SHADER_OUTLINE
	outline.set_shader_parameter("outline_width", outline_w)
	outline.set_shader_parameter("outline_color", Color(0.08, 0.07, 0.06, 1.0))

	var mat := ShaderMaterial.new()
	mat.shader = SHADER_TOON
	mat.set_shader_parameter("albedo_color", albedo)
	mat.set_shader_parameter("rim_color", rim)
	mat.set_shader_parameter("rim_strength", 0.55)
	mat.next_pass = outline
	return mat

func _make_contact_shadow(radius_m: float) -> MeshInstance3D:
	var disc := MeshInstance3D.new()
	var cyl := CylinderMesh.new()
	cyl.top_radius = radius_m
	cyl.bottom_radius = radius_m * 1.08
	cyl.height = 0.02
	disc.mesh = cyl
	disc.position = Vector3(0.0, 0.015, 0.0)
	disc.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	var mat := StandardMaterial3D.new()
	mat.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	mat.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	mat.albedo_color = Color(0.04, 0.04, 0.06, 0.42)
	disc.material_override = mat
	return disc

func _apply_toon_recursive(node: Node, mats_out: Array[ShaderMaterial], rim: Color) -> void:
	if node is MeshInstance3D:
		var mi := node as MeshInstance3D
		var base_col := Color(0.85, 0.83, 0.80)
		var base_tex: Texture2D = null
		var active_mat := mi.get_active_material(0)
		if active_mat is StandardMaterial3D:
			var sm := active_mat as StandardMaterial3D
			base_col = sm.albedo_color
			base_tex = sm.albedo_texture
		var toon := _make_ink_toon_material(base_col, rim, 0.026)
		if base_tex != null:
			toon.set_shader_parameter("albedo_texture", base_tex)
		mi.material_override = toon
		mats_out.append(toon)
	for child in node.get_children():
		_apply_toon_recursive(child, mats_out, rim)

func _try_instantiate_glb(path: String, mats_out: Array[ShaderMaterial], rim: Color) -> Node3D:
	if not ResourceLoader.exists(path):
		return null
	var packed := load(path)
	if packed is PackedScene:
		var inst := (packed as PackedScene).instantiate() as Node3D
		if inst != null:
			_apply_toon_recursive(inst, mats_out, rim)
			return inst
	return null

func _setup_player_actor() -> void:
	player_root = Node3D.new()
	actors_root.add_child(player_root)
	player_root.add_child(_make_contact_shadow(0.56))

	player_visual = Node3D.new()
	player_root.add_child(player_visual)

	# 优先热加载外部 3D 主角模型（放入 res://assets/models/characters/hero.glb 自动替换灰模！）
	var glb := _try_instantiate_glb("res://assets/models/characters/hero.glb", player_toon_mats, Color(0.90, 0.28, 0.18))
	if glb != null:
		player_visual.add_child(glb)
		player_weapon_pivot = Node3D.new()
		player_visual.add_child(player_weapon_pivot)
		return

	# Phase 0 风格化三渲二水墨主角灰模（玄黑官袍 + 朱砂腰带/发带 + 高发髻 + 巨型判官笔）
	var robe_mat := _make_ink_toon_material(Color(0.16, 0.16, 0.19), Color(0.90, 0.28, 0.18), 0.032)
	var sash_mat := _make_ink_toon_material(Color(0.76, 0.20, 0.15), Color(1.0, 0.45, 0.25), 0.026)
	var skin_mat := _make_ink_toon_material(Color(0.92, 0.85, 0.77), Color(0.95, 0.70, 0.50), 0.025)
	var gold_mat := _make_ink_toon_material(Color(0.78, 0.58, 0.22), Color(1.0, 0.85, 0.40), 0.024)
	player_toon_mats = [robe_mat, sash_mat, skin_mat, gold_mat]

	# 下摆官袍锥体
	var body := MeshInstance3D.new()
	var body_mesh := CylinderMesh.new()
	body_mesh.top_radius = 0.24
	body_mesh.bottom_radius = 0.42
	body_mesh.height = 1.05
	body.mesh = body_mesh
	body.position = Vector3(0.0, 0.56, 0.0)
	body.material_override = robe_mat
	player_visual.add_child(body)

	# 朱砂宽腰带
	var sash := MeshInstance3D.new()
	var sash_mesh := CylinderMesh.new()
	sash_mesh.top_radius = 0.31
	sash_mesh.bottom_radius = 0.33
	sash_mesh.height = 0.16
	sash.mesh = sash_mesh
	sash.position = Vector3(0.0, 0.68, 0.0)
	sash.material_override = sash_mat
	player_visual.add_child(sash)

	# 头部 + 高发髻 + 飘扬朱砂发带
	var head := MeshInstance3D.new()
	var head_mesh := SphereMesh.new()
	head_mesh.radius = 0.23
	head_mesh.height = 0.46
	head.mesh = head_mesh
	head.position = Vector3(0.0, 1.28, 0.0)
	head.material_override = skin_mat
	player_visual.add_child(head)

	var topknot := MeshInstance3D.new()
	var tk_mesh := CylinderMesh.new()
	tk_mesh.top_radius = 0.10
	tk_mesh.bottom_radius = 0.14
	tk_mesh.height = 0.22
	topknot.mesh = tk_mesh
	topknot.position = Vector3(0.0, 1.54, -0.02)
	topknot.material_override = robe_mat
	player_visual.add_child(topknot)

	var ribbon := MeshInstance3D.new()
	var rib_mesh := BoxMesh.new()
	rib_mesh.size = Vector3(0.11, 0.06, 0.52)
	ribbon.mesh = rib_mesh
	ribbon.position = Vector3(0.0, 1.46, -0.28)
	ribbon.rotation_degrees = Vector3(-18.0, 0.0, 0.0)
	ribbon.material_override = sash_mat
	player_visual.add_child(ribbon)

	# 巨型「判官笔」武器挂点（随普攻/特技实时挥舞！）
	player_weapon_pivot = Node3D.new()
	player_weapon_pivot.position = Vector3(0.36, 0.82, 0.12)
	player_visual.add_child(player_weapon_pivot)

	var shaft := MeshInstance3D.new()
	var shaft_mesh := CylinderMesh.new()
	shaft_mesh.top_radius = 0.045
	shaft_mesh.bottom_radius = 0.055
	shaft_mesh.height = 1.65
	shaft.mesh = shaft_mesh
	shaft.position = Vector3(0.0, 0.0, 0.55)
	shaft.rotation_degrees = Vector3(90.0, 0.0, 0.0)
	shaft.material_override = robe_mat
	player_weapon_pivot.add_child(shaft)

	var ferrule := MeshInstance3D.new()
	var fer_mesh := CylinderMesh.new()
	fer_mesh.top_radius = 0.075
	fer_mesh.bottom_radius = 0.075
	fer_mesh.height = 0.14
	ferrule.mesh = fer_mesh
	ferrule.position = Vector3(0.0, 0.0, 1.24)
	ferrule.rotation_degrees = Vector3(90.0, 0.0, 0.0)
	ferrule.material_override = gold_mat
	player_weapon_pivot.add_child(ferrule)

	var tip := MeshInstance3D.new()
	var tip_mesh := CylinderMesh.new()
	tip_mesh.top_radius = 0.008
	tip_mesh.bottom_radius = 0.10
	tip_mesh.height = 0.36
	tip.mesh = tip_mesh
	tip.position = Vector3(0.0, 0.0, 1.46)
	tip.rotation_degrees = Vector3(90.0, 0.0, 0.0)
	tip.material_override = sash_mat
	player_weapon_pivot.add_child(tip)

func _build_enemy_node(enemy_d: Dictionary) -> Dictionary:
	var kind: String = str(enemy_d.get("kind", "paper_grunt"))
	var is_boss: bool = bool(enemy_d.get("is_boss", false))
	var is_dummy: bool = bool(enemy_d.get("is_dummy", false))
	var radius_m: float = float(enemy_d.get("radius", 20.0)) * WORLD_SCALE

	var root := Node3D.new()
	actors_root.add_child(root)
	root.add_child(_make_contact_shadow(radius_m * 1.15))

	var visual := Node3D.new()
	root.add_child(visual)

	var mats: Array[ShaderMaterial] = []
	var rim := Color(0.92, 0.68, 0.22) if is_boss else Color(0.76, 0.24, 0.18)
	var glb := _try_instantiate_glb("res://assets/models/enemies/%s.glb" % kind, mats, rim)
	if glb != null:
		visual.add_child(glb)
	elif is_dummy:
		# 练功木桩：原木草靶 + 背面醒目朱砂背刺靶心
		var wood_mat := _make_ink_toon_material(Color(0.76, 0.66, 0.48), Color(0.88, 0.56, 0.24), 0.03)
		var red_mat := _make_ink_toon_material(Color(0.82, 0.20, 0.16), Color(1.0, 0.42, 0.28), 0.026)
		mats = [wood_mat, red_mat]

		var post := MeshInstance3D.new()
		var pm := CylinderMesh.new()
		pm.top_radius = 0.28
		pm.bottom_radius = 0.34
		pm.height = 1.35
		post.mesh = pm
		post.position = Vector3(0.0, 0.68, 0.0)
		post.material_override = wood_mat
		visual.add_child(post)

		var arms := MeshInstance3D.new()
		var am := BoxMesh.new()
		am.size = Vector3(1.05, 0.18, 0.18)
		arms.mesh = am
		arms.position = Vector3(0.0, 1.02, 0.0)
		arms.material_override = wood_mat
		visual.add_child(arms)

		# 背面朱砂靶心（提示玩家绕后触发背刺）
		var target := MeshInstance3D.new()
		var tm := CylinderMesh.new()
		tm.top_radius = 0.24
		tm.bottom_radius = 0.24
		tm.height = 0.08
		target.mesh = tm
		target.position = Vector3(0.0, 0.90, -0.32)
		target.rotation_degrees = Vector3(90.0, 0.0, 0.0)
		target.material_override = red_mat
		visual.add_child(target)
	else:
		# 差异化剪影 3D 敌人灰模（按纸扎/重甲/黑白无常/Boss 配色与高矮胖瘦区分）
		var body_col := Color(0.86, 0.83, 0.76)
		var accent_col := Color(0.74, 0.20, 0.16)
		var height := 1.15
		if kind == "bronze_yaksha" or kind == "fallen_soldier":
			body_col = Color(0.32, 0.42, 0.38)
			accent_col = Color(0.88, 0.66, 0.20)
			height = 1.48
		elif kind == "white_guard":
			body_col = Color(0.92, 0.93, 0.94)
			accent_col = Color(0.25, 0.68, 0.62)
			height = 1.85
		elif kind == "black_guard":
			body_col = Color(0.14, 0.14, 0.17)
			accent_col = Color(0.86, 0.26, 0.18)
			height = 1.45
		elif is_boss:
			body_col = Color(0.24, 0.16, 0.22)
			accent_col = Color(0.92, 0.70, 0.22)
			height = 1.95

		var main_mat := _make_ink_toon_material(body_col, rim, 0.035 if is_boss else 0.028)
		var acc_mat := _make_ink_toon_material(accent_col, rim, 0.024)
		mats = [main_mat, acc_mat]

		var torso := MeshInstance3D.new()
		var tm := CylinderMesh.new()
		tm.top_radius = radius_m * 0.68
		tm.bottom_radius = radius_m * 0.92
		tm.height = height
		torso.mesh = tm
		torso.position = Vector3(0.0, height * 0.5, 0.0)
		torso.material_override = main_mat
		visual.add_child(torso)

		var head := MeshInstance3D.new()
		var hm := SphereMesh.new()
		hm.radius = radius_m * 0.48
		hm.height = radius_m * 0.96
		head.mesh = hm
		head.position = Vector3(0.0, height + radius_m * 0.34, 0.0)
		head.material_override = main_mat
		visual.add_child(head)

		var crest := MeshInstance3D.new()
		var cm := BoxMesh.new()
		cm.size = Vector3(radius_m * 1.4, 0.22, radius_m * 0.55)
		crest.mesh = cm
		crest.position = Vector3(0.0, height * 0.78, 0.0)
		crest.material_override = acc_mat
		visual.add_child(crest)

	# 头顶 3D 血条与名称标签
	var lbl := Label3D.new()
	lbl.text = str(enemy_d.get("name", ""))
	lbl.font_size = 28
	lbl.pixel_size = 0.0085
	lbl.billboard = BaseMaterial3D.BILLBOARD_ENABLED
	lbl.modulate = Color(0.98, 0.94, 0.86)
	lbl.outline_modulate = Color(0.08, 0.07, 0.06)
	lbl.outline_size = 8
	lbl.position = Vector3(0.0, 2.35 if is_boss else 1.85, 0.0)
	root.add_child(lbl)

	return {
		"root": root,
		"visual": visual,
		"mats": mats,
		"label": lbl,
		"kind": kind,
	}

func _rebuild_room_environment(snap: Dictionary) -> void:
	for child in env_root.get_children():
		child.queue_free()

	var flow: String = str(snap.get("flow", "hub"))
	var biome: String = str(snap.get("biome", "ghost_market"))

	# 按生态区切换地板与环境色温
	var base_c := Color(0.24, 0.27, 0.30)
	var grout_c := Color(0.12, 0.14, 0.17)
	var acc_c := Color(0.76, 0.22, 0.16)
	var lantern_c := Color(1.0, 0.56, 0.24)
	if flow == "hub":
		base_c = Color(0.32, 0.27, 0.23)
		grout_c = Color(0.18, 0.14, 0.11)
		acc_c = Color(0.84, 0.54, 0.22)
		lantern_c = Color(1.0, 0.66, 0.30)
	elif biome == "blood_river":
		base_c = Color(0.24, 0.20, 0.20)
		grout_c = Color(0.34, 0.12, 0.12)
		lantern_c = Color(0.35, 0.90, 0.82)
	elif biome == "paper_village" or biome == "shu_road" or biome == "ruined_yaochi" or biome == "south_gate":
		base_c = Color(0.54, 0.52, 0.49)
		grout_c = Color(0.36, 0.35, 0.34)
		acc_c = Color(0.78, 0.62, 0.24)
		lantern_c = Color(1.0, 0.82, 0.46)

	floor_mat.set_shader_parameter("base_color", base_c)
	floor_mat.set_shader_parameter("grout_color", grout_c)
	floor_mat.set_shader_parameter("accent_color", acc_c)

	# 1. 立体青石断柱障碍物（自动支持外部 res://assets/models/props/pillar.glb）
	var pillar_mat := _make_ink_toon_material(Color(0.38, 0.41, 0.44), acc_c, 0.032)
	for o in snap.get("obstacles", []):
		var ox: float = float(o["x"]) * WORLD_SCALE
		var oz: float = -float(o["y"]) * WORLD_SCALE
		var hx: float = float(o["hx"]) * WORLD_SCALE
		var hz: float = float(o["hy"]) * WORLD_SCALE
		var node := Node3D.new()
		node.position = Vector3(ox, 0.0, oz)
		env_root.add_child(node)
		node.add_child(_make_contact_shadow(maxf(hx, hz) * 1.25))
		var box := MeshInstance3D.new()
		var bm := BoxMesh.new()
		bm.size = Vector3(hx * 2.0, 2.35, hz * 2.0)
		box.mesh = bm
		box.position = Vector3(0.0, 1.18, 0.0)
		box.material_override = pillar_mat
		node.add_child(box)

	# 2. 动态点光源灯笼柱（照亮地板与 3D 角色边缘光）
	var post_mat := _make_ink_toon_material(Color(0.16, 0.14, 0.13), lantern_c, 0.024)
	var bulb_mat := StandardMaterial3D.new()
	bulb_mat.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	bulb_mat.albedo_color = lantern_c * 1.4
	for l in snap.get("lanterns", []):
		var lx: float = float(l["x"]) * WORLD_SCALE
		var lz: float = -float(l["y"]) * WORLD_SCALE
		var post := Node3D.new()
		post.position = Vector3(lx, 0.0, lz)
		env_root.add_child(post)

		var pole := MeshInstance3D.new()
		var pm := CylinderMesh.new()
		pm.top_radius = 0.07
		pm.bottom_radius = 0.10
		pm.height = 2.4
		pole.mesh = pm
		pole.position = Vector3(0.0, 1.2, 0.0)
		pole.material_override = post_mat
		post.add_child(pole)

		var lamp := MeshInstance3D.new()
		var lm := SphereMesh.new()
		lm.radius = 0.24
		lm.height = 0.42
		lamp.mesh = lm
		lamp.position = Vector3(0.0, 2.35, 0.0)
		lamp.material_override = bulb_mat
		post.add_child(lamp)

		var light := OmniLight3D.new()
		light.position = Vector3(0.0, 2.4, 0.0)
		light.light_color = lantern_c
		light.light_energy = 2.4
		light.omni_range = 8.2
		light.omni_attenuation = 1.6
		post.add_child(light)

	# 3. 忘川茶肆立体设施与 NPC 占位模型
	for st in snap.get("hub_stations", []):
		var sx: float = float(st["x"]) * WORLD_SCALE
		var sz: float = -float(st["y"]) * WORLD_SCALE
		var sid: String = str(st["id"])
		var slabel: String = str(st["label"])
		var st_node := Node3D.new()
		st_node.position = Vector3(sx, 0.0, sz)
		env_root.add_child(st_node)
		st_node.add_child(_make_contact_shadow(0.68))

		var col := Color(0.76, 0.22, 0.16)
		if sid == "gate_heaven":
			col = Color(0.86, 0.66, 0.24)
		elif sid == "arcana_altar":
			col = Color(0.18, 0.56, 0.56)
		elif sid == "weapon_rack":
			col = Color(0.32, 0.28, 0.25)
		elif sid != "gate_underworld":
			col = Color(0.42, 0.54, 0.48)

		var mat := _make_ink_toon_material(col, col.lightened(0.35), 0.03)
		var mesh_inst := MeshInstance3D.new()
		if sid == "gate_underworld" or sid == "gate_heaven":
			var gate := BoxMesh.new()
			gate.size = Vector3(2.2, 2.4, 0.45)
			mesh_inst.mesh = gate
			mesh_inst.position = Vector3(0.0, 1.2, 0.0)
		else:
			var cyl := CylinderMesh.new()
			cyl.top_radius = 0.36
			cyl.bottom_radius = 0.48
			cyl.height = 1.25
			mesh_inst.mesh = cyl
			mesh_inst.position = Vector3(0.0, 0.62, 0.0)
		mesh_inst.material_override = mat
		st_node.add_child(mesh_inst)

		var lbl := Label3D.new()
		lbl.text = slabel
		lbl.font_size = 30
		lbl.pixel_size = 0.0085
		lbl.billboard = BaseMaterial3D.BILLBOARD_ENABLED
		lbl.modulate = Color(0.98, 0.94, 0.86)
		lbl.outline_modulate = Color(0.08, 0.07, 0.06)
		lbl.outline_size = 8
		lbl.position = Vector3(0.0, 2.65 if sid.begins_with("gate_") else 1.85, 0.0)
		st_node.add_child(lbl)

	# 4. 房间出口石门（解锁后高亮发光）
	var doors_unlocked: bool = bool(snap.get("doors_unlocked", false))
	for d in snap.get("doors", []):
		var dx: float = float(d["x"]) * WORLD_SCALE
		var dz: float = -float(d["y"]) * WORLD_SCALE
		var door_node := Node3D.new()
		door_node.position = Vector3(dx, 0.0, dz)
		env_root.add_child(door_node)
		var dcol := Color(0.88, 0.66, 0.24) if doors_unlocked else Color(0.28, 0.28, 0.32)
		var dmat := _make_ink_toon_material(dcol, dcol, 0.03)
		if doors_unlocked:
			dmat.set_shader_parameter("emissive_color", dcol)
			dmat.set_shader_parameter("emissive_strength", 0.55)
		var arch := MeshInstance3D.new()
		var am := BoxMesh.new()
		am.size = Vector3(1.85, 2.2, 0.42)
		arch.mesh = am
		arch.position = Vector3(0.0, 1.1, 0.0)
		arch.material_override = dmat
		door_node.add_child(arch)

		var lbl := Label3D.new()
		lbl.text = "%s (%s)" % [str(d["reward_label"]), str(d["next_kind"])]
		lbl.font_size = 28
		lbl.pixel_size = 0.0085
		lbl.billboard = BaseMaterial3D.BILLBOARD_ENABLED
		lbl.modulate = Color(1.0, 0.92, 0.72) if doors_unlocked else Color(0.65, 0.65, 0.68)
		lbl.outline_modulate = Color(0.08, 0.07, 0.06)
		lbl.outline_size = 8
		lbl.position = Vector3(0.0, 2.55, 0.0)
		door_node.add_child(lbl)

func _spawn_slash_arc(pos_2d: Vector2, dir_2d: Vector2, action: String) -> void:
	var radius := 2.4
	var tip_col := Color(0.88, 0.22, 0.16)
	var life := 0.18
	if action == "attack_3" or action == "dash_strike":
		radius = 3.1
		life = 0.24
	elif action == "special":
		radius = 3.8
		tip_col = Color(0.20, 0.74, 0.76)
	elif action == "omega_attack" or action == "omega_special":
		radius = 4.4
		tip_col = Color(0.98, 0.74, 0.22)
		life = 0.30
		shake_strength = maxf(shake_strength, 0.32)

	var st := SurfaceTool.new()
	st.begin(Mesh.PRIMITIVE_TRIANGLES)
	var segs := 14
	var half_arc := deg_to_rad(78.0)
	var inner_r := radius * 0.45
	for i in range(segs):
		var t0 := float(i) / float(segs)
		var t1 := float(i + 1) / float(segs)
		var a0 := lerpf(-half_arc, half_arc, t0)
		var a1 := lerpf(-half_arc, half_arc, t1)
		var p00 := Vector3(sin(a0) * inner_r, 0.0, cos(a0) * inner_r)
		var p01 := Vector3(sin(a0) * radius, 0.0, cos(a0) * radius)
		var p10 := Vector3(sin(a1) * inner_r, 0.0, cos(a1) * inner_r)
		var p11 := Vector3(sin(a1) * radius, 0.0, cos(a1) * radius)
		st.set_uv(Vector2(t0, 0.0)); st.add_vertex(p00)
		st.set_uv(Vector2(t0, 1.0)); st.add_vertex(p01)
		st.set_uv(Vector2(t1, 1.0)); st.add_vertex(p11)
		st.set_uv(Vector2(t0, 0.0)); st.add_vertex(p00)
		st.set_uv(Vector2(t1, 1.0)); st.add_vertex(p11)
		st.set_uv(Vector2(t1, 0.0)); st.add_vertex(p10)

	var mi := MeshInstance3D.new()
	mi.mesh = st.commit()
	var mat := ShaderMaterial.new()
	mat.shader = SHADER_SLASH
	mat.set_shader_parameter("tip_color", tip_col)
	mat.set_shader_parameter("progress", 0.0)
	mi.material_override = mat
	mi.position = Vector3(pos_2d.x * WORLD_SCALE, 0.92, -pos_2d.y * WORLD_SCALE)
	var angle := atan2(dir_2d.x, -dir_2d.y)
	mi.rotation = Vector3(0.0, angle, 0.0)
	fx_root.add_child(mi)
	slash_vfx_list.append({"node": mi, "mat": mat, "age": 0.0, "life": life})

func _spawn_callout(pos_2d: Vector2, text: String, col: Color, size: int = 34) -> void:
	var lbl := Label3D.new()
	lbl.text = text
	lbl.font_size = size
	lbl.pixel_size = 0.009
	lbl.billboard = BaseMaterial3D.BILLBOARD_ENABLED
	lbl.modulate = col
	lbl.outline_modulate = Color(0.08, 0.07, 0.06)
	lbl.outline_size = 10
	lbl.position = Vector3(pos_2d.x * WORLD_SCALE, 1.6, -pos_2d.y * WORLD_SCALE)
	fx_root.add_child(lbl)
	callout_vfx_list.append({"node": lbl, "age": 0.0, "life": 0.62})

func _handle_combat_events(events: Array) -> void:
	for ev in events:
		var kind: String = str(ev.get("kind", ""))
		if kind == "action_started":
			var act: String = str(ev.get("action", ""))
			if act in ["attack_1", "attack_2", "attack_3", "dash_strike", "special", "omega_attack", "omega_special"]:
				_spawn_slash_arc(Vector2(float(ev["x"]), float(ev["y"])), Vector2(float(ev["dx"]), float(ev["dy"])), act)
		elif kind == "enemy_hit":
			var dmg := int(round(float(ev.get("damage", 0.0))))
			var bs := bool(ev.get("backstab", false))
			var cr := bool(ev.get("crit", false))
			var txt := str(dmg)
			var col := Color(0.98, 0.94, 0.86)
			if bs and cr:
				txt = "背刺暴击 %d!" % dmg
				col = Color(1.0, 0.82, 0.24)
			elif bs:
				txt = "背刺 %d" % dmg
				col = Color(0.95, 0.30, 0.22)
			elif cr:
				txt = "暴击 %d!" % dmg
				col = Color(1.0, 0.84, 0.28)
			_spawn_callout(Vector2(float(ev["x"]), float(ev["y"])), txt, col, 40 if (bs or cr) else 32)
			shake_strength = maxf(shake_strength, 0.22 if (bs or cr or bool(ev.get("heavy", false))) else 0.09)
			shake_dir = Vector3(float(ev.get("dx", 0.0)), 0.0, -float(ev.get("dy", 0.0)))
		elif kind == "wall_slam":
			_spawn_callout(Vector2(float(ev["x"]), float(ev["y"])), "砸墙 +%d!" % int(round(float(ev["damage"]))), Color(1.0, 0.45, 0.20), 42)
			shake_strength = maxf(shake_strength, 0.34)
		elif kind == "armor_break":
			_spawn_callout(Vector2(float(ev["x"]), float(ev["y"])), "破甲!", Color(1.0, 0.82, 0.22), 44)
			shake_strength = maxf(shake_strength, 0.36)
		elif kind == "death_defiance":
			_spawn_callout(Vector2(float(ev["x"]), float(ev["y"])), "逆天改命!", Color(1.0, 0.32, 0.24), 48)
			shake_strength = maxf(shake_strength, 0.48)
		elif kind == "room_cleared":
			_spawn_callout(Vector2.ZERO, "清房成功!", Color(0.98, 0.82, 0.30), 44)

func _unhandled_input(event: InputEvent) -> void:
	if event is InputEventKey and event.pressed and not event.echo:
		var ke := event as InputEventKey
		if ke.keycode == KEY_F4:
			touch_enabled = not touch_enabled
			if touch_layer != null:
				touch_layer.visible = touch_enabled
		elif ke.keycode == KEY_ESCAPE:
			core.close_active_overlay()
		elif ke.keycode == KEY_E:
			pending_interact = true
		elif ke.keycode == KEY_SPACE:
			pending_dash = true
		elif ke.keycode == KEY_J:
			pending_attack = true
		elif ke.keycode == KEY_K:
			pending_special = true
		elif ke.keycode == KEY_Q:
			pending_cast = true
		elif ke.keycode == KEY_F:
			pending_hex = true
	elif event is InputEventMouseButton and event.pressed:
		var mb := event as InputEventMouseButton
		if mb.button_index == MOUSE_BUTTON_LEFT:
			pending_attack = true
		elif mb.button_index == MOUSE_BUTTON_RIGHT:
			pending_special = true

func _compute_mouse_aim_dir(player_pos_2d: Vector2) -> Vector2:
	if touch_enabled and touch_move.length() > 0.15:
		return touch_move.normalized()
	var vp := get_viewport()
	if vp == null or camera == null:
		return last_aim_dir
	var mpos := vp.get_mouse_position()
	var ray_o := camera.project_ray_origin(mpos)
	var ray_d := camera.project_ray_normal(mpos)
	if absf(ray_d.y) > 0.0001:
		var t := -ray_o.y / ray_d.y
		if t > 0.0:
			var hit := ray_o + ray_d * t
			var world_2d := Vector2(hit.x / WORLD_SCALE, -hit.z / WORLD_SCALE)
			var delta := world_2d - player_pos_2d
			if delta.length() > 4.0:
				return delta.normalized()
	return last_aim_dir

func _physics_process(delta: float) -> void:
	var move_dir := Vector2.ZERO
	if Input.is_action_pressed("move_right"):
		move_dir.x += 1.0
	if Input.is_action_pressed("move_left"):
		move_dir.x -= 1.0
	if Input.is_action_pressed("move_up"):
		move_dir.y += 1.0
	if Input.is_action_pressed("move_down"):
		move_dir.y -= 1.0
	if touch_enabled and touch_move.length() > 0.05:
		move_dir = touch_move
	if move_dir.length() > 1.0:
		move_dir = move_dir.normalized()

	var pre_snap := core.get_world_snapshot()
	var p_pre: Dictionary = pre_snap["player"]
	last_aim_dir = _compute_mouse_aim_dir(Vector2(float(p_pre["x"]), float(p_pre["y"])))

	var attack_held := Input.is_action_pressed("attack") or Input.is_mouse_button_pressed(MOUSE_BUTTON_LEFT) or touch_attack_held
	var special_held := Input.is_action_pressed("special") or Input.is_mouse_button_pressed(MOUSE_BUTTON_RIGHT) or touch_special_held
	var cast_held := Input.is_action_pressed("cast") or touch_cast_held
	var dash_held := Input.is_action_pressed("dash") or touch_dash_held

	if pending_interact:
		core.trigger_interact()
	var events := core.step_frame(
		move_dir,
		last_aim_dir,
		pending_attack,
		attack_held,
		pending_special,
		special_held,
		pending_cast,
		cast_held,
		pending_dash,
		dash_held,
		pending_hex,
		false,
	)
	pending_attack = false
	pending_special = false
	pending_cast = false
	pending_dash = false
	pending_hex = false
	pending_interact = false

	_handle_combat_events(events)
	var snap := core.get_world_snapshot()
	_sync_from_snapshot(snap, delta)
	_flush_meta_save()

func _sync_from_snapshot(snap: Dictionary, delta: float) -> void:
	# 1. 房间或门解锁变化时重建 3D 场景摆件
	var sig := "%s|%s|%s|%s|%d" % [
		str(snap["flow"]),
		str(snap["biome"]),
		str(snap["room_id"]),
		str(snap["doors_unlocked"]),
		(snap.get("doors", []) as Array).size(),
	]
	if sig != last_room_sig:
		last_room_sig = sig
		_rebuild_room_environment(snap)

	# 2. 同步主角位置、朝向、挥笔动作与受击闪白
	var p: Dictionary = snap["player"]
	var px: float = float(p["x"]) * WORLD_SCALE
	var pz: float = -float(p["y"]) * WORLD_SCALE
	player_root.position = Vector3(px, 0.0, pz)
	var facing := Vector2(float(p["fx"]), float(p["fy"]))
	if facing.length() > 0.05:
		var yaw := atan2(facing.x, -facing.y)
		player_visual.rotation.y = lerp_angle(player_visual.rotation.y, yaw, clampf(delta * 18.0, 0.0, 1.0))

	var act: String = str(p.get("action", "idle"))
	var act_frame: int = int(p.get("action_frame", 0))
	if act in ["attack_1", "attack_2", "attack_3", "dash_strike", "special", "omega_attack", "omega_special"]:
		var swing := sin(clampf(float(act_frame) / 14.0, 0.0, 1.0) * PI)
		player_weapon_pivot.rotation_degrees = Vector3(-16.0 * swing, -95.0 + 185.0 * swing, 12.0 * swing)
		player_visual.scale = Vector3(1.0 + 0.08 * swing, 1.0 - 0.06 * swing, 1.0 + 0.08 * swing)
	elif act == "dash":
		player_weapon_pivot.rotation_degrees = Vector3(0.0, -45.0, 0.0)
		player_visual.scale = Vector3(0.86, 0.90, 1.24)
	else:
		player_weapon_pivot.rotation_degrees = player_weapon_pivot.rotation_degrees.lerp(Vector3(-8.0, -18.0, 0.0), clampf(delta * 14.0, 0.0, 1.0))
		player_visual.scale = player_visual.scale.lerp(Vector3.ONE, clampf(delta * 14.0, 0.0, 1.0))

	var p_flash := 1.0 if float(p.get("flash", 0.0)) > 0.0 else 0.0
	for mat in player_toon_mats:
		mat.set_shader_parameter("flash_amount", p_flash)

	# 3. 相机平滑跟随 + 瞄准前瞻 + 受击微震
	var cam_target := Vector3(
		clampf(px * 0.24 + last_aim_dir.x * 0.65, -2.8, 2.8),
		0.0,
		clampf(pz * 0.24 - last_aim_dir.y * 0.65, -1.8, 1.8),
	)
	var shake_off := Vector3.ZERO
	if shake_strength > 0.005:
		shake_off = Vector3(randf_range(-1.0, 1.0), 0.0, randf_range(-1.0, 1.0)) * shake_strength + shake_dir * (shake_strength * 0.35)
		shake_strength = maxf(0.0, shake_strength - delta * 1.8)
	camera_rig.position = camera_rig.position.lerp(cam_target, clampf(delta * 8.0, 0.0, 1.0)) + shake_off

	# 4. 同步敌人 & 木桩 3D 实例池
	var alive_ids: Dictionary = {}
	for e in snap.get("enemies", []):
		var eid: int = int(e["id"])
		alive_ids[eid] = true
		if not enemy_nodes.has(eid):
			enemy_nodes[eid] = _build_enemy_node(e)
		var entry: Dictionary = enemy_nodes[eid]
		var eroot: Node3D = entry["root"]
		var evis: Node3D = entry["visual"]
		eroot.position = Vector3(float(e["x"]) * WORLD_SCALE, 0.0, -float(e["y"]) * WORLD_SCALE)
		var ef := Vector2(float(e["fx"]), float(e["fy"]))
		if ef.length() > 0.05:
			evis.rotation.y = atan2(ef.x, -ef.y)
		var e_flash := 1.0 if float(e.get("flash", 0.0)) > 0.0 else 0.0
		var windup: float = float(e.get("windup_ratio", 0.0))
		var ai: String = str(e.get("ai_state", "chase"))
		var armor_on := float(e.get("armor", 0.0)) > 0.5
		for mat in entry["mats"]:
			mat.set_shader_parameter("flash_amount", e_flash)
			if windup > 0.05:
				mat.set_shader_parameter("emissive_color", Color(0.95, 0.22, 0.16))
				mat.set_shader_parameter("emissive_strength", windup * 1.4)
			elif armor_on:
				mat.set_shader_parameter("emissive_color", Color(0.92, 0.72, 0.22))
				mat.set_shader_parameter("emissive_strength", 0.32)
			else:
				mat.set_shader_parameter("emissive_strength", 0.0)
		evis.scale = Vector3(1.12, 0.88, 1.12) if ai == "stagger" else Vector3.ONE

	for old_id in enemy_nodes.keys():
		if not alive_ids.has(old_id):
			(enemy_nodes[old_id]["root"] as Node3D).queue_free()
			enemy_nodes.erase(old_id)

	# 5. 动态地面法阵 / 预警爆区 / 弹幕 / 掉落物刷新
	_sync_dynamic_fx(snap)
	_update_transient_vfx(delta)
	_update_hud(snap)

func _sync_dynamic_fx(snap: Dictionary) -> void:
	for child in dynamic_fx_root.get_children():
		child.queue_free()

	# 实体掉落物（悬浮旋转立方/八面体）
	var pk: Dictionary = snap.get("pickup", {})
	if not pk.is_empty():
		var pnode := MeshInstance3D.new()
		var pm := SphereMesh.new()
		pm.radius = 0.42
		pm.height = 0.84
		pnode.mesh = pm
		pnode.position = Vector3(float(pk["x"]) * WORLD_SCALE, 0.9 + sin(Time.get_ticks_msec() * 0.005) * 0.14, -float(pk["y"]) * WORLD_SCALE)
		var mat := _make_ink_toon_material(Color(0.94, 0.72, 0.22), Color(1.0, 0.88, 0.45), 0.025)
		mat.set_shader_parameter("emissive_color", Color(0.96, 0.72, 0.22))
		mat.set_shader_parameter("emissive_strength", 0.85)
		pnode.material_override = mat
		dynamic_fx_root.add_child(pnode)

	# 束缚阵 / 危险爆区 / 波次召唤预警圈
	for cz in snap.get("cast_zones", []):
		var col := Color(0.22, 0.74, 0.76, 0.42)
		if bool(cz["is_fire"]):
			col = Color(0.95, 0.36, 0.16, 0.46)
		elif bool(cz["is_thunder"]):
			col = Color(0.98, 0.82, 0.22, 0.46)
		elif bool(cz["is_wood"]):
			col = Color(0.26, 0.78, 0.36, 0.46)
		_spawn_flat_ring(float(cz["x"]), float(cz["y"]), float(cz["radius"]), col)

	for hz in snap.get("hazard_zones", []):
		var prog: float = float(hz["progress"])
		_spawn_flat_ring(float(hz["x"]), float(hz["y"]), float(hz["radius"]), Color(0.92, 0.18, 0.16, 0.24 + prog * 0.42))

	for sp in snap.get("pending_spawns", []):
		_spawn_flat_ring(float(sp["x"]), float(sp["y"]), 32.0, Color(0.75, 0.28, 0.88, 0.45))

	# 敌我弹幕球
	for pr in snap.get("projectiles", []):
		var mi := MeshInstance3D.new()
		var sm := SphereMesh.new()
		var r := maxf(0.18, float(pr["radius"]) * WORLD_SCALE)
		sm.radius = r
		sm.height = r * 2.0
		mi.mesh = sm
		mi.position = Vector3(float(pr["x"]) * WORLD_SCALE, 0.82, -float(pr["y"]) * WORLD_SCALE)
		var mat := StandardMaterial3D.new()
		mat.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
		mat.albedo_color = Color(0.95, 0.32, 0.20) * 1.4 if bool(pr["is_player"]) else Color(0.45, 0.92, 0.84) * 1.35
		mi.material_override = mat
		dynamic_fx_root.add_child(mi)

func _spawn_flat_ring(x2d: float, y2d: float, radius2d: float, col: Color) -> void:
	var mi := MeshInstance3D.new()
	var cm := CylinderMesh.new()
	var r := radius2d * WORLD_SCALE
	cm.top_radius = r
	cm.bottom_radius = r
	cm.height = 0.03
	mi.mesh = cm
	mi.position = Vector3(x2d * WORLD_SCALE, 0.04, -y2d * WORLD_SCALE)
	mi.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	var mat := StandardMaterial3D.new()
	mat.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	mat.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	mat.albedo_color = col
	mi.material_override = mat
	dynamic_fx_root.add_child(mi)

func _update_transient_vfx(delta: float) -> void:
	var next_slashes: Array[Dictionary] = []
	for item in slash_vfx_list:
		item["age"] = float(item["age"]) + delta
		var t := float(item["age"]) / float(item["life"])
		if t >= 1.0:
			(item["node"] as Node3D).queue_free()
		else:
			(item["mat"] as ShaderMaterial).set_shader_parameter("progress", t)
			next_slashes.append(item)
	slash_vfx_list = next_slashes

	var next_callouts: Array[Dictionary] = []
	for item in callout_vfx_list:
		item["age"] = float(item["age"]) + delta
		var t := float(item["age"]) / float(item["life"])
		var n: Label3D = item["node"]
		if t >= 1.0:
			n.queue_free()
		else:
			n.position.y += delta * 1.65
			n.modulate.a = 1.0 - t * t
			next_callouts.append(item)
	callout_vfx_list = next_callouts

func _make_paper_panel_style(border_col: Color = Color(0.42, 0.36, 0.30, 0.9)) -> StyleBoxFlat:
	var sb := StyleBoxFlat.new()
	sb.bg_color = Color(0.96, 0.94, 0.89, 0.90)
	sb.border_color = border_col
	sb.set_border_width_all(2)
	sb.set_corner_radius_all(6)
	sb.content_margin_left = 12
	sb.content_margin_right = 12
	sb.content_margin_top = 8
	sb.content_margin_bottom = 8
	return sb

func _setup_hud_ui() -> void:
	var canvas := CanvasLayer.new()
	add_child(canvas)

	# 1. 左上角：气血 / 真炁 / 镇山印 / 武器 / 木桩 DPS
	var tl := PanelContainer.new()
	tl.add_theme_stylebox_override("panel", _make_paper_panel_style())
	tl.position = Vector2(16, 14)
	tl.custom_minimum_size = Vector2(320, 0)
	canvas.add_child(tl)

	var tl_box := VBoxContainer.new()
	tl_box.add_theme_constant_override("separation", 4)
	tl.add_child(tl_box)

	hud_title = Label.new()
	hud_title.add_theme_color_override("font_color", Color(0.11, 0.10, 0.09))
	hud_title.add_theme_font_size_override("font_size", 15)
	tl_box.add_child(hud_title)

	hud_hp_bar = _make_bar(Color(0.74, 0.19, 0.14), 12)
	hud_magick_bar = _make_bar(Color(0.14, 0.46, 0.48), 8)
	hud_hex_bar = _make_bar(Color(0.72, 0.52, 0.16), 6)
	tl_box.add_child(hud_hp_bar)
	tl_box.add_child(hud_magick_bar)
	tl_box.add_child(hud_hex_bar)

	hud_vitals = Label.new()
	hud_vitals.add_theme_color_override("font_color", Color(0.28, 0.25, 0.22))
	hud_vitals.add_theme_font_size_override("font_size", 12)
	tl_box.add_child(hud_vitals)

	# 2. 右上角：房间状态 + 一键试玩快捷栏
	var tr := PanelContainer.new()
	tr.add_theme_stylebox_override("panel", _make_paper_panel_style())
	tr.anchor_left = 1.0
	tr.anchor_right = 1.0
	tr.offset_left = -450
	tr.offset_right = -16
	tr.offset_top = 14
	canvas.add_child(tr)

	var tr_box := VBoxContainer.new()
	tr_box.add_theme_constant_override("separation", 6)
	tr.add_child(tr_box)

	hud_room_label = Label.new()
	hud_room_label.add_theme_color_override("font_color", Color(0.11, 0.10, 0.09))
	hud_room_label.add_theme_font_size_override("font_size", 13)
	tr_box.add_child(hud_room_label)

	var btn_row := HBoxContainer.new()
	btn_row.add_theme_constant_override("separation", 6)
	tr_box.add_child(btn_row)
	btn_row.add_child(_make_action_btn("闯九幽", func(): core.start_run("underworld")))
	btn_row.add_child(_make_action_btn("登天门", func(): core.start_run("heaven")))
	btn_row.add_child(_make_action_btn("鬼市Boss", func(): core.jump_to_room("ghost_market", "boss")))
	btn_row.add_child(_make_action_btn("切武器", func(): core.cycle_weapon_aspect()))
	btn_row.add_child(_make_action_btn("回茶肆", func(): core.reset_to_hub()))

	# 3. 顶部居中：Boss 血条
	hud_boss_panel = PanelContainer.new()
	hud_boss_panel.add_theme_stylebox_override("panel", _make_paper_panel_style(Color(0.74, 0.19, 0.14)))
	hud_boss_panel.anchor_left = 0.5
	hud_boss_panel.anchor_right = 0.5
	hud_boss_panel.offset_left = -220
	hud_boss_panel.offset_right = 220
	hud_boss_panel.offset_top = 14
	hud_boss_panel.visible = false
	canvas.add_child(hud_boss_panel)
	var b_box := VBoxContainer.new()
	hud_boss_panel.add_child(b_box)
	hud_boss_title = Label.new()
	hud_boss_title.add_theme_color_override("font_color", Color(0.11, 0.10, 0.09))
	hud_boss_title.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	b_box.add_child(hud_boss_title)
	hud_boss_armor = _make_bar(Color(0.78, 0.58, 0.18), 7)
	hud_boss_hp = _make_bar(Color(0.74, 0.19, 0.14), 13)
	b_box.add_child(hud_boss_armor)
	b_box.add_child(hud_boss_hp)

	# 4. 底部居中：上下文 [E] 互动按钮
	interact_btn = Button.new()
	interact_btn.anchor_left = 0.5
	interact_btn.anchor_right = 0.5
	interact_btn.anchor_top = 1.0
	interact_btn.anchor_bottom = 1.0
	interact_btn.offset_left = -180
	interact_btn.offset_right = 180
	interact_btn.offset_top = -86
	interact_btn.offset_bottom = -48
	interact_btn.visible = false
	interact_btn.pressed.connect(func(): pending_interact = true)
	canvas.add_child(interact_btn)

	# 5. 左下角键位提示
	var hint := Label.new()
	hint.text = "WASD 移动 · 左键/J 普攻(长按Ω) · 右键/K 特技 · Q 束缚阵 · 空格 冲刺 · E 互动 · F 镇山印 · F4 触控"
	hint.anchor_top = 1.0
	hint.anchor_bottom = 1.0
	hint.offset_left = 16
	hint.offset_top = -30
	hint.add_theme_font_size_override("font_size", 12)
	hint.add_theme_color_override("font_color", Color(0.92, 0.89, 0.82))
	canvas.add_child(hint)

	# 6. 弹窗面板（神敕三选一 / 神锤 / 淬炼 / NPC 对话）
	modal_panel = PanelContainer.new()
	modal_panel.add_theme_stylebox_override("panel", _make_paper_panel_style(Color(0.74, 0.19, 0.14)))
	modal_panel.anchor_left = 0.5
	modal_panel.anchor_right = 0.5
	modal_panel.anchor_top = 0.5
	modal_panel.anchor_bottom = 0.5
	modal_panel.offset_left = -280
	modal_panel.offset_right = 280
	modal_panel.offset_top = -170
	modal_panel.offset_bottom = 170
	modal_panel.visible = false
	canvas.add_child(modal_panel)
	var m_root := VBoxContainer.new()
	m_root.add_theme_constant_override("separation", 8)
	modal_panel.add_child(m_root)
	modal_title = Label.new()
	modal_title.add_theme_color_override("font_color", Color(0.11, 0.10, 0.09))
	modal_title.add_theme_font_size_override("font_size", 18)
	m_root.add_child(modal_title)
	modal_box = VBoxContainer.new()
	modal_box.add_theme_constant_override("separation", 6)
	m_root.add_child(modal_box)

	# 7. 结算弹窗
	settlement_panel = PanelContainer.new()
	settlement_panel.add_theme_stylebox_override("panel", _make_paper_panel_style(Color(0.74, 0.19, 0.14)))
	settlement_panel.anchor_left = 0.5
	settlement_panel.anchor_right = 0.5
	settlement_panel.anchor_top = 0.5
	settlement_panel.anchor_bottom = 0.5
	settlement_panel.offset_left = -220
	settlement_panel.offset_right = 220
	settlement_panel.offset_top = -95
	settlement_panel.offset_bottom = 95
	settlement_panel.visible = false
	canvas.add_child(settlement_panel)
	var s_box := VBoxContainer.new()
	s_box.add_theme_constant_override("separation", 10)
	settlement_panel.add_child(s_box)
	settlement_label = Label.new()
	settlement_label.add_theme_color_override("font_color", Color(0.11, 0.10, 0.09))
	settlement_label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	s_box.add_child(settlement_label)
	s_box.add_child(_make_action_btn("重返忘川茶肆", func(): core.return_to_hub_from_settlement()))

func _make_bar(fill_col: Color, h: int) -> ProgressBar:
	var bar := ProgressBar.new()
	bar.show_percentage = false
	bar.custom_minimum_size = Vector2(0, h)
	var bg := StyleBoxFlat.new()
	bg.bg_color = Color(0.15, 0.14, 0.12, 0.18)
	bg.set_corner_radius_all(3)
	var fg := StyleBoxFlat.new()
	fg.bg_color = fill_col
	fg.set_corner_radius_all(3)
	bar.add_theme_stylebox_override("background", bg)
	bar.add_theme_stylebox_override("fill", fg)
	return bar

func _make_action_btn(label: String, cb: Callable) -> Button:
	var b := Button.new()
	b.text = label
	b.pressed.connect(cb)
	return b

func _setup_touch_ui() -> void:
	var canvas := CanvasLayer.new()
	canvas.layer = 5
	add_child(canvas)

	touch_layer = Control.new()
	touch_layer.set_anchors_preset(Control.PRESET_FULL_RECT)
	touch_layer.mouse_filter = Control.MOUSE_FILTER_IGNORE
	touch_layer.visible = touch_enabled
	canvas.add_child(touch_layer)

	# 左下摇杆视觉指示
	var base := Panel.new()
	base.anchor_top = 1.0
	base.anchor_bottom = 1.0
	base.offset_left = 48
	base.offset_top = -180
	base.offset_right = 180
	base.offset_bottom = -48
	base.mouse_filter = Control.MOUSE_FILTER_IGNORE
	touch_layer.add_child(base)

	joy_knob = Panel.new()
	joy_knob.custom_minimum_size = Vector2(50, 50)
	joy_knob.position = Vector2(41, 41)
	joy_knob.mouse_filter = Control.MOUSE_FILTER_IGNORE
	base.add_child(joy_knob)

	# 右下动作键
	var specs := [
		["普攻", Vector2(-110, -110), func(d): touch_attack_held = d; if d: pending_attack = true],
		["特技", Vector2(-205, -95), func(d): touch_special_held = d; if d: pending_special = true],
		["闪避", Vector2(-115, -205), func(d): touch_dash_held = d; if d: pending_dash = true],
		["束缚", Vector2(-210, -190), func(d): touch_cast_held = d; if d: pending_cast = true],
		["镇印", Vector2(-295, -135), func(d): if d: pending_hex = true],
	]
	for sp in specs:
		var btn := Button.new()
		btn.text = sp[0]
		btn.anchor_left = 1.0
		btn.anchor_right = 1.0
		btn.anchor_top = 1.0
		btn.anchor_bottom = 1.0
		var off: Vector2 = sp[1]
		btn.offset_left = off.x - 36
		btn.offset_right = off.x + 36
		btn.offset_top = off.y - 36
		btn.offset_bottom = off.y + 36
		var fn: Callable = sp[2]
		btn.button_down.connect(func(): fn.call(true))
		btn.button_up.connect(func(): fn.call(false))
		touch_layer.add_child(btn)

func _input(event: InputEvent) -> void:
	if not touch_enabled:
		return
	var half_w := get_viewport().get_visible_rect().size.x * 0.45
	if event is InputEventScreenTouch:
		var st := event as InputEventScreenTouch
		if st.pressed and st.position.x < half_w and joy_touch_idx == -1:
			joy_touch_idx = st.index
			joy_origin = st.position
		elif not st.pressed and st.index == joy_touch_idx:
			joy_touch_idx = -1
			touch_move = Vector2.ZERO
			if joy_knob != null:
				joy_knob.position = Vector2(41, 41)
	elif event is InputEventScreenDrag:
		var sd := event as InputEventScreenDrag
		if sd.index == joy_touch_idx:
			var delta := sd.position - joy_origin
			var clamped := delta.limit_length(56.0)
			touch_move = Vector2(clamped.x, -clamped.y) / 56.0
			if joy_knob != null:
				joy_knob.position = Vector2(41, 41) + clamped * 0.72

func _update_hud(snap: Dictionary) -> void:
	var flow: String = str(snap["flow"])
	var p: Dictionary = snap["player"]
	hud_hp_bar.max_value = maxf(1.0, float(p["max_hp"]))
	hud_hp_bar.value = float(p["hp"])
	hud_magick_bar.max_value = maxf(1.0, float(p["max_magick"]))
	hud_magick_bar.value = float(p["magick"])
	hud_hex_bar.max_value = maxf(1.0, float(p["hex_max"]))
	hud_hex_bar.value = float(p["hex"])

	var dashes := ""
	for i in range(int(p["max_dash_charges"])):
		dashes += "●" if i < int(p["dash_charges"]) else "○"

	if flow == "hub":
		hud_title.text = "忘川茶肆 · %s | 功德 %d" % [str(snap["weapon_name"]), int(snap["merit"])]
		hud_vitals.text = "血 %.0f/%.0f · 闪 %s · 木桩 DPS %.0f" % [float(p["hp"]), float(p["max_hp"]), dashes, float(snap["dummy_dps"])]
		hud_room_label.text = "Godot 4 (2.5D 水墨三渲二 PoC) · 忘川茶肆庭院"
	else:
		hud_title.text = "%s · %s" % [str(snap["weapon_name"]), str(snap["room_name"])]
		hud_vitals.text = "血 %.0f/%.0f · 炁 %.0f · 闪 %s · 斩 %d" % [float(p["hp"]), float(p["max_hp"]), float(p["magick"]), dashes, int(snap["kills"])]
		hud_room_label.text = "%s %d/%d (波 %d/%d) | 香火 %d" % [
			str(snap["biome_name"]),
			int(snap["depth"]),
			int(snap["total_rooms"]),
			int(snap["wave"]),
			int(snap["total_waves"]),
			int(snap["coins"]),
		]

	# Boss 血条
	var boss_hp := 0.0
	var boss_max := 0.0
	var boss_ar := 0.0
	var boss_ar_max := 0.0
	var boss_names: Array[String] = []
	for e in snap.get("enemies", []):
		if bool(e["is_boss"]) and float(e["hp"]) > 0.0:
			boss_hp += float(e["hp"])
			boss_max += float(e["max_hp"])
			boss_ar += float(e["armor"])
			boss_ar_max += float(e["max_armor"])
			boss_names.append(str(e["name"]))
	hud_boss_panel.visible = boss_names.size() > 0 and flow != "hub" and flow != "settlement"
	if hud_boss_panel.visible:
		hud_boss_title.text = "%s  (%.0f / %.0f)" % [" / ".join(boss_names), boss_hp, boss_max]
		hud_boss_hp.max_value = maxf(1.0, boss_max)
		hud_boss_hp.value = boss_hp
		hud_boss_armor.visible = boss_ar > 0.5 and boss_ar_max > 0.5
		if hud_boss_armor.visible:
			hud_boss_armor.max_value = boss_ar_max
			hud_boss_armor.value = boss_ar

	# 上下文互动提示
	var prompt: String = str(snap.get("interact_prompt", ""))
	interact_btn.visible = not prompt.is_empty()
	if interact_btn.visible:
		interact_btn.text = "[E] %s" % prompt

	# 结算面板
	settlement_panel.visible = (flow == "settlement")
	if settlement_panel.visible:
		var title := "出巡大胜" if bool(snap["settlement_victory"]) else "神魂归渡 · 重返茶肆"
		settlement_label.text = "%s\n%s\n本轮斩杀 %d · 剩余香火 %d" % [title, str(snap["settlement_reason"]), int(snap["kills"]), int(snap["coins"])]

	# 弹窗面板刷新（只在 overlay / 选项变化时重建按钮）
	var ov: String = str(snap.get("overlay", ""))
	var items: Array = snap.get("overlay_items", [])
	var ov_sig := "%s|%d|%s" % [ov, items.size(), str(items[0]) if items.size() > 0 else ""]
	if ov_sig != last_overlay_sig:
		last_overlay_sig = ov_sig
		for child in modal_box.get_children():
			child.queue_free()
		modal_panel.visible = ov in ["boon_draft", "hammer_draft", "pom_upgrade", "dialogue"]
		if ov == "boon_draft":
			modal_title.text = "神明赐福 · 三选一"
			for it in items:
				var idx: int = int(it["index"])
				modal_box.add_child(_make_action_btn("[%s] %s — %s" % [str(it["rarity"]), str(it["title"]), str(it["desc"])], func(): core.pick_boon(idx)))
		elif ov == "hammer_draft":
			modal_title.text = "欧冶神锤 · 武器质变"
			for it in items:
				var idx: int = int(it["index"])
				modal_box.add_child(_make_action_btn("[%s] %s — %s" % [str(it["rarity"]), str(it["title"]), str(it["desc"])], func(): core.pick_hammer(idx)))
		elif ov == "pom_upgrade":
			modal_title.text = "灵石淬炼 · 神敕升阶"
			for it in items:
				var idx: int = int(it["index"])
				modal_box.add_child(_make_action_btn("%s" % str(it["title"]), func(): core.pick_pom(idx)))
		elif ov == "dialogue" and items.size() > 0:
			var it: Dictionary = items[0]
			modal_title.text = "%s  (%d/%d)" % [str(it["speaker"]), int(it["step"]), int(it["total"])]
			var line_lbl := Label.new()
			line_lbl.text = str(it["line"])
			line_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
			line_lbl.add_theme_color_override("font_color", Color(0.16, 0.14, 0.12))
			modal_box.add_child(line_lbl)
			modal_box.add_child(_make_action_btn("继续 [点击]", func(): core.advance_dialogue()))
