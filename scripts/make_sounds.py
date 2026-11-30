"""Writes the game's sounds, assets/sounds/*.wav, by synthesis.

Run from the repository: `python scripts/make_sounds.py`. Edit this script, not
the WAV files. Each sound is made from filtered noise, falling sine thumps,
bells of inharmonic partials and a bugle of harmonics, with a canyon's echo,
then scaled to the energy `ENERGY` gives it, in the dB of `cargo sim sound`:
the sum of the squared samples over the rate. A shot that plays many times a
second in a fight is quiet; the blast, the claim and the end of a match are
heard over them. The noise is seeded, so the same script writes the same files.
"""

import math
import random
import struct
import wave

RATE = 44100

# The energy of each sound, in dB, as `cargo sim sound` reads it.
ENERGY = {
    "pistol": -38.0,
    "rifle": -34.0,
    "gunner": -36.0,
    "gatling": -45.0,
    "blast": -17.0,
    "claim": -24.0,
    "recruit": -25.0,
    "win": -16.0,
    "loss": -18.0,
    "ricochet": -30.0,
    "hammer": -29.0,
    "collapse": -24.0,
    "till": -29.0,
    "delivered": -29.0,
}


def silence(seconds):
    return [0.0] * int(seconds * RATE)


def mix(into, sound, at=0.0, gain=1.0):
    start = int(at * RATE)
    if len(into) < start + len(sound):
        into.extend([0.0] * (start + len(sound) - len(into)))
    for i, s in enumerate(sound):
        into[start + i] += s * gain
    return into


def noise(seconds, rng):
    return [rng.uniform(-1.0, 1.0) for _ in range(int(seconds * RATE))]


def env_exp(sound, tau, attack=0.0005):
    """An attack of `attack` seconds, then a fall by e every `tau` seconds."""
    a = max(1, int(attack * RATE))
    out = []
    for i, s in enumerate(sound):
        t = i / RATE
        g = min(1.0, (i + 1) / a) * math.exp(-t / tau)
        out.append(s * g)
    return out


def biquad(sound, kind, freq, q=0.707):
    """An RBJ biquad: lowpass, highpass or bandpass. `freq` may be a function of
    time in seconds, for a sweep."""
    out = []
    x1 = x2 = y1 = y2 = 0.0
    for i, x in enumerate(sound):
        f = freq(i / RATE) if callable(freq) else freq
        f = min(max(f, 20.0), RATE * 0.45)
        w = 2 * math.pi * f / RATE
        cw, sw = math.cos(w), math.sin(w)
        alpha = sw / (2 * q)
        if kind == "low":
            b0, b1, b2 = (1 - cw) / 2, 1 - cw, (1 - cw) / 2
        elif kind == "high":
            b0, b1, b2 = (1 + cw) / 2, -(1 + cw), (1 + cw) / 2
        else:
            b0, b1, b2 = alpha, 0.0, -alpha
        a0, a1, a2 = 1 + alpha, -2 * cw, 1 - alpha
        y = (b0 * x + b1 * x1 + b2 * x2 - a1 * y1 - a2 * y2) / a0
        x2, x1, y2, y1 = x1, x, y1, y
        out.append(y)
    return out


def thump(seconds, f0, f1, tau):
    """A sine falling from f0 to f1 Hz, its level falling by e every tau."""
    out = []
    phase = 0.0
    n = int(seconds * RATE)
    for i in range(n):
        t = i / RATE
        f = f1 + (f0 - f1) * math.exp(-t / (tau * 0.6))
        phase += 2 * math.pi * f / RATE
        out.append(math.sin(phase) * math.exp(-t / tau))
    return out


def echo(sound, taps):
    """The sound with its echoes, each (delay s, gain, lowpass Hz): a canyon."""
    out = list(sound)
    for delay, gain, cut in taps:
        mix(out, biquad(biquad(sound, "low", cut), "low", cut), delay, gain)
    return out


def bell(seconds, f0, partials):
    """Partials of (ratio, level, decay s) over f0: a bell, a triangle."""
    out = []
    n = int(seconds * RATE)
    for i in range(n):
        t = i / RATE
        s = 0.0
        for ratio, level, decay in partials:
            s += level * math.sin(2 * math.pi * f0 * ratio * t) * math.exp(-t / decay)
        out.append(s * min(1.0, i / 40.0))
    return out


def bugle(notes, rng):
    """A bugle: each (start s, length s, Hz) a note of harmonics falling by
    1/n, bright as it is blown and softer as it is held, with a little vibrato
    and breath."""
    out = []
    for start, length, f in notes:
        n = int(length * RATE)
        tone = []
        phase = 0.0
        for i in range(n):
            t = i / RATE
            # It swells in 30 ms and falls away over the last 60 ms.
            level = min(1.0, t / 0.03) * min(1.0, (length - t) / 0.06)
            bright = 0.35 + 0.65 * math.exp(-t / 0.25)
            vib = 1.0 + 0.004 * math.sin(2 * math.pi * 5.5 * t) * min(1.0, t / 0.2)
            phase += 2 * math.pi * f * vib / RATE
            s = 0.0
            for h in range(1, 9):
                s += math.sin(phase * h) / h * (bright ** (h - 1))
            tone.append(s * level)
        breath = biquad(noise(length, rng), "band", f * 2, 2.0)
        for i in range(n):
            tone[i] += breath[i] * 0.08 * min(1.0, (length - i / RATE) / 0.06)
        mix(out, tone, start)
    return out


