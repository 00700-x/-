# 美术资源说明（Route B · 上行登天门）

> 美术方向见 `docs/GDD.md` 第七节：**新国风粗描边厚涂 + 水墨朱砂特效**；角色与技能高饱和（朱砂红、天雷金、业火橙），
> 背景压低明度与饱和度（青灰、墨黑），保证高密度弹幕下的绝对可读性。

## 一、已入库素材清单

### 1. 立绘精灵（透明底 PNG，正方形画布，脚底对齐底边）

| 种类 | 游戏内名称 | 资产路径 | 规格 | 画面要点 |
| :--- | :--- | :--- | :--- | :--- |
| `PaperEffigy` | 纸扎傀儡（纸扎荒村杂兵） | `assets/textures/route_b/paper_effigy.png` | 320×320 | 白纸糊成的童子纸人：竹篾关节、丧纸头饰、两团朱砂圆脸颊、墨点眼 |
| `MistCraneMinion` | 雾鹤雏（雾锁蜀道杂兵） | `assets/textures/route_b/mist_crane_minion.png` | 320×320 | 幼年仙鹤：白羽青灰渐层、丹顶、长喙，周身淡青雾霭；原画朝左 |
| `FallenSoldier` | 堕仙兵（破败瑶池重甲） | `assets/textures/route_b/fallen_soldier.png` | 320×320 | 破损玄铜暗金道甲、残破披风、裂纹面具、断戟、朱砂穗 |
| `HeavenGuard` | 天兵（南天门精英兵） | `assets/textures/route_b/heaven_guard.png` | 320×320 | 天雷金甲、朱砂披风、脑后金色光轮、金色长戟 |
| `PaperBrideBoss` | 纸嫁娘（纸扎荒村 Boss） | `assets/textures/route_b/paper_bride_boss.png` | 512×512 | 血红金绣嫁衣、红盖头、纸手提红灯笼、裙摆纸钱白幡翻飞 |
| `MistCraneBoss` | 云雾仙鹤（雾锁蜀道 Boss） | `assets/textures/route_b/mist_crane_boss.png` | 512×512 | 展翼巨型仙鹤：白羽青雾尾、丹顶、青眸、周身云气 |
| `FallenImmortalBoss` | 堕仙剑灵（破败瑶池 Boss） | `assets/textures/route_b/fallen_immortal_boss.png` | 512×512 | 裂金之躯、破碎飘浮道袍、背后残剑光轮、手持残剑 |
| `HeavenMarshalBoss` | 天门镇守巨灵（南天门 Boss） | `assets/textures/route_b/heaven_marshal_boss.png` | 512×512 | 四臂巨灵神将：天雷金甲、朱砂披风、赤面怒目、金色巨斧、金红光轮 |
| `Hero` | 墨衣行者（主角，双线共用） | `assets/textures/hero/ink_wanderer.png` | 384×384 | 墨黑长袍、朱砂腰带、乌纱小冠、判官笔与朱砂穗、袖间墨气 |

### 2. 生态区战斗底图（不透明 JPEG，1400×820）

| 生态区 | 资产路径 | 画面要点 |
| :--- | :--- | :--- |
| 纸扎荒村 `PaperVillage` | `assets/rooms/route_b/paper_village.jpg` | 夜色纸扎村：残破白墙黛瓦、白纸灯笼与招魂幡、纸钱满地、枯树寒雾 |
| 雾锁蜀道 `ShuRoad` | `assets/rooms/route_b/shu_road.jpg` | 悬崖木栈道与铁索桩、古松怪石、远山云海、青灰浓雾与幽青鬼火 |
| 破败瑶池 `RuinedYaochi` | `assets/rooms/route_b/ruined_yaochi.jpg` | 汉白玉残柱、干涸瑶池、金色地裂纹与浮尘、残旗破幔 |
| 南天门 `SouthGate` | `assets/rooms/route_b/south_gate.jpg` | 金红霞光中的天门牌楼、朱红巨柱、云海、金砖广场与镇门石狮 |

> 底图均为「中央留出空旷战场、四边布置景物」的 3/4 俯视角构图，四周自带暗角，便于叠加水墨暗角层。

原始大图（2048² 精灵带 alpha、2688×1536 底图）不入库，仅提交经管线压缩后的成品（合计约 2.5 MB）。

## 二、素材生产与后处理管线

1. **生成**：使用文生图模型（统一风格前缀：`2D action roguelike sprite / background`、`bold black ink brush outlines, thick gouache painting texture, xuan paper grain`、`Chinese ink-wash folklore style`），
   - 精灵：`1:1` 画幅，单角色全身居中、纯色平底、无文字无水印，提示词只描述角色本身；
   - 底图：`16:9` 画幅，明确 `wide empty open arena in the center, no characters, no UI, no text`。
   - 模型直接产出带 alpha 的 RGBA 图（约 70%–87% 透明留白），无需额外抠图服务。
