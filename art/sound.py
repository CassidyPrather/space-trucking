"""Everything you hear: python art/sound.py <folder of the CC0 recordings>

Short knocks, creaks and coins are recordings (CREDITS.md says whose), layered and
slowed. The trader's voice, the engine and the air are made here. No music.
Files go to Sound/, one ogg each; names ending in a number are takes of one sound.
"""

import subprocess
import sys
from pathlib import Path

import numpy as np
from scipy import signal

RATE = 44100
OUT = Path(__file__).parent.parent / "Packages/net.wirenook.space-trucking/Sound"
FROM = Path(sys.argv[1]) if len(sys.argv) > 1 else None
rng = np.random.default_rng(7)


# ---- Tools ------------------------------------------------------------------------------

def load(name, speed=1.0, cut=None):
    raw = subprocess.run(["ffmpeg", "-v", "error", "-i", str(FROM / name), "-ac", "1", "-ar", str(RATE), "-f", "f32le", "-"], capture_output=True, check=True).stdout
    x = np.frombuffer(raw, np.float32).astype(np.float64)
    if cut:
        x = x[int(cut[0] * RATE):int(cut[1] * RATE)]
    if speed != 1.0:
        x = signal.resample(x, int(len(x) / speed))
    return x / max(1e-6, np.abs(x).max())


def mix(seconds, *layers):
    """Each layer is (sound, when, how loud)."""
    out = np.zeros(int(seconds * RATE))
    for x, at, gain in layers:
        i = int(at * RATE)
        n = min(len(x), len(out) - i)
        if n > 0:
            out[i:i + n] += x[:n] * gain
    return out


def band(x, low=None, high=None, order=2):
    if low and high:
        s = signal.butter(order, [low, high], "band", fs=RATE, output="sos")
    elif low:
        s = signal.butter(order, low, "high", fs=RATE, output="sos")
    else:
        s = signal.butter(order, high, "low", fs=RATE, output="sos")
    return signal.sosfilt(s, x)


def fade(x, a=0.002, b=0.05):
    x = x.copy()
    n, m = max(1, int(a * RATE)), max(1, int(b * RATE))
    x[:n] *= np.linspace(0, 1, n)
    x[-m:] *= np.linspace(1, 0, m) ** 2
    return x


def noise(seconds):
    return rng.standard_normal(int(seconds * RATE))


def wander(seconds, step, low, high):
    """A slow curve that ends where it began, for loops that breathe."""
    n = max(4, int(seconds / step))
    points = rng.uniform(low, high, n)
    t = np.linspace(0, n, int(seconds * RATE), endpoint=False)
    i = t.astype(int)
    f = (1 - np.cos((t - i) * np.pi)) / 2
    return points[i % n] * (1 - f) + points[(i + 1) % n] * f


def seamless(x, seconds, over=1.5):
    """Folds the tail into the head, so that the end runs into the beginning."""
    n, m = int(seconds * RATE), int(over * RATE)
    assert len(x) >= n + m, (len(x), n, m)
    out = x[:n].copy()
    t = np.linspace(0, np.pi / 2, m)
    out[:m] = out[:m] * np.sin(t) + x[n:n + m] * np.cos(t)
    return out


def save(name, x, level=-20.0, loop=False):
    """`level` is the loudest 200 ms, in dB under full scale; peaks are held under -1."""
    x = band(x, 25)
    if not loop:
        x = fade(x)
    w = int(0.2 * RATE)
    power = np.convolve(x ** 2, np.ones(w) / w, "same")
    x = x * (10 ** (level / 20) / np.sqrt(power.max()))
    peak = np.abs(x).max()
    top = 10 ** (-1 / 20)
    if peak > top:
        x = np.tanh(x / top * 0.9) * top
    OUT.mkdir(parents=True, exist_ok=True)
    pcm = (np.clip(x, -1, 1) * 32767).astype("<i2").tobytes()
    subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "s16le", "-ar", str(RATE), "-ac", "1", "-i", "-", "-c:a", "libvorbis", "-q:a", "5", str(OUT / f"{name}.ogg")], input=pcm, check=True)
    print(f"{name:16s}{len(x) / RATE:7.2f} s   peak {20 * np.log10(np.abs(x).max()):6.1f} dB")


