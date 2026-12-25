---
name: game-audio
description: >-
  Làm âm thanh cho game web bằng file mp3: tìm tiếng CC0 miễn phí, tự tổng hợp hiệu ứng, chuẩn hóa độ to, vòng lặp liền mạch, phát đúng lúc trong trình duyệt và điện thoại. Dùng khi game cần nhạc nền, tiếng động, tiếng môi trường, hoặc khi âm thanh bị trễ, vỡ, không phát.
---

# Âm thanh cho game (.mp3)

Game phải có tiếng. Tối thiểu bốn nhóm: **nhạc nền**, **môi trường** (gió, chim, mưa), **hành động chính** (đi, nhảy, đánh, trúng, nhặt đồ, thắng, thua), **giao diện** (bấm nút). Mọi file phát trong game là `.mp3`, nằm chung một thư mục, vd. `public/audio/`.

Ngân sách game điện thoại: tiếng tải lần đầu tối đa 3 MB. Nhạc nền phát dạng luồng nên không chặn màn hình tải.

**AI không nghe được.** Script chỉ đo được độ dài, đỉnh và độ to. Phải nhờ người dùng nghe thử và ghi rõ "chưa có người nghe duyệt"; không tự nhận là hay.

## 1. Lấy tiếng

Theo thứ tự: tiếng người dùng đưa, tìm CC0, tự tổng hợp.