2. **后处理**：`tools/art_pipeline/process_route_b_art.py`（依赖 Pillow + numpy）
   ```bash
   python3 tools/art_pipeline/process_route_b_art.py <原始素材目录>   # 输出到仓库 assets/
   ```
   - 精灵：按 `alpha > 24` 求前景包围盒 → 预乘 alpha 后 LANCZOS 等比缩放 → 居中、**底边对齐**贴入正方形透明画布（左右留白约 3.5%、底部 1.2%），保证运行时以 `Anchor::BottomCenter` 落地不悬空；
   - 底图：等比覆盖缩放（cover）到 1400×820 居中裁切，JPEG 质量 86（progressive）。
3. **规格校验**：`route_b_art::FromWorld` 在启动时断言每张嵌入图尺寸等于规范画布、格式为 `Rgba8UnormSrgb`；`cargo test -p game_app --lib` 中的 5 个单测再校验透明留白 / 有效前景 / 底图尺寸 / 敌人种类映射 / 翻转与着色逻辑。

## 三、运行时接入（`crates/game_app/src/plugins/route_b_art.rs`）

- **编译期嵌入**：所有 PNG / JPEG 经 `include_bytes!` 编入二进制，启动时用 `image` crate 解码为 Bevy `Image` 并注册进 `Assets<Image>`。
  与 `game_core::data_loader` 同一套路径无关策略：不读工作目录、不读 APK 内文件路径，Windows / macOS / Linux / Android 行为一致。
- **渲染层级**（Camera2d，z 越大越靠前）：

  | z | 内容 | 说明 |
  | :--- | :--- | :--- |
  | `-20` | 生态区底图 `Sprite` | 仅 Route B 四个生态区可见；位于水墨层之下，接受暗角 + 纸纹叠加 |
  | `12` | 粒子特效（`InkParticle` 等） | 原有粒子（位于水墨层之下） |
  | `80` | 水墨暗角 / 纸纹 `InkPaperMaterial` | 原有宣纸叠加层 |
  | `90 ~ 90.3` | 角色精灵（B 线杂兵 / Boss / 主角） | 位于水墨层之上保证可读；按 `pos.y` 微调 z 形成 2.5D 前后遮挡 |
  | Gizmos 通道 | 破甲环、硬直 / 受击状态、蓄力预警、血条 / 护甲条、奇门阵、弹幕…… | 始终绘制在最上层 |

- **精灵对象池**：`sync_character_sprites` 每帧把「有美术的敌人（按 `enemies` 顺序）+ 主角」同步到对象池；
  池子不够时才 `spawn`，多余槽位 `Visibility::Hidden`，不随敌人增删反复生成销毁。
- **表现细节**：
  - 位置：脚底锚定在 `pos - (0, radius × 0.9)`；高度 = `radius × 4.4`（杂兵）/ `× 5.0`（Boss）/ `× 4.8`（主角）；
  - 朝向：`flip_x` 跟随 `facing.x`，`MistCraneMinion` 原画朝左故取反；
  - 受击闪白：`flash_timer > 0` 时用 sRGB > 1 的暖白乘色（线性空间放大数倍，纸面提亮而墨线保留）；
  - 硬直压暗：`EnemyAiState::Stagger` 时乘冷灰；主角受击偏朱红、无敌帧偏亮白；
  - 血条：`render_sandbox_gizmos` 把有立绘敌人的血条 / 护甲条抬到精灵头顶上方 6 单位，避免压住角色；
  - Route B 底图自带灯笼，故 Route B 不再叠加原来的 Gizmos 灯笼点缀圆；障碍物轮廓、场地边框仍保留（碰撞提示）。
- **Route A（下行 · 闯九幽）**：敌人暂无立绘，仍由 `draw_enemy_placeholder` 的 Gizmos 占位圆绘制；主角精灵两条线共用。

## 四、实机验证（离屏截图）

`crates/game_app/src/capture.rs` 提供开发期截图模式（环境变量 `TINGBAI_CAPTURE`，未设置时零开销）：

```bash
# 南天门 Boss 房（天门镇守巨灵 + 金红底图）
TINGBAI_CAPTURE="biome=south_gate;kind=boss;out=/tmp/south_gate_boss.png;frames=75" \
  cargo run -p game_app

# 其它示例：paper_village / shu_road / ruined_yaochi / ghost_market（Route A 对照）
TINGBAI_CAPTURE="biome=shu_road;kind=combat;out=/tmp/shu_road_combat.png" cargo run -p game_app
```

`biome` 支持八个生态区英文名，`kind` 支持 `combat / elite / shop / npc / boss`，`frames` 为截图前等待帧数（默认 60）。
截图保存后进程自动退出，适合接入后续的美术回归对比。
