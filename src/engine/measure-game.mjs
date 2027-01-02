// Do `pxh engine` ghi ra và chạy: mở game bằng Edge/Chrome chạy ẩn, đếm tam giác từ chính lệnh vẽ, chụp ảnh.
// Không cần cài thư viện nào; cần Node 22 trở lên (có sẵn WebSocket).
import { spawn } from 'node:child_process'
import { createHash } from 'node:crypto'
import { createReadStream, existsSync, mkdirSync, readFileSync, rmSync, statSync, writeFileSync } from 'node:fs'
import { createServer } from 'node:http'
import { createServer as probe } from 'node:net'
import { extname, join, resolve, sep } from 'node:path'
import { inflateSync } from 'node:zlib'

const o = JSON.parse(process.argv[2]) // { root, browser, work, out, png, url, path, walk, page, bots, dir, saved }
const wait = (ms) => new Promise((r) => setTimeout(r, ms))
const stop = []
const begin = Date.now()
let stage = ''
/** Ghi lại đang làm tới đâu, để khi bị ngắt giữa chừng vẫn biết kẹt ở bước nào. */
const step = (s) => { stage = s; writeFileSync(join(o.work, 'buoc.txt'), s) }
/** Lỗi của trình duyệt, không phải của game: mở lại trình duyệt thì có thể hết. */
const again = (message) => Object.assign(Error(message), { again: true })
const COLS = 80, ROWS = 45, W = 1280, H = 720

/** Chạy trong trang trước mã của game. Mọi lượt vẽ đều được cộng: bóng đổ, hậu kỳ, bản sao. */
function meter() {
  const m = (window.__pxh = { now: 0, last: 0, peak: 0, frames: 0 })
  // Cùng một dãy số ngẫu nhiên cho mọi lần mở: cây cỏ mọc đúng chỗ cũ thì hai ảnh mới so được.
  let s = 1
  Math.random = () => { s = (s + 0x6d2b79f5) | 0; let t = Math.imul(s ^ (s >>> 15), 1 | s); t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t; return ((t ^ (t >>> 14)) >>> 0) / 4294967296 }
  const tri = (mode, n) => (mode === 4 ? n / 3 : mode === 5 || mode === 6 ? Math.max(0, n - 2) : 0)
  const hook = (proto, name, count) => { const f = proto?.[name]; if (f) proto[name] = function (...a) { m.now += count(a) || 0; return f.apply(this, a) } }
  for (const P of [window.WebGL2RenderingContext?.prototype, window.WebGLRenderingContext?.prototype]) {
    if (!P) continue
    hook(P, 'drawArrays', (a) => tri(a[0], a[2]))
    hook(P, 'drawElements', (a) => tri(a[0], a[1]))
    hook(P, 'drawRangeElements', (a) => tri(a[0], a[3]))
    hook(P, 'drawArraysInstanced', (a) => tri(a[0], a[2]) * a[3])
    hook(P, 'drawElementsInstanced', (a) => tri(a[0], a[1]) * a[4])
    const get = P.getExtension, done = new WeakSet()
    P.getExtension = function (name) {
      const e = get.call(this, name)
      if (!e || done.has(e)) return e
      done.add(e)
      const sum = (mode, list, from, n, times) => { let t = 0; for (let i = 0; i < n; i++) t += tri(mode, list[from + i]) * (times ? times(i) : 1); return t }
      const wrap = (k, count) => { const f = e[k]; if (typeof f === 'function') e[k] = function (...a) { m.now += count(a) || 0; return f.apply(e, a) } }
      wrap('drawArraysInstancedANGLE', (a) => tri(a[0], a[2]) * a[3])
      wrap('drawElementsInstancedANGLE', (a) => tri(a[0], a[1]) * a[4])
      wrap('multiDrawArraysWEBGL', (a) => sum(a[0], a[3], a[4], a[5]))
      wrap('multiDrawElementsWEBGL', (a) => sum(a[0], a[1], a[2], a[6]))
      wrap('multiDrawArraysInstancedWEBGL', (a) => sum(a[0], a[3], a[4], a[7], (i) => a[5][a[6] + i]))
      wrap('multiDrawElementsInstancedWEBGL', (a) => sum(a[0], a[1], a[2], a[8], (i) => a[6][a[7] + i]))
      return e
    }
  }
  for (const P of [window.GPURenderPassEncoder?.prototype, window.GPURenderBundleEncoder?.prototype]) {
    hook(P, 'draw', (a) => (a[0] / 3) * (a[1] ?? 1))
    hook(P, 'drawIndexed', (a) => (a[0] / 3) * (a[1] ?? 1))
  }
  const tick = () => {
    if (m.now) { m.last = m.now; m.peak = Math.max(m.peak, m.now); m.frames++ }
    m.now = 0
    requestAnimationFrame(tick)
  }
  requestAnimationFrame(tick)
}

