---
name: offline-pwa
description: >-
  Biến game hoặc web tĩnh thành ứng dụng cài được (PWA) và chạy khi mất mạng: manifest, icon, service worker sinh lúc build, cập nhật không kẹt bản cũ, bài kiểm tra ngắt mạng thật. Dùng khi cần chơi offline, nút cài đặt ứng dụng, hoặc khi người dùng bị kẹt ở bản cũ.
---

# Cài được và chạy khi mất mạng

Dành cho trang tĩnh (Vite, HTML thường). Lỗi nặng nhất của service worker là **giữ người dùng ở bản cũ** hoặc xóa nhầm dữ liệu của trang khác cùng tên miền, nên bước kiểm tra ở mục 4 là bắt buộc.

## 1. Manifest và icon

`public/manifest.webmanifest`, nối bằng `<link rel="manifest" href="./manifest.webmanifest">`:

```json
{
  "id": "/ten-game/", "name": "Tên đầy đủ", "short_name": "Tên ngắn", "description": "Một câu", "lang": "vi",
  "start_url": "./", "scope": "./", "display": "standalone", "orientation": "any",
  "theme_color": "#223344", "background_color": "#223344", "categories": ["games"],
  "icons": [
    { "src": "./icon/192.png", "sizes": "192x192", "type": "image/png", "purpose": "any" },
    { "src": "./icon/512.png", "sizes": "512x512", "type": "image/png", "purpose": "any" },
    { "src": "./icon/maskable-512.png", "sizes": "512x512", "type": "image/png", "purpose": "maskable" }
  ]
}
```

- `id` là đường dẫn cố định; đổi sau này thì máy đã cài coi là ứng dụng khác. Trang web thường thì bỏ `categories`.
- Bản `maskable`: nền kín, hình chính nằm trong 80% ở giữa vì hệ điều hành tự cắt góc.
- `<title>` nên chỉ là tên game khi chạy như ứng dụng, vì nó thành tiêu đề cửa sổ.

## 2. Service worker sinh lúc build

Chạy sau lệnh build: `"build": "vite build && node tools/make-sw.mjs dist ten-game"`. Tên thứ hai là tên bộ nhớ, **mỗi ứng dụng một tên riêng**. Đuôi file nặng chỉ tải khi dùng tới (mặc định `mp3,mp4,webm,ogg`) đặt ở tham số thứ ba; ghi `a/` là cả thư mục `a`.