# ---- Hands on things ----------------------------------------------------------------------

IMPACT, RPG, CASINO = "kenney-impact-sounds", "kenney-rpg-audio", "kenney-casino-audio"


def cargo():
    for i in range(3):
        wood, soft = load(f"{IMPACT}/impactPlank_medium_00{i + 1}.ogg", 0.80), load(f"{IMPACT}/impactSoft_heavy_00{i}.ogg", 0.85)
        save(f"stow-{i + 1}", mix(0.8, (wood, 0, 0.8), (soft, 0.004, 0.7), (load(f"{RPG}/creak{i % 3 + 1}.ogg", 0.8), 0.09, 0.12)), -19)
        heavy = load(f"{IMPACT}/impactWood_heavy_00{i}.ogg", 0.62)
        save(f"stow-long-{i + 1}", mix(1.2, (heavy, 0, 0.8), (load(f"{IMPACT}/impactSoft_heavy_00{i + 1}.ogg", 0.6), 0.003, 0.9), (load(f"{IMPACT}/impactMetal_heavy_00{i}.ogg", 0.7), 0.05, 0.25), (load(f"{IMPACT}/impactPlank_medium_00{i}.ogg", 0.7), 0.13, 0.35)), -17)
        strap = load(f"{RPG}/" + ("beltHandle1.ogg", "handleSmallLeather.ogg", "beltHandle2.ogg")[i], 0.9)
        save(f"lift-{i + 1}", mix(0.6, (strap, 0, 0.9), (load(f"{RPG}/cloth{i + 1}.ogg", 1.0), 0.02, 0.35)), -25)


def machinery():
    latch, click = load(f"{RPG}/metalLatch.ogg", 0.8), load(f"{RPG}/metalClick.ogg", 0.8)
    save("lever", mix(1.0, (load(f"{RPG}/creak2.ogg", 1.25), 0, 0.30), (latch, 0.24, 0.9), (load(f"{IMPACT}/impactMetal_heavy_001.ogg", 0.9), 0.25, 0.5)), -19)
    save("tick", mix(0.35, (load(f"{IMPACT}/impactGlass_light_002.ogg", 1.3), 0, 0.4), (click, 0.0, 0.7)), -26)
    # The door: two leaves on rails, a stop, a bar dropped.
    slide = band(noise(0.8), 180, 1400) * np.hanning(int(0.8 * RATE)) * (0.6 + 0.4 * np.sign(np.sin(2 * np.pi * 19 * np.arange(int(0.8 * RATE)) / RATE)))
    slide /= np.abs(slide).max()
    slam = load(f"{RPG}/doorClose_3.ogg", 0.72)
    save("door-shut", mix(1.7, (slide, 0, 0.30), (slam, 0.36, 0.9), (load(f"{IMPACT}/impactMetal_heavy_003.ogg", 0.7), 0.70, 0.5), (latch, 0.82, 0.3)), -17)
    save("door-open", mix(1.9, (latch, 0, 0.6), (slide, 0.18, 0.35), (np.concatenate([slide, slide * 0.7]), 0.35, 0.25), (load(f"{IMPACT}/impactWood_heavy_002.ogg", 0.7), 1.25, 0.6)), -20)
    # Away: ropes, a lurch, and the propellers take hold.
    t = np.arange(int(3.6 * RATE)) / RATE
    turn = np.cumsum(5 + 9 * (1 - np.exp(-t / 1.1))) / RATE
    chug = band(noise(3.6), 60, 420) * (0.5 + 0.5 * np.sin(2 * np.pi * turn)) ** 3 * np.clip(t / 0.8, 0, 1) * np.clip((3.6 - t) / 1.2, 0, 1)
    save("launch", mix(3.7, (load(f"{IMPACT}/impactSoft_heavy_003.ogg", 0.4), 0, 0.8), (load(f"{RPG}/creak1.ogg", 0.55), 0.05, 0.35), (chug / np.abs(chug).max(), 0.15, 0.55), (load(f"{RPG}/creak3.ogg", 0.5), 0.9, 0.2)), -16)
    save("arrive", mix(2.4, (load(f"{IMPACT}/impactSoft_heavy_002.ogg", 0.42), 0, 0.9), (load(f"{IMPACT}/impactWood_heavy_003.ogg", 0.5), 0.02, 0.6), (load(f"{RPG}/creak2.ogg", 0.5), 0.25, 0.4), (load(f"{RPG}/creak1.ogg", 0.62), 1.0, 0.22)), -16)
    rattle = load(f"{CASINO}/dice-shake-2.ogg", 0.7)
    save("jolt", mix(2.6, (load(f"{IMPACT}/impactSoft_heavy_001.ogg", 0.35), 0, 1.0), (load(f"{IMPACT}/impactPlate_heavy_002.ogg", 0.5), 0.01, 0.55), (load(f"{IMPACT}/impactWood_heavy_004.ogg", 0.5), 0.03, 0.6), (rattle, 0.10, 0.30),
                     (load(f"{RPG}/metalPot1.ogg", 0.9), 0.17, 0.16), (load(f"{RPG}/creak1.ogg", 0.5), 0.35, 0.35), (load(f"{RPG}/creak3.ogg", 0.55), 1.2, 0.18)), -13)