| Nguồn | Giấy phép | Cách lấy |
|---|---|---|
| [Openverse](https://openverse.org/audio/) (gom Freesound, Wikimedia) | Script chỉ nhận CC0 | AI tự tải bằng `find-sound.mjs` |
| [Pixabay](https://pixabay.com/sound-effects/) ([nhạc](https://pixabay.com/music/)) | [Pixabay Content License](https://pixabay.com/service/license-summary/): dùng thương mại, không cần ghi tên; không phát tán riêng file gốc | Nhờ người dùng tải: trang chặn tải tự động |
| [Kenney](https://kenney.nl/assets/category:Audio) | CC0 | Nhờ người dùng tải |
| [OpenGameArt](https://opengameart.org/) | Xem từng mục | Nhờ người dùng tải; trang này chặn bot AI |
| Tự tổng hợp | Của project | `audio.py`, mục 2 |

**Khi cần tiếng từ Pixabay hoặc trang phải tải tay**, đưa người dùng một danh sách làm được ngay rồi chờ:

```text
1. Nhạc nền rừng, êm, 1-2 phút: https://pixabay.com/music/search/calm%20forest/   -> lưu thành raw-audio/theme.mp3
2. Tiếng kiếm chém trúng:       https://pixabay.com/sound-effects/search/sword%20hit/ -> lưu thành raw-audio/sword.mp3
```

- Trong lúc chờ, dùng tiếng CC0 hoặc tổng hợp để game chạy được, rồi thay sau. Không tìm cách vượt qua lớp chặn tải của trang.
- Người dùng tải xong thì chuẩn hóa bằng `audio.py` như mọi file khác. `raw-audio/` cho vào `.gitignore`: giấy phép không cho phát tán riêng file gốc.
- Nhạc Pixabay có thể bị YouTube nhận diện bản quyền khi người chơi quay video. Nhắc người dùng tải kèm giấy chứng nhận giấy phép và giữ lại.
- Ghi vào `ASSETS_LICENSE.md`: tên bài, tác giả, link trang, "Pixabay Content License", ngày tải.
- **Mixkit:** giấy phép nhạc được cho là không cho dùng trong game. Đừng gợi ý nhạc Mixkit; tiếng động thì đọc giấy phép riêng của nó trước.

Không dùng: nhạc cắt từ phim, game, YouTube; giấy phép có chữ NC; file không ghi giấy phép. Dán dòng mà `--get` in ra vào `ASSETS_LICENSE.md`.

```bash
node tools/find-sound.mjs "sword hit"
node tools/find-sound.mjs --get <id> .asset-cache/sword.mp3
```

```js
// file: find-sound.mjs
import fs from 'node:fs';
const [a, id, out] = process.argv.slice(2), UA = { 'User-Agent': 'game-asset-fetch/1.0' };
const load = async url => {
  const res = await fetch(url, { headers: UA });
  if (!res.ok) throw new Error(`HTTP ${res.status} (429 = gọi quá nhiều, đợi rồi thử lại)`);
  return res;
};
const API = 'https://api.openverse.org/v1/audio/', HOSTS = ['cdn.freesound.org', 'upload.wikimedia.org'];
const usable = s => s.license === 'cc0' && HOSTS.includes(new URL(s.url).hostname);
if (a !== '--get') {
  const { results } = await (await load(API + '?' + new URLSearchParams({ q: a, license: 'cc0', page_size: 20 }))).json();
  for (const s of results.filter(usable)) console.log(`${s.id} | ${s.title} | ${((s.duration ?? 0) / 1000).toFixed(1)} giây | ${s.creator} | ${s.foreign_landing_url}`);
} else {
  const s = await (await load(API + id + '/')).json();
  if (!usable(s)) throw new Error('KHÔNG TẢI: không phải CC0 hoặc nguồn lạ');
  const data = Buffer.from(await (await load(s.url)).arrayBuffer());
  if (data.length > 30 * 1048576) throw new Error('KHÔNG LƯU: quá 30 MB');
  fs.writeFileSync(out, data);
  console.log(`| ${out} | ${s.title} | ${s.creator} | ${s.foreign_landing_url} | CC0 |`);
}
```

## 2. Chuẩn hóa hoặc tổng hợp

Blender có sẵn bộ xuất MP3, không cần cài ffmpeg (đường dẫn `blender` lấy từ `pxh tools`):

```bash
blender -b --factory-startup -P tools/audio.py -- sfx   .asset-cache/sword.mp3 public/audio/sword.mp3 [giây bắt đầu] [số giây]
blender -b --factory-startup -P tools/audio.py -- loop  .asset-cache/birds.mp3 public/audio/birds.mp3 5 20
blender -b --factory-startup -P tools/audio.py -- music .asset-cache/song.mp3  public/audio/theme.mp3
blender -b --factory-startup -P tools/audio.py -- sfx   synth:whoosh,hit,explosion,step,jump,coin,click,win,lose public/audio
blender -b --factory-startup -P tools/audio.py -- loop  synth:wind,rain,fire public/audio
```

**Chưa có Blender:** nói người dùng cài từ https://www.blender.org/download/. Trong lúc chờ, file `.mp3` tải về vẫn dùng thẳng được: chép vào `public/audio/` và tự viết `sounds.json`, vd. `{ "sword": { "file": "sword.mp3", "kind": "sfx" } }`. Khi đó tiếng có thể trễ và to nhỏ không đều; ghi lại để chuẩn hóa sau.

- `sfx`: một kênh, cắt tiếng nền ở đầu (bản thu thường trễ nửa giây nếu không cắt). `loop`: trộn đuôi vào đầu cho liền. `music`: hai kênh, nhỏ dần ở cuối.
- Script ghi thêm vào `sounds.json` cùng thư mục; phần phát đọc file này.
- Tiếng tổng hợp hợp với game cách điệu và để thử nhanh. Tiếng kiếm, bước chân, thú vật nên dùng bản thu thật.
- Tiếng lặp nhiều (bước chân, đòn đánh): làm 2-3 bản, đổi seed ở tham số cuối.

```python
# file: audio.py
import aud, json, os, sys
import numpy as np
R = 44100
kind, src, dst, *rest = sys.argv[sys.argv.index("--") + 1:]
rng = np.random.default_rng(int(rest[0]) if rest and src.startswith("synth:") else 7)  # synth: tham số cuối là seed
t = lambda sec: np.arange(int(R * sec)) / R

def noise(sec, low, high, slope=0.0):
    """Nhiễu trong dải tần low..high; slope > 0 thì trầm hơn."""
    n = int(R * sec); f = np.fft.rfftfreq(n, 1 / R)
    gain = 1 / (1 + (low / np.maximum(f, 1)) ** 4) / (1 + (f / high) ** 4) / np.maximum(f, 20) ** slope
    y = np.fft.irfft(np.fft.rfft(rng.standard_normal(n)) * gain, n)
    return y / np.abs(y).max()

def tone(sec, start, end, harmonics=(1,)):
    x = t(sec); phase = 2 * np.pi * np.cumsum(end + (start - end) * np.exp(-x * 5 / sec)) / R
    return sum(np.sin(phase * (i + 1)) * h for i, h in enumerate(harmonics))

def fit(*parts):
    y = np.zeros(max(int(R * at) + len(p) for at, p in parts))
    for at, p in parts:
        y[int(R * at):int(R * at) + len(p)] += p
    return y

def swell(sec, count, depth):
    """Lên xuống chậm, lặp khớp ở hai đầu."""
    return 1 - depth + depth * sum(np.sin(2 * np.pi * k * t(sec) / sec + rng.uniform(0, 6.28)) for k in range(1, count + 1)) / count

def drops(sec, rate, low, high, life):
    y = np.zeros(int(R * sec)); grain = noise(0.05, low, high) * np.exp(-t(0.05) / life)
    for i in rng.integers(0, len(y) - len(grain), int(rate * sec)):
        y[i:i + len(grain)] += grain * rng.uniform(0.1, 1) ** 2
    return y / np.abs(y).max()

SYNTH = {
    "whoosh": lambda: noise(0.32, 500, 3200) * np.sin(np.pi * np.linspace(0, 1, int(R * 0.32)) ** 0.7) ** 2,
    "hit": lambda: tone(0.25, 190, 55) * np.exp(-t(0.25) * 22) + 0.6 * noise(0.25, 300, 5000) * np.exp(-t(0.25) * 60),
    "explosion": lambda: noise(1.6, 25, 900, 0.5) * np.exp(-t(1.6) * 3) + 0.8 * tone(1.6, 110, 28) * np.exp(-t(1.6) * 4),
    "step": lambda: fit((0, noise(0.09, 90, 900, 0.3) * np.exp(-t(0.09) * 45)), (0.03, 0.35 * noise(0.12, 1500, 7000) * np.exp(-t(0.12) * 35))),
    "jump": lambda: tone(0.2, 240, 520, (1, 0.3)) * np.sin(np.pi * np.linspace(0, 1, int(R * 0.2)) ** 0.5),
    "coin": lambda: fit((0, tone(0.09, 988, 988, (1, 0.4, 0.2)) * np.exp(-t(0.09) * 12)), (0.08, tone(0.5, 1319, 1319, (1, 0.4, 0.2)) * np.exp(-t(0.5) * 9))),
    "click": lambda: tone(0.05, 1400, 900, (1, 0.3)) * np.exp(-t(0.05) * 110),
    "win": lambda: fit(*[(i * 0.12, tone(0.9, f, f, (1, 0.35, 0.15)) * np.exp(-t(0.9) * 5)) for i, f in enumerate((523, 659, 784, 1047))]),
    "lose": lambda: fit(*[(i * 0.2, tone(0.9, f, f * 0.97, (1, 0.35, 0.15)) * np.exp(-t(0.9) * 4)) for i, f in enumerate((392, 330, 262))]),
    "wind": lambda: noise(12, 60, 700, 0.6) * swell(12, 4, 0.5),
    "rain": lambda: 0.5 * noise(8, 700, 9000) * swell(8, 3, 0.15) + 0.6 * drops(8, 260, 1500, 8000, 0.004),
    "fire": lambda: 0.5 * noise(8, 50, 500, 0.6) * swell(8, 5, 0.4) + drops(8, 14, 600, 6000, 0.006),
}
def load(path):
    s = aud.Sound.file(os.path.abspath(path))
    if s.specs[0] != R:
        s = s.resample(R, 2)
    y = np.array(s.data(), dtype=np.float64)
    a = int(R * float(rest[0])) if rest else 0
    return y[a:a + int(R * float(rest[1]))] if len(rest) > 1 else y[a:]

def save(y, dst):
    if kind != "music" or y.shape[1] > 2:
        y = y.mean(axis=1, keepdims=True)
    if kind != "loop":  # bỏ khoảng lặng ở hai đầu, để tiếng phát ra đúng lúc
        level = np.abs(y).max(axis=1); top = level.max()
        start = np.argmax(level > top * (0.08 if kind == "sfx" else 0.006))  # bản thu hay có tiếng nền trước tiếng chính
        y = y[max(0, start - R // 250):np.flatnonzero(level > top * 0.006)[-1] + 1].copy()
        n = min(len(y) // 4, int(R * (1.5 if kind == "music" else 0.012)))
        y[-n:] *= np.linspace(1, 0, n)[:, None]
    info = {}
    if kind == "loop":  # trộn đuôi vào đầu cho liền; chép dư 0,25 giây mỗi bên vì MP3 chèn khoảng trống ở hai đầu file
        n = min(len(y) // 4, R); fade = np.sqrt(np.linspace(0, 1, n))[:, None]
        y = y.copy(); y[:n] = y[:n] * fade + y[-n:] * fade[::-1]; y = y[:-n]
        info["loop"] = len(y) / R; pad = R // 4
        y = np.vstack([y[-pad:], y, y[:pad]])
    peak = 0.84 / np.abs(y).max()  # tiếng ngắn: theo đỉnh; nhạc và môi trường: theo độ to trung bình
    y *= peak if kind == "sfx" else min(peak, 10 ** ((-26 if kind == "loop" else -18) / 20) / np.sqrt((y ** 2).mean()))
    os.makedirs(os.path.dirname(os.path.abspath(dst)), exist_ok=True)
    channels = y.shape[1]
    aud.Sound.buffer(y.astype(np.float32), R).write(os.path.abspath(dst), R, channels, aud.FORMAT_S16, aud.CONTAINER_MP3, aud.CODEC_MP3, 128000 if channels == 2 else 96000, 4096)
    index = os.path.join(os.path.dirname(os.path.abspath(dst)), "sounds.json")
    table = json.load(open(index, encoding="utf8")) if os.path.exists(index) else {}
    name = os.path.splitext(os.path.basename(dst))[0]
    table[name] = {"file": os.path.basename(dst), "kind": kind, **info}
    json.dump(table, open(index, "w", encoding="utf8"), indent=2, ensure_ascii=False)
    print(f"ÂM THANH {name}: {len(y) / R:.2f} giây, đỉnh {20 * np.log10(np.abs(y).max()):.1f} dB, {os.path.getsize(dst) / 1024:.0f} KB")

if src.startswith("synth:"):  # nhiều tiếng một lần: synth:hit,coin,step
    for name in src[6:].split(","):
        save(SYNTH[name]()[:, None], os.path.join(dst, name + ".mp3"))
else:
    save(load(src), dst)
```

## 3. Phát trong game

```js
// file: audio.js
/** Âm thanh của game. `base` là thư mục chứa sounds.json và các file .mp3. */
export async function createAudio(base = '/audio/') {
  const ctx = new AudioContext(), table = await (await fetch(base + 'sounds.json')).json()
  const saved = JSON.parse(localStorage.getItem('volume') ?? '{}')
  const master = ctx.createDynamicsCompressor(), bus = {}, buffers = {}, playing = {}, loops = {}
  master.connect(ctx.destination) // nén nhẹ để nhiều tiếng cùng lúc không vỡ
  for (const [k, v] of Object.entries({ music: 0.5, sfx: 0.9, loop: 0.6 })) {
    bus[k] = ctx.createGain()
    bus[k].gain.value = saved[k] ?? v
    bus[k].connect(master)
  }
  await Promise.all(Object.entries(table).filter(([, s]) => s.kind !== 'music').map(async ([name, s]) => {
    buffers[name] = await ctx.decodeAudioData(await (await fetch(base + s.file)).arrayBuffer())
  }))
  // Trình duyệt chỉ cho phát sau thao tác đầu tiên của người chơi.
  const unlock = () => { if (!document.hidden) ctx.resume(); song?.play().catch(() => {}) }
  for (const e of ['pointerdown', 'keydown', 'touchend']) addEventListener(e, unlock)
  document.addEventListener('visibilitychange', () => { if (document.hidden) { ctx.suspend(); song?.pause() } else unlock() })
  let song = null
  return {
    ctx,
    /** Tiếng ngắn. `x` -1..1 là trái phải, `volume` giảm theo khoảng cách. */
    play(name, { volume = 1, x = 0, vary = 0.08 } = {}) {
      if (ctx.state !== 'running' || (playing[name] ?? 0) >= 4) return // tối đa 4 tiếng giống nhau cùng lúc
      const src = ctx.createBufferSource(), gain = ctx.createGain(), pan = ctx.createStereoPanner()
      src.buffer = buffers[name]
      src.playbackRate.value = 1 + (Math.random() * 2 - 1) * vary // lệch cao độ chút để lặp không chán
      gain.gain.value = volume
      pan.pan.value = Math.max(-1, Math.min(1, x))
      src.connect(gain).connect(pan).connect(bus.sfx)
      playing[name] = (playing[name] ?? 0) + 1
      src.onended = () => { playing[name]--; pan.disconnect() }
      src.start()
    },
    /** Tiếng môi trường lặp liền mạch; gọi lại với volume 0 để tắt dần. */
    ambience(name, volume = 1) {
      if (!loops[name]) {
        const src = ctx.createBufferSource(), gain = ctx.createGain()
        src.buffer = buffers[name]
        Object.assign(src, { loop: true, loopStart: 0.25, loopEnd: 0.25 + table[name].loop })
        gain.gain.value = 0
        src.connect(gain).connect(bus.loop)
        src.start(0, 0.25)
        loops[name] = gain
      }
      loops[name].gain.setTargetAtTime(volume, ctx.currentTime, 0.6)
    },
    /** Nhạc nền phát dạng luồng, không giải nén cả bài vào bộ nhớ. */
    music(name) {
      song?.pause()
      song = new Audio(base + table[name].file)
      song.loop = true
      ctx.createMediaElementSource(song).connect(bus.music)
      if (ctx.state === 'running') song.play().catch(() => {})
    },
    /** kind: 'music' | 'sfx' | 'loop'. Nhớ cho lần chơi sau. */
    setVolume(kind, value) {
      bus[kind].gain.setTargetAtTime(value, ctx.currentTime, 0.05)
      saved[kind] = value
      localStorage.setItem('volume', JSON.stringify(saved))
    },
  }
}
```

```js
const audio = await createAudio('/audio/')
audio.music('theme'); audio.ambience('birds', 0.7)
audio.play('step', { volume: 0.4 })
audio.play('hit', { x: (enemy.x - player.x) / 10, volume: Math.max(0, 1 - distance / 25) })
```

- Phát từ **sự kiện của luật chơi** ("đòn trúng", "chân chạm đất"), không từ hẹn giờ. Lệch quá 50 ms là thấy sai.
- Bước chân theo quãng đường đi, khoảng 0,7 m một tiếng, không theo số khung hình.
- Cài đặt có ba thanh âm lượng riêng: nhạc, hiệu ứng, môi trường. Tiếng quan trọng phải có dấu hiệu hình đi kèm.
- Luật chơi không import file này: core phát sự kiện, lớp ngoài nghe rồi gọi `play`.

## 4. Nghiệm thu

1. Mọi hành động chính đều gọi đúng một tiếng; không 404, console sạch.
2. Chưa bấm gì thì không lỗi; bấm lần đầu là có tiếng; đổi tab thì im, quay lại thì tiếp.
3. Tổng dung lượng mp3 trong ngân sách; mỗi file ngoài đều có dòng giấy phép.
4. Người dùng đã nghe thử trên loa và tai nghe. iPhone gạt im lặng có thể tắt tiếng web: nhắc trong phần cài đặt.