```js
// file: make-sw.mjs
import { createHash } from 'node:crypto'
import { readFileSync, readdirSync, writeFileSync } from 'node:fs'
import { join, relative } from 'node:path'

const [dir = 'dist', name = 'game', later = 'mp3,mp4,webm,ogg'] = process.argv.slice(2), CORE = [], LATER = [], heavy = new RegExp(later.split(',').map((x) => (x.endsWith('/') ? `^\\./${x}` : `\\.${x}$`)).join('|'), 'i')
for (const e of readdirSync(dir, { recursive: true, withFileTypes: true })) {
  if (!e.isFile()) continue
  const full = join(e.parentPath, e.name), path = './' + relative(dir, full).replaceAll('\\', '/')
  if (/^\.\/(sw\.js|_headers|_redirects|_routes\.json|_worker\.js|icon\/.*)$|\.map$/.test(path)) continue
  const url = encodeURI(path).replaceAll('#', '%23').replaceAll('?', '%3F').replace(/(^|\/)index\.html$/, '$1')
  ;(heavy.test(path) ? LATER : CORE).push([url, `${url}?sw=${createHash('sha1').update(readFileSync(full)).digest('hex').slice(0, 10)}`])
}
writeFileSync(join(dir, 'sw.js'), `const NAME = ${JSON.stringify(name)}, CORE = ${JSON.stringify(CORE.sort())}, LATER = ${JSON.stringify(LATER.sort())};\n(${worker})()\n`)
console.log(`sw.js: ${CORE.length} file tải trước, ${LATER.length} file tải khi dùng`)

/** Phần chạy trong trình duyệt. Khóa của mỗi file chứa mã băm nội dung: bản mới chỉ tải file đã đổi, không lẫn hai bản. */
function worker() {
  const full = (path) => new URL(path, registration.scope).href, KEYS = new Map([...CORE, ...LATER].map(([url, key]) => [full(url), full(key)]))
  const open = () => caches.open(NAME), kept = async (key) => (await open()).match(key, { ignoreVary: true })
  async function keep([url, key]) {
    if (await kept(full(key))) return
    const r = await fetch(full(url), { cache: 'no-cache' })
    if (!r.ok) throw new Error(`${r.status} ${url}`)
    await (await open()).put(full(key), r.redirected ? new Response(r.body, { headers: r.headers }) : r)
  }
  // Thiếu một file là bản này không được dùng, bản cũ ở lại nguyên vẹn.
  addEventListener('install', (e) => e.waitUntil(Promise.all(CORE.map(keep)).then(() => skipWaiting())))
  // Chỉ dọn trong bộ nhớ mang tên mình: cùng tên miền có thể có ứng dụng khác.
  addEventListener('activate', (e) => e.waitUntil((async () => {
    const c = await open(), mine = new Set(KEYS.values())
    await Promise.all((await c.keys()).filter((r) => !mine.has(r.url)).map((r) => c.delete(r)))
    await clients.claim()
  })()))
  /** Trang HTML lấy từ mạng trước để thấy bản mới ngay; mất mạng hoặc chậm quá 4 giây thì dùng bản đã giữ. */
  async function page(request, key) {
    const old = await kept(key), net = fetch(request)
    if (!old) return net
    const fresh = await Promise.race([net.catch(() => null), new Promise((ok) => setTimeout(ok, 4000))])
    return fresh && (fresh.ok || fresh.type === 'opaqueredirect') ? fresh : old
  }
  /** Thẻ audio/video hỏi từng đoạn; Safari đòi trả lời 206 cho kiểu hỏi đó. */
  async function part(r, range) {
    const data = await r.arrayBuffer(), size = data.byteLength, [, a, b] = /^bytes=(\d*)-(\d*)$/.exec(range) ?? []
    const from = a ? +a : Math.max(0, size - +b), to = a && b ? Math.min(+b, size - 1) : size - 1
    if (!a && !b || from > to) return new Response(null, { status: 416, headers: { 'Content-Range': `bytes */${size}` } })
    return new Response(data.slice(from, to + 1), { status: 206, headers: { 'Content-Type': r.headers.get('Content-Type') ?? '', 'Content-Range': `bytes ${from}-${to}/${size}`, 'Content-Length': to - from + 1, 'Accept-Ranges': 'bytes' } })
  }
  async function file(e, key, pair) {
    const range = e.request.headers.get('range'), old = await kept(key)
    if (old) return range ? part(old, range) : old
    if (range) { e.waitUntil(keep(pair).catch(() => {})); return fetch(e.request) }
    const r = await fetch(e.request)
    if (r.status === 200) { const copy = r.clone(); e.waitUntil(open().then((c) => c.put(key, copy)).catch(() => {})) }
    return r
  }
  addEventListener('fetch', (e) => {
    const { request } = e, url = new URL(request.url)
    if (request.method !== 'GET' || url.origin !== location.origin) return
    const at = url.origin + url.pathname.replace(/\/index\.html$/, '/'), key = KEYS.get(at)
    if (key) e.respondWith(request.mode === 'navigate' ? page(request, key) : file(e, key, [at, key]))
  })
  addEventListener('message', (e) => { if (e.data === 'keep-all') e.waitUntil((async () => { for (const s of LATER) await keep(s).catch(() => {}) })()) })
}
```

```js
// file: offline.js
/** Đang chạy trong cửa sổ ứng dụng đã cài, không phải tab trình duyệt. */
export const installed = () => !matchMedia('(display-mode: browser)').matches

/** Gọi khi game đã chơi được, để việc giữ file không làm chậm lần mở đầu. */
export async function keepOffline(url = './sw.js') {
  if (!import.meta.env.PROD || !('serviceWorker' in navigator)) return
  try {
    const r = await navigator.serviceWorker.register(url, { updateViaCache: 'none' })
    r.update().catch(() => {})
    const { active } = await navigator.serviceWorker.ready
    if (!installed()) return
    active.postMessage('keep-all') // bản cài tải hết nhạc ở nền; bản web chỉ giữ bài đã nghe, đỡ tốn 4G
    await navigator.storage?.persist?.()
  } catch (e) { console.warn('Không giữ được bản offline:', e) }
}
```

