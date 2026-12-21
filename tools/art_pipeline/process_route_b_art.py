#!/usr/bin/env python3
"""B 线（上行 · 登天门）美术素材后处理管线。

把文生图产出的原始大图（2048² 精灵带 alpha / 2688×1536 场景底图）处理为
游戏直接可用的规范素材，输出到仓库的 assets/ 目录：

  assets/textures/route_b/*.png  —— 杂兵 / Boss 精灵（去空白、底部对齐、等比缩小）
  assets/textures/hero/*.png     —— 主角精灵
  assets/rooms/route_b/*.jpg     —— 四张生态区战斗底图（1400×820，覆盖裁切）

用法：
  python3 tools/art_pipeline/process_route_b_art.py <原始素材目录> [仓库根目录]

依赖 Pillow + numpy。原始大图不入库，只提交处理后的小图；本脚本保证可复现。
"""
from __future__ import annotations

import sys
from pathlib import Path

import numpy as np
from PIL import Image

# 精灵清单：(原始文件名, 输出相对路径, 画布边长)
SPRITES: list[tuple[str, str, int]] = [
    # Route B 四杂兵
    ("paper_effigy.png", "assets/textures/route_b/paper_effigy.png", 320),
    ("mist_crane_minion.png", "assets/textures/route_b/mist_crane_minion.png", 320),
    ("fallen_soldier.png", "assets/textures/route_b/fallen_soldier.png", 320),
    ("heaven_guard.png", "assets/textures/route_b/heaven_guard.png", 320),
    # Route B 四 Boss
    ("paper_bride_boss.png", "assets/textures/route_b/paper_bride_boss.png", 512),
    ("mist_crane_boss.png", "assets/textures/route_b/mist_crane_boss.png", 512),
    ("fallen_immortal_boss.png", "assets/textures/route_b/fallen_immortal_boss.png", 512),
    ("heaven_marshal_boss.png", "assets/textures/route_b/heaven_marshal_boss.png", 512),
    # 主角（两条线共用）
    ("ink_wanderer.png", "assets/textures/hero/ink_wanderer.png", 384),
]

# 场景底图清单：(原始文件名, 输出相对路径)
BACKDROPS: list[tuple[str, str]] = [
    ("bg_paper_village.png", "assets/rooms/route_b/paper_village.jpg"),
    ("bg_shu_road.png", "assets/rooms/route_b/shu_road.jpg"),
    ("bg_ruined_yaochi.png", "assets/rooms/route_b/ruined_yaochi.jpg"),
    ("bg_south_gate.png", "assets/rooms/route_b/south_gate.jpg"),
]

BG_W, BG_H = 1400, 820
BG_QUALITY = 86


def resize_rgba_premultiplied(im: Image.Image, size: tuple[int, int]) -> Image.Image:
    """预乘 alpha 后再 LANCZOS 缩放，避免透明边缘的黑色描边晕。"""
    arr = np.asarray(im.convert("RGBA")).astype(np.float32)
    alpha = arr[..., 3:4] / 255.0
    premult = np.concatenate([arr[..., :3] * alpha, arr[..., 3:4]], axis=-1)
    premult_im = Image.fromarray(premult.round().clip(0, 255).astype(np.uint8), "RGBA")
    resized = np.asarray(premult_im.resize(size, Image.LANCZOS)).astype(np.float32)
    a = np.maximum(resized[..., 3:4] / 255.0, 1e-4)
    rgb = np.clip(resized[..., :3] / a, 0, 255)
    out = np.concatenate([rgb, resized[..., 3:4]], axis=-1)
    return Image.fromarray(out.round().clip(0, 255).astype(np.uint8), "RGBA")


def process_sprite(src: Path, dst: Path, canvas: int, pad_ratio: float = 0.035) -> None:
    im = Image.open(src).convert("RGBA")
    alpha = np.array(im.getchannel("A"))
    ys, xs = np.where(alpha > 24)
    if len(xs) == 0:
        raise ValueError(f"{src} 没有有效前景（alpha 全透明）")
    x0, x1 = int(xs.min()), int(xs.max()) + 1
    y0, y1 = int(ys.min()), int(ys.max()) + 1
    crop = im.crop((x0, y0, x1, y1))
    cw, ch = crop.size

    inner = int(round(canvas * (1.0 - 2.0 * pad_ratio)))
    scale = min(inner / cw, inner / ch)
    nw, nh = max(1, round(cw * scale)), max(1, round(ch * scale))
    resized = resize_rgba_premultiplied(crop, (nw, nh))

    out = Image.new("RGBA", (canvas, canvas), (0, 0, 0, 0))
    ox = (canvas - nw) // 2
    # 底部对齐（脚底/裙摆贴住画布下缘），便于运行时以 BOTTOM_CENTER 锚点落地
    oy = canvas - nh - int(round(canvas * 0.012))
    out.paste(resized, (ox, oy), resized)

    dst.parent.mkdir(parents=True, exist_ok=True)
    out.save(dst, "PNG", optimize=True)
    print(f"  sprite {dst.relative_to(dst.parents[3])}: {canvas}x{canvas}  <- 裁切 {cw}x{ch}  缩放 {nw}x{nh}")


def process_backdrop(src: Path, dst: Path) -> None:
    im = Image.open(src).convert("RGB")
    sw, sh = im.size
    scale = max(BG_W / sw, BG_H / sh)
    nw, nh = round(sw * scale), round(sh * scale)
    im = im.resize((nw, nh), Image.LANCZOS)
    left = (nw - BG_W) // 2
    top = (nh - BG_H) // 2
    im = im.crop((left, top, left + BG_W, top + BG_H))
    dst.parent.mkdir(parents=True, exist_ok=True)
    im.save(dst, "JPEG", quality=BG_QUALITY, optimize=True, progressive=True)
    print(f"  backdrop {dst.name}: {BG_W}x{BG_H}  <- {sw}x{sh}")


def main() -> int:
    if len(sys.argv) < 2:
        print(__doc__)
        return 2
    raw_dir = Path(sys.argv[1]).resolve()
    repo_root = Path(sys.argv[2]).resolve() if len(sys.argv) >= 3 else Path(__file__).resolve().parents[2]
    print(f"原始素材: {raw_dir}\n仓库根目录: {repo_root}")

    missing = [name for name, _, _ in SPRITES if not (raw_dir / name).exists()]
    missing += [name for name, _ in BACKDROPS if not (raw_dir / name).exists()]
    if missing:
        print("缺少原始素材: " + ", ".join(missing))
        return 1

    print("精灵:")
    for name, rel, canvas in SPRITES:
        process_sprite(raw_dir / name, repo_root / rel, canvas)
    print("场景底图:")
    for name, rel in BACKDROPS:
        process_backdrop(raw_dir / name, repo_root / rel)

    print("完成。")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