def gunshot(rng, crack_cut, body_cut, body_tau, boom_f, boom_tau, tail_tau, taps, length):
    """A shot: the crack of the powder, a body of noise falling darker, a low
    boom, the tail of it in the air, and its echoes off the rocks."""
    crack = env_exp(biquad(noise(0.02, rng), "high", crack_cut), 0.0025)
    body = env_exp(biquad(noise(length, rng), "low", lambda t: body_cut * math.exp(-t / 0.05) + 300), body_tau)
    boom = thump(length, boom_f * 2.2, boom_f, boom_tau)
    tail = env_exp(biquad(noise(length, rng), "low", 700), tail_tau, 0.01)
    shot = mix(mix(mix(crack, body, 0, 0.9), boom, 0, 0.8), tail, 0.005, 0.18)
    return echo(shot, taps)


def make(name, rng):
    if name == "pistol":
        return gunshot(rng, 2500, 4000, 0.022, 120, 0.035, 0.09, [(0.14, 0.25, 1200), (0.31, 0.12, 800)], 0.35)
    if name == "rifle":
        return gunshot(rng, 2000, 3200, 0.035, 85, 0.06, 0.16, [(0.19, 0.3, 1000), (0.42, 0.14, 700)], 0.55)
    if name == "gunner":
        return gunshot(rng, 2200, 3600, 0.03, 95, 0.05, 0.13, [(0.17, 0.28, 1100), (0.37, 0.12, 750)], 0.5)
    if name == "gatling":
        # Short and dry, with the click of the crank, so twenty a second rattle.
        shot = gunshot(rng, 3000, 3000, 0.012, 110, 0.02, 0.03, [(0.09, 0.12, 1200)], 0.12)
        click = env_exp(biquad(noise(0.01, rng), "band", 3200, 4.0), 0.002)
        return mix(shot, click, 0.0, 0.6)
    if name == "blast":
        # Dynamite: a deep boom, a roar of noise growing darker, and the
        # crackle of what it threw falling back.
        boom = thump(2.0, 70, 32, 0.35)
        roar = env_exp(biquad(noise(2.0, rng), "low", lambda t: 1800 * math.exp(-t / 0.12) + 150), 0.35, 0.003)
        crack = env_exp(biquad(noise(0.03, rng), "high", 1500), 0.006)
        debris = [0.0] * int(2.0 * RATE)
        for _ in range(40):
            at = 0.15 + rng.random() ** 1.5 * 1.2
            grit = env_exp(biquad(noise(0.02, rng), "band", rng.uniform(1500, 4000), 3.0), 0.004)
            mix(debris, grit, at, rng.uniform(0.05, 0.2) * math.exp(-at / 0.8))
        out = mix(mix(mix(boom, roar, 0, 0.9), crack, 0, 0.6), debris, 0, 1.0)
        return echo(out, [(0.35, 0.3, 500), (0.8, 0.15, 350)])
    if name == "claim":
        # A dinner triangle struck twice: the claim is ours.
        tri = [(1.0, 1.0, 0.5), (2.76, 0.5, 0.35), (5.40, 0.3, 0.2), (8.93, 0.15, 0.12)]
        out = mix(bell(0.9, 1320, tri), bell(0.9, 1320, tri), 0.13, 0.7)
        return out
    if name == "recruit":
        # Two notes of the bugle: men out of the gate.
        return bugle([(0.0, 0.11, 392.0), (0.12, 0.26, 523.25)], rng)
    if name == "win":
        # The bugle's charge: G C E G, then the last one held.
        g, c, e, g2 = 392.0, 523.25, 659.25, 783.99
        return bugle([(0.0, 0.13, g), (0.15, 0.13, c), (0.30, 0.13, e), (0.45, 0.2, g2), (0.7, 0.13, e), (0.85, 0.7, g2)], rng)
    if name == "loss":
        # A low bell tolls twice.
        church = [(0.5, 0.6, 2.2), (1.0, 1.0, 1.6), (1.19, 0.5, 1.2), (1.5, 0.35, 1.0), (2.0, 0.3, 0.7), (2.74, 0.15, 0.5)]
        out = bell(2.2, 196, church)
        return mix(out, bell(2.2, 196, church), 1.1, 0.8)
    if name == "ricochet":
        # A far shot and the whine of its ball off a rock: one of ours is under fire.
        n = int(0.6 * RATE)
        whine = []
        phase = 0.0
        for i in range(n):
            t = i / RATE
            f = 1100 + 1900 * math.exp(-t / 0.18) + 40 * math.sin(2 * math.pi * 23 * t)
            phase += 2 * math.pi * f / RATE
            level = min(1.0, t / 0.004) * math.exp(-t / 0.16)
            whine.append((math.sin(phase) + 0.25 * math.sin(2 * phase)) * level)
        crack = env_exp(biquad(noise(0.03, rng), "high", 2000), 0.005)
        out = mix(mix(silence(0.7), crack, 0.0, 0.5), whine, 0.012, 0.6)
        return echo(out, [(0.21, 0.22, 1400), (0.47, 0.1, 900)])
    if name == "hammer":
        # A hammer on a nail in a beam, three knocks, the third heavier: a
        # building begun, or up.
        out = silence(0.75)
        for at, gain, tone in [(0.0, 0.7, 1.0), (0.2, 0.75, 1.03), (0.42, 1.0, 0.95)]:
            knock = env_exp(biquad(noise(0.12, rng), "band", 900 * tone, 2.5), 0.025)
            wood = thump(0.15, 260 * tone, 180 * tone, 0.04)
            ring = bell(0.25, 2400 * tone, [(1.0, 0.25, 0.05), (2.3, 0.1, 0.03)])
            mix(out, mix(mix(knock, wood, 0, 0.8), ring, 0, 0.4), at, gain)
        return echo(out, [(0.16, 0.15, 1500)])
    if name == "collapse":
        # A building burnt through: the crackle of the fire, then its beams
        # giving way, a heavy crash of timber and what falls after it.
        out = silence(1.6)
        for _ in range(60):
            at = rng.random() * 1.4
            pop = env_exp(biquad(noise(0.015, rng), "band", rng.uniform(1800, 5000), 2.0), 0.003)
            mix(out, pop, at, rng.uniform(0.1, 0.35))
        rumble = env_exp(biquad(noise(1.6, rng), "low", 500), 0.6, 0.02)
        mix(out, rumble, 0.0, 0.25)
        crash = mix(thump(0.9, 110, 45, 0.22), env_exp(biquad(noise(0.9, rng), "low", lambda t: 1400 * math.exp(-t / 0.1) + 200), 0.18, 0.004), 0, 0.9)
        mix(out, crash, 0.25, 1.0)
        for _ in range(12):
            at = 0.4 + rng.random() * 0.7
            knock = mix(env_exp(biquad(noise(0.08, rng), "band", rng.uniform(500, 1100), 2.5), 0.02), thump(0.1, 220, 150, 0.03), 0, 0.6)
            mix(out, knock, at, rng.uniform(0.15, 0.4))
        return echo(out, [(0.3, 0.2, 600)])
    if name == "till":
        # The till: its drawer's bell, and coins on the counter. An upgrade bought.
        out = bell(0.7, 2093, [(1.0, 1.0, 0.25), (2.4, 0.35, 0.1), (4.1, 0.15, 0.05)])
        out = mix(silence(0.05), out, 0.05)
        for i in range(5):
            at = 0.2 + i * 0.045 + rng.random() * 0.02
            coin = bell(0.12, rng.uniform(3800, 5200), [(1.0, 1.0, 0.03), (1.48, 0.5, 0.02)])
            mix(out, coin, at, 0.35 * (0.8 ** i))
        return out
    if name == "delivered":
        # A crate set down on the boards and a hand bell rung twice: an upgrade come.
        crate = mix(thump(0.2, 180, 110, 0.05), env_exp(biquad(noise(0.1, rng), "band", 700, 2.0), 0.02), 0, 0.7)
        hand = [(1.0, 1.0, 0.18), (2.0, 0.3, 0.1), (2.9, 0.2, 0.06)]
        out = mix(silence(0.8), crate, 0.0, 0.9)
        mix(out, bell(0.45, 1568, hand), 0.16, 0.6)
        mix(out, bell(0.45, 1568, hand), 0.34, 0.5)
        return out
    raise ValueError(name)


def write(name, sound):
    energy = sum(s * s for s in sound) / RATE
    gain = 10 ** ((ENERGY[name] - 10 * math.log10(energy)) / 20)
    sound = [s * gain for s in sound]
    peak = max(abs(s) for s in sound)
    assert peak < 0.98, f"{name} clips at energy {ENERGY[name]}: peak {peak:.2f}"
    # Trim the silence at the end, under -70 dB.
    end = len(sound)
    while end > 1 and abs(sound[end - 1]) < 0.0003:
        end -= 1
    with wave.open(f"assets/sounds/{name}.wav", "wb") as f:
        f.setnchannels(1)
        f.setsampwidth(2)
        f.setframerate(RATE)
        f.writeframes(b"".join(struct.pack("<h", int(round(s * 32767))) for s in sound[:end]))
    print(f"{name:8} {end / RATE:.3f} s  peak {peak:.2f}  energy {ENERGY[name]} dB")


for i, name in enumerate(ENERGY):
    write(name, make(name, random.Random(1000 + i)))