- **File trong `public/` không có mã băm trong tên**: ngay lần mở đầu sau khi phát hành, trang mới có thể còn nhận file cũ, lần mở sau mới đúng. Model, dữ liệu màn chơi cần khớp với code thì đưa vào `src/` để Vite đặt tên có mã băm: `import.meta.glob('./models/*.glb', { query: '?url', import: 'default', eager: true })`.
- Trang có nạp code trễ (`import()`): nghe `vite:preloadError` rồi tải lại trang, vì bản mới có thể đã xóa file cũ.
- Tiến độ nằm trong `localStorage`, service worker không đụng tới. Không đổi `id` của màn chơi hay tên khóa lưu.
- Trong bản cài, link ra ngoài đặt `target="_blank"` để người chơi không rời khỏi cửa sổ game.

## 3. Máy chủ

`sw.js` và trang HTML không được giữ lâu; file có mã băm thì giữ mãi. Với Cloudflare Pages (`public/_headers`):

```text
/sw.js
  Cache-Control: no-cache
/manifest.webmanifest
  Content-Type: application/manifest+json
  Cache-Control: no-cache
/assets/*
  Cache-Control: public, max-age=31536000, immutable
```

**Gỡ service worker:** không xóa `sw.js` (máy cũ sẽ giữ bản cũ mãi). Phát hành một `sw.js` tự gỡ:

```js
// file: sw-remove.js
addEventListener('install', () => skipWaiting())
addEventListener('activate', (e) => e.waitUntil(caches.delete('ten-game').then(() => registration.unregister())))
```

## 4. Kiểm tra bằng cách ngắt mạng thật

Chạy trên bản build, cần `playwright-core` và Edge hoặc Chrome có sẵn trên máy: `node tools/check-offline.mjs dist ten-game "#play"`. Tham số cuối là phần tử chỉ hiện khi game đã sẵn sàng; chọn đúng thứ này thì bài kiểm tra mới có nghĩa. Script tắt hẳn máy chủ chứ không giả lập, rồi thử cả lúc lên bản mới. Trình duyệt khác: đặt `BROWSER_CHANNEL=chrome`.

