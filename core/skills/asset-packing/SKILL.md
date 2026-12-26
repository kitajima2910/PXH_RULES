---
name: asset-packing
description: >-
  Tự đóng gói model .glb và âm thanh .mp3 lúc build game web: tab Network chỉ còn tên mã hóa không đuôi, tải về không mở được, game vẫn chạy như cũ. Dùng khi muốn giấu file, tên file, chống tải trộm model và nhạc.
---

# Giấu model và âm thanh khỏi tab Network

Mỗi lần build, file `.glb`, `.mp3` và `sounds.json` được nén, trộn dữ liệu rồi đổi thành `a/05564b71052572ff...`, không đuôi. Game tự giải mã trong `fetch`, nên mã nạp model giữ nguyên. Lúc dev không đổi gì.

## Nói đúng giới hạn với người dùng

- **Chặn được:** mở tab Network rồi bấm lưu file, đoán đường dẫn `/models/nha.glb`, công cụ tự gom file theo đuôi.
- **Không chặn được:** người biết lập trình. Trình duyệt phải giải mã được thì khóa phải nằm trong mã game, và dữ liệu đã giải mã nằm trong bộ nhớ. Không web nào giấu tuyệt đối được. Không gọi đây là "bảo mật" hay "mã hóa an toàn".
- Tab Network **vẫn hiện một dòng cho mỗi lần tải**, chỉ là không biết đó là gì. Đường dẫn gốc vẫn còn trong mã JavaScript đã build (tab Sources).
- Không đặt bí mật thật (khóa API, đáp án có thưởng) vào file kiểu này; để ở máy chủ.
- Không thay cho giấy phép: model CC BY vẫn phải ghi công, model cấm phát tán vẫn phải đọc điều kiện. Giấu file không có nghĩa là giấu nguồn: màn hình CREDITS vẫn giữ, xem `free-3d-assets`.

## 1. Ba file

```js
// file: src/pack-format.js
/** Phần chung của máy đóng gói và của game. Đổi KEY cho từng project; khóa này nằm trong mã game nên KHÔNG phải bí mật. */
export const KEY = 'doi-chuoi-nay'
export const DIR = 'a/'
export const PACKED = /\.(glb|mp3)$|(^|\/)sounds\.json$/i
const MAGIC = 0x50584831

function mix(text) {
  const h = [0x9e3779b9, 0x243f6a88, 0xb7e15162, 0xdeadbeef]
  for (const b of new TextEncoder().encode(KEY + '\n' + text)) for (let i = 0; i < 4; i++) h[i] = Math.imul(h[i] ^ (b + i), 0x01000193 + i * 0x5a0) ^ (h[(i + 1) & 3] >>> 15)
  for (let r = 0; r < 8; r++) for (let i = 0; i < 4; i++) h[i] = Math.imul(h[i] ^ (h[i] >>> 13) ^ h[(i + 3) & 3], 0x5bd1e995 + i * 2) >>> 0
  return h
}
/** `path` tính từ gốc bản build, vd. `models/nha.glb` -> 32 ký tự, không đuôi. */
export const nameOf = (path) => mix(path).map((n) => n.toString(16).padStart(8, '0')).join('')

/** Trộn dữ liệu tại chỗ; gọi lần nữa thì trở lại như cũ. */
function scramble(bytes, name) {
  let [a, b, c, d] = mix('data ' + name)
  const words = new Uint32Array(bytes.buffer, bytes.byteOffset, bytes.length >> 2)
  const next = () => { const t = (((a + b) | 0) + d) | 0; d = (d + 1) | 0; a = b ^ (b >>> 9); b = (c + (c << 3)) | 0; c = (c << 21) | (c >>> 11); c = (c + t) | 0; return t }
  for (let i = 0; i < 12; i++) next()
  for (let i = 0; i < words.length; i++) words[i] ^= next()
  for (let i = words.length * 4, t = next(); i < bytes.length; i++, t >>>= 8) bytes[i] ^= t
  return bytes
}
/** `zipped`: `body` đã nén gzip. */
export function encode(body, name, zipped) {
  const out = new Uint8Array(body.length + 8), head = new DataView(out.buffer)
  head.setUint32(0, MAGIC); head.setUint32(4, zipped ? 1 : 0); out.set(body, 8)
  return scramble(out, name)
}
export async function decode(buffer, name) {
  const bytes = scramble(new Uint8Array(buffer), name), head = new DataView(buffer)
  if (bytes.length < 8 || head.getUint32(0) !== MAGIC) throw new Error('File đóng gói hỏng hoặc máy chủ trả nhầm trang: ' + name)
  const body = bytes.subarray(8)
  return head.getUint32(4) ? new Response(new Blob([body]).stream().pipeThrough(new DecompressionStream('gzip'))).arrayBuffer() : body
}
```

