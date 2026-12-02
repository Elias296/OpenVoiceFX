"""Render original public-release audition material and soundboard samples."""
import math
from pathlib import Path
import random
import struct
import wave

RATE = 24000
repo = Path(__file__).resolve().parents[1]
folder = repo / "presets/soundboards"
folder.mkdir(parents=True, exist_ok=True)
random.seed(148)

def wav(name, audio):
    with wave.open(str(folder / (name + ".wav")), "wb") as file:
        file.setparams((1, 2, RATE, 0, "NONE", "not compressed"))
        file.writeframes(b"".join(struct.pack("<h", int(max(-0.94, min(0.94, x)) * 32767)) for x in audio))

def render(name, duration, get):
    wav(name, [get(i / RATE) for i in range(round(duration * RATE))])

def tone(hz, t):
    return math.sin(math.tau * hz * t)

def decay(t, speed, attack=0.006):
    return min(1, max(0, t / attack)) * math.exp(-t * speed)

render("signal-ping", 0.72, lambda t: 0.43 * (tone(720,t) + 0.52*tone(1078,t)) * decay(t,7))
render("arcade-up", 0.81, lambda t: 0.29 * sum((tone(440*2**(n/12), t-i*0.105) + 0.24*tone(880*2**(n/12),t-i*0.105))*decay(t-i*0.105,13) for i,n in enumerate([0,5,9,12]) if t>=i*0.105))
render("deep-impact", 1.17, lambda t: (0.53*tone(51,t) + 0.14*tone(83,t) + random.uniform(-0.1,0.1)*math.exp(-21*t))*decay(t,5))
render("laser-sweep", 0.69, lambda t: 0.41 * tone(1040/(1+5*t),t) * decay(t,6) * (0.87+0.13*tone(43,t)))
render("soft-chime", 1.66, lambda t: 0.22 * sum(tone(f,t)*decay(t,4+j*0.5) for j,f in enumerate([523.25,659.25,783.99])))
render("airlock", 0.91, lambda t: (0.19*tone(72,t)+0.26*random.uniform(-1,1)*math.exp(-4*t))*decay(t,4,0.045))

# A deliberately synthetic voice-like sequence. All excitation and resonances
# are calculated from fundamental frequencies and vowels authored here.
phonemes = [
    (0.27, 128, (490, 870, 2460), 0.02), (0.16, 113, (340, 930, 2200), 0.1),
    (0.08, 102, (380, 1060, 2650), 0.23), (0.29, 151, (710, 1190, 2300), 0.02),
    (0.18, 139, (360, 2210, 3080), 0.08), (0.12, 118, (390, 2950, 3340), 0.7),
    (0.13, 110, (470, 1800, 2610), 0.01), (0.24, 164, (550, 1850, 2550), 0.03),
    (0.12, 107, (390, 2870, 3490), 0.68),
]
phrase = [0.] * (RATE // 20)
for duration, f0, formants, breath in phonemes:
    count = round(duration * RATE)
    for i in range(count):
        t = i / RATE
        vibrato = 0.064 * math.sin(math.tau * 3 * t)
        phase = math.tau * (f0 * t + vibrato)
        body = 0.
        for n in range(1, 26):
            hz = f0 * n
            weight = 0.16 + sum(math.exp(-0.5*((hz-formant)/band)**2) for formant,band in zip(formants,[130,210,270]))
            body += math.sin(phase*n) * weight / n**0.72
        envelope = min(1., t / 0.016, (duration-t)/0.027)
        phrase.append((body * (1.-breath) + breath * random.uniform(-0.4,0.4)) * 0.31 * envelope)
phrase.extend([0.] * (RATE//8))
wav("voice-preview", phrase)

# Data-only starter board with a UTF-8 manifest and little-endian PCM.
import json
items = []
frames = []
for item in json.loads((folder / 'starter.json').read_text(encoding='utf-8')):
    with wave.open(str(folder / (item['id'] + '.wav')), 'rb') as file:
        count, rate = file.getnframes(), file.getframerate()
        audio = file.readframes(count)
    duration = (count*1000 + rate-1) // rate
    sound = dict(**item, license='MIT', durationMs=duration, volume=0.72, startMs=0,
                 endMs=duration, fadeInMs=0, fadeOutMs=0, looped=False, favorite=False,
                 local=True, cable=True, hotkey=None)
    items.append(dict(sound=sound, rate=rate, frames=count))
    frames.append(audio)
encoded = json.dumps(items, ensure_ascii=False, separators=(',', ':')).encode('utf-8')
(folder / 'starter.ovfxboard').write_bytes(b'OVFXB001' + struct.pack('<I', len(encoded)) + encoded + b''.join(frames))