def bell(pitch, seconds, partials, strike=0.3):
    t = np.arange(int(seconds * RATE)) / RATE
    x = sum(a * np.sin(2 * np.pi * pitch * r * t + i) * np.exp(-t * d) for i, (r, a, d) in enumerate(partials))
    x += strike * band(noise(seconds), 3000) * np.exp(-t * 220)
    return x / np.abs(x).max()


SMALL = [(1.0, 1.0, 3.2), (1.003, 0.6, 3.0), (2.72, 0.55, 5.5), (5.2, 0.30, 9), (8.3, 0.16, 15), (11.9, 0.08, 24)]
SHIPS = [(0.5, 0.5, 1.0), (1.0, 1.0, 1.4), (1.19, 0.55, 1.9), (1.5, 0.35, 2.4), (2.01, 0.5, 2.6), (2.66, 0.25, 4), (3.98, 0.16, 6)]


def bells():
    save("bell", bell(1960, 2.2, SMALL), -21)
    coins = load(f"{RPG}/handleCoins.ogg")
    chips = load(f"{CASINO}/chips-handle-5.ogg", 0.9)
    save("deal", mix(2.4, (bell(1960, 2.2, SMALL), 0, 0.55), (bell(1960, 2.0, SMALL), 0.15, 0.45), (coins, 0.45, 0.45), (chips, 0.8, 0.25)), -19)
    save("ships-bell", bell(620, 2.8, SHIPS, 0.15), -21)


# ---- The trader's voice -----------------------------------------------------------------
# A croak is a throat opening forty times a second into a round mouth: a run of clicks,
# each ringing at the mouth's own pitch. What it means is in how the two of them move.

def croak(seconds, rate, mouth, loud=None, breath=0.05, throat=1.0):
    """`rate` and `mouth` are curves given as lists of points along the croak."""
    n = int(seconds * RATE)
    t = np.linspace(0, 1, n)
    curve = lambda pts: np.interp(t, np.linspace(0, 1, len(pts)), pts)
    r, m = curve(rate) * (1 + 0.03 * np.sin(2 * np.pi * 5.1 * t * seconds)), curve(mouth)
    a = curve(loud or [0, 1, 1, 0.8, 0]) ** 1.2
    beat = np.cumsum(r) / RATE
    clicks = np.zeros(n)
    where = np.nonzero(np.diff(np.floor(beat)))[0]
    clicks[where] = rng.uniform(0.75, 1.0, len(where))
    puff = np.exp(-np.arange(int(0.012 * RATE)) / (0.0016 * RATE))
    source = signal.fftconvolve(clicks, puff)[:n] + breath * noise(seconds)[:n] * (0.3 + 0.7 * (np.sin(2 * np.pi * beat) > 0))
    out = np.zeros(n)
    # Two rings that move: worked in short overlapping pieces.
    size, hop = 1024, 256
    window = np.hanning(size)
    padded = np.concatenate([source, np.zeros(size)])
    total = np.zeros(n + size)
    for i in range(0, n, hop):
        f = m[min(i, n - 1)]
        piece = padded[max(0, i - 2048):i + size]
        y = np.zeros(len(piece))
        for ratio, gain, q in ((1.0, 1.0, 9), (2.45, 0.40 * throat, 10), (4.1, 0.12 * throat, 8), (0.36, 0.55, 3)):
            b, c = signal.iirpeak(min(f * ratio, 15000), q, fs=RATE)
            y += gain * signal.lfilter(b, c, piece)
        total[i:i + size] += y[-size:] * window
    out = total[:n] * a
    return out / np.abs(out).max()