```js
// file: src/packed-fetch.js
// Import file này TRƯỚC mọi file khác của game. Lúc dev không làm gì: chỉ chạy khi `pack-assets.mjs` đã đánh dấu trang.
import { DIR, PACKED, nameOf, decode } from './pack-format.js'

const root = document.documentElement.dataset.packed
if (root !== undefined) {
  const base = new URL(root, document.baseURI), native = window.fetch.bind(window), blobs = new Map()
  const make = URL.createObjectURL.bind(URL), revoke = URL.revokeObjectURL.bind(URL)
  // GLTFLoader nạp texture trong GLB qua `blob:`, và tab Network hiện cả ảnh đó: trả thẳng từ bộ nhớ.
  URL.createObjectURL = (o) => { const u = make(o); if (o instanceof Blob) blobs.set(u, o); return u }
  URL.revokeObjectURL = (u) => { blobs.delete(u); revoke(u) }
  window.fetch = async (input, init) => {
    const url = new URL(input instanceof Request ? input.url : input, document.baseURI)
    if (blobs.has(url.href)) return new Response(blobs.get(url.href))
    const path = url.origin === base.origin && url.pathname.startsWith(base.pathname) ? decodeURIComponent(url.pathname.slice(base.pathname.length)) : ''
    if (!PACKED.test(path)) return native(input, init)
    const name = nameOf(path), to = new URL(DIR + name, base)
    const r = await native(input instanceof Request ? new Request(to, input) : to, init)
    return r.ok ? new Response(await decode(await r.arrayBuffer(), name)) : r
  }
}
```

```js
// file: tools/pack-assets.mjs
import { existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs'
import { dirname, join, relative, resolve } from 'node:path'
import { gzipSync } from 'node:zlib'
import { DIR, KEY, PACKED, encode, nameOf } from '../src/pack-format.js'

const [dir, site] = process.argv.slice(2), base = site && new URL(site).pathname.replace(/\/?$/, '/'), stop = (m) => { console.error('DỪNG, chưa đổi file nào: ' + m); process.exit(1) }
if (!dir) stop('dùng: node tools/pack-assets.mjs <thư mục build> [địa chỉ trang, vd. https://ten-mien/game/]')
// File gốc bị xóa khỏi thư mục này, nên không bao giờ chạy trên mã nguồn.
if (!existsSync(join(dir, 'index.html')) || ['package.json', '.git', 'node_modules'].some((f) => existsSync(join(dir, f))) || /^(src|public)$/.test(relative('.', resolve(dir)))) stop(`${dir} không phải thư mục build`)
if (KEY.length < 16) stop('đổi KEY trong pack-format.js thành chuỗi ngẫu nhiên từ 16 ký tự, riêng cho project này')
const files = readdirSync(dir, { recursive: true, withFileTypes: true }).filter((e) => e.isFile()).map((e) => relative(dir, join(e.parentPath, e.name)).replaceAll('\\', '/'))
const todo = files.filter((f) => PACKED.test(f)), pages = files.filter((f) => f.endsWith('.html')), text = (f) => readFileSync(join(dir, f), 'utf8')
if (!todo.length) { console.log('Không có file nào cần đóng gói'); process.exit(pages.some((f) => text(f).includes('data-packed=')) ? 0 : 1) }

// Chỉ `fetch` được giải mã. Chỗ nạp bằng cách khác sẽ hỏng, nên báo trước khi đổi.
const bad = [], names = new Map()
for (const f of files.filter((f) => /\.(html|css|m?js|webmanifest)$/.test(f))) {
  const t = text(f)
  for (const [, u] of t.matchAll(/(?:\b(?:src|href)=["']?|url\(["']?)([^"'()\s>]+)/g)) if (PACKED.test(u.split(/[?#]/)[0]) && !/^(https?:)?\/\//.test(u)) bad.push(`${f}: thẻ hoặc CSS trỏ thẳng tới ${u}`)
  if (/\.m?js$/.test(f) && todo.some((x) => x.endsWith('.mp3')) && /new (window\.)?Audio\(|createElement\(["'`]audio/.test(t)) bad.push(`${f}: phát nhạc bằng thẻ Audio; đổi sang fetch rồi decodeAudioData`)
  if (/\.m?js$/.test(f) && /howler|new XMLHttpRequest/i.test(t)) console.log(`CHÚ Ý ${f}: có XMLHttpRequest; thư viện nạp bằng cách đó (Howler, Phaser) không đọc được file đã đóng gói`)
}
if (bad.length) stop('\n' + bad.join('\n'))
for (const f of todo) { const n = nameOf(f); if (names.has(n)) stop(`trùng tên mã hóa: ${f} và ${names.get(n)}`); names.set(n, f) }

