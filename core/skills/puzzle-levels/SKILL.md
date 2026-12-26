---
name: puzzle-levels
description: >-
  Làm game giải đố theo ô hoặc theo lượt có màn chơi chắc chắn giải được: luật thuần, bộ giải tìm đường ngắn nhất, gợi ý cho người chơi, máy tìm màn hay, test độ khó, vuốt một lần đi một ô. Dùng cho Sokoban, đẩy hộp, ánh sáng, trượt khối và game giải đố tương tự.
---

# Màn chơi giải đố

Nền chung (vòng lặp, phát hành) theo `web-game-gameplay`. Skill này lo phần khó nhất của game giải đố: **không phát hành màn không giải được, và màn phải thật sự dùng tới cơ chế của nó**.

**Thử luật trước khi vẽ.** Viết luật, bộ giải và máy tìm màn trước. Máy chạy một phút mà không ra màn nào cần từ 10 bước thì luật chưa đủ sâu: đổi luật, chưa làm hình.

## 1. Luật là hàm thuần

`step(level, state, dir)` trả trạng thái mới hoặc `null` khi bị chặn, **không sửa trạng thái cũ**, không ngẫu nhiên, không thời gian, không import three hay DOM. Đi lại, bộ giải, gợi ý, bot và game cùng chạy một file này. Ví dụ đủ dùng cho game đẩy hộp có cửa mở bằng nút:

```js
// file: rules.js
export const DX = [1, 0, -1, 0], DY = [0, 1, 0, -1] // phải, xuống, trái, lên
/** # tường   . nền   o ô đích   _ nút   D cửa (mở khi mọi nút bị đè)   B hộp   P người chơi */
export function parse(text) {
  const rows = text.trim().split('\n').map((r) => r.trim()), w = rows[0].length, h = rows.length, tiles = [], boxes = []
  let player = -1
  if (rows.some((r) => r.length !== w)) throw new Error('Các hàng không dài bằng nhau')
  ;[...rows.join('')].forEach((c, i) => {
    const edge = i < w || i >= w * (h - 1) || i % w === 0 || i % w === w - 1
    if (edge && c !== '#') throw new Error(`Hở viền ở ô ${i % w},${Math.floor(i / w)}`)
    if (!'#.o_DBP'.includes(c)) throw new Error(`Ký hiệu lạ ${c}`)
    if (c === 'P') { if (player >= 0) throw new Error('Hai người chơi'); player = i }
    if (c === 'B') boxes.push(i)
    tiles.push('BP'.includes(c) ? '.' : c)
  })
  const goals = tiles.flatMap((c, i) => c === 'o' ? [i] : []), plates = tiles.flatMap((c, i) => c === '_' ? [i] : [])
  if (player < 0 || !goals.length || boxes.length < goals.length) throw new Error('Thiếu người chơi, ô đích hoặc hộp')
  return { w, h, tiles, goals, plates, start: { player, boxes } } // boxes luôn xếp tăng dần
}
export const won = (level, s) => level.goals.every((g) => s.boxes.includes(g))
/** Hai trạng thái giống nhau phải cho cùng một khóa: hộp như nhau thì không phân biệt hộp nào. */
export const key = (s) => String.fromCharCode(s.player, ...s.boxes)
export function step(level, s, dir) {
  const by = DX[dir] + DY[dir] * level.w, to = s.player + by, opened = level.plates.length > 0 && level.plates.every((p) => p === s.player || s.boxes.includes(p))
  const free = (i) => level.tiles[i] !== '#' && (level.tiles[i] !== 'D' || opened)
  if (!free(to)) return null
  if (!s.boxes.includes(to)) return { player: to, boxes: s.boxes }
  if (!free(to + by) || s.boxes.includes(to + by)) return null
  return { player: to, boxes: s.boxes.map((b) => b === to ? to + by : b).sort((a, b) => a - b) }
}
```

## 2. Bộ giải, gợi ý, kiểm tra cơ chế

