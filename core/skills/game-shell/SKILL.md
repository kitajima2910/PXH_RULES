---
name: game-shell
description: >-
  Phần vỏ quanh game web: lưu tiến độ không hỏng, cài đặt, chấm sao, giảm chuyển động, ký hiệu cho người mù màu, mất rồi nối lại card đồ họa, và bài thử trên Chrome, Edge, Firefox, WebKit, điện thoại giả lập. Dùng khi làm lưu game, menu, màn chọn, cài đặt, hoặc trước khi phát hành.
---

# Vỏ game: lưu, cài đặt, và chạy được trên mọi trình duyệt

Người chơi bỏ game vì mất tiến độ hoặc màn hình đen nhanh hơn vì thiếu một màn chơi. Lối chơi nằm ở `web-game-gameplay`; skill này lo phần còn lại.

## 1. Lưu tiến độ và cài đặt

Một hàm cho cả hai, mỗi thứ một khóa riêng để xóa tiến độ không làm mất cài đặt. `clean` là chốt chính: nhận **bất cứ thứ gì** và luôn trả về dữ liệu dùng được.

```js
// file: save.js
/**
 * key: tên khóa, nên có tên game vì mọi trang cùng tên miền dùng chung localStorage.
 * clean(raw): nhận dữ liệu lạ, trả dữ liệu hợp lệ. upgrade: { 1: (cũ) => dạng 2, 2: ... }, chạy lần lượt.
 */
export function createSave({ key, version = 1, clean, upgrade = {}, store = browserStore() }) {
  let data, readOnly = false
  try {
    let raw = JSON.parse(store.getItem(key))
    let v = Number.isInteger(raw?.v) ? raw.v : version
    raw = raw?.data
    // Bản mới hơn (người chơi mở lại trang cũ còn trong bộ nhớ đệm): chơi được nhưng không ghi đè.
    if (v > version) { readOnly = true; raw = null }
    for (; v < version; v++) raw = upgrade[v] ? upgrade[v](raw) : null
    data = clean(raw)
  } catch { data = clean(null) } // không có bộ nhớ, JSON hỏng, hoặc hàm nâng cấp gặp dữ liệu lạ
  const keep = () => {
    if (readOnly) return false
    try { store.setItem(key, JSON.stringify({ v: version, data })); return true } catch { return false } // chế độ ẩn danh, hết chỗ
  }
  return {
    get data() { return data },
    /** change(data) trả phần cần đổi. Trả về false khi không lưu được: nên báo người chơi một lần. */
    update(change) { data = clean({ ...data, ...change(data) }); return keep() },
    clear() { data = clean(null); readOnly = false; return keep() },
  }
}
function browserStore() { try { return window.localStorage } catch { return null } }

/** 3 sao: đúng số bước ngắn nhất. 2 sao: thêm tối đa 40%. 1 sao: giải được. */
export const stars = (steps, best) => (!steps ? 0 : steps <= best ? 3 : steps <= Math.ceil(best * 1.4) ? 2 : 1)

/** Tiến độ theo màn. levels: [{ id, best }]. Bỏ màn đã xóa và số bước ít hơn mức ngắn nhất có thể. */
export const cleanProgress = (levels) => (raw) => ({
  steps: Object.fromEntries(levels.flatMap(({ id, best }) => { const n = raw?.steps?.[id]; return Number.isInteger(n) && n >= best && n < 1e6 ? [[id, n]] : [] })),
})
/** Chỉ ghi khi tốt hơn lần trước. */
export const finish = (id, steps) => ({ steps: old }) => ({ steps: { ...old, [id]: Math.min(steps, old[id] ?? Infinity) } })

/** calm: null là theo cài đặt "giảm chuyển động" của máy. */
export const cleanSettings = (raw) => {
  const volume = (v, or) => (Number.isInteger(v) && v >= 0 && v <= 10 ? v : or)
  return { music: volume(raw?.music, 7), sound: volume(raw?.sound, 8), signs: raw?.signs !== false, calm: typeof raw?.calm === 'boolean' ? raw.calm : null }
}
```

- Lưu theo `id` của màn, không theo số thứ tự: chèn thêm màn thì tiến độ cũ vẫn đúng.
- Test bắt buộc: `''`, `'{'`, `'null'`, `'[]'`, số âm, số lẻ, màn không còn, `store` là `null`, `setItem` ném lỗi. Không trường hợp nào được làm game dừng.
- Nút "Chơi" ở màn hình đầu vào thẳng màn đầu tiên chưa giải. Nút xóa tiến độ cần bấm hai lần, lần đầu đổi chữ thành "Bấm lần nữa để xóa hết".
- `clean` đổi hình dạng dữ liệu thì tăng `version` và viết `upgrade`; quên thì tiến độ cũ mất.

## 2. Ai cũng chơi được