def voice():
    rest = lambda s: np.zeros(int(s * RATE))
    say = lambda *parts: np.concatenate(parts)
    # Hello: two notes, the second one higher and held.
    save("trader-hello", say(croak(0.22, [58, 70], [420, 520]), rest(0.07), croak(0.42, [66, 88, 80], [500, 760, 690])), -20)
    # Hm? One note that asks.
    save("trader-hm-1", croak(0.42, [52, 60, 92], [380, 430, 700]), -22)
    save("trader-hm-2", croak(0.36, [60, 58, 84], [420, 470, 640]), -22)
    # Counting under the breath.
    save("trader-count-1", say(*(x for k in range(3) for x in (croak(0.10, [62 + 5 * k, 56 + 5 * k], [360 + 40 * k, 330 + 40 * k], breath=0.12), rest(0.12)))), -26)
    save("trader-count-2", say(*(x for k in range(4) for x in (croak(0.08, [70 - 4 * k, 62 - 4 * k], [430 - 25 * k, 400 - 25 * k], breath=0.12), rest(0.10 + 0.03 * (k % 2))))), -26)
    # A deal: a laugh from a big throat.
    save("trader-glad", say(croak(0.30, [70, 104], [520, 880]), rest(0.05), *(x for k in range(4) for x in (croak(0.13, [100 - 6 * k, 80 - 6 * k], [820 - 60 * k, 640 - 50 * k]), rest(0.05)))), -19)
    # Not at that price.
    save("trader-cross", say(croak(0.16, [46, 40], [340, 300], breath=0.3), rest(0.06), croak(0.62, [62, 40, 27], [560, 380, 250], [0, 1, 0.9, 0.6, 0], breath=0.18)), -20)
    # Asleep: in, a pause, and out through the nose.
    t = np.arange(int(1.5 * RATE)) / RATE
    snore = croak(1.5, [22, 26, 24], [260, 330, 280], [0, 0.6, 1, 0.7, 0], breath=0.25)
    out = band(noise(1.3), 350, 1100) * np.hanning(int(1.3 * RATE)) ** 1.5
    save("trader-snore", say(snore, rest(0.35), out / np.abs(out).max() * 0.28, rest(0.9)), -27)


# ---- Air ------------------------------------------------------------------------------------

def creaks(seconds, count, gain):
    """The hull talking to itself, never on the seam."""
    out = np.zeros(int(seconds * RATE))
    for k in range(count):
        c = band(load(f"{RPG}/creak{rng.integers(1, 4)}.ogg", rng.uniform(0.35, 0.6)), 80, 1800)
        at = int((0.12 + 0.76 * (k + rng.uniform(0.1, 0.9)) / count) * seconds * RATE)
        n = min(len(c), len(out) - at)
        out[at:at + n] += fade(c, 0.03, 0.2)[:n] * gain * rng.uniform(0.5, 1)
    return out


