"""Процедурные PBR-текстуры для сцены 1.1.

Каждая текстура: <name>_albedo.png (RGB + A = глянец 0..1) и
<name>_normal.png (касательное пространство). Всё бесшовно (шум через FFT).
Запуск: python3 textures.py <папка>
"""
import sys, os
import numpy as np
from PIL import Image

OUT = sys.argv[1] if len(sys.argv) > 1 else "assets/textures"
os.makedirs(OUT, exist_ok=True)
rng = np.random.default_rng(1933)  # год «Science and Sanity»


def noise(n, beta=2.0, seed=None):
    """Бесшовный 1/f-шум (периодичен по построению)."""
    r = np.random.default_rng(seed) if seed is not None else rng
    kx = np.fft.fftfreq(n)[:, None]
    ky = np.fft.fftfreq(n)[None, :]
    k = np.sqrt(kx * kx + ky * ky)
    k[0, 0] = 1.0
    spec = (r.normal(size=(n, n)) + 1j * r.normal(size=(n, n))) / k ** (beta / 2)
    spec[0, 0] = 0
    f = np.real(np.fft.ifft2(spec))
    f -= f.min(); f /= f.max() + 1e-9
    return f


def normal_from_height(h, strength=2.0):
    gx = (np.roll(h, -1, 1) - np.roll(h, 1, 1)) * strength
    gy = (np.roll(h, -1, 0) - np.roll(h, 1, 0)) * strength
    nz = np.ones_like(h)
    n = np.stack([-gx, gy, nz], -1)
    n /= np.linalg.norm(n, axis=-1, keepdims=True)
    return ((n * 0.5 + 0.5) * 255).astype(np.uint8)


def save(name, rgb, gloss, height, nstrength=2.0):
    rgb = np.clip(rgb, 0, 1)
    a = np.clip(gloss, 0, 1)
    if np.ndim(a) == 0:
        a = np.full(rgb.shape[:2], float(a))
    img = np.dstack([rgb, a[..., None]])
    Image.fromarray((img * 255).astype(np.uint8), "RGBA").save(f"{OUT}/{name}_albedo.png", optimize=True)
    Image.fromarray(normal_from_height(height, nstrength), "RGB").save(f"{OUT}/{name}_normal.png", optimize=True)
    print("ok", name, rgb.shape)


def col(*c):
    return np.array(c, dtype=np.float32) / 255.0


def lerp(a, b, t):
    return a + (b - a) * t[..., None]


# ---------------- обои: советский узор в полоску с ромбами ----------------
def wallpaper(n=1024):
    y, x = np.mgrid[0:n, 0:n] / n
    base = lerp(col(178, 168, 132), col(160, 150, 112), noise(n, 1.2))
    stripe = (np.sin(x * 2 * np.pi * 8) > 0.82).astype(np.float32)
    u = (x * 8) % 1.0
    v = (y * 8) % 1.0
    diamond = (np.abs(u - 0.5) + np.abs(v - 0.5) < 0.18).astype(np.float32)
    dot = ((u - 0.5) ** 2 + (v - 0.5) ** 2 < 0.004).astype(np.float32)
    rgb = base
    rgb = lerp(rgb, col(128, 120, 84), stripe * 0.8)
    rgb = lerp(rgb, col(140, 104, 76), diamond * 0.55)
    rgb = lerp(rgb, col(196, 184, 150), dot)
    # пятна времени и выгорание
    stains = np.clip((noise(n, 3.0) - 0.62) * 3, 0, 1)
    rgb = lerp(rgb, rgb * 0.82, stains)
    fade = noise(n, 2.5) * 0.12
    rgb = rgb * (0.94 + fade)[..., None]
    h = noise(n, 1.0) * 0.3 + diamond * 0.2
    save("wallpaper", rgb, 0.08, h, 1.2)


# ---------------- паркет «ёлочка» ----------------
def parquet(n=1024):
    y, x = np.mgrid[0:n, 0:n].astype(np.float32)
    pw, pl = n / 16, n / 4  # ширина и длина дощечки в пикселях
    # ёлочка: поворот на 45° внутри полос
    u = (x + y) / np.sqrt(2)
    v = (x - y) / np.sqrt(2)
    band = np.floor(u / pl).astype(int)
    flip = band % 2
    a = np.where(flip == 0, v, -v)
    plank_id = np.floor(a / pw).astype(int) * 7 + band * 13
    along = np.where(flip == 0, u, u) % pl / pl
    across = (a % pw) / pw
    # периодичность обеспечивается размерами (n кратно)
    tone = (np.sin(plank_id * 12.9898) * 43758.5453) % 1.0
    grain_n = noise(n, 1.6)
    grain = np.sin((across * 6 + grain_n * 4 + tone * 10) * np.pi) * 0.5 + 0.5
    base = lerp(col(112, 66, 36), col(150, 94, 52), tone)
    rgb = lerp(base, base * 0.78, grain * 0.6)
    seam = ((across < 0.04) | (across > 0.96) | (along < 0.015) | (along > 0.985)).astype(np.float32)
    rgb = lerp(rgb, col(40, 24, 14), seam * 0.85)
    wear = noise(n, 2.2)
    rgb = rgb * (0.9 + wear * 0.18)[..., None]
    gloss = 0.55 - seam * 0.4 - wear * 0.15
    h = grain * 0.15 - seam * 0.8
    save("parquet", rgb, gloss, h, 2.5)