- **Giảm chuyển động**: mặc định theo `matchMedia('(prefers-reduced-motion: reduce)')`, đổi được trong cài đặt, nghe cả sự kiện `change`. Bật thì bỏ rung, lắc camera, chớp sáng; vẫn giữ chuyển động nói lên luật chơi.
- **Không chỉ dựa vào màu**: mỗi màu mang nghĩa trong luật có một hình đi kèm (thoi, tròn, sọc). Đổi ảnh chụp sang đen trắng, còn phân biệt được mới đạt.
- Hộp thoại dùng `<dialog>` với `showModal()`: có sẵn khóa nền, phím Esc, trả lại vị trí. Mở hộp thoại thì nhả hết phím đang giữ.
- Nút cao từ 44 px. Chừa tai thỏ bằng `env(safe-area-inset-*)` cùng `viewport-fit=cover`. Chiều cao dùng `100dvh`, không dùng `100vh`.
- Thông báo kết quả đặt trong phần tử `role="status"`; nút chỉ có hình thì có `aria-label`.
- Thử màn hình nằm ngang cao 360 px: chỗ này hay vỡ nhất.

## 3. Mất card đồ họa

Điện thoại chuyển ứng dụng, máy ngủ dậy, driver cập nhật đều làm canvas mất nội dung. Không xử lý thì người chơi thấy màn hình đen.

```js
// file: context-loss.js
/** onLost: tạm dừng và báo "đang nối lại". onBack: vẽ lại. onStuck: quá lâu chưa nối, hiện nút tải lại trang. */
export function watchContext(canvas, { onLost, onBack, onStuck, wait = 6000 }) {
  let timer = 0
  const lost = (e) => { e.preventDefault(); clearTimeout(timer); onLost(); timer = setTimeout(onStuck, wait) } // thiếu preventDefault thì trình duyệt không nối lại
  const back = () => { clearTimeout(timer); onBack() }
  canvas.addEventListener('webglcontextlost', lost)
  canvas.addEventListener('webglcontextrestored', back)
  return () => { clearTimeout(timer); canvas.removeEventListener('webglcontextlost', lost); canvas.removeEventListener('webglcontextrestored', back) }
}
```

Three.js tự gọi `preventDefault()` và nạp lại geometry và texture, nhưng không báo cho người chơi, và **không** dựng lại thứ đã vẽ sẵn: môi trường từ `PMREMGenerator`, render target, bóng đổ khi `shadowMap.autoUpdate = false`. Làm lại các thứ đó trong `onBack`.

## 4. Thử như người chơi, trên nhiều trình duyệt

Cần `playwright-core`. Chrome và Edge dùng bản có sẵn trên máy; Firefox, WebKit phải cài riêng (`npx playwright install firefox webkit`, vài trăm MB: hỏi người dùng trước), chưa có thì script ghi `BỎ QUA`. Chạy trên **bản build**: `node tools/test-browsers.mjs http://localhost:4173/ --play "#play" --keys ArrowRight,ArrowRight`.