```js
// file: solver.js
import { key, parse, step, won } from './rules.js'

/** Lời giải ít bước nhất. path: các hướng, hoặc null; gaveUp: quá giới hạn nên CHƯA biết có giải được không. */
export function solve(level, start = level.start, limit = 200000) {
  const queue = [{ s: start, from: -1, dir: -1 }], seen = new Set([key(start)])
  for (let i = 0; i < queue.length; i++) {
    const { s } = queue[i]
    if (won(level, s)) {
      const path = []
      for (let n = i; queue[n].from >= 0; n = queue[n].from) path.push(queue[n].dir)
      return { path: path.reverse(), states: seen.size, gaveUp: false }
    }
    if (seen.size > limit) return { path: null, states: seen.size, gaveUp: true }
    for (let dir = 0; dir < 4; dir++) {
      const next = step(level, s, dir)
      if (!next) continue
      const k = key(next)
      if (!seen.has(k)) { seen.add(k); queue.push({ s: next, from: i, dir }) }
    }
  }
  return { path: null, states: seen.size, gaveUp: false }
}

/** states: mọi trạng thái của lượt chơi, cũ trước mới sau. { dir, left } đi hướng nào, còn mấy bước; { undo } đã vào ngõ cụt,
    phải đi lại mấy bước; { unknown } màn quá lớn; null là đã thắng. */
export function hint(level, states) {
  const last = states.length - 1, now = solve(level, states[last])
  if (now.path) return now.path.length ? { dir: now.path[0], left: now.path.length } : null
  if (now.gaveUp) return { unknown: true }
  let good = 0, bad = last // từ ngõ cụt chỉ tới được ngõ cụt, nên chia đôi được
  while (bad - good > 1) { const mid = (good + bad) >> 1; if (solve(level, states[mid]).path) good = mid; else bad = mid }
  return { undo: last - good }
}

/** Bỏ một cơ chế đi mà màn không giải được nữa thì cơ chế đó thật sự cần. Vd. cửa thành tường. Chỉ gọi với màn đã giải được. */
export function needs(text, sign, instead) {
  const less = text.replaceAll(sign, instead)
  if (less === text) return false
  const r = solve(parse(less))
  return !r.path && !r.gaveUp
}
```

- Gợi ý chạy trong Web Worker, nếu không màn lớn sẽ đứng hình: `onmessage = ({ data }) => postMessage({ id: data.id, answer: hint(data.level, data.states) })`. So `id` để bỏ câu trả lời đã cũ.
- Vào ngõ cụt thì báo "đi lại 3 bước", đừng chỉ báo thua.
- `gaveUp` không phải "không giải được": màn như vậy thì thu nhỏ hoặc tăng `limit`, không phát hành khi chưa rõ.

## 3. Máy tìm màn

Bắt đầu từ sân ngẫu nhiên rồi đổi từng ô, giữ lại khi màn hay hơn. Sinh ngẫu nhiên đơn thuần cho màn khô khan. Chạy `node tools/suggest-levels.mjs BBoo 30`; muốn bắt buộc cơ chế cửa: `node tools/suggest-levels.mjs BBo_D 30 D`.