def plaster(n=512):
    nn = noise(n, 1.4)
    rgb = lerp(col(216, 212, 202), col(196, 192, 182), nn)
    cracks = np.clip((noise(n, 3.2) - 0.7) * 4, 0, 1)
    rgb = lerp(rgb, rgb * 0.88, cracks)
    save("plaster", rgb, 0.05, nn * 0.6, 1.5)


def wood(name, c1, c2, n=512, gloss=0.35):
    y, x = np.mgrid[0:n, 0:n] / n
    warp = noise(n, 2.0)
    rings = np.sin((x * 24 + warp * 6) * np.pi) * 0.5 + 0.5
    fine = noise(n, 0.8)
    rgb = lerp(col(*c1), col(*c2), rings * 0.7 + fine * 0.3)
    save(name, rgb, gloss + fine * 0.1, rings * 0.25 + fine * 0.2, 1.5)


def fabric_plaid(n=512):
    y, x = np.mgrid[0:n, 0:n] / n
    sx = (np.sin(x * 2 * np.pi * 6) > 0.4).astype(np.float32)
    sy = (np.sin(y * 2 * np.pi * 6) > 0.4).astype(np.float32)
    thin_x = (np.abs(((x * 24) % 1) - 0.5) < 0.06).astype(np.float32)
    thin_y = (np.abs(((y * 24) % 1) - 0.5) < 0.06).astype(np.float32)
    base = col(92, 36, 34)
    rgb = np.ones((n, n, 3)) * base
    rgb = lerp(rgb, col(40, 52, 44), (sx * 0.5 + sy * 0.5))
    rgb = lerp(rgb, col(170, 150, 96), np.clip(thin_x + thin_y, 0, 1) * 0.6)
    weave = (np.sin(x * n * np.pi / 2) * np.sin(y * n * np.pi / 2)) * 0.5 + 0.5
    rgb = rgb * (0.85 + weave * 0.2)[..., None]
    save("fabric_plaid", rgb, 0.04, weave * 0.3, 1.0)


def rug(n=512):
    y, x = np.mgrid[0:n, 0:n] / n
    cx, cy = np.abs(x - 0.5), np.abs(y - 0.5)
    border = ((np.maximum(cx, cy) > 0.40) & (np.maximum(cx, cy) < 0.47)).astype(np.float32)
    medal = (cx + cy < 0.22).astype(np.float32)
    inner = (cx + cy < 0.14).astype(np.float32)
    rgb = np.ones((n, n, 3)) * col(120, 26, 30)
    rgb = lerp(rgb, col(28, 36, 70), border)
    rgb = lerp(rgb, col(170, 120, 60), medal)
    rgb = lerp(rgb, col(30, 50, 60), inner)
    pattern = ((np.sin(x * 60) * np.sin(y * 60)) > 0.6).astype(np.float32)
    rgb = lerp(rgb, rgb * 1.25, pattern * 0.3)
    pile = noise(n, 0.5)
    rgb = rgb * (0.8 + pile * 0.3)[..., None]
    save("rug", rgb, 0.02, pile * 0.4, 1.2)


def metal_painted(name, c, n=512, gloss=0.45):
    nn = noise(n, 1.8)
    chips = np.clip((noise(n, 2.6) - 0.74) * 6, 0, 1)
    rgb = lerp(np.ones((n, n, 3)) * col(*c), col(70, 60, 52), chips)
    rgb = rgb * (0.92 + nn * 0.12)[..., None]
    save(name, rgb, gloss - chips * 0.3, nn * 0.2 - chips * 0.3, 1.5)


def tiles(n=512):
    y, x = np.mgrid[0:n, 0:n] / n
    u, v = (x * 6) % 1, (y * 6) % 1
    grout = ((u < 0.04) | (v < 0.04)).astype(np.float32)
    nn = noise(n, 1.5)
    rgb = lerp(np.ones((n, n, 3)) * col(224, 226, 218), col(150, 146, 132), grout)
    rgb = rgb * (0.95 + nn * 0.08)[..., None]
    save("tiles", rgb, 0.8 - grout * 0.7, -grout * 0.6 + nn * 0.05, 2.0)