def air():
    # Inside: boards, a lamp that hums, weather on the other side of the planks.
    s, over = 40, 2
    long = s + over
    wind = band(noise(long), 90, 380) * wander(long, 5, 0.35, 1.0)
    lamp = sum(np.sin(2 * np.pi * f * np.arange(int(long * RATE)) / RATE + f) * a for f, a in ((118.0, 0.5), (236.3, 0.25), (59.1, 0.3)))
    x = seamless(wind / wind.std() * 0.5 + lamp * 0.14, s, over)
    save("ship", x + creaks(s, 7, 2.2), -34, loop=True)

    # The engine: something large and patient going round, with a loose plate.
    s = 12
    t = np.arange(int(s * RATE)) / RATE
    beat = 2.5  # whole turns fit the loop
    low = sum(np.sin(2 * np.pi * 42.5 * k * t + k) * a * (1 + 0.35 * np.sin(2 * np.pi * beat * t + k)) for k, a in ((1, 1.0), (2, 0.6), (3, 0.28), (4, 0.18), (6, 0.08)))
    rush = band(np.tile(noise(s), 2), 120, 900)[-len(t):] * (0.45 + 0.55 * (0.5 + 0.5 * np.sin(2 * np.pi * beat * t)) ** 2)
    plate = np.zeros(len(t))
    tap = load(f"{IMPACT}/impactPlate_light_001.ogg", 0.8)
    for k in range(int(s * beat)):
        i = int((k / beat + 0.13) * RATE)
        n = min(len(tap), len(plate) - i)
        plate[i:i + n] += tap[:n] * (0.10 if k % 3 else 0.2)
    save("engine", low * 0.5 + rush / rush.std() * 0.22 + band(plate, 200, 3000) * 0.7, -28, loop=True)

    # The quay: open air, ropes, a buoy's bell a long way off, a horn further than that.
    s, over = 48, 3
    long = s + over
    wind = band(noise(long), 200, 1100, 1) * wander(long, 4, 0.15, 1.0) + 0.8 * band(noise(long), 60, 240) * wander(long, 6, 0.4, 1.0)
    x = seamless(wind / wind.std(), s, over) * 0.45 + creaks(s, 9, 1.7)
    far = np.zeros(len(x))
    for at, gain in ((5.2, 0.9), (6.9, 0.6), (21.0, 0.8), (33.4, 0.9), (34.8, 0.55), (36.9, 0.4)):
        b = band(bell(415, 3.5, SHIPS, 0), None, 1500) * gain
        i = int(at * RATE)
        far[i:i + len(b)] += b
    t = np.arange(int(3.2 * RATE)) / RATE
    horn = sum(np.sin(2 * np.pi * 98 * k * t) / k for k in (1, 2, 3, 5)) * np.interp(t, [0, 0.35, 2.4, 3.2], [0, 1, 0.9, 0])
    i = int(26 * RATE)
    far[i:i + len(horn)] += band(horn, None, 420) * 0.5
    echo = np.zeros(len(far))
    for delay, gain in ((0.31, 0.45), (0.67, 0.30), (1.13, 0.18)):
        echo += np.roll(far, int(delay * RATE)) * gain
    save("quay", x + (far + band(echo, None, 900)) * 0.55, -32, loop=True)

    # The den: a small fire, a kettle that never quite boils, a clock.
    fire = load("opengameart/fire.wav")
    s, over = 26, 2
    crackle = seamless(fire, s, over) if len(fire) >= (s + over) * RATE else fire
    s = len(crackle) / RATE
    t = np.arange(len(crackle)) / RATE
    kettle = band(np.tile(noise(s), 2), 2300, 4200)[-len(t):] * wander(s, 3, 0.1, 1.0)[:len(t)]
    ticks = np.zeros(len(t))
    tick, tock = load(f"{RPG}/metalClick.ogg", 1.7, (0, 0.1)), load(f"{RPG}/metalClick.ogg", 1.35, (0, 0.1))
    for k in range(int(s)):
        c = fade(tick if k % 2 else tock, 0.001, 0.02)
        i = int((k + 0.4) * RATE)
        n = min(len(c), len(ticks) - i)
        ticks[i:i + n] += c[:n]
    save("den", crackle / crackle.std() * 0.5 + kettle / kettle.std() * 0.05 + band(ticks, 500, 5000) * 0.6, -30, loop=True)


if __name__ == "__main__":
    cargo()
    machinery()
    bells()
    voice()
    air()
