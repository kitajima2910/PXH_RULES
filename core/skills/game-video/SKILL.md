---
name: game-video
description: >-
  Dựng video giới thiệu (trailer) từ chính game web: vẽ từng khung hình nên luôn mượt dù máy yếu, có chữ, nhạc và tiếng động khớp hình, xuất MP4 ngang và dọc bằng Blender. Dùng khi cần trailer, video quảng cáo, video cho Facebook, TikTok, YouTube hoặc trang cửa hàng.
---

# Video giới thiệu từ game thật

Không quay màn hình: máy yếu thì video giật. Cho game chạy theo **thời gian của phim**, vẽ xong khung này mới sang khung sau, rồi Blender ghép với tiếng. Cần Blender (`pxh tools`), `vite` và `playwright-core`; thiếu Blender thì nói người dùng cài từ https://www.blender.org/download/.

Chỉ quay cảnh có thật trong game. Tiếng và nhạc phải có giấy phép cho dùng trong video; nhạc có thể bị nhận diện bản quyền khi đăng, xem `game-audio`.

## 1. Kịch bản trước

30–40 giây, mỗi cảnh một ý, ghi vào một file dữ liệu để sửa không đụng mã:

| Đoạn | Nội dung |
|---|---|
| 0–2 giây | Khoảnh khắc đẹp hoặc lạ nhất; **không** mở bằng logo |
| Thân, 4–6 cảnh | Mỗi cảnh một cơ chế hoặc một vùng, một câu dưới 8 từ |
| Cao trào | Khớp đoạn mạnh nhất của nhạc |
| 5–7 giây cuối | Tên game, một dòng mô tả, giá, địa chỉ |

- **Điểm cắt rơi vào đầu ô nhịp**: nhạc 100 nhịp/phút, 4 nhịp một ô thì mỗi ô 2,4 giây, cảnh dài 4,8 hoặc 7,2 giây.
- Bản ngang 1920×1080 và bản dọc 1080×1920 là **hai góc máy khác nhau**, không cắt từ một bản. Chữ bản dọc tránh 15% trên và 20% dưới, nơi ứng dụng đè nút.
- Máy quay đi một đường cong êm, chậm; mỗi cảnh một chuyển động.
- Người xem thường tắt tiếng: tắt tiếng vẫn phải hiểu.

### Giọng đọc (không bắt buộc)