const TYPES = { '.html': 'text/html; charset=utf-8', '.js': 'text/javascript; charset=utf-8', '.mjs': 'text/javascript; charset=utf-8', '.css': 'text/css; charset=utf-8', '.json': 'application/json', '.wasm': 'application/wasm', '.svg': 'image/svg+xml', '.png': 'image/png', '.jpg': 'image/jpeg', '.webp': 'image/webp', '.mp3': 'audio/mpeg', '.glb': 'model/gltf-binary', '.gltf': 'model/gltf+json' }
const freePort = () => new Promise((ok, no) => { const s = probe().once('error', no).listen(0, '127.0.0.1', () => { const { port } = s.address(); s.close(() => ok(port)) }) })

/** Địa chỉ nhớ từ lần trước có thể là server đã tắt. */
const alive = (url) => fetch(url, { signal: AbortSignal.timeout(5000) }).then(() => true, () => false)

const isLocal = (url) => ['localhost', '127.0.0.1', '[::1]'].includes(new URL(url).hostname)

async function openGame() {
  if (o.url) {
    if (!isLocal(o.url)) throw Error('--url chỉ nhận địa chỉ trên máy này (localhost)')
    if (!o.saved || await alive(o.url)) return o.url
    // Tự mở lại, giữ nguyên đường dẫn trang.
    const { pathname, search } = new URL(o.url)
    o.url = null
    return new URL(pathname + search, await openGame()).href
  }
  const pkg = existsSync(join(o.root, 'package.json')) ? JSON.parse(readFileSync(join(o.root, 'package.json'), 'utf8')) : {}
  if (pkg.dependencies?.vite || pkg.devDependencies?.vite) {
    const vite = join(o.root, 'node_modules/vite/bin/vite.js')
    if (!existsSync(vite)) throw Error('project dùng Vite nhưng chưa có node_modules: chạy `npm install` trước')
    const port = await freePort(), child = spawn(process.execPath, [vite, '--host', '127.0.0.1', '--port', String(port), '--strictPort'], { cwd: o.root, stdio: ['ignore', 'pipe', 'pipe'] })
    let log = ''
    child.stdout.on('data', (d) => { log += d })
    child.stderr.on('data', (d) => { log += d })
    stop.push(() => child.kill())
    for (let i = 0; i < 100; i++) {
      if (child.exitCode !== null) break
      // Vite có thể đặt `base` khác "/": lấy đúng địa chỉ nó in ra.
      const at = log.replace(/\x1b\[[0-9;]*m/g, '').match(/http:\/\/127\.0\.0\.1:\d+\S*/)?.[0]
      if (at) return at
      await wait(200)
    }
    // Người dùng đang mở `npm run dev`: Vite 8 từ chối server thứ hai và in địa chỉ server đó. Đo luôn trên nó,
    // không dùng --bypass-lock vì hai server chung bộ đệm có thể làm hỏng server đang mở.
    const open = log.replace(/\x1b\[[0-9;]*m/g, '').match(/Found another Vite dev process for this project at (https?:\/\/\S+) \(PID/)?.[1]
    if (open && isLocal(open) && await alive(open)) return open
    throw Error('Vite không khởi động được: ' + log.slice(-600))
  }
  const first = o.page && o.path ? decodeURIComponent(o.path.split(/[?#]/)[0]) || 'index.html' : 'index.html'
  const base = resolve([o.root, join(o.root, 'dist'), join(o.root, 'build'), join(o.root, 'public')].find((d) => existsSync(join(d, first))) ?? '')
  if (!existsSync(join(base, first))) throw Error('không thấy ' + first + ' hay Vite ở gốc project: tự chạy server của project rồi thêm `--url http://localhost:<cổng>`')
  const server = createServer((q, r) => {
    let f
    try { f = resolve(join(base, decodeURIComponent(new URL(q.url, 'http://x').pathname))) } catch { return r.writeHead(400).end() }
    if (f !== base && !f.startsWith(base.endsWith(sep) ? base : base + sep)) return r.writeHead(403).end()
    if (existsSync(f) && statSync(f).isDirectory()) f = join(f, 'index.html')
    if (!existsSync(f)) return r.writeHead(404).end()
    r.writeHead(200, { 'content-type': TYPES[extname(f).toLowerCase()] ?? 'application/octet-stream', 'cache-control': 'no-store' })
    createReadStream(f).pipe(r)
  })
  await new Promise((r) => server.listen(0, '127.0.0.1', r))
  stop.push(() => { server.closeAllConnections(); server.close() })
  return `http://127.0.0.1:${server.address().port}/`
}

async function openBrowser(turn) {
  const profile = join(o.work, 'trinh-duyet-' + turn), limit = turn === 1 ? 20000 : 45000
  rmSync(profile, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 })
  mkdirSync(profile, { recursive: true })
  const gpu = process.platform === 'win32' ? ['--use-angle=d3d11'] : []
  const child = spawn(o.browser, ['--headless=new', '--remote-debugging-port=0', `--user-data-dir=${profile}`, '--no-first-run', '--no-default-browser-check', '--disable-extensions', '--disable-sync', '--mute-audio', '--hide-scrollbars', '--ignore-gpu-blocklist', '--enable-unsafe-swiftshader', '--autoplay-policy=no-user-gesture-required', ...gpu, 'about:blank'], { stdio: 'ignore' })
  const gone = new Promise((r) => { child.once('exit', r); child.once('error', r) })
  let ws
  stop.push(async () => {
    if (ws?.readyState === 1) ws.send(JSON.stringify({ id: 1e9, method: 'Browser.close' }))
    await Promise.race([gone, wait(3000)])
    child.kill()
    await Promise.race([gone, wait(1000)])
    try { rmSync(profile, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 }) } catch { /* lần đo sau dọn tiếp */ }
  })
  const file = join(profile, 'DevToolsActivePort')
  let at = []
  for (let i = 0; i < 150 && at.length < 2; i++) { await wait(100); if (existsSync(file)) at = readFileSync(file, 'utf8').trim().split('\n') }
  if (at.length < 2) throw again('trình duyệt không khởi động được: ' + o.browser)
  ws = new WebSocket(`ws://127.0.0.1:${at[0].trim()}${at[1].trim()}`)
  await new Promise((ok, no) => { ws.onopen = ok; ws.onerror = () => no(again('không nối được với trình duyệt')) })
  let n = 0, dead
  const calls = new Map(), on = {}
  // Trình duyệt tắt ngang hoặc trang bị sập thì không còn câu trả lời nào tới: báo ngay, không chờ hết giờ.
  const die = (message) => { dead ??= again(message); for (const c of calls.values()) c.no(dead); calls.clear() }
  on['Inspector.targetCrashed'] = () => die('trang bị sập (thường do hết bộ nhớ)')
  ws.onclose = () => die('trình duyệt tắt giữa chừng')
  ws.onmessage = ({ data }) => {
    const m = JSON.parse(data)
    if (m.id) { const c = calls.get(m.id); calls.delete(m.id); return m.error ? c?.no(Error(m.error.message)) : c?.ok(m.result) }
    on[m.method]?.(m.params)
  }
  const raw = (method, params = {}, sessionId) => new Promise((ok, no) => {
    if (dead) return no(dead)
    const id = ++n, timer = setTimeout(() => { calls.delete(id); no(again(`trình duyệt không trả lời sau ${limit / 1000} giây; thường do trang bị treo (vòng lặp không dừng, nạp quá nặng)`)) }, limit)
    calls.set(id, { ok: (v) => { clearTimeout(timer); ok(v) }, no: (e) => { clearTimeout(timer); no(e) } })
    ws.send(JSON.stringify({ id, method, params, sessionId }))
  })
  const { targetId } = await raw('Target.createTarget', { url: 'about:blank' })
  const { sessionId } = await raw('Target.attachToTarget', { targetId, flatten: true })
  return { send: (method, params) => raw(method, params, sessionId), on }
}

/** Màu trung bình của từng ô 16x16, để so hai ảnh mà không bị nhiễu ở từng điểm ảnh. */
function grid(png) {
  let at = 8, w, h, ch
  const parts = []
  while (at < png.length) {
    const n = png.readUInt32BE(at), type = png.toString('latin1', at + 4, at + 8), d = png.subarray(at + 8, at + 8 + n)
    if (type === 'IHDR') { w = d.readUInt32BE(0); h = d.readUInt32BE(4); ch = d[9] === 6 ? 4 : 3 }
    if (type === 'IDAT') parts.push(d)
    at += n + 12
  }
  const raw = inflateSync(Buffer.concat(parts)), row = w * ch, sum = new Float64Array(COLS * ROWS * 3), num = new Uint32Array(COLS * ROWS)
  let up = new Uint8Array(row)
  for (let y = 0; y < h; y++) {
    const f = raw[y * (row + 1)], line = new Uint8Array(row)
    for (let x = 0; x < row; x++) {
      const a = x >= ch ? line[x - ch] : 0, b = up[x], c = x >= ch ? up[x - ch] : 0, p = a + b - c, pa = Math.abs(p - a), pb = Math.abs(p - b), pc = Math.abs(p - c)
      line[x] = raw[y * (row + 1) + 1 + x] + (f === 1 ? a : f === 2 ? b : f === 3 ? (a + b) >> 1 : f === 4 ? (pa <= pb && pa <= pc ? a : pb <= pc ? b : c) : 0)
    }
    for (let x = 0; x < w; x++) {
      const cell = Math.floor((y * ROWS) / h) * COLS + Math.floor((x * COLS) / w)
      num[cell]++
      for (let k = 0; k < 3; k++) sum[cell * 3 + k] += line[x * ch + k]
    }
    up = line
  }
  return Buffer.from(sum.map((v, i) => Math.round(v / num[Math.floor(i / 3)]))).toString('hex')
}

async function main(base, turn) {
  if (o.bots) return (await import('./check-loop.mjs')).checkLoop({ openBrowser, base, turn, bots: o.bots, dir: o.dir, step })
  step('mở trình duyệt')
  const { send, on } = await openBrowser(turn)
  const url = new URL(o.path || '', base).href
  if (new URL(url).origin !== new URL(base).origin) throw Error('--path phải là đường dẫn trong game')
  const assets = new Map(), open = new Map(), jobs = [], errors = []
  let quiet = Date.now(), bytes = 0
  on['Network.requestWillBeSent'] = () => { quiet = Date.now() }
  on['Network.responseReceived'] = ({ requestId, response }) => open.set(requestId, response)
  on['Network.loadingFinished'] = ({ requestId }) => {
    quiet = Date.now()
    const r = open.get(requestId)
    if (!r || !/^https?:/.test(r.url) || r.status !== 200) return
    const path = new URL(r.url).pathname
    if (!/\.(glb|gltf|bin|fbx|obj|png|jpe?g|webp|avif|ktx2|hdr|exr)$/i.test(path)) return
    jobs.push(send('Network.getResponseBody', { requestId }).then((b) => {
      const d = Buffer.from(b.body, b.base64Encoded ? 'base64' : 'utf8')
      if (!assets.has(path)) bytes += d.length
      assets.set(path, createHash('sha1').update(d).digest('hex'))
    }).catch(() => {}))
  }
  on['Runtime.exceptionThrown'] = ({ exceptionDetails: e }) => errors.push((e.exception?.description ?? e.text).split('\n')[0])
  await send('Inspector.enable')
  await send('Network.enable', { maxTotalBufferSize: 3e8, maxResourceBufferSize: 1e8 })
  await send('Network.setCacheDisabled', { cacheDisabled: true })
  await send('Network.setBypassServiceWorker', { bypass: true })
  await send('Runtime.enable')
  await send('Page.enable')
  await send('Emulation.setDeviceMetricsOverride', { width: W, height: H, deviceScaleFactor: 1, mobile: false })
  await send('Page.addScriptToEvaluateOnNewDocument', { source: `(${meter})()` })
  const js = async (expression) => (await send('Runtime.evaluate', { expression, returnByValue: true, awaitPromise: true })).result?.value
  if (o.page) return (await import('./check-page.mjs')).checkPage({ send, on, js, url, dir: o.page, step })
  const mouse = (type, x, y, buttons = 0) => send('Input.dispatchMouseEvent', { type, x, y, button: type === 'mouseMoved' ? 'none' : 'left', buttons, clickCount: type === 'mouseMoved' ? 0 : 1 })
  const click = async (x, y) => { await mouse('mouseMoved', x, y); await mouse('mousePressed', x, y, 1); await mouse('mouseReleased', x, y) }
  const settle = async (max) => { const end = Date.now() + max; do await wait(200); while (Date.now() < end && Date.now() - quiet < 2000) }
  step('tải trang ' + url)
  const nav = await send('Page.navigate', { url })
  if (nav.errorText) throw Error(`không mở được ${url}: ${nav.errorText}`)
  await settle(40000)
  const start = await js(`(() => { for (const b of document.querySelectorAll('button, a, [role=button], input[type=button]')) { const r = b.getBoundingClientRect(); if (r.width && r.height && getComputedStyle(b).visibility !== 'hidden' && /chơi|bắt đầu|vào game|play|start|begin/i.test(b.innerText || b.value || '')) return [r.x + r.width / 2, r.y + r.height / 2] } })()`)
  step(start ? 'bấm nút bắt đầu rồi chờ nạp' : 'chờ game vẽ')
  if (start) { await click(...start); quiet = Date.now(); await settle(20000) }
  const drawing = async () => { for (let i = 0; i < 25; i++) { if (await js('window.__pxh?.frames > 3')) return true; await wait(200) } }
  // Màn hình chờ vẽ bằng canvas, không có nút HTML: thử bấm giữa màn hình rồi phím Enter.
  if (!(await drawing())) {
    await click(W / 2, H / 2)
    for (const type of ['keyDown', 'keyUp']) await send('Input.dispatchKeyEvent', { type, code: 'Enter', key: 'Enter', windowsVirtualKeyCode: 13 })
    await drawing()
  }
  await wait(2500)
  const still = Math.round(await js('window.__pxh?.last ?? 0'))
  const result = { url, still, start: !!start }
  if (o.png) {
    step('chụp ảnh')
    const shot = async () => Buffer.from((await send('Page.captureScreenshot', { format: 'png' })).data, 'base64')
    const first = await shot()
    await wait(900)
    result.moved = grid(await shot())
    result.grid = grid(first)
    writeFileSync(o.png, first)
  }
  if (o.walk) {
    step('đi và xoay camera')
    // Đi bốn hướng và xoay nhìn quanh: một góc máy không cho biết khung nặng nhất.
    if (!start) await click(W / 2, H / 2)
    const key = (type, code) => send('Input.dispatchKeyEvent', { type, code, key: code.startsWith('Key') ? code[3].toLowerCase() : code, windowsVirtualKeyCode: { ArrowLeft: 37, ArrowUp: 38, ArrowRight: 39, ArrowDown: 40 }[code] ?? code.charCodeAt(3) })
    for (const pair of [['KeyW', 'ArrowUp'], ['KeyD', 'ArrowRight'], ['KeyS', 'ArrowDown'], ['KeyA', 'ArrowLeft'], ['KeyW', 'ArrowUp']]) {
      for (const c of pair) await key('keyDown', c)
      await mouse('mouseMoved', 400, H / 2)
      await mouse('mousePressed', 400, H / 2, 1)
      for (let x = 400; x <= 880; x += 40) { await mouse('mouseMoved', x, H / 2, 1); await wait(110) }
      await mouse('mouseReleased', 880, H / 2)
      for (const c of pair) await key('keyUp', c)
    }
  }
  step('lấy số đo')
  await Promise.race([Promise.all(jobs), wait(5000)])
  const m = (await js('window.__pxh && { peak: window.__pxh.peak, frames: window.__pxh.frames }')) ?? { peak: 0, frames: 0 }
  Object.assign(result, { peak: Math.round(m.peak), frames: m.frames, bytes, assets: Object.fromEntries(assets), errors: [...new Set(errors)].slice(0, 5) })
  return result
}

let code = 0
try {
  step('khởi động game')
  const base = await openGame(), keep = stop.length
  let result, retried = ''
  try { result = await main(base, 1) } catch (e) {
    // Thử lại đúng một lần, khi còn đủ giờ; game đang chạy thì giữ nguyên, chỉ mở lại trình duyệt.
    if (!e.again || Date.now() - begin > 60000) throw e
    retried = `${stage}: ${e.message}`
    for (const f of stop.splice(keep).reverse()) await f()
    try { result = await main(base, 2) } catch (e) { e.message += '. Đã tự mở lại trình duyệt một lần, vẫn hỏng'; throw e }
  }
  writeFileSync(o.out, JSON.stringify({ ...result, retried }))
} catch (e) { code = 1; console.error(`kẹt ở bước "${stage}": ${e.message}`) }
for (const f of stop.reverse()) await f()
process.exit(code)