```js
// file: test-browsers.mjs
import { mkdirSync } from 'node:fs'
import { chromium, devices, firefox, webkit } from 'playwright-core'

const [url, ...rest] = process.argv.slice(2), opt = {}
for (let i = 0; i < rest.length; i += 2) opt[rest[i].replace(/^--/, '')] = rest[i + 1]
if (!url) { console.error('Dùng: node test-browsers.mjs <địa chỉ> [--play <nút vào chơi>] [--ready <phần tử hiện khi tải xong>] [--keys A,B] [--pictures <thư mục>] [--only chrome,edge]'); process.exit(2) }
if (opt.pictures) mkdirSync(opt.pictures, { recursive: true })
const desk = { viewport: { width: 1280, height: 720 } }
const cases = [
  ['chrome', chromium, { channel: 'chrome' }, desk], ['edge', chromium, { channel: 'msedge' }, desk], ['firefox', firefox, {}, desk], ['webkit', webkit, {}, desk],
  ['android', chromium, { channel: 'chrome' }, devices['Pixel 7']], ['android-ngang', chromium, { channel: 'chrome' }, devices['Pixel 7 landscape']], ['iphone', webkit, {}, devices['iPhone 13']],
].filter(([name]) => !opt.only || opt.only.split(',').includes(name))

async function visit([name, engine, launch, look]) {
  let browser
  try { browser = await engine.launch(launch) } catch (e) { return [name, 'BỎ QUA', [e.message.split('\n')[0]]] }
  const bad = new Set(), page = await (await browser.newContext(look)).newPage(), picture = async (n) => { if (opt.pictures) await page.screenshot({ path: `${opt.pictures}/${name}-${n}.png` }) }
  page.on('pageerror', (e) => bad.add('lỗi trang: ' + e.message.slice(0, 200)))
  page.on('console', (m) => { if (m.type() === 'error') bad.add('console: ' + m.text().slice(0, 200)) })
  page.on('response', (r) => { if (r.status() >= 400) bad.add(`${r.status()} ${r.url()}`) })
  let fps = 0, first = true
  const enter = async () => {
    await page.goto(url)
    await page.locator(opt.ready ?? opt.play ?? 'canvas').first().waitFor({ state: 'visible', timeout: 60000 })
    if (first) await picture('dau')
    first = false
    if (opt.play) await (look.hasTouch ? page.tap(opt.play) : page.click(opt.play))
    await page.waitForTimeout(1500)
  }
  try {
    await enter()
    if (!look.hasTouch) for (const k of (opt.keys ?? '').split(',').filter(Boolean)) { await page.keyboard.press(k); await page.waitForTimeout(300) }
    await picture('choi')
    const wide = await page.evaluate(() => document.documentElement.scrollWidth - innerWidth)
    if (wide > 0) bad.add(`trang tràn ngang ${wide}px`)
    fps = await page.evaluate(() => new Promise((ok) => { let n = 0; const t0 = performance.now(), f = () => { n++; const t = performance.now() - t0; t > 2000 ? ok(Math.round(n / t * 1000)) : requestAnimationFrame(f) }; requestAnimationFrame(f) }))
    // Rút card đồ họa giữa lúc chơi rồi cắm lại: canvas phải có hình trở lại.
    const back = await page.evaluate(async () => {
      const c = document.querySelector('canvas'), gl = c?.getContext('webgl2') ?? c?.getContext('webgl'), x = gl?.getExtension('WEBGL_lose_context'), wait = (t) => new Promise((r) => setTimeout(r, t))
      if (!x) return 'bỏ qua'
      x.loseContext(); await wait(500)
      try { x.restoreContext() } catch { /* game không gọi preventDefault */ }
      await wait(1500)
      if (gl.isContextLost()) return 'không nối lại'
      let draws = 0
      const P = Object.getPrototypeOf(gl), hooks = ['drawArrays', 'drawElements', 'drawArraysInstanced', 'drawElementsInstanced'].filter((k) => P[k]).map((k) => { const f = P[k]; P[k] = function (...a) { draws++; return f.apply(this, a) }; return () => { P[k] = f } })
      await wait(500); hooks.forEach((undo) => undo())
      return draws ? 'ổn' : 'nối lại nhưng không vẽ'
    })
    if (back !== 'ổn' && back !== 'bỏ qua') bad.add('mất card đồ họa: ' + back)
    await picture('noi-lai')
    // Tải lại: dữ liệu lưu không bị xóa hay đặt lại.
    const saved = () => page.evaluate(() => JSON.stringify(Object.entries(localStorage).sort())), before = await saved()
    await page.reload(); await page.waitForTimeout(1500)
    if ((await saved()) !== before) bad.add('tải lại trang làm đổi dữ liệu đã lưu')
  } catch (e) { bad.add(e.message.split('\n')[0]); await picture('loi').catch(() => {}) }
  // Tự gây mất card nên lời báo của trình duyệt về việc đó không tính là lỗi.
  const real = [...bad].filter((b) => !/context.?lost|CONTEXT_LOST|WebGL.*restored/i.test(b))
  await browser.close()
  return [name, real.length ? 'LỖI' : 'ĐẠT', real, fps]
}
let failed = 0, passed = 0
for (let i = 0; i < cases.length; i += 2) for (const [name, result, list, fps] of await Promise.all(cases.slice(i, i + 2).map(visit))) { // hai trình duyệt một lượt cho máy đỡ nặng
  if (result === 'LỖI') failed++
  if (result === 'ĐẠT') passed++
  console.log(`${result} ${name}${fps ? ` ${fps} FPS (chạy ẩn, chỉ để tham khảo)` : ''}`)
  for (const l of list) console.log('   ' + l)
}
process.exit(failed || !passed ? 1 : 0)
```

- `BỎ QUA` nghĩa là **chưa thử**: ghi rõ trong báo cáo. WebKit trên Windows không phải Safari thật, điện thoại giả lập không phải điện thoại thật.
- Mở ảnh ra xem, nhất là `android-ngang`.
- Bài thử này không biết luật chơi. Thêm bot đi trọn một màn theo `web-game-gameplay`.

## 5. Nghiệm thu

- Menu, cài đặt và màn hình kết thúc không có CREDITS hay nguồn model, nhạc, trừ khi người dùng yêu cầu. Cách làm đúng giấy phép: mục "Không hiện CREDITS trong game" trong `free-3d-assets`.

1. Test của `save.js` đạt với mọi dữ liệu hỏng ở mục 1.
2. `test-browsers.mjs` không còn `LỖI`; liệt kê trình duyệt đã bỏ qua.
3. Đang chơi dở, tải lại trang: vào lại đúng chỗ.
4. Người dùng thử trên một điện thoại thật.
