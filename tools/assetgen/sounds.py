"""Процедурные звуки сцены 1.1 (WAV 44.1 кГц, 16 бит).
Дождь и фон — бесшовные петли (спектральная фильтрация по кругу).
python3 sounds.py <папка>
"""
import sys, os, wave
import numpy as np

OUT = sys.argv[1] if len(sys.argv) > 1 else "assets/sounds"
os.makedirs(OUT, exist_ok=True)
SR = 44100
rng = np.random.default_rng(42)


def save(name, x, stereo=False):
    x = np.asarray(x, np.float64)
    peak = np.max(np.abs(x)) + 1e-9
    x = x / peak * 0.89
    if stereo and x.ndim == 1:
        x = np.stack([x, x], -1)
    data = (np.clip(x, -1, 1) * 32767).astype(np.int16)
    with wave.open(f"{OUT}/{name}.wav", "wb") as w:
        w.setnchannels(2 if data.ndim == 2 else 1)
        w.setsampwidth(2)
        w.setframerate(SR)
        w.writeframes(data.tobytes())
    print("ok", name, f"{len(data)/SR:.1f} c")


def shaped_noise(n, curve):
    """Шум с заданной АЧХ curve(freq_hz) — бесшовный по кругу."""
    spec = np.fft.rfft(rng.normal(size=n))
    f = np.fft.rfftfreq(n, 1 / SR)
    spec *= curve(np.maximum(f, 1.0))
    return np.fft.irfft(spec, n)


def env(n, a, d):
    t = np.arange(n) / SR
    return np.minimum(t / max(a, 1e-4), 1.0) * np.exp(-t / d)


# --- дождь за стеклом (глухой) и у открытого окна (яркий)
n = SR * 12
def rain_curve(lo, hi):
    return lambda f: (f / lo) ** 0.5 / (1 + (f / lo)) / (1 + (f / hi) ** 2)
rain_l = shaped_noise(n, rain_curve(300, 3500))
rain_r = shaped_noise(n, rain_curve(300, 3500))
# отдельные капли по стеклу и подоконнику
for _ in range(1800):
    pos = rng.integers(0, n - 2000)
    k = rng.uniform(0.2, 1.0)
    click = np.sin(np.arange(400) * rng.uniform(0.15, 0.6)) * env(400, 0.0005, 0.002) * k
    ch = rain_l if rng.random() < 0.5 else rain_r
    ch[pos:pos + 400] += click * 3.0
save("rain_inside", np.stack([rain_l, rain_r], -1))
near_l = shaped_noise(n, rain_curve(900, 9000))
near_r = shaped_noise(n, rain_curve(900, 9000))
save("rain_outside", np.stack([near_l, near_r], -1))