```js
// file: check-offline.mjs
import { existsSync, readFileSync, statSync } from 'node:fs'
import { createServer } from 'node:http'
import { join, normalize, sep } from 'node:path'
import { chromium } from 'playwright-core'

const [dir = 'dist', name = 'game', ready = 'body'] = process.argv.slice(2), swap = {}, bad = []
const TYPES = { html: 'text/html; charset=utf-8', js: 'text/javascript', mjs: 'text/javascript', css: 'text/css', svg: 'image/svg+xml', png: 'image/png', jpg: 'image/jpeg', webp: 'image/webp', json: 'application/json', mp3: 'audio/mpeg', glb: 'model/gltf-binary', wasm: 'application/wasm', woff2: 'font/woff2', webmanifest: 'application/manifest+json' }
const root = normalize(dir + sep), server = createServer((req, res) => {
  let path = decodeURIComponent(new URL(req.url, 'http://x').pathname)
  if (path.endsWith('/')) path += 'index.html'
  const at = normalize(join(dir, path)), body = swap[path] ?? (at.startsWith(root) && existsSync(at) && statSync(at).isFile() ? readFileSync(at) : null)
  res.writeHead(body === null ? 404 : 200, { 'Content-Type': TYPES[path.split('.').at(-1)] ?? 'application/octet-stream', 'Cache-Control': 'no-cache' }).end(body ?? '')
})
await new Promise((ok) => server.listen(0, 'localhost', ok))
const home = `http://localhost:${server.address().port}/`, say = (what, ok, why = '') => { if (!ok) bad.push(what); console.log(`${ok ? 'Đạt      ' : 'KHÔNG ĐẠT'} ${what}${ok ? '' : ' | ' + why}`) }
const browser = await chromium.launch({ channel: process.env.BROWSER_CHANNEL ?? 'msedge' }), page = await (await browser.newContext()).newPage()
/** Hỏi lại nhiều lần tới khi đúng. */
const until = async (f, arg, seconds = 30) => { for (const end = Date.now() + seconds * 1000; Date.now() < end; await new Promise((ok) => setTimeout(ok, 200))) if (await page.evaluate(f, arg).catch(() => false)) return true; return false }
const open = async () => { await page.goto(home); await page.locator(ready).first().waitFor({ state: 'visible', timeout: 60000 }) }
const keys = () => page.evaluate(async (n) => (await (await caches.open(n)).keys()).map((r) => r.url), name)
const HAS = async ([n, end]) => (await (await caches.open(n)).keys()).some((r) => r.url.endsWith(end)), GONE = async ([n, end]) => !(await (await caches.open(n)).keys()).some((r) => r.url.endsWith(end))
try {
  const sw = readFileSync(join(dir, 'sw.js'), 'utf8'), html = readFileSync(join(dir, 'index.html'), 'utf8'), old = sw.match(/"\.\/(\?sw=\w+)"/)[1], note = '<meta name="ban" content="moi">'
  await open()
  say('service worker hoạt động', await until(() => navigator.serviceWorker.controller?.state === 'activated'), 'game có gọi keepOffline() chưa?')
  await page.evaluate(async () => { localStorage.setItem('thu-tien-do', '7'); await (await caches.open('ung-dung-khac')).put('/x', new Response('x')) })
  const cdp = await page.context().newCDPSession(page), { installabilityErrors } = await cdp.send('Page.getInstallabilityErrors')
  const stop = installabilityErrors.map((x) => x.errorId).filter((x) => x !== 'in-incognito')
  say('trình duyệt cho cài', !stop.length, stop.join(', '))

  swap['/sw.js'] = sw.replaceAll(old, '?sw=hong').replace('CORE = [', 'CORE = [["./khong-co","./khong-co?sw=x"],')
  await open()
  const tried = await until(HAS, [name, '?sw=hong'])
  await new Promise((ok) => setTimeout(ok, 1500))
  say('bản mới bị thiếu file thì giữ bản cũ', tried && (await keys()).some((k) => k.endsWith(old)), tried ? 'mất bản cũ' : 'trình duyệt chưa hỏi bản mới')

  swap['/index.html'] = html.replace('<head>', '<head>' + note)
  swap['/sw.js'] = sw.replaceAll(old, '?sw=moi')
  await open()
  const isNew = () => page.locator('meta[name=ban]').count()
  say('có mạng thì thấy bản mới ngay', await isNew(), 'vẫn là bản cũ')
  say('dọn file của bản cũ', await until(HAS, [name, '?sw=moi']) && await until(GONE, [name, old]) && await until(GONE, [name, '?sw=hong']), 'chưa có bản mới hoặc còn file cũ')
  say('giữ tiến độ, không đụng ứng dụng khác', await page.evaluate(async () => localStorage.getItem('thu-tien-do') === '7' && await caches.has('ung-dung-khac')), 'mất dữ liệu')

  await new Promise((ok) => { server.close(ok); server.closeAllConnections() })
  say('mạng đã ngắt thật', await page.evaluate(() => fetch('/khong-giu?' + Math.random()).then(() => false, () => true)), 'vẫn còn mạng')
  const errors = []
  page.on('pageerror', (e) => errors.push(e.message))
  page.on('requestfailed', (r) => { if (r.url().startsWith(home) && r.failure()?.errorText !== 'net::ERR_ABORTED' && !/\/(sw\.js|manifest\.webmanifest|favicon\.ico|icon\/.*)$/.test(r.url())) errors.push(r.url()) })
  await open().then(async () => say('mất mạng vẫn mở được, đúng bản mới', await isNew(), 'mở ra bản cũ'), (e) => say('mất mạng vẫn mở được, đúng bản mới', false, e.message.split('\n')[0]))
  await page.waitForTimeout(1500)
  say('mất mạng không báo lỗi, không thiếu file', !errors.length, errors.join('; '))
} finally { await browser.close(); server.close() }
console.log(bad.length ? `KHÔNG ĐẠT ${bad.length} mục` : 'ĐẠT tất cả')
process.exit(bad.length ? 1 : 0)
```

Sau đó tự chơi thử một màn khi đã ngắt mạng: script chỉ biết game mở được. Phát hành xong thì mở trang thật, kiểm tra `sw.js` trả `Cache-Control: no-cache` và nhạc phát khi ngắt mạng.

## 5. Trang quyền riêng tư

Cửa hàng ứng dụng thường đòi. **Ghi lại mọi kết nối mạng khi chơi trên trang thật rồi mới viết**: nhà cung cấp máy chủ có thể tự chèn bộ đếm lượt xem mà bản build không có, khi đó câu "không theo dõi" là sai. Nói rõ: lưu gì trên máy người chơi và cách xóa, máy chủ nhận gì (địa chỉ IP), có đếm lượt xem không, trẻ em, cách liên hệ.