```js
// file: suggest-levels.mjs
import { parse, step } from '../src/core/rules.js'
import { needs, solve } from '../src/core/solver.js'

const [signs = 'BBoo', seconds = 30, must = '', seed0 = 1, W = 8, H = 7, low = 10, high = 40] = process.argv.slice(2).map((v) => isNaN(v) ? v : +v)
let seed = seed0 >>> 0
const rnd = () => { seed = (seed + 0x6d2b79f5) >>> 0; let t = Math.imul(seed ^ (seed >>> 15), seed | 1); t ^= t + Math.imul(t ^ (t >>> 7), t | 61); return ((t ^ (t >>> 14)) >>> 0) / 4294967296 }
const pick = (n) => Math.floor(rnd() * n), inside = Array.from({ length: W * H }, (_, i) => i).filter((i) => i % W && i % W < W - 1 && i >= W && i < W * (H - 1))
const show = (g) => g.join('').match(new RegExp(`.{${W}}`, 'g')).join('\n')
function fresh() {
  const g = Array(W * H).fill('#')
  for (const i of inside) g[i] = rnd() < 0.15 ? '#' : '.'
  for (const c of signs + 'P') { let i; do i = inside[pick(inside.length)]; while (!'#.'.includes(g[i])); g[i] = c }
  return g
}
function change(g) {
  const n = g.slice(), a = inside[pick(inside.length)], b = inside[pick(inside.length)]
  if (rnd() < 0.6 || !'#.'.includes(n[a])) [n[a], n[b]] = [n[b], n[a]]
  else n[a] = n[a] === '.' ? '#' : '.'
  return n
}
/** Hay: nhiều lần đẩy, đổi qua lại giữa các hộp, hộp nào cũng dùng; dở: đi bộ nhiều. Sửa công thức cho hợp game. */
function judge(g) {
  const text = show(g), level = parse(text), r = solve(level, undefined, 15000)
  if (!r.path || r.path.length < 3) return null
  let s = level.start, pushes = 0, switches = 0, last = -1
  const id = new Map(s.boxes.map((b, i) => [b, i])), used = new Set()
  for (const d of r.path) {
    const t = step(level, s, d), from = s.boxes.find((b) => !t.boxes.includes(b))
    if (from !== undefined) { const to = t.boxes.find((b) => !s.boxes.includes(b)), who = id.get(from); id.delete(from); id.set(to, who); pushes++; used.add(who); if (who !== last) switches++; last = who }
    s = t
  }
  const moves = r.path.length, off = Math.max(0, low - moves) + Math.max(0, moves - high)
  return { text, moves, pushes, switches, score: pushes * 1.2 + switches * 1.6 + used.size * 3 - (level.start.boxes.length - used.size) * 2 - off * 2 - (moves - pushes) * 0.15 }
}
const found = new Map(), end = Date.now() + seconds * 1000, required = (v) => !must || needs(v.text, must, '#')
while (Date.now() < end) {
  let g, now = null
  while (!now && Date.now() < end) now = judge(g = fresh())
  if (now && required(now)) now.score += 8
  for (let dull = 0; now && dull < 220 && Date.now() < end; dull++) {
    const n = change(g), v = judge(n)
    if (!v || v.score + (must ? 8 : 0) < now.score) continue
    if (must && required(v)) v.score += 8
    if (v.score < now.score) continue
    if (v.score > now.score) dull = 0
    g = n; now = v
  }
  if (now && now.moves >= low && now.moves <= high && required(now)) found.set(now.text, now)
}
const best = [...found.values()].sort((a, b) => b.score - a.score)
console.log(`${best.length} màn đạt`)
for (const f of best.slice(0, 5)) console.log(`\n${f.moves} bước, ${f.pushes} lần đẩy, ${f.switches} lần đổi hộp\n${f.text}`)
```

Máy chỉ gợi ý. Chọn tay, tỉa ô thừa, rồi **người thật chơi thử**: số bước đo độ dài, không đo độ vui.

## 4. Thứ tự màn và test

- Mỗi vùng thêm **một** cơ chế: màn đầu dạy mà không cần chữ, vài màn phát triển, màn cuối ghép với cơ chế cũ.
- Mỗi màn có `id` cố định, `map`, `best` (số bước ngắn nhất). Tiến độ lưu theo `id`, không theo số thứ tự, để chèn màn mới không làm lệch.
- Chấm sao theo `best`: bằng `best` ba sao, tới 1,4 lần hai sao, còn lại một. Dùng gợi ý không bị trừ.

Test phải có, chạy bằng `node --test`:

1. Mọi màn: `solve(...).path.length === best`, chưa thắng sẵn lúc mở, giải trong giới hạn.
2. Màn của vùng cơ chế X: `needs(map, X, ...)` đúng. Đây là lỗi hay gặp nhất: màn "dạy cửa" mà đi vòng cũng thắng.
3. Ký hiệu mới không xuất hiện trước vùng dạy nó; `id` và `map` không trùng; `best` tăng dần trong vùng.
4. Chơi theo gợi ý từ đầu tới cuối thì thắng đúng `best` bước; từ một ngõ cụt, đi lại đúng số bước `undo` thì giải được.
5. Bot chạy lời giải trên bản build thật bằng đúng phím của người chơi, thắng đủ mọi màn, console sạch.