- Giọng máy chạy ngay trên máy, không gửi lời ra ngoài: [VieNeu-TTS](https://huggingface.co/pnnbao-ump/VieNeu-TTS-v3-Turbo) đọc tiếng Việt nhiều vùng (kiểm lại giấy phép của đúng phiên bản trước khi dùng trong quảng cáo; tải khoảng 1,4 GB nên hỏi người dùng trước). Không bắt chước giọng người thật.
- Mỗi câu thu ba lần rồi lấy bản có độ dài ở giữa: bản hỏng thường dài hoặc ngắn hẳn. Cắt khoảng lặng, đưa mọi câu về cùng độ to.
- Câu dài hơn cảnh thì **viết ngắn lại**, không đọc nhanh lên. Nhạc và tiếng game tự nhỏ đi khi có người đọc.
- Người dùng nghe thử vài giọng rồi chọn. Nơi đăng có nhãn nội dung AI thì nhắc họ bật.
- Lời đọc chỉ nói điều có thật trong cảnh: test so lời với sự kiện của trận (chộp cờ, ghi điểm).

## 2. Trang dựng phim

`tools/video/index.html` nạp game thật và đặt `window.film`. Tool chỉ cần đúng các tên này:

```js
// file: film-example.js
import { createGame } from '../../src/game.js' // phần vẽ và luật của game, không phải màn hình menu

let seed = 7
Math.random = () => { seed = (seed + 0x6d2b79f5) >>> 0; let t = Math.imul(seed ^ (seed >>> 15), seed | 1); t ^= t + Math.imul(t ^ (t >>> 7), t | 61); return ((t ^ (t >>> 14)) >>> 0) / 4294967296 } // lần nào dựng cũng ra cùng một phim
const tall = new URLSearchParams(location.search).get('size') === 'doc', [W, H] = tall ? [1080, 1920] : [1920, 1080], fps = 60, sounds = []
const out = Object.assign(document.createElement('canvas'), { width: W, height: H }), c = out.getContext('2d', { alpha: false })
const game = await createGame({ width: W, height: H, onSound: (name) => sounds.push([now, `public/audio/${name}.mp3`, 0.5]) })
let now = 0
await document.fonts.ready
window.film = {
  fps, size: [W, H], length: 9.6,
  sounds, // [giây, file, độ to], đọc sau khi vẽ xong mọi khung
  music: { file: 'public/audio/theme.mp3', start: 12, gain: 1 }, // start: đoạn nhạc bắt đầu từ giây nào
  /** Gọi lần lượt i = 0, 1, 2...; trả canvas đã vẽ xong. */
  frame(i) {
    now = i / fps
    game.update(i ? 1 / fps : 0)
    game.render()
    c.drawImage(game.canvas, 0, 0, W, H) // chép ngay sau khi vẽ, trước khi trình duyệt xóa khung WebGL
    c.font = `900 ${Math.round(W * 0.06)}px sans-serif`; c.textAlign = 'center'; c.fillStyle = '#fff'
    c.fillText('Một câu ngắn', W / 2, H * 0.8)
    return out
  },
}
```

- Mọi chuyển động nhận `dt` từ ngoài. Chỗ nào trong game đọc `performance.now()` hay `Date.now()` thì phim sẽ sai nhịp: sửa để nhận thời gian vào.
- Chạy trước khoảng 1 giây không ghi hình ở đầu mỗi cảnh để ánh sáng, hạt và hoạt ảnh ổn định.
- Muốn cho thấy đang chơi thật thì để bot hoặc bộ giải đi, không dựng tay từng vị trí.
- Tắt tự hạ độ nét và giới hạn độ phân giải theo máy: ở đây chậm không sao.

## 3. Dựng

```bash
node tools/make-video.mjs tools/video/index.html video/trailer-ngang ngang --look   # bảng ảnh nhỏ, xem trước
node tools/make-video.mjs tools/video/index.html video/trailer-ngang ngang
node tools/make-video.mjs tools/video/index.html video/trailer-doc doc
```

**Luôn chạy `--look` và mở ảnh ra xem trước**: nửa phút thay vì vài phút. Đường dẫn Blender lấy từ `pxh tools`, đặt vào biến `BLENDER` nếu không có trên PATH. Khung hình nằm tạm trong `video/.khung-*`, tự xóa khi xong; cho `video/` vào `.gitignore`.

```js
// file: make-video.mjs
import { spawnSync } from 'node:child_process'
import { existsSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { dirname, join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { chromium } from 'playwright-core'
import { createServer } from 'vite'

const look = process.argv.includes('--look'), [html, out = 'video/trailer', size = 'ngang'] = process.argv.slice(2).filter((a) => a !== '--look'), root = process.cwd()
if (!html) { console.error('Dùng: node tools/make-video.mjs <trang.html> <file ra, không đuôi> <ngang|doc> [--look]'); process.exit(2) }
mkdirSync(dirname(resolve(out)), { recursive: true })
const work = mkdtempSync(join(dirname(resolve(out)), '.khung-')), began = Date.now(), say = (t) => console.log(`${Math.round((Date.now() - began) / 1000)}s ${t}`), errors = []
/** Nhận khung hình từ trang, chỉ nhận đúng dạng tên 00001.jpg. */
const take = { name: 'take', configureServer(s) { s.middlewares.use('/__khung', (req, res) => { const name = /^\/(\d{5}\.jpg)$/.exec(req.url)?.[1], parts = []; if (req.method !== 'POST' || !name) { res.statusCode = 400; return res.end() } req.on('data', (d) => parts.push(d)).on('end', () => { writeFileSync(join(work, name), Buffer.concat(parts)); res.end() }) }) } }
const server = await createServer({ root, plugins: [take], logLevel: 'error', server: { port: 0, host: 'localhost', hmr: false, watch: null } })
let browser, ok = false
try {
  await server.listen()
  browser = await chromium.launch({ channel: process.env.BROWSER_CHANNEL ?? 'msedge', args: ['--disable-background-timer-throttling'] })
  const page = await browser.newPage()
  page.on('pageerror', (e) => errors.push(e.message))
  page.on('console', (m) => { if (m.type() === 'error') errors.push(m.text()) })
  await page.goto(new URL(html.replaceAll('\\', '/') + `?size=${size}`, server.resolvedUrls.local[0]).href)
  await page.waitForFunction(() => !!window.film, null, { timeout: 60000 }).catch(() => { throw new Error('Trang không đặt window.film. ' + errors.join('\n')) })
  page.setDefaultTimeout(0)
  const film = await page.evaluate(() => ({ fps: film.fps, size: film.size, length: film.length, music: film.music })), frames = Math.round(film.length * film.fps), each = look ? Math.max(1, Math.round(film.fps * 0.8)) : 1
  for (let from = 0; from < frames; from += 120) {
    await page.evaluate(async ([from, to, each, look]) => {
      let sending = []
      for (let i = from; i < to; i++) {
        const full = await film.frame(i)
        if (i % each) continue
        let pic = full
        if (look) { pic = document.createElement('canvas'); const k = 360 / Math.max(full.width, full.height); pic.width = Math.round(full.width * k); pic.height = Math.round(full.height * k); pic.getContext('2d').drawImage(full, 0, 0, pic.width, pic.height) }
        const blob = await new Promise((done) => pic.toBlob(done, 'image/jpeg', 0.96))
        sending.push(fetch(`/__khung/${String(i).padStart(5, '0')}.jpg`, { method: 'POST', body: blob }).then((r) => { if (!r.ok) throw new Error('Không gửi được khung ' + i) }))
        if (sending.length > 5) { await Promise.all(sending); sending = [] }
      }
      await Promise.all(sending)
    }, [from, Math.min(frames, from + 120), each, look])
    say(`${Math.min(frames, from + 120)}/${frames} khung`)
  }
  if (errors.length) throw new Error([...new Set(errors)].join('\n'))
  const sounds = await page.evaluate(() => film.sounds ?? []), abs = (f) => { const p = resolve(root, f); if (!existsSync(p)) throw new Error('Không có tiếng ' + f); return p }
  writeFileSync(join(work, 'film.json'), JSON.stringify({ ...film, look, out: resolve(out), frames, sounds: sounds.map(([t, f, g = 0.5]) => [t, abs(f), g]), music: film.music && { start: 0, gain: 1, ...film.music, file: abs(film.music.file) } }))
  await browser.close(); browser = null
  const r = spawnSync(process.env.BLENDER ?? 'blender', ['-b', '--factory-startup', '-P', join(dirname(fileURLToPath(import.meta.url)), 'join-video.py'), '--', work], { encoding: 'utf8', maxBuffer: 1e9 })
  const done = (r.stdout ?? '').split('\n').filter((l) => l.startsWith('PHIM')).join('\n')
  if (!done.includes('PHIM XONG')) throw new Error('Blender không ghép được: ' + (r.error?.message ?? (r.stdout + r.stderr).slice(-1500)))
  say(done); ok = true
} catch (e) { console.error(e.message) } finally { await browser?.close(); await server.close(); rmSync(work, { recursive: true, force: true }) }
process.exit(ok ? 0 : 1)
```

```python
# file: join-video.py
import aud, bpy, json, os, sys, wave
import numpy as np
work = sys.argv[sys.argv.index("--") + 1]
film = json.load(open(os.path.join(work, "film.json"), encoding="utf8"))
pics = sorted(f for f in os.listdir(work) if f.endswith(".jpg"))
(W, H), RATE = film["size"], 48000

if film["look"]:  # một tờ ảnh nhỏ, mỗi ảnh cách nhau 0,8 giây
    cells = []
    for f in pics:
        i = bpy.data.images.load(os.path.join(work, f)); w, h = i.size
        a = np.empty(w * h * 4, np.float32); i.pixels.foreach_get(a); cells.append(a.reshape(h, w, 4))
    n = 4 if W > H else 8; rows = -(-len(cells) // n); h, w, _ = cells[0].shape
    sheet = np.zeros((rows * h, n * w, 4), np.float32); sheet[..., 3] = 1
    for k, p in enumerate(cells):
        y, x = (rows - 1 - k // n) * h, k % n * w; sheet[y:y + h, x:x + w] = p
    o = bpy.data.images.new("sheet", n * w, rows * h); o.pixels.foreach_set(sheet.ravel())
    o.filepath_raw = film["out"] + "-xem.png"; o.file_format = "PNG"; o.save()
    print("PHIM XONG", o.filepath_raw); sys.exit()

if len(pics) != film["frames"]:
    sys.exit("Thiếu khung hình: %d / %d" % (len(pics), film["frames"]))
total = int(film["length"] * RATE); mix = np.zeros((total, 2), np.float32); cache = {}
def load(path):
    if path not in cache:
        d = np.array(aud.Sound.file(path).resample(RATE, 2).data(), np.float32)
        cache[path] = np.repeat(d, 2, 1) if d.shape[1] == 1 else d[:, :2]
    return cache[path]
for at, path, gain in film["sounds"]:
    i = max(0, int(at * RATE)); d = load(path)[:max(0, total - i)]; mix[i:i + len(d)] += d * gain
if film.get("music"):
    m = film["music"]; d = load(m["file"])[int(m["start"] * RATE):][:total].copy()
    if len(d): d *= 0.16 * m["gain"] / max(1e-6, np.sqrt(np.mean(d ** 2))); mix[:len(d)] += d
n = min(total // 4, int(0.7 * RATE)); mix[-n:] *= np.linspace(1, 0, n)[:, None]
top = np.abs(mix) > 0.6; mix = np.where(top, np.sign(mix) * (0.6 + 0.29 * np.tanh((np.abs(mix) - 0.6) / 0.29)), mix)  # nén đỉnh, không vỡ tiếng
wav = os.path.join(work, "sound.wav")
with wave.open(wav, "wb") as f:
    f.setnchannels(2); f.setsampwidth(2); f.setframerate(RATE); f.writeframes((mix * 32767).astype("<i2").tobytes())

s = bpy.context.scene; e = s.sequence_editor_create(); strips = e.strips if hasattr(e, "strips") else e.sequences
strip = strips.new_image("pic", os.path.join(work, pics[0]), 1, 1, fit_method="ORIGINAL")
for f in pics[1:]:
    strip.elements.append(f)
strips.new_sound("sound", wav, 2, 1)
r = s.render; r.resolution_x, r.resolution_y, r.resolution_percentage, r.fps = W, H, 100, film["fps"]
s.frame_start, s.frame_end = 1, len(pics)
s.view_settings.view_transform = "Standard"; s.sequencer_colorspace_settings.name = "sRGB"; r.use_sequencer = True  # giữ đúng màu của game
if hasattr(r.image_settings, "media_type"):
    r.image_settings.media_type = "VIDEO"  # Blender 5
r.image_settings.file_format = "FFMPEG"; f = r.ffmpeg
f.format, f.codec, f.constant_rate_factor, f.ffmpeg_preset, f.gopsize = "MPEG4", "H264", "HIGH", "GOOD", film["fps"]
f.audio_codec, f.audio_bitrate, f.audio_mixrate, f.audio_channels = "AAC", 192, RATE, "STEREO"
r.filepath = film["out"] + ".mp4"; r.use_file_extension = False
bpy.ops.render.render(animation=True)
print("PHIM XONG %s: %d khung, %d tiếng, đỉnh %.2f, %.1f MB" % (r.filepath, len(pics), len(film["sounds"]), np.abs(mix).max(), os.path.getsize(r.filepath) / 1e6))
```

## 4. Nghiệm thu

1. Mở bảng `--look` và vài khung của file MP4: chữ không bị cắt, không trùng nền, đúng dấu tiếng Việt.
2. Bản dọc xem ở cỡ điện thoại: nhân vật và chữ còn nhận ra.
3. Địa chỉ, giá và số liệu trong phim đúng với game đang phát hành.
4. AI không xem được chuyển động và không nghe được: **người dùng xem cả hai bản có tiếng rồi mới đăng**, và người dùng tự đăng.