# --- гром: треск + долгий раскат
def thunder(seed, dur=7.0, crack=0.6):
    r = np.random.default_rng(seed)
    m = int(SR * dur)
    rumble = shaped_noise(m, lambda f: 1 / (1 + (f / 60) ** 2.5))
    am = np.convolve(np.abs(r.normal(size=m // 2000 + 2)), np.ones(3) / 3, "same")
    am = np.interp(np.arange(m), np.linspace(0, m, len(am)), am)
    e = env(m, 0.15, dur * 0.35)
    x = rumble * am * e
    c = shaped_noise(m, lambda f: 1 / (1 + (f / 1800) ** 2)) * env(m, 0.002, 0.25) * crack
    return x + c
for i in range(3):
    save(f"thunder_{i}", thunder(10 + i, 6.0 + i, crack=0.4 + 0.3 * i))

# --- комната: гул холодильника + тиканье часов
m = SR * 10
t = np.arange(m) / SR
hum = (np.sin(2 * np.pi * 50 * t) * 0.3 + np.sin(2 * np.pi * 100 * t) * 0.15) * 0.15
room = shaped_noise(m, lambda f: 1 / (1 + (f / 200) ** 2)) * 0.3 + hum
for k in range(10):
    p = int(k * SR)
    tick = shaped_noise(600, lambda f: (f / 3000) / (1 + (f / 3000) ** 2)) * env(600, 0.0003, 0.004)
    room[p:p + 600] += tick * 2.5
save("room_tone", room)

# --- шаги по паркету (4 варианта)
for i in range(4):
    m = int(SR * 0.25)
    thump = np.sin(2 * np.pi * np.linspace(90, 55, m) * np.arange(m) / SR) * env(m, 0.002, 0.04)
    creak = shaped_noise(m, lambda f: 1 / (1 + ((f - 900) / 400) ** 2)) * env(m, 0.01, 0.06) * 0.3
    save(f"step_{i}", thump + creak + shaped_noise(m, lambda f: 1 / (1 + (f / 2000) ** 2)) * env(m, 0.001, 0.015) * 0.4)

# --- Peel: отрыв бумажного стикера + низкий удар «вещь вспомнила себя»
m = int(SR * 1.2)
tear = shaped_noise(m, lambda f: (f / 2500) / (1 + (f / 2500) ** 2)) * env(m, 0.01, 0.12)
tear *= (1 + 0.6 * np.sin(np.arange(m) / SR * 2 * np.pi * 37))
boom = np.sin(2 * np.pi * 48 * np.arange(m) / SR) * env(m, 0.02, 0.35) * 0.9
save("peel", tear + boom)
# --- накопление Peel (держим ЛКМ): тональный подъём
m = int(SR * 1.6)
fr = np.linspace(180, 520, m)
save("peel_charge", np.sin(2 * np.pi * np.cumsum(fr) / SR) * 0.4 * np.minimum(np.arange(m) / (SR * 0.2), 1))
# --- Scan вход/выход
m = int(SR * 0.5)
fr = np.linspace(300, 1200, m)
save("scan_on", np.sin(2 * np.pi * np.cumsum(fr) / SR) * env(m, 0.02, 0.15) * 0.6
     + shaped_noise(m, lambda f: 1 / (1 + ((f - 4000) / 1500) ** 2)) * env(m, 0.01, 0.1) * 0.3)
save("scan_off", (np.sin(2 * np.pi * np.cumsum(fr[::-1]) / SR) * env(m, 0.02, 0.12) * 0.5))
# --- рация Ирины: треск в начале реплики
m = int(SR * 0.35)
save("radio", shaped_noise(m, lambda f: 1 / (1 + ((f - 1800) / 900) ** 2)) * env(m, 0.005, 0.12)
     * (1 + (rng.random(m) > 0.97) * 3))
# --- дверь: скрип петель
m = int(SR * 1.6)
fr = 320 + 140 * np.sin(np.linspace(0, 3, m)) + rng.normal(size=m).cumsum() * 0.02
sq = np.sin(2 * np.pi * np.cumsum(fr) / SR)
sq = np.sign(sq) * np.abs(sq) ** 0.6
save("door_creak", sq * np.minimum(np.arange(m) / (SR * 0.1), 1) * np.exp(-np.arange(m) / (SR * 0.9)) * 0.5)
# --- взять / бросить предмет
m = int(SR * 0.2)
save("grab", np.sin(2 * np.pi * 140 * np.arange(m) / SR) * env(m, 0.001, 0.03)
     + shaped_noise(m, lambda f: 1 / (1 + (f / 1500) ** 2)) * env(m, 0.001, 0.02) * 0.5)
m = int(SR * 0.35)
save("impact", np.sin(2 * np.pi * 75 * np.arange(m) / SR) * env(m, 0.001, 0.06)
     + shaped_noise(m, lambda f: 1 / (1 + (f / 900) ** 2)) * env(m, 0.001, 0.05) * 0.8)
# --- музыкальная нота Короткова/финала — три ноты контрабаса
m = int(SR * 3.0)
x = np.zeros(m)
for k, (f0, st) in enumerate([(55.0, 0.0), (65.4, 0.8), (49.0, 1.6)]):
    s = int(st * SR)
    l = m - s
    tt = np.arange(l) / SR
    x[s:] += (np.sin(2 * np.pi * f0 * tt) + 0.5 * np.sin(4 * np.pi * f0 * tt) + 0.2 * np.sin(6 * np.pi * f0 * tt)) * env(l, 0.03, 0.9)
save("sting", x)