rmSync(join(dir, DIR), { recursive: true, force: true })
mkdirSync(join(dir, DIR), { recursive: true })
let before = 0, after = 0
for (const [name, f] of names) {
  const raw = readFileSync(join(dir, f)), zip = gzipSync(raw, { level: 9 }), zipped = zip.length < raw.length * 0.95
  const out = encode(zipped ? zip : raw, name, zipped)
  writeFileSync(join(dir, DIR, name), out)
  rmSync(join(dir, f))
  before += raw.length; after += out.length
}
for (const f of pages) writeFileSync(join(dir, f), text(f).replace(/ data-packed="[^"]*"/, '').replace(/<html\b/i, `$& data-packed="${base ?? (relative(dirname(f), '.').replaceAll('\\', '/') || '.') + '/'}"`))
if (files.some((f) => f.endsWith('.map'))) console.log('CHÚ Ý: bản build có file .map, ai cũng đọc được mã nguồn gốc')
console.log(`Đã đóng gói ${names.size} file: ${(before / 1048576).toFixed(2)} -> ${(after / 1048576).toFixed(2)} MB, thư mục ${DIR}`)
```

## 2. Gắn vào project

1. Đổi `KEY` thành chuỗi ngẫu nhiên từ 16 ký tự: `node -p "crypto.randomUUID()"`.
2. Dòng **đầu tiên** của file vào game (`main.js`): `import './packed-fetch.js'`.
3. `package.json`: `"build": "vite build && node tools/pack-assets.mjs dist"`. Từ đó mỗi lần build là tự đóng gói. Không dùng Vite vẫn được, miễn chạy trên thư mục đã build; script từ chối chạy trên mã nguồn vì nó xóa file gốc khỏi thư mục đó.
4. Trang dùng đường dẫn nhiều cấp do máy chủ trả chung một `index.html`: thêm địa chỉ trang, `node tools/pack-assets.mjs dist https://ten-mien/game/`.

Muốn giấu thêm loại khác (`.ktx2`, `.hdr`, dữ liệu màn chơi) thì thêm đuôi vào `PACKED`. Chỉ thêm loại được nạp bằng `fetch`.

## 3. Chỗ phải sửa theo

- **Nhạc nền phát bằng thẻ Audio** (hàm `music()` trong `game-audio`): thẻ này không đi qua `fetch`, script sẽ dừng và chỉ ra file. Trong `audio.js`, bỏ `song?.play().catch(() => {})` ở `unlock`, bỏ `song?.pause()` ở `visibilitychange`, thêm `let turn = 0` cạnh `let song = null` rồi thay `music()`:

```js
    /** Nhạc nền giải mã cả bài: khoảng 23 MB bộ nhớ mỗi phút, nên dùng bài lặp 1-2 phút. */
    async music(name) {
      const mine = ++turn
      song?.stop()
      song = null
      const buffer = await ctx.decodeAudioData(await (await fetch(base + table[name].file)).arrayBuffer())
      if (mine !== turn) return // đã đổi sang bài khác trong lúc tải
      song = ctx.createBufferSource()
      Object.assign(song, { buffer, loop: true })
      song.connect(bus.music)
      song.start()
    },
```

- **Howler, Phaser** nạp bằng XMLHttpRequest nên không đọc được file đã đóng gói. Phaser: tự `fetch` rồi đưa dữ liệu vào `decodeAudioData`. Howler: đổi sang `game-audio`.
- **Chơi khi mất mạng** (`offline-pwa`): đóng gói trước, tạo service worker sau, và thêm `a/` vào nhóm tải khi dùng tới: `vite build && node tools/pack-assets.mjs dist && node tools/make-sw.mjs dist ten-game mp3,mp4,webm,ogg,a/`.
- **Bộ nhớ đệm:** tên mã hóa tính từ đường dẫn, không từ nội dung. File trong `src/` (nạp bằng `?url`) đã có mã băm nên an toàn; file trong `public/` đổi nội dung mà giữ tên thì đừng đặt `immutable` cho `/a/*`.
- `pxh engine shot` đo trên bản dev, không bị ảnh hưởng.

## 4. Nghiệm thu

1. `npm run build` in `Đã đóng gói N file`; trong `dist` không còn `.glb`, `.mp3`: `find dist -name "*.glb" -o -name "*.mp3"` không ra gì.
2. Chạy bản build (`npx vite preview`), mở tab Network rồi tải lại: các dòng model và âm thanh chỉ có tên 32 ký tự, không có dòng `blob:` hiện ảnh texture.
3. Hình giống hệt bản dev, đủ tiếng, nhạc nền lặp, console sạch. Thử cả trên trang thật: máy chủ trả nhầm trang HTML cho file thiếu thì game báo `File đóng gói hỏng`.
4. Cần Safari 16.4, Chrome 80, Firefox 113 trở lên (để giải nén gzip).
5. Bản build không kèm file `.map`.
