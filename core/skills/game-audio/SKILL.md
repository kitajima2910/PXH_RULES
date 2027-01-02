---
name: game-audio
description: >-
  Làm âm thanh chân thực cho game web bằng file mp3: tìm bản thu CC0 và loại bản kém, ghép nhiều lớp, chuẩn hóa độ to, vòng lặp liền mạch, tiếng vang, tiếng xe lướt qua, phát đúng lúc trong trình duyệt và điện thoại. Dùng khi game cần nhạc nền, hiệu ứng SFX, tiếng môi trường, hoặc khi âm thanh nghe giả, bị trễ, vỡ, không phát.
---

# Âm thanh cho game (.mp3)

Game phải có tiếng. Tối thiểu bốn nhóm: **nhạc nền**, **môi trường** (gió, chim, mưa), **hành động chính** (đi, nhảy, đánh, trúng, nhặt đồ, thắng, thua), **giao diện** (bấm nút). Mọi file phát trong game là `.mp3`, nằm chung một thư mục, vd. `public/audio/`.

Ngân sách game điện thoại: tiếng tải lần đầu tối đa 3 MB. Nhạc nền phát dạng luồng nên không chặn màn hình tải.

**AI không nghe được.** Script chỉ loại được bản thu hỏng (vỡ, ồn, đục). Hay hay không thì người dùng nghe ở trang nghe thử (mục 4); trước đó ghi rõ "chưa có người nghe duyệt", không tự nhận là hay.

**Tiếng của vật có thật phải là bản thu thật**: xe, thú vật, bước chân, va chạm, nổ, gió, mưa, lửa, nước. Tiếng tự tổng hợp chỉ dành cho giao diện, nhặt đồ, thắng thua. Đã tìm mà chưa có thì được dùng tiếng tổng hợp để tạm, nhưng phải ghi vào `ASSETS_LICENSE.md` một dòng có tên file và chữ "tổng hợp tạm", và nói cho người dùng; engine kiểm dòng này. Mỗi file như vậy còn phải có một dòng trong `TIENG_CAN_TAI.md` (mục 1), engine cũng kiểm.

## 1. Lấy tiếng

Theo thứ tự: tiếng người dùng đưa, tìm CC0, nhờ người dùng tải, cuối cùng mới tự tổng hợp. Tìm bằng tiếng Anh, tả vật và hành động: `footstep grass`, `car pass by`, không tìm một chữ `car`.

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

- **Còn file nào "tổng hợp tạm" thì ghi danh sách này vào `TIENG_CAN_TAI.md`**, mỗi dòng có tên file trong game, link tìm Pixabay kèm từ khóa và nơi lưu; chép các link vào báo cáo cuối.
- Trong lúc chờ, dùng tiếng CC0 hoặc tổng hợp để game chạy được, rồi thay sau. Không tìm cách vượt qua lớp chặn tải của trang.
- Người dùng tải xong thì chuẩn hóa bằng `audio.py` như mọi file khác. `raw-audio/` cho vào `.gitignore`: giấy phép không cho phát tán riêng file gốc.
- Nhạc Pixabay có thể bị YouTube nhận diện bản quyền khi người chơi quay video. Nhắc người dùng tải kèm giấy chứng nhận giấy phép và giữ lại.
- Ghi vào `ASSETS_LICENSE.md`: tên bài, tác giả, link trang, "Pixabay Content License", ngày tải.
- **Mixkit:** giấy phép nhạc được cho là không cho dùng trong game. Đừng gợi ý nhạc Mixkit; tiếng động thì đọc giấy phép riêng của nó trước.

Không dùng: nhạc cắt từ phim, game, YouTube; giấy phép có chữ NC; file không ghi giấy phép. Dán dòng của bản được chọn (cũng nằm trong `nguon.md` cùng thư mục) vào `ASSETS_LICENSE.md`, đổi tên file thành tên trong game.

Tên file không nói được bản thu tốt hay rè, nên **lấy 4-5 bản cho mỗi tiếng rồi đo, chọn bản đứng đầu**:

```bash
node tools/find-sound.mjs sfx "duck quack" .asset-cache/quack     # sfx: dưới 20 giây | loop: từ 8 giây | music: từ 45 giây
blender -b --factory-startup -P tools/audio.py -- rank sfx .asset-cache/quack
```

**Openverse chỉ cho khoảng 10 lượt tìm mỗi ngày trên một mạng** (tải file không tính, từ khóa đã tìm được nhớ lại nên không tốn lượt). Vì vậy:

1. Liệt kê các tiếng cần trước khi tìm, vật quan trọng nhất đi trước; giao diện, thắng, thua thì tổng hợp, không tốn lượt.
2. Từ khóa 2-3 chữ, vd. `duck quack`; dài quá thì không ra kết quả. Mọi bản bị `LOẠI` thì chạy lại cùng từ khóa với số bản lớn hơn (tối đa 20), không tốn lượt.
3. Hết lượt thì script in giờ chờ và link Pixabay cho tiếng đó. Gom các link này thành MỘT danh sách cho người dùng tải, trong lúc chờ dùng bản tổng hợp tạm. Không tìm cách vượt giới hạn.

```js
// file: find-sound.mjs
import fs from 'node:fs';
const [kind, query, dir, count = 5] = process.argv.slice(2);
const fits = { sfx: s => s <= 20, loop: s => s >= 8 && s <= 300, music: s => s >= 45 }[kind];
if (!fits || !dir) throw new Error('Dùng: find-sound.mjs sfx|loop|music "từ khóa" <thư mục> [số bản]');
const load = url => fetch(url, { headers: { 'User-Agent': 'game-asset-fetch/1.0' } });
const HOSTS = ['cdn.freesound.org', 'upload.wikimedia.org'];
const memory = `.asset-cache/tim-kiem/${query.toLowerCase().replace(/[^a-z0-9]+/g, '-')}.json`; // đã tìm rồi thì không tốn lượt
if (!fs.existsSync(memory)) {
  const res = await load('https://api.openverse.org/v1/audio/?' + new URLSearchParams({ q: query, license: 'cc0', page_size: 20 }));
  if (!res.ok) {
    const wait = Math.ceil((res.headers.get('retry-after') ?? 0) / 60);
    console.log(res.status === 429 ? `HẾT LƯỢT TÌM, chờ khoảng ${wait} phút` : `Trang báo lỗi HTTP ${res.status}`);
    console.log(`Nhờ người dùng tải: https://pixabay.com/${kind === 'music' ? 'music' : 'sound-effects'}/search/${encodeURIComponent(query)}/ -> lưu vào ${dir}/`);
    process.exit(2);
  }
  fs.mkdirSync('.asset-cache/tim-kiem', { recursive: true });
  fs.writeFileSync(memory, JSON.stringify((await res.json()).results));
  console.log(`Còn ${res.headers.get('x-ratelimit-available-anon_search') ?? '?'} lượt tìm hôm nay`);
}
const good = JSON.parse(fs.readFileSync(memory, 'utf8')).filter(s => s.license === 'cc0' && HOSTS.includes(new URL(s.url).hostname) && fits((s.duration ?? 0) / 1000));
if (!good.length) console.log('Không có bản CC0 hợp độ dài: đổi từ khóa');
fs.mkdirSync(dir, { recursive: true });
let n = 0;
for (const s of good) {
  if (n >= count) break;
  try {
    const file = `${dir}/${n + 1}.mp3`;
    if (fs.existsSync(file)) { n++; continue; }
    const res = await load(s.url);
    if (!res.ok) throw new Error(`HTTP ${res.status}`);
    const data = Buffer.from(await res.arrayBuffer());
    if (data.length > 30 * 1048576) throw new Error('quá 30 MB');
    fs.writeFileSync(file, data); n++;
    const line = `| ${file} | ${String(s.title).replaceAll('|', '/')} | ${s.creator} | ${s.foreign_landing_url} | CC0 |`;
    fs.appendFileSync(`${dir}/nguon.md`, line + '\n');
    console.log(line);
  } catch (e) { console.log(`bỏ qua ${s.title}: ${e.message}`); }
}
```

## 2. Chuẩn hóa hoặc tổng hợp

Blender có sẵn bộ xuất MP3, không cần cài ffmpeg (đường dẫn `blender` lấy từ `pxh tools`):

```bash
blender -b --factory-startup -P tools/audio.py -- rank  sfx .asset-cache/sword
blender -b --factory-startup -P tools/audio.py -- sfx   .asset-cache/sword/2.mp3 public/audio/sword.mp3 [giây bắt đầu] [số giây]
blender -b --factory-startup -P tools/audio.py -- split .asset-cache/steps/1.mp3 public/audio/step.mp3 4      # một bản thu nhiều bước chân -> step-1 .. step-4
blender -b --factory-startup -P tools/audio.py -- mix   ".asset-cache/thud/1.mp3@0*1,.asset-cache/metal/3.mp3@0.01*0.7,.asset-cache/glass/2.mp3@0.08*0.4" public/audio/crash.mp3
blender -b --factory-startup -P tools/audio.py -- loop  .asset-cache/birds.mp3 public/audio/birds.mp3 5 20
blender -b --factory-startup -P tools/audio.py -- music .asset-cache/song.mp3  public/audio/theme.mp3
blender -b --factory-startup -P tools/audio.py -- sfx   synth:coin,click,win,lose,jump,whoosh public/audio
blender -b --factory-startup -P tools/audio.py -- sfx   synth:hit,explosion,step public/audio    # chỉ để tạm; loop synth:wind,rain,fire cũng vậy
```

**Chưa có Blender:** nói người dùng cài từ https://www.blender.org/download/. Trong lúc chờ, file `.mp3` tải về vẫn dùng thẳng được: chép vào `public/audio/` và tự viết `sounds.json`, vd. `{ "sword": { "file": "sword.mp3", "kind": "sfx" } }`. Khi đó tiếng có thể trễ và to nhỏ không đều; ghi lại để chuẩn hóa sau.

- `sfx`: một kênh, cắt tiếng nền ở đầu (bản thu thường trễ nửa giây nếu không cắt). `loop`: trộn đuôi vào đầu cho liền. `music`: hai kênh, nhỏ dần ở cuối.
- Script ghi thêm vào `sounds.json` cùng thư mục; phần phát đọc file này.
- `rank`: đo từng bản, xếp tốt trước, in lý do `LOẠI` và giây bắt đầu của từng tiếng trong file để cắt.
- `mix`: mỗi lớp là `file@giây bắt đầu*độ to`, độ to tính sau khi đưa các lớp về cùng đỉnh. Bản thu có nhiều tiếng rời thì cắt lấy một tiếng bằng `sfx` vào `.asset-cache/` trước khi ghép.
- **Tiếng lặp nhiều (bước chân, đòn đánh, tiếng kêu) phải có 3-5 bản** tên `step-1`, `step-2`...: `split`, hoặc chạy `sfx` nhiều lần. Game gọi `play('step')`, phần phát tự đổi bản.

**Ghép lớp cho tiếng lớn.** Một bản thu đơn thường nghe mỏng. Lớp trầm cho sức nặng, lớp giữa cho chất liệu, lớp cao và đuôi cho chi tiết:

| Tiếng | Lớp 1 (giây 0) | Lớp 2 | Lớp 3 |
|---|---|---|---|
| Xe đụng | `body thud` *1 | `metal impact` @0.01 *0.7 | `glass debris` @0.08 *0.4 |
| Nổ | `explosion low` *1 | `explosion crack` @0 *0.6 | `debris falling` @0.25 *0.4 |
| Chém trúng | `sword swing` *0.5 | `sword hit flesh` hoặc `metal clang` @0.09 *1 | `cloth movement` @0.12 *0.3 |
| Bước chân | `footstep grass` *1 | `cloth rustle` @0.03 *0.2 | |
| Rơi xuống nước | `water splash big` *1 | `body thud` @0 *0.4 | `water drops` @0.3 *0.3 |
| Tiếng súng | `gunshot close` *1 | `low boom` @0 *0.5 | `gunshot tail outdoor` @0.05 *0.4 |

Xe đang chạy là tiếng lặp (`loop` từ `car engine driving`), phát bằng `attach`; không dùng một tiếng còi thay cho xe.

```python
# file: audio.py
import aud, json, os, sys
import numpy as np
R = 44100
KIND, src, dst, *rest = sys.argv[sys.argv.index("--") + 1:]
REAL = {"hit", "explosion", "step", "wind", "rain", "fire"}  # vật có thật: bản tổng hợp chỉ để tạm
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
def load(path, *rest):
    s = aud.Sound.file(os.path.abspath(path))
    if s.specs[0] != R:
        s = s.resample(R, 2)
    y = np.array(s.data(), dtype=np.float64)
    a = int(R * float(rest[0])) if rest else 0
    return y[a:a + int(R * float(rest[1]))] if len(rest) > 1 else y[a:]