def concrete(n=512):
    nn = noise(n, 1.7)
    pores = (noise(n, 0.3) > 0.82).astype(np.float32)
    rgb = lerp(col(120, 120, 116), col(150, 148, 142), nn)
    rgb = lerp(rgb, rgb * 0.7, pores * 0.5)
    save("concrete", rgb, 0.12, nn * 0.5 - pores * 0.2, 1.5)


def paint_wall(n=512):
    # лестничная клетка: зелёная масляная краска снизу, побелка сверху
    y, x = np.mgrid[0:n, 0:n] / n
    nn = noise(n, 1.6)
    lower = (y > 0.45).astype(np.float32)
    rgb = lerp(np.ones((n, n, 3)) * col(212, 210, 200), col(70, 110, 92), lower)
    line = (np.abs(y - 0.45) < 0.006).astype(np.float32)
    rgb = lerp(rgb, col(40, 60, 50), line)
    rgb = rgb * (0.9 + nn * 0.15)[..., None]
    save("paint_wall", rgb, 0.1 + lower * 0.35, nn * 0.3, 1.2)


def asphalt(n=1024):
    nn = noise(n, 1.0)
    big = noise(n, 2.6)
    puddles = np.clip((big - 0.58) * 6, 0, 1)
    rgb = lerp(col(42, 42, 44), col(64, 63, 62), nn)
    rgb = lerp(rgb, rgb * 0.55, puddles)
    # мокрый асфальт: глянец высокий, в лужах — зеркало
    gloss = 0.55 + puddles * 0.45
    save("asphalt", rgb, gloss, nn * 0.4 * (1 - puddles), 2.0)


def facade(n=1024):
    """Фасад панельного дома: окна (часть горит), швы панелей.
    Альфа = маска свечения окон (используется как emissive)."""
    y, x = np.mgrid[0:n, 0:n] / n
    cols_, rows_ = 6, 6
    u, v = (x * cols_) % 1, (y * rows_) % 1
    cx, cy = np.floor(x * cols_), np.floor(y * rows_)
    win = ((u > 0.28) & (u < 0.72) & (v > 0.3) & (v < 0.75)).astype(np.float32)
    frame = (((u > 0.26) & (u < 0.74) & (v > 0.28) & (v < 0.77)).astype(np.float32) - win)
    seam = ((u < 0.01) | (v < 0.01)).astype(np.float32)
    nn = noise(n, 1.5)
    rgb = lerp(col(118, 112, 104), col(140, 134, 122), nn)
    rgb = lerp(rgb, col(70, 66, 60), seam)
    rgb = lerp(rgb, col(190, 186, 176), frame)
    h = (np.sin(cx * 12.9898 + cy * 78.233) * 43758.5453) % 1.0
    lit = (h > 0.55).astype(np.float32) * win
    warm = lerp(np.ones((n, n, 3)) * col(255, 196, 120), col(200, 220, 255), ((h * 7) % 1 > 0.8).astype(np.float32))
    curtain = (np.sin(u * 40) * 0.5 + 0.5) * 0.25
    glass_dark = col(24, 28, 36)
    rgb = lerp(rgb, glass_dark, win * (1 - lit))
    rgb = lerp(rgb, warm * (0.75 + curtain)[..., None], lit)
    img = np.dstack([np.clip(rgb, 0, 1), lit[..., None]])
    Image.fromarray((img * 255).astype(np.uint8), "RGBA").save(f"{OUT}/facade_albedo.png", optimize=True)
    Image.fromarray(normal_from_height(nn * 0.3 - win * 0.5 + frame * 0.3, 1.5), "RGB").save(f"{OUT}/facade_normal.png")
    print("ok facade")


def cork(n=512):
    nn = noise(n, 0.4)
    rgb = lerp(col(150, 104, 64), col(196, 150, 100), nn)
    save("cork", rgb, 0.05, nn, 2.0)


def books(n=512):
    """Атлас корешков книг: 8×1 полос разных цветов с надписями-штрихами."""
    y, x = np.mgrid[0:n, 0:n] / n
    k = np.floor(x * 8)
    palette = np.array([col(120, 30, 28), col(30, 50, 90), col(40, 80, 50), col(150, 120, 60),
                        col(70, 40, 60), col(30, 30, 30), col(160, 150, 130), col(90, 60, 40)])
    rgb = palette[k.astype(int) % 8]
    band = ((y > 0.12) & (y < 0.16) | (y > 0.84) & (y < 0.88)).astype(np.float32)
    rgb = lerp(rgb, col(200, 170, 90), band)
    title = ((y > 0.3) & (y < 0.6) & (np.abs((x * 8) % 1 - 0.5) < 0.08) & (np.sin(y * 300) > 0)).astype(np.float32)
    rgb = lerp(rgb, col(220, 200, 150), title * 0.8)
    nn = noise(n, 1.2)
    rgb = rgb * (0.85 + nn * 0.2)[..., None]
    save("books", rgb, 0.25, nn * 0.2, 1.0)


