extends SceneTree

# 无头自动化集成测试：在真实 Godot 4 引擎内加载 Rust GDExtension (`YoumingCoreBridge`)，
# 验证茶肆练功木桩、鬼市实战/Boss 房、武器切换、事件总线与 RON 存档闭环无任何报错。
func _init() -> void:
	if not ClassDB.class_exists("YoumingCoreBridge"):
		push_error("FAIL: YoumingCoreBridge GDExtension class not registered!")
		quit(1)
		return

	var bridge = ClassDB.instantiate("YoumingCoreBridge")
	if bridge == null:
		push_error("FAIL: Failed to instantiate YoumingCoreBridge!")
		quit(1)
		return

	# 1. 验证忘川茶肆庭院与练功木桩
	var hub_snap: Dictionary = bridge.get_world_snapshot()
	if str(hub_snap.get("flow", "")) != "hub":
		push_error("FAIL: Expected initial flow=hub, got %s" % str(hub_snap.get("flow", "")))
		quit(1)
		return
	var hub_enemies: Array = hub_snap.get("enemies", [])
	if hub_enemies.is_empty() or not bool(hub_enemies[0].get("is_dummy", false)):
		push_error("FAIL: Expected TrainingDummy in Hub courtyard!")
		quit(1)
		return

	# 2. 在庭院推进 15 帧移动与攻击
	var total_events := 0
	for i in range(15):
		var evs: Array = bridge.step_frame(
			Vector2(1.0, 0.0), Vector2(1.0, 0.0),
			i == 2, i >= 2 and i <= 4,
			false, false, false, false,
			i == 8, false, false, false
		)
		total_events += evs.size()

	# 3. 切入鬼市战斗房与 Boss 房（黑白无常）
	bridge.start_run("underworld")
	var run_snap: Dictionary = bridge.get_world_snapshot()
	if str(run_snap.get("flow", "")) != "combat":
		push_error("FAIL: Expected flow=combat after start_run, got %s" % str(run_snap.get("flow", "")))
		quit(1)
		return

	var jumped: bool = bridge.jump_to_room("ghost_market", "boss")
	if not jumped:
		push_error("FAIL: jump_to_room(ghost_market, boss) returned false!")
		quit(1)
		return
	var boss_snap: Dictionary = bridge.get_world_snapshot()
	if str(boss_snap.get("flow", "")) != "boss":
		push_error("FAIL: Expected flow=boss, got %s" % str(boss_snap.get("flow", "")))
		quit(1)
		return
	for i in range(20):
		var evs: Array = bridge.step_frame(
			Vector2(0.0, 1.0), Vector2(0.0, 1.0),
			i % 6 == 0, false, i == 10, false, i == 14, false, false, false, false, false
		)
		total_events += evs.size()

	# 4. 武器切换与 RON 存档往返
	var w_name: String = str(bridge.cycle_weapon_aspect())
	var meta_ron: String = str(bridge.export_meta_ron())
	if meta_ron.is_empty() or not bool(bridge.import_meta_ron(meta_ron)):
		push_error("FAIL: MetaSave RON roundtrip failed!")
		quit(1)
		return

	# 5. 验证主场景资源可无错解析
	var main_scene := load("res://scenes/main.tscn")
	if main_scene == null:
		push_error("FAIL: Failed to load res://scenes/main.tscn!")
		quit(1)
		return

	print("GODOT_POC_SMOKE_PASS | weapon=%s | events=%d | boss_enemies=%d" % [
		w_name,
		total_events,
		(boss_snap.get("enemies", []) as Array).size(),
	])
	bridge.free()
	quit(0)