## 5. Đi một ô cho đã tay

- Một ô khoảng 0,25–0,3 giây, tính theo thời gian chứ không theo khung hình. Nhớ **một** lệnh bấm sớm. Nhanh hơn thì trên điện thoại thấy nhân vật chạy loạn.
- **Một lần vuốt là đúng một ô**, dù vuốt dài hay ngón tay còn nằm lại một chút; muốn đi liên tục phải giữ gần nửa giây.
- Một khung hình khựng lẻ không được làm nhân vật nhảy vọt, nhưng máy luôn chậm vẫn phải đi đúng tốc độ. Hàm `frameTime` lo cả hai.
- Đi lại không giới hạn, giữ được cả khi đã đi hàng trăm bước.

```js
// file: input.js
const KEYS = { ArrowRight: 0, KeyD: 0, ArrowDown: 1, KeyS: 1, ArrowLeft: 2, KeyA: 2, ArrowUp: 3, KeyW: 3 }
const SWIPE = 26, LINGER = 450 // điểm ảnh; mili giây ngón tay phải nằm yên trước khi tự đi tiếp

/** Thời gian game cho khung hình dài `real` giây, sau khung dài `before` giây. */
export const frameTime = (real, before) => Math.min(real, 0.2, Math.max(0.05, before * 1.5))

/** press(hướng) gọi một lần cho mỗi lần bấm hoặc vuốt; `held` là hướng đang giữ, hoặc -1. Vùng vuốt cần CSS `touch-action: none`. */
export function createInput(surface, press, clock = () => performance.now()) {
  const down = []
  let finger = null
  const input = {
    get held() { return finger ? (finger.dir >= 0 && clock() - finger.since >= LINGER ? finger.dir : -1) : down.length ? KEYS[down.at(-1)] : -1 },
    release() { down.length = 0; finger = null },
  }
  addEventListener('keydown', (e) => {
    if (!(e.code in KEYS) || e.ctrlKey || e.metaKey || e.altKey || e.target?.closest?.('input, textarea, select')) return
    e.preventDefault()
    if (!e.repeat) { down.push(e.code); press(KEYS[e.code]) }
  })
  addEventListener('keyup', (e) => { const i = down.indexOf(e.code); if (i >= 0) down.splice(i, 1) })
  addEventListener('blur', input.release)
  document.addEventListener('visibilitychange', input.release)
  surface.addEventListener('pointerdown', (e) => { if (finger) return; surface.setPointerCapture(e.pointerId); finger = { id: e.pointerId, x: e.clientX, y: e.clientY, dir: -1, since: 0 } })
  surface.addEventListener('pointermove', (e) => {
    if (finger?.id !== e.pointerId) return
    const x = e.clientX - finger.x, y = e.clientY - finger.y
    if (Math.max(Math.abs(x), Math.abs(y)) < SWIPE) return
    const dir = Math.abs(x) > Math.abs(y) ? (x > 0 ? 0 : 2) : (y > 0 ? 1 : 3), fresh = dir !== finger.dir
    finger.x = e.clientX; finger.y = e.clientY
    if (fresh) { finger.dir = dir; press(dir) }
    if (fresh || clock() - finger.since < LINGER) finger.since = clock() // còn đang vuốt
  })
  for (const end of ['pointerup', 'pointercancel']) surface.addEventListener(end, (e) => { if (finger?.id === e.pointerId) finger = null })
  return input
}
```

## 6. Người chơi hiểu mà không cần đọc

- Trạng thái quan trọng phân biệt được cả khi ảnh đổi sang đen trắng; mỗi màu có thêm ký hiệu hình.
- Vật bị che khuất hiện bóng mờ xuyên qua, nếu không người chơi tưởng màn thiếu đồ.
- Thứ chưa kích hoạt (cửa đóng, cầu chưa nở) vẫn có viền để thấy trước mà tính đường.