def paper(n=256):
    nn = noise(n, 0.8)
    y, x = np.mgrid[0:n, 0:n] / n
    lines = ((np.sin(y * 2 * np.pi * 20) > 0.92) & (x > 0.1) & (x < 0.9)).astype(np.float32)
    rgb = lerp(col(232, 226, 206), col(210, 202, 180), nn)
    rgb = lerp(rgb, col(60, 60, 90), lines * 0.5)
    save("paper", rgb, 0.05, nn * 0.2, 0.8)


def coat(n=512):
    nn = noise(n, 0.6)
    y, x = np.mgrid[0:n, 0:n] / n
    twill = (np.sin((x + y) * n * 0.6) * 0.5 + 0.5)
    rgb = lerp(col(64, 58, 48), col(84, 76, 62), twill * 0.5 + nn * 0.5)
    save("coat", rgb, 0.08, twill * 0.3, 1.0)


def skin(n=256):
    nn = noise(n, 1.0)
    rgb = lerp(col(196, 150, 124), col(214, 170, 140), nn)
    save("skin", rgb, 0.25, nn * 0.1, 0.5)


def label_paper(n=256):
    nn = noise(n, 1.0)
    rgb = lerp(col(240, 234, 200), col(226, 216, 176), nn)
    save("label", rgb, 0.1, nn * 0.2, 0.6)


def glass_drops(n=512):
    """Карта капель на стекле: R,G — смещение (нормаль), B — маска капли."""
    img = np.zeros((n, n, 3), np.float32)
    img[..., 0] = 0.5; img[..., 1] = 0.5
    r = np.random.default_rng(7)
    yy, xx = np.mgrid[0:n, 0:n]
    for _ in range(900):
        cx, cy = r.integers(0, n, 2)
        rad = r.uniform(1.5, 6.0) * (1 + (r.random() < 0.08) * 2)
        dx = (xx - cx + n // 2) % n - n // 2
        dy = (yy - cy + n // 2) % n - n // 2
        d2 = (dx * dx + (dy * 0.85) ** 2) / (rad * rad)
        m = d2 < 1
        img[..., 0][m] = 0.5 + dx[m] / rad * 0.5
        img[..., 1][m] = 0.5 + dy[m] / rad * 0.5
        img[..., 2][m] = np.maximum(img[..., 2][m], 1 - d2[m])
    Image.fromarray((np.clip(img, 0, 1) * 255).astype(np.uint8), "RGB").save(f"{OUT}/glass_drops.png")
    print("ok glass_drops")


if len(sys.argv) <= 2:
  wallpaper(); parquet(); plaster()
  wood("wood_dark", (58, 34, 22), (86, 54, 32))
  wood("wood_light", (150, 110, 70), (186, 146, 96), gloss=0.3)
  fabric_plaid(); rug()
  metal_painted("metal_white", (210, 208, 198), gloss=0.5)
  metal_painted("metal_door", (92, 70, 54), gloss=0.35)
  metal_painted("metal_dark", (50, 52, 56), gloss=0.6)
  tiles(); concrete(); paint_wall(); asphalt(); facade(); cork(); books(); paper()
  coat(); skin(); label_paper(); glass_drops()


def curtain(n=512):
    y, x = np.mgrid[0:n, 0:n] / n
    folds = np.sin(x * 2 * np.pi * 6 + noise(n, 2.5) * 2) * 0.5 + 0.5
    velvet = noise(n, 0.5)
    rgb = lerp(col(60, 22, 26), col(104, 40, 42), folds * 0.7 + velvet * 0.3)
    save("curtain", rgb, 0.12, folds * 0.6, 1.5)


def sky(w=1024, h=512):
    """Грозовое небо, эквиректангулярная развёртка, бесшовно по горизонтали."""
    big = noise(1024, 2.4, seed=11)[:h, :]
    mid = noise(1024, 1.6, seed=12)[:h, :]
    y = np.linspace(0, 1, h)[:, None]
    clouds = np.clip(big * 0.7 + mid * 0.3, 0, 1)
    top = col(26, 30, 38); horizon = col(70, 74, 84)
    grad = top + (horizon - top) * np.clip(y * 1.6, 0, 1)[..., None]
    rgb = grad * (0.55 + clouds * 0.9)[..., None]
    # снизу (ниже горизонта) — тёмный город
    rgb[int(h * 0.55):] *= 0.35
    Image.fromarray((np.clip(rgb, 0, 1) * 255).astype(np.uint8), "RGB").save(f"{OUT}/sky.png")
    print("ok sky")


curtain(); sky()