def mono(y):
    return y.mean(axis=1)

def events(y):
    """Các tiếng tách rời trong bản thu: (giây bắt đầu, số giây)."""
    n = R // 100; m = np.abs(mono(y)); m = m[:len(m) // n * n].reshape(-1, n).max(axis=1)
    loud = np.flatnonzero(m > m.max() * 0.1); out = []
    for i in loud:
        if out and i - out[-1][1] <= 15:
            out[-1][1] = i
        else:
            out.append([i, i])
    return [(max(0, a / 100 - 0.02), (b - a) / 100 + 0.15) for a, b in out]

def rank(folder, what):
    rows = []
    for f in sorted(os.listdir(folder)):
        if not f.endswith(".mp3"):
            continue
        try:
            y = load(os.path.join(folder, f)); m = mono(y); peak = np.abs(m).max()
            assert peak > 0
        except Exception:
            rows.append((99, f, "LOẠI: không đọc được hoặc im lặng", "")); continue
        n = R // 50; db = 20 * np.log10(np.sqrt((m[:len(m) // n * n].reshape(-1, n) ** 2).mean(axis=1)) / peak + 1e-6)
        quiet = np.percentile(db, 10) - np.percentile(db, 95)  # tiếng nền so với tiếng chính
        spec = np.abs(np.fft.rfft(m)) ** 2; k = max(1, len(spec) * 250 // (R // 2)); band = np.add.reduceat(spec, np.arange(0, len(spec), k))
        top = 250 * (np.flatnonzero(band > band.max() * 1e-6)[-1] + 1)  # tần số cao nhất còn tiếng
        flat = (np.abs(y) > 0.985 * np.abs(y).max()).mean() if np.abs(y).max() > 0.95 else 0
        bad = [t for t, on in (("nghi vỡ tiếng", flat > 0.002), ("tiếng nền ồn", what == "sfx" and len(m) > R // 2 and quiet > -22), ("đục, thiếu âm cao", top < 5000)) if on]
        parts = events(y) if what == "sfx" else []
        note = f"{len(m) / R:.1f} giây, nền {quiet:.0f} dB, tới {top / 1000:.0f} kHz" + (f", {len(parts)} tiếng ở giây " + " ".join(f"{a:.2f}" for a, _ in parts[:8]) if len(parts) > 1 else "")
        rows.append((len(bad) * 10 + (quiet / 60 if what == "sfx" else 0) - min(top, 16000) / 16000, f, "LOẠI: " + ", ".join(bad) if bad else "được", note))
    for i, (_, f, verdict, note) in enumerate(sorted(rows), 1):
        print(f"HẠNG {i}: {f} | {verdict} | {note}")

def save(y, dst, synth=None):
    kind = "sfx" if KIND in ("split", "mix") else KIND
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
    table[name] = {"file": os.path.basename(dst), "kind": kind, **info, **({"synth": synth} if synth else {})}
    json.dump(table, open(index, "w", encoding="utf8"), indent=2, ensure_ascii=False)
    print(f"ÂM THANH {name}: {len(y) / R:.2f} giây, đỉnh {20 * np.log10(np.abs(y).max()):.1f} dB, {os.path.getsize(dst) / 1024:.0f} KB")

if KIND == "rank":
    rank(dst, src)
elif KIND == "mix":
    layers, made = [], []
    for part in src.split(","):
        path, _, how = part.strip().rpartition("@"); at, _, gain = how.partition("*")
        fake = path.startswith("synth:"); y = SYNTH[path[6:]]() if fake else mono(load(path)); made.append(path[6:] if fake else "")
        y = y[np.argmax(np.abs(y) > np.abs(y).max() * 0.08):]
        layers.append((float(at or 0), y / np.abs(y).max() * float(gain or 1)))
    save(fit(*layers)[:, None], dst, next((m for m in made if m in REAL), made[0]) if all(made) else None)
elif KIND == "split":
    y = load(src); found = events(y); base, ext = os.path.splitext(dst); count = int(rest[0]) if rest else 4
    power = lambda e: np.abs(y[int(R * e[0]):int(R * (e[0] + e[1]))]).max()
    for i, e in enumerate(sorted(sorted(found, key=power, reverse=True)[:count]), 1):
        save(y[int(R * e[0]):int(R * (e[0] + e[1]))], f"{base}-{i}{ext}")
    if len(found) < count:
        print(f"Chỉ tách được {len(found)} tiếng rời, cần {count}: lấy thêm bản thu khác")
elif src.startswith("synth:"):  # nhiều tiếng một lần: synth:coin,click
    for name in src[6:].split(","):
        save(SYNTH[name]()[:, None], os.path.join(dst, name + ".mp3"), name)
        if name in REAL:
            print(f"TẠM: {name} là vật có thật, cần thay bằng bản thu; ghi dòng \"{name}.mp3 | tổng hợp tạm\" vào ASSETS_LICENSE.md")
else:
    save(load(src, *rest), dst)
```

## 3. Phát trong game

```js
// file: audio.js
/** Âm thanh của game. `base` là thư mục chứa sounds.json và các file .mp3. */
export async function createAudio(base = '/audio/') {
  const ctx = new AudioContext(), table = await (await fetch(base + 'sounds.json')).json(), names = Object.keys(table)
  const KEY = 'volume:' + location.pathname, saved = JSON.parse(localStorage.getItem(KEY) ?? '{}') // khóa riêng từng game: game khác cùng địa chỉ từng làm nhạc im hẳn
  const master = ctx.createDynamicsCompressor(), bus = {}, buffers = {}, playing = {}, loops = {}, last = {}
  master.connect(ctx.destination) // nén nhẹ để nhiều tiếng cùng lúc không vỡ
  const echo = ctx.createConvolver(), wet = ctx.createGain(), ducker = ctx.createGain()
  wet.gain.value = 0
  echo.connect(wet).connect(master)
  ducker.connect(master)
  for (const [k, v] of Object.entries({ music: 0.8, sfx: 0.9, loop: 0.6 })) {
    bus[k] = ctx.createGain()
    bus[k].gain.value = saved[k] ?? v
    bus[k].connect(k === 'music' ? ducker : master)
  }
  bus.sfx.connect(echo)
  const clamp = (v, a, b) => Math.max(a, Math.min(b, v))
  const muffled = (blocked) => 20000 * 0.03 ** clamp(blocked, 0, 1) // bị tường che: mất âm cao
  /** 'step' -> 'step-1', 'step-2'..., không phát lại đúng bản vừa rồi. */
  const pick = (name) => {
    const all = names.filter((n) => n === name || (n.startsWith(name + '-') && /^\d+$/.test(n.slice(name.length + 1))))
    const rest = all.length > 1 ? all.filter((n) => n !== last[name]) : all
    if (!rest.length) throw Error('không có tiếng ' + name)
    return (last[name] = rest[Math.floor(Math.random() * rest.length)])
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
    /** Độ vang của nơi đang đứng: 'ngoai-troi' | 'phong' | 'ham' | 'hang'. Đổi khi nhân vật đổi chỗ. */
    setSpace(kind) {
      const [sec, amount] = { 'ngoai-troi': [0.4, 0.05], phong: [0.5, 0.18], ham: [1.3, 0.35], hang: [2.4, 0.45] }[kind]
      const ir = ctx.createBuffer(2, ctx.sampleRate * sec, ctx.sampleRate)
      for (const c of [0, 1]) {
        const d = ir.getChannelData(c)
        for (let i = 0, y = 0; i < d.length; i++) {
          const t = i / d.length
          y += (Math.random() * 2 - 1 - y) * (1 - 0.8 * t) // âm cao tắt trước, như phòng thật
          d[i] = y * (1 - t) ** 3
        }
      }
      echo.buffer = ir
      wet.gain.setTargetAtTime(amount, ctx.currentTime, 0.2)
    },
    /** Tiếng ngắn. `x` -1..1 là trái phải, `volume` giảm theo khoảng cách, `blocked` 0..1 là bị vật chắn che,
     *  `duck`: hạ nhạc nền trong lúc phát, cho tiếng quan trọng và lời thoại. */
    play(name, { volume = 1, x = 0, vary = 0.08, blocked = 0, duck = false } = {}) {
      if (ctx.state !== 'running' || (playing[name] ?? 0) >= 4) return // tối đa 4 tiếng giống nhau cùng lúc
      const src = ctx.createBufferSource(), gain = ctx.createGain(), pan = ctx.createStereoPanner(), low = ctx.createBiquadFilter()
      src.buffer = buffers[pick(name)]
      low.frequency.value = muffled(blocked)
      src.playbackRate.value = 1 + (Math.random() * 2 - 1) * vary // lệch cao độ chút để lặp không chán
      gain.gain.value = volume
      pan.pan.value = clamp(x, -1, 1)
      src.connect(low).connect(gain).connect(pan).connect(bus.sfx)
      if (duck) {
        const g = ducker.gain, now = ctx.currentTime
        g.cancelScheduledValues(now)
        g.setTargetAtTime(0.35, now, 0.04)
        g.setTargetAtTime(1, now + src.buffer.duration, 0.4)
      }
      playing[name] = (playing[name] ?? 0) + 1
      src.onended = () => { playing[name]--; pan.disconnect() }
      src.start()
    },
    /** Tiếng lặp gắn vào vật đang chạy (xe, máy bay). Gọi `update` mỗi khung hình; `approach` là tốc độ lại gần
     *  người nghe, m/s, âm khi đi xa: tiếng cao lên rồi trầm xuống lúc xe lướt qua. */
    attach(name) {
      const file = pick(name), src = ctx.createBufferSource(), gain = ctx.createGain(), pan = ctx.createStereoPanner(), low = ctx.createBiquadFilter()
      const pitch = 1 + (Math.random() - 0.5) * 0.16 // hai xe cùng loại không kêu y hệt nhau
      src.buffer = buffers[file]
      Object.assign(src, { loop: true, loopStart: 0.25, loopEnd: 0.25 + table[file].loop })
      gain.gain.value = 0
      src.connect(low).connect(gain).connect(pan).connect(bus.sfx)
      src.start(0, 0.25 + Math.random() * table[file].loop)
      const to = (p, v) => p.setTargetAtTime(v, ctx.currentTime, 0.05)
      return {
        update({ distance, x = 0, approach = 0, blocked = 0, range = 30, volume = 1 }) {
          to(gain.gain, volume * clamp(1 - distance / range, 0, 1) ** 2)
          to(pan.pan, clamp(x, -1, 1))
          to(src.playbackRate, pitch * 343 / (343 - clamp(approach, -100, 100)))
          to(low.frequency, muffled(blocked))
        },
        stop() { to(gain.gain, 0); src.stop(ctx.currentTime + 0.3); src.onended = () => pan.disconnect() },
      }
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
      localStorage.setItem(KEY, JSON.stringify(saved))
    },
  }
}
```

```js
const audio = await createAudio('/audio/')
audio.music('theme'); audio.ambience('birds', 0.7)
audio.play('step', { volume: 0.4 })
audio.play('hit', { x: (enemy.x - player.x) / 10, volume: Math.max(0, 1 - distance / 25), blocked: wallBetween ? 1 : 0 })
audio.play('win', { duck: true }); audio.setSpace('ham')
// Xe: tối đa 4-6 xe gần nhất có tiếng, xe xa thì stop()
const engine = audio.attach('car')
engine.update({ distance, x: (car.x - player.x) / 10, approach: (lastDistance - distance) / dt }) // mỗi khung hình
```

- Phát từ **sự kiện của luật chơi** ("đòn trúng", "chân chạm đất"), không từ hẹn giờ. Lệch quá 50 ms là thấy sai.
- Bước chân theo quãng đường đi, khoảng 0,7 m một tiếng, không theo số khung hình.
- Cài đặt có ba thanh âm lượng riêng: nhạc, hiệu ứng, môi trường. Tiếng quan trọng phải có dấu hiệu hình đi kèm.
- Luật chơi không import file này: core phát sự kiện, lớp ngoài nghe rồi gọi `play`.

- Mỗi nhóm một mức: tiếng của người chơi và cảnh báo to nhất, vật ở xa và môi trường nhỏ hơn. Mọi thứ to như nhau thì không nghe ra gì.

## 4. Người dùng nghe duyệt

```bash
pxh engine shot nghe-thu
```

Lệnh tạo trang `.pxh/nghe-thu.html` có mọi file mp3 trong game (check `game_audio` đạt cũng tự tạo). Nhờ người dùng mở trang, bấm nghe, chọn "Được" hoặc "Đổi" rồi dán kết quả lại. Tiếng bị "Đổi": lấy bản đứng sau trong `rank`, hoặc đổi từ khóa theo ghi chú của họ, rồi tạo lại trang. Sửa tối đa 3 vòng, còn chưa ưng thì đưa link Pixabay cho họ tự chọn.

## 5. Nghiệm thu

1. Mọi hành động chính đều gọi đúng một tiếng; không 404, console sạch.
2. Chưa bấm gì thì không lỗi; bấm lần đầu là có tiếng; đổi tab thì im, quay lại thì tiếp.
3. Tổng dung lượng mp3 trong ngân sách; mỗi file ngoài đều có dòng giấy phép.
4. Vật có thật đều dùng bản thu, tiếng tổng hợp tạm đã ghi rõ; tiếng lặp nhiều có từ 3 bản.
5. Người dùng đã nghe duyệt trên loa và tai nghe. iPhone gạt im lặng có thể tắt tiếng web: nhắc trong phần cài đặt.
